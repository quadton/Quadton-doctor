//! `--diagnostics` and the in-app diagnostics page share this report.
//!
//! It prints only local data. No network, no upload, no usernames beyond a
//! shortened `%USERPROFILE%` prefix.

use std::fmt::Write as _;
use std::path::Path;

use sysinfo::{Disks, Networks, ProcessesToUpdate, System};

use crate::monitoring::startup;

pub fn run() -> i32 {
    attach_console();
    print!("{}", report());
    0
}

/// Build the same text for the CLI flag and the in-app copy button.
pub fn report() -> String {
    let mut out = String::new();
    let _ = writeln!(out, "Quadton Doctor diagnostics");
    let _ = writeln!(out, "app version: {}", env!("CARGO_PKG_VERSION"));
    match windows_version() {
        Ok(version) => {
            let _ = writeln!(out, "windows: {version}");
        }
        Err(error) => {
            let _ = writeln!(out, "windows: FAILED: {error}");
        }
    }
    let _ = writeln!(
        out,
        "administrator: {}",
        if crate::winapi::is_admin() {
            "yes"
        } else {
            "no"
        }
    );

    let mut system = System::new();
    system.refresh_cpu_usage();
    let cpus = system.cpus();
    if let Some(first) = cpus.first() {
        let _ = writeln!(
            out,
            "cpu: OK ({} cores, {})",
            cpus.len(),
            first.brand().trim()
        );
    } else {
        let _ = writeln!(out, "cpu: FAILED: Windows did not report a processor");
    }

    system.refresh_memory();
    if system.total_memory() == 0 {
        let _ = writeln!(
            out,
            "memory: FAILED: Windows did not report installed memory"
        );
    } else {
        let _ = writeln!(
            out,
            "memory: OK ({} installed, {} available)",
            size(system.total_memory()),
            size(system.available_memory())
        );
    }

    system.refresh_processes(ProcessesToUpdate::All, true);
    let process_count = system.processes().len();
    if process_count == 0 {
        let _ = writeln!(out, "processes: FAILED: the process list was empty");
    } else {
        let _ = writeln!(out, "processes: OK ({process_count} running)");
    }

    let disks = Disks::new_with_refreshed_list();
    if disks.is_empty() {
        let _ = writeln!(out, "disks: FAILED: Windows did not report a volume");
    } else {
        let _ = writeln!(out, "disks: OK ({} volumes)", disks.len());
    }

    let networks = Networks::new_with_refreshed_list();
    if networks.is_empty() {
        let _ = writeln!(out, "network interfaces: FAILED: no interface was reported");
    } else {
        let _ = writeln!(
            out,
            "network interfaces: OK ({} interfaces, counters only)",
            networks.len()
        );
    }

    match startup::read_startup_entries().count {
        Some(count) => {
            let _ = writeln!(out, "startup apps: OK ({count} registered)");
        }
        None => {
            let _ = writeln!(
                out,
                "startup apps: FAILED: the Windows Run registry keys could not be read"
            );
        }
    }

    let roots = crate::actions::clean::roots();
    if roots.is_empty() {
        let _ = writeln!(out, "temp roots: FAILED: no TEMP folder was found");
    } else {
        let _ = writeln!(out, "temp roots:");
        for root in &roots {
            let free = free_space(root, &disks)
                .map(size)
                .unwrap_or_else(|| "unknown".to_string());
            let _ = writeln!(out, "  {} free {}", shorten(root), free);
        }
    }

    out
}

fn windows_version() -> Result<String, String> {
    use winreg::enums::{HKEY_LOCAL_MACHINE, KEY_READ};
    use winreg::RegKey;

    let key = RegKey::predef(HKEY_LOCAL_MACHINE)
        .open_subkey_with_flags(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion", KEY_READ)
        .map_err(|error| format!("could not read the version key: {error}"))?;
    let product: String = key
        .get_value("ProductName")
        .unwrap_or_else(|_| "Windows".to_string());
    let display: String = key.get_value("DisplayVersion").unwrap_or_default();
    let build: String = key.get_value("CurrentBuildNumber").unwrap_or_default();
    let ubr: u32 = key.get_value("UBR").unwrap_or(0);

    let mut text = product;
    if !display.trim().is_empty() {
        text.push(' ');
        text.push_str(display.trim());
    }
    if !build.trim().is_empty() {
        text.push_str(&format!(" (build {build}.{ubr})"));
    }
    Ok(text)
}

fn free_space(root: &Path, disks: &Disks) -> Option<u64> {
    let root = root.to_string_lossy().to_lowercase();
    disks
        .iter()
        .filter(|disk| root.starts_with(&disk.mount_point().to_string_lossy().to_lowercase()))
        .max_by_key(|disk| disk.mount_point().as_os_str().len())
        .map(|disk| disk.available_space())
}

/// Replace a home folder prefix so a report does not reveal the user name.
fn shorten(path: &Path) -> String {
    let text = path.display().to_string();
    let mut prefixes: Vec<String> = Vec::new();
    for variable in ["USERPROFILE", "HOME"] {
        if let Some(value) = std::env::var_os(variable) {
            let value = value.to_string_lossy().to_string();
            if !value.is_empty() {
                prefixes.push(value);
            }
        }
    }
    let shortened = redact(&text, &prefixes);
    if shortened != text {
        return shortened;
    }
    // A TEMP folder can sit outside the profile, on another drive for example.
    // The user-name folder is still in the path, so replace that one segment.
    for prefix in &prefixes {
        if let Some(name) = Path::new(prefix).file_name().and_then(|name| name.to_str()) {
            if let Some(rest) = hide_user_segment(&text, name) {
                return rest;
            }
        }
    }
    text
}

/// Replace a home prefix, ignoring case. The byte offsets are only used when
/// `str::get` returns `Some`, so a strange case fold cannot split a character.
fn redact(text: &str, prefixes: &[String]) -> String {
    for prefix in prefixes {
        if prefix.is_empty() {
            continue;
        }
        let Some(head) = text.get(..prefix.len()) else {
            continue;
        };
        if head.to_lowercase() == prefix.to_lowercase() {
            let rest = text.get(prefix.len()..).unwrap_or("");
            return format!("%USERPROFILE%{rest}");
        }
    }
    text.to_string()
}

/// Replace a folder named after the user with `%USERPROFILE%`, wherever it is.
fn hide_user_segment(text: &str, name: &str) -> Option<String> {
    let wanted = name.to_lowercase();
    for (index, _) in text.match_indices(['\\', '/']) {
        let rest = text.get(index + 1..)?;
        let end = rest.find(['\\', '/']).unwrap_or(rest.len());
        if rest.get(..end)?.to_lowercase() == wanted {
            let tail = rest.get(end..)?;
            return Some(format!("%USERPROFILE%{tail}"));
        }
    }
    None
}

fn size(bytes: u64) -> String {
    const UNITS: [&str; 4] = ["B", "KB", "MB", "GB"];
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    format!("{value:.1} {}", UNITS[unit])
}

#[cfg(windows)]
fn attach_console() {
    use windows_sys::Win32::System::Console::{AttachConsole, ATTACH_PARENT_PROCESS};
    // SAFETY: AttachConsole only links this GUI process to the console that ran
    // it, so stdout reaches the user. A failure leaves stdout closed; it panics
    // on nothing and needs no handle to close.
    unsafe {
        AttachConsole(ATTACH_PARENT_PROCESS);
    }
}

#[cfg(not(windows))]
fn attach_console() {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_profile_prefix_is_hidden() {
        let text = r"C:\Users\Ann\AppData\Local\Temp";
        assert_eq!(
            redact(text, &[r"c:\users\ann".to_string()]),
            r"%USERPROFILE%\AppData\Local\Temp"
        );
    }

    #[test]
    fn a_temp_folder_outside_the_profile_hides_the_user_name() {
        let text = r"D:\Users\Ann\Temp";
        assert_eq!(
            hide_user_segment(text, "Ann").as_deref(),
            Some(r"%USERPROFILE%\Temp")
        );
        assert_eq!(hide_user_segment(text, "Bob"), None);
        assert_eq!(hide_user_segment(r"C:\Temp", "Ann"), None);
    }

    #[test]
    fn strange_case_folding_cannot_split_a_character() {
        // The uppercase sharp s folds to a shorter string in bytes.
        let text = "ß/tmp";
        assert_eq!(redact(text, &["ẞ".to_string()]), text);
        // A prefix longer than the text must not be sliced either.
        assert_eq!(redact("a", &["İstanbul".to_string()]), "a");
        assert_eq!(redact("", &["".to_string()]), "");
    }
}
