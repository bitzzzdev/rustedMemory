//! Policy engine: optimization levels, protection rules, and profiles.
//!
//! Evaluates which optimization level applies to each tracked entity based
//! on system pressure, application classification, and protection rules.
//! Every policy has preconditions, applicability checks, original-state
//! capture, application, verification, rollback, and logging.

use rm_core::types::{
    AppliedOptimization, OptimizationLevel, OptimizationState, OriginalState, Process,
    ResourcePressure, Window,
};
use std::collections::HashMap;
use std::time::SystemTime;

/// The result of a policy evaluation for a single entity.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PolicyAction {
    /// Apply the given optimization level.
    Apply(OptimizationLevel),
    /// Restore the entity to normal operation.
    Restore,
    /// No change needed.
    None,
}

/// A protection rule. Protected entities are never automatically optimized.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProtectionKind {
    Audio,
    Network,
    Terminal,
    Development,
    Accessibility,
    UserDefined,
}

/// Configuration for the policy engine.
#[derive(Debug, Clone)]
pub struct PolicyConfig {
    /// Default optimization level when no pressure is detected.
    pub default_level: OptimizationLevel,
    /// Level to apply under memory pressure.
    pub memory_pressure_level: OptimizationLevel,
    /// Level to apply under CPU pressure.
    pub cpu_pressure_level: OptimizationLevel,
    /// Whether protection rules are enforced.
    pub enforce_protection: bool,
}

impl Default for PolicyConfig {
    fn default() -> Self {
        Self {
            default_level: OptimizationLevel::VisualIdle,
            memory_pressure_level: OptimizationLevel::MemoryAware,
            cpu_pressure_level: OptimizationLevel::Background,
            enforce_protection: true,
        }
    }
}

/// The policy engine. Evaluates optimization levels and protection status.
pub struct PolicyEngine {
    config: PolicyConfig,
    /// Protected PIDs (user-defined or detected).
    protected_pids: HashMap<u32, ProtectionKind>,
    /// Last evaluated pressure state.
    last_pressure: ResourcePressure,
}

impl PolicyEngine {
    pub fn new(config: PolicyConfig) -> Self {
        Self {
            config,
            protected_pids: HashMap::new(),
            last_pressure: ResourcePressure::default(),
        }
    }

    /// Register a PID as protected for a given reason.
    pub fn protect(&mut self, pid: u32, kind: ProtectionKind) {
        self.protected_pids.insert(pid, kind);
    }

    /// Remove protection from a PID.
    pub fn unprotect(&mut self, pid: u32) {
        self.protected_pids.remove(&pid);
    }

    /// Whether a PID is protected from automatic optimization.
    pub fn is_protected(&self, pid: u32) -> bool {
        self.protected_pids.contains_key(&pid)
    }

    /// Update the observed system pressure.
    pub fn update_pressure(&mut self, pressure: ResourcePressure) {
        self.last_pressure = pressure;
    }

    /// Evaluate the policy action for a window/process pair.
    ///
    /// Returns the action to take and the optimization state the entity
    /// should be in.
    pub fn evaluate(
        &self,
        window: &Window,
        process: Option<&Process>,
        presentation_state: OptimizationState,
    ) -> (PolicyAction, OptimizationState) {
        let pid = window.pid;

        // Protected-by-visibility windows are never optimized.
        if window.is_protected_by_visibility() {
            return (PolicyAction::Restore, OptimizationState::Visible);
        }

        // Explicitly protected workloads are never optimized.
        if self.config.enforce_protection && self.is_protected(pid) {
            return (PolicyAction::Restore, OptimizationState::Protected);
        }

        // Process-level protection hints.
        if let Some(proc) = process
            && self.config.enforce_protection
            && proc.important_background
        {
            // Important background work should not be CPU-throttled, but
            // may still be visually idled (presentation only).
            return (
                PolicyAction::Apply(OptimizationLevel::VisualIdle),
                OptimizationState::Background,
            );
        }

        // Determine the applicable level based on pressure.
        let level = if self.last_pressure.memory_pressured() {
            self.config.memory_pressure_level
        } else if self.last_pressure.cpu_pressured() {
            self.config.cpu_pressure_level
        } else {
            self.config.default_level
        };

        // Match the presentation state to a policy action.
        match presentation_state {
            OptimizationState::Active | OptimizationState::Visible => {
                (PolicyAction::Restore, OptimizationState::Visible)
            }
            OptimizationState::Background | OptimizationState::Idle => {
                (PolicyAction::Apply(level), presentation_state)
            }
            OptimizationState::Pressure => (
                PolicyAction::Apply(self.config.memory_pressure_level),
                OptimizationState::Pressure,
            ),
            OptimizationState::Protected | OptimizationState::Exempt => {
                (PolicyAction::Restore, presentation_state)
            }
            OptimizationState::Restoring => (PolicyAction::Restore, OptimizationState::Restoring),
        }
    }

    /// Capture original state for an optimization target before applying.
    pub fn capture_original(
        target: &rm_core::types::OptimizationTarget,
        level: OptimizationLevel,
    ) -> OriginalState {
        OriginalState {
            target: target.clone(),
            level,
            original_cpu_weight: None,
            original_memory_high: None,
            adapter_state: None,
            applied_at: SystemTime::now(),
        }
    }

    /// Build an AppliedOptimization record.
    pub fn build_applied(
        target: rm_core::types::OptimizationTarget,
        level: OptimizationLevel,
        state: OptimizationState,
        original: OriginalState,
    ) -> AppliedOptimization {
        AppliedOptimization {
            target,
            level,
            state,
            original,
            applied_at: SystemTime::now(),
        }
    }
}

impl Default for PolicyEngine {
    fn default() -> Self {
        Self::new(PolicyConfig::default())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rm_core::types::OptimizationTarget;

    fn test_window(pid: u32, visible: bool, focused: bool) -> Window {
        Window {
            address: format!("0x{pid:x}"),
            title: None,
            class: None,
            workspace: "2".to_string(),
            monitor: None,
            pid,
            visible,
            focused,
            floating: false,
            fullscreen: false,
            pinned: false,
            special: false,
            updated_at: SystemTime::now(),
        }
    }

    fn test_process(pid: u32, important_background: bool) -> Process {
        Process {
            pid,
            ppid: 1,
            name: Some("test".to_string()),
            cmdline: vec![],
            cgroup_path: None,
            cpu_usage: 0.0,
            rss_bytes: 0,
            pss_bytes: None,
            important_background,
            updated_at: SystemTime::now(),
        }
    }

    #[test]
    fn visible_window_restores() {
        let engine = PolicyEngine::default();
        let w = test_window(100, true, false);
        let (action, state) = engine.evaluate(&w, None, OptimizationState::Background);
        assert_eq!(action, PolicyAction::Restore);
        assert_eq!(state, OptimizationState::Visible);
    }

    #[test]
    fn background_window_applies_visual_idle() {
        let engine = PolicyEngine::default();
        let w = test_window(100, false, false);
        let (action, state) = engine.evaluate(&w, None, OptimizationState::Background);
        assert_eq!(action, PolicyAction::Apply(OptimizationLevel::VisualIdle));
        assert_eq!(state, OptimizationState::Background);
    }

    #[test]
    fn protected_process_is_not_optimized() {
        let mut engine = PolicyEngine::default();
        engine.protect(200, ProtectionKind::Audio);
        let w = test_window(200, false, false);
        let proc = test_process(200, false);
        let (action, state) = engine.evaluate(&w, Some(&proc), OptimizationState::Background);
        assert_eq!(action, PolicyAction::Restore);
        assert_eq!(state, OptimizationState::Protected);
    }

    #[test]
    fn memory_pressure_raises_level() {
        let mut engine = PolicyEngine::default();
        let pressure = rm_core::ResourcePressure {
            memory_psi_some: Some(0.5),
            ..Default::default()
        };
        engine.update_pressure(pressure);
        let w = test_window(100, false, false);
        let (action, _) = engine.evaluate(&w, None, OptimizationState::Background);
        assert_eq!(action, PolicyAction::Apply(OptimizationLevel::MemoryAware));
    }

    #[test]
    fn capture_original_records_level() {
        let target = OptimizationTarget::Window("0x1".to_string());
        let orig = PolicyEngine::capture_original(&target, OptimizationLevel::VisualIdle);
        assert_eq!(orig.level, OptimizationLevel::VisualIdle);
        match (&orig.target, &target) {
            (OptimizationTarget::Window(a), OptimizationTarget::Window(b)) => {
                assert_eq!(a, b);
            }
            _ => panic!("target mismatch"),
        }
    }
}
