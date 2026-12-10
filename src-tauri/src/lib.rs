//! Quadton Doctor: a calm, offline system doctor for Windows.

mod actions;
mod commands;
mod monitoring;
mod state;
mod winapi;

pub fn run() {
    // Not a single network call: everything below reads local data only.
    let app = tauri::Builder::default()
        .manage(state::AppState::new())
        .invoke_handler(tauri::generate_handler![
            commands::get_snapshot,
            commands::get_status,
            commands::end_process,
            commands::end_app,
            commands::scan_temp,
            commands::clean_temp,
            commands::open_startup_settings,
            commands::set_power_plan,
            commands::restart_explorer,
            commands::relaunch_as_admin,
        ])
        .run(tauri::generate_context!());

    if let Err(error) = app {
        eprintln!("Quadton Doctor could not start: {error}");
        std::process::exit(1);
    }
}
