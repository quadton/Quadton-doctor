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
}
