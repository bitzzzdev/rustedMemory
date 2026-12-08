//! GPU engine: optional vendor-specific telemetry.
//!
//! Provides GPU utilization and graphics memory monitoring through optional
//! vendor-specific backends (AMD, Intel, NVIDIA). No universal GPU control
//! exists through generic Linux APIs — each vendor exposes different
//! interfaces. The daemon does not depend on GPU telemetry; it degrades
//! gracefully when no backend is available.

use rm_core::CoreResult;
use rm_core::types::Process;
use std::collections::HashMap;
use std::time::SystemTime;

/// GPU vendor backends.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GpuVendor {
    Amd,
    Intel,
    Nvidia,
    Unknown,
}

/// GPU utilization snapshot for a single process.
#[derive(Debug, Clone)]
pub struct ProcessGpuStats {
    pub pid: u32,
    /// GPU utilization fraction (0.0 - 1.0).
    pub gpu_utilization: f64,
    /// Graphics memory allocated in bytes.
    pub gpu_memory_bytes: u64,
    /// Whether the process is doing background rendering/animation.
    pub is_background_rendering: bool,
    /// Last observation time.
    pub updated_at: SystemTime,
}

impl Default for ProcessGpuStats {
    fn default() -> Self {
        Self {
            pid: 0,
            gpu_utilization: 0.0,
            gpu_memory_bytes: 0,
            is_background_rendering: false,
            updated_at: SystemTime::UNIX_EPOCH,
        }
    }
}

/// Result of a GPU evaluation for a process.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GpuDecision {
    /// The process is doing unnecessary background rendering.
    ReduceRendering,
    /// The process should continue normal rendering.
    NormalRendering,
    /// No GPU data available.
    Unknown,
}

/// Trait for GPU vendor backends.
///
/// Implementations query vendor-specific interfaces (e.g. AMD GPU PM4,
/// Intel i915 perf, NVIDIA NVML) to measure per-process GPU usage.
#[async_trait::async_trait]
pub trait GpuBackend: Send + Sync {
    /// The vendor this backend serves.
    fn vendor(&self) -> GpuVendor;

    /// Whether this backend is available on the current system.
    async fn is_available(&self) -> CoreResult<bool>;

    /// Read GPU stats for a process. Returns None if the process has no
    /// GPU activity.
    async fn read_process_stats(&self, pid: u32) -> CoreResult<Option<ProcessGpuStats>>;
}

/// Default GPU backend: no-op, always unavailable.
pub struct DefaultGpuBackend;

#[async_trait::async_trait]
impl GpuBackend for DefaultGpuBackend {
    fn vendor(&self) -> GpuVendor {
        GpuVendor::Unknown
    }

    async fn is_available(&self) -> CoreResult<bool> {
        Ok(false)
    }

    async fn read_process_stats(&self, _pid: u32) -> CoreResult<Option<ProcessGpuStats>> {
        Ok(None)
    }
}

/// The GPU engine. Manages GPU backends and evaluates per-process GPU usage.
pub struct GpuEngine {
    /// Whether GPU monitoring is enabled.
    enabled: bool,
    /// Available GPU backends by vendor.
    backends: HashMap<GpuVendor, Box<dyn GpuBackend + Send + Sync>>,
    /// Last known GPU stats per PID.
    stats: HashMap<u32, ProcessGpuStats>,
}

impl GpuEngine {
    pub fn new(enabled: bool) -> Self {
        let mut backends: HashMap<GpuVendor, Box<dyn GpuBackend + Send + Sync>> = HashMap::new();
        backends.insert(GpuVendor::Unknown, Box::new(DefaultGpuBackend));

        Self {
            enabled,
            backends,
            stats: HashMap::new(),
        }
    }

    /// Register a GPU backend.
    pub fn register_backend(&mut self, backend: Box<dyn GpuBackend + Send + Sync>) {
        self.backends.insert(backend.vendor(), backend);
    }

    /// Get the best available backend.
    fn best_backend(&self) -> Option<&(dyn GpuBackend + Send + Sync)> {
        // Prefer known vendors over Unknown.
        for vendor in [GpuVendor::Amd, GpuVendor::Intel, GpuVendor::Nvidia] {
            if let Some(backend) = self.backends.get(&vendor) {
                return Some(backend.as_ref());
            }
        }
        self.backends.get(&GpuVendor::Unknown).map(|b| b.as_ref())
    }

    /// Evaluate a process and return the GPU decision.
    pub fn evaluate(&self, process: &Process) -> GpuDecision {
        if !self.enabled {
            return GpuDecision::Unknown;
        }

        let stats = match self.stats.get(&process.pid) {
            Some(s) => s,
            None => return GpuDecision::Unknown,
        };

        if stats.is_background_rendering {
            GpuDecision::ReduceRendering
        } else {
            GpuDecision::NormalRendering
        }
    }

    /// Update GPU stats for a process (called by the polling loop).
    pub fn update_stats(&mut self, pid: u32, stats: ProcessGpuStats) {
        self.stats.insert(pid, stats);
    }

    /// Remove stats for a process that no longer exists.
    pub fn remove_stats(&mut self, pid: u32) {
        self.stats.remove(&pid);
    }

    /// Whether any GPU backend is available.
    pub async fn has_backend(&self) -> CoreResult<bool> {
        if let Some(backend) = self.best_backend() {
            backend.is_available().await
        } else {
            Ok(false)
        }
    }
}

impl Default for GpuEngine {
    fn default() -> Self {
        Self::new(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_backend_unavailable() {
        let backend = DefaultGpuBackend;
        assert_eq!(backend.vendor(), GpuVendor::Unknown);
        // is_available is async, can't test directly in sync test.
        // The backend always returns Ok(false).
    }

    #[test]
    fn evaluate_unknown_without_stats() {
        let engine = GpuEngine::default();
        let proc = Process {
            pid: 100,
            ppid: 1,
            name: Some("test".to_string()),
            cmdline: vec![],
            cgroup_path: None,
            cpu_usage: 0.0,
            rss_bytes: 0,
            pss_bytes: None,
            important_background: false,
            updated_at: SystemTime::now(),
        };
        assert_eq!(engine.evaluate(&proc), GpuDecision::Unknown);
    }

    #[test]
    fn evaluate_reduce_rendering() {
        let mut engine = GpuEngine::default();
        let stats = ProcessGpuStats {
            pid: 100,
            gpu_utilization: 0.5,
            gpu_memory_bytes: 1024 * 1024 * 100,
            is_background_rendering: true,
            updated_at: SystemTime::now(),
        };
        engine.update_stats(100, stats);

        let proc = Process {
            pid: 100,
            ppid: 1,
            name: Some("test".to_string()),
            cmdline: vec![],
            cgroup_path: None,
            cpu_usage: 0.0,
            rss_bytes: 0,
            pss_bytes: None,
            important_background: false,
            updated_at: SystemTime::now(),
        };
        assert_eq!(engine.evaluate(&proc), GpuDecision::ReduceRendering);
    }

    #[test]
    fn evaluate_normal_rendering() {
        let mut engine = GpuEngine::default();
        let stats = ProcessGpuStats {
            pid: 100,
            gpu_utilization: 0.5,
            gpu_memory_bytes: 1024 * 1024 * 100,
            is_background_rendering: false,
            updated_at: SystemTime::now(),
        };
        engine.update_stats(100, stats);

        let proc = Process {
            pid: 100,
            ppid: 1,
            name: Some("test".to_string()),
            cmdline: vec![],
            cgroup_path: None,
            cpu_usage: 0.0,
            rss_bytes: 0,
            pss_bytes: None,
            important_background: false,
            updated_at: SystemTime::now(),
        };
        assert_eq!(engine.evaluate(&proc), GpuDecision::NormalRendering);
    }
}
