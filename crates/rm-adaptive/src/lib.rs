//! Adaptive intelligence: battery, thermal, and dynamic policy adjustments.
//!
//! Monitors system power and thermal state to dynamically adjust optimization
//! aggressiveness. On battery, optimizations are more aggressive to preserve
//! runtime. Under thermal pressure, optimizations are increased to reduce
//! heat generation.

use rm_core::CoreResult;
use rm_core::types::OptimizationLevel;
use std::path::Path;
use std::time::Duration;

/// System power source.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PowerSource {
    Ac,
    Battery,
    Unknown,
}

/// Battery state.
#[derive(Debug, Clone)]
pub struct BatteryState {
    pub source: PowerSource,
    pub charge_percent: Option<u8>,
    pub charging: bool,
    pub time_remaining: Option<Duration>,
}

/// Thermal zone state.
#[derive(Debug, Clone)]
pub struct ThermalState {
    pub zone: String,
    pub temperature_celsius: Option<f64>,
    pub trip_point_celsius: Option<f64>,
    pub throttled: bool,
}

/// Combined power and thermal state.
#[derive(Debug, Clone, Default)]
pub struct PowerState {
    pub battery: Option<BatteryState>,
    pub thermal: Vec<ThermalState>,
}

/// Decision from the adaptive policy engine.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AdaptiveAdjustment {
    /// No adjustment needed.
    None,
    /// Increase optimization aggressiveness (e.g. on battery).
    MoreAggressive,
    /// Decrease optimization aggressiveness (e.g. on AC, cool).
    LessAggressive,
}

/// The adaptive engine. Monitors battery and thermal state to recommend
/// dynamic policy adjustments.
pub struct AdaptiveEngine {
    /// Whether adaptive adjustments are enabled.
    enabled: bool,
    /// Battery charge threshold below which optimizations become more
    /// aggressive.
    low_battery_threshold: u8,
    /// Temperature threshold above which optimizations become more
    /// aggressive.
    high_temp_threshold: f64,
    /// Last observed power state.
    last_state: PowerState,
}

impl AdaptiveEngine {
    pub fn new(enabled: bool) -> Self {
        Self {
            enabled,
            low_battery_threshold: 20,
            high_temp_threshold: 80.0,
            last_state: PowerState::default(),
        }
    }

    /// Update the observed power state by reading sysfs.
    pub fn update_state(&mut self) -> CoreResult<()> {
        if !self.enabled {
            return Ok(());
        }

        let battery = Self::read_battery_state();
        let thermal = Self::read_thermal_state();

        self.last_state = PowerState { battery, thermal };
        Ok(())
    }

    /// Read battery state from /sys/class/power_supply/.
    fn read_battery_state() -> Option<BatteryState> {
        let power_supply_dir = Path::new("/sys/class/power_supply");
        let entries = std::fs::read_dir(power_supply_dir).ok()?;

        for entry in entries.flatten() {
            let path = entry.path();
            let type_path = path.join("type");
            let type_contents = std::fs::read_to_string(&type_path).ok()?;

            if type_contents.trim() != "Battery" {
                continue;
            }

            let name = path.file_name()?.to_string_lossy().to_string();
            let source = if name.starts_with("AC") || name.starts_with("ac") {
                PowerSource::Ac
            } else {
                PowerSource::Battery
            };

            let capacity_path = path.join("capacity");
            let charge_percent = std::fs::read_to_string(&capacity_path)
                .ok()
                .and_then(|c| c.trim().parse().ok());

            let status_path = path.join("status");
            let status = std::fs::read_to_string(&status_path).unwrap_or_default();
            let charging = status.trim() == "Charging" || status.trim() == "Full";

            return Some(BatteryState {
                source,
                charge_percent,
                charging,
                time_remaining: None,
            });
        }

        None
    }

    /// Read thermal state from /sys/class/thermal/.
    fn read_thermal_state() -> Vec<ThermalState> {
        let thermal_dir = Path::new("/sys/class/thermal");
        let entries = match std::fs::read_dir(thermal_dir) {
            Ok(e) => e,
            Err(_) => return Vec::new(),
        };

        let mut states = Vec::new();

        for entry in entries.flatten() {
            let path = entry.path();
            let name = match path.file_name() {
                Some(n) => n.to_string_lossy().to_string(),
                None => continue,
            };

            let temp_path = path.join("temp");
            let temp_celsius = std::fs::read_to_string(&temp_path)
                .ok()
                .and_then(|t| t.trim().parse::<i64>().ok())
                .map(|t| t as f64 / 1000.0);

            let trip_path = path.join("trip_point_0_temp");
            let trip_celsius = std::fs::read_to_string(&trip_path)
                .ok()
                .and_then(|t| t.trim().parse::<i64>().ok())
                .map(|t| t as f64 / 1000.0);

            let mode_path = path.join("mode");
            let mode = std::fs::read_to_string(&mode_path).unwrap_or_default();
            let throttled = mode.trim() == "enabled";

            states.push(ThermalState {
                zone: name,
                temperature_celsius: temp_celsius,
                trip_point_celsius: trip_celsius,
                throttled,
            });
        }

        states
    }

    /// Evaluate the current power state and recommend an adjustment.
    pub fn evaluate(&self) -> AdaptiveAdjustment {
        if !self.enabled {
            return AdaptiveAdjustment::None;
        }

        let battery = self.last_state.battery.as_ref();
        let thermal = &self.last_state.thermal;

        // On battery with low charge, be more aggressive.
        if let Some(bat) = battery
            && bat.source == PowerSource::Battery
            && bat
                .charge_percent
                .is_some_and(|pct| pct <= self.low_battery_threshold && !bat.charging)
        {
            return AdaptiveAdjustment::MoreAggressive;
        }

        // Under thermal stress, be more aggressive.
        for zone in thermal {
            if let Some(temp) = zone.temperature_celsius
                && temp >= self.high_temp_threshold
            {
                return AdaptiveAdjustment::MoreAggressive;
            }
            if zone.throttled {
                return AdaptiveAdjustment::MoreAggressive;
            }
        }

        // On AC and cool, be less aggressive.
        let on_ac_or_charging = battery
            .map(|b| b.source == PowerSource::Ac || b.charging)
            .unwrap_or(true);
        if on_ac_or_charging {
            let hot = thermal.iter().any(|z| {
                z.temperature_celsius
                    .is_some_and(|t| t >= self.high_temp_threshold / 2.0)
            });
            if !hot {
                return AdaptiveAdjustment::LessAggressive;
            }
        }

        AdaptiveAdjustment::None
    }

    /// Adjust an optimization level based on the adaptive recommendation.
    pub fn adjust_level(
        &self,
        current: OptimizationLevel,
        adjustment: AdaptiveAdjustment,
    ) -> OptimizationLevel {
        match (current, adjustment) {
            (OptimizationLevel::Normal, AdaptiveAdjustment::MoreAggressive) => {
                OptimizationLevel::VisualIdle
            }
            (OptimizationLevel::VisualIdle, AdaptiveAdjustment::MoreAggressive) => {
                OptimizationLevel::Background
            }
            (OptimizationLevel::Background, AdaptiveAdjustment::MoreAggressive) => {
                OptimizationLevel::MemoryAware
            }
            (OptimizationLevel::MemoryAware, AdaptiveAdjustment::MoreAggressive) => {
                OptimizationLevel::CriticalPressure
            }
            (level, AdaptiveAdjustment::MoreAggressive) => level,

            (OptimizationLevel::CriticalPressure, AdaptiveAdjustment::LessAggressive) => {
                OptimizationLevel::MemoryAware
            }
            (OptimizationLevel::MemoryAware, AdaptiveAdjustment::LessAggressive) => {
                OptimizationLevel::Background
            }
            (OptimizationLevel::Background, AdaptiveAdjustment::LessAggressive) => {
                OptimizationLevel::VisualIdle
            }
            (OptimizationLevel::VisualIdle, AdaptiveAdjustment::LessAggressive) => {
                OptimizationLevel::Normal
            }
            (level, AdaptiveAdjustment::LessAggressive) => level,

            (level, AdaptiveAdjustment::None) => level,
        }
    }

    /// Get the last observed power state.
    pub fn state(&self) -> &PowerState {
        &self.last_state
    }
}

impl Default for AdaptiveEngine {
    fn default() -> Self {
        Self::new(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adjust_level_more_aggressive() {
        let engine = AdaptiveEngine::default();
        assert_eq!(
            engine.adjust_level(
                OptimizationLevel::Normal,
                AdaptiveAdjustment::MoreAggressive
            ),
            OptimizationLevel::VisualIdle
        );
        assert_eq!(
            engine.adjust_level(
                OptimizationLevel::VisualIdle,
                AdaptiveAdjustment::MoreAggressive
            ),
            OptimizationLevel::Background
        );
        assert_eq!(
            engine.adjust_level(
                OptimizationLevel::CriticalPressure,
                AdaptiveAdjustment::MoreAggressive
            ),
            OptimizationLevel::CriticalPressure
        );
    }

    #[test]
    fn adjust_level_less_aggressive() {
        let engine = AdaptiveEngine::default();
        assert_eq!(
            engine.adjust_level(
                OptimizationLevel::CriticalPressure,
                AdaptiveAdjustment::LessAggressive
            ),
            OptimizationLevel::MemoryAware
        );
        assert_eq!(
            engine.adjust_level(
                OptimizationLevel::VisualIdle,
                AdaptiveAdjustment::LessAggressive
            ),
            OptimizationLevel::Normal
        );
        assert_eq!(
            engine.adjust_level(
                OptimizationLevel::Normal,
                AdaptiveAdjustment::LessAggressive
            ),
            OptimizationLevel::Normal
        );
    }

    #[test]
    fn adjust_level_none() {
        let engine = AdaptiveEngine::default();
        assert_eq!(
            engine.adjust_level(OptimizationLevel::Background, AdaptiveAdjustment::None),
            OptimizationLevel::Background
        );
    }

    #[test]
    fn disabled_engine_returns_none() {
        let engine = AdaptiveEngine::new(false);
        assert_eq!(engine.evaluate(), AdaptiveAdjustment::None);
    }
}
