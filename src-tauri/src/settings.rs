//! Settings live in one JSON file under `%APPDATA%\QuadtonDoctor`.
//! No registry writes, no autostart entry, nothing outside that folder.

use std::fs;
use std::path::PathBuf;

use quadton_core::settings::Settings;

pub fn folder() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|base| PathBuf::from(base).join("QuadtonDoctor"))
}

pub fn path() -> Option<PathBuf> {
    folder().map(|dir| dir.join("settings.json"))
}

pub fn load() -> Settings {
    let Some(path) = path() else {
        return Settings::default();
    };
    match fs::read_to_string(path) {
        Ok(text) => serde_json::from_str::<Settings>(&text)
            .map(Settings::sanitized)
            .unwrap_or_default(),
        Err(_) => Settings::default(),
    }
}

pub fn save(settings: &Settings) -> Result<(), String> {
    let path = path().ok_or_else(|| "Windows did not report the APPDATA folder.".to_string())?;
    let folder = path
        .parent()
        .ok_or_else(|| "The settings folder is not valid.".to_string())?;
    fs::create_dir_all(folder)
        .map_err(|error| format!("Could not create the settings folder: {error}"))?;
    let text = serde_json::to_string_pretty(settings)
        .map_err(|error| format!("Could not write the settings: {error}"))?;
    let temporary = path.with_extension("json.tmp");
    fs::write(&temporary, text).map_err(|error| format!("Could not save the settings: {error}"))?;
    fs::rename(&temporary, &path)
        .map_err(|error| format!("Could not replace the settings file: {error}"))?;
    Ok(())
}
