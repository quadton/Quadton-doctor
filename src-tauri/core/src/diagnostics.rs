//! Deeper, rule-based diagnostics.
//!
//! Each rule names a cause, shows the numbers it used, says why the cause
//! matters, and offers one safe next step. A step that changes anything goes
//! through the same confirmation dialog as every other action.
//!
//! The rules are a pure function over a snapshot, so every one can be tested
//! without Windows. A number Windows did not report is `None`, and the rule that
//! needs it stays quiet instead of guessing.

use crate::format::{bytes, percent};
use crate::model::{ProcInfo, Severity, Snapshot, Tip, TipAction};

#[derive(Debug, Clone)]
pub struct Limits {
    /// A process is "small" below this working set.
    pub small_process_bytes: u64,
    /// This many small processes, holding this share of memory, is pressure.
    pub small_process_count: usize,
    pub small_process_share: f32,
    /// Working set growth in a minute that is worth naming.
    pub growth_bytes: u64,
    /// A drive this busy...
    pub disk_busy_percent: f32,
    /// ...while moving less than this much, is the classic slow disk.
    pub disk_slow_bytes_per_sec: u64,
    /// Committed memory at this share of the limit is a risk.
    pub commit_high_share: f32,
    /// Less free space than this in the temporary folder's volume is tight.
    pub temp_free_bytes: u64,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            small_process_bytes: 150 * 1024 * 1024,
            small_process_count: 40,
            small_process_share: 0.25,
            growth_bytes: 256 * 1024 * 1024,
            disk_busy_percent: 95.0,
            disk_slow_bytes_per_sec: 4 * 1024 * 1024,
            commit_high_share: 0.90,
            temp_free_bytes: 1024 * 1024 * 1024,
        }
    }
}

pub fn evaluate(snapshot: &Snapshot) -> Vec<Tip> {
    evaluate_with(snapshot, &Limits::default())
}

pub fn evaluate_with(snapshot: &Snapshot, limits: &Limits) -> Vec<Tip> {
    let mut tips = Vec::new();
    for rule in [
        many_small_processes,
        growing_working_set,
        full_busy_slow_disk,
        commit_near_limit,
        temp_low_space,
        battery_high_plan,
        maintenance_running,
        not_responding,
        drive_may_fail,
    ] {
        if let Some(tip) = rule(snapshot, limits) {
            tips.push(tip);
        }
    }
    tips
}

/// Many small processes together hold a large share of memory.
fn many_small_processes(snapshot: &Snapshot, limits: &Limits) -> Option<Tip> {
    let memory = &snapshot.memory;
    let in_use = crate::metrics::memory_in_use(memory.total, memory.available);
    if memory.total == 0 || crate::metrics::percent_of(in_use, memory.total) < 70.0 {
        return None;
    }
    let small: Vec<&ProcInfo> = snapshot
        .processes
        .iter()
        .filter(|process| process.memory < limits.small_process_bytes)
        .collect();
    if small.len() < limits.small_process_count {
        return None;
    }
    let held: u64 = small
        .iter()
        .fold(0u64, |total, process| total.saturating_add(process.memory));
    let share = held as f32 / memory.total.max(1) as f32;
    if share < limits.small_process_share {
        return None;
    }
    Some(Tip {
        id: "diag_many_small".to_string(),
        severity: Severity::Warning,
        title: "Many small programs are holding your memory".to_string(),
        why: "No single program is big, but together they fill memory. Windows then moves data to the drive, and every app waits for the drive."
            .to_string(),
        evidence: vec![
            format!(
                "{} processes under {} together hold {} ({} of installed memory).",
                small.len(),
                bytes(limits.small_process_bytes),
                bytes(held),
                percent(share * 100.0)
            ),
            format!(
                "Memory in use: {} of {}.",
                bytes(in_use),
                bytes(memory.total)
            ),
        ],
        suggestion:
            "Close the tray apps and background helpers you do not need, then restart the PC to clear the rest."
                .to_string(),
        action: TipAction::OpenStartup,
    })
}

/// One process grew its working set during the last minute.
fn growing_working_set(snapshot: &Snapshot, limits: &Limits) -> Option<Tip> {
    let mover = snapshot.top_mover.as_ref()?;
    if mover.growth < limits.growth_bytes {
        return None;
    }
    Some(Tip {
        id: "diag_working_set".to_string(),
        severity: Severity::Warning,
        title: format!("{} keeps taking more memory", mover.app_label),
        why: "A working set that only grows usually means a leak or a big cache. The PC gets slower as the free memory runs out."
            .to_string(),
        evidence: vec![
            format!(
                "Grew by {} in the last minute (process {}).",
                bytes(mover.growth),
                mover.name
            ),
            format!("PID {}.", mover.pid),
            format!(
                "Memory in use: {} of {}.",
                bytes(crate::metrics::memory_in_use(
                    snapshot.memory.total,
                    snapshot.memory.available
                )),
                bytes(snapshot.memory.total)
            ),
        ],
        suggestion: "Restart that app. If it grows again, check for an update to it.".to_string(),
        action: TipAction::EndProcess {
            pid: mover.pid,
            name: mover.name.clone(),
        },
    })
}

/// A drive is fully busy while moving very little data.
fn full_busy_slow_disk(snapshot: &Snapshot, limits: &Limits) -> Option<Tip> {
    let busy = snapshot.disk_busy?;
    if busy < limits.disk_busy_percent {
        return None;
    }
    // Name the biggest fixed drive, which is the one people think of as "the disk".
    let disk = snapshot
        .disks
        .iter()
        .filter(|disk| !disk.removable && disk.total > 0)
        .max_by_key(|disk| disk.total)?;
    let throughput = snapshot
        .disk_io
        .read_per_sec
        .saturating_add(snapshot.disk_io.write_per_sec);
    if throughput >= limits.disk_slow_bytes_per_sec {
        return None;
    }
    Some(Tip {
        id: "diag_disk_busy_slow".to_string(),
        severity: Severity::Critical,
        title: format!("{} is almost fully busy but barely moving", disk.mount),
        why: "The drive is waiting, not working hard. That usually means a failing drive, a very slow drive, or many tiny reads and writes. It makes the whole PC feel frozen."
            .to_string(),
        evidence: vec![
            format!(
                "The fixed drives are busy {} of the time while moving only {} per second.",
                percent(busy),
                bytes(throughput)
            ),
            format!("Free space on {}: {}.", disk.mount, bytes(disk.free)),
            format!("Drive: {}.", disk.name),
        ],
        suggestion:
            "Check the drive for errors, and back up your files. If the drive is a hard disk, a solid-state drive will feel much faster."
                .to_string(),
        action: TipAction::OpenFixes,
    })
}

/// Committed memory is close to the committed limit.
fn commit_near_limit(snapshot: &Snapshot, limits: &Limits) -> Option<Tip> {
    let memory = &snapshot.memory;
    let committed = memory.committed?;
    let limit = memory.commit_limit.filter(|value| *value > 0)?;
    let share = committed as f32 / limit as f32;
    if share < limits.commit_high_share {
        return None;
    }
    Some(Tip {
        id: "diag_commit_high".to_string(),
        severity: Severity::Critical,
        title: "Windows is close to its memory limit".to_string(),
        why: "Programs have asked Windows for more memory than it can promise. Windows must grow the page file or refuse a program, and both are slow."
            .to_string(),
        evidence: vec![
            format!(
                "Committed {} of a limit of {}.",
                bytes(committed),
                bytes(limit)
            ),
            format!(
                "Memory in use: {} of {}.",
                bytes(crate::metrics::memory_in_use(memory.total, memory.available)),
                bytes(memory.total)
            ),
        ],
        suggestion:
            "Close the program you are not using. If this happens often, add memory or a larger page file."
                .to_string(),
        action: TipAction::OpenFixes,
    })
}

/// The temporary folder's volume is short of free space.
fn temp_low_space(snapshot: &Snapshot, limits: &Limits) -> Option<Tip> {
    let free = snapshot.temp_free?;
    if free >= limits.temp_free_bytes {
        return None;
    }
    Some(Tip {
        id: "diag_temp_low".to_string(),
        severity: Severity::Warning,
        title: "The temporary folder is running out of space".to_string(),
        why: "Windows and your programs write temporary files all day. With no room left, those writes fail and apps stall or show errors."
            .to_string(),
        evidence: vec![
            format!("Free space on the temporary folder's drive: {}.", bytes(free)),
            format!("The threshold is {}.", bytes(limits.temp_free_bytes)),
        ],
        suggestion: "Clear temporary files here, then empty the Recycle Bin.".to_string(),
        action: TipAction::OpenFixes,
    })
}

/// A laptop is on its battery with the High performance plan.
fn battery_high_plan(snapshot: &Snapshot, _limits: &Limits) -> Option<Tip> {
    let battery = snapshot.battery?;
    if !battery.on_battery || !snapshot.power.is_high {
        return None;
    }
    let mut evidence = vec![
        "This PC is running on the battery.".to_string(),
        "The power plan is High performance.".to_string(),
    ];
    if let Some(percent) = battery.percent {
        evidence.push(format!("Battery charge: {percent}%."));
    }
    Some(Tip {
        id: "diag_battery_plan".to_string(),
        severity: Severity::Info,
        title: "High performance is on while on battery".to_string(),
        why: "The High performance plan keeps the processor at full speed. On a battery that can halve how long the PC lasts."
            .to_string(),
        evidence,
        suggestion: "On battery, use Balanced. High performance is for mains power.".to_string(),
        action: TipAction::OpenFixes,
    })
}

/// A Windows update or an antivirus scan is working.
fn maintenance_running(snapshot: &Snapshot, _limits: &Limits) -> Option<Tip> {
    const NAMES: [&str; 7] = [
        "tiworker.exe",
        "trustedinstaller.exe",
        "msmpeng.exe",
        "mpcmdrun.exe",
        "compattelrunner.exe",
        "wuauclt.exe",
        "usoclient.exe",
    ];
    // These processes are part of Windows and are running on almost every PC.
    // Only a real processor reading says that one of them is working now, so a
    // program that is merely present is never called a scan.
    let busy = snapshot.processes.iter().find(|process| {
        NAMES.contains(&process.name.to_lowercase().as_str()) && process.cpu >= 3.0
    })?;
    let is_update = busy.name.to_lowercase().contains("tiworker")
        || busy.name.to_lowercase().contains("trustedinstaller")
        || busy.name.to_lowercase().contains("wuauclt")
        || busy.name.to_lowercase().contains("usoclient");
    Some(Tip {
        id: "diag_maintenance".to_string(),
        severity: Severity::Info,
        title: if is_update {
            "Windows Update is working".to_string()
        } else {
            "Windows Defender is scanning".to_string()
        },
        why: "Updates and scans read and write many files. The PC is slow for a reason, and the work ends by itself."
            .to_string(),
        evidence: vec![
            format!("{} is running (PID {}).", busy.name, busy.pid),
            format!("It is using {} of the processor.", percent(busy.cpu)),
            format!(
                "Disk activity: {} read, {} written per second.",
                bytes(snapshot.disk_io.read_per_sec),
                bytes(snapshot.disk_io.write_per_sec)
            ),
        ],
        suggestion:
            "Let it finish. If it runs for hours with no progress, restart the PC once and check Windows Update."
                .to_string(),
        action: TipAction::None,
    })
}

/// A window stopped answering.
fn not_responding(snapshot: &Snapshot, _limits: &Limits) -> Option<Tip> {
    let stuck = snapshot
        .processes
        .iter()
        .filter(|process| process.responding == Some(false))
        .max_by_key(|process| process.memory)?;
    Some(Tip {
        id: "diag_not_responding".to_string(),
        severity: Severity::Warning,
        title: format!("{} is not responding", stuck.app_label),
        why: "The window has stopped answering Windows. It may be waiting for a disk read, a network answer, or it may have crashed."
            .to_string(),
        evidence: vec![
            format!(
                "Windows reports the window as not responding (PID {}).",
                stuck.pid
            ),
            format!("Memory in use by it: {}.", bytes(stuck.memory)),
            format!("Processor use: {}.", percent(stuck.cpu)),
        ],
        suggestion:
            "Wait a few seconds. If it stays stuck, end it; unsaved work in it will be lost."
                .to_string(),
        action: TipAction::EndProcess {
            pid: stuck.pid,
            name: stuck.name.clone(),
        },
    })
}

/// A drive told Windows it may fail.
fn drive_may_fail(snapshot: &Snapshot, _limits: &Limits) -> Option<Tip> {
    let warning = snapshot.smart_warning.clone()?;
    Some(Tip {
        id: "diag_drive_fail".to_string(),
        severity: Severity::Critical,
        title: "A drive says it may fail".to_string(),
        why: "The drive's own health check reported a problem. A drive can stop without warning after this, and the files on it go with it."
            .to_string(),
        evidence: vec![
            warning,
            "This comes from the drive's own status report, not from a guess.".to_string(),
        ],
        suggestion:
            "Copy the files you care about to another drive now, then replace the drive."
                .to_string(),
        action: TipAction::None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{
        BatteryStatus, CpuStats, DiskInfo, DiskIo, MemoryStats, Mover, NetStats, PowerInfo,
        ProcInfo, StartupStats,
    };

    const GB: u64 = 1024 * 1024 * 1024;
    const MB: u64 = 1024 * 1024;

    fn process(pid: u32, app: &str, cpu: f32, memory: u64) -> ProcInfo {
        ProcInfo {
            pid,
            name: app.to_string(),
            exe: None,
            app: app.to_string(),
            group_key: app.to_string(),
            app_label: crate::format::app_label(app),
            cpu,
            memory,
            disk_read_total: 0,
            disk_write_total: 0,
            disk_read_per_sec: 0,
            disk_write_per_sec: 0,
            background: true,
            connections: 0,
            responding: None,
        }
    }

    fn healthy() -> Snapshot {
        Snapshot {
            cpu: CpuStats {
                brand: "Test CPU".to_string(),
                usage: 10.0,
                per_core: vec![10.0, 10.0],
            },
            memory: MemoryStats {
                used: 4 * GB,
                total: 16 * GB,
                available: 12 * GB,
                cached: Some(2 * GB),
                committed: Some(5 * GB),
                commit_limit: Some(24 * GB),
                ..Default::default()
            },
            disks: vec![DiskInfo {
                name: "Test disk".to_string(),
                mount: "C:\\".to_string(),
                total: 500 * GB,
                free: 200 * GB,
                removable: false,
            }],
            disk_io: DiskIo::default(),
            network: NetStats::default(),
            uptime_secs: 3_600,
            processes: vec![process(1, "explorer.exe", 1.0, 200 * MB)],
            sustained_cpu: Vec::new(),
            startup: StartupStats {
                count: Some(3),
                names: Vec::new(),
            },
            power: PowerInfo::default(),
            is_admin: false,
            os_name: "Windows 11".to_string(),
            host_name: "PC".to_string(),
            collected_at: 0,
            tips: Vec::new(),
            history: Vec::new(),
            top_mover: None,
            self_cost: Default::default(),
            paused: false,
            why: Default::default(),
            battery: None,
            temp_free: Some(50 * GB),
            disk_busy: Some(3.0),
            smart_warning: None,
        }
    }

    fn only(tips: &[Tip]) -> &Tip {
        assert_eq!(
            tips.len(),
            1,
            "expected one tip, got {:?}",
            tips.iter().map(|t| &t.id).collect::<Vec<_>>()
        );
        &tips[0]
    }

    #[test]
    fn a_healthy_pc_produces_no_diagnostics() {
        assert!(evaluate(&healthy()).is_empty());
    }

    #[test]
    fn many_small_processes_holding_memory_are_named_as_a_group() {
        let mut snapshot = healthy();
        snapshot.memory.used = 13 * GB;
        snapshot.memory.available = 3 * GB;
        snapshot.processes = (0..50)
            .map(|index| process(index + 10, "helper.exe", 0.1, 120 * MB))
            .collect();
        let tips = evaluate(&snapshot);
        let tip = tips
            .iter()
            .find(|tip| tip.id == "diag_many_small")
            .expect("tip");
        assert!(tip.evidence[0].contains("50 processes"));
        assert!(tip.evidence[0].contains("5.9 GB"), "{:?}", tip.evidence);
    }

    #[test]
    fn a_big_memory_use_by_one_app_is_not_the_many_small_rule() {
        let mut snapshot = healthy();
        snapshot.memory.used = 13 * GB;
        snapshot.memory.available = 3 * GB;
        snapshot.processes = vec![process(1, "game.exe", 40.0, 12 * GB)];
        assert!(!evaluate(&snapshot)
            .iter()
            .any(|tip| tip.id == "diag_many_small"));
    }

    #[test]
    fn a_growing_working_set_is_named_with_its_growth() {
        let mut snapshot = healthy();
        snapshot.top_mover = Some(Mover {
            pid: 7,
            name: "teams.exe".to_string(),
            app_label: "Teams".to_string(),
            growth: 900 * MB,
        });
        let tip = only(&evaluate(&snapshot)).clone();
        assert_eq!(tip.id, "diag_working_set");
        assert!(tip.evidence[0].contains("900 MB"));
        assert!(matches!(tip.action, TipAction::EndProcess { pid: 7, .. }));
    }

    #[test]
    fn a_small_growth_is_not_reported() {
        let mut snapshot = healthy();
        snapshot.top_mover = Some(Mover {
            pid: 7,
            name: "teams.exe".to_string(),
            app_label: "Teams".to_string(),
            growth: 40 * MB,
        });
        assert!(evaluate(&snapshot).is_empty());
    }

    #[test]
    fn a_full_disk_with_low_throughput_is_the_slow_disk_case() {
        let mut snapshot = healthy();
        snapshot.disk_busy = Some(100.0);
        snapshot.disk_io.read_per_sec = 200 * 1024;
        snapshot.disk_io.write_per_sec = 100 * 1024;
        let tip = only(&evaluate(&snapshot)).clone();
        assert_eq!(tip.id, "diag_disk_busy_slow");
        assert_eq!(tip.severity, Severity::Critical);
        assert!(tip.evidence[0].contains("100%"));
    }

    #[test]
    fn a_busy_disk_with_real_throughput_is_not_called_slow() {
        let mut snapshot = healthy();
        snapshot.disk_busy = Some(100.0);
        snapshot.disk_io.read_per_sec = 80 * MB;
        assert!(evaluate(&snapshot).is_empty());
    }

    #[test]
    fn a_drive_that_does_not_report_busy_time_is_not_judged() {
        let mut snapshot = healthy();
        snapshot.disk_busy = None;
        snapshot.disk_io.read_per_sec = 1;
        assert!(evaluate(&snapshot).is_empty());
    }

    #[test]
    fn committed_memory_near_the_limit_is_critical() {
        let mut snapshot = healthy();
        snapshot.memory.committed = Some(23 * GB);
        snapshot.memory.commit_limit = Some(24 * GB);
        let tip = only(&evaluate(&snapshot)).clone();
        assert_eq!(tip.id, "diag_commit_high");
        assert_eq!(tip.severity, Severity::Critical);
    }

    #[test]
    fn a_commit_limit_that_is_not_reported_stays_quiet() {
        let mut snapshot = healthy();
        snapshot.memory.committed = None;
        snapshot.memory.commit_limit = None;
        assert!(evaluate(&snapshot).is_empty());
    }

    #[test]
    fn a_nearly_full_temp_volume_is_named() {
        let mut snapshot = healthy();
        snapshot.temp_free = Some(300 * MB);
        let tip = only(&evaluate(&snapshot)).clone();
        assert_eq!(tip.id, "diag_temp_low");
        assert!(tip.evidence[0].contains("300 MB"));
    }

    #[test]
    fn an_unknown_temp_free_value_is_not_zero() {
        let mut snapshot = healthy();
        snapshot.temp_free = None;
        assert!(evaluate(&snapshot).is_empty());
    }

    #[test]
    fn a_laptop_on_battery_with_high_performance_is_suggested_a_change() {
        let mut snapshot = healthy();
        snapshot.battery = Some(BatteryStatus {
            on_battery: true,
            percent: Some(40),
        });
        snapshot.power = PowerInfo {
            active: Some("High performance".to_string()),
            is_high: true,
            ..Default::default()
        };
        let tip = only(&evaluate(&snapshot)).clone();
        assert_eq!(tip.id, "diag_battery_plan");
        assert!(tip.evidence.iter().any(|line| line.contains("40%")));
    }

    #[test]
    fn a_desktop_with_no_battery_never_gets_the_battery_tip() {
        let mut snapshot = healthy();
        snapshot.power = PowerInfo {
            active: Some("High performance".to_string()),
            is_high: true,
            ..Default::default()
        };
        assert!(evaluate(&snapshot).is_empty());
    }

    #[test]
    fn windows_update_work_is_explained_not_blamed() {
        let mut snapshot = healthy();
        snapshot
            .processes
            .push(process(99, "TiWorker.exe", 12.0, 80 * MB));
        let tip = only(&evaluate(&snapshot)).clone();
        assert_eq!(tip.id, "diag_maintenance");
        assert!(tip.title.contains("Update"));
        assert!(matches!(tip.action, TipAction::None));
    }

    #[test]
    fn defender_scanning_is_explained_as_a_scan() {
        let mut snapshot = healthy();
        snapshot
            .processes
            .push(process(98, "MsMpEng.exe", 8.0, 90 * MB));
        let tip = only(&evaluate(&snapshot)).clone();
        assert_eq!(tip.id, "diag_maintenance");
        assert!(tip.title.contains("Defender"));
    }

    #[test]
    fn a_windows_service_that_is_only_running_is_not_called_a_scan() {
        // MsMpEng.exe is on every Windows 11 PC. At 0.2% of the processor it is
        // not scanning, so there is nothing to report.
        let mut snapshot = healthy();
        let mut idle = process(98, "MsMpEng.exe", 0.2, 90 * MB);
        idle.background = true;
        snapshot.processes.push(idle);
        assert!(evaluate(&snapshot).is_empty());
    }

    #[test]
    fn a_window_that_stopped_answering_is_named() {
        let mut snapshot = healthy();
        let mut stuck = process(55, "word.exe", 2.0, 700 * MB);
        stuck.responding = Some(false);
        snapshot.processes.push(stuck);
        let tip = only(&evaluate(&snapshot)).clone();
        assert_eq!(tip.id, "diag_not_responding");
        assert!(matches!(tip.action, TipAction::EndProcess { pid: 55, .. }));
    }

    #[test]
    fn a_process_with_no_window_is_not_called_unresponsive() {
        let mut snapshot = healthy();
        let mut fine = process(56, "svc.exe", 0.5, 20 * MB);
        fine.responding = None;
        snapshot.processes.push(fine);
        assert!(evaluate(&snapshot).is_empty());
    }

    #[test]
    fn a_drive_that_reports_a_problem_is_critical_and_has_no_button() {
        let mut snapshot = healthy();
        snapshot.smart_warning = Some("Drive 0 (Samsung SSD 970) says it may fail.".to_string());
        let tip = only(&evaluate(&snapshot)).clone();
        assert_eq!(tip.id, "diag_drive_fail");
        assert_eq!(tip.severity, Severity::Critical);
        assert!(matches!(tip.action, TipAction::None));
        assert!(tip.suggestion.contains("Copy the files"));
    }

    #[test]
    fn every_diagnostic_has_four_parts() {
        // A line, the numbers, why it matters, and one next step.
        let mut snapshot = healthy();
        snapshot.temp_free = Some(10);
        snapshot.smart_warning = Some("Drive C: says it may fail.".to_string());
        for tip in evaluate(&snapshot) {
            assert!(!tip.title.is_empty(), "{}", tip.id);
            assert!(!tip.why.is_empty(), "{}", tip.id);
            assert!(!tip.evidence.is_empty(), "{}", tip.id);
            assert!(!tip.suggestion.is_empty(), "{}", tip.id);
        }
    }
}
