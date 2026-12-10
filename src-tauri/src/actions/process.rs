//! Ending processes. Every path here is reached only after a visible confirm.

use quadton_core::proc::check_own_target;
use serde::Serialize;

use crate::winapi;

#[derive(Debug, Clone, Serialize)]
pub struct GroupEnd {
    pub ended: usize,
    pub total: usize,
    pub failures: Vec<String>,
}

pub fn end_process(pid: u32, name: &str) -> Result<String, String> {
    check_own_target(pid)?;
    winapi::terminate(pid)?;
    if !winapi::wait_for_exit(pid, 3_000) {
        return Err(format!(
            "Windows accepted the request for {name} (PID {pid}) but it is still running. Nothing was confirmed."
        ));
    }
    Ok(format!("{name} (PID {pid}) has ended."))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pid_zero_and_system_pids_return_an_error() {
        for pid in 0..=4 {
            let result = end_process(pid, "system.exe");
            assert!(result.is_err(), "pid {pid} was not refused");
            assert!(!result.unwrap_err().is_empty());
        }
    }

    #[test]
    fn a_pid_that_does_not_exist_returns_the_windows_error() {
        let result = end_process(4_000_000_000, "ghost.exe");
        assert!(result.is_err());
        let message = result.unwrap_err();
        assert!(!message.is_empty());
        assert!(
            !message.contains("has ended"),
            "a failed kill must not claim success: {message}"
        );
    }
}
