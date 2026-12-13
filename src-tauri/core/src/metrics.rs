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

/// The shortest window a percent or a rate may cover, in milliseconds. One
/// sample is not a reading: Task Manager samples once a second, and anything
/// under a quarter of a second is noise.
pub const MIN_WINDOW_MS: u64 = 250;

/// One drive counter reading, in the drive's own 100 ns units.
///
/// `idle` is the time the drive spent with nothing to do, and `window` is the
/// elapsed time the drive counted. Both only grow, until the counter resets.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct DiskCounters {
    pub idle: u64,
    pub window: u64,
}

impl DiskCounters {
    pub fn new(idle: u64, window: u64) -> Self {
        Self { idle, window }
    }
}

/// Busy time between two counter readings, as a percent of that window.
///
/// `None` when the two readings cannot give an honest number: a counter that
/// went backwards (a reset or a new drive), a window that did not grow, or a
/// window shorter than `MIN_WINDOW_MS`. A reset is never a 100% spike.
pub fn busy_percent_between(previous: DiskCounters, current: DiskCounters) -> Option<f32> {
    let idle = current.idle.checked_sub(previous.idle)?;
    let window = current.window.checked_sub(previous.window)?;
    // 100 ns units, so a quarter of a second is 2 500 000.
    if window < MIN_WINDOW_MS.saturating_mul(10_000) {
        return None;
    }
    Some(busy_percent(idle, window))
}

/// Bytes moved per second between two counter readings.
///
/// `None` when the counter went backwards (a reset, a new interface or a new
/// process), when the window is shorter than `MIN_WINDOW_MS`, or when the
/// window is not a real number. The first reading of a counter is never a rate.
pub fn rate_between(previous: u64, current: u64, seconds: f64) -> Option<u64> {
    if !seconds.is_finite() || seconds * 1000.0 < MIN_WINDOW_MS as f64 {
        return None;
    }
    let moved = current.checked_sub(previous)?;
    Some(per_second(moved, seconds))
}

/// The whole-machine CPU percent, only when the sample covers a real window.
///
/// The first pass after start has no window yet, so it has no reading: `None`,
/// never the single-sample 0 or 100 that the raw counters would give.
pub fn cpu_percent_sampled(per_core: &[f32], window_ms: u64) -> Option<f32> {
    if per_core.is_empty() || window_ms < MIN_WINDOW_MS {
        return None;
    }
    Some(cpu_percent(per_core))
}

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

/// Bytes as mebibytes. One division by 1024 twice, done once here, so no
/// screen can divide a value that is already in MB and make it tiny.
pub fn mb(bytes: u64) -> f64 {
    bytes as f64 / 1_048_576.0
}

/// Bytes as gibibytes, built from `mb` so the step is the same one.
pub fn gb(bytes: u64) -> f64 {
    mb(bytes) / 1024.0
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
    fn an_idle_sample_reads_zero_percent() {
        // Idle time grew by the whole window: the drive did nothing.
        let previous = DiskCounters::new(1_000_000, 1_000_000);
        let current = DiskCounters::new(11_000_000, 11_000_000);
        assert_eq!(busy_percent_between(previous, current), Some(0.0));
        // And an idle PC is 0% busy on every core.
        assert_eq!(cpu_percent_sampled(&[0.0, 0.0, 0.0, 0.0], 500), Some(0.0));
    }

    #[test]
    fn a_fully_busy_sample_reads_a_hundred_percent() {
        // The idle timer did not move in a whole second.
        let previous = DiskCounters::new(1_000_000, 1_000_000);
        let current = DiskCounters::new(1_000_000, 11_000_000);
        assert_eq!(busy_percent_between(previous, current), Some(100.0));
        assert_eq!(cpu_percent_sampled(&[100.0, 100.0], 1000), Some(100.0));
    }

    #[test]
    fn a_two_sample_delta_covers_only_the_time_between_the_samples() {
        // 900 ms idle out of a 1 s window is 10% busy, whatever the counters
        // said before the first sample.
        let previous = DiskCounters::new(50_000_000, 60_000_000);
        let current = DiskCounters::new(59_000_000, 70_000_000);
        assert_eq!(busy_percent_between(previous, current), Some(10.0));

        // 2 MB in a 2 s window is 1 MB/s, not 2 and not 4.
        assert_eq!(
            rate_between(4 * 1024 * 1024, 6 * 1024 * 1024, 2.0),
            Some(1_048_576)
        );
        assert_eq!(rate_between(0, 0, 1.0), Some(0));
    }

    #[test]
    fn a_counter_reset_is_no_reading_not_a_spike() {
        let previous = DiskCounters::new(90_000_000, 100_000_000);
        // The drive was re-enumerated and its counters started again at zero.
        let reset = DiskCounters::new(0, 1_000_000);
        assert_eq!(busy_percent_between(previous, reset), None);
        // A window that did not grow is no reading either.
        assert_eq!(
            busy_percent_between(DiskCounters::new(1, 5), DiskCounters::new(1, 5)),
            None
        );
        // A network or process counter that restarted is no rate, not a huge one.
        assert_eq!(rate_between(10_000_000, 100, 1.0), None);
    }

    #[test]
    fn a_window_under_a_quarter_second_is_not_a_reading() {
        // 100 ms of window, however busy it looks.
        assert_eq!(
            busy_percent_between(DiskCounters::new(0, 0), DiskCounters::new(0, 1_000_000)),
            None
        );
        assert_eq!(rate_between(0, 10_000, 0.1), None);
        assert_eq!(rate_between(0, 10_000, f64::NAN), None);
        // The first CPU pass has no window at all.
        assert_eq!(cpu_percent_sampled(&[42.0, 42.0], 0), None);
    }

    #[test]
    fn bytes_become_megabytes_with_one_conversion() {
        // 8 MB stays 8 MB. This is the size Task Manager shows for the app.
        assert_eq!(mb(8 * 1_048_576), 8.0);
        assert_eq!(mb(1_048_576), 1.0);
        assert_eq!(mb(5_242_880), 5.0);
        assert_eq!(gb(1_073_741_824), 1.0);
        assert_eq!(gb(16 * 1_073_741_824), 16.0);
        assert_eq!(mb(0), 0.0);
    }

    #[test]
    fn a_megabyte_value_is_never_divided_twice() {
        // 8 MB as 8.0, not 0.0078 and not 0.0000076.
        let shown = mb(8 * 1_048_576);
        assert!((shown - 8.0).abs() < f64::EPSILON);
        assert!(shown > 1.0, "a second division would take 8 MB under 1 MB");
        // The screen rounds a real value, so 8.4 MB reads as 8 MB.
        assert_eq!(format!("{:.0}", mb(8_808_857)), "8");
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
