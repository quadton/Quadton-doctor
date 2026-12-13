//! Checks that must pass before any process is ended.
//!
//! Kept free of Windows calls so the rules can be unit tested everywhere.

use std::process;

use crate::model::ProcInfo;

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

/// One app's memory, as the list and the report show it.
///
/// `total` adds the app's processes together, which is what Task Manager does
/// for an app with helper processes. `main_name` and `main_bytes` are the
/// largest process on its own, so the row can show both numbers and never
/// hides that helpers were added.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppMemory {
    pub label: String,
    pub total: u64,
    pub main_name: String,
    pub main_bytes: u64,
    pub count: usize,
}

impl AppMemory {
    /// True when the total includes helper processes, so the screen can say so.
    pub fn has_helpers(&self) -> bool {
        self.count > 1
    }
}

/// Per-app memory from the process list, one entry per app label.
///
/// Every `ProcInfo::memory` is a private working set, the number Task Manager's
/// Memory column shows. A process that is not the main one is a helper, and it
/// is added only when the screen says that it was added.
pub fn app_memory(processes: &[ProcInfo]) -> Vec<AppMemory> {
    let mut totals: Vec<AppMemory> = Vec::new();
    for process in processes {
        match totals
            .iter_mut()
            .find(|entry| entry.label == process.app_label)
        {
            Some(entry) => {
                entry.total = entry.total.saturating_add(process.memory);
                entry.count += 1;
                if process.memory > entry.main_bytes {
                    entry.main_bytes = process.memory;
                    entry.main_name = process.name.clone();
                }
            }
            None => totals.push(AppMemory {
                label: process.app_label.clone(),
                total: process.memory,
                main_name: process.name.clone(),
                main_bytes: process.memory,
                count: 1,
            }),
        }
    }
    totals
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::ProcInfo;

    fn process(pid: u32, name: &str, memory: u64) -> ProcInfo {
        ProcInfo {
            pid,
            name: name.to_string(),
            exe: Some(format!(r"C:\Apps\{name}")),
            app: name.to_string(),
            group_key: format!(r"c:\apps\{name}"),
            app_label: crate::format::app_label(name),
            cpu: 0.0,
            memory,
            disk_read_total: 0,
            disk_write_total: 0,
            disk_read_per_sec: 0,
            disk_write_per_sec: 0,
            background: true,
            connections: 0,
            responding: None,
        }
    }

    #[test]
    fn an_app_with_helper_processes_shows_the_total_and_the_main_one() {
        // The main window and two helpers, all under one label.
        let mb = 1_048_576u64;
        let rows = vec![
            process(10, "chrome.exe", 300 * mb),
            process(11, "chrome.exe", 120 * mb),
            process(12, "chrome.exe", 80 * mb),
        ];
        let totals = app_memory(&rows);
        assert_eq!(totals.len(), 1);
        let app = &totals[0];
        assert_eq!(app.label, "Chrome");
        assert_eq!(app.count, 3);
        assert_eq!(app.total, 500 * mb);
        // The main process is named on its own, so nothing is hidden.
        assert_eq!(app.main_bytes, 300 * mb);
        assert_eq!(app.main_name, "chrome.exe");
        assert!(app.has_helpers());
    }

    #[test]
    fn one_process_has_no_helpers_and_shows_its_own_size() {
        let mb = 1_048_576u64;
        let totals = app_memory(&[process(20, "notepad.exe", 8 * mb)]);
        assert_eq!(totals.len(), 1);
        assert_eq!(totals[0].total, 8 * mb);
        assert_eq!(totals[0].main_bytes, 8 * mb);
        assert!(!totals[0].has_helpers());
    }

    #[test]
    fn an_empty_list_has_no_apps() {
        assert!(app_memory(&[]).is_empty());
    }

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
