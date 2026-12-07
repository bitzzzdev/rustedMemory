//! Configuration loading from TOML files.
//!
//! Configuration is intentionally minimal and backward-compatible. Unknown
//! keys are ignored so future versions can add options without breaking older
//! configs.

use crate::error::{CoreError, CoreResult};
use crate::types::{ApplicationClass, OptimizationLevel};
use serde::Deserialize;
use std::path::Path;

/// Top-level configuration.
#[derive(Debug, Clone, Deserialize, Default)]
pub struct Config {
    pub general: Option<GeneralConfig>,
    pub hyprland: Option<HyprlandConfig>,
    pub visual_idle: Option<VisualIdleConfig>,
    pub cpu: Option<CpuConfig>,
    pub memory: Option<MemoryConfig>,
    pub gpu: Option<GpuConfig>,
    pub protection: Option<ProtectionConfig>,
    pub profiles: Option<ProfilesConfig>,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct GeneralConfig {
    pub enabled: Option<bool>,
    pub log_level: Option<String>,
    pub startup_grace_period_seconds: Option<u64>,
    pub socket_path: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct HyprlandConfig {
    pub enabled: Option<bool>,
    pub instance_signature: Option<String>,
    pub monitor_visibility: Option<bool>,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct VisualIdleConfig {
    pub enabled: Option<bool>,
    pub background_delay_seconds: Option<u64>,
    pub restore_on_focus: Option<bool>,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct CpuConfig {
    pub enabled: Option<bool>,
    pub background_weight: Option<u32>,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct MemoryConfig {
    pub enabled: Option<bool>,
    pub pressure_based: Option<bool>,
    pub proactive_reclaim: Option<bool>,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct GpuConfig {
    pub enabled: Option<bool>,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct ProtectionConfig {
    pub protect_audio: Option<bool>,
    pub protect_network_services: Option<bool>,
    pub protect_terminals: Option<bool>,
    pub protect_development_workloads: Option<bool>,
    pub protect_accessibility: Option<bool>,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct ProfilesConfig {
    pub default: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ProfileEntry {
    pub name: String,
    pub description: Option<String>,
}

/// Load configuration from a TOML file path.
pub fn load_config(path: &Path) -> CoreResult<Config> {
    let contents = std::fs::read_to_string(path)
        .map_err(|e| CoreError::Config(format!("failed to read {}: {}", path.display(), e)))?;
    toml::from_str(&contents)
        .map_err(|e| CoreError::Config(format!("failed to parse {}: {}", path.display(), e)))
}

/// Resolve the effective optimization level. Defaults to Normal when no
/// profile overrides are present.
pub fn effective_level(config: &Config) -> OptimizationLevel {
    let profile = config
        .profiles
        .as_ref()
        .and_then(|p| p.default.as_deref())
        .unwrap_or("balanced");
    match profile {
        "aggressive" => OptimizationLevel::MemoryAware,
        "performance" => OptimizationLevel::Normal,
        "development" => OptimizationLevel::Normal,
        "battery" => OptimizationLevel::Background,
        _ => OptimizationLevel::Normal,
    }
}

/// Classify an application class from a process name / class string.
pub fn classify_application(name: Option<&str>, class: Option<&str>) -> ApplicationClass {
    let haystack = format!("{} {}", name.unwrap_or(""), class.unwrap_or("")).to_lowercase();

    let browsers = ["firefox", "chrome", "chromium", "edge", "brave", "vivaldi"];
    let electrons = ["discord", "spotify", "vscode", "code", "slack", "teams"];
    let ides = [
        "vscode",
        "code",
        "intellij",
        "pycharm",
        "webstorm",
        "rustrover",
    ];
    let terminals = [
        "kitty",
        "alacritty",
        "foot",
        "gnome-terminal",
        "konsole",
        "xterm",
    ];
    let media = ["spotify", "mpv", "vlc", "obs"];
    let communication = ["discord", "slack", "teams", "telegram", "signal"];

    if browsers.iter().any(|b| haystack.contains(b)) {
        return ApplicationClass::Browser;
    }
    if ides.iter().any(|i| haystack.contains(i)) {
        return ApplicationClass::Ide;
    }
    if terminals.iter().any(|t| haystack.contains(t)) {
        return ApplicationClass::Terminal;
    }
    if communication.iter().any(|c| haystack.contains(c)) {
        return ApplicationClass::Communication;
    }
    if media.iter().any(|m| haystack.contains(m)) {
        return ApplicationClass::Media;
    }
    if electrons.iter().any(|e| haystack.contains(e)) {
        return ApplicationClass::Electron;
    }
    ApplicationClass::Unknown
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn effective_level_defaults_to_normal() {
        let config = Config::default();
        assert_eq!(effective_level(&config), OptimizationLevel::Normal);
    }

    #[test]
    fn classify_application_browser() {
        assert_eq!(
            classify_application(Some("firefox"), None),
            ApplicationClass::Browser
        );
        assert_eq!(
            classify_application(None, Some("chromium")),
            ApplicationClass::Browser
        );
    }

    #[test]
    fn classify_application_terminal() {
        assert_eq!(
            classify_application(Some("kitty"), None),
            ApplicationClass::Terminal
        );
    }

    #[test]
    fn classify_application_unknown() {
        assert_eq!(
            classify_application(Some("some_random_app"), None),
            ApplicationClass::Unknown
        );
    }
}
