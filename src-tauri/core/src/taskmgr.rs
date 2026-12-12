//! The rules behind the Task Manager parts: details fields, users, services,
//! startup apps and their impact rating.
//!
//! Everything here is a plain function on plain values, so it runs in a test
//! without a Windows session. The Windows reads live in `src-tauri`.
//!
//! One rule is shared by all of it: a value Windows did not give is `None`, and
//! the UI says "not available on this PC". It is never a zero.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::ProcInfo;

/// One process, as the details panel shows it.
///
/// Every field is optional because Windows refuses some of them for protected
/// processes (system, antivirus, another user's window). A refusal is a `None`,
/// never a zero or an empty string.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ProcessDetails {
    pub pid: u32,
    pub name: String,
    /// The full command line, arguments included.
    #[serde(default)]
    pub command_line: Option<String>,
    /// The account that runs the process, as `COMPUTER\User` or `DOMAIN\User`.
    #[serde(default)]
    pub user: Option<String>,
    #[serde(default)]
    pub parent_pid: Option<u32>,
    #[serde(default)]
    pub parent_name: Option<String>,
    /// When the process started, in seconds since 1970.
    #[serde(default)]
    pub started_at: Option<u64>,
    /// Total processor time used since it started, in seconds. This is a total,
    /// not a percent: Task Manager shows both, and they answer different things.
    #[serde(default)]
    pub cpu_time_secs: Option<u64>,
    /// Working set, in bytes: the memory the process is using right now.
    #[serde(default)]
    pub working_set: Option<u64>,
    /// Private bytes, in bytes: memory only this process can use.
    #[serde(default)]
    pub private_bytes: Option<u64>,
}

impl ProcessDetails {
    /// A short line for a copy action: only the fields that were answered.
    pub fn summary(&self) -> String {
        let mut lines = vec![format!("{} (PID {})", self.name, self.pid)];
        if let Some(command) = &self.command_line {
            lines.push(format!("Command line: {command}"));
        }
        if let Some(user) = &self.user {
            lines.push(format!("User: {user}"));
        }
        if let (Some(pid), Some(name)) = (self.parent_pid, self.parent_name.as_deref()) {
            lines.push(format!("Parent: {name} (PID {pid})"));
        } else if let Some(pid) = self.parent_pid {
            lines.push(format!("Parent PID: {pid}"));
        }
        lines.join("\n")
    }
}

/// One account's share of the running processes, for the users view.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct UserGroup {
    /// `None` when Windows would not say which account owns the process.
    pub account: Option<String>,
    pub processes: usize,
    pub cpu: f32,
    pub memory: u64,
}

impl UserGroup {
    /// The label the UI shows. An unknown owner is named, not hidden.
    pub fn label(&self) -> &str {
        self.account.as_deref().unwrap_or("Account not available")
    }
}

/// Group processes by the account that runs them.
///
/// The accounts come from the caller, keyed by PID, because the process list
/// itself carries no owner. The biggest memory user comes first; the
/// unknown-account group always comes last, whatever its size, because it is the
/// least useful row.
pub fn group_by_user(processes: &[ProcInfo], accounts: &HashMap<u32, String>) -> Vec<UserGroup> {
    let mut groups: Vec<UserGroup> = Vec::new();
    for process in processes {
        let account = accounts
            .get(&process.pid)
            .map(String::as_str)
            .map(str::trim)
            .filter(|name| !name.is_empty())
            .map(str::to_string);
        let index = match groups.iter().position(|group| group.account == account) {
            Some(index) => index,
            None => {
                groups.push(UserGroup {
                    account,
                    ..Default::default()
                });
                groups.len() - 1
            }
        };
        let group = &mut groups[index];
        group.processes += 1;
        group.cpu += process.cpu;
        group.memory = group.memory.saturating_add(process.memory);
    }
    for group in &mut groups {
        group.cpu = (group.cpu * 10.0).round() / 10.0;
    }
    groups.sort_by(|a, b| {
        let known_a = a.account.is_some();
        let known_b = b.account.is_some();
        known_b
            .cmp(&known_a)
            .then_with(|| b.memory.cmp(&a.memory))
            .then_with(|| a.label().cmp(b.label()))
    });
    groups
}

/// The state Windows reports for a service.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ServiceState {
    Running,
    Stopped,
    Paused,
    Starting,
    Stopping,
    #[default]
    Unknown,
}

impl ServiceState {
    /// Map `SERVICE_STATUS.dwCurrentState` to the enum.
    pub fn from_raw(value: u32) -> Self {
        match value {
            1 => ServiceState::Stopped,
            2 | 5 => ServiceState::Starting,
            3 | 6 => ServiceState::Stopping,
            4 => ServiceState::Running,
            7 => ServiceState::Paused,
            _ => ServiceState::Unknown,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            ServiceState::Running => "Running",
            ServiceState::Stopped => "Stopped",
            ServiceState::Paused => "Paused",
            ServiceState::Starting => "Starting",
            ServiceState::Stopping => "Stopping",
            ServiceState::Unknown => "Not available",
        }
    }
}

/// How a service is set to start, as the service manager reports it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StartType {
    Automatic,
    /// Automatic, but Windows starts it a little later, after the desktop.
    AutomaticDelayed,
    Manual,
    Disabled,
    #[default]
    Unknown,
}

impl StartType {
    /// Map `SERVICE_STATUS`/`QUERY_SERVICE_CONFIG` start types to the enum.
    /// `delayed` is the separate `SERVICE_DELAYED_AUTO_START_INFO` flag.
    pub fn from_raw(value: u32, delayed: bool) -> Self {
        match value {
            0 | 1 => StartType::Automatic,
            2 => {
                if delayed {
                    StartType::AutomaticDelayed
                } else {
                    StartType::Automatic
                }
            }
            3 => StartType::Manual,
            4 => StartType::Disabled,
            _ => StartType::Unknown,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            StartType::Automatic => "Automatic",
            StartType::AutomaticDelayed => "Automatic, delayed",
            StartType::Manual => "Manual",
            StartType::Disabled => "Disabled",
            StartType::Unknown => "Not available",
        }
    }
}

/// One service, as the services view shows it.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ServiceInfo {
    /// The short name the service manager uses, for example `Spooler`.
    pub name: String,
    /// The name people read, for example "Print Spooler".
    pub display_name: String,
    pub state: ServiceState,
    pub start_type: StartType,
    /// The account it runs as, for example `LocalSystem` or `NT AUTHORITY\NetworkService`.
    #[serde(default)]
    pub account: Option<String>,
    /// True when Windows says it accepts a stop request right now.
    pub can_stop: bool,
    /// True when Windows says it accepts a start request right now.
    pub can_start: bool,
}

impl ServiceInfo {
    /// A restart is a stop and then a start, so it needs both.
    pub fn can_restart(&self) -> bool {
        self.can_stop && self.state == ServiceState::Running
    }
}

/// The startup impact rating Windows shows in Task Manager.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum StartupImpact {
    /// The app is disabled, so it did not run at startup.
    None,
    Low,
    Medium,
    High,
    /// Windows has no measurement for this app yet.
    #[default]
    NotMeasured,
}

impl StartupImpact {
    pub fn label(self) -> &'static str {
        match self {
            StartupImpact::None => "None",
            StartupImpact::Low => "Low",
            StartupImpact::Medium => "Medium",
            StartupImpact::High => "High",
            StartupImpact::NotMeasured => "Not measured",
        }
    }
}

/// The band Windows uses, from its own startup-app compatibility guidance:
/// low is under 300 ms of processor time and under 300 KB of disk; high is over
/// 1 second of processor time or over 3 MB of disk; medium is between them.
///
/// A disabled app is `None` whatever the old numbers say, because it did not run.
pub fn impact_from(
    enabled: Option<bool>,
    cpu_ms: Option<u64>,
    disk_bytes: Option<u64>,
) -> StartupImpact {
    if enabled == Some(false) {
        return StartupImpact::None;
    }
    if cpu_ms.is_none() && disk_bytes.is_none() {
        return StartupImpact::NotMeasured;
    }
    let slow_cpu = cpu_ms.unwrap_or(0);
    let slow_disk = disk_bytes.unwrap_or(0);
    if slow_cpu >= 1_000 || slow_disk >= 3 * 1024 * 1024 {
        StartupImpact::High
    } else if slow_cpu >= 300 || slow_disk >= 300 * 1024 {
        StartupImpact::Medium
    } else {
        StartupImpact::Low
    }
}

/// One startup app.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct StartupApp {
    /// The value name under the Run key, or the shortcut's file name.
    pub name: String,
    #[serde(default)]
    pub publisher: Option<String>,
    /// Where the entry lives: `Run (this user)`, `Run (all users)`,
    /// `Startup folder (this user)`, `Startup folder (all users)`.
    pub source: String,
    /// `None` when Windows keeps no approval record for this entry.
    #[serde(default)]
    pub enabled: Option<bool>,
    pub impact: StartupImpact,
    /// The numbers the rating came from, in plain words.
    #[serde(default)]
    pub impact_measure: Option<String>,
    /// The command or shortcut path Windows will run.
    #[serde(default)]
    pub command: Option<String>,
    /// True only when Windows keeps an approval record this app can change.
    pub can_toggle: bool,
}

/// True, false, or unknown, from a 12-byte `StartupApproved` value.
///
/// Windows writes an even first byte (0x02, 0x04, 0x06) for an enabled entry and
/// an odd one (0x01, 0x03) for a disabled entry. Anything shorter is unknown.
pub fn approval_enabled(bytes: &[u8]) -> Option<bool> {
    bytes.first().map(|first| first & 1 == 0)
}

/// The 12 bytes Windows writes when an entry is turned on or off, the same
/// shape Task Manager writes: an even first byte for on, an odd one for off,
/// and eleven zero bytes after it.
pub fn approval_bytes(enabled: bool) -> [u8; 12] {
    let mut bytes = [0u8; 12];
    bytes[0] = if enabled { 0x02 } else { 0x03 };
    bytes
}

/// Total processor time in plain words: "45 s", "3 min 4 s", "2 h 5 min".
pub fn format_cpu_time(secs: u64) -> String {
    if secs < 60 {
        return format!("{secs} s");
    }
    let minutes = secs / 60;
    if minutes < 60 {
        let rest = secs % 60;
        return if rest == 0 {
            format!("{minutes} min")
        } else {
            format!("{minutes} min {rest} s")
        };
    }
    let hours = minutes / 60;
    let rest = minutes % 60;
    if rest == 0 {
        format!("{hours} h")
    } else {
        format!("{hours} h {rest} min")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn process(pid: u32, name: &str, cpu: f32, memory: u64) -> ProcInfo {
        ProcInfo {
            pid,
            name: name.to_string(),
            cpu,
            memory,
            ..Default::default()
        }
    }

    fn accounts(rows: &[(u32, &str)]) -> HashMap<u32, String> {
        rows.iter()
            .map(|(pid, name)| (*pid, name.to_string()))
            .collect()
    }

    #[test]
    fn users_are_grouped_with_totals() {
        let rows = vec![
            process(1, "a.exe", 2.0, 100),
            process(2, "b.exe", 3.5, 200),
            process(3, "c.exe", 1.0, 50),
        ];
        let owners = accounts(&[
            (1, "BUNNY-PC\\Bunny"),
            (2, "BUNNY-PC\\Bunny"),
            (3, "BUNNY-PC\\Guest"),
        ]);
        let groups = group_by_user(&rows, &owners);
        assert_eq!(groups.len(), 2);
        assert_eq!(groups[0].label(), "BUNNY-PC\\Bunny");
        assert_eq!(groups[0].processes, 2);
        assert_eq!(groups[0].cpu, 5.5);
        assert_eq!(groups[0].memory, 300);
        assert_eq!(groups[1].memory, 50);
    }

    #[test]
    fn the_unknown_account_is_named_and_comes_last() {
        let rows = vec![
            process(1, "a.exe", 0.0, 9_000),
            process(2, "b.exe", 0.0, 10),
        ];
        let groups = group_by_user(&rows, &accounts(&[(2, "OWNER")]));
        assert_eq!(groups.len(), 2);
        assert_eq!(groups[0].label(), "OWNER");
        assert_eq!(groups[1].label(), "Account not available");
    }

    #[test]
    fn an_empty_account_counts_as_unknown() {
        let rows = vec![process(1, "a.exe", 0.0, 10)];
        assert_eq!(
            group_by_user(&rows, &accounts(&[(1, "   ")]))[0].account,
            None
        );
    }

    #[test]
    fn service_states_map_from_windows_numbers() {
        assert_eq!(ServiceState::from_raw(4), ServiceState::Running);
        assert_eq!(ServiceState::from_raw(1), ServiceState::Stopped);
        assert_eq!(ServiceState::from_raw(7), ServiceState::Paused);
        assert_eq!(ServiceState::from_raw(0), ServiceState::Unknown);
        assert_eq!(ServiceState::from_raw(2).label(), "Starting");
    }

    #[test]
    fn start_types_map_from_windows_numbers() {
        assert_eq!(StartType::from_raw(2, false), StartType::Automatic);
        assert_eq!(StartType::from_raw(2, true), StartType::AutomaticDelayed);
        assert_eq!(StartType::from_raw(3, false), StartType::Manual);
        assert_eq!(StartType::from_raw(4, false), StartType::Disabled);
        assert_eq!(StartType::from_raw(99, false), StartType::Unknown);
    }

    #[test]
    fn a_restart_needs_a_running_service_that_accepts_stop() {
        let mut service = ServiceInfo {
            state: ServiceState::Running,
            can_stop: true,
            ..Default::default()
        };
        assert!(service.can_restart());
        service.can_stop = false;
        assert!(!service.can_restart());
        service.can_stop = true;
        service.state = ServiceState::Stopped;
        assert!(!service.can_restart());
    }

    #[test]
    fn a_disabled_startup_app_has_no_impact() {
        assert_eq!(
            impact_from(Some(false), Some(9_999), Some(99_999_999)),
            StartupImpact::None
        );
    }

    #[test]
    fn impact_bands_follow_the_windows_thresholds() {
        assert_eq!(
            impact_from(Some(true), Some(0), Some(0)),
            StartupImpact::Low
        );
        assert_eq!(
            impact_from(Some(true), Some(299), Some(300 * 1024 - 1)),
            StartupImpact::Low
        );
        assert_eq!(
            impact_from(Some(true), Some(300), None),
            StartupImpact::Medium
        );
        assert_eq!(
            impact_from(Some(true), None, Some(300 * 1024)),
            StartupImpact::Medium
        );
        assert_eq!(
            impact_from(Some(true), Some(1_000), None),
            StartupImpact::High
        );
        assert_eq!(
            impact_from(Some(true), None, Some(3 * 1024 * 1024)),
            StartupImpact::High
        );
        assert_eq!(
            impact_from(Some(true), None, None),
            StartupImpact::NotMeasured
        );
    }

    #[test]
    fn the_approval_byte_round_trips() {
        assert_eq!(approval_enabled(&approval_bytes(true)), Some(true));
        assert_eq!(approval_enabled(&approval_bytes(false)), Some(false));
        assert_eq!(approval_enabled(&[0x06, 0, 0, 0]), Some(true));
        assert_eq!(approval_enabled(&[0x01, 0, 0, 0]), Some(false));
        assert_eq!(approval_enabled(&[]), None);
        // An empty record is "no record", not a refusal to show.
        assert_eq!(approval_bytes(true)[0] & 1, 0);
        assert_eq!(approval_bytes(false)[0] & 1, 1);
    }

    #[test]
    fn processor_time_reads_as_words() {
        assert_eq!(format_cpu_time(0), "0 s");
        assert_eq!(format_cpu_time(45), "45 s");
        assert_eq!(format_cpu_time(60), "1 min");
        assert_eq!(format_cpu_time(184), "3 min 4 s");
        assert_eq!(format_cpu_time(3_600), "1 h");
        assert_eq!(format_cpu_time(7_500), "2 h 5 min");
    }

    #[test]
    fn a_details_summary_keeps_only_the_answered_fields() {
        let details = ProcessDetails {
            pid: 42,
            name: "app.exe".to_string(),
            command_line: Some("\"C:\\app.exe\" --tray".to_string()),
            user: None,
            ..Default::default()
        };
        let text = details.summary();
        assert!(text.contains("app.exe (PID 42)"));
        assert!(text.contains("--tray"));
        assert!(!text.contains("User:"));
    }
}
