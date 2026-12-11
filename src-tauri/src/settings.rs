//! Settings live in one JSON file, in one folder.
//!
//! Normally that folder is `%APPDATA%\QuadtonDoctor`. A portable copy carries a
//! file named `portable` next to the exe; then the settings file sits next to
//! the exe too, so the whole folder can move on a USB stick.
//!
//! No registry writes, no autostart entry, nothing outside that one folder.

use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};

use quadton_core::settings::Settings;

pub const PORTABLE_MARKER: &str = "portable";
pub const FOLDER_NAME: &str = "QuadtonDoctor";

/// The folder next to the running exe.
pub fn exe_folder() -> Option<PathBuf> {
    std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(Path::to_path_buf))
}

/// Pick the settings folder. A `portable` file next to the exe wins.
pub fn pick_folder(exe_dir: Option<&Path>, appdata: Option<&OsString>) -> Option<PathBuf> {
    if let Some(dir) = exe_dir {
        if dir.join(PORTABLE_MARKER).is_file() {
            return Some(dir.to_path_buf());
        }
    }
    appdata.map(|base| PathBuf::from(base).join(FOLDER_NAME))
}

pub fn folder() -> Option<PathBuf> {
    let exe_dir = exe_folder();
    let appdata = std::env::var_os("APPDATA");
    pick_folder(exe_dir.as_deref(), appdata.as_ref())
}

pub fn path() -> Option<PathBuf> {
    folder().map(|dir| dir.join("settings.json"))
}

/// Where the once-a-day update check remembers its last run.
pub fn update_state_path() -> Option<PathBuf> {
    folder().map(|dir| dir.join("update-check.json"))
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
    write_json(&path(), settings)
}

/// Write one small JSON file next to the settings, atomically.
pub fn write_json<T: serde::Serialize>(path: &Option<PathBuf>, value: &T) -> Result<(), String> {
    let path = path
        .as_ref()
        .ok_or_else(|| "Windows did not report the settings folder.".to_string())?;
    let folder = path
        .parent()
        .ok_or_else(|| "The settings folder is not valid.".to_string())?;
    fs::create_dir_all(folder)
        .map_err(|error| format!("Could not create the settings folder: {error}"))?;
    let text = serde_json::to_string_pretty(value)
        .map_err(|error| format!("Could not write the settings: {error}"))?;
    let temporary = path.with_extension("json.tmp");
    fs::write(&temporary, text).map_err(|error| format!("Could not save the settings: {error}"))?;
    fs::rename(&temporary, path)
        .map_err(|error| format!("Could not replace the settings file: {error}"))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("quadton-settings-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("scratch folder");
        dir
    }

    #[test]
    fn without_the_marker_settings_go_to_appdata() {
        let dir = scratch("normal");
        let appdata = OsString::from(r"C:\Users\Bunny\AppData\Roaming");
        let folder = pick_folder(Some(&dir), Some(&appdata)).expect("folder");
        assert_eq!(
            folder,
            PathBuf::from(r"C:\Users\Bunny\AppData\Roaming").join(FOLDER_NAME)
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_portable_marker_moves_settings_next_to_the_exe() {
        let dir = scratch("portable");
        fs::write(dir.join(PORTABLE_MARKER), "").expect("marker");
        let appdata = OsString::from(r"C:\Users\Bunny\AppData\Roaming");
        let folder = pick_folder(Some(&dir), Some(&appdata)).expect("folder");
        assert_eq!(folder, dir);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_folder_named_portable_is_not_the_marker() {
        let dir = scratch("not-marker");
        fs::create_dir_all(dir.join(PORTABLE_MARKER)).expect("decoy folder");
        let appdata = OsString::from(r"C:\AppData");
        let folder = pick_folder(Some(&dir), Some(&appdata)).expect("folder");
        assert_eq!(folder, PathBuf::from(r"C:\AppData").join(FOLDER_NAME));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn no_locations_at_all_is_not_a_panic() {
        assert!(pick_folder(None, None).is_none());
    }
}
