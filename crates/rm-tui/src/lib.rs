//! rustedMemory optional terminal user interface.
//!
//! A minimal Ratatui status dashboard that connects to the rustedMemory
//! daemon over its Unix domain socket, requests the current observed state,
//! and renders a live dashboard of workspaces, windows, processes, and
//! optimization states.
//!
//! The TUI is read-only: it observes and reports, never applies
//! optimizations, consistent with the conservative, observe-first design.

use anyhow::{Context, Result};
use ratatui::{
    layout::{Constraint, Direction, Layout},
    style::{Color, Modifier, Style},
    widgets::{Block, Borders, Paragraph, Row, Table},
};
use serde::Deserialize;
use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::time::Duration;

const DEFAULT_SOCKET: &str = "/run/user/1000/rm/daemon.sock";
pub const REFRESH_INTERVAL: Duration = Duration::from_secs(1);
const SOCKET_TIMEOUT: Duration = Duration::from_secs(2);

/// Response envelope returned by the daemon for the `status` command.
#[derive(Debug, Clone, Deserialize, Default)]
pub struct DaemonStatus {
    pub backend: String,
    pub backend_connected: bool,
    pub windows: Vec<WindowSummary>,
    pub processes: Vec<ProcessSummary>,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct WindowSummary {
    pub address: String,
    pub title: Option<String>,
    pub class: Option<String>,
    pub workspace: String,
    pub monitor: Option<String>,
    pub pid: u32,
    pub visible: bool,
    pub focused: bool,
    pub state: String,
    pub level: String,
    pub optimized: bool,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct ProcessSummary {
    pub pid: u32,
    pub name: Option<String>,
    pub cpu_usage: f64,
    pub rss_bytes: u64,
    pub state: String,
}

/// Application state rendered by the TUI.
pub struct TuiApp {
    pub socket_path: PathBuf,
    pub status: DaemonStatus,
    pub error: Option<String>,
}

impl TuiApp {
    pub fn new(socket_path: PathBuf) -> Self {
        Self {
            socket_path,
            status: DaemonStatus::default(),
            error: None,
        }
    }

    /// Fetch the latest status from the daemon over the Unix socket.
    pub fn refresh(&mut self) -> Result<()> {
        match self.fetch_status() {
            Ok(status) => {
                self.status = status;
                self.error = None;
            }
            Err(e) => {
                self.error = Some(format!("daemon unreachable: {}", e));
            }
        }
        Ok(())
    }

    fn fetch_status(&self) -> Result<DaemonStatus> {
        let mut stream = UnixStream::connect(&self.socket_path)
            .with_context(|| format!("connect to {}", self.socket_path.display()))?;
        stream
            .set_read_timeout(Some(SOCKET_TIMEOUT))
            .context("set socket read timeout")?;
        stream
            .set_write_timeout(Some(SOCKET_TIMEOUT))
            .context("set socket write timeout")?;

        stream
            .write_all(b"status\n")
            .context("send status request")?;

        let mut buf = String::new();
        stream
            .read_to_string(&mut buf)
            .context("read status response")?;

        let status: DaemonStatus = serde_json::from_str(buf.trim())
            .with_context(|| format!("parse daemon status: {}", buf))?;
        Ok(status)
    }

    /// Whether the daemon is reachable and reporting a connected backend.
    pub fn healthy(&self) -> bool {
        self.error.is_none() && self.status.backend_connected
    }
}

/// Render one frame of the dashboard.
pub fn render(f: &mut ratatui::Frame, app: &TuiApp) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3), // header
            Constraint::Length(3), // backend bar
            Constraint::Min(0),    // windows table
            Constraint::Min(0),    // processes panel
        ])
        .split(f.area());

    let header = Paragraph::new("rustedMemory - status dashboard (q to quit)")
        .block(Block::default().borders(Borders::ALL).title("rustedMemory"))
        .style(
            Style::default()
                .fg(Color::Cyan)
                .add_modifier(Modifier::BOLD),
        );
    f.render_widget(header, chunks[0]);

    // Backend status bar.
    let backend_text = if app.healthy() {
        format!(
            "backend: {} (connected) | {} windows | {} processes",
            app.status.backend,
            app.status.windows.len(),
            app.status.processes.len()
        )
    } else if let Some(err) = &app.error {
        format!("backend: disconnected - {}", err)
    } else {
        format!("backend: {} (not connected)", app.status.backend)
    };
    let backend_style = if app.healthy() {
        Style::default().fg(Color::Green)
    } else {
        Style::default().fg(Color::Red)
    };
    let backend_bar = Paragraph::new(backend_text)
        .block(Block::default().borders(Borders::ALL).title("backend"))
        .style(backend_style);
    f.render_widget(backend_bar, chunks[1]);

    // Windows table.
    let header_cells = [
        "address",
        "workspace",
        "pid",
        "visible",
        "focused",
        "state",
        "level",
        "opt",
    ];
    let rows: Vec<Row> = app
        .status
        .windows
        .iter()
        .map(|w| {
            let style = if w.optimized {
                Style::default().fg(Color::Yellow)
            } else if w.state == "active" {
                Style::default().fg(Color::Green)
            } else {
                Style::default()
            };
            // Owned cell strings so each cell is stored inside the Row and
            // outlives this closure.
            let cells: Vec<String> = vec![
                w.address.clone(),
                w.workspace.clone(),
                w.pid.to_string(),
                w.visible.to_string(),
                w.focused.to_string(),
                w.state.clone(),
                w.level.clone(),
                w.optimized.to_string(),
            ];
            Row::new(cells).style(style).height(1)
        })
        .collect();
    let widths = [
        Constraint::Length(14),
        Constraint::Length(16),
        Constraint::Length(6),
        Constraint::Length(9),
        Constraint::Length(9),
        Constraint::Length(12),
        Constraint::Length(14),
        Constraint::Length(5),
    ];
    let table = Table::new(rows, widths)
        .header(
            Row::new(header_cells)
                .style(Style::default().add_modifier(Modifier::BOLD))
                .bottom_margin(0),
        )
        .block(
            Block::default()
                .borders(Borders::ALL)
                .title(format!("windows ({})", app.status.windows.len())),
        );
    // Only render the table if the layout slice has room for at least a
    // header row plus one data row.
    if chunks[2].height > 3 {
        f.render_widget(table, chunks[2]);
    }

    // Processes panel.
    let proc_lines: Vec<String> = app
        .status
        .processes
        .iter()
        .take(12)
        .map(|p| {
            format!(
                "pid={} name={:?} cpu={:.1}% rss={} state={}",
                p.pid,
                p.name.as_deref().unwrap_or("?"),
                p.cpu_usage * 100.0,
                p.rss_bytes,
                p.state
            )
        })
        .collect();
    let proc_text = if proc_lines.is_empty() {
        "no processes observed".to_string()
    } else {
        proc_lines.join("\n")
    };
    let procs =
        Paragraph::new(proc_text).block(Block::default().borders(Borders::ALL).title("processes"));
    if chunks[3].height > 1 {
        f.render_widget(procs, chunks[3]);
    }
}

pub fn default_socket_path() -> PathBuf {
    PathBuf::from(DEFAULT_SOCKET)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_socket_path_is_absolute() {
        let path = default_socket_path();
        assert!(path.is_absolute());
    }

    #[test]
    fn healthy_defaults_to_false() {
        let app = TuiApp::new(PathBuf::from("/run/user/1000/rm/daemon.sock"));
        assert!(!app.healthy());
    }

    #[test]
    fn healthy_when_backend_connected_no_error() {
        let mut app = TuiApp::new(PathBuf::from("/run/user/1000/rm/daemon.sock"));
        app.status.backend_connected = true;
        assert!(app.healthy());
    }

    #[test]
    fn unhealthy_when_error_present() {
        let mut app = TuiApp::new(PathBuf::from("/run/user/1000/rm/daemon.sock"));
        app.status.backend_connected = true;
        app.error = Some("boom".to_string());
        assert!(!app.healthy());
    }
}
