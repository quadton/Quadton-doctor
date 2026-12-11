//! Commands the UI can call. Nothing here runs on its own.

use std::sync::atomic::Ordering;
use std::sync::{Mutex, MutexGuard};

use quadton_core::settings::Settings;
use quadton_core::{PowerInfo, Snapshot, Status, TempCleanResult, TempScan};
use tauri::State;

use crate::actions::{self, clean, explorer, process};
use crate::monitoring::power as power_plan;
use crate::state::{now_epoch, AppState};
use crate::winapi;

/// A poisoned lock only means another thread panicked; the data is still usable.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|error| error.into_inner())
}

#[tauri::command]
pub fn get_snapshot(app: tauri::AppHandle, state: State<'_, AppState>) -> Snapshot {
    let paused = state.is_paused();
    let cached = lock(&state.last_snapshot).clone();
    let mut snapshot = match cached {
        Some(snapshot) if paused => snapshot,
        _ => {
            let next = lock(&state.collector).snapshot();
            *lock(&state.last_snapshot) = Some(next.clone());
            next
        }
    };
    snapshot.paused = paused;
    crate::tray::update_tooltip(&app, &snapshot);
    snapshot
}

#[tauri::command]
pub fn get_settings(state: State<'_, AppState>) -> Settings {
    lock(&state.settings).clone()
}

#[tauri::command]
pub fn save_settings(state: State<'_, AppState>, settings: Settings) -> Result<Settings, String> {
    let settings = settings.sanitized();
    crate::settings::save(&settings)?;
    state.paused.store(settings.paused, Ordering::Relaxed);
    *lock(&state.settings) = settings.clone();
    Ok(settings)
}

#[tauri::command]
pub fn set_paused(state: State<'_, AppState>, paused: bool) -> Result<(), String> {
    state.paused.store(paused, Ordering::Relaxed);
    let mut settings = lock(&state.settings);
    settings.paused = paused;
    crate::settings::save(&settings)
}

#[tauri::command]
pub fn get_diagnostics() -> String {
    crate::diag::report()
}

#[tauri::command]
pub fn copy_summary(text: String) -> Result<(), String> {
    if text.len() > 4000 {
        return Err("That summary is too long to copy.".to_string());
    }
    winapi::copy_text(&text)
}

#[tauri::command]
pub fn get_status(state: State<'_, AppState>) -> Status {
    let mut collector = lock(&state.collector);
    let power = collector.power();
    let is_admin = winapi::is_admin();
    Status {
        is_admin,
        power,
        fixes: actions::fixes(is_admin),
    }
}

/// The UI calls this only when the user presses the confirm button.
#[tauri::command]
pub fn confirm_action(
    state: State<'_, AppState>,
    action: String,
    target: String,
) -> Result<(), String> {
    state.confirmations.stage(&action, &target, now_epoch())
}

#[tauri::command]
pub fn end_process(state: State<'_, AppState>, pid: u32, name: String) -> Result<String, String> {
    {
        let collector = lock(&state.collector);
        match collector.process_name(pid) {
            None => return Err("That process is no longer running. Nothing changed.".to_string()),
            Some(live) if !live.eq_ignore_ascii_case(name.trim()) => {
                return Err(
                    "That process changed since the list was shown. Refresh and try again."
                        .to_string(),
                );
            }
            Some(_) => {}
        }
    }
    state
        .confirmations
        .take("end_process", &pid.to_string(), now_epoch())?;
    process::end_process(pid, &name)
}

#[tauri::command]
pub fn end_app(state: State<'_, AppState>, app: String) -> Result<process::GroupEnd, String> {
    let collector = lock(&state.collector);
    let label = collector
        .app_label(&app)
        .ok_or_else(|| "That app is no longer running. Nothing changed.".to_string())?;
    state.confirmations.take("end_app", &app, now_epoch())?;
    let mut targets: Vec<(u32, String)> = Vec::new();
    for pid in collector.app_pids(&app) {
        if pid <= 4 || pid == std::process::id() {
            continue;
        }
        // Each PID is checked against its own name on the handle that ends it,
        // not against the group label.
        if let Some(name) = collector.process_name(pid) {
            targets.push((pid, name));
        }
    }
    drop(collector);

    if targets.is_empty() {
        return Err(format!("{label} has no processes left to end."));
    }

    let mut result = process::GroupEnd {
        ended: 0,
        total: targets.len(),
        failures: Vec::new(),
    };
    for (pid, name) in targets {
        match process::end_process(pid, &name) {
            Ok(_) => result.ended += 1,
            Err(error) => result.failures.push(error),
        }
    }
    if result.ended == 0 {
        return Err(result
            .failures
            .first()
            .cloned()
            .unwrap_or_else(|| format!("Windows did not end any {label} process.")));
    }
    Ok(result)
}

#[tauri::command]
pub fn scan_temp(state: State<'_, AppState>) -> TempScan {
    let (scan, plan) = clean::scan();
    *lock(&state.temp_plan) = Some(plan);
    scan
}

#[tauri::command]
pub fn clean_temp(state: State<'_, AppState>) -> Result<TempCleanResult, String> {
    state
        .confirmations
        .take("clean_temp", "temp", now_epoch())?;
    let plan = {
        let mut stored = lock(&state.temp_plan);
        stored
            .take()
            .ok_or_else(|| "There is no scan to clean. Press Scan first.".to_string())?
    };
    if now_epoch().saturating_sub(plan.created_at) > 900 {
        return Err(
            "That scan is more than 15 minutes old. Scan again before deleting.".to_string(),
        );
    }
    clean::delete(&plan, &clean::roots())
}

#[tauri::command]
pub fn open_startup_settings() -> Result<String, String> {
    use std::process::Command;
    let mut command = Command::new("cmd");
    command.args(["/C", "start", "", "ms-settings:startupapps"]);
    power_plan::hidden(&mut command);
    command
        .spawn()
        .map_err(|error| format!("Windows could not open startup settings: {error}"))?;
    Ok("Windows startup settings is opening.".to_string())
}

#[tauri::command]
pub fn set_power_plan(state: State<'_, AppState>, plan: String) -> Result<PowerInfo, String> {
    let scheme = match plan.as_str() {
        "high" => power_plan::HIGH_PERFORMANCE,
        "balanced" => power_plan::BALANCED,
        other => return Err(format!("Unknown power plan: {other}")),
    };
    let info = power_plan::set_plan(scheme)?;
    lock(&state.collector).set_power(info.clone());
    Ok(info)
}

#[tauri::command]
pub fn restart_explorer(state: State<'_, AppState>) -> Result<String, String> {
    state
        .confirmations
        .take("restart_explorer", "explorer", now_epoch())?;
    explorer::restart_explorer()
}

#[tauri::command]
pub fn relaunch_as_admin() -> Result<String, String> {
    winapi::relaunch_elevated()?;
    Ok("A new administrator window is opening. This window can be closed.".to_string())
}
