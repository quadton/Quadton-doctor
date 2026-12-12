//! Per-process details for the details panel: command line, owner, parent,
//! start time, total processor time and memory.
//!
//! Windows refuses some of these for protected processes (system, antivirus,
//! another account's window). Each refusal is a `None`, which the UI shows as
//! "not available", never as a zero.
//!
//! `taskmgr::format_cpu_time` and the rest of the wording rules live in the
//! core crate, where they are tested without a Windows session.

use std::collections::HashMap;

use quadton_core::taskmgr::ProcessDetails;
use sysinfo::{Pid, ProcessesToUpdate, System, Users};
use windows_sys::Win32::Foundation::{CloseHandle, FILETIME, HANDLE};
use windows_sys::Win32::System::ProcessStatus::{
    GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX,
};
use windows_sys::Win32::System::Threading::{
    GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
};

/// 100 ns units between 1601 (Windows time) and 1970 (Unix time).
const EPOCH_OFFSET_100NS: u64 = 116_444_736_000_000_000;

/// Read everything the details panel shows for one process.
///
/// The process is refreshed on its own, so this never re-reads the whole list.
/// A process that ended between the list and the click gets a details answer
/// with every optional field empty; the UI then says it is no longer running.
pub fn process_details(pid: u32) -> ProcessDetails {
    let mut details = ProcessDetails {
        pid,
        ..Default::default()
    };
    let sys_pid = Pid::from_u32(pid);
    let mut system = System::new();
    system.refresh_processes(ProcessesToUpdate::Some(&[sys_pid]), true);

    if let Some(process) = system.process(sys_pid) {
        details.name = process.name().to_string_lossy().to_string();
        let command: Vec<String> = process
            .cmd()
            .iter()
            .map(|part| part.to_string_lossy().to_string())
            .collect();
        if !command.is_empty() {
            details.command_line = Some(join_command(&command));
        }
        details.parent_pid = process.parent().map(|parent| parent.as_u32());
        let started = process.start_time();
        if started > 0 {
            details.started_at = Some(started);
        }
        if let Some(uid) = process.user_id() {
            let users = Users::new_with_refreshed_list();
            if let Some(user) = users.get_user_by_id(uid) {
                let name = user.name().trim();
                if !name.is_empty() {
                    details.user = Some(name.to_string());
                }
            }
        }
    }

    // The parent's name, when the parent is still running.
    if let Some(parent_pid) = details.parent_pid {
        let mut parents = System::new();
        parents.refresh_processes(ProcessesToUpdate::Some(&[Pid::from_u32(parent_pid)]), true);
        if let Some(parent) = parents.process(Pid::from_u32(parent_pid)) {
            details.parent_name = Some(parent.name().to_string_lossy().to_string());
        }
    }

    if let Some(times) = process_times(pid) {
        details.cpu_time_secs = times.0;
        if details.started_at.is_none() {
            details.started_at = times.1;
        }
    }
    if let Some((working_set, private)) = process_memory(pid) {
        details.working_set = Some(working_set);
        details.private_bytes = Some(private);
    }
    details
}

/// The account that owns each running process, keyed by PID.
///
/// This is one pass over the process list, done only when the accounts view
/// asks for it. A process Windows will not name is simply absent from the map,
/// and the users view then shows it in its own "account not available" row.
pub fn accounts_by_pid() -> HashMap<u32, String> {
    let mut system = System::new();
    system.refresh_processes(ProcessesToUpdate::All, true);
    let users = Users::new_with_refreshed_list();
    let mut accounts = HashMap::new();
    for (pid, process) in system.processes() {
        let Some(uid) = process.user_id() else {
            continue;
        };
        let Some(user) = users.get_user_by_id(uid) else {
            continue;
        };
        let name = user.name().trim();
        if !name.is_empty() {
            accounts.insert(pid.as_u32(), name.to_string());
        }
    }
    accounts
}

/// Command lines keep their own spacing inside an argument, so each part that
/// contains a space is quoted again for reading.
fn join_command(parts: &[String]) -> String {
    parts
        .iter()
        .map(|part| {
            if part.is_empty() {
                "\"\"".to_string()
            } else if part.contains(' ') && !part.starts_with('"') {
                format!("\"{part}\"")
            } else {
                part.clone()
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Total processor time in seconds and the start time, from one open handle.
fn process_times(pid: u32) -> Option<(Option<u64>, Option<u64>)> {
    // SAFETY: the handle is opened here, checked for null, and closed on every
    // path. The four FILETIME outputs are live locals that Windows fills in.
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if handle.is_null() {
            return None;
        }
        let mut created = FILETIME {
            dwLowDateTime: 0,
            dwHighDateTime: 0,
        };
        let mut exited = created;
        let mut kernel = created;
        let mut user = created;
        let ok = GetProcessTimes(handle, &mut created, &mut exited, &mut kernel, &mut user);
        let _ = CloseHandle(handle);
        if ok == 0 {
            return None;
        }
        let cpu_100ns = filetime_u64(kernel).saturating_add(filetime_u64(user));
        let created_100ns = filetime_u64(created);
        let cpu = Some(cpu_100ns / 10_000_000);
        let started = (created_100ns > EPOCH_OFFSET_100NS)
            .then_some((created_100ns - EPOCH_OFFSET_100NS) / 10_000_000);
        Some((cpu, started))
    }
}

/// Working set and private bytes, in bytes, from one open handle.
fn process_memory(pid: u32) -> Option<(u64, u64)> {
    // SAFETY: the handle is opened and closed here, and the counters struct is
    // a live local whose own `cb` field carries its size, which is what the
    // call requires. It writes only into that struct.
    unsafe {
        let handle: HANDLE = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if handle.is_null() {
            return None;
        }
        let mut counters: PROCESS_MEMORY_COUNTERS_EX = std::mem::zeroed();
        counters.cb = std::mem::size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32;
        let ok = GetProcessMemoryInfo(
            handle,
            &mut counters as *mut PROCESS_MEMORY_COUNTERS_EX as *mut PROCESS_MEMORY_COUNTERS,
            counters.cb,
        );
        let _ = CloseHandle(handle);
        if ok == 0 {
            return None;
        }
        Some((counters.WorkingSetSize as u64, counters.PrivateUsage as u64))
    }
}

fn filetime_u64(time: FILETIME) -> u64 {
    ((time.dwHighDateTime as u64) << 32) | time.dwLowDateTime as u64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arguments_with_spaces_are_quoted_again() {
        let line = join_command(&[
            r"C:\Program Files\App\app.exe".to_string(),
            "--tray".to_string(),
            "a b".to_string(),
        ]);
        assert_eq!(line, r#""C:\Program Files\App\app.exe" --tray "a b""#);
    }

    #[test]
    fn an_empty_argument_is_shown_as_empty_quotes() {
        assert_eq!(join_command(&[String::new()]), "\"\"");
    }

    #[test]
    fn a_filetime_round_trips() {
        let time = FILETIME {
            dwLowDateTime: 1,
            dwHighDateTime: 2,
        };
        assert_eq!(filetime_u64(time), (2u64 << 32) | 1);
    }

    #[test]
    fn details_for_this_process_answer_something() {
        // This runs on Windows. The command line and the owner should be
        // readable for our own process; a refusal is still a valid answer.
        let details = process_details(std::process::id());
        assert_eq!(details.pid, std::process::id());
        assert!(!details.name.is_empty());
        assert!(details.working_set.unwrap_or(0) > 0);
    }
}
