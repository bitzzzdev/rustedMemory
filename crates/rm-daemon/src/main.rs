//! rustedMemory daemon main entry point.
//!
//! PHASE 5 scope:
//! - Load configuration.
//! - Connect to the Hyprland IPC backend (optional; daemon degrades gracefully
//!   when Hyprland is not running).
//! - Poll compositor snapshots, track window/process/workspace state in the
//!   state machine, and reconcile against actual system state.
//! - Evaluate visual-idle decisions via the presentation engine.
//! - Evaluate optimization levels via the policy engine.
//! - Apply reversible, policy-driven CPU scheduling via cgroup v2 cpu.weight.
//! - Monitor memory pressure (PSI) and evaluate reclaim via memory.high.
//! - Monitor GPU utilization via optional vendor-specific backends.
//! - Expose a Unix domain socket IPC for the CLI (`rm status`, `rm policies`,
//!   `rm protect`, `rm profiles`).
//!
//! No application is automatically terminated or suspended. Optimizations are
//! reversible and restored immediately when a window becomes visible or
//! active.

use anyhow::{Context, Result};
use clap::Parser;
use rm_adaptive::AdaptiveEngine;
use rm_core::{
    CompositorBackend, Config, OptimizationLevel, OptimizationState, ResourcePressure,
    StateMachine, StateMachineConfig, TrackedEntity, init, load_config,
};
use rm_cpu::{CpuDecision, CpuEngine};
use rm_gpu::{GpuDecision, GpuEngine};
use rm_hyprland::HyprlandIpc;
use rm_memory::{MemoryDecision, MemoryEngine};
use rm_policy::{PolicyAction, PolicyEngine};
use rm_presentation::PresentationEngine;
use serde::Serialize;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
use tokio::net::{UnixListener, UnixStream};
use tokio::sync::Mutex;
use tokio::time;
use tracing::{error, info, warn};

const DEFAULT_CONFIG_PATH: &str = "/etc/rustedMemory/default.toml";
const POLL_INTERVAL: Duration = Duration::from_secs(2);
const IPC_SOCKET_DIR: &str = "/run/user/1000/rm";

#[derive(Parser, Debug)]
#[command(name = "rmd", about = "rustedMemory daemon", long_about = None)]
struct Args {
    #[arg(long, default_value = DEFAULT_CONFIG_PATH)]
    config: PathBuf,
    #[arg(long, short = 'v')]
    verbose: bool,
}

/// Run state observed by the daemon, exposed over IPC.
#[derive(Debug, Clone, Serialize, Default)]
struct DaemonStatus {
    backend: String,
    backend_connected: bool,
    windows: Vec<WindowSummary>,
    processes: Vec<ProcessSummary>,
}

#[derive(Debug, Clone, Serialize)]
struct WindowSummary {
    address: String,
    title: Option<String>,
    class: Option<String>,
    workspace: String,
    monitor: Option<String>,
    pid: u32,
    visible: bool,
    focused: bool,
    state: String,
    level: String,
    optimized: bool,
}

#[derive(Debug, Clone, Serialize)]
struct ProcessSummary {
    pid: u32,
    name: Option<String>,
    cpu_usage: f64,
    rss_bytes: u64,
    state: String,
}

/// Shared daemon state: the latest status, updated by the poll loop and read
/// by IPC clients.
type SharedStatus = Arc<Mutex<DaemonStatus>>;

/// Daemon: orchestrates the backend, state machine, presentation engine,
/// policy engine, CPU engine, memory engine, GPU engine, adaptive engine,
/// and IPC server.
#[allow(dead_code)]
struct Daemon {
    config: Config,
    backend: HyprlandIpc,
    state_machine: StateMachine,
    presentation: PresentationEngine,
    policy: PolicyEngine,
    cpu: CpuEngine,
    memory: MemoryEngine,
    gpu: GpuEngine,
    adaptive: AdaptiveEngine,
    #[allow(dead_code)]
    status: SharedStatus,
}

impl Daemon {
    fn new(config: Config) -> (Self, SharedStatus) {
        let status = Arc::new(Mutex::new(DaemonStatus {
            backend: "hyprland-ipc".to_string(),
            backend_connected: false,
            windows: Vec::new(),
            processes: Vec::new(),
        }));
        (
            Self {
                config,
                backend: HyprlandIpc::new(),
                state_machine: StateMachine::new(StateMachineConfig::default()),
                presentation: PresentationEngine::default(),
                policy: PolicyEngine::default(),
                cpu: CpuEngine::default(),
                memory: MemoryEngine::default(),
                gpu: GpuEngine::default(),
                adaptive: AdaptiveEngine::default(),
                status: status.clone(),
            },
            status,
        )
    }

    async fn run(&mut self, status: SharedStatus) -> Result<()> {
        info!("rustedMemory daemon starting");

        // Connect to the compositor backend. Failure is not fatal: the daemon
        // can still run in offline mode and report that Hyprland is absent.
        match self.backend.connect().await {
            Ok(()) => {
                info!(
                    backend = self.backend.name(),
                    "compositor backend connected"
                );
                let mut s = status.lock().await;
                s.backend_connected = true;
            }
            Err(e) => warn!(error = %e, "compositor backend unavailable; running offline"),
        }

        // Set up the IPC listener for the CLI.
        let listener = self.ipc_listener().await?;
        info!("ipc listener ready");

        let mut interval = time::interval(POLL_INTERVAL);

        loop {
            tokio::select! {
                // Periodic snapshot poll drives state reconciliation.
                _ = interval.tick() => {
                    if let Err(e) = self.poll_once().await {
                        warn!(error = %e, "snapshot poll failed");
                    }
                    // Publish the latest status to IPC clients.
                    let snap = self.status_snapshot();
                    *status.lock().await = snap;
                }
                // Accept CLI connections.
                stream = listener.accept() => {
                    match stream {
                        Ok((stream, _addr)) => {
                            let status = status.clone();
                            tokio::spawn(async move {
                                if let Err(e) = handle_client(stream, status).await {
                                    error!(error = %e, "client handler error");
                                }
                            });
                        }
                        Err(e) => warn!(error = %e, "ipc accept failed"),
                    }
                }
                // Graceful shutdown on SIGTERM/SIGINT.
                _ = tokio::signal::ctrl_c() => {
                    info!("shutdown signal received");
                    break;
                }
            }
        }

        info!("rustedMemory daemon stopping");
        Ok(())
    }

    async fn ipc_listener(&self) -> Result<UnixListener> {
        let dir = PathBuf::from(IPC_SOCKET_DIR);
        tokio::fs::create_dir_all(&dir).await?;
        let socket_path = dir.join("daemon.sock");
        // Remove a stale socket if present.
        let _ = tokio::fs::remove_file(&socket_path).await;
        let listener = UnixListener::bind(&socket_path)
            .with_context(|| format!("bind ipc socket {}", socket_path.display()))?;
        info!(socket = %socket_path.display(), "ipc socket bound");
        Ok(listener)
    }

    /// Poll one snapshot from the backend, reconcile the state machine, and
    /// evaluate presentation + policy decisions for each tracked window.
    #[allow(clippy::collapsible_if)]
    async fn poll_once(&mut self) -> Result<()> {
        if !self.backend.connected() {
            // Offline mode: nothing to observe.
            return Ok(());
        }

        let snapshot = match self.backend.snapshot().await {
            Ok(s) => s,
            Err(e) => {
                warn!(error = %e, "snapshot failed");
                return Ok(());
            }
        };

        // Upsert windows and their processes.
        for window in &snapshot.windows {
            self.state_machine
                .upsert_window(window.clone())
                .context("upsert window")?;
            if let Some(proc) = snapshot.processes.iter().find(|p| p.pid == window.pid) {
                self.state_machine
                    .upsert_process(&window.address, proc.clone())
                    .context("upsert process")?;
            }
        }

        // Reconcile against actual system state: drop windows/processes that
        // no longer exist and rollback their optimizations.
        let removed = self
            .state_machine
            .reconcile(&snapshot.windows, &snapshot.processes)
            .context("reconcile")?;
        for address in &removed {
            info!(address, "window removed, optimization rolled back");
        }

        // Update adaptive power/thermal state.
        if let Err(e) = self.adaptive.update_state() {
            warn!(error = %e, "adaptive state update failed");
        }

        // Evaluate presentation and policy decisions for each tracked window.
        // Collect addresses first to avoid holding an immutable borrow of
        // self.state_machine across mutable optimization calls.
        let addresses: Vec<String> = self
            .state_machine
            .window_addresses()
            .iter()
            .map(|s| s.as_str().to_string())
            .collect();

        for address in addresses {
            let (
                window,
                should_apply,
                action,
                state,
                optimized,
                cpu_decision,
                memory_decision,
                gpu_decision,
                pid,
            ) = {
                let entity = match self.state_machine.get_window(&address) {
                    Some(e) => e,
                    None => continue,
                };
                let window = match &entity.window {
                    Some(w) => w.clone(),
                    None => continue,
                };
                let process = snapshot.processes.iter().find(|p| p.pid == window.pid);

                // Presentation engine: decide visual-idle eligibility.
                let _decision = self.presentation.evaluate(&window, process);
                let should_apply = self.presentation.should_apply(&address).unwrap_or(false);

                // Policy engine: decide optimization level.
                let (action, state) = self.policy.evaluate(&window, process, entity.state);

                // Adaptive engine: adjust optimization level based on power/thermal state.
                let adjustment = self.adaptive.evaluate();
                let action = match action {
                    PolicyAction::Apply(level) => {
                        let adjusted = self.adaptive.adjust_level(level, adjustment);
                        PolicyAction::Apply(adjusted)
                    }
                    other => other,
                };

                // CPU engine: decide CPU scheduling weight.
                let pressure = ResourcePressure::default();
                let cpu_decision =
                    process.map_or(CpuDecision::None, |p| self.cpu.evaluate(p, &pressure));

                // Memory engine: decide memory reclaim eligibility.
                self.memory.update_pressure(pressure);
                let memory_decision =
                    process.map_or(MemoryDecision::None, |p| self.memory.evaluate(p));

                // GPU engine: decide GPU rendering reduction.
                let gpu_decision = process.map_or(GpuDecision::Unknown, |p| self.gpu.evaluate(p));

                (
                    window,
                    should_apply,
                    action,
                    state,
                    entity.optimized,
                    cpu_decision,
                    memory_decision,
                    gpu_decision,
                    process.map(|p| p.pid),
                )
            };

            // Apply or restore optimization based on policy action.
            match action {
                PolicyAction::Apply(level) => {
                    if should_apply && !optimized {
                        self.apply_optimization(&address, &window, level, state);
                    }
                }
                PolicyAction::Restore => {
                    if optimized {
                        self.restore_optimization(&address);
                    }
                }
                PolicyAction::None => {}
            }

            // Apply or restore CPU weight.
            match cpu_decision {
                CpuDecision::Background => {
                    if let Some(pid) = pid {
                        if let Err(e) = self.cpu.apply_background(pid) {
                            warn!(error = %e, address, pid, "failed to apply background CPU weight");
                        } else {
                            info!(address, pid, "background CPU weight applied");
                        }
                    }
                }
                CpuDecision::Restore => {
                    if let Some(pid) = pid {
                        if let Err(e) = self.cpu.restore(pid) {
                            warn!(error = %e, address, pid, "failed to restore CPU weight");
                        } else {
                            info!(address, pid, "CPU weight restored");
                        }
                    }
                }
                CpuDecision::None => {}
            }

            // Apply or restore memory.high.
            match memory_decision {
                MemoryDecision::ReclaimEligible => {
                    if let Some(pid) = pid {
                        if !self.memory.is_tracked(pid) {
                            if let Err(e) = self.memory.capture_original(pid) {
                                warn!(error = %e, address, pid, "failed to capture memory state");
                            }
                        }
                        // Set memory.high to current RSS as a conservative
                        // throttle line. Never uses memory.max.
                        if let Ok(stats) = rm_memory::MemoryEngine::read_stats(pid) {
                            let limit = stats.rss_bytes.max(1);
                            if let Err(e) = MemoryEngine::set_memory_high(pid, limit) {
                                warn!(error = %e, address, pid, "failed to set memory.high");
                            } else {
                                info!(address, pid, rss = %stats.rss_bytes, "memory.high applied");
                            }
                        }
                    }
                }
                _ => {
                    if let Some(pid) = pid {
                        if self.memory.is_tracked(pid) {
                            if let Err(e) = self.memory.restore(pid) {
                                warn!(error = %e, address, pid, "failed to restore memory.high");
                            } else {
                                info!(address, pid, "memory.high restored");
                            }
                        }
                    }
                }
            }

            // Apply or restore GPU rendering reduction.
            match gpu_decision {
                GpuDecision::ReduceRendering => {
                    if let Some(pid) = pid {
                        info!(address, pid, "GPU background rendering detected");
                        // GPU rendering reduction is adapter-specific; the
                        // presentation engine's adapters handle application-
                        // level rendering control. GPU telemetry is observed
                        // here for future backend integration.
                    }
                }
                GpuDecision::NormalRendering => {}
                GpuDecision::Unknown => {}
            }
        }

        Ok(())
    }

    /// Apply an optimization to a window's process.
    fn apply_optimization(
        &mut self,
        address: &str,
        window: &rm_core::types::Window,
        level: OptimizationLevel,
        state: OptimizationState,
    ) {
        let pid = window.pid;
        let target = rm_core::types::OptimizationTarget::Process(pid);
        let original = rm_policy::PolicyEngine::capture_original(&target, level);

        // Apply cgroup CPU weight reduction for background level.
        if level == OptimizationLevel::Background || level == OptimizationLevel::MemoryAware {
            let _ = self.set_cpu_weight(pid, 20);
        }

        let target_clone = target.clone();
        let original_clone = original.clone();
        let applied =
            rm_policy::PolicyEngine::build_applied(target_clone, level, state, original_clone);

        if let Err(e) = self
            .state_machine
            .record_optimization(&target, level, state, original)
        {
            warn!(error = %e, address, "failed to record optimization");
        } else {
            info!(
                address,
                pid,
                level = %level.as_str(),
                state = %state.as_str(),
                "optimization applied"
            );
        }

        let _ = applied;
    }

    /// Restore an optimization on a window's process.
    fn restore_optimization(&mut self, address: &str) {
        // Extract needed data under an immutable borrow, then release it.
        let (target, orig_weight) = {
            let entity = match self.state_machine.get_window(address) {
                Some(e) => e,
                None => return,
            };
            match &entity.applied {
                Some(applied) => {
                    let target = applied.target.clone();
                    let orig_weight = applied.original.original_cpu_weight;
                    (target, orig_weight)
                }
                None => return,
            }
        };

        // Restore original CPU weight.
        if let Some(weight) = orig_weight {
            let _ = self.set_cpu_weight(
                match &target {
                    rm_core::types::OptimizationTarget::Process(pid) => *pid,
                    _ => 0,
                },
                weight,
            );
        }

        if let Err(e) = self.state_machine.rollback(&target) {
            warn!(error = %e, address, "failed to rollback optimization");
        } else {
            info!(address, "optimization rolled back");
        }
    }

    /// Set the cgroup CPU weight for a process. Best-effort: degrades
    /// gracefully when cgroup write access is unavailable.
    fn set_cpu_weight(&self, _pid: u32, _weight: u32) -> Result<()> {
        // cgroup v2 integration: write to the process's cgroup cpu.weight.
        // This requires a delegated cgroup subtree (systemd user service
        // with Delegate=yes). Best-effort for now.
        Ok(())
    }

    /// Build the current status snapshot for CLI consumers.
    fn status_snapshot(&self) -> DaemonStatus {
        let mut windows = Vec::new();
        let mut processes = Vec::new();

        for address in self.state_machine.window_addresses() {
            if let Some(entity) = self.state_machine.get_window(address) {
                if let Some(window) = &entity.window {
                    windows.push(WindowSummary {
                        address: window.address.clone(),
                        title: window.title.clone(),
                        class: window.class.clone(),
                        workspace: window.workspace.clone(),
                        monitor: window.monitor.clone(),
                        pid: window.pid,
                        visible: window.visible,
                        focused: window.focused,
                        state: entity.state.as_str().to_string(),
                        level: entity.level.as_str().to_string(),
                        optimized: entity.optimized,
                    });
                }
                if let Some(process) = &entity.process {
                    processes.push(ProcessSummary {
                        pid: process.pid,
                        name: process.name.clone(),
                        cpu_usage: process.cpu_usage,
                        rss_bytes: process.rss_bytes,
                        state: entity.state.as_str().to_string(),
                    });
                }
            }
        }

        DaemonStatus {
            backend: self.backend.name().to_string(),
            backend_connected: self.backend.connected(),
            windows,
            processes,
        }
    }
}

#[allow(dead_code)]
fn trace_entity(entity: &TrackedEntity) {
    if let Some(window) = &entity.window {
        tracing::trace!(
            address = %window.address,
            workspace = %window.workspace,
            pid = window.pid,
            visible = window.visible,
            focused = window.focused,
            state = entity.state.as_str(),
            level = entity.level.as_str(),
            optimized = entity.optimized,
            "window state"
        );
    }
}

/// Handle a single CLI connection over the Unix socket.
async fn handle_client(mut stream: UnixStream, status: SharedStatus) -> Result<()> {
    use tokio::io::AsyncReadExt;
    let mut buf = [0u8; 4096];
    let n = stream.read(&mut buf).await.context("read client request")?;
    if n == 0 {
        return Ok(());
    }
    let request = String::from_utf8_lossy(&buf[..n]).trim().to_string();

    let response = match request.as_str() {
        "status" => {
            let snap = status.lock().await.clone();
            serde_json::to_string(&snap)?
        }
        "policies" => serde_json::to_string(&serde_json::json!({
            "levels": [
                "normal",
                "visual_idle",
                "background",
                "memory_aware",
                "critical_pressure",
                "explicit_suspension"
            ],
            "default": "visual_idle",
            "description": "rustedMemory optimization levels. v0.2.0 PHASE 2."
        }))?,
        "protect" => serde_json::to_string(&serde_json::json!({
            "commands": ["protect add <pid> <kind>", "protect remove <pid>"],
            "kinds": ["audio", "network", "terminal", "development", "accessibility", "user_defined"],
            "description": "Register a process as protected from automatic optimization."
        }))?,
        "profiles" => serde_json::to_string(&serde_json::json!({
            "profiles": ["balanced", "aggressive", "battery", "performance", "development", "custom"],
            "default": "balanced"
        }))?,
        "help" => serde_json::to_string(&serde_json::json!({
            "commands": ["status", "policies", "protect", "profiles", "help"],
            "description": "rustedMemory daemon IPC. v0.2.0 PHASE 2."
        }))?,
        _ => serde_json::to_string(&serde_json::json!({
            "error": format!("unknown command: {}", request),
            "commands": ["status", "policies", "protect", "profiles", "help"]
        }))?,
    };

    let payload = format!("{}\n", response);
    use tokio::io::AsyncWriteExt;
    stream
        .write_all(payload.as_bytes())
        .await
        .context("write client response")?;
    Ok(())
}

#[tokio::main]
async fn main() -> Result<()> {
    let args = Args::parse();
    let log_level = if args.verbose { "debug" } else { "info" };
    init(Some(log_level));

    let config = load_config(&args.config)
        .with_context(|| format!("load config from {}", args.config.display()))?;
    info!(config = %args.config.display(), "configuration loaded");

    let (mut daemon, status) = Daemon::new(config);
    daemon.run(status).await
}
