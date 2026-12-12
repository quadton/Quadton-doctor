//! One plain answer to "Why is my PC slow right now?"
//!
//! The rules are simple, ordered and explainable. Each one looks only at the
//! numbers Quadton Doctor already measured, so the same snapshot always gives
//! the same sentence. No AI, no guessing: when the data is missing the answer
//! says so.

use serde::{Deserialize, Serialize};

use crate::format::{bytes, percent, rate};
use crate::model::{ProcInfo, Snapshot};

/// The short answer shown at the top of the overview.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct WhyAnswer {
    /// One short sentence. Never empty.
    pub headline: String,
    /// Optional second line with the exact numbers.
    pub evidence: Option<String>,
    /// True when the answer is only about missing data, not about the PC.
    pub missing: bool,
}

#[derive(Debug, Clone)]
pub struct WhyLimits {
    pub memory_high_percent: f32,
    pub memory_notice_percent: f32,
    pub disk_busy_bytes_per_sec: u64,
    pub cpu_high_percent: f32,
    pub sustained_cpu_percent: f32,
    pub disk_low_free_ratio: f32,
    /// An app must hold this much memory before it is named in a memory answer.
    pub named_app_min_bytes: u64,
}

impl Default for WhyLimits {
    fn default() -> Self {
        Self {
            memory_high_percent: 85.0,
            memory_notice_percent: 70.0,
            disk_busy_bytes_per_sec: 20 * 1024 * 1024,
            cpu_high_percent: 85.0,
            sustained_cpu_percent: 70.0,
            disk_low_free_ratio: 0.05,
            named_app_min_bytes: 1024 * 1024 * 1024,
        }
    }
}

pub fn answer(snapshot: &Snapshot) -> WhyAnswer {
    answer_with(snapshot, &WhyLimits::default())
}

pub fn answer_with(snapshot: &Snapshot, limits: &WhyLimits) -> WhyAnswer {
    let memory = &snapshot.memory;
    if memory.total == 0 {
        return WhyAnswer {
            headline:
                "Memory size is not available, so Quadton Doctor cannot tell why this PC is slow."
                    .to_string(),
            evidence: Some("Windows did not report the installed memory.".to_string()),
            missing: true,
        };
    }
    if snapshot.processes.is_empty() {
        return WhyAnswer {
            headline: "Quadton Doctor is still reading this PC.".to_string(),
            evidence: Some("The process list is not ready yet.".to_string()),
            missing: true,
        };
    }

    let apps = app_memory(&snapshot.processes);
    let biggest = apps
        .iter()
        .max_by_key(|(_, total)| *total)
        .filter(|(_, total)| *total >= limits.named_app_min_bytes);

    let used_percent = memory.percent_used();
    if used_percent >= limits.memory_high_percent {
        let headline = match biggest {
            Some((label, total)) => format!(
                "{} is using {} of your {}, so other apps are being pushed to disk.",
                label,
                bytes(*total),
                bytes(memory.total)
            ),
            None => format!(
                "Memory is {} full, so Windows is moving data to the drive.",
                percent(used_percent)
            ),
        };
        return WhyAnswer {
            headline,
            evidence: Some(format!(
                "Memory is {} full, and only {} is still free.",
                percent(used_percent),
                bytes(memory.available)
            )),
            missing: false,
        };
    }

    if let Some(busy) = busiest_disk_app(&snapshot.processes, limits.disk_busy_bytes_per_sec) {
        let total = snapshot
            .disk_io
            .read_per_sec
            .saturating_add(snapshot.disk_io.write_per_sec);
        return WhyAnswer {
            headline: format!(
                "Your disk is busy because {} is {} every second.",
                busy.label, busy.action
            ),
            evidence: Some(format!(
                "The whole PC is moving {} of disk data every second.",
                rate(total)
            )),
            missing: false,
        };
    }

    if let Some((label, cpu)) = busiest_cpu(snapshot, limits) {
        return WhyAnswer {
            headline: format!(
                "{} is using {} of your processor, so other apps have to wait.",
                label,
                percent(cpu)
            ),
            evidence: Some(format!(
                "The whole PC is at {} of the processor.",
                percent(snapshot.cpu.usage)
            )),
            missing: false,
        };
    }

    if used_percent >= limits.memory_notice_percent {
        if let Some((label, total)) = biggest {
            return WhyAnswer {
                headline: format!(
                    "{} is holding {}, the largest share of your memory.",
                    label,
                    bytes(*total)
                ),
                evidence: Some(format!(
                    "Memory is {} full. There is still {} free.",
                    percent(used_percent),
                    bytes(memory.available)
                )),
                missing: false,
            };
        }
    }

    if let Some(disk) = snapshot
        .disks
        .iter()
        .filter(|disk| !disk.removable && disk.total > 0)
        .find(|disk| (disk.free as f64 / disk.total as f64) < f64::from(limits.disk_low_free_ratio))
    {
        return WhyAnswer {
            headline: format!(
                "{} is almost full, so Windows has little room for updates and temporary files.",
                disk.mount
            ),
            evidence: Some(format!(
                "Only {} free of {}.",
                bytes(disk.free),
                bytes(disk.total)
            )),
            missing: false,
        };
    }

    WhyAnswer {
        headline: format!(
            "Nothing looks wrong right now. CPU {}, memory {}.",
            percent(snapshot.cpu.usage),
            percent(used_percent)
        ),
        evidence: None,
        missing: false,
    }
}

struct BusyApp {
    label: String,
    action: String,
}

fn busiest_disk_app(processes: &[ProcInfo], minimum: u64) -> Option<BusyApp> {
    let busiest = processes.iter().max_by_key(|process| {
        process
            .disk_read_per_sec
            .saturating_add(process.disk_write_per_sec)
    })?;
    let read = busiest.disk_read_per_sec;
    let write = busiest.disk_write_per_sec;
    if read.saturating_add(write) < minimum {
        return None;
    }
    // Say what the process is actually doing, not a made-up busy percentage.
    let action = if write >= read {
        format!("writing {}", rate(write))
    } else {
        format!("reading {}", rate(read))
    };
    Some(BusyApp {
        label: busiest.app_label.clone(),
        action,
    })
}

fn busiest_cpu(snapshot: &Snapshot, limits: &WhyLimits) -> Option<(String, f32)> {
    let sustained = snapshot
        .sustained_cpu
        .iter()
        .filter(|sample| sample.avg_cpu >= limits.sustained_cpu_percent)
        .max_by(|a, b| a.avg_cpu.total_cmp(&b.avg_cpu));
    if let Some(sample) = sustained {
        return Some((sample.app_label.clone(), sample.avg_cpu));
    }
    if snapshot.cpu.usage < limits.cpu_high_percent {
        return None;
    }
    let top = snapshot
        .processes
        .iter()
        .max_by(|a, b| a.cpu.total_cmp(&b.cpu))
        .filter(|process| process.cpu >= 25.0)?;
    Some((top.app_label.clone(), top.cpu))
}

/// Total memory per app label, so Chrome's 14 processes count as one app.
fn app_memory(processes: &[ProcInfo]) -> Vec<(String, u64)> {
    let mut totals: Vec<(String, u64)> = Vec::new();
    for process in processes {
        match totals
            .iter_mut()
            .find(|(label, _)| label == &process.app_label)
        {
            Some((_, total)) => *total = total.saturating_add(process.memory),
            None => totals.push((process.app_label.clone(), process.memory)),
        }
    }
    totals
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{
        CpuStats, DiskInfo, DiskIo, MemoryStats, NetStats, PowerInfo, ProcInfo, StartupStats,
        SustainedCpu,
    };

    const GB: u64 = 1024 * 1024 * 1024;
    const MB: u64 = 1024 * 1024;

    fn healthy(total: u64, used: u64) -> Snapshot {
        Snapshot {
            cpu: CpuStats {
                brand: "Test CPU".to_string(),
                usage: 8.0,
                per_core: vec![8.0, 8.0],
            },
            memory: MemoryStats {
                used,
                total,
                available: total.saturating_sub(used),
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

    #[test]
    fn a_healthy_pc_gets_the_calm_answer_with_numbers() {
        let answer = answer(&healthy(16 * GB, 4 * GB));
        assert!(!answer.missing);
        assert!(
            answer
                .headline
                .starts_with("Nothing looks wrong right now."),
            "{}",
            answer.headline
        );
        assert!(answer.headline.contains("CPU 8%"));
        assert!(answer.headline.contains("memory 25%"));
        assert!(answer.evidence.is_none());
    }

    #[test]
    fn full_memory_names_the_biggest_app_and_its_share() {
        let mut snapshot = healthy(8 * GB, 7_600 * MB);
        snapshot.processes = vec![
            process(1, "chrome.exe", 3.0, 2 * GB),
            process(2, "chrome.exe", 2.0, 2 * GB),
            process(3, "notepad.exe", 0.2, 50 * MB),
        ];
        let answer = answer(&snapshot);
        assert_eq!(
            answer.headline,
            "Chrome is using 4.0 GB of your 8.0 GB, so other apps are being pushed to disk."
        );
        assert!(answer.evidence.expect("evidence").contains("93%"));
    }

    #[test]
    fn a_busy_disk_names_the_app_and_says_what_it_does() {
        let mut snapshot = healthy(16 * GB, 4 * GB);
        let mut writer = process(9, "backup.exe", 2.0, 300 * MB);
        writer.disk_write_per_sec = 40 * MB;
        snapshot.processes.push(writer);
        snapshot.disk_io.write_per_sec = 41 * MB;
        let answer = answer(&snapshot);
        assert!(answer.headline.contains("Backup"), "{}", answer.headline);
        assert!(answer.headline.contains("writing"), "{}", answer.headline);
        assert!(!answer.headline.contains("100%"));
    }

    #[test]
    fn a_reading_process_is_described_as_reading() {
        let mut snapshot = healthy(16 * GB, 4 * GB);
        let mut reader = process(9, "scan.exe", 1.0, 100 * MB);
        reader.disk_read_per_sec = 50 * MB;
        snapshot.processes.push(reader);
        let answer = answer(&snapshot);
        assert!(answer.headline.contains("reading"), "{}", answer.headline);
    }

    #[test]
    fn a_sustained_cpu_hog_is_named() {
        let mut snapshot = healthy(16 * GB, 4 * GB);
        snapshot.cpu.usage = 70.0;
        snapshot
            .processes
            .push(process(7, "clipchamp.exe", 62.0, 500 * MB));
        snapshot.sustained_cpu.push(SustainedCpu {
            pid: 7,
            name: "clipchamp.exe".to_string(),
            app_label: "Clipchamp".to_string(),
            avg_cpu: 74.0,
            seconds: 45,
        });
        let answer = answer(&snapshot);
        assert!(
            answer
                .headline
                .starts_with("Clipchamp is using 74% of your processor"),
            "{}",
            answer.headline
        );
    }

    #[test]
    fn a_short_cpu_spike_is_not_called_slow() {
        let mut snapshot = healthy(16 * GB, 4 * GB);
        snapshot.cpu.usage = 80.0;
        snapshot
            .processes
            .push(process(7, "installer.exe", 70.0, 100 * MB));
        let answer = answer(&snapshot);
        assert!(
            answer
                .headline
                .starts_with("Nothing looks wrong right now."),
            "{}",
            answer.headline
        );
    }

    #[test]
    fn memory_between_the_lines_names_the_biggest_app_without_panic() {
        let mut snapshot = healthy(16 * GB, 12 * GB);
        snapshot.processes = vec![process(1, "steam.exe", 1.0, 3 * GB)];
        let answer = answer(&snapshot);
        assert!(answer.headline.contains("Steam"), "{}", answer.headline);
        assert!(!answer.headline.contains("pushed to disk"));
    }

    #[test]
    fn almost_full_disk_is_explained() {
        let mut snapshot = healthy(16 * GB, 4 * GB);
        snapshot.disks[0].total = 100 * GB;
        snapshot.disks[0].free = 2 * GB;
        let answer = answer(&snapshot);
        assert!(
            answer.headline.contains("C:\\ is almost full"),
            "{}",
            answer.headline
        );
    }

    #[test]
    fn missing_memory_size_is_stated_not_guessed() {
        let mut snapshot = healthy(16 * GB, 4 * GB);
        snapshot.memory = MemoryStats::default();
        let answer = answer(&snapshot);
        assert!(answer.missing);
        assert!(answer.headline.contains("not available"));
    }

    #[test]
    fn an_empty_process_list_is_stated_as_not_ready() {
        let mut snapshot = healthy(16 * GB, 4 * GB);
        snapshot.processes.clear();
        let answer = answer(&snapshot);
        assert!(answer.missing);
        assert!(answer.headline.contains("still reading"));
    }

    #[test]
    fn full_memory_is_answered_before_a_busy_disk() {
        let mut snapshot = healthy(8 * GB, 7_900 * MB);
        let mut busy = process(9, "backup.exe", 1.0, 2 * GB);
        busy.disk_write_per_sec = 80 * MB;
        snapshot.processes.push(busy);
        let answer = answer(&snapshot);
        assert!(
            answer.headline.contains("pushed to disk"),
            "{}",
            answer.headline
        );
    }

    #[test]
    fn a_removable_disk_is_never_called_full() {
        let mut snapshot = healthy(16 * GB, 4 * GB);
        snapshot.disks[0].free = 1;
        snapshot.disks[0].removable = true;
        let answer = answer(&snapshot);
        assert!(
            !answer.headline.contains("almost full"),
            "{}",
            answer.headline
        );
    }

    #[test]
    fn the_answer_is_stable_for_the_same_snapshot() {
        let snapshot = healthy(16 * GB, 12 * GB);
        assert_eq!(answer(&snapshot), answer(&snapshot));
        assert!(!answer(&snapshot).headline.is_empty());
    }
}
