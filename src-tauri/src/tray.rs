//! The tray icon: open the window, pause monitoring, or quit.
//! Closing the window hides it here; the tray menu is the only way to quit.

use tauri::menu::{Menu, MenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Manager};

use quadton_core::Snapshot;

use crate::state::AppState;

pub const TRAY_ID: &str = "main";

pub fn build(app: &tauri::App) -> tauri::Result<()> {
    let open = MenuItem::with_id(app, "open", "Open", true, None::<&str>)?;
    let pause = MenuItem::with_id(app, "pause", "Pause monitoring", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&open, &pause, &quit])?;

    TrayIconBuilder::with_id(TRAY_ID)
        .icon(tauri::image::Image::from_bytes(include_bytes!(
            "../icons/32x32.png"
        ))?)
        .tooltip("Quadton Doctor")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "open" => show_window(app),
            "pause" => toggle_pause(app),
            "quit" => app.exit(0),
            _ => {}
        })
        .build(app)?;
    Ok(())
}

pub fn show_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

fn toggle_pause(app: &AppHandle) {
    let state = app.state::<AppState>();
    let paused = !state.is_paused();
    state
        .paused
        .store(paused, std::sync::atomic::Ordering::Relaxed);
    {
        let mut settings = state
            .settings
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        settings.paused = paused;
        let _ = crate::settings::save(&settings);
    }
    if let Some(tray) = app.tray_by_id(TRAY_ID) {
        let _ = tray.set_tooltip(Some(if paused {
            "Quadton Doctor — paused"
        } else {
            "Quadton Doctor"
        }));
    }
}

/// Keep the tray tooltip short: Windows cuts long tooltips.
pub fn update_tooltip(app: &AppHandle, snapshot: &Snapshot) {
    let Some(tray) = app.tray_by_id(TRAY_ID) else {
        return;
    };
    let text = if snapshot.paused {
        "Quadton Doctor — paused".to_string()
    } else {
        format!(
            "Quadton Doctor — CPU {:.0}% · {:.1} GB used",
            snapshot.cpu.usage,
            snapshot.memory.used as f64 / 1_073_741_824.0
        )
    };
    let _ = tray.set_tooltip(Some(&text));
}
