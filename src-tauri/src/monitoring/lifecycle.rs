//! Live system reads through `sysinfo`, plus small Windows extras.

use std::collections::HashMap;

use quadton_core::{PowerInfo, StartupStats};

use crate::monitoring::{power, startup};
use crate::winapi;

/// Startup apps change only when the owner changes them, so the registry is read
/// once and then re-read every five minutes at most.
const STARTUP_REFRESH: std::time::Duration = std::time::Duration::from_secs(300);
const POWER_REFRESH: std::time::Duration = std::time::Duration::from_secs(15);

pub struct Lifecycle {
    startup: StartupStats,
    last_startup_refresh: Option<std::time::Instant>,
    power: PowerInfo,
    last_power_refresh: Option<std::time::Instant>,
    /// Administrator rights cannot change while this process runs.
    admin: bool,
}

impl Lifecycle {
    pub fn new() -> Self {
        Self {
            startup: startup::read_startup_entries(),
            last_startup_refresh: Some(std::time::Instant::now()),
            power: power::active_plan(),
            last_power_refresh: Some(std::time::Instant::now()),
            admin: winapi::is_admin(),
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
        self.admin
    }

    pub fn connection_counts(&self) -> HashMap<u32, u32> {
        winapi::connection_counts()
    }
}
