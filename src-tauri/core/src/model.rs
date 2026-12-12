use serde::{Deserialize, Serialize};

use crate::why::WhyAnswer;

/// CPU information. Percent values are 0-100 and refer to the whole machine.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct CpuStats {
    pub brand: String,
    pub usage: f32,
    pub per_core: Vec<f32>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct MemoryStats {
    /// Installed RAM that Windows can use, in bytes. Hardware reserved memory is
    /// not part of this, the same as Task Manager's "In use of" figure.
    pub used: u64,
    pub total: u64,
    /// Free plus standby, in bytes. Task Manager calls this "Available".
    pub available: u64,
    pub swap_used: u64,
    pub swap_total: u64,
    /// Standby and system cache pages, in bytes. Task Manager's "Cached".
    /// `None` when Windows did not report it.
    #[serde(default)]
    pub cached: Option<u64>,
    /// Memory promised to programs, page file included. Task Manager's
    /// "Committed". `None` when Windows did not report it.
    #[serde(default)]
    pub committed: Option<u64>,
    /// The committed limit, in bytes.
    #[serde(default)]
    pub commit_limit: Option<u64>,
}

impl MemoryStats {
    /// Share of installed memory in use, by the one definition in `metrics`.
    pub fn percent_used(&self) -> f32 {
        crate::metrics::percent_of(self.used, self.total)
    }

    pub fn total_gb(&self) -> f64 {
        self.total as f64 / 1_073_741_824.0
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct DiskInfo {
    pub name: String,
    pub mount: String,
    pub total: u64,
    pub free: u64,
    pub removable: bool,
}

impl DiskInfo {
    pub fn percent_free(&self) -> f32 {
        if self.total == 0 {
            0.0
        } else {
            (self.free as f64 / self.total as f64 * 100.0) as f32
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct DiskIo {
    pub read_per_sec: u64,
    pub write_per_sec: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct NetStats {
    pub down_per_sec: u64,
    pub up_per_sec: u64,
    pub total_down: u64,
    pub total_up: u64,
}

/// One second of the last minute, for the overview sparklines.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct HistoryPoint {
    pub at: u64,
    pub cpu: f32,
    pub memory: u64,
    pub disk: u64,
    pub net: u64,
}

/// The process whose memory grew the most in the last minute.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Mover {
    pub pid: u32,
    pub name: String,
    pub app_label: String,
    pub growth: u64,
}

/// What Quadton Doctor itself is using right now.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct SelfCost {
    pub memory: u64,
    pub cpu: f32,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct StartupStats {
    /// `None` means the list could not be read. The UI shows "not available".
    pub count: Option<usize>,
    pub names: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct PowerInfo {
    pub active: Option<String>,
    pub scheme: Option<String>,
    pub is_high: bool,
    pub is_balanced: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ProcInfo {
    pub pid: u32,
    pub name: String,
    pub exe: Option<String>,
    /// Stable group key for the app, for example "chrome.exe".
    pub app: String,
    /// `app` plus the full exe path, so two installs of one name stay apart.
    #[serde(default)]
    pub group_key: String,
    pub app_label: String,
    pub cpu: f32,
    pub memory: u64,
    pub disk_read_total: u64,
    pub disk_write_total: u64,
    pub disk_read_per_sec: u64,
    pub disk_write_per_sec: u64,
    pub background: bool,
    pub connections: u32,
    /// `Some(false)` when the process owns a window that Windows calls hung.
    /// `None` when the process has no window or could not be asked.
    #[serde(default)]
    pub responding: Option<bool>,
}

/// A process that stayed above the CPU threshold for a while.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct SustainedCpu {
    pub pid: u32,
    pub name: String,
    pub app_label: String,
    pub avg_cpu: f32,
    pub seconds: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    Info,
    Warning,
    Critical,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum TipAction {
    EndProcess { pid: u32, name: String },
    EndApp { app: String, label: String },
    OpenStartup,
    OpenFixes,
    RestartExplorer,
    None,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Tip {
    pub id: String,
    pub severity: Severity,
    pub title: String,
    pub why: String,
    /// The actual numbers behind the tip, already formatted.
    pub evidence: Vec<String>,
    pub suggestion: String,
    pub action: TipAction,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Snapshot {
    pub cpu: CpuStats,
    pub memory: MemoryStats,
    pub disks: Vec<DiskInfo>,
    pub disk_io: DiskIo,
    pub network: NetStats,
    pub uptime_secs: u64,
    pub processes: Vec<ProcInfo>,
    pub sustained_cpu: Vec<SustainedCpu>,
    pub startup: StartupStats,
    pub power: PowerInfo,
    pub is_admin: bool,
    pub os_name: String,
    pub host_name: String,
    pub collected_at: u64,
    pub tips: Vec<Tip>,
    #[serde(default)]
    pub history: Vec<HistoryPoint>,
    #[serde(default)]
    pub top_mover: Option<Mover>,
    #[serde(default)]
    pub self_cost: SelfCost,
    #[serde(default)]
    pub paused: bool,
    /// The plain answer to "Why is my PC slow right now?".
    #[serde(default)]
    pub why: WhyAnswer,
    /// Battery state, when this PC has a battery.
    #[serde(default)]
    pub battery: Option<BatteryStatus>,
    /// Free bytes on the volume that holds the temporary folder.
    #[serde(default)]
    pub temp_free: Option<u64>,
    /// Busy time of the fixed drives over the last window, as a percent. Busy
    /// time, not throughput: a slow drive can be 100% busy moving little data.
    /// `None` when the drives did not answer. See `metrics::busy_percent`.
    #[serde(default)]
    pub disk_busy: Option<f32>,
    /// A plain line from a drive that reported it may fail. `None` when every
    /// drive is healthy or did not answer.
    #[serde(default)]
    pub smart_warning: Option<String>,
}

/// What Windows reports about the battery. `None` on a PC without one.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct BatteryStatus {
    /// True when the PC is running on the battery, not on mains power.
    pub on_battery: bool,
    /// Charge left, 0-100, when Windows reports it.
    pub percent: Option<u8>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FixInfo {
    pub id: String,
    pub title: String,
    pub summary: String,
    /// True when the fix may need an administrator token.
    pub requires_admin: bool,
    pub needs_admin: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct TempFolder {
    pub path: String,
    pub files: usize,
    pub bytes: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct TempScan {
    pub folders: Vec<TempFolder>,
    pub file_count: usize,
    pub bytes: u64,
    pub sample_paths: Vec<String>,
}

impl TempScan {
    pub fn empty(&self) -> bool {
        self.file_count == 0
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct TempCleanResult {
    pub bytes_freed: u64,
    pub deleted: usize,
    pub skipped: usize,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Status {
    pub is_admin: bool,
    pub power: PowerInfo,
    pub fixes: Vec<FixInfo>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn memory_percent_handles_zero_total() {
        assert_eq!(MemoryStats::default().percent_used(), 0.0);
    }

    #[test]
    fn disk_percent_free() {
        let disk = DiskInfo {
            total: 1000,
            free: 250,
            ..Default::default()
        };
        assert_eq!(disk.percent_free(), 25.0);
    }

    /// Old snapshots (0.1.0) have no history fields; serde defaults keep them safe.
    #[test]
    fn new_snapshot_fields_have_safe_defaults() {
        let snapshot = Snapshot::default();
        assert!(snapshot.history.is_empty());
        assert!(snapshot.top_mover.is_none());
        assert_eq!(snapshot.self_cost, SelfCost::default());
        assert!(!snapshot.paused);
        // A value Windows did not report stays "not available", never zero.
        assert!(snapshot.memory.cached.is_none());
        assert!(snapshot.memory.committed.is_none());
        assert!(snapshot.battery.is_none());
        assert!(snapshot.temp_free.is_none());
    }

    /// The new readings default to "not available" for a hand-built snapshot.
    #[test]
    fn new_readings_start_as_not_available() {
        let memory = MemoryStats::default();
        assert!(memory.cached.is_none() && memory.committed.is_none());
        assert!(memory.percent_used() == 0.0);
        assert!(Snapshot::default().disk_busy.is_none());
    }
}
