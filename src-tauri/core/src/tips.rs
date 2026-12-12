//! Local tip rules. No AI, no network: every tip comes from the live numbers.
//!
//! The engine is a pure function over a snapshot so it can be tested without a
//! running Windows machine or the UI.

use crate::format::{bytes, duration, percent};
use crate::model::{DiskInfo, ProcInfo, Severity, Snapshot, Tip, TipAction};

#[derive(Debug, Clone)]
pub struct Thresholds {
    pub ram_high_percent: f32,
    pub cpu_sustained_percent: f32,
    pub cpu_sustained_seconds: u64,
    pub disk_low_free_ratio: f32,
    pub startup_many: usize,
    pub disk_busy_bytes_per_sec: u64,
    pub background_apps_many: usize,
    pub ram_small_gb: f64,
    pub uptime_long_seconds: u64,
    pub network_busy_bytes_per_sec: u64,
    pub network_connections: u32,
}

impl Default for Thresholds {
    fn default() -> Self {
        Self {
            ram_high_percent: 85.0,
            // One process over 25% of the whole CPU for a full minute is a cause,
            // not a spike. Task Manager users see this as a stuck program.
            cpu_sustained_percent: 25.0,
            cpu_sustained_seconds: 60,
            disk_low_free_ratio: 0.10,
            startup_many: 10,
            disk_busy_bytes_per_sec: 20 * 1024 * 1024,
            background_apps_many: 25,
            ram_small_gb: 12.0,
            uptime_long_seconds: 7 * 86_400,
            network_busy_bytes_per_sec: 2 * 1024 * 1024,
            network_connections: 25,
        }
    }
}

pub fn evaluate(snapshot: &Snapshot) -> Vec<Tip> {
    evaluate_with(snapshot, &Thresholds::default())
}

pub fn evaluate_with(snapshot: &Snapshot, limits: &Thresholds) -> Vec<Tip> {
    let mut tips = Vec::new();

    if let Some(tip) = memory_tip(snapshot, limits) {
        tips.push(tip);
    }
    if let Some(tip) = sustained_cpu_tip(snapshot, limits) {
        tips.push(tip);
    }
    if let Some(tip) = disk_low_tip(snapshot, limits) {
        tips.push(tip);
    }
    if let Some(tip) = startup_tip(snapshot, limits) {
        tips.push(tip);
    }
    if let Some(tip) = disk_busy_tip(snapshot, limits) {
        tips.push(tip);
    }
    if let Some(tip) = background_tip(snapshot, limits) {
        tips.push(tip);
    }
    if let Some(tip) = uptime_tip(snapshot, limits) {
        tips.push(tip);
    }
    if let Some(tip) = network_tip(snapshot, limits) {
        tips.push(tip);
    }
    // The deeper rules live in `diagnostics`; they name a cause, not a symptom.
    tips.extend(crate::diagnostics::evaluate(snapshot));

    // One tip per rule, even if a rule is reached twice in one pass or the
    // engine runs again on the next refresh.
    let mut seen = std::collections::HashSet::new();
    tips.retain(|tip| seen.insert(tip.id.clone()));
    tips.sort_by_key(|tip| std::cmp::Reverse(tip.severity));
    tips
}

fn memory_tip(snapshot: &Snapshot, limits: &Thresholds) -> Option<Tip> {
    let memory = &snapshot.memory;
    if memory.total == 0 {
        return None;
    }
    let used_percent = memory.percent_used();
    if used_percent <= limits.ram_high_percent {
        return None;
    }
    let top = snapshot
        .processes
        .iter()
        .max_by_key(|process| process.memory);
    let mut evidence = vec![format!(
        "{} of {} is in use ({}).",
        bytes(memory.used),
        bytes(memory.total),
        percent(used_percent)
    )];
    if let Some(process) = top {
        evidence.push(format!(
            "{} is the biggest: {}.",
            process.app_label,
            bytes(process.memory)
        ));
    }
    let action = match top {
        Some(process) if process.memory > 200 * 1024 * 1024 => TipAction::EndProcess {
            pid: process.pid,
            name: process.name.clone(),
        },
        _ => TipAction::None,
    };
    Some(Tip {
        id: "ram_high".to_string(),
        severity: if used_percent > 95.0 {
            Severity::Critical
        } else {
            Severity::Warning
        },
        title: "Memory is almost full".to_string(),
        why: "When memory runs out, Windows moves data to the drive. That makes every app slower."
            .to_string(),
        evidence,
        suggestion: "Close an app you are not using, or restart the PC.".to_string(),
        action,
    })
}

fn sustained_cpu_tip(snapshot: &Snapshot, limits: &Thresholds) -> Option<Tip> {
    let busy = snapshot
        .sustained_cpu
        .iter()
        .filter(|sample| {
            sample.avg_cpu >= limits.cpu_sustained_percent
                && sample.seconds >= limits.cpu_sustained_seconds
        })
        .max_by(|a, b| a.avg_cpu.total_cmp(&b.avg_cpu))?;
    Some(Tip {
        id: "cpu_sustained".to_string(),
        severity: if busy.avg_cpu >= 80.0 {
            Severity::Critical
        } else {
            Severity::Warning
        },
        title: format!("{} is using a lot of the processor", busy.app_label),
        why: "A program that stays busy in the background heats the PC, drains the battery and makes other apps feel slow."
            .to_string(),
        evidence: vec![
            format!("Average {} of the processor for {}.", percent(busy.avg_cpu), duration(busy.seconds)),
            format!("Process: {} (PID {}).", busy.name, busy.pid),
        ],
        suggestion: "End it if you do not need it, or let it finish its work.".to_string(),
        action: TipAction::EndProcess {
            pid: busy.pid,
            name: busy.name.clone(),
        },
    })
}

fn disk_low_tip(snapshot: &Snapshot, limits: &Thresholds) -> Option<Tip> {
    let tight = snapshot
        .disks
        .iter()
        .filter(|disk| !disk.removable && disk.total > 0)
        .filter(|disk| free_ratio(disk) < limits.disk_low_free_ratio)
        .min_by(|a, b| free_ratio(a).total_cmp(&free_ratio(b)))?;
    Some(Tip {
        id: "disk_low".to_string(),
        severity: if free_ratio(tight) < 0.05 {
            Severity::Critical
        } else {
            Severity::Warning
        },
        title: format!("{} is almost full", tight.mount),
        why: "Windows needs free space for updates, temporary files and memory. A full drive makes the whole PC slow."
            .to_string(),
        evidence: vec![
            format!(
                "Only {} free of {} ({}).",
                bytes(tight.free),
                bytes(tight.total),
                percent(tight.percent_free())
            ),
            format!("Drive: {}.", tight.name),
        ],
        suggestion: "Clear temporary files here, then empty the Recycle Bin.".to_string(),
        action: TipAction::OpenFixes,
    })
}

fn startup_tip(snapshot: &Snapshot, limits: &Thresholds) -> Option<Tip> {
    let count = snapshot.startup.count?;
    if count <= limits.startup_many {
        return None;
    }
    let mut evidence = vec![format!("{count} apps start with Windows.")];
    if !snapshot.startup.names.is_empty() {
        let listed = snapshot
            .startup
            .names
            .iter()
            .take(4)
            .cloned()
            .collect::<Vec<_>>()
            .join(", ");
        evidence.push(format!("Examples: {listed}."));
    }
    Some(Tip {
        id: "startup_many".to_string(),
        severity: Severity::Info,
        title: "Many apps start with Windows".to_string(),
        why: "Every app that starts with Windows uses memory and processor time before you touch anything."
            .to_string(),
        evidence,
        suggestion: "Open Windows startup settings and turn off apps you do not need at login."
            .to_string(),
        action: TipAction::OpenStartup,
    })
}

fn disk_busy_tip(snapshot: &Snapshot, limits: &Thresholds) -> Option<Tip> {
    let busiest = snapshot.processes.iter().max_by_key(|process| {
        process
            .disk_read_per_sec
            .saturating_add(process.disk_write_per_sec)
    })?;
    let total = busiest
        .disk_read_per_sec
        .saturating_add(busiest.disk_write_per_sec);
    if total < limits.disk_busy_bytes_per_sec {
        return None;
    }
    Some(Tip {
        id: "disk_busy".to_string(),
        severity: Severity::Warning,
        title: format!("{} is using the drive heavily", busiest.app_label),
        why: "A drive can only do so much at once. When one app hammers it, every other app waits."
            .to_string(),
        evidence: vec![
            format!(
                "Reading {} per second, writing {} per second.",
                bytes(busiest.disk_read_per_sec),
                bytes(busiest.disk_write_per_sec)
            ),
            format!("Process: {} (PID {}).", busiest.name, busiest.pid),
        ],
        suggestion: "Wait for it to finish, or end it if you do not need it.".to_string(),
        action: TipAction::EndProcess {
            pid: busiest.pid,
            name: busiest.name.clone(),
        },
    })
}

fn background_tip(snapshot: &Snapshot, limits: &Thresholds) -> Option<Tip> {
    let mut labels: Vec<&str> = snapshot
        .processes
        .iter()
        .filter(|process| process.background)
        .map(|process| process.app_label.as_str())
        .collect();
    labels.sort_unstable();
    labels.dedup();
    let count = labels.len();
    if count < limits.background_apps_many {
        return None;
    }
    let small_ram = snapshot.memory.total_gb() <= limits.ram_small_gb;
    let memory_pressure = snapshot.memory.percent_used() > 70.0;
    if !small_ram && !memory_pressure {
        return None;
    }
    Some(Tip {
        id: "background_many".to_string(),
        severity: Severity::Info,
        title: "Many background apps for this PC".to_string(),
        why: "Background apps keep running when you are not looking. On a PC with limited memory they take space from the apps you use."
            .to_string(),
        evidence: vec![
            format!("{count} different apps are running in the background."),
            format!(
                "This PC has {} of memory and is using {}.",
                bytes(snapshot.memory.total),
                percent(snapshot.memory.percent_used())
            ),
        ],
        suggestion: "Turn off startup apps you do not need, and close apps from the system tray."
            .to_string(),
        action: TipAction::OpenStartup,
    })
}

fn uptime_tip(snapshot: &Snapshot, limits: &Thresholds) -> Option<Tip> {
    if snapshot.uptime_secs < limits.uptime_long_seconds {
        return None;
    }
    Some(Tip {
        id: "uptime_long".to_string(),
        severity: Severity::Info,
        title: "This PC has not restarted for a long time".to_string(),
        why: "Windows finishes many updates and clean-up jobs only during a restart. Long uptimes also leak memory."
            .to_string(),
        evidence: vec![format!("Up for {}.", duration(snapshot.uptime_secs))],
        suggestion: "Save your work and restart when it suits you.".to_string(),
        action: TipAction::None,
    })
}

fn network_tip(snapshot: &Snapshot, limits: &Thresholds) -> Option<Tip> {
    let busy = snapshot
        .network
        .down_per_sec
        .saturating_add(snapshot.network.up_per_sec);
    if busy < limits.network_busy_bytes_per_sec {
        return None;
    }
    let top: Option<&ProcInfo> = snapshot
        .processes
        .iter()
        .filter(|process| process.connections >= limits.network_connections)
        .max_by_key(|process| process.connections);
    let top = top?;
    Some(Tip {
        id: "network_busy".to_string(),
        severity: Severity::Info,
        title: format!("{} is busy on the internet", top.app_label),
        why: "Downloads and uploads use your connection. When one app takes most of it, calls and video start to stutter."
            .to_string(),
        evidence: vec![
            format!(
                "Downloading {} per second, uploading {} per second.",
                bytes(snapshot.network.down_per_sec),
                bytes(snapshot.network.up_per_sec)
            ),
            format!(
                "{} has {} open connections.",
                top.app_label, top.connections
            ),
        ],
        suggestion: "Pause the download or close the app if you need the connection for something else."
            .to_string(),
        action: TipAction::EndApp {
            app: top.app.clone(),
            label: top.app_label.clone(),
        },
    })
}

fn free_ratio(disk: &DiskInfo) -> f32 {
    if disk.total == 0 {
        0.0
    } else {
        disk.free as f32 / disk.total as f32
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{
        CpuStats, DiskInfo, DiskIo, MemoryStats, NetStats, PowerInfo, ProcInfo, StartupStats,
        SustainedCpu,
    };

    const GB: u64 = 1024 * 1024 * 1024;

    fn healthy() -> Snapshot {
        Snapshot {
            cpu: CpuStats {
                brand: "Test CPU".to_string(),
                usage: 12.0,
                per_core: vec![10.0, 14.0],
            },
            memory: MemoryStats {
                used: 4 * GB,
                total: 16 * GB,
                available: 12 * GB,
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
            processes: vec![simple_process(1, "explorer.exe", 1.0, 200 * 1024 * 1024)],
            sustained_cpu: Vec::new(),
            startup: StartupStats {
                count: Some(3),
                names: vec!["OneDrive".to_string()],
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

    fn simple_process(pid: u32, app: &str, cpu: f32, memory: u64) -> ProcInfo {
        ProcInfo {
            pid,
            name: app.to_string(),
            exe: None,
            app: app.to_string(),
            group_key: app.to_string(),
            app_label: app.trim_end_matches(".exe").to_string(),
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

    fn ids(tips: &[Tip]) -> Vec<&str> {
        tips.iter().map(|tip| tip.id.as_str()).collect()
    }

    #[test]
    fn healthy_machine_has_no_tips() {
        assert!(evaluate(&healthy()).is_empty());
    }

    #[test]
    fn ram_above_85_percent_is_flagged() {
        let mut snapshot = healthy();
        snapshot.memory.used = 15 * GB;
        snapshot
            .processes
            .push(simple_process(42, "chrome.exe", 2.0, 4 * GB));
        let tips = evaluate(&snapshot);
        assert!(ids(&tips).contains(&"ram_high"));
        let tip = tips.iter().find(|tip| tip.id == "ram_high").expect("tip");
        assert_eq!(
            tip.action,
            TipAction::EndProcess {
                pid: 42,
                name: "chrome.exe".to_string()
            }
        );
        assert!(tip.evidence.iter().any(|line| line.contains("94%")));
    }

    #[test]
    fn sustained_cpu_is_flagged_after_a_while() {
        let mut snapshot = healthy();
        snapshot.sustained_cpu.push(SustainedCpu {
            pid: 7,
            name: "clipper.exe".to_string(),
            app_label: "clipper".to_string(),
            avg_cpu: 55.0,
            seconds: 75,
        });
        let tips = evaluate(&snapshot);
        assert!(ids(&tips).contains(&"cpu_sustained"));
    }

    #[test]
    fn short_cpu_spike_is_ignored() {
        let mut snapshot = healthy();
        snapshot.sustained_cpu.push(SustainedCpu {
            pid: 7,
            name: "clipper.exe".to_string(),
            app_label: "clipper".to_string(),
            avg_cpu: 55.0,
            seconds: 3,
        });
        assert!(!ids(&evaluate(&snapshot)).contains(&"cpu_sustained"));
    }

    #[test]
    fn low_disk_space_is_flagged_for_fixed_disks_only() {
        let mut snapshot = healthy();
        snapshot.disks[0].free = 5 * GB;
        assert!(ids(&evaluate(&snapshot)).contains(&"disk_low"));

        snapshot.disks[0].removable = true;
        assert!(!ids(&evaluate(&snapshot)).contains(&"disk_low"));
    }

    #[test]
    fn many_startup_apps_are_flagged() {
        let mut snapshot = healthy();
        snapshot.startup = StartupStats {
            count: Some(23),
            names: vec!["Steam".to_string(), "Discord".to_string()],
        };
        assert!(ids(&evaluate(&snapshot)).contains(&"startup_many"));
    }

    #[test]
    fn unknown_startup_count_does_not_crash_or_flag() {
        let mut snapshot = healthy();
        snapshot.startup = StartupStats::default();
        assert!(!ids(&evaluate(&snapshot)).contains(&"startup_many"));
    }

    #[test]
    fn heavy_disk_use_from_one_process_is_flagged() {
        let mut snapshot = healthy();
        let mut busy = simple_process(9, "backup.exe", 3.0, 100 * 1024 * 1024);
        busy.disk_write_per_sec = 30 * 1024 * 1024;
        snapshot.processes.push(busy);
        let tips = evaluate(&snapshot);
        assert!(ids(&tips).contains(&"disk_busy"));
    }

    #[test]
    fn many_background_apps_on_small_ram_is_flagged() {
        let mut snapshot = healthy();
        snapshot.memory.total = 8 * GB;
        snapshot.memory.used = 5 * GB;
        snapshot.processes = (0..30)
            .map(|index| simple_process(index, &format!("app{index}.exe"), 0.1, 10 * 1024 * 1024))
            .collect();
        let tips = evaluate(&snapshot);
        assert!(ids(&tips).contains(&"background_many"));
    }

    #[test]
    fn long_uptime_is_flagged() {
        let mut snapshot = healthy();
        snapshot.uptime_secs = 9 * 86_400;
        assert!(ids(&evaluate(&snapshot)).contains(&"uptime_long"));
    }

    #[test]
    fn busy_network_with_open_connections_names_the_app() {
        let mut snapshot = healthy();
        snapshot.network.down_per_sec = 4 * 1024 * 1024;
        let mut app = simple_process(12, "browser.exe", 1.0, 500 * 1024 * 1024);
        app.connections = 40;
        snapshot.processes.push(app);
        let tips = evaluate(&snapshot);
        let tip = tips
            .iter()
            .find(|tip| tip.id == "network_busy")
            .expect("network tip");
        assert_eq!(
            tip.action,
            TipAction::EndApp {
                app: "browser.exe".to_string(),
                label: "browser".to_string()
            }
        );
    }

    #[test]
    fn tips_are_sorted_by_severity() {
        let mut snapshot = healthy();
        snapshot.uptime_secs = 9 * 86_400;
        snapshot.memory.used = 16 * GB;
        let tips = evaluate(&snapshot);
        assert_eq!(
            tips.first().map(|tip| tip.severity),
            Some(Severity::Critical)
        );
    }

    fn flagged(snapshot: &Snapshot, id: &str) -> bool {
        ids(&evaluate(snapshot)).contains(&id)
    }

    #[test]
    fn zero_total_ram_is_ignored_without_panicking() {
        let mut snapshot = healthy();
        snapshot.memory.total = 0;
        snapshot.memory.used = 0;
        snapshot.memory.available = 0;
        assert!(!flagged(&snapshot, "ram_high"));
        assert!(!flagged(&snapshot, "background_many"));
        assert_eq!(snapshot.memory.percent_used(), 0.0);
    }

    #[test]
    fn no_disks_reported_is_ignored() {
        let mut snapshot = healthy();
        snapshot.disks.clear();
        assert!(!flagged(&snapshot, "disk_low"));
    }

    #[test]
    fn a_disk_with_zero_size_is_ignored() {
        let mut snapshot = healthy();
        snapshot.disks[0].total = 0;
        snapshot.disks[0].free = 0;
        assert!(!flagged(&snapshot, "disk_low"));
        assert_eq!(snapshot.disks[0].percent_free(), 0.0);
    }

    #[test]
    fn zero_uptime_is_ignored() {
        let mut snapshot = healthy();
        snapshot.uptime_secs = 0;
        assert!(!flagged(&snapshot, "uptime_long"));
    }

    #[test]
    fn a_single_process_at_full_cpu_is_flagged() {
        let mut snapshot = healthy();
        snapshot.processes = vec![simple_process(7, "solo.exe", 100.0, 100 * 1024 * 1024)];
        snapshot.sustained_cpu.push(SustainedCpu {
            pid: 7,
            name: "solo.exe".to_string(),
            app_label: "solo".to_string(),
            avg_cpu: 100.0,
            seconds: 61,
        });
        let tips = evaluate(&snapshot);
        let tip = tips
            .iter()
            .find(|tip| tip.id == "cpu_sustained")
            .expect("cpu tip");
        assert!(tip.evidence.iter().any(|line| line.contains("100%")));
        assert_eq!(
            tip.action,
            TipAction::EndProcess {
                pid: 7,
                name: "solo.exe".to_string()
            }
        );
    }

    #[test]
    fn no_processes_at_all_is_ignored() {
        let mut snapshot = healthy();
        snapshot.processes.clear();
        snapshot.sustained_cpu.clear();
        assert!(evaluate(&snapshot).is_empty());
    }

    #[test]
    fn empty_and_replacement_character_names_do_not_panic() {
        let mut snapshot = healthy();
        snapshot.memory.used = 15 * GB;
        snapshot.processes = vec![
            simple_process(0, "", 0.0, 0),
            simple_process(9, "\u{FFFD}.exe", 60.0, 4 * GB),
        ];
        let tips = evaluate(&snapshot);
        let tip = tips.iter().find(|tip| tip.id == "ram_high").expect("tip");
        assert!(!tip.evidence.is_empty());
    }

    #[test]
    fn very_large_numbers_do_not_overflow() {
        let mut snapshot = healthy();
        snapshot.memory.total = u64::MAX;
        snapshot.memory.used = u64::MAX;
        snapshot.uptime_secs = u64::MAX;
        snapshot.disks[0].total = u64::MAX;
        snapshot.disks[0].free = 0;
        snapshot.network.down_per_sec = u64::MAX;
        snapshot.network.up_per_sec = u64::MAX;
        let mut hog = simple_process(80, "hog.exe", 100.0, u64::MAX);
        hog.disk_read_per_sec = u64::MAX;
        hog.disk_write_per_sec = u64::MAX;
        hog.connections = u32::MAX;
        snapshot.processes.push(hog);

        let tips = evaluate(&snapshot);
        assert!(ids(&tips).contains(&"ram_high"));
        assert!(ids(&tips).contains(&"disk_low"));
        assert!(ids(&tips).contains(&"disk_busy"));
        assert!(ids(&tips).contains(&"network_busy"));
        assert!(ids(&tips).contains(&"uptime_long"));
    }

    #[test]
    fn ram_threshold_is_exact_at_85_percent() {
        let mut snapshot = healthy();
        snapshot.memory.total = 10_000;
        snapshot.memory.used = 8_500;
        assert_eq!(snapshot.memory.percent_used(), 85.0);
        assert!(!flagged(&snapshot, "ram_high"), "85% must not fire");

        snapshot.memory.used = 8_501;
        assert!(flagged(&snapshot, "ram_high"), "85.01% must fire");
    }

    #[test]
    fn cpu_threshold_is_inclusive_at_25_percent_and_60_seconds() {
        let mut snapshot = healthy();
        let sample = |avg: f32, seconds: u64| SustainedCpu {
            pid: 5,
            name: "edge.exe".to_string(),
            app_label: "edge".to_string(),
            avg_cpu: avg,
            seconds,
        };

        snapshot.sustained_cpu = vec![sample(25.0, 60)];
        assert!(flagged(&snapshot, "cpu_sustained"), "exactly 25% for 60s");

        snapshot.sustained_cpu = vec![sample(24.9, 60)];
        assert!(!flagged(&snapshot, "cpu_sustained"), "24.9% must not fire");

        snapshot.sustained_cpu = vec![sample(25.0, 59)];
        assert!(!flagged(&snapshot, "cpu_sustained"), "59s must not fire");
    }

    #[test]
    fn disk_threshold_is_exact_at_10_percent_free() {
        let mut snapshot = healthy();
        snapshot.disks[0].total = 1_000;
        snapshot.disks[0].free = 100;
        assert_eq!(snapshot.disks[0].percent_free(), 10.0);
        assert!(!flagged(&snapshot, "disk_low"), "10% free must not fire");

        snapshot.disks[0].free = 99;
        assert!(flagged(&snapshot, "disk_low"), "9.9% free must fire");
    }

    #[test]
    fn startup_threshold_is_exact_at_ten_apps() {
        let mut snapshot = healthy();
        snapshot.startup = StartupStats {
            count: Some(10),
            names: Vec::new(),
        };
        assert!(!flagged(&snapshot, "startup_many"), "10 apps must not fire");

        snapshot.startup.count = Some(11);
        assert!(flagged(&snapshot, "startup_many"), "11 apps must fire");
    }

    #[test]
    fn tips_are_unique_and_stable_across_refreshes() {
        let mut snapshot = healthy();
        snapshot.memory.used = 16 * GB;
        snapshot.uptime_secs = 9 * 86_400;
        snapshot.startup.count = Some(20);

        let first = ids(&evaluate(&snapshot))
            .into_iter()
            .map(str::to_string)
            .collect::<Vec<_>>();
        let second = ids(&evaluate(&snapshot))
            .into_iter()
            .map(str::to_string)
            .collect::<Vec<_>>();
        assert_eq!(first, second);
        let unique: std::collections::HashSet<&String> = first.iter().collect();
        assert_eq!(unique.len(), first.len(), "a rule repeated its tip");
    }
}
