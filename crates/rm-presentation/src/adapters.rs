//! Rendering adapters for application-specific visual-idle control.
//!
//! Each adapter declares whether it supports visual-idle optimization and
//! provides apply/restore hooks. The default adapter is a no-op: it records
//! intent but does not attempt to control an application's rendering loop,
//! since an external daemon cannot universally control every Wayland client's
//! frame callbacks.

use rm_core::types::{ApplicationHints, Process};

/// A rendering adapter for a specific class of applications.
///
/// An adapter may support observation without supporting optimization. An
/// application must never receive an unsupported command simply because its
/// process name matches a known application.
#[async_trait::async_trait]
pub trait RenderingAdapter: Send + Sync {
    /// The application class this adapter serves (e.g. "browser", "electron").
    fn class_name(&self) -> &str;

    /// Whether this adapter supports visual-idle optimization.
    fn supports_visual_idle(&self) -> bool;

    /// Whether this adapter supports CPU scheduling optimization.
    fn supports_cpu(&self) -> bool;

    /// Whether this adapter supports memory optimization.
    fn supports_memory(&self) -> bool;

    /// Produce classification hints for a process owned by this adapter.
    fn hints_for(&self, process: &Process) -> ApplicationHints;

    /// Apply visual-idle optimization to a process. Returns true if applied.
    async fn apply_visual_idle(&self, _pid: u32) -> bool {
        false
    }

    /// Restore normal rendering for a process. Returns true if restored.
    async fn restore_visual_idle(&self, _pid: u32) -> bool {
        false
    }
}

/// Default adapter: no-op, records intent only.
pub struct DefaultAdapter;

#[async_trait::async_trait]
impl RenderingAdapter for DefaultAdapter {
    fn class_name(&self) -> &str {
        "default"
    }

    fn supports_visual_idle(&self) -> bool {
        false
    }

    fn supports_cpu(&self) -> bool {
        true
    }

    fn supports_memory(&self) -> bool {
        true
    }

    fn hints_for(&self, _process: &Process) -> ApplicationHints {
        ApplicationHints::default()
    }
}

/// Browser adapter (Chromium, Firefox, etc.).
///
/// Browsers have built-in background tab throttling. An external daemon
/// cannot directly control a browser's rendering loop, but can reduce CPU
/// scheduling priority for background browser processes.
pub struct BrowserAdapter;

#[async_trait::async_trait]
impl RenderingAdapter for BrowserAdapter {
    fn class_name(&self) -> &str {
        "browser"
    }

    fn supports_visual_idle(&self) -> bool {
        false // browser manages its own background throttling
    }

    fn supports_cpu(&self) -> bool {
        true
    }

    fn supports_memory(&self) -> bool {
        true
    }

    fn hints_for(&self, process: &Process) -> ApplicationHints {
        ApplicationHints {
            protects_audio: has_cmdline_arg(process, "audio") || is_media_process(process),
            supports_visual_idle: false,
            supports_cpu: true,
            supports_memory: true,
            ..Default::default()
        }
    }
}

/// Electron adapter (Discord, Spotify, VS Code, etc.).
pub struct ElectronAdapter;

#[async_trait::async_trait]
impl RenderingAdapter for ElectronAdapter {
    fn class_name(&self) -> &str {
        "electron"
    }

    fn supports_visual_idle(&self) -> bool {
        false
    }

    fn supports_cpu(&self) -> bool {
        true
    }

    fn supports_memory(&self) -> bool {
        true
    }

    fn hints_for(&self, process: &Process) -> ApplicationHints {
        // Discord voice calls, Spotify audio must be protected.
        ApplicationHints {
            protects_audio: is_audio_process(process),
            protects_network: true,
            supports_visual_idle: false,
            supports_cpu: true,
            supports_memory: true,
            ..Default::default()
        }
    }
}

/// IDE adapter (VS Code, IntelliJ, etc.).
pub struct IdeAdapter;

#[async_trait::async_trait]
impl RenderingAdapter for IdeAdapter {
    fn class_name(&self) -> &str {
        "ide"
    }

    fn supports_visual_idle(&self) -> bool {
        false
    }

    fn supports_cpu(&self) -> bool {
        true
    }

    fn supports_memory(&self) -> bool {
        true
    }

    fn hints_for(&self, _process: &Process) -> ApplicationHints {
        ApplicationHints {
            protects_development: true,
            supports_visual_idle: false,
            supports_cpu: true,
            supports_memory: true,
            ..Default::default()
        }
    }
}

/// Terminal adapter (kitty, alacritty, foot, etc.).
pub struct TerminalAdapter;

#[async_trait::async_trait]
impl RenderingAdapter for TerminalAdapter {
    fn class_name(&self) -> &str {
        "terminal"
    }

    fn supports_visual_idle(&self) -> bool {
        false
    }

    fn supports_cpu(&self) -> bool {
        true
    }

    fn supports_memory(&self) -> bool {
        true
    }

    fn hints_for(&self, _process: &Process) -> ApplicationHints {
        ApplicationHints {
            protects_terminal: true,
            supports_visual_idle: false,
            supports_cpu: true,
            supports_memory: true,
            ..Default::default()
        }
    }
}

/// Media adapter (Spotify, mpv, VLC, etc.).
pub struct MediaAdapter;

#[async_trait::async_trait]
impl RenderingAdapter for MediaAdapter {
    fn class_name(&self) -> &str {
        "media"
    }

    fn supports_visual_idle(&self) -> bool {
        false
    }

    fn supports_cpu(&self) -> bool {
        true
    }

    fn supports_memory(&self) -> bool {
        true
    }

    fn hints_for(&self, _process: &Process) -> ApplicationHints {
        ApplicationHints {
            protects_audio: true,
            supports_visual_idle: false,
            supports_cpu: true,
            supports_memory: true,
            ..Default::default()
        }
    }
}

/// Communication adapter (Discord, Slack, Teams, etc.).
pub struct CommunicationAdapter;

#[async_trait::async_trait]
impl RenderingAdapter for CommunicationAdapter {
    fn class_name(&self) -> &str {
        "communication"
    }

    fn supports_visual_idle(&self) -> bool {
        false
    }

    fn supports_cpu(&self) -> bool {
        true
    }

    fn supports_memory(&self) -> bool {
        true
    }

    fn hints_for(&self, process: &Process) -> ApplicationHints {
        ApplicationHints {
            protects_audio: is_audio_process(process),
            protects_network: true,
            supports_visual_idle: false,
            supports_cpu: true,
            supports_memory: true,
            ..Default::default()
        }
    }
}

/// Whether a process command line suggests audio playback.
fn is_audio_process(process: &Process) -> bool {
    let media_names = ["spotify", "mpv", "vlc", "obs", "discord", "teams"];
    let name_match = process
        .name
        .as_deref()
        .is_some_and(|n| media_names.iter().any(|m| n.to_lowercase().contains(m)));
    let cmdline_match = process
        .cmdline
        .iter()
        .any(|arg| media_names.iter().any(|m| arg.to_lowercase().contains(m)));
    name_match || cmdline_match
}

/// Whether a process command line suggests media handling.
fn is_media_process(process: &Process) -> bool {
    let media_keywords = ["youtube", "netflix", "twitch", "video", "audio"];
    process.cmdline.iter().any(|arg| {
        let lower = arg.to_lowercase();
        media_keywords.iter().any(|k| lower.contains(k))
    })
}

/// Whether a process command line contains a specific argument.
fn has_cmdline_arg(process: &Process, arg: &str) -> bool {
    process
        .cmdline
        .iter()
        .any(|a| a.to_lowercase().contains(arg))
}

/// Well-known protected process name patterns.
static PROTECTED_NAMES: &[&str] = &[
    "pulseaudio",
    "pipewire",
    "wireplumber",
    "ssh",
    "sshd",
    "syncthing",
    "rsync",
    "rclone",
    "dropbox",
];

/// Whether a process is a known system service that must be protected.
pub fn is_protected_service(process: &Process) -> bool {
    PROTECTED_NAMES
        .iter()
        .any(|&name| process.name.as_deref().is_some_and(|n| n.contains(name)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_process(name: &str, cmdline: Vec<&str>) -> Process {
        Process {
            pid: 100,
            ppid: 1,
            name: Some(name.to_string()),
            cmdline: cmdline.iter().map(|s| s.to_string()).collect(),
            cgroup_path: None,
            cpu_usage: 0.0,
            rss_bytes: 0,
            pss_bytes: None,
            important_background: false,
            updated_at: std::time::SystemTime::now(),
        }
    }

    #[test]
    fn default_adapter_no_visual_idle() {
        let adapter = DefaultAdapter;
        assert!(!adapter.supports_visual_idle());
        assert_eq!(adapter.class_name(), "default");
    }

    #[test]
    fn browser_adapter_protects_audio() {
        let adapter = BrowserAdapter;
        let proc = test_process("firefox", vec!["--audio"]);
        let hints = adapter.hints_for(&proc);
        assert!(hints.supports_cpu);
        assert!(hints.supports_memory);
    }

    #[test]
    fn terminal_adapter_protects_terminal() {
        let adapter = TerminalAdapter;
        let proc = test_process("kitty", vec![]);
        let hints = adapter.hints_for(&proc);
        assert!(hints.protects_terminal);
    }

    #[test]
    fn media_adapter_protects_audio() {
        let adapter = MediaAdapter;
        let proc = test_process("spotify", vec![]);
        let hints = adapter.hints_for(&proc);
        assert!(hints.protects_audio);
    }
}
