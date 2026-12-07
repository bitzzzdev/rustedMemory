//! State machine for tracking per-application optimization state.
//!
//! Transitions are event-driven. The state is always reconcilable against the
//! actual system state observed by the workspace and process engines.

use crate::types::{
    AppliedOptimization, OptimizationLevel, OptimizationState, OriginalState, Process, Window,
};
use crate::CoreResult;
use std::collections::HashMap;
use std::time::{Duration, SystemTime};

/// Configuration for state transitions.
#[derive(Debug, Clone)]
pub struct StateMachineConfig {
    /// How long a window must be backgrounded before becoming Idle.
    pub background_to_idle_delay: Duration,
    /// Minimum CPU usage below which a background process is considered idle.
    pub idle_cpu_threshold: f64,
    /// Default grace period before applying optimizations after a transition.
    pub default_grace_period: Duration,
}

impl Default for StateMachineConfig {
    fn default() -> Self {
        Self {
            background_to_idle_delay: Duration::from_secs(3),
            idle_cpu_threshold: 0.02,
            default_grace_period: Duration::from_secs(5),
        }
    }
}

/// Tracked state for a single window/process pairing.
#[derive(Debug, Clone)]
pub struct TrackedEntity {
    pub window: Option<Window>,
    pub process: Option<Process>,
    pub state: OptimizationState,
    pub level: OptimizationLevel,
    /// Time the entity entered its current state.
    pub entered_at: SystemTime,
    /// Whether an optimization is currently applied.
    pub optimized: bool,
    /// The currently applied optimization, if any.
    pub applied: Option<AppliedOptimization>,
}

/// The state machine. Maps window address -> tracked entity, plus process pid
/// -> window address for reverse lookup.
#[derive(Debug, Clone, Default)]
pub struct StateMachine {
    config: StateMachineConfig,
    /// Window address -> tracked entity.
    by_window: HashMap<String, TrackedEntity>,
    /// Process pid -> window address.
    by_process: HashMap<u32, String>,
    /// Applied optimizations keyed by target.
    optimizations: HashMap<String, AppliedOptimization>,
}

impl StateMachine {
    pub fn new(config: StateMachineConfig) -> Self {
        Self {
            config,
            ..Default::default()
        }
    }

    /// Classify a window into its current optimization state.
    ///
    /// Focused windows are Active; visible-but-not-focused windows are Visible;
    /// windows not visible on any monitor are Background. Pinned, special,
    /// floating, fullscreen, and cross-monitor-visible windows are handled by
    /// the protection layer rather than being forced into Background here.
    fn classify_window(
        &self,
        window: &Window,
        _existing: Option<&TrackedEntity>,
    ) -> OptimizationState {
        if window.focused {
            return OptimizationState::Active;
        }
        if window.visible {
            return OptimizationState::Visible;
        }
        OptimizationState::Background
    }

    /// Register or update a window. Returns true if the state changed.
    pub fn upsert_window(&mut self, window: Window) -> CoreResult<bool> {
        let address = window.address.clone();
        let existing = self.by_window.get(&address).cloned();

        let new_state = self.classify_window(&window, existing.as_ref());
        let state_changed = existing
            .as_ref()
            .map(|e| e.state != new_state)
            .unwrap_or(true);
        let process = existing.as_ref().and_then(|e| e.process.clone());
        let level = existing
            .as_ref()
            .map(|e| e.level)
            .unwrap_or(OptimizationLevel::Normal);
        let entered_at = if state_changed {
            SystemTime::now()
        } else {
            existing
                .as_ref()
                .map(|e| e.entered_at)
                .unwrap_or(SystemTime::now())
        };
        let optimized = existing.as_ref().map(|e| e.optimized).unwrap_or(false);
        let applied = existing.as_ref().and_then(|e| e.applied.clone());

        let entity = TrackedEntity {
            window: Some(window.clone()),
            process,
            state: new_state,
            level,
            entered_at,
            optimized,
            applied,
        };

        let changed = state_changed || existing.is_none();

        self.by_window.insert(address.clone(), entity);
        if let Some(pid) = self.by_window.get(&address).and_then(|e| e.process.as_ref()) {
            self.by_process.insert(pid.pid, address.clone());
        }

        Ok(changed)
    }

    /// Register or update a process associated with a window address.
    pub fn upsert_process(&mut self, address: &str, process: Process) -> CoreResult<bool> {
        let entity = self
            .by_window
            .get_mut(address)
            .ok_or_else(|| crate::error::CoreError::WindowNotFound {
                address: address.to_string(),
            })?;

        entity.process = Some(process.clone());
        self.by_process.insert(process.pid, address.to_string());
        Ok(true)
    }

    /// Record that an optimization was applied to a target.
    pub fn record_optimization(
        &mut self,
        target: &crate::types::OptimizationTarget,
        level: OptimizationLevel,
        state: OptimizationState,
        original: OriginalState,
    ) -> CoreResult<()> {
        let key = match target {
            crate::types::OptimizationTarget::Window(a) => a.clone(),
            crate::types::OptimizationTarget::Process(p) => p.to_string(),
            crate::types::OptimizationTarget::ProcessTree(p) => p.to_string(),
        };

        let applied = AppliedOptimization {
            target: target.clone(),
            level,
            state,
            original,
            applied_at: SystemTime::now(),
        };

        self.optimizations.insert(key.clone(), applied.clone());

        // Mark the owning window as optimized if addressable.
        if let crate::types::OptimizationTarget::Window(a) = target {
            if let Some(entity) = self.by_window.get_mut(a) {
                entity.optimized = true;
                entity.applied = Some(applied);
            }
        }

        Ok(())
    }

    /// Remove an applied optimization and mark the target as restoring.
    pub fn rollback(
        &mut self,
        target: &crate::types::OptimizationTarget,
    ) -> CoreResult<Option<OriginalState>> {
        let key = match target {
            crate::types::OptimizationTarget::Window(a) => a.clone(),
            crate::types::OptimizationTarget::Process(p) => p.to_string(),
            crate::types::OptimizationTarget::ProcessTree(p) => p.to_string(),
        };

        let removed = self.optimizations.remove(&key);
        if let Some(applied) = &removed {
            if let crate::types::OptimizationTarget::Window(a) = target {
                if let Some(entity) = self.by_window.get_mut(a) {
                    entity.optimized = false;
                    entity.applied = None;
                    entity.state = OptimizationState::Restoring;
                    entity.entered_at = SystemTime::now();
                }
            }
        }

        Ok(removed.map(|a| a.original))
    }

    /// Get the tracked entity for a window address, if any.
    pub fn get_window(&self, address: &str) -> Option<&TrackedEntity> {
        self.by_window.get(address)
    }

    /// Get the window address for a process pid, if known.
    pub fn address_for_process(&self, pid: u32) -> Option<&String> {
        self.by_process.get(&pid)
    }

    /// List all tracked window addresses.
    pub fn window_addresses(&self) -> Vec<&String> {
        self.by_window.keys().collect()
    }

    /// Reconcile against actual system state: remove entities whose window or
    /// process no longer exists.
    pub fn reconcile(
        &mut self,
        live_windows: &[Window],
        live_processes: &[Process],
    ) -> CoreResult<Vec<String>> {
        let live_addresses: Vec<String> = live_windows.iter().map(|w| w.address.clone()).collect();
        let live_pids: Vec<u32> = live_processes.iter().map(|p| p.pid).collect();

        let removed: Vec<String> = self
            .by_window
            .keys()
            .filter(|a| !live_addresses.contains(a))
            .cloned()
            .collect();

        for address in &removed {
            // Rollback any optimization on a removed window.
            let _ = self.rollback(&crate::types::OptimizationTarget::Window(address.clone()));
            self.by_window.remove(address);
        }

        // Clean up process index entries that no longer exist.
        self.by_process.retain(|pid, _| live_pids.contains(pid));

        Ok(removed)
    }

    /// Whether the given window's state should be escalated to Idle based on
    /// time in background and low activity.
    pub fn should_become_idle(&self, entity: &TrackedEntity, process: Option<&Process>) -> bool {
        if entity.state != OptimizationState::Background {
            return false;
        }
        let elapsed = entity.entered_at.elapsed().unwrap_or(Duration::ZERO);
        if elapsed < self.config.background_to_idle_delay {
            return false;
        }
        // Low CPU activity suggests idle.
        let low_cpu = process
            .map(|p| p.cpu_usage < self.config.idle_cpu_threshold)
            .unwrap_or(false);
        low_cpu
    }

    pub fn config(&self) -> &StateMachineConfig {
        &self.config
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::OptimizationLevel;

    #[test]
    fn window_transitions_to_background_and_idle() {
        let config = StateMachineConfig {
            background_to_idle_delay: Duration::from_secs(1),
            idle_cpu_threshold: 0.02,
            default_grace_period: Duration::from_secs(0),
        };
        let mut sm = StateMachine::new(config);

        let w = Window {
            address: "0x1".into(),
            title: None,
            class: None,
            workspace: "2".into(),
            monitor: None,
            pid: 100,
            visible: false,
            focused: false,
            floating: false,
            fullscreen: false,
            pinned: false,
            special: false,
            updated_at: SystemTime::now(),
        };
        assert!(sm.upsert_window(w.clone()).unwrap());
        let ent = sm.get_window("0x1").unwrap();
        assert_eq!(ent.state, OptimizationState::Background);

        // Advance time past idle threshold with low cpu.
        let mut proc = Process {
            pid: 100,
            ppid: 1,
            name: Some("test".into()),
            cmdline: vec![],
            cgroup_path: None,
            cpu_usage: 0.0,
            rss_bytes: 0,
            pss_bytes: None,
            important_background: false,
            updated_at: SystemTime::now(),
        };
        // Simulate time passing by setting entered_at in the past.
        let ent = sm.get_window("0x1").unwrap();
        // Directly test should_become_idle by backdating entered_at.
        let mut ent2 = ent.clone();
        ent2.entered_at = SystemTime::now() - Duration::from_secs(2);
        assert!(sm.should_become_idle(&ent2, Some(&proc)));
    }

    #[test]
    fn rollback_removes_optimization() {
        let mut sm = StateMachine::new(StateMachineConfig::default());
        let w = Window {
            address: "0x2".into(),
            title: None,
            class: None,
            workspace: "1".into(),
            monitor: Some("eDP-1".into()),
            pid: 200,
            visible: true,
            focused: false,
            floating: false,
            fullscreen: false,
            pinned: false,
            special: false,
            updated_at: SystemTime::now(),
        };
        sm.upsert_window(w).unwrap();

        let orig = OriginalState {
            target: crate::types::OptimizationTarget::Window("0x2".into()),
            level: OptimizationLevel::VisualIdle,
            original_cpu_weight: None,
            original_memory_high: None,
            adapter_state: None,
            applied_at: SystemTime::now(),
        };
        sm.record_optimization(
            &crate::types::OptimizationTarget::Window("0x2".into()),
            OptimizationLevel::VisualIdle,
            OptimizationState::Background,
            orig,
        )
        .unwrap();

        assert!(sm.get_window("0x2").unwrap().optimized);
        let restored = sm
            .rollback(&crate::types::OptimizationTarget::Window("0x2".into()))
            .unwrap()
            .unwrap();
        assert_eq!(restored.level, OptimizationLevel::VisualIdle);
        assert!(!sm.get_window("0x2").unwrap().optimized);
    }
}
