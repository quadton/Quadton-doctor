//! Live system reads through `sysinfo`, plus small Windows extras.

use std::collections::HashMap;

use quadton_core::{PowerInfo, StartupStats};

use crate::monitoring::{power, startup};
use crate::winapi;

/// Startup apps change rarely; reading the registry every second would be waste.
const STARTUP_REFRESH: std::time::Duration = std::time::Duration::from_secs(60);
const POWER_REFRESH: std::time::Duration = std::time::Duration::from_secs(15);

pub struct Lifecycle {
    startup: StartupStats,
    last_startup_refresh: Option<std::time::Instant>,
    power: PowerInfo,
    last_power_refresh: Option<std::time::Instant>,
}

impl Lifecycle {
    pub fn new() -> Self {
        Self {
            startup: startup::read_startup_entries(),
            last_startup_refresh: Some(std::time::Instant::now()),
            power: power::active_plan(),
            last_power_refresh: Some(std::time::Instant::now()),
        }
    }

    pub fn startup(&mut self) -> StartupStats {
        let due = self
            .last_startup_refresh
            .map(|last| last.elapsed() >= STARTUP_REFRESH)
            .unwrap_or(true);
        if due {
            self.startup = startup::read_startup_entries();
            self.last_startup_refresh = Some(std::time::Instant::now());
        }
        self.startup.clone()
    }

    pub fn power(&mut self) -> PowerInfo {
        let due = self
            .last_power_refresh
            .map(|last| last.elapsed() >= POWER_REFRESH)
            .unwrap_or(true);
        if due {
            self.power = power::active_plan();
            self.last_power_refresh = Some(std::time::Instant::now());
        }
        self.power.clone()
    }

    pub fn set_power(&mut self, info: PowerInfo) {
        self.power = info;
        self.last_power_refresh = Some(std::time::Instant::now());
    }

    pub fn admin(&self) -> bool {
        winapi::is_admin()
    }

    pub fn connection_counts(&self) -> HashMap<u32, u32> {
        winapi::connection_counts()
    }
}
