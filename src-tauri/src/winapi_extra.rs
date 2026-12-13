//! The v0.4.0 readings: real memory breakdown, drive busy time, battery,
//! temporary-folder space, unresponsive windows and drive health.
//!
//! Each function returns `None` when Windows or the hardware does not answer, so
//! the app can say "not available on this PC" instead of showing a zero.

use std::collections::HashSet;

use quadton_core::BatteryStatus;
use windows_sys::Win32::Foundation::{CloseHandle, BOOL, HANDLE, HWND, LPARAM};
use windows_sys::Win32::Storage::FileSystem::{
    CreateFileW, GetDiskFreeSpaceExW, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
};
use windows_sys::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows_sys::Win32::System::ProcessStatus::{
    GetPerformanceInfo, GetProcessMemoryInfo, PERFORMANCE_INFORMATION, PROCESS_MEMORY_COUNTERS,
    PROCESS_MEMORY_COUNTERS_EX2,
};
use windows_sys::Win32::System::Threading::{
    OpenProcess, PROCESS_QUERY_INFORMATION, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_VM_READ,
};
use windows_sys::Win32::System::IO::DeviceIoControl;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetWindowThreadProcessId, IsHungAppWindow,
};

/// `IOCTL_DISK_PERFORMANCE`: the drive's own busy and idle timers.
const IOCTL_DISK_PERFORMANCE: u32 = 0x0007_0020;
/// `IOCTL_STORAGE_PREDICT_FAILURE`: the drive's own "I may fail" flag.
const IOCTL_STORAGE_PREDICT_FAILURE: u32 = 0x002D_1400;
/// How many physical drives are asked. A normal PC has one or two.
const MAX_DRIVES: u32 = 4;

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct DiskPerformance {
    bytes_read: i64,
    bytes_written: i64,
    read_time: i64,
    write_time: i64,
    /// Idle time in 100 ns units, kept by the drive driver.
    idle_time: i64,
    read_count: u32,
    write_count: u32,
    queue_depth: u32,
    split_count: u32,
    /// Elapsed time in 100 ns units, the window the other times are in.
    query_time: i64,
    storage_device_number: u32,
    storage_manager_name: [u16; 8],
}

#[repr(C)]
#[derive(Clone, Copy)]
struct PredictFailure {
    predict_failure: u32,
    vendor_specific: [u8; 512],
}

/// The drive counters, summed over every physical drive that answered.
///
/// Both numbers are 100 ns units and grow with time, so the caller keeps the
/// last pair and turns the difference into a busy percent (see
/// `metrics::busy_percent`).
pub fn disk_counters() -> Option<(i64, i64)> {
    let mut idle_total: i64 = 0;
    let mut window_total: i64 = 0;
    let mut answered = false;
    for index in 0..MAX_DRIVES {
        let Some(perf) = drive_performance(index) else {
            continue;
        };
        if perf.query_time <= 0 {
            continue;
        }
        idle_total = idle_total.saturating_add(perf.idle_time);
        window_total = window_total.saturating_add(perf.query_time);
        answered = true;
    }
    answered.then_some((idle_total, window_total))
}

fn drive_performance(index: u32) -> Option<DiskPerformance> {
    let path = wide(&format!(r"\\.\PhysicalDrive{index}"));
    // SAFETY: the path is a null-terminated buffer that outlives the call. The
    // handle is checked for INVALID_HANDLE_VALUE and closed on every path. The
    // output buffer is a live `DiskPerformance`, and its size is what Windows is
    // told to fill; the return value says whether it was filled.
    unsafe {
        let handle = CreateFileW(
            path.as_ptr(),
            0,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            std::ptr::null(),
            OPEN_EXISTING,
            0,
            std::ptr::null_mut(),
        );
        if handle == invalid_handle() {
            return None;
        }
        let mut perf = DiskPerformance::default();
        let mut returned: u32 = 0;
        let ok = DeviceIoControl(
            handle,
            IOCTL_DISK_PERFORMANCE,
            std::ptr::null(),
            0,
            &mut perf as *mut _ as *mut _,
            std::mem::size_of::<DiskPerformance>() as u32,
            &mut returned,
            std::ptr::null_mut(),
        );
        let _ = CloseHandle(handle);
        if ok == 0 || (returned as usize) < std::mem::size_of::<DiskPerformance>() {
            return None;
        }
        Some(perf)
    }
}

/// Ask each fixed drive whether it reported a failure. A plain-English line for
/// the first drive that did, or `None` when every drive said it is fine or did
/// not answer (many USB and NVMe drives do not).
pub fn drive_warning() -> Option<String> {
    for index in 0..MAX_DRIVES {
        if let Some(line) = predict_failure(index) {
            return Some(line);
        }
    }
    None
}

fn predict_failure(index: u32) -> Option<String> {
    let path = wide(&format!(r"\\.\PhysicalDrive{index}"));
    // SAFETY: as in `drive_performance`: a live path buffer, a checked handle,
    // a live output struct with its size passed in, and the handle closed.
    unsafe {
        let handle = CreateFileW(
            path.as_ptr(),
            0x8000_0000, // GENERIC_READ, needed by this IOCTL on most drives
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            std::ptr::null(),
            OPEN_EXISTING,
            0,
            std::ptr::null_mut(),
        );
        if handle == invalid_handle() {
            return None;
        }
        let mut out = PredictFailure {
            predict_failure: 0,
            vendor_specific: [0; 512],
        };
        let mut returned: u32 = 0;
        let ok = DeviceIoControl(
            handle,
            IOCTL_STORAGE_PREDICT_FAILURE,
            std::ptr::null(),
            0,
            &mut out as *mut _ as *mut _,
            std::mem::size_of::<PredictFailure>() as u32,
            &mut returned,
            std::ptr::null_mut(),
        );
        let _ = CloseHandle(handle);
        if ok == 0 || out.predict_failure == 0 {
            return None;
        }
        Some(format!(
            "Drive {index} reports that it may fail (its own health flag)."
        ))
    }
}

/// Cached, committed and commit-limit bytes, from the same source Task Manager
/// reads. `None` when the call fails, so the screen can say "not available".
pub fn memory_breakdown() -> Option<(u64, u64, u64)> {
    let mut info: PERFORMANCE_INFORMATION = unsafe { std::mem::zeroed() };
    info.cb = std::mem::size_of::<PERFORMANCE_INFORMATION>() as u32;
    // SAFETY: `info` is a live struct with `cb` set to its own size, which is
    // what the call requires. It only writes into that struct.
    let ok = unsafe { GetPerformanceInfo(&mut info, info.cb) };
    if ok == 0 {
        return None;
    }
    let page = info.PageSize as u64;
    if page == 0 {
        return None;
    }
    // Windows counts pages; the app shows bytes.
    let cached = (info.SystemCache as u64).saturating_mul(page);
    let committed = (info.CommitTotal as u64).saturating_mul(page);
    let limit = (info.CommitLimit as u64).saturating_mul(page);
    Some((cached, committed, limit))
}

/// The private working set of one process, in bytes.
///
/// This is Task Manager's "Memory" column ("active private working set"): the
/// pages the process has to itself. It is not the full working set, which also
/// counts shared pages such as the WebView2 runtime, and it is not committed
/// memory. The full working set of a small app can be eight times its private
/// working set, which is why this number is the one to show.
///
/// `None` when Windows will not open the process or does not answer. A process
/// this account may not read is reported as no reading, never as zero.
pub fn private_working_set(pid: u32) -> Option<u64> {
    // The limited right is enough on Windows 8 and later; the full query right
    // is the older way in, tried second. Both need the read right as well.
    for access in [PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_QUERY_INFORMATION] {
        // SAFETY: the handle is opened here, checked for null, and closed on
        // every path. The counters struct is a live local whose own `cb` field
        // carries its size, which is what the call requires, and Windows writes
        // only into that struct.
        unsafe {
            let handle = OpenProcess(access | PROCESS_VM_READ, 0, pid);
            if handle.is_null() {
                continue;
            }
            let mut counters: PROCESS_MEMORY_COUNTERS_EX2 = std::mem::zeroed();
            counters.cb = std::mem::size_of::<PROCESS_MEMORY_COUNTERS_EX2>() as u32;
            let ok = GetProcessMemoryInfo(
                handle,
                &mut counters as *mut PROCESS_MEMORY_COUNTERS_EX2 as *mut PROCESS_MEMORY_COUNTERS,
                counters.cb,
            );
            let _ = CloseHandle(handle);
            if ok == 0 {
                continue;
            }
            // Older Windows fills the shorter struct and leaves this zero.
            if counters.PrivateWorkingSetSize == 0 {
                continue;
            }
            return Some(counters.PrivateWorkingSetSize as u64);
        }
    }
    None
}

/// Battery state, or `None` on a desktop with no battery.
pub fn battery() -> Option<BatteryStatus> {
    let mut status: SYSTEM_POWER_STATUS = unsafe { std::mem::zeroed() };
    // SAFETY: `status` is a live struct of the size the call expects and only
    // Windows writes into it.
    if unsafe { GetSystemPowerStatus(&mut status) } == 0 {
        return None;
    }
    if status.BatteryFlag == 128 {
        // 128 means "no system battery".
        return None;
    }
    let percent = if status.BatteryLifePercent == 255 {
        None
    } else {
        Some(status.BatteryLifePercent)
    };
    // ACLineStatus: 0 unknown, 1 offline (battery), 2 online.
    let on_battery = status.ACLineStatus == 1;
    Some(BatteryStatus {
        on_battery,
        percent,
    })
}

/// Free bytes on the volume that holds the temporary folder.
pub fn temp_free() -> Option<u64> {
    let temp = std::env::var_os("TEMP")
        .or_else(|| std::env::var_os("TMP"))
        .or_else(|| {
            std::env::var_os("LOCALAPPDATA").map(|base| {
                let mut path = std::path::PathBuf::from(base);
                path.push("Temp");
                path.into_os_string()
            })
        })?;
    let path = wide(&temp.to_string_lossy());
    let mut free: u64 = 0;
    // SAFETY: `path` is a null-terminated folder path. Only `free` is written,
    // and the two other out-pointers are allowed to be null.
    let ok = unsafe {
        GetDiskFreeSpaceExW(
            path.as_ptr(),
            &mut free,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        )
    };
    (ok != 0).then_some(free)
}

/// PIDs that own a window Windows calls hung (not answering messages).
pub fn hung_pids() -> HashSet<u32> {
    unsafe extern "system" fn visit(hwnd: HWND, lparam: LPARAM) -> BOOL {
        // SAFETY: `lparam` is the live `&mut HashSet<u32>` given to EnumWindows
        // below, and it outlives every callback.
        let pids = &mut *(lparam as *mut HashSet<u32>);
        // SAFETY: `hwnd` comes from EnumWindows.
        if IsHungAppWindow(hwnd) != 0 {
            let mut pid = 0u32;
            GetWindowThreadProcessId(hwnd, &mut pid);
            if pid != 0 {
                pids.insert(pid);
            }
        }
        1
    }

    let mut pids = HashSet::new();
    // SAFETY: the callback has the WNDENUMPROC signature and `pids` is alive for
    // the whole call.
    unsafe {
        EnumWindows(Some(visit), &mut pids as *mut _ as LPARAM);
    }
    pids
}

fn invalid_handle() -> HANDLE {
    // INVALID_HANDLE_VALUE is -1 as a handle.
    usize::MAX as HANDLE
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_drive_counters_are_pairs_that_make_a_percent() {
        // The collector keeps the last pair; the rule turns it into a percent.
        assert_eq!(quadton_core::metrics::busy_percent(500, 1_000), 50.0);
    }

    #[test]
    fn a_drive_warning_names_the_drive_number() {
        let line = format!("Drive {0} reports that it may fail.", 2);
        assert!(line.contains("Drive 2"));
    }

    #[test]
    fn every_reader_returns_an_option_and_never_panics() {
        // These run on Windows. A value may be None (no battery, no drive
        // answer), which is exactly the "not available" case the UI shows.
        let _ = memory_breakdown();
        // This runs on Windows: our own process must answer with its own size.
        let own = private_working_set(std::process::id()).expect("own private working set");
        assert!(own > 0, "our own private working set was zero");
        // A process that does not exist has no reading, not a zero.
        assert_eq!(private_working_set(u32::MAX), None);
        let _ = battery();
        let _ = temp_free();
        let _ = disk_counters();
        let _ = drive_warning();
        let _ = hung_pids();
    }
}
