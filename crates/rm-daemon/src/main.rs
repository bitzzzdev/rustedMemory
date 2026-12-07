//! rustedMemory daemon main entry point.
//!
//! PHASE 1 scope:
//! - Load configuration.
//! - Connect to the Hyprland IPC backend (optional; daemon degrades gracefully
//!   when Hyprland is not running).
//! - Poll compositor snapshots, track window/process/workspace state in the
//!   state machine, and reconcile against actual system state.
//! - Expose a Unix domain socket IPC for the CLI (`rm status`, etc.).
//!
//! No optimizations are applied in PHASE 1. The daemon observes and reports
//! only, consistent with the conservative default and the rule that no
//! application is automatically terminated or suspended.

use anyhow::{Context, Result};
use clap::Parser;
use rm_core::{
    init, load_config, CompositorBackend, Config, Event, OptimizationLevel, OptimizationState,
    StateMachine, StateMachineConfig, TrackedEntity,
};
use rm_hyprland::HyprlandIpc;
use serde::Serialize;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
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

/// Daemon: orchestrates the backend, state machine, and IPC server.
struct Daemon {
    config: Config,
    backend: HyprlandIpc,
    state_machine: StateMachine,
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
                info!(backend = self.backend.name(), "compositor backend connected");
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

    /// Poll one snapshot from the backend and reconcile the state machine.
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

        for address in self.state_machine.window_addresses() {
            if let Some(entity) = self.state_machine.get_window(address) {
                trace_entity(entity);
            }
        }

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
    let n = stream
        .read(&mut buf)
        .await
        .context("read client request")?;
    if n == 0 {
        return Ok(());
    }
    let request = String::from_utf8_lossy(&buf[..n]).trim().to_string();

    let response = match request.as_str() {
        "status" => {
            let snap = status.lock().await.clone();
            serde_json::to_string(&snap)?
        }
        "help" => {
            serde_json::to_string(&serde_json::json!({
                "commands": ["status", "help"],
                "description": "rustedMemory daemon IPC. v0.1.0 observe-only."
            }))?
        }
        _ => serde_json::to_string(&serde_json::json!({
            "error": format!("unknown command: {}", request),
            "commands": ["status", "help"]
        }))?,
    };

    let payload = format!("{}\n", response);
    use tokio::io::AsyncWriteExt;
    stream.write_all(payload.as_bytes()).await.context("write client response")?;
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
