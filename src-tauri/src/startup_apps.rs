//! Startup apps: what runs at sign-in, whether it is on, and how heavy Windows
//! measured it to be.
//!
//! On/off uses the same record Windows itself uses: the 12-byte value under
//! `Explorer\StartupApproved`, the one Task Manager and Settings write. The Run
//! value and the shortcut are never edited, and an entry Windows keeps no
//! approval record for is listed read-only, because there is no safe path to
//! change it from here.
//!
//! The impact rating comes from the startup diagnostics log Windows writes at
//! boot (Diagnostics-Performance, event 101: the app's name and its total time).
//! When that log has no record for an app, the rating says "Not measured",
//! which is what Task Manager shows too.

use std::collections::HashMap;
use std::path::PathBuf;

use quadton_core::taskmgr::{
    approval_bytes, approval_enabled, impact_from, StartupApp, StartupImpact,
};
use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, KEY_WRITE};
use winreg::RegKey;

use crate::icons;

const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const APPROVED_RUN_USER: &str =
    r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
const APPROVED_RUN_MACHINE: &str =
    r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
const APPROVED_FOLDER_USER: &str =
    r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\StartupFolder";
const APPROVED_FOLDER_MACHINE: &str =
    r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\StartupFolder";
const UA_FOLDER: &str = r"Microsoft\Windows\Start Menu\Programs\Startup";

/// Where an entry lives. The kind decides the approval record that belongs to it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    RunUser,
    RunMachine,
    FolderUser,
    FolderMachine,
}

impl Kind {
    fn label(self) -> &'static str {
        match self {
            Kind::RunUser => "Run (this user)",
            Kind::RunMachine => "Run (all users)",
            Kind::FolderUser => "Startup folder (this user)",
            Kind::FolderMachine => "Startup folder (all users)",
        }
    }

    fn approval(self) -> (&'static str, winreg::HKEY) {
        match self {
            Kind::RunUser => (APPROVED_RUN_USER, HKEY_CURRENT_USER),
            Kind::RunMachine => (APPROVED_RUN_MACHINE, HKEY_LOCAL_MACHINE),
            Kind::FolderUser => (APPROVED_FOLDER_USER, HKEY_CURRENT_USER),
            Kind::FolderMachine => (APPROVED_FOLDER_MACHINE, HKEY_LOCAL_MACHINE),
        }
    }
}

/// How many boot records are read from the diagnostics log. A normal PC has a
/// handful; the cap keeps the read quick.
const MAX_LOG_EVENTS: u32 = 400;

/// Read the startup list. The impact map comes from `impact_records`.
pub fn list(impact: &HashMap<String, u64>) -> Result<Vec<StartupApp>, String> {
    let mut apps: Vec<StartupApp> = Vec::new();
    for (kind, hive, path) in [
        (Kind::RunUser, HKEY_CURRENT_USER, RUN_KEY),
        (Kind::RunMachine, HKEY_LOCAL_MACHINE, RUN_KEY),
    ] {
        let Ok(key) = RegKey::predef(hive).open_subkey_with_flags(path, KEY_READ) else {
            // A machine where this key cannot be read is not an error: the other
            // sources still answer.
            continue;
        };
        for (name, value) in key.enum_values().filter_map(|entry| entry.ok()) {
            if name.trim().is_empty() {
                continue;
            }
            let command = match value.vtype {
                winreg::enums::REG_SZ | winreg::enums::REG_EXPAND_SZ => {
                    let text: String = value.to_string();
                    if text.trim().is_empty() {
                        None
                    } else {
                        Some(text)
                    }
                }
                _ => None,
            };
            apps.push(entry(kind, name.clone(), command, impact));
        }
    }

    for (kind, folder) in [
        (Kind::FolderUser, user_startup_folder()),
        (Kind::FolderMachine, machine_startup_folder()),
    ] {
        let Some(folder) = folder else {
            continue;
        };
        let Ok(entries) = std::fs::read_dir(&folder) else {
            continue;
        };
        for item in entries.flatten() {
            let path = item.path();
            if !path.is_file() {
                continue;
            }
            let is_shortcut = path
                .extension()
                .map(|ext| ext.eq_ignore_ascii_case("lnk"))
                .unwrap_or(false);
            if !is_shortcut {
                continue;
            }
            let Some(name) = path
                .file_name()
                .map(|name| name.to_string_lossy().to_string())
            else {
                continue;
            };
            apps.push(entry(
                kind,
                name,
                Some(path.to_string_lossy().to_string()),
                impact,
            ));
        }
    }

    apps.sort_by(|a, b| {
        // Enabled first, then by name: the same order Windows shows.
        b.enabled
            .unwrap_or(true)
            .cmp(&a.enabled.unwrap_or(true))
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    apps.dedup_by(|a, b| a.name.eq_ignore_ascii_case(&b.name) && a.source == b.source);
    Ok(apps)
}

fn entry(
    kind: Kind,
    name: String,
    command: Option<String>,
    impact: &HashMap<String, u64>,
) -> StartupApp {
    let enabled = approval_state(kind, &name);
    let exe = command.as_deref().and_then(executable_path);
    let publisher = exe.as_deref().and_then(icons::publisher);
    let key = match &exe {
        Some(path) => file_name_lower(path),
        None => name.to_lowercase(),
    };
    let cpu_ms = impact.get(&key).copied();
    let rating = impact_from(enabled, cpu_ms, None);
    let measure = match (rating, cpu_ms) {
        (StartupImpact::None, _) => Some("Turned off, so it did not run at startup.".to_string()),
        (StartupImpact::NotMeasured, _) => Some(
            "Windows has no startup measurement for this app yet. Restart the PC to measure it."
                .to_string(),
        ),
        (_, Some(ms)) => Some(format!(
            "Windows recorded {ms} ms of delay at its last startup measurement (startup diagnostics log)."
        )),
        (_, None) => None,
    };
    StartupApp {
        name,
        publisher,
        source: kind.label().to_string(),
        enabled,
        impact: rating,
        impact_measure: measure,
        command,
        can_toggle: enabled.is_some(),
    }
}

/// The approval record Windows keeps for this entry, if any.
fn approval_state(kind: Kind, name: &str) -> Option<bool> {
    let (path, hive) = kind.approval();
    let key = RegKey::predef(hive)
        .open_subkey_with_flags(path, KEY_READ)
        .ok()?;
    let bytes: Vec<u8> = key.get_raw_value(name).ok()?.bytes;
    approval_enabled(&bytes)
}

/// Turn one startup entry on or off through its approval record.
///
/// Only entries that already have a record can be changed: Windows keeps the
/// record for everything it lists, and writing one for an entry that has none
/// would not be the same path Task Manager uses.
pub fn set_enabled(name: &str, source: &str, enabled: bool) -> Result<String, String> {
    let kind = kind_for_source(source)
        .ok_or_else(|| "That startup entry's source is not one this app can change.".to_string())?;
    let (path, hive) = kind.approval();
    if approval_state(kind, name).is_none() {
        return Err(format!(
            "{name} has no Windows startup approval record, so this app will not change it. Use Windows' own startup settings for that entry."
        ));
    }
    // SAFETY: none. The write goes through the registry API, to the exact value
    // Windows itself writes, and never touches the Run value or the shortcut.
    let key = RegKey::predef(hive)
        .open_subkey_with_flags(path, KEY_READ | KEY_WRITE)
        .map_err(|error| {
            format!("Windows would not open the startup approval record: {error}. It may need administrator rights.")
        })?;
    key.set_raw_value(
        name,
        &winreg::RegValue {
            bytes: approval_bytes(enabled).to_vec(),
            vtype: winreg::enums::REG_BINARY,
        },
    )
    .map_err(|error| format!("Windows refused to change {name}: {error}"))?;
    Ok(if enabled {
        format!("{name} will start with Windows again.")
    } else {
        format!("{name} will not start with Windows. It stays installed.")
    })
}

fn kind_for_source(source: &str) -> Option<Kind> {
    match source {
        "Run (this user)" => Some(Kind::RunUser),
        "Run (all users)" => Some(Kind::RunMachine),
        "Startup folder (this user)" => Some(Kind::FolderUser),
        "Startup folder (all users)" => Some(Kind::FolderMachine),
        _ => None,
    }
}

fn user_startup_folder() -> Option<PathBuf> {
    let appdata = std::env::var_os("APPDATA")?;
    Some(PathBuf::from(appdata).join(UA_FOLDER))
}

fn machine_startup_folder() -> Option<PathBuf> {
    let program_data = std::env::var_os("PROGRAMDATA")?;
    Some(PathBuf::from(program_data).join(UA_FOLDER))
}

/// The executable a Run command names: quotes first, then up to `.exe`.
fn executable_path(command: &str) -> Option<String> {
    let trimmed = command.trim();
    if trimmed.is_empty() {
        return None;
    }
    if let Some(rest) = trimmed.strip_prefix('"') {
        let end = rest.find('"')?;
        let path = &rest[..end];
        return (!path.is_empty()).then(|| path.to_string());
    }
    let lower = trimmed.to_lowercase();
    if let Some(index) = lower.find(".exe") {
        return Some(trimmed[..index + 4].to_string());
    }
    trimmed.split_whitespace().next().map(str::to_string)
}

fn file_name_lower(path: &str) -> String {
    path.rsplit(['\\', '/'])
        .next()
        .unwrap_or(path)
        .to_lowercase()
}

/// Startup delay per app, in milliseconds, from the Windows startup diagnostics
/// log. Keyed by the executable's file name and by the app's own name.
///
/// The log is written at boot by Windows itself. A PC with the log turned off,
/// or an app that has not started since, simply has no record, and then the
/// rating says "Not measured".
pub fn impact_records() -> HashMap<String, u64> {
    let mut map = HashMap::new();
    let Ok(output) = std::process::Command::new("wevtutil")
        .args([
            "qe",
            "Microsoft-Windows-Diagnostics-Performance/Operational",
            "/q:*[System[(EventID=101)]]",
            "/f:xml",
            "/rd:true",
            &format!("/c:{MAX_LOG_EVENTS}"),
        ])
        .output()
    else {
        return map;
    };
    if !output.status.success() {
        return map;
    }
    let text = String::from_utf8_lossy(&output.stdout);
    for event in text.split("<Event").skip(1) {
        let name = data_field(event, "Name");
        let Some(cpu_ms) = data_field(event, "TotalTime").and_then(|value| value.parse().ok())
        else {
            continue;
        };
        if let Some(name) = name {
            let key = name.to_lowercase();
            map.entry(key).or_insert(cpu_ms);
        }
        if let Some(path) = data_field(event, "Path") {
            let key = file_name_lower(&path);
            map.entry(key).or_insert(cpu_ms);
        }
    }
    map
}

/// The text inside `<Data Name="field">value</Data>`, when it is present.
fn data_field(event: &str, field: &str) -> Option<String> {
    let marker = format!("Name=\"{field}\"");
    let start = event.find(&marker)?;
    let open = event[start..].find('>')? + start + 1;
    let end = event[open..].find('<')? + open;
    let value = event[open..end].trim();
    (!value.is_empty()).then(|| value.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_quoted_command_gives_the_exe_path() {
        assert_eq!(
            executable_path(r#""C:\Program Files\App\app.exe" --tray"#).as_deref(),
            Some(r"C:\Program Files\App\app.exe")
        );
    }

    #[test]
    fn a_plain_command_gives_the_exe_path() {
        assert_eq!(
            executable_path(r"C:\Tools\run.exe /start").as_deref(),
            Some(r"C:\Tools\run.exe")
        );
    }

    #[test]
    fn a_command_with_no_exe_falls_back_to_the_first_word() {
        assert_eq!(executable_path("cmd /c start app").as_deref(), Some("cmd"));
        assert_eq!(executable_path("   "), None);
    }

    #[test]
    fn file_names_drop_the_folder_and_the_case() {
        assert_eq!(file_name_lower(r"C:\Apps\Thing.EXE"), "thing.exe");
    }

    #[test]
    fn a_data_field_is_read_from_the_event_xml() {
        let xml = r#"<Data Name="Name">OneDrive</Data><Data Name="TotalTime">1240</Data>"#;
        assert_eq!(data_field(xml, "Name").as_deref(), Some("OneDrive"));
        assert_eq!(data_field(xml, "TotalTime").as_deref(), Some("1240"));
        assert_eq!(data_field(xml, "Path"), None);
    }

    #[test]
    fn only_the_four_known_sources_can_be_changed() {
        assert_eq!(kind_for_source("Run (this user)"), Some(Kind::RunUser));
        assert_eq!(kind_for_source("Anything else"), None);
    }
}
