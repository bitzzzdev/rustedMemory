//! Compositor backend abstraction.
//!
//! The core daemon depends only on this trait. Concrete backends (Hyprland
//! IPC, and later other compositors) implement it. This keeps the daemon
//! testable without a running compositor and makes adding new backends
//! additive rather than invasive.

use crate::CoreResult;
use crate::types::{Process, Window, Workspace};
use async_trait::async_trait;

/// A source of window, workspace, and process information from a compositor.
///
/// Implementations connect to a compositor's IPC mechanism (Hyprland socket,
/// Wayland registry, etc.) and translate compositor-specific events into the
/// common domain types in `crate::types`.
#[async_trait]
pub trait CompositorBackend: Send + Sync {
    /// Human-readable name of the backend (e.g. "hyprland-ipc").
    fn name(&self) -> &str;

    /// Connect to the compositor. Returns an error if the compositor is not
    /// running or the socket is unavailable.
    async fn connect(&mut self) -> CoreResult<()>;

    /// Whether the backend is currently connected.
    fn connected(&self) -> bool;

    /// Fetch the full current state: workspaces, windows, and processes.
    async fn snapshot(&mut self) -> CoreResult<CompositorSnapshot>;

    /// Subscribe to compositor events and drive them into the provided
    /// handler. This runs until the connection closes or an error occurs.
    async fn event_stream<H>(&mut self, handler: H) -> CoreResult<()>
    where
        H: Fn(Event) + Send + Sync + 'static;
}

/// A point-in-time snapshot of compositor state.
#[derive(Debug, Clone, Default)]
pub struct CompositorSnapshot {
    pub workspaces: Vec<Workspace>,
    pub windows: Vec<Window>,
    /// Processes associated with windows (one per window-owning pid).
    pub processes: Vec<Process>,
}

/// An event emitted by the compositor.
#[derive(Debug, Clone)]
pub enum Event {
    /// The active workspace changed.
    WorkspaceChanged { workspace: String },
    /// A window was created.
    WindowCreated { window: Window },
    /// A window was destroyed.
    WindowDestroyed { address: String },
    /// A window moved to another workspace or monitor.
    WindowMoved { address: String },
    /// The active window changed.
    ActiveWindowChanged { address: Option<String> },
    /// A window's visibility changed (shown/hidden across monitors).
    WindowVisibilityChanged { address: String, visible: bool },
    /// A generic, unparsed event for forward compatibility.
    Other { name: String, payload: String },
}
