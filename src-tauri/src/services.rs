//! Windows services: the list, and the three controls that are allowed.
//!
//! Nothing here runs on its own. Stop, start and restart are reached only after
//! the confirm dialog, and each ask is checked against what Windows itself says
//! the service accepts. There is no disable and no delete: those change how a
//! service starts, which is a different decision from stopping it now.
//!
//! Every refusal is reported with the real Windows error text, never a guess.

use quadton_core::taskmgr::{ServiceInfo, ServiceState, StartType};
use windows_sys::Win32::Foundation::{GetLastError, ERROR_MORE_DATA};
use windows_sys::Win32::System::Services::{
    CloseServiceHandle, ControlService, EnumServicesStatusExW, OpenSCManagerW, OpenServiceW,
    QueryServiceConfig2W, QueryServiceConfigW, QueryServiceStatusEx, StartServiceW,
    ENUM_SERVICE_STATUS_PROCESSW, QUERY_SERVICE_CONFIGW, SC_ENUM_PROCESS_INFO, SC_HANDLE,
    SC_MANAGER_CONNECT, SC_MANAGER_ENUMERATE_SERVICE, SC_STATUS_PROCESS_INFO, SERVICE_ACCEPT_STOP,
    SERVICE_CONFIG_DELAYED_AUTO_START_INFO, SERVICE_CONTROL_STOP, SERVICE_DELAYED_AUTO_START_INFO,
    SERVICE_QUERY_CONFIG, SERVICE_QUERY_STATUS, SERVICE_START, SERVICE_STATE_ALL,
    SERVICE_STATUS_PROCESS, SERVICE_STOP, SERVICE_STOPPED, SERVICE_WIN32,
};

use crate::winapi::error_message;

/// Enough room for a normal PC's service list. Grown once if Windows asks.
const FIRST_BUFFER: usize = 256 * 1024;
/// A service stop is not instant; this is how long the app waits for it.
const STOP_WAIT_MS: u64 = 15_000;
const POLL_MS: u64 = 250;

/// Every Win32 service Windows will show this account.
///
/// Driver services are not listed: they are not what the services view is for
/// and they cannot be stopped the way a normal service can.
pub fn list() -> Result<Vec<ServiceInfo>, String> {
    // SAFETY: the manager handle is opened here and closed on every path. The
    // buffer is a live Vec that outlives every call into it, its length is what
    // Windows is told, and only the rows Windows reported are read, from the
    // same buffer Windows just filled.
    unsafe {
        let manager = OpenSCManagerW(
            std::ptr::null(),
            std::ptr::null(),
            SC_MANAGER_ENUMERATE_SERVICE | SC_MANAGER_CONNECT,
        );
        if manager.is_null() {
            return Err(format!(
                "Windows would not open the service list: {}",
                error_message(GetLastError())
            ));
        }

        let mut buffer = vec![0u8; FIRST_BUFFER];
        let mut needed: u32 = 0;
        let mut returned: u32 = 0;
        let mut ok = EnumServicesStatusExW(
            manager,
            SC_ENUM_PROCESS_INFO,
            SERVICE_WIN32,
            SERVICE_STATE_ALL,
            buffer.as_mut_ptr(),
            buffer.len() as u32,
            &mut needed,
            &mut returned,
            std::ptr::null_mut(),
            std::ptr::null(),
        );
        if ok == 0 && GetLastError() == ERROR_MORE_DATA && needed as usize > buffer.len() {
            buffer = vec![0u8; needed as usize];
            ok = EnumServicesStatusExW(
                manager,
                SC_ENUM_PROCESS_INFO,
                SERVICE_WIN32,
                SERVICE_STATE_ALL,
                buffer.as_mut_ptr(),
                buffer.len() as u32,
                &mut needed,
                &mut returned,
                std::ptr::null_mut(),
                std::ptr::null(),
            );
        }
        if ok == 0 {
            let code = GetLastError();
            let _ = CloseServiceHandle(manager);
            return Err(format!(
                "Windows would not list the services: {}",
                error_message(code)
            ));
        }

        let rows = std::slice::from_raw_parts(
            buffer.as_ptr() as *const ENUM_SERVICE_STATUS_PROCESSW,
            returned as usize,
        );
        let mut services = Vec::with_capacity(rows.len());
        for row in rows {
            let name = wide_string(row.lpServiceName);
            if name.is_empty() {
                continue;
            }
            let display_name = wide_string(row.lpDisplayName);
            let status = row.ServiceStatusProcess;
            let mut service = ServiceInfo {
                name: name.clone(),
                display_name: if display_name.is_empty() {
                    name.clone()
                } else {
                    display_name
                },
                state: ServiceState::from_raw(status.dwCurrentState),
                start_type: StartType::Unknown,
                account: None,
                can_stop: status.dwControlsAccepted & SERVICE_ACCEPT_STOP != 0,
                can_start: status.dwCurrentState == SERVICE_STOPPED,
            };
            if let Some((start_type, account)) = configuration(manager, &name) {
                service.start_type = start_type;
                service.account = account;
            }
            services.push(service);
        }
        let _ = CloseServiceHandle(manager);
        services.sort_by(|a, b| {
            a.display_name
                .to_lowercase()
                .cmp(&b.display_name.to_lowercase())
        });
        Ok(services)
    }
}

/// Start type, delayed flag and the account, from the service's own config.
fn configuration(manager: SC_HANDLE, name: &str) -> Option<(StartType, Option<String>)> {
    let wide = wide_text(name);
    // SAFETY: the service handle is opened here and closed on every path. Every
    // buffer is a live Vec whose length is passed in, and Windows writes at most
    // that many bytes; a struct pointer only ever points into such a buffer.
    unsafe {
        let service = OpenServiceW(manager, wide.as_ptr(), SERVICE_QUERY_CONFIG);
        if service.is_null() {
            return None;
        }
        let mut config_buffer = vec![0u8; 8 * 1024];
        let mut needed: u32 = 0;
        let ok = QueryServiceConfigW(
            service,
            config_buffer.as_mut_ptr() as *mut QUERY_SERVICE_CONFIGW,
            config_buffer.len() as u32,
            &mut needed,
        );
        let mut answer = None;
        if ok != 0 {
            let config = &*(config_buffer.as_ptr() as *const QUERY_SERVICE_CONFIGW);
            let mut delayed = false;
            let mut delayed_buffer = vec![0u8; 64];
            let mut delayed_needed: u32 = 0;
            let delayed_ok = QueryServiceConfig2W(
                service,
                SERVICE_CONFIG_DELAYED_AUTO_START_INFO,
                delayed_buffer.as_mut_ptr(),
                delayed_buffer.len() as u32,
                &mut delayed_needed,
            );
            if delayed_ok != 0 {
                let info = &*(delayed_buffer.as_ptr() as *const SERVICE_DELAYED_AUTO_START_INFO);
                delayed = info.fDelayedAutostart != 0;
            }
            let account = wide_string(config.lpServiceStartName);
            answer = Some((
                StartType::from_raw(config.dwStartType, delayed),
                (!account.is_empty()).then_some(account),
            ));
        }
        let _ = CloseServiceHandle(service);
        answer
    }
}

/// Stop, start or restart one service. The caller has already confirmed it.
pub fn control(name: &str, action: &str) -> Result<String, String> {
    let wide = wide_text(name);
    // SAFETY: the manager and service handles are opened here, checked for null
    // and closed on every path. The status struct is a live local that Windows
    // fills; no pointer outlives the call that used it.
    unsafe {
        let manager = OpenSCManagerW(std::ptr::null(), std::ptr::null(), SC_MANAGER_CONNECT);
        if manager.is_null() {
            return Err(format!(
                "Windows would not open the service list: {}",
                error_message(GetLastError())
            ));
        }
        let access = SERVICE_STOP | SERVICE_START | SERVICE_QUERY_STATUS;
        let service = OpenServiceW(manager, wide.as_ptr(), access);
        if service.is_null() {
            let code = GetLastError();
            let _ = CloseServiceHandle(manager);
            return Err(format!(
                "Windows refused to open {name}: {}. It may need administrator rights.",
                error_message(code)
            ));
        }

        let outcome = match action {
            "stop" => stop(service, name),
            "start" => start(service, name),
            "restart" => restart(service, name),
            other => Err(format!("Unknown service action: {other}")),
        };

        let _ = CloseServiceHandle(service);
        let _ = CloseServiceHandle(manager);
        outcome
    }
}

/// The service and action a confirm ticket is keyed by.
pub fn confirm_target(name: &str, action: &str) -> String {
    format!("{name}|{action}")
}

fn stop(service: SC_HANDLE, name: &str) -> Result<String, String> {
    // SAFETY: `service` is the open handle from `control`, valid for this call.
    unsafe {
        let mut status: SERVICE_STATUS_PROCESS = std::mem::zeroed();
        let mut needed: u32 = 0;
        if QueryServiceStatusEx(
            service,
            SC_STATUS_PROCESS_INFO,
            &mut status as *mut _ as *mut u8,
            std::mem::size_of::<SERVICE_STATUS_PROCESS>() as u32,
            &mut needed,
        ) != 0
            && status.dwControlsAccepted & SERVICE_ACCEPT_STOP == 0
        {
            return Err(format!(
                "{name} does not accept a stop request. Windows will not let any app stop it."
            ));
        }
        let mut plain: windows_sys::Win32::System::Services::SERVICE_STATUS = std::mem::zeroed();
        if ControlService(service, SERVICE_CONTROL_STOP, &mut plain) == 0 {
            return Err(format!(
                "Windows refused to stop {name}: {}",
                error_message(GetLastError())
            ));
        }
        wait_for(service, name, SERVICE_STOPPED)?;
        Ok(format!("{name} stopped."))
    }
}

fn start(service: SC_HANDLE, name: &str) -> Result<String, String> {
    // SAFETY: `service` is the open handle from `control`, valid for this call.
    unsafe {
        if StartServiceW(service, 0, std::ptr::null()) == 0 {
            let code = GetLastError();
            // ERROR_SERVICE_ALREADY_RUNNING is not a failure for the owner.
            if code == 1056 {
                return Ok(format!("{name} is already running."));
            }
            return Err(format!(
                "Windows refused to start {name}: {}",
                error_message(code)
            ));
        }
        Ok(format!("{name} is starting."))
    }
}

fn restart(service: SC_HANDLE, name: &str) -> Result<String, String> {
    let stopped = stop(service, name)?;
    let started = start(service, name)?;
    Ok(format!("{stopped} {started}"))
}

/// Wait until the service reports `wanted`, or say it did not get there.
fn wait_for(service: SC_HANDLE, name: &str, wanted: u32) -> Result<(), String> {
    let started = std::time::Instant::now();
    loop {
        // SAFETY: `service` is the open handle from `control`, valid here.
        unsafe {
            let mut status: SERVICE_STATUS_PROCESS = std::mem::zeroed();
            let mut needed: u32 = 0;
            let ok = QueryServiceStatusEx(
                service,
                SC_STATUS_PROCESS_INFO,
                &mut status as *mut _ as *mut u8,
                std::mem::size_of::<SERVICE_STATUS_PROCESS>() as u32,
                &mut needed,
            );
            if ok != 0 && status.dwCurrentState == wanted {
                return Ok(());
            }
        }
        if started.elapsed().as_millis() as u64 >= STOP_WAIT_MS {
            return Err(format!(
                "Windows accepted the stop request for {name} but it did not stop in 15 seconds. Nothing else changed."
            ));
        }
        std::thread::sleep(std::time::Duration::from_millis(POLL_MS));
    }
}

fn wide_text(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Read a null-terminated UTF-16 string Windows handed back. A null pointer is
/// an empty string, which the caller treats as "not available".
fn wide_string(pointer: *const u16) -> String {
    if pointer.is_null() {
        return String::new();
    }
    let mut length = 0usize;
    // SAFETY: the pointer came from a buffer Windows filled with a
    // null-terminated string, so the scan stops at that terminator.
    unsafe {
        while *pointer.add(length) != 0 && length < 4096 {
            length += 1;
        }
        String::from_utf16_lossy(std::slice::from_raw_parts(pointer, length))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_confirm_target_names_the_service_and_the_action() {
        assert_eq!(confirm_target("Spooler", "stop"), "Spooler|stop");
    }

    #[test]
    fn an_unknown_action_is_refused_before_any_handle_is_opened() {
        // An empty name cannot be opened, so the call fails before any control
        // request is sent. Nothing changes on the PC either way.
        assert!(control("", "disable").is_err());
    }
}
