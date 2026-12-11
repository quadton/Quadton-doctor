//! Before and after numbers for every fix.
//!
//! Both readings come from the same snapshot type, so the diff can only use
//! numbers the collector measured the same way. When nothing moved, the result
//! is empty and the caller explains the change in words instead.

use serde::{Deserialize, Serialize};

use crate::format::{bytes, percent};
use crate::model::Snapshot;

/// The parts of a snapshot a fix can move.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Reading {
    pub memory_used: u64,
    pub cpu: f32,
    pub disk_free: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct FixReport {
    /// "Freed 1.8 GB on disk. Memory dropped 220 MB. CPU 18% → 4%."
    pub line: String,
    /// False when nothing measurable moved.
    pub measured: bool,
}

/// A change smaller than this is noise, not a fix.
const NOISE_BYTES: u64 = 16 * 1024 * 1024;
/// CPU moves on its own, so only a clear drop from a busy reading is reported.
const CPU_DROP_PERCENT: f32 = 5.0;
const CPU_BUSY_PERCENT: f32 = 10.0;

pub fn reading(snapshot: &Snapshot) -> Reading {
    Reading {
        memory_used: snapshot.memory.used,
        cpu: snapshot.cpu.usage,
        disk_free: main_disk_free(snapshot),
    }
}

/// The free space on the biggest fixed drive, which is the one people mean.
fn main_disk_free(snapshot: &Snapshot) -> u64 {
    snapshot
        .disks
        .iter()
        .filter(|disk| !disk.removable && disk.total > 0)
        .max_by_key(|disk| disk.total)
        .map(|disk| disk.free)
        .unwrap_or(0)
}

/// Build the short result line. `freed` is the byte count a fix reported itself.
pub fn describe(before: &Snapshot, after: &Snapshot, freed: Option<u64>) -> FixReport {
    let mut parts: Vec<String> = Vec::new();

    if let Some(freed) = freed.filter(|value| *value >= 1024 * 1024) {
        parts.push(format!("Freed {} on disk.", bytes(freed)));
    }

    let old = reading(before);
    let new = reading(after);
    let dropped = old.memory_used.saturating_sub(new.memory_used);
    if dropped >= NOISE_BYTES {
        parts.push(format!("Memory dropped {}.", bytes(dropped)));
    }
    if old.cpu >= CPU_BUSY_PERCENT && new.cpu + CPU_DROP_PERCENT <= old.cpu {
        parts.push(format!("CPU {} → {}.", percent(old.cpu), percent(new.cpu)));
    }

    FixReport {
        line: parts.join(" "),
        measured: !parts.is_empty(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{CpuStats, DiskInfo, MemoryStats, Snapshot};

    const MB: u64 = 1024 * 1024;

    fn snapshot(cpu: f32, memory_used: u64, disk_free: u64) -> Snapshot {
        Snapshot {
            cpu: CpuStats {
                usage: cpu,
                ..Default::default()
            },
            memory: MemoryStats {
                used: memory_used,
                total: 16 * 1024 * MB,
                ..Default::default()
            },
            disks: vec![DiskInfo {
                mount: "C:\\".to_string(),
                total: 500 * 1024 * MB,
                free: disk_free,
                ..Default::default()
            }],
            ..Default::default()
        }
    }

    #[test]
    fn freed_disk_space_is_reported_in_plain_words() {
        let report = describe(
            &snapshot(5.0, 4_000 * MB, 100 * 1024 * MB),
            &snapshot(5.0, 4_000 * MB, 101_800 * MB),
            Some(1800 * MB),
        );
        assert_eq!(report.line, "Freed 1.8 GB on disk.");
        assert!(report.measured);
    }

    #[test]
    fn a_memory_drop_and_cpu_drop_are_both_shown() {
        let report = describe(
            &snapshot(18.0, 3_990 * MB, 0),
            &snapshot(4.0, 3_770 * MB, 0),
            None,
        );
        assert_eq!(report.line, "Memory dropped 220 MB. CPU 18% → 4%.");
    }

    #[test]
    fn a_low_cpu_reading_never_claims_a_drop() {
        // 9% to 1% is not evidence that the fix helped.
        let report = describe(
            &snapshot(9.0, 100 * MB, 0),
            &snapshot(1.0, 100 * MB, 0),
            None,
        );
        assert!(!report.measured, "{}", report.line);
    }

    #[test]
    fn a_small_memory_change_is_noise() {
        let report = describe(
            &snapshot(10.0, 4_000 * MB, 0),
            &snapshot(10.0, 3_995 * MB, 0),
            None,
        );
        assert_eq!(report.line, "");
        assert!(!report.measured);
    }

    #[test]
    fn memory_that_grew_is_not_claimed_as_a_drop() {
        let report = describe(
            &snapshot(10.0, 3_000 * MB, 0),
            &snapshot(10.0, 3_500 * MB, 0),
            None,
        );
        assert_eq!(report.line, "");
    }

    #[test]
    fn a_tiny_disk_freeing_is_not_reported() {
        let report = describe(
            &snapshot(5.0, 100 * MB, 0),
            &snapshot(5.0, 100 * MB, 0),
            Some(500 * 1024),
        );
        assert!(!report.measured);
    }

    #[test]
    fn both_readings_use_the_main_fixed_disk_only() {
        let mut before = snapshot(5.0, 100 * MB, 2_000 * MB);
        before.disks.push(DiskInfo {
            mount: "D:\\".to_string(),
            total: 8 * 1024 * MB,
            free: 1_000 * MB,
            removable: true,
            ..Default::default()
        });
        assert_eq!(reading(&before).disk_free, 2_000 * MB);
    }

    #[test]
    fn no_disks_still_gives_a_reading() {
        let mut before = snapshot(5.0, 100 * MB, 0);
        before.disks.clear();
        assert_eq!(reading(&before).disk_free, 0);
    }
}
