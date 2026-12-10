//! Ending processes. Every path here is reached only after a visible confirm.

use serde::Serialize;

use crate::winapi;

#[derive(Debug, Clone, Serialize)]
pub struct GroupEnd {
    pub ended: usize,
    pub total: usize,
    pub failures: Vec<String>,
}

pub fn end_process(pid: u32, name: &str) -> Result<String, String> {
    if pid <= 4 {
        return Err("Windows does not let any app end this process. Nothing changed.".to_string());
    }
    if pid == std::process::id() {
        return Err("That is Quadton Doctor itself. Nothing changed.".to_string());
    }
    winapi::terminate(pid)?;
    if !winapi::wait_for_exit(pid, 3_000) {
        return Err(format!(
            "Windows accepted the request for {name} (PID {pid}) but it is still running. Nothing was confirmed."
        ));
    }
    Ok(format!("{name} (PID {pid}) has ended."))
}
