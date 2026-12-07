//! Core error types for rustedMemory.
//!
//! Every error carries context so operators can understand what failed, why,
//! and whether it is safe to retry.

use thiserror::Error;

/// Top-level error type for the rustedMemory core.
#[derive(Error, Debug)]
pub enum CoreError {
    /// A configuration file could not be read or parsed.
    #[error("configuration error: {0}")]
    Config(String),

    /// A required field or value is missing from configuration.
    #[error("missing configuration: {0}")]
    MissingConfig(String),

    /// The Hyprland IPC socket could not be opened or a message could not be
    /// sent/received.
    #[error("ipc error: {0}")]
    Ipc(String),

    /// A process could not be found, inspected, or is no longer alive.
    #[error("process error (pid {pid}): {message}")]
    Process { pid: u32, message: String },

    /// A window reference does not correspond to a known window.
    #[error("window not found: {address}")]
    WindowNotFound { address: String },

    /// An optimization could not be applied because a precondition failed.
    #[error("optimization precondition failed: {0}")]
    Precondition(String),

    /// An optimization could not be rolled back.
    #[error("rollback failed: {0}")]
    Rollback(String),

    /// A required capability or permission is unavailable (e.g. cgroup write
    /// access needs elevated privileges).
    #[error("insufficient permission: {0}")]
    Permission(String),

    /// An internal inconsistency or invariant violation.
    #[error("internal error: {0}")]
    Internal(String),

    /// Wraps an underlying I/O error.
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),

    /// Wraps a TOML serialization/deserialization error.
    #[error("serialization error: {0}")]
    Serialization(#[from] toml::ser::Error),

    /// Wraps a serde_json error.
    #[error("json error: {0}")]
    Json(#[from] serde_json::Error),
}

pub type CoreResult<T> = Result<T, CoreError>;

impl CoreError {
    /// Whether this error represents a transient condition worth retrying.
    pub fn is_transient(&self) -> bool {
        matches!(
            self,
            CoreError::Ipc(_) | CoreError::Process { .. } | CoreError::Io(_)
        )
    }
}
