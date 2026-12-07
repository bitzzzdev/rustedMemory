//! Core domain types for rustedMemory.
//!
//! These types describe windows, workspaces, processes, optimization state,
//! and applied policies. They are intentionally compositor-agnostic so the
//! core daemon can be tested without a running Hyprland instance.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::time::{Duration, SystemTime};

/// The application lifecycle state machine.
///
/// Transitions are event-driven (workspace switch, focus change, process
/// exit, pressure signal). The state is always reconcilable against the
/// actual system state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[repr(u8)]
pub enum OptimizationState {
    /// Focused application receiving input.
    Active = 0,
    /// Visible on a monitor but not focused.
    Visible = 1,
    /// On an inactive workspace and not visible on any monitor.
    Background = 2,
    /// Background for a configurable duration with low activity.
    Idle = 3,
    /// Eligible background application selected for optimization under actual
    /// system pressure.
    Pressure = 4,
    /// Explicitly protected workload (audio, SSH, compiler, etc.).
    Protected = 5,
    /// Excluded from optimization by user configuration.
    Exempt = 6,
    /// Returning to normal operation after an optimization is removed.
    Restoring = 7,
}

impl OptimizationState {
    pub fn as_str(self) -> &'static str {
        match self {
            OptimizationState::Active => "active",
            OptimizationState::Visible => "visible",
            OptimizationState::Background => "background",
            OptimizationState::Idle => "idle",
            OptimizationState::Pressure => "pressure",
            OptimizationState::Protected => "protected",
            OptimizationState::Exempt => "exempt",
            OptimizationState::Restoring => "restoring",
        }
    }
}

/// Graduated optimization levels. Higher levels apply stronger controls only
/// with stricter safeguards.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[repr(u8)]
pub enum OptimizationLevel {
    /// No optimization.
    Normal = 0,
    /// Reduce unnecessary visual updates.
    VisualIdle = 1,
    /// Safe, reversible CPU scheduling adjustments.
    Background = 2,
    /// Measured memory pressure and reclaimability determine memory optimization.
    MemoryAware = 3,
    /// Stronger controls only on eligible workloads with strict safeguards.
    CriticalPressure = 4,
    /// User-authorized suspension of explicitly selected processes. Never automatic.
    ExplicitSuspension = 5,
}

impl OptimizationLevel {
    pub fn as_str(self) -> &'static str {
        match self {
            OptimizationLevel::Normal => "normal",
            OptimizationLevel::VisualIdle => "visual_idle",
            OptimizationLevel::Background => "background",
            OptimizationLevel::MemoryAware => "memory_aware",
            OptimizationLevel::CriticalPressure => "critical_pressure",
            OptimizationLevel::ExplicitSuspension => "explicit_suspension",
        }
    }

    pub fn from_u8(value: u8) -> Option<Self> {
        match value {
            0 => Some(OptimizationLevel::Normal),
            1 => Some(OptimizationLevel::VisualIdle),
            2 => Some(OptimizationLevel::Background),
            3 => Some(OptimizationLevel::MemoryAware),
            4 => Some(OptimizationLevel::CriticalPressure),
            5 => Some(OptimizationLevel::ExplicitSuspension),
            _ => None,
        }
    }
}

/// Classification of an application for adapter and policy selection.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ApplicationClass {
    Browser,
    Electron,
    Ide,
    Media,
    Communication,
    Terminal,
    FileManager,
    ImageEditor,
    Unknown,
}

impl Default for ApplicationClass {
    fn default() -> Self {
        ApplicationClass::Unknown
    }
}

impl std::fmt::Display for ApplicationClass {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ApplicationClass::Browser => write!(f, "browser"),
            ApplicationClass::Electron => write!(f, "electron"),
            ApplicationClass::Ide => write!(f, "ide"),
            ApplicationClass::Media => write!(f, "media"),
            ApplicationClass::Communication => write!(f, "communication"),
            ApplicationClass::Terminal => write!(f, "terminal"),
            ApplicationClass::FileManager => write!(f, "file_manager"),
            ApplicationClass::ImageEditor => write!(f, "image_editor"),
            ApplicationClass::Unknown => write!(f, "unknown"),
        }
    }
}

/// A window discovered by the workspace engine.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Window {
    /// Compositor-assigned address (unique while the window exists).
    pub address: String,
    /// Human-readable title.
    pub title: Option<String>,
    /// WM class / application id.
    pub class: Option<String>,
    /// Workspace the window is assigned to.
    pub workspace: String,
    /// Monitor the window is displayed on (None if not visible).
    pub monitor: Option<String>,
    /// Process owning the window.
    pub pid: u32,
    /// Whether the window is visible on at least one monitor.
    pub visible: bool,
    /// Whether the window is focused.
    pub focused: bool,
    /// Floating window.
    pub floating: bool,
    /// Fullscreen window.
    pub fullscreen: bool,
    /// Pinned window (visible across workspaces).
    pub pinned: bool,
    /// Special workspace window (e.g. dropdown terminal).
    pub special: bool,
    /// Last state transition time.
    pub updated_at: SystemTime,
}

impl Window {
    /// Whether this window must never be optimized (pinned, special,
    /// floating, fullscreen, or visible on another monitor).
    pub fn is_protected_by_visibility(&self) -> bool {
        self.pinned || self.special || self.fullscreen || self.visible
    }
}

/// A workspace tracked by the engine.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Workspace {
    pub id: i32,
    pub name: String,
    /// Whether this is the active workspace on its monitor.
    pub active: bool,
    /// Monitors displaying this workspace.
    pub monitors: Vec<String>,
    /// Whether it is a special workspace.
    pub special: bool,
}

/// A discovered process with its tree relationship.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Process {
    pub pid: u32,
    pub ppid: u32,
    pub name: Option<String>,
    pub cmdline: Vec<String>,
    /// cgroup v2 path (e.g. /user.slice/user-1000.slice/scope).
    pub cgroup_path: Option<String>,
    /// Current CPU usage fraction (0.0 - 1.0), refreshed by the monitor.
    pub cpu_usage: f64,
    /// Resident set size in bytes.
    pub rss_bytes: u64,
    /// Proportional set size in bytes (shared memory accounted proportionally).
    pub pss_bytes: Option<u64>,
    /// Whether the process is known to be doing important background work
    /// (audio, network, downloads, compiles, etc.).
    pub important_background: bool,
    /// Last observation time.
    pub updated_at: SystemTime,
}

impl Default for Process {
    fn default() -> Self {
        Self {
            pid: 0,
            ppid: 0,
            name: None,
            cmdline: Vec::new(),
            cgroup_path: None,
            cpu_usage: 0.0,
            rss_bytes: 0,
            pss_bytes: None,
            important_background: false,
            updated_at: SystemTime::UNIX_EPOCH,
        }
    }
}

/// A process tree rooted at a window-owning process.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ProcessTree {
    pub root: Process,
    pub children: Vec<ProcessTree>,
}

/// Snapshot of system-wide resource pressure signals.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ResourcePressure {
    pub cpu_psi_some: Option<f64>,
    pub cpu_psi_full: Option<f64>,
    pub memory_psi_some: Option<f64>,
    pub memory_psi_full: Option<f64>,
    pub io_psi_some: Option<f64>,
    pub io_psi_full: Option<f64>,
    pub memory_available_bytes: Option<u64>,
    pub swap_used_bytes: Option<u64>,
}

impl ResourcePressure {
    /// Whether memory is under meaningful pressure (not just high utilization).
    pub fn memory_pressured(&self) -> bool {
        self.memory_psi_some.unwrap_or(0.0) > 0.0
            || self.memory_psi_full.unwrap_or(0.0) > 0.0
    }

    /// Whether CPU is under meaningful pressure.
    pub fn cpu_pressured(&self) -> bool {
        self.cpu_psi_some.unwrap_or(0.0) > 0.0
    }
}

/// Captured original state of an applied optimization, used for rollback.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OriginalState {
    pub target: OptimizationTarget,
    /// Optimization level that was applied.
    pub level: OptimizationLevel,
    /// Original cgroup cpu.weight, if changed.
    pub original_cpu_weight: Option<u32>,
    /// Original memory.high, if changed.
    pub original_memory_high: Option<u64>,
    /// Opaque adapter-specific state for restoration.
    pub adapter_state: Option<serde_json::Value>,
    pub applied_at: SystemTime,
}

/// What an optimization applies to: a window, a process, or a process tree.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", content = "id")]
pub enum OptimizationTarget {
    Window(String),
    Process(u32),
    ProcessTree(u32),
}

/// Record that an optimization is currently applied.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppliedOptimization {
    pub target: OptimizationTarget,
    pub level: OptimizationLevel,
    pub state: OptimizationState,
    pub original: OriginalState,
    pub applied_at: SystemTime,
}

/// Classification hints produced by an adapter about a specific application.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ApplicationHints {
    /// Whether the application plays audio that must not be interrupted.
    pub protects_audio: bool,
    /// Whether the application maintains network connections.
    pub protects_network: bool,
    /// Whether the application is a terminal/SSH workload.
    pub protects_terminal: bool,
    /// Whether the application is a development workload (compiler, LSP).
    pub protects_development: bool,
    /// Whether the adapter supports visual-idle optimization.
    pub supports_visual_idle: bool,
    /// Whether the adapter supports CPU scheduling optimization.
    pub supports_cpu: bool,
    /// Whether the adapter supports memory optimization.
    pub supports_memory: bool,
}

/// Application classification result from an adapter.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ApplicationClassification {
    pub class: ApplicationClass,
    pub hints: ApplicationHints,
    /// Human-readable reason for the classification.
    pub reason: Option<String>,
}
