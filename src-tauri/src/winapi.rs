//! All Windows API calls live here, so the rest of the app stays readable.
//!
//! Every function returns a plain-English error instead of panicking.

use std::collections::{HashMap, HashSet};

use windows_sys::Win32::Foundation::{
    CloseHandle, GetLastError, GlobalFree, BOOL, ERROR_INSUFFICIENT_BUFFER, HWND, LPARAM,
};
use windows_sys::Win32::NetworkManagement::IpHelper::{
    GetExtendedTcpTable, MIB_TCPTABLE_OWNER_PID, TCP_TABLE_OWNER_PID_ALL,
};
use windows_sys::Win32::Networking::WinSock::AF_INET;
use windows_sys::Win32::Storage::FileSystem::SYNCHRONIZE;
use windows_sys::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData,
};
use windows_sys::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};
use windows_sys::Win32::System::Ole::CF_UNICODETEXT;
use windows_sys::Win32::System::Threading::{
    OpenProcess, TerminateProcess, WaitForSingleObject, PROCESS_TERMINATE,
};
use windows_sys::Win32::UI::Shell::{IsUserAnAdmin, ShellExecuteW};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetWindowThreadProcessId, IsWindowVisible, SW_SHOWNORMAL,
};

pub fn is_admin() -> bool {
    unsafe { IsUserAnAdmin() != 0 }
}

/// PIDs that own a visible top-level window. Everything else counts as background.
pub fn visible_window_pids() -> HashSet<u32> {
    unsafe extern "system" fn visit(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let pids = &mut *(lparam as *mut HashSet<u32>);
        if IsWindowVisible(hwnd) != 0 {
            let mut pid = 0u32;
            GetWindowThreadProcessId(hwnd, &mut pid);
            if pid != 0 {
                pids.insert(pid);
            }
        }
        1
    }

    let mut pids = HashSet::new();
    unsafe {
        EnumWindows(Some(visit), &mut pids as *mut _ as LPARAM);
    }
    pids
}

/// Open TCP connections per process. Windows does not give per-app byte counts,
/// so the network tip uses these counts together with the total speed.
pub fn connection_counts() -> HashMap<u32, u32> {
    let mut counts = HashMap::new();
    unsafe {
        let mut size: u32 = 0;
        let first = GetExtendedTcpTable(
            std::ptr::null_mut(),
            &mut size,
            0,
            AF_INET as u32,
            TCP_TABLE_OWNER_PID_ALL,
            0,
        );
        if first != ERROR_INSUFFICIENT_BUFFER || size == 0 {
            return counts;
        }
        let mut buffer = vec![0u8; size as usize];
        let second = GetExtendedTcpTable(
            buffer.as_mut_ptr() as *mut _,
            &mut size,
            0,
            AF_INET as u32,
            TCP_TABLE_OWNER_PID_ALL,
            0,
        );
        if second != 0 {
            return counts;
        }
        let table = buffer.as_ptr() as *const MIB_TCPTABLE_OWNER_PID;
        if table.is_null() {
            return counts;
        }
        let entries = (*table).dwNumEntries as usize;
        if entries == 0 {
            return counts;
        }
        let rows = std::slice::from_raw_parts((*table).table.as_ptr(), entries);
        for row in rows {
            *counts.entry(row.dwOwningPid).or_insert(0) += 1;
        }
    }
    counts
}

pub fn terminate(pid: u32) -> Result<(), String> {
    unsafe {
        let handle = OpenProcess(PROCESS_TERMINATE, 0, pid);
        if handle.is_null() {
            return Err(error_text(GetLastError()));
        }
        let ok = TerminateProcess(handle, 1);
        let code = GetLastError();
        let _ = CloseHandle(handle);
        if ok == 0 {
            Err(error_text(code))
        } else {
            Ok(())
        }
    }
}

/// True when the process is gone within `timeout_ms`.
pub fn wait_for_exit(pid: u32, timeout_ms: u32) -> bool {
    unsafe {
        let handle = OpenProcess(SYNCHRONIZE, 0, pid);
        if handle.is_null() {
            // No handle means it already exited, or Windows hides it from us.
            return true;
        }
        let result = WaitForSingleObject(handle, timeout_ms);
        let _ = CloseHandle(handle);
        result == 0
    }
}

pub fn relaunch_elevated() -> Result<(), String> {
    let exe =
        std::env::current_exe().map_err(|error| format!("Could not find this app: {error}"))?;
    let verb = wide("runas");
    let file = wide(&exe.to_string_lossy());
    let result = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            verb.as_ptr(),
            file.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            SW_SHOWNORMAL,
        )
    };
    let code = result as isize;
    if code <= 32 {
        return Err(match code {
            5 => "You said no to the Windows admin prompt. Nothing changed.".to_string(),
            31 => "Windows could not open an admin copy because no administrator account is available.".to_string(),
            _ => format!("Windows could not open an admin copy (code {code})."),
        });
    }
    Ok(())
}

/// Put plain text on the clipboard. Used by the process right-click summary.
pub fn copy_text(text: &str) -> Result<(), String> {
    let wide: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
    let bytes = wide.len() * std::mem::size_of::<u16>();
    unsafe {
        if OpenClipboard(std::ptr::null_mut()) == 0 {
            return Err("Windows would not open the clipboard. Try again.".to_string());
        }
        if EmptyClipboard() == 0 {
            CloseClipboard();
            return Err("Windows would not clear the clipboard. Try again.".to_string());
        }
        let handle = GlobalAlloc(GMEM_MOVEABLE, bytes);
        if handle.is_null() {
            CloseClipboard();
            return Err("Windows ran out of memory for the clipboard.".to_string());
        }
        let target = GlobalLock(handle) as *mut u16;
        if target.is_null() {
            GlobalFree(handle);
            CloseClipboard();
            return Err("Windows would not lock the clipboard memory.".to_string());
        }
        std::ptr::copy_nonoverlapping(wide.as_ptr(), target, wide.len());
        GlobalUnlock(handle);
        if SetClipboardData(CF_UNICODETEXT as u32, handle).is_null() {
            GlobalFree(handle);
            CloseClipboard();
            return Err("Windows would not put the summary on the clipboard.".to_string());
        }
        // The clipboard owns the memory now; do not free it here.
        CloseClipboard();
    }
    Ok(())
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

fn error_text(code: u32) -> String {
    match code {
        5 => "Windows refused: access denied. This app needs administrator rights for that."
            .to_string(),
        6 | 87 => "That process is no longer running.".to_string(),
        _ => format!("Windows refused with error {code}."),
    }
}
