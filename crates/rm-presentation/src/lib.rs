//! Presentation engine: visual-idle detection and rendering adapters.
//!
//! Detects windows that are genuinely invisible (on an inactive workspace and
//! not visible on any monitor) and applies reversible visual-idle
//! optimizations. Restoration happens immediately when the window becomes
//! visible or active.
//!
//! The presentation engine does not assume it can universally control every
//! application's rendering loop. It uses the least invasive effective
//! mechanism: cgroup-based CPU scheduling reduction for background processes,
//! plus application-specific adapters where available.

use crate::adapters::{
    BrowserAdapter, CommunicationAdapter, DefaultAdapter, ElectronAdapter, IdeAdapter,
    MediaAdapter, RenderingAdapter, TerminalAdapter,
};
use rm_core::types::{Process, Window};
use std::collections::HashMap;

pub mod adapters;

/// Result of a visual-idle evaluation for a single window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VisualIdleDecision {
    /// The window should be visually idle (backgrounded, not visible).
    Apply,
    /// The window should not be visually idle (visible, active, or protected).
    Restore,
    /// The window is not eligible for visual-idle (pinned, special, etc.).
    Exempt,
}

/// Configuration for the presentation engine.
#[derive(Debug, Clone)]
pub struct PresentationConfig {
    /// How long a window must be backgrounded before visual-idle applies.
    pub background_delay_seconds: u64,
    /// Whether visual-idle is enabled at all.
    pub enabled: bool,
    /// Whether to restore visual-idle immediately on focus.
    pub restore_on_focus: bool,
}

impl Default for PresentationConfig {
    fn default() -> Self {
        Self {
            background_delay_seconds: 3,
            enabled: true,
            restore_on_focus: true,
        }
    }
}

/// The presentation engine. Tracks per-window visual-idle decisions and
/// coordinates applying/restoring rendering optimizations.
pub struct PresentationEngine {
    config: PresentationConfig,
    /// Window address -> visual-idle decision and applied state.
    decisions: HashMap<String, VisualIdleEntry>,
    /// Rendering adapters keyed by application class.
    adapters: HashMap<String, Box<dyn RenderingAdapter + Send + Sync>>,
}

#[derive(Debug, Clone)]
struct VisualIdleEntry {
    decision: VisualIdleDecision,
    entered_at: std::time::SystemTime,
    optimized: bool,
}

impl PresentationEngine {
    pub fn new(config: PresentationConfig) -> Self {
        let mut adapters: HashMap<String, Box<dyn RenderingAdapter + Send + Sync>> = HashMap::new();
        adapters.insert("default".to_string(), Box::new(DefaultAdapter));
        adapters.insert("browser".to_string(), Box::new(BrowserAdapter));
        adapters.insert("electron".to_string(), Box::new(ElectronAdapter));
        adapters.insert("ide".to_string(), Box::new(IdeAdapter));
        adapters.insert("terminal".to_string(), Box::new(TerminalAdapter));
        adapters.insert("media".to_string(), Box::new(MediaAdapter));
        adapters.insert("communication".to_string(), Box::new(CommunicationAdapter));

        Self {
            config,
            decisions: HashMap::new(),
            adapters,
        }
    }

    /// Evaluate a window and return the visual-idle decision.
    pub fn evaluate(&self, window: &Window, process: Option<&Process>) -> VisualIdleDecision {
        if !self.config.enabled {
            return VisualIdleDecision::Restore;
        }

        // Active or visible windows should not be visually idled.
        if window.focused || window.visible {
            return VisualIdleDecision::Restore;
        }

        // Pinned, special, floating, fullscreen windows are never optimized.
        if window.pinned || window.special || window.floating || window.fullscreen {
            return VisualIdleDecision::Exempt;
        }

        // The window is on an inactive workspace and not visible on any
        // monitor: it is genuinely backgrounded.
        if process.is_some_and(|p| p.important_background) {
            // Important background work (audio, downloads, compiles) should
            // still be visually idled (presentation only), but the process
            // itself must not be throttled. Visual-idle only affects
            // rendering, not the underlying workload.
            return VisualIdleDecision::Apply;
        }

        VisualIdleDecision::Apply
    }

    /// Update the engine's decisions based on the latest snapshot. Returns
    /// window addresses whose decision changed.
    pub fn reconcile(
        &mut self,
        windows: &[Window],
        processes: &[Process],
    ) -> Vec<(String, VisualIdleDecision)> {
        let mut changed: Vec<(String, VisualIdleDecision)> = Vec::new();

        for window in windows {
            let address = window.address.clone();
            let process = processes.iter().find(|p| p.pid == window.pid);
            let decision = self.evaluate(window, process);

            let existing = self.decisions.get(&address);
            let state_changed = existing.is_none_or(|e| e.decision != decision);

            if state_changed {
                self.decisions.insert(
                    address.clone(),
                    VisualIdleEntry {
                        decision,
                        entered_at: std::time::SystemTime::now(),
                        optimized: existing.is_some_and(|e| e.optimized),
                    },
                );
                changed.push((address, decision));
            }
        }

        // Remove decisions for windows that no longer exist.
        let live_addresses: Vec<String> = windows.iter().map(|w| w.address.clone()).collect();
        self.decisions.retain(|a, _| live_addresses.contains(a));

        changed
    }

    /// Whether a window should currently have visual-idle applied based on
    /// time in background and the configured delay.
    pub fn should_apply(&self, address: &str) -> Option<bool> {
        let entry = self.decisions.get(address)?;
        match entry.decision {
            VisualIdleDecision::Apply => {
                let elapsed = entry.entered_at.elapsed().unwrap_or_default();
                Some(elapsed.as_secs() >= self.config.background_delay_seconds)
            }
            VisualIdleDecision::Restore => Some(false),
            VisualIdleDecision::Exempt => Some(false),
        }
    }

    /// Get the adapter for a given application class name.
    pub fn adapter_for(&self, class: &str) -> &(dyn RenderingAdapter + Send + Sync) {
        self.adapters
            .get(class)
            .map(|a| a.as_ref())
            .unwrap_or_else(|| self.adapters.get("default").unwrap().as_ref())
    }
}

impl Default for PresentationEngine {
    fn default() -> Self {
        Self::new(PresentationConfig::default())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::SystemTime;

    fn test_window(address: &str, visible: bool, focused: bool, pinned: bool) -> Window {
        Window {
            address: address.to_string(),
            title: None,
            class: None,
            workspace: "2".to_string(),
            monitor: None,
            pid: 100,
            visible,
            focused,
            floating: false,
            fullscreen: false,
            pinned,
            special: false,
            updated_at: SystemTime::now(),
        }
    }

    #[test]
    fn visible_window_is_restore() {
        let engine = PresentationEngine::default();
        let w = test_window("0x1", true, false, false);
        assert_eq!(engine.evaluate(&w, None), VisualIdleDecision::Restore);
    }

    #[test]
    fn focused_window_is_restore() {
        let engine = PresentationEngine::default();
        let w = test_window("0x1", false, true, false);
        assert_eq!(engine.evaluate(&w, None), VisualIdleDecision::Restore);
    }

    #[test]
    fn pinned_window_is_exempt() {
        let engine = PresentationEngine::default();
        let w = test_window("0x1", false, false, true);
        assert_eq!(engine.evaluate(&w, None), VisualIdleDecision::Exempt);
    }

    #[test]
    fn background_invisible_window_is_apply() {
        let engine = PresentationEngine::default();
        let w = test_window("0x1", false, false, false);
        assert_eq!(engine.evaluate(&w, None), VisualIdleDecision::Apply);
    }

    #[test]
    fn disabled_means_restore() {
        let config = PresentationConfig {
            enabled: false,
            ..Default::default()
        };
        let engine = PresentationEngine::new(config);
        let w = test_window("0x1", false, false, false);
        assert_eq!(engine.evaluate(&w, None), VisualIdleDecision::Restore);
    }
}
