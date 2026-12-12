//! Quadton Doctor: a calm, offline system doctor for Windows.

mod actions;
mod commands;
mod diag;
mod icons;
mod monitoring;
mod services;
mod settings;
mod startup_apps;
mod state;
mod taskmgr;
mod tray;
mod update;
mod winapi;
mod winapi_extra;

use tauri::{Manager, Url, WebviewUrl, WebviewWindowBuilder};

pub fn run() {
    // Not a single network call: everything below reads local data only.
    let app = tauri::Builder::default()
        .manage(state::AppState::new())
        .setup(|app| {
            build_main_window(app)?;
            tray::build(app)?;
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_snapshot,
            commands::get_settings,
            commands::save_settings,
            commands::set_paused,
            commands::get_diagnostics,
            commands::copy_summary,
            commands::get_status,
            commands::confirm_action,
            commands::end_process,
            commands::end_app,
            commands::scan_temp,
            commands::clean_temp,
            commands::open_startup_settings,
            commands::set_power_plan,
            commands::restart_explorer,
            commands::relaunch_as_admin,
            commands::describe_fix,
            commands::get_app_details,
            commands::check_update,
            commands::open_release,
            commands::get_process_details,
            commands::get_users,
            commands::get_services,
            commands::service_control,
            commands::get_startup_apps,
            commands::set_startup,
        ])
        .run(tauri::generate_context!());

    if let Err(error) = app {
        eprintln!("Quadton Doctor could not start: {error}");
        std::process::exit(1);
    }
}

/// Print a local diagnostics report and return the exit code for `--diagnostics`.
pub fn diagnostics() -> i32 {
    diag::run()
}

fn build_main_window(app: &mut tauri::App) -> tauri::Result<()> {
    let dev_url = app.config().build.dev_url.clone();
    WebviewWindowBuilder::new(app, "main", WebviewUrl::App("index.html".into()))
        .title("Quadton Doctor")
        .inner_size(1100.0, 720.0)
        .min_inner_size(900.0, 600.0)
        .resizable(true)
        .center()
        // Release builds have no inspector; development keeps it for debugging.
        .devtools(cfg!(debug_assertions))
        // The window may only show the bundled app, never a remote page.
        .on_navigation(move |url| is_local_url(url, dev_url.as_ref()))
        .build()?;

    // Closing the window hides it to the tray. Quit lives in the tray menu only.
    if let Some(window) = app.get_webview_window("main") {
        let handle = window.clone();
        window.on_window_event(move |event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let _ = handle.hide();
            }
        });
    }
    Ok(())
}

fn is_local_url(url: &Url, dev_url: Option<&Url>) -> bool {
    if url.scheme() == "tauri" {
        return true;
    }
    if url
        .host_str()
        .is_some_and(|host| host.eq_ignore_ascii_case("tauri.localhost"))
    {
        return true;
    }
    match dev_url {
        Some(dev) => {
            url.scheme() == dev.scheme()
                && url.host_str() == dev.host_str()
                && url.port_or_known_default() == dev.port_or_known_default()
        }
        None => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn url(text: &str) -> Url {
        Url::parse(text).expect("test url")
    }

    #[test]
    fn only_bundled_and_dev_pages_may_load() {
        let dev = url("http://localhost:1420");
        assert!(is_local_url(&url("tauri://localhost/index.html"), None));
        assert!(is_local_url(
            &url("http://tauri.localhost/index.html"),
            None
        ));
        assert!(is_local_url(&url("http://localhost:1420/"), Some(&dev)));
        assert!(!is_local_url(&url("https://example.com/"), Some(&dev)));
        assert!(!is_local_url(&url("http://localhost:9999/"), Some(&dev)));
        assert!(!is_local_url(&url("file:///C:/Windows/System32/"), None));
        assert!(!is_local_url(&url("http://evil.test/index.html"), None));
    }
}
