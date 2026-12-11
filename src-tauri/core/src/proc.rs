//! Checks that must pass before any process is ended.
//!
//! Kept free of Windows calls so the rules can be unit tested everywhere.

use std::process;

/// Refuse targets that Windows protects or that would end this app itself.
pub fn check_kill_target(pid: u32, self_pid: u32) -> Result<(), String> {
    if pid <= 4 {
        return Err("Windows does not let any app end this process. Nothing changed.".to_string());
    }
    if pid == self_pid {
        return Err("That is Quadton Doctor itself. Nothing changed.".to_string());
    }
    Ok(())
}

/// Convenience wrapper that uses the current process id.
pub fn check_own_target(pid: u32) -> Result<(), String> {
    check_kill_target(pid, process::id())
}

/// The key that groups one app's processes into one row.
///
/// The full exe path keeps two installs of the same file name apart, so
/// "Chrome" from a portable folder is not mixed with an installed Chrome.
/// Windows paths compare without case. A process with no path falls back to its
/// exe name, and an empty name still gets a stable key.
pub fn group_key(exe: Option<&str>, name: &str) -> String {
    let base = exe.map(str::trim).filter(|path| !path.is_empty());
    let base = base.unwrap_or_else(|| name.trim());
    let key = base.replace('/', "\\").to_lowercase();
    if key.is_empty() {
        "unknown-app".to_string()
    } else {
        key
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pid_zero_is_refused() {
        assert!(check_kill_target(0, 999).is_err());
    }

    #[test]
    fn system_pids_are_refused() {
        for pid in 1..=4 {
            assert!(check_kill_target(pid, 999).is_err(), "pid {pid} accepted");
        }
    }

    #[test]
    fn this_app_is_refused() {
        assert!(check_kill_target(4242, 4242).is_err());
    }

    #[test]
    fn a_normal_pid_passes_the_guard() {
        assert!(check_kill_target(5, 4242).is_ok());
        assert!(check_kill_target(u32::MAX, 4242).is_ok());
    }

    #[test]
    fn the_group_key_is_the_full_exe_path_without_case() {
        assert_eq!(
            group_key(
                Some(r"C:\Program Files\Google\Chrome\chrome.exe"),
                "chrome.exe"
            ),
            r"c:\program files\google\chrome\chrome.exe"
        );
        assert_eq!(
            group_key(Some("D:/Apps/chrome.exe"), "chrome.exe"),
            r"d:\apps\chrome.exe"
        );
    }

    #[test]
    fn two_installs_of_one_name_get_two_keys() {
        assert_ne!(
            group_key(Some(r"C:\A\tool.exe"), "tool.exe"),
            group_key(Some(r"D:\B\tool.exe"), "tool.exe")
        );
    }

    #[test]
    fn a_missing_path_falls_back_to_the_name() {
        assert_eq!(group_key(None, "Notepad.exe"), "notepad.exe");
        assert_eq!(group_key(Some("   "), "notepad.exe"), "notepad.exe");
    }

    #[test]
    fn empty_names_still_get_one_shared_key() {
        assert_eq!(group_key(None, ""), "unknown-app");
    }
}
