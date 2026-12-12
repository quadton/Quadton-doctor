use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use quadton_core::settings::Settings;
use quadton_core::{Snapshot, TempPlan};

use crate::icons::AppDetails;
use crate::monitoring::collector::Collector;
use crate::update::UpdateCache;

/// A confirmation is valid for this long before the UI must ask again.
const TICKET_TTL_SECS: u64 = 120;
/// Destructive actions the backend will accept a confirmation for.
const ACTIONS: [&str; 6] = [
    "end_process",
    "end_app",
    "clean_temp",
    "restart_explorer",
    "service_control",
    "startup_toggle",
];

struct Ticket {
    action: String,
    target: String,
    created_at: u64,
}

/// One-use confirmations. The React dialog is not the only gate: every
/// destructive command must first stage its exact target here.
pub struct Confirmations {
    ticket: Mutex<Option<Ticket>>,
}

impl Confirmations {
    fn new() -> Self {
        Self {
            ticket: Mutex::new(None),
        }
    }

    fn slot(&self) -> std::sync::MutexGuard<'_, Option<Ticket>> {
        self.ticket
            .lock()
            .unwrap_or_else(|error| error.into_inner())
    }

    /// Record that the user confirmed `action` for `target`.
    pub fn stage(&self, action: &str, target: &str, now: u64) -> Result<(), String> {
        if !ACTIONS.contains(&action) {
            return Err(format!("Unknown action: {action}"));
        }
        if target.trim().is_empty() {
            return Err("The action has no target. Nothing changed.".to_string());
        }
        *self.slot() = Some(Ticket {
            action: action.to_string(),
            target: target.to_string(),
            created_at: now,
        });
        Ok(())
    }

    /// Consume the confirmation. The action fails unless it matches exactly.
    pub fn take(&self, action: &str, target: &str, now: u64) -> Result<(), String> {
        let ticket = self
            .slot()
            .take()
            .ok_or_else(|| "This action was not confirmed. Nothing changed.".to_string())?;
        if ticket.action != action || ticket.target != target {
            return Err("The confirmed target changed. Nothing changed.".to_string());
        }
        if now.saturating_sub(ticket.created_at) > TICKET_TTL_SECS {
            return Err("That confirmation expired. Please confirm again.".to_string());
        }
        Ok(())
    }
}

pub struct AppState {
    pub collector: Mutex<Collector>,
    /// The exact list of files the user was shown. Cleaning uses only this.
    pub temp_plan: Mutex<Option<TempPlan>>,
    pub confirmations: Confirmations,
    pub settings: Mutex<Settings>,
    pub paused: AtomicBool,
    /// The last snapshot, so a pause freezes the numbers instead of the UI.
    pub last_snapshot: Mutex<Option<Snapshot>>,
    /// Icons and publishers, read once per exe path.
    pub app_details: Mutex<HashMap<String, AppDetails>>,
    /// The result of this run's update check.
    pub update: Mutex<UpdateCache>,
    /// Startup impact records from the Windows startup log, kept for ten
    /// minutes: the log only changes when the PC restarts.
    pub startup_impact: Mutex<Option<(Instant, HashMap<String, u64>)>>,
}

impl AppState {
    pub fn new() -> Self {
        let settings = crate::settings::load();
        let paused = settings.paused;
        Self {
            collector: Mutex::new(Collector::new()),
            temp_plan: Mutex::new(None),
            confirmations: Confirmations::new(),
            settings: Mutex::new(settings),
            paused: AtomicBool::new(paused),
            last_snapshot: Mutex::new(None),
            app_details: Mutex::new(HashMap::new()),
            update: Mutex::new(UpdateCache::default()),
            startup_impact: Mutex::new(None),
        }
    }

    pub fn is_paused(&self) -> bool {
        self.paused.load(Ordering::Relaxed)
    }

    /// Startup impact per app, re-read at most every ten minutes.
    pub fn startup_impact(&self) -> HashMap<String, u64> {
        let mut cache = self
            .startup_impact
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        if let Some((at, map)) = cache.as_ref() {
            if at.elapsed() < Duration::from_secs(600) {
                return map.clone();
            }
        }
        let fresh = crate::startup_apps::impact_records();
        *cache = Some((Instant::now(), fresh.clone()));
        fresh
    }

    /// Forget the startup impact cache, so the next read is fresh.
    pub fn clear_startup_impact(&self) {
        *self
            .startup_impact
            .lock()
            .unwrap_or_else(|error| error.into_inner()) = None;
    }
}

pub fn now_epoch() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_confirmed_action_can_run_once() {
        let gate = Confirmations::new();
        gate.stage("end_process", "4242", 100).expect("stage");
        assert!(gate.take("end_process", "4242", 100).is_ok());
        assert!(gate.take("end_process", "4242", 100).is_err());
    }

    #[test]
    fn a_changed_target_is_refused() {
        let gate = Confirmations::new();
        gate.stage("end_app", "chrome.exe", 100).expect("stage");
        assert!(gate.take("end_app", "edge.exe", 100).is_err());
    }

    #[test]
    fn an_old_confirmation_expires() {
        let gate = Confirmations::new();
        gate.stage("clean_temp", "temp", 100).expect("stage");
        assert!(gate
            .take("clean_temp", "temp", 100 + TICKET_TTL_SECS + 1)
            .is_err());
    }

    #[test]
    fn an_unknown_action_is_refused() {
        let gate = Confirmations::new();
        assert!(gate.stage("format_disk", "c:", 100).is_err());
    }

    #[test]
    fn a_service_and_a_startup_switch_can_be_confirmed() {
        let gate = Confirmations::new();
        gate.stage("service_control", "Spooler|stop", 100)
            .expect("service stage");
        gate.stage("startup_toggle", "OneDrive|Run (this user)", 100)
            .expect("startup stage");
    }
}
