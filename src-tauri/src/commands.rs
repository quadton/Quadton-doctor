//! Commands the UI can call. Nothing here runs on its own.

use std::collections::HashMap;
use std::sync::atomic::Ordering;
use std::sync::{Mutex, MutexGuard};

use quadton_core::fix_report::FixReport;
use quadton_core::settings::Settings;
use quadton_core::taskmgr::{ProcessDetails, ServiceInfo, StartupApp, UserGroup};
use quadton_core::update::UpdateInfo;
use quadton_core::{PowerInfo, Snapshot, Status, TempCleanResult, TempScan};
use tauri::{Manager, State};

use crate::actions::{self, clean, explorer, process};
use crate::icons::AppDetails;
use crate::monitoring::power as power_plan;
use crate::state::{now_epoch, AppState};
use crate::winapi;

/// A poisoned lock only means another thread panicked; the data is still usable.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|error| error.into_inner())
}

/// Take one reading. The work runs on a worker thread, so a slow pass never
/// blocks the window, and the snapshot is copied once, not twice.
#[tauri::command]
pub async fn get_snapshot(app: tauri::AppHandle) -> Snapshot {
    let worker = app.clone();
    tauri::async_runtime::spawn_blocking(move || collect(&worker))
        .await
        .unwrap_or_else(|_| {
            // The worker failed. Take the reading here so the window still gets
            // numbers instead of an empty screen.
            let state = app.state::<AppState>();
            let mut collector = lock(&state.collector);
            let mut snapshot = collector.snapshot();
            snapshot.paused = state.is_paused();
            snapshot
        })
}

fn collect(app: &tauri::AppHandle) -> Snapshot {
    let state = app.state::<AppState>();
    let paused = state.is_paused();
    // Paused means no new reading at all: the last one is returned unchanged.
    let cached = if paused {
        lock(&state.last_snapshot).clone()
    } else {
        None
    };
    let mut snapshot = match cached {
        Some(snapshot) => snapshot,
        None => {
            let next = lock(&state.collector).snapshot();
            // One copy for the pause button; the caller gets the original.
            *lock(&state.last_snapshot) = Some(next.clone());
            next
        }
    };
    snapshot.paused = paused;
    crate::tray::update_tooltip(app, &snapshot);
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

/// The before-and-after line for a fix. Both readings are snapshots from the
/// same collector; the rule lives in the core crate so it can be tested.
#[tauri::command]
pub fn describe_fix(before: Snapshot, after: Snapshot, freed: Option<u64>) -> FixReport {
    quadton_core::fix_report::describe(&before, &after, freed)
}

/// Icons and publishers for the exe paths the list is about to show.
/// Each path is read once per run and then answered from the cache.
#[tauri::command]
pub fn get_app_details(
    state: State<'_, AppState>,
    paths: Vec<String>,
) -> HashMap<String, AppDetails> {
    let mut answers: HashMap<String, AppDetails> = HashMap::new();
    let mut cache = lock(&state.app_details);
    if cache.len() > 600 {
        cache.clear();
    }
    let mut reads = 0usize;
    for path in paths {
        let path = path.trim();
        if path.is_empty() || path.len() > 512 {
            continue;
        }
        let key = path.to_lowercase();
        if let Some(cached) = cache.get(&key) {
            answers.insert(key, cached.clone());
            continue;
        }
        if reads >= 128 {
            // Enough for one screen. The next call picks up the rest.
            break;
        }
        reads += 1;
        let details = crate::icons::details(path);
        cache.insert(key.clone(), details.clone());
        answers.insert(key, details);
    }
    answers
}

/// Ask GitHub for a newer release. Silent when the owner turned it off.
#[tauri::command]
pub async fn check_update(app: tauri::AppHandle) -> Option<UpdateInfo> {
    let now = now_epoch();
    {
        let state = app.state::<AppState>();
        let settings = lock(&state.settings);
        if !settings.update_check {
            return None;
        }
    }
    // The HTTP call blocks, so it runs off the UI thread.
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        crate::update::check(&state, now)
    })
    .await
    .ok()
    .flatten()
}

#[tauri::command]
pub fn open_release(url: String) -> Result<(), String> {
    winapi::open_release(&url)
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


// ---------- v0.4.0: the Task Manager parts ----------

/// Everything the details panel shows for one process. Every field Windows
/// refuses comes back empty, and the UI says "not available" for it.
#[tauri::command]
pub async fn get_process_details(pid: u32) -> ProcessDetails {
    tauri::async_runtime::spawn_blocking(move || crate::taskmgr::process_details(pid))
        .await
        .unwrap_or_else(|_| ProcessDetails {
            pid,
            ..Default::default()
        })
}

/// The running processes grouped by the account that runs them.
///
/// The totals come from the last reading, so this view can never disagree with
/// the process list. The owners are read now, in one pass.
#[tauri::command]
pub async fn get_users(state: State<'_, AppState>) -> Result<Vec<UserGroup>, String> {
    let snapshot = lock(&state.last_snapshot).clone();
    let Some(snapshot) = snapshot else {
        return Ok(Vec::new());
    };
    let accounts = tauri::async_runtime::spawn_blocking(crate::taskmgr::accounts_by_pid)
        .await
        .unwrap_or_default();
    Ok(quadton_core::taskmgr::group_by_user(
        &snapshot.processes,
        &accounts,
    ))
}

/// Every Win32 service, read on a worker thread: one open per service is slow.
#[tauri::command]
pub async fn get_services() -> Result<Vec<ServiceInfo>, String> {
    tauri::async_runtime::spawn_blocking(crate::services::list)
        .await
        .map_err(|error| format!("The service list could not be read: {error}"))?
}

/// Stop, start or restart one service. The caller confirmed this exact pair.
#[tauri::command]
pub fn service_control(
    state: State<'_, AppState>,
    name: String,
    action: String,
) -> Result<String, String> {
    let target = crate::services::confirm_target(&name, &action);
    state
        .confirmations
        .take("service_control", &target, now_epoch())?;
    crate::services::control(&name, &action)
}

/// The startup apps, with the impact Windows measured at boot.
#[tauri::command]
pub async fn get_startup_apps(app: tauri::AppHandle) -> Result<Vec<StartupApp>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        let impact = state.startup_impact();
        crate::startup_apps::list(&impact)
    })
    .await
    .map_err(|error| format!("The startup list could not be read: {error}"))?
}

/// Turn one startup app on or off, through the record Windows itself uses.
#[tauri::command]
pub fn set_startup(
    state: State<'_, AppState>,
    name: String,
    source: String,
    enabled: bool,
) -> Result<String, String> {
    let target = startup_target(&name, &source);
    state
        .confirmations
        .take("startup_toggle", &target, now_epoch())?;
    let answer = crate::startup_apps::set_enabled(&name, &source, enabled)?;
    state.clear_startup_impact();
    Ok(answer)
}

/// The target string a startup confirmation is keyed by. The UI stages the same
/// shape: the entry name, a bar, then the source.
pub fn startup_target(name: &str, source: &str) -> String {
    format!("{name}|{source}")
}
