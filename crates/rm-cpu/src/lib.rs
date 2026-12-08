//! CPU engine: cgroup v2 cpu.weight management.
//!
//! Reduces CPU scheduling priority for background processes by lowering
//! cgroup v2 cpu.weight. cpu.weight is a proportional share that only matters
//! under contention — when the CPU is idle, any group can use all of it. This
//! makes it safe for background workloads: important work (compiles, servers,
//! downloads) still runs when CPU is available, but yields to foreground apps
//! under contention.
//!
//! Never uses cpu.max (hard quota) by default, as that would starve background
//! work even when the CPU is idle.

use rm_core::types::{Process, ResourcePressure};
use rm_core::{CoreError, CoreResult};
use std::collections::HashMap;
use std::path::Path;
use std::time::SystemTime;

/// Result of a CPU weight evaluation for a process.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CpuDecision {
    /// Lower CPU weight to the background value.
    Background,
    /// Restore the original CPU weight.
    Restore,
    /// No change needed.
    None,
}

/// Captured cgroup CPU state for rollback.
#[derive(Debug, Clone)]
pub struct CpuOriginalState {
    pub pid: u32,
    pub original_cpu_weight: Option<u32>,
    pub cgroup_path: Option<String>,
    pub captured_at: SystemTime,
}

/// The CPU engine. Manages cgroup v2 cpu.weight for background processes.
pub struct CpuEngine {
    /// Background cpu.weight (1-10000, default 100). Lower = less CPU under
    /// contention.
    background_weight: u32,
    /// Whether CPU optimization is enabled.
    enabled: bool,
    /// Tracked CPU state per PID.
    tracked: HashMap<u32, CpuOriginalState>,
}

impl CpuEngine {
    pub fn new(background_weight: u32, enabled: bool) -> Self {
        Self {
            background_weight,
            enabled,
            tracked: HashMap::new(),
        }
    }

    /// Evaluate a process and return the CPU decision.
    pub fn evaluate(&self, process: &Process, pressure: &ResourcePressure) -> CpuDecision {
        if !self.enabled {
            return CpuDecision::None;
        }

        // Important background work should not be CPU-throttled.
        if process.important_background {
            return CpuDecision::None;
        }

        // If CPU is under pressure, background processes should yield.
        if pressure.cpu_pressured() {
            return CpuDecision::Background;
        }

        // If we've already lowered this process, keep it lowered.
        if self.tracked.contains_key(&process.pid) {
            return CpuDecision::Background;
        }

        CpuDecision::None
    }

    /// Read the current cpu.weight for a process's cgroup.
    pub fn read_cpu_weight(pid: u32) -> CoreResult<Option<u32>> {
        let cgroup_path = Self::cgroup_path_for_pid(pid)?;
        let cpu_weight_path = cgroup_path.join("cpu.weight");
        let contents = std::fs::read_to_string(&cpu_weight_path).map_err(CoreError::Io)?;
        let weight: u32 = contents
            .trim()
            .parse::<u32>()
            .map_err(|e| CoreError::Io(std::io::Error::new(std::io::ErrorKind::InvalidData, e)))?;
        Ok(Some(weight))
    }

    /// Set the cpu.weight for a process's cgroup. Best-effort.
    pub fn set_cpu_weight(pid: u32, weight: u32) -> CoreResult<()> {
        let cgroup_path = Self::cgroup_path_for_pid(pid)?;
        let cpu_weight_path = cgroup_path.join("cpu.weight");
        std::fs::write(&cpu_weight_path, format!("{}\n", weight)).map_err(CoreError::Io)?;
        Ok(())
    }

    /// Get the cgroup v2 path for a process by reading /proc/PID/cgroup.
    fn cgroup_path_for_pid(pid: u32) -> CoreResult<std::path::PathBuf> {
        let cgroup_file = format!("/proc/{}/cgroup", pid);
        let contents = std::fs::read_to_string(&cgroup_file).map_err(CoreError::Io)?;
        // Find the last line with "0::/path" format (cgroup v2 unified hierarchy).
        for line in contents.lines() {
            let parts: Vec<&str> = line.splitn(3, ':').collect();
            if parts.len() == 3 && parts[1] == "0" {
                return Ok(Path::new("/sys/fs/cgroup").join(parts[2]));
            }
        }
        Err(CoreError::Process {
            pid,
            message: "could not determine cgroup v2 path".to_string(),
        })
    }

    /// Capture the original CPU weight for a process before applying changes.
    pub fn capture_original(&mut self, pid: u32) -> CoreResult<CpuOriginalState> {
        let cgroup_path = Self::cgroup_path_for_pid(pid)?;
        let cpu_weight_path = cgroup_path.join("cpu.weight");
        let contents = std::fs::read_to_string(&cpu_weight_path).map_err(CoreError::Io)?;
        let original_cpu_weight: Option<u32> = contents.trim().parse().ok();

        let state = CpuOriginalState {
            pid,
            original_cpu_weight,
            cgroup_path: cgroup_path.to_str().map(|s| s.to_string()),
            captured_at: SystemTime::now(),
        };

        self.tracked.insert(pid, state.clone());
        Ok(state)
    }

    /// Apply background CPU weight to a process.
    pub fn apply_background(&mut self, pid: u32) -> CoreResult<CpuOriginalState> {
        // Capture original state if not already tracked.
        if !self.tracked.contains_key(&pid) {
            self.capture_original(pid)?;
        }

        Self::set_cpu_weight(pid, self.background_weight)?;

        Ok(self.tracked.get(&pid).cloned().unwrap_or(CpuOriginalState {
            pid,
            original_cpu_weight: None,
            cgroup_path: None,
            captured_at: SystemTime::now(),
        }))
    }

    /// Restore the original CPU weight for a process.
    pub fn restore(&mut self, pid: u32) -> CoreResult<Option<CpuOriginalState>> {
        let state = self.tracked.remove(&pid);
        if let Some(s) = &state
            && let Some(weight) = s.original_cpu_weight
        {
            Self::set_cpu_weight(pid, weight)?;
        }
        Ok(state)
    }

    /// Whether a PID is currently tracked (has had CPU weight changed).
    pub fn is_tracked(&self, pid: u32) -> bool {
        self.tracked.contains_key(&pid)
    }

    /// Get the cgroup path for a tracked PID.
    pub fn cgroup_path(&self, pid: u32) -> Option<&String> {
        self.tracked.get(&pid).and_then(|s| s.cgroup_path.as_ref())
    }
}

impl Default for CpuEngine {
    fn default() -> Self {
        Self::new(20, true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rm_core::types::{Process, ResourcePressure};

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
            updated_at: std::time::SystemTime::now(),
        }
    }

    #[test]
    fn important_background_returns_none() {
        let engine = CpuEngine::default();
        let proc = test_process(100, true);
        let pressure = ResourcePressure::default();
        assert_eq!(engine.evaluate(&proc, &pressure), CpuDecision::None);
    }

    #[test]
    fn cpu_pressure_returns_background() {
        let engine = CpuEngine::default();
        let proc = test_process(100, false);
        let pressure = rm_core::ResourcePressure {
            cpu_psi_some: Some(0.5),
            ..Default::default()
        };
        assert_eq!(engine.evaluate(&proc, &pressure), CpuDecision::Background);
    }

    #[test]
    fn no_pressure_returns_none() {
        let engine = CpuEngine::default();
        let proc = test_process(100, false);
        let pressure = ResourcePressure::default();
        assert_eq!(engine.evaluate(&proc, &pressure), CpuDecision::None);
    }

    #[test]
    fn already_tracked_stays_background() {
        let mut engine = CpuEngine::default();
        let proc = test_process(100, false);
        engine.tracked.insert(
            100,
            CpuOriginalState {
                pid: 100,
                original_cpu_weight: Some(100),
                cgroup_path: Some("/sys/fs/cgroup/user.slice".to_string()),
                captured_at: std::time::SystemTime::now(),
            },
        );
        let pressure = ResourcePressure::default();
        assert_eq!(engine.evaluate(&proc, &pressure), CpuDecision::Background);
    }

    #[test]
    fn disabled_returns_none() {
        let engine = CpuEngine::new(20, false);
        let proc = test_process(100, false);
        let pressure = rm_core::ResourcePressure {
            cpu_psi_some: Some(0.5),
            ..Default::default()
        };
        assert_eq!(engine.evaluate(&proc, &pressure), CpuDecision::None);
    }
}
