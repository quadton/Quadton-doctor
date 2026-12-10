//! Startup apps, read from the two Run keys. Read-only: v1 never disables them.

use quadton_core::StartupStats;

pub fn read_startup_entries() -> StartupStats {
    use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ};
    use winreg::RegKey;

    let mut names = Vec::new();
    let mut readable = false;
    let paths = [
        r"Software\Microsoft\Windows\CurrentVersion\Run",
        r"Software\Microsoft\Windows\CurrentVersion\RunOnce",
    ];
    for hive in [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE] {
        for path in paths {
            if let Ok(key) = RegKey::predef(hive).open_subkey_with_flags(path, KEY_READ) {
                readable = true;
                for (name, _value) in key.enum_values().filter_map(|entry| entry.ok()) {
                    names.push(name);
                }
            }
        }
    }
    names.sort();
    names.dedup();

    if !readable {
        return StartupStats::default();
    }
    StartupStats {
        count: Some(names.len()),
        names,
    }
}
