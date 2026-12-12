//! The one definition of every number Quadton Doctor shows.
//!
//! Each function here answers "what exactly is this number?" in one place, so a
//! screen, a tip and a test cannot drift apart. The rules follow Windows Task
//! Manager, which is what people compare against:
//!
//! - **CPU percent**: 100% minus the idle share over one sampling window, per
//!   core normalised. The whole-machine figure is the mean of the cores, so the
//!   cores shown always add up to the total shown. The window is the time
//!   between two collection passes (1 s by default), which is Task Manager's
//!   own default update speed.
//! - **Memory in use**: installed (usable) RAM minus available RAM. This is
//!   Task Manager's "In use", not "committed". "Available" is free plus standby.
//! - **Memory cached**: the standby and system cache pages Windows can drop at
//!   once. Task Manager shows this as "Cached".
//! - **Committed**: memory promised to programs, including the page file. It can
//!   be larger than installed RAM. Task Manager shows this as "Committed".
//! - **Disk read/write**: bytes moved per second, over the same window.
//! - **Disk busy percent**: the share of the window the drive spent serving
//!   requests, from the drive's own idle timer. It is busy time, not throughput:
//!   a slow disk can be 100% busy while moving very few bytes.
//!
//! A value that Windows does not report is `None`, never zero.

/// The CPU window, in seconds, that every CPU percent covers.
pub const CPU_WINDOW_SECS: f64 = 1.0;

/// The whole-machine CPU percent: the mean of the cores, so the parts add up to
/// the total. An empty list is 0, never a made-up number.
pub fn cpu_percent(per_core: &[f32]) -> f32 {
    if per_core.is_empty() {
        return 0.0;
    }
    let sum: f32 = per_core.iter().map(|core| core.clamp(0.0, 100.0)).sum();
    round1(sum / per_core.len() as f32)
}

/// A share of a whole, as a percent. Zero total means zero, not a divide error.
pub fn percent_of(part: u64, total: u64) -> f32 {
    if total == 0 {
        return 0.0;
    }
    // Not rounded: a rule that compares against a threshold needs the exact
    // share, while the screen rounds it for display.
    ((part as f64 / total as f64 * 100.0) as f32).clamp(0.0, 100.0)
}

/// Bytes moved per second over `seconds`. A window of zero is treated as one
/// second so a fast refresh can never multiply the rate.
pub fn per_second(bytes: u64, seconds: f64) -> u64 {
    let seconds = if seconds > 0.0001 { seconds } else { 1.0 };
    (bytes as f64 / seconds) as u64
}

/// Memory in use, as Task Manager counts it: usable RAM minus available RAM.
pub fn memory_in_use(total: u64, available: u64) -> u64 {
    total.saturating_sub(available)
}

/// The share of installed RAM in use.
pub fn memory_in_use_percent(total: u64, available: u64) -> f32 {
    percent_of(memory_in_use(total, available), total)
}

/// Drive busy time as a percent of the sample window.
///
/// `idle_delta` and `window_delta` are the drive's own idle-time and elapsed-time
/// counters (100 ns units) taken at the start and the end of the window.
pub fn busy_percent(idle_delta: u64, window_delta: u64) -> f32 {
    if window_delta == 0 {
        return 0.0;
    }
    let idle = idle_delta.min(window_delta);
    round1((1.0 - idle as f64 / window_delta as f64) as f32 * 100.0)
}

/// One decimal place, which is what every screen shows.
pub fn round1(value: f32) -> f32 {
    (value * 10.0).round() / 10.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cpu_total_is_the_mean_of_the_cores_it_shows() {
        // Task Manager paints the same thing: the overall bar is the cores.
        let cores = [10.0, 20.0, 30.0, 40.0];
        let total = cpu_percent(&cores);
        assert_eq!(total, 25.0);
        let mean = cores.iter().sum::<f32>() / cores.len() as f32;
        assert!((total - mean).abs() < 0.05);
    }

    #[test]
    fn a_single_busy_core_is_normalised_by_the_core_count() {
        // One core at 100% of eight is 12.5% of the machine, as Task Manager says.
        let cores = [100.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0];
        assert_eq!(cpu_percent(&cores), 12.5);
    }

    #[test]
    fn odd_core_values_cannot_push_the_total_over_a_hundred() {
        assert_eq!(cpu_percent(&[120.0, -5.0]), 50.0);
        assert_eq!(cpu_percent(&[]), 0.0);
        assert_eq!(cpu_percent(&[0.0]), 0.0);
    }

    #[test]
    fn memory_in_use_is_installed_minus_available() {
        // 16 GB installed, 6 GB available: 10 GB in use, 62.5%.
        let gb = 1024 * 1024 * 1024u64;
        assert_eq!(memory_in_use(16 * gb, 6 * gb), 10 * gb);
        assert_eq!(memory_in_use_percent(16 * gb, 6 * gb), 62.5);
        // Available can never be more than installed; the result is never negative.
        assert_eq!(memory_in_use(4 * gb, 8 * gb), 0);
    }

    #[test]
    fn a_rate_is_bytes_per_second_not_bytes_per_pass() {
        // 3 MB in a 2 s window is 1.5 MB/s, not 3 MB/s and not 6 MB/s.
        assert_eq!(per_second(3 * 1024 * 1024, 2.0), 1_572_864);
        assert_eq!(per_second(1024, 0.0), 1024);
        assert_eq!(per_second(0, 1.0), 0);
    }

    #[test]
    fn disk_busy_is_time_not_bytes() {
        // 90% of the window idle means 10% busy.
        assert_eq!(busy_percent(900, 1_000), 10.0);
        assert_eq!(busy_percent(0, 1_000), 100.0);
        assert_eq!(busy_percent(1_000, 1_000), 0.0);
        // A counter that ran backwards or a zero window is no reading, not a spike.
        assert_eq!(busy_percent(5_000, 1_000), 0.0);
        assert_eq!(busy_percent(10, 0), 0.0);
    }

    #[test]
    fn every_percent_stays_inside_the_range_the_screen_can_draw() {
        for (part, total) in [(0u64, 0u64), (1, 0), (5, 10), (10, 10), (11, 10)] {
            let value = percent_of(part, total);
            assert!(
                (0.0..=100.0).contains(&value),
                "{part}/{total} gave {value}"
            );
        }
    }
}
