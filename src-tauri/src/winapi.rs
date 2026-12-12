//! All Windows API calls live here, so the rest of the app stays readable.
//!
//! Every function returns a plain-English error instead of panicking.

use std::collections::{HashMap, HashSet};

use windows_sys::Win32::Foundation::{
    CloseHandle, GetLastError, GlobalFree, BOOL, ERROR_INSUFFICIENT_BUFFER, HANDLE, HWND, LPARAM,
};
use windows_sys::Win32::NetworkManagement::IpHelper::{
    GetExtendedTcpTable, MIB_TCPTABLE_OWNER_PID, TCP_TABLE_OWNER_PID_ALL,
};
use windows_sys::Win32::Networking::WinHttp::{
    WinHttpAddRequestHeaders, WinHttpCloseHandle, WinHttpConnect, WinHttpOpen, WinHttpOpenRequest,
    WinHttpQueryDataAvailable, WinHttpQueryHeaders, WinHttpReadData, WinHttpReceiveResponse,
    WinHttpSendRequest, WinHttpSetTimeouts, INTERNET_DEFAULT_HTTPS_PORT,
    WINHTTP_ACCESS_TYPE_DEFAULT_PROXY, WINHTTP_ADDREQ_FLAG_ADD, WINHTTP_ADDREQ_FLAG_REPLACE,
    WINHTTP_FLAG_SECURE, WINHTTP_QUERY_FLAG_NUMBER, WINHTTP_QUERY_STATUS_CODE,
};
use windows_sys::Win32::Networking::WinSock::AF_INET;
use windows_sys::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData,
};
use windows_sys::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};
use windows_sys::Win32::System::Ole::CF_UNICODETEXT;
use windows_sys::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, TerminateProcess, WaitForSingleObject,
    PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_TERMINATE,
};
use windows_sys::Win32::UI::Shell::{IsUserAnAdmin, ShellExecuteW};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetWindowThreadProcessId, IsWindowVisible, SW_SHOWNORMAL,
};

pub fn is_admin() -> bool {
    // SAFETY: IsUserAnAdmin takes no arguments and no pointers; it only reads the
    // token of the current process and returns a plain Boolean.
    unsafe { IsUserAnAdmin() != 0 }
}

/// PIDs that own a visible top-level window. Everything else counts as background.
pub fn visible_window_pids() -> HashSet<u32> {
    unsafe extern "system" fn visit(hwnd: HWND, lparam: LPARAM) -> BOOL {
        // SAFETY: EnumWindows passes back the pointer given to it by the caller
        // below, which is a live `&mut HashSet<u32>` for the whole call.
        let pids = &mut *(lparam as *mut HashSet<u32>);
        // SAFETY: `hwnd` is the window handle that EnumWindows just supplied.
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
    // SAFETY: `visit` has the WNDENUMPROC signature, and `pids` outlives the
    // call, so the pointer stays valid for every callback.
    unsafe {
        EnumWindows(Some(visit), &mut pids as *mut _ as LPARAM);
    }
    pids
}

/// Open TCP connections per process. Windows does not give per-app byte counts,
/// so the network tip uses these counts together with the total speed.
pub fn connection_counts() -> HashMap<u32, u32> {
    let mut counts = HashMap::new();
    // SAFETY: the first call asks Windows for the needed buffer size and writes
    // only to `size`. The second call gets a buffer of exactly that size with its
    // length alongside. The row pointer points into that live buffer, and only
    // `dwNumEntries` rows are read, which Windows filled in.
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

/// End one process, but only if the open handle still shows `expected` as its
/// image name. The check and the end use the same handle, so a recycled PID is
/// never hit, and this waits for that handle to signal.
pub fn terminate_named(pid: u32, expected: &str) -> Result<(), String> {
    // SAFETY: the handle is opened just below, checked for null, and closed on
    // every path. WaitForSingleObject and TerminateProcess act on that handle
    // only, and nothing is used after it is closed.
    unsafe {
        let handle = OpenProcess(
            PROCESS_TERMINATE | PROCESS_QUERY_LIMITED_INFORMATION,
            0,
            pid,
        );
        if handle.is_null() {
            return Err(error_text(GetLastError()));
        }
        match image_name(handle) {
            Some(live) if live.eq_ignore_ascii_case(expected.trim()) => {}
            Some(_) => {
                let _ = CloseHandle(handle);
                return Err(
                    "That process changed since the list was shown. Refresh and try again."
                        .to_string(),
                );
            }
            None => {
                let code = GetLastError();
                let _ = CloseHandle(handle);
                return Err(error_text(code));
            }
        }
        let ok = TerminateProcess(handle, 1);
        let code = GetLastError();
        let waited = ok != 0 && WaitForSingleObject(handle, 3_000) == 0;
        let _ = CloseHandle(handle);
        if ok == 0 {
            return Err(error_text(code));
        }
        if !waited {
            return Err(format!(
                "Windows accepted the end request for {expected} (PID {pid}) but it is still running. Nothing was confirmed."
            ));
        }
        Ok(())
    }
}

/// The file name inside the image path of an open process handle.
fn image_name(handle: HANDLE) -> Option<String> {
    let mut buffer = vec![0u16; 32_768];
    let mut size = buffer.len() as u32;
    // SAFETY: `buffer` is a live allocation of `size` UTF-16 units, which is the
    // length Windows is told about; `handle` is open for the whole call and the
    // result is copied out before it can be closed.
    let ok = unsafe { QueryFullProcessImageNameW(handle, 0, buffer.as_mut_ptr(), &mut size) };
    if ok == 0 || size == 0 {
        return None;
    }
    let path = String::from_utf16_lossy(&buffer[..size as usize]);
    Some(path.rsplit(['\\', '/']).next().unwrap_or(&path).to_string())
}

pub fn relaunch_elevated() -> Result<(), String> {
    let exe =
        std::env::current_exe().map_err(|error| format!("Could not find this app: {error}"))?;
    let verb = wide("runas");
    let file = wide(&exe.to_string_lossy());
    // SAFETY: both strings are null-terminated buffers that live until the call
    // returns, and a null parent window and working folder are allowed.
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
    // SAFETY: the clipboard is opened before it is used and closed on every path.
    // The global buffer is sized from `wide`, locked before the copy, and its
    // pointer is checked for null. On success the clipboard owns the buffer; on
    // every failure the buffer is freed here.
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

/// One HTTPS GET, with short timeouts and a cap on the body size.
///
/// Only the update check uses this, and only for the GitHub releases API. The
/// frontend has no network permission at all: the request is made here, and
/// only the version number and the link are given to the UI.
pub fn https_get(host: &str, path: &str, headers: &str) -> Result<(u16, String), String> {
    const MAX_BODY: usize = 512 * 1024;
    let agent = wide("Quadton Doctor updater");
    let host_w = wide(host);
    let path_w = wide(path);
    let verb = wide("GET");
    let headers_w = wide(headers);

    // SAFETY: every WinHTTP handle is created here, checked for null, and
    // closed on every path before the function returns. All strings are
    // null-terminated buffers that outlive the calls. The read buffer is sized
    // from the byte count Windows reported and only that many bytes are used.
    unsafe {
        let session = WinHttpOpen(
            agent.as_ptr(),
            WINHTTP_ACCESS_TYPE_DEFAULT_PROXY,
            std::ptr::null(),
            std::ptr::null(),
            0,
        );
        if session.is_null() {
            return Err("Windows could not start a network request.".to_string());
        }
        WinHttpSetTimeouts(session, 3_000, 3_000, 3_000, 6_000);

        let connect = WinHttpConnect(session, host_w.as_ptr(), INTERNET_DEFAULT_HTTPS_PORT, 0);
        if connect.is_null() {
            let _ = WinHttpCloseHandle(session);
            return Err("Windows could not reach the update server.".to_string());
        }

        let request = WinHttpOpenRequest(
            connect,
            verb.as_ptr(),
            path_w.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            std::ptr::null(),
            WINHTTP_FLAG_SECURE,
        );
        if request.is_null() {
            let _ = WinHttpCloseHandle(connect);
            let _ = WinHttpCloseHandle(session);
            return Err("Windows could not build the update request.".to_string());
        }

        let failed = |message: &str| -> Result<(u16, String), String> {
            let _ = WinHttpCloseHandle(request);
            let _ = WinHttpCloseHandle(connect);
            let _ = WinHttpCloseHandle(session);
            Err(message.to_string())
        };

        // u32::MAX means "this header string is null-terminated".
        WinHttpAddRequestHeaders(
            request,
            headers_w.as_ptr(),
            u32::MAX,
            WINHTTP_ADDREQ_FLAG_ADD | WINHTTP_ADDREQ_FLAG_REPLACE,
        );

        if WinHttpSendRequest(request, std::ptr::null(), 0, std::ptr::null(), 0, 0, 0) == 0 {
            return failed("Windows could not send the update request.");
        }
        if WinHttpReceiveResponse(request, std::ptr::null_mut()) == 0 {
            return failed("The update server did not answer.");
        }

        let mut status: u32 = 0;
        let mut status_len = std::mem::size_of::<u32>() as u32;
        if WinHttpQueryHeaders(
            request,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            std::ptr::null(),
            &mut status as *mut u32 as *mut _,
            &mut status_len,
            std::ptr::null_mut(),
        ) == 0
        {
            return failed("The update server sent no status.");
        }

        let mut body: Vec<u8> = Vec::new();
        loop {
            let mut available: u32 = 0;
            if WinHttpQueryDataAvailable(request, &mut available) == 0 {
                return failed("The update answer stopped early.");
            }
            if available == 0 {
                break;
            }
            let mut chunk = vec![0u8; available.min(64 * 1024) as usize];
            let mut read: u32 = 0;
            if WinHttpReadData(
                request,
                chunk.as_mut_ptr() as *mut _,
                chunk.len() as u32,
                &mut read,
            ) == 0
            {
                return failed("The update answer could not be read.");
            }
            if read == 0 {
                break;
            }
            body.extend_from_slice(&chunk[..read as usize]);
            if body.len() > MAX_BODY {
                break;
            }
        }

        let _ = WinHttpCloseHandle(request);
        let _ = WinHttpCloseHandle(connect);
        let _ = WinHttpCloseHandle(session);
        Ok((status as u16, String::from_utf8_lossy(&body).to_string()))
    }
}

/// Open a release page in the default browser. Only Quadton Doctor's own
/// GitHub release pages are accepted, so this can never launch anything else.
pub fn open_release(url: &str) -> Result<(), String> {
    const PREFIX: &str = "https://github.com/quadton/Quadton-doctor/releases/";
    if !url.starts_with(PREFIX) || url.len() > 300 || url.chars().any(char::is_whitespace) {
        return Err("That link is not a Quadton Doctor release page.".to_string());
    }
    let verb = wide("open");
    let file = wide(url);
    // SAFETY: both strings are null-terminated buffers that live until the call
    // returns; a null parent window and working folder are allowed.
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
    if (result as isize) <= 32 {
        return Err("Windows could not open the browser.".to_string());
    }
    Ok(())
}

/// The text Windows itself has for an error code, without the trailing newline.
///
/// Used for refusals from the service manager and the registry, so the owner
/// reads the real reason instead of a number.
pub fn error_message(code: u32) -> String {
    use windows_sys::Win32::System::Diagnostics::Debug::{
        FormatMessageW, FORMAT_MESSAGE_FROM_SYSTEM, FORMAT_MESSAGE_IGNORE_INSERTS,
    };
    let mut buffer = vec![0u16; 1024];
    // SAFETY: `buffer` is a live allocation of the length passed in, and Windows
    // writes at most that many UTF-16 units. No source pointer is given, so only
    // the system message table is read.
    let len = unsafe {
        FormatMessageW(
            FORMAT_MESSAGE_FROM_SYSTEM | FORMAT_MESSAGE_IGNORE_INSERTS,
            std::ptr::null(),
            code,
            0,
            buffer.as_mut_ptr(),
            buffer.len() as u32,
            std::ptr::null(),
        )
    };
    if len == 0 {
        return format!("Windows error {code}");
    }
    let text = String::from_utf16_lossy(&buffer[..len as usize]);
    let trimmed = text.trim();
    if trimmed.is_empty() {
        format!("Windows error {code}")
    } else {
        trimmed.to_string()
    }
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
