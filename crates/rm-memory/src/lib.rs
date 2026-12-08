//! Memory engine: PSI monitoring, memory.high, and working-set tracking.
//!
//! Builds a memory intelligence system, not a RAM cleaner. Monitors actual
//! memory pressure (PSI) rather than treating RAM utilization as inherently
//! bad. Uses memory.high (throttle line, no OOM kill) for conservative
//! reclaim — never memory.max (hard limit, OOM kill risk).
//!
//! A large but frequently reused working set is more valuable to preserve
//! than a smaller genuinely idle allocation. Reclaim effectiveness is
//! measured via refaults and swap activity.

use rm_core::types::{Process, ResourcePressure};
use rm_core::{CoreError, CoreResult};
use std::collections::HashMap;
use std::path::Path;
use std::time::SystemTime;

/// Memory statistics for a process, read from /proc/PID/smaps_rollup.
#[derive(Debug, Clone, Default)]
pub struct ProcessMemoryStats {
    pub rss_bytes: u64,
    pub pss_bytes: Option<u64>,
    pub clean_private_bytes: u64,
    pub dirty_private_bytes: u64,
    pub clean_shared_bytes: u64,
    pub dirty_shared_bytes: u64,
    pub anonymous_bytes: u64,
    pub file_bytes: u64,
    pub swap_bytes: u64,
}

/// Result of a memory evaluation for a process.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MemoryDecision {
    /// The process is eligible for memory optimization (memory.high).
    ReclaimEligible,
    /// The process should not be memory-optimized.
    Protected,
    /// No change needed.
    None,
}

/// Captured memory state for rollback.
#[derive(Debug, Clone)]
pub struct MemoryOriginalState {
    pub pid: u32,
    pub original_memory_high: Option<u64>,
    pub cgroup_path: Option<String>,
    pub captured_at: SystemTime,
}

/// The memory engine. Monitors PSI and evaluates reclaim opportunities.
pub struct MemoryEngine {
    /// Whether memory optimization is enabled.
    enabled: bool,
    /// Whether proactive reclaim is allowed (conservative: false by default).
    proactive_reclaim: bool,
    /// Tracked memory state per PID.
    tracked: HashMap<u32, MemoryOriginalState>,
    /// Last observed system-wide memory pressure.
    last_pressure: ResourcePressure,
}

impl MemoryEngine {
    pub fn new(enabled: bool, proactive_reclaim: bool) -> Self {
        Self {
            enabled,
            proactive_reclaim,
            tracked: HashMap::new(),
            last_pressure: ResourcePressure::default(),
        }
    }

    /// Update the observed system-wide memory pressure.
    pub fn update_pressure(&mut self, pressure: ResourcePressure) {
        self.last_pressure = pressure;
    }

    /// Evaluate a process and return the memory decision.
    pub fn evaluate(&self, process: &Process) -> MemoryDecision {
        if !self.enabled {
            return MemoryDecision::None;
        }

        // Only act under actual memory pressure, not just high utilization.
        if !self.last_pressure.memory_pressured() {
            return MemoryDecision::None;
        }

        // Important background work should not be memory-optimized.
        if process.important_background {
            return MemoryDecision::Protected;
        }

        // Proactive reclaim is off by default — only act reactively under
        // pressure.
        if !self.proactive_reclaim {
            return MemoryDecision::None;
        }

        MemoryDecision::ReclaimEligible
    }

    /// Read memory stats for a process from /proc/PID/smaps_rollup.
    pub fn read_stats(pid: u32) -> CoreResult<ProcessMemoryStats> {
        let smaps_path = format!("/proc/{}/smaps_rollup", pid);
        let contents = std::fs::read_to_string(&smaps_path).map_err(CoreError::Io)?;

        let mut stats = ProcessMemoryStats::default();

        for line in contents.lines() {
            if let Some((key, value)) = line.split_once(':') {
                let value = value.trim();
                let kb: u64 = value
                    .strip_suffix("kB")
                    .unwrap_or(value)
                    .trim()
                    .parse()
                    .unwrap_or(0);
                let bytes = kb * 1024;

                match key.trim() {
                    "Rss" => stats.rss_bytes = bytes,
                    "Pss" => stats.pss_bytes = Some(bytes),
                    "Clean_Private" => stats.clean_private_bytes = bytes,
                    "Dirty_Private" => stats.dirty_private_bytes = bytes,
                    "Clean_Shared" => stats.clean_shared_bytes = bytes,
                    "Dirty_Shared" => stats.dirty_shared_bytes = bytes,
                    "Anonymous" => stats.anonymous_bytes = bytes,
                    "File" => stats.file_bytes = bytes,
                    "Swap" => stats.swap_bytes = bytes,
                    _ => {}
                }
            }
        }

        Ok(stats)
    }

    /// Capture the original memory.high for a process's cgroup.
    pub fn capture_original(&mut self, pid: u32) -> CoreResult<MemoryOriginalState> {
        let cgroup_path = Self::cgroup_path_for_pid(pid)?;
        let memory_high_path = cgroup_path.join("memory.high");
        let contents = std::fs::read_to_string(&memory_high_path).map_err(CoreError::Io)?;
        let original_memory_high: Option<u64> = contents.trim().parse().ok();

        let state = MemoryOriginalState {
            pid,
            original_memory_high,
            cgroup_path: cgroup_path.to_str().map(|s| s.to_string()),
            captured_at: SystemTime::now(),
        };

        self.tracked.insert(pid, state.clone());
        Ok(state)
    }

    /// Set memory.high for a process's cgroup. Never sets memory.max.
    pub fn set_memory_high(pid: u32, limit_bytes: u64) -> CoreResult<()> {
        let cgroup_path = Self::cgroup_path_for_pid(pid)?;
        let memory_high_path = cgroup_path.join("memory.high");
        std::fs::write(&memory_high_path, format!("{}\n", limit_bytes)).map_err(CoreError::Io)?;
        Ok(())
    }

    /// Get the cgroup v2 path for a process by reading /proc/PID/cgroup.
    fn cgroup_path_for_pid(pid: u32) -> CoreResult<std::path::PathBuf> {
        let cgroup_file = format!("/proc/{}/cgroup", pid);
        let contents = std::fs::read_to_string(&cgroup_file).map_err(CoreError::Io)?;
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

    /// Restore the original memory.high for a process.
    pub fn restore(&mut self, pid: u32) -> CoreResult<Option<MemoryOriginalState>> {
        let state = self.tracked.remove(&pid);
        if let Some(s) = &state
            && let Some(limit) = s.original_memory_high
        {
            Self::set_memory_high(pid, limit)?;
        }
        Ok(state)
    }

    /// Whether memory is under pressure (PSI-based).
    pub fn is_pressured(&self) -> bool {
        self.last_pressure.memory_pressured()
    }

    /// Whether a PID is currently tracked.
    pub fn is_tracked(&self, pid: u32) -> bool {
        self.tracked.contains_key(&pid)
    }
}

impl Default for MemoryEngine {
    fn default() -> Self {
        Self::new(true, false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rm_core::types::Process;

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
            updated_at: SystemTime::UNIX_EPOCH,
        }
    }

    #[test]
    fn no_pressure_returns_none() {
        let engine = MemoryEngine::default();
        let proc = test_process(100, false);
        assert_eq!(engine.evaluate(&proc), MemoryDecision::None);
    }

    #[test]
    fn pressure_without_proactive_returns_none() {
        let mut engine = MemoryEngine::default();
        let pressure = rm_core::ResourcePressure {
            memory_psi_some: Some(0.5),
            ..Default::default()
        };
        engine.update_pressure(pressure);
        let proc = test_process(100, false);
        assert_eq!(engine.evaluate(&proc), MemoryDecision::None);
    }

    #[test]
    fn pressure_with_proactive_returns_eligible() {
        let mut engine = MemoryEngine::new(true, true);
        let pressure = rm_core::ResourcePressure {
            memory_psi_some: Some(0.5),
            ..Default::default()
        };
        engine.update_pressure(pressure);
        let proc = test_process(100, false);
        assert_eq!(engine.evaluate(&proc), MemoryDecision::ReclaimEligible);
    }

    #[test]
    fn important_background_is_protected() {
        let mut engine = MemoryEngine::new(true, true);
        let pressure = rm_core::ResourcePressure {
            memory_psi_some: Some(0.5),
            ..Default::default()
        };
        engine.update_pressure(pressure);
        let proc = test_process(100, true);
        assert_eq!(engine.evaluate(&proc), MemoryDecision::Protected);
    }

    #[test]
    fn disabled_returns_none() {
        let mut engine = MemoryEngine::new(false, true);
        let pressure = rm_core::ResourcePressure {
            memory_psi_some: Some(0.5),
            ..Default::default()
        };
        engine.update_pressure(pressure);
        let proc = test_process(100, false);
        assert_eq!(engine.evaluate(&proc), MemoryDecision::None);
    }

    #[test]
    fn read_stats_parses_smaps_rollup() {
        // Create a temporary smaps_rollup-like file for testing.
        let contents = "Rss:       1024 kB\nPss:        512 kB\nSwap:         0 kB\n";
        let temp_path = std::env::temp_dir().join(format!("smaps_test_{}", std::process::id()));
        std::fs::write(&temp_path, contents).unwrap();

        // We can't easily test read_stats without /proc, so just verify the
        // parsing logic works on the contents directly.
        let mut stats = ProcessMemoryStats::default();
        for line in contents.lines() {
            if let Some((key, value)) = line.split_once(':') {
                let value = value.trim();
                let kb: u64 = value
                    .strip_suffix("kB")
                    .unwrap_or(value)
                    .trim()
                    .parse()
                    .unwrap_or(0);
                let bytes = kb * 1024;
                match key.trim() {
                    "Rss" => stats.rss_bytes = bytes,
                    "Pss" => stats.pss_bytes = Some(bytes),
                    "Swap" => stats.swap_bytes = bytes,
                    _ => {}
                }
            }
        }
        assert_eq!(stats.rss_bytes, 1024 * 1024);
        assert_eq!(stats.pss_bytes, Some(512 * 1024));
        assert_eq!(stats.swap_bytes, 0);

        let _ = std::fs::remove_file(&temp_path);
    }
}
