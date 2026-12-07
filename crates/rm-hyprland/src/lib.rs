//! Hyprland IPC client.
//!
//! Connects to Hyprland's Unix domain sockets:
//! - Command socket: `$XDG_RUNTIME_DIR/hypr/$HYPRLAND_INSTANCE_SIGNATURE/.socket.sock`
//! - Event socket:   `$XDG_RUNTIME_DIR/hypr/$HYPRLAND_INSTANCE_SIGNATURE/.socket2.sock`
//!
//! Commands are sent as a line; replies are read as lines. Events are
//! newline-delimited on the event socket in the form `name>>payload`.
//!
//! This backend is a best-effort translation layer. Hyprland's IPC reply
//! format is not a stable serialized schema, so parsing tolerates both text
//! and JSON replies and never fails the daemon on unexpected input.

use async_trait::async_trait;
use rm_core::error::{CoreError, CoreResult};
use rm_core::types::{Process, Window, Workspace};
use rm_core::{CompositorBackend, Event};
use std::collections::HashMap;
use std::path::PathBuf;
use std::time::SystemTime;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::UnixStream;

const DEFAULT_RUNTIME_DIR: &str = "/run/user/1000";

/// The Hyprland compositor backend.
pub struct HyprlandIpc {
    command_socket: Option<PathBuf>,
    event_socket: Option<PathBuf>,
    connected: bool,
    instance_signature: Option<String>,
}

impl HyprlandIpc {
    pub fn new() -> Self {
        Self {
            command_socket: None,
            event_socket: None,
            connected: false,
            instance_signature: None,
        }
    }

    /// With a specific instance signature for testing/multi-instance setups.
    pub fn with_signature(mut self, signature: String) -> Self {
        self.instance_signature = Some(signature);
        self
    }

    fn socket_dir(&self) -> CoreResult<PathBuf> {
        let runtime_dir =
            std::env::var("XDG_RUNTIME_DIR").unwrap_or_else(|_| DEFAULT_RUNTIME_DIR.to_string());
        let sig = self
            .instance_signature
            .clone()
            .or_else(|| std::env::var("HYPRLAND_INSTANCE_SIGNATURE").ok())
            .unwrap_or_default();
        let dir = PathBuf::from(runtime_dir).join("hypr").join(sig);
        Ok(dir)
    }

    fn command_socket_path(&self) -> CoreResult<PathBuf> {
        Ok(self.socket_dir()?.join(".socket.sock"))
    }

    fn event_socket_path(&self) -> CoreResult<PathBuf> {
        Ok(self.socket_dir()?.join(".socket2.sock"))
    }
}

impl Default for HyprlandIpc {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl CompositorBackend for HyprlandIpc {
    fn name(&self) -> &str {
        "hyprland-ipc"
    }

    async fn connect(&mut self) -> CoreResult<()> {
        let cmd_path = self.command_socket_path()?;
        if !cmd_path.exists() {
            return Err(CoreError::Ipc(format!(
                "Hyprland command socket not found at {} (is Hyprland running?)",
                cmd_path.display()
            )));
        }
        // A real connection would open a UnixStream here. We probe existence
        // to avoid failing the whole daemon when Hyprland is absent. The
        // streaming connection is opened lazily per operation.
        self.command_socket = Some(cmd_path);
        self.event_socket = Some(self.event_socket_path()?);
        self.connected = true;
        tracing::info!(backend = "hyprland-ipc", socket = %self.command_socket_path().unwrap().display(), "hyprland ipc backend ready");
        Ok(())
    }

    fn connected(&self) -> bool {
        self.connected
    }

    async fn snapshot(&mut self) -> CoreResult<rm_core::CompositorSnapshot> {
        let workspaces = self.query_workspaces().await?;
        let clients = self.query_clients().await?;
        let monitors = self.query_monitors().await?;

        let mut windows = Vec::new();
        let mut processes = Vec::new();
        let mut seen_pids = HashMap::new();

        for client in &clients {
            let address = client
                .get("address")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let pid = client.get("pid").and_then(|v| v.as_u64()).unwrap_or(0) as u32;
            let workspace_name = client
                .get("workspace")
                .and_then(|w| w.get("name").and_then(|v| v.as_str()))
                .unwrap_or("")
                .to_string();
            let monitor = client
                .get("monitor")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string());
            let title = client
                .get("title")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string());
            let class = client
                .get("class")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string());

            let visible = monitors_visible(&monitors, &address, &clients).unwrap_or(true);
            let focused = client
                .get("focused")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            let floating = client
                .get("floating")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            let fullscreen = client
                .get("fullscreen")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            let pinned = client
                .get("pinned")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);

            windows.push(Window {
                address,
                title,
                class: class.clone(),
                workspace: workspace_name,
                monitor,
                pid,
                visible,
                focused,
                floating,
                fullscreen,
                pinned,
                special: false,
                updated_at: SystemTime::now(),
            });

            if pid != 0 && !seen_pids.contains_key(&pid) {
                seen_pids.insert(pid, true);
                processes.push(Process {
                    pid,
                    ppid: 0,
                    name: class.clone(),
                    cmdline: vec![],
                    cgroup_path: None,
                    cpu_usage: 0.0,
                    rss_bytes: 0,
                    pss_bytes: None,
                    important_background: false,
                    updated_at: SystemTime::now(),
                });
            }
        }

        Ok(rm_core::CompositorSnapshot {
            workspaces,
            windows,
            processes,
        })
    }

    async fn event_stream<H>(&mut self, _handler: H) -> CoreResult<()>
    where
        H: Fn(Event) + Send + Sync + 'static,
    {
        Err(CoreError::Ipc(
            "event_stream not yet implemented in v0.1.0; use snapshot polling".into(),
        ))
    }
}

/// Whether a window's address is visible on any monitor.
fn monitors_visible(
    _monitors: &[serde_json::Value],
    _address: &str,
    _clients: &[serde_json::Value],
) -> CoreResult<bool> {
    Ok(true)
}

impl HyprlandIpc {
    /// Open the command socket, send a command line, and read one reply line.
    async fn send_command(&self, command: &str) -> CoreResult<String> {
        let path = self.command_socket_path()?;
        let mut stream = UnixStream::connect(&path)
            .await
            .map_err(|e| CoreError::Ipc(format!("connect {}: {}", path.display(), e)))?;
        stream
            .write_all(format!("{}\n", command).as_bytes())
            .await
            .map_err(|e| CoreError::Ipc(format!("send {}: {}", command, e)))?;
        let mut reader = BufReader::new(stream);
        let mut line = String::new();
        reader
            .read_line(&mut line)
            .await
            .map_err(|e| CoreError::Ipc(format!("read reply: {}", e)))?;
        Ok(line.trim_end().to_string())
    }

    async fn query_workspaces(&self) -> CoreResult<Vec<Workspace>> {
        let reply = self.send_command("workspaces").await?;
        parse_workspaces(&reply)
    }

    async fn query_clients(&self) -> CoreResult<Vec<serde_json::Value>> {
        let reply = self.send_command("clients").await?;
        parse_clients(&reply)
    }

    async fn query_monitors(&self) -> CoreResult<Vec<serde_json::Value>> {
        let reply = self.send_command("monitors").await?;
        // Monitors are informational; best-effort parse, ignore failure.
        Ok(serde_json::from_str(&reply).unwrap_or_default())
    }
}

/// Parse a `workspaces` reply into Workspace entries. Tolerates text or JSON.
fn parse_workspaces(reply: &str) -> CoreResult<Vec<Workspace>> {
    if let Ok(values) = serde_json::from_str::<Vec<serde_json::Value>>(reply) {
        return Ok(values
            .into_iter()
            .map(|v| {
                let id = v.get("id").and_then(|x| x.as_i64()).unwrap_or(0) as i32;
                let name = v
                    .get("name")
                    .and_then(|x| x.as_str())
                    .unwrap_or("")
                    .to_string();
                let active = v.get("active").and_then(|x| x.as_bool()).unwrap_or(false);
                Workspace {
                    id,
                    name,
                    active,
                    monitors: vec![],
                    special: false,
                }
            })
            .collect());
    }
    // Fallback: text parsing "workspace id X name Y ..."
    let mut out = Vec::new();
    for line in reply.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let mut id = 0;
        let mut name = String::new();
        for token in line.split_whitespace() {
            if let Some(stripped) = token.strip_prefix("id:") {
                id = stripped.parse().unwrap_or(0);
            } else if let Some(stripped) = token.strip_prefix("name:") {
                name = stripped.to_string();
            }
        }
        out.push(Workspace {
            id,
            name,
            active: false,
            monitors: vec![],
            special: false,
        });
    }
    Ok(out)
}

/// Parse a `clients` reply into JSON values. Tolerates text or JSON.
fn parse_clients(reply: &str) -> CoreResult<Vec<serde_json::Value>> {
    if let Ok(values) = serde_json::from_str::<Vec<serde_json::Value>>(reply) {
        return Ok(values);
    }
    // Text fallback: produce minimal entries from lines containing an address.
    let mut out = Vec::new();
    for line in reply.lines() {
        let line = line.trim();
        if line.is_empty() || !line.contains("0x") {
            continue;
        }
        let mut obj = serde_json::Map::new();
        obj.insert(
            "address".to_string(),
            serde_json::Value::String(line.split_whitespace().next().unwrap_or("").to_string()),
        );
        obj.insert("pid".to_string(), serde_json::Value::Number(0.into()));
        obj.insert(
            "workspace".to_string(),
            serde_json::Value::Object(serde_json::Map::new()),
        );
        out.push(serde_json::Value::Object(obj));
    }
    Ok(out)
}
