//! One collector owns all live state and produces snapshots for the UI.
//!
//! Refresh rates are staggered on purpose: CPU, memory and network once per
//! second, processes every ~2 seconds, disks every 5 seconds. That keeps
//! Quadton Doctor itself well under 2% CPU.

use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use quadton_core::{
    self as core, CpuStats, DiskInfo, DiskIo, HistoryPoint, MemoryStats, Mover, NetStats,
    PowerInfo, ProcInfo, SelfCost, Snapshot, SustainedCpu,
};
use sysinfo::{Disks, Networks, ProcessesToUpdate, System};

use crate::monitoring::lifecycle::Lifecycle;

const PROCESS_REFRESH: Duration = Duration::from_millis(1900);
const DISK_REFRESH: Duration = Duration::from_secs(5);
const NETWORK_REFRESH: Duration = Duration::from_millis(900);
/// The shortest window a CPU sample may cover. One sample is not a reading:
/// Windows needs two, and Task Manager itself samples about once a second.
const CPU_WINDOW: Duration = Duration::from_millis(core::metrics::MIN_WINDOW_MS);
/// One app over a quarter of the whole CPU, for a full minute, is a cause.
const SUSTAINED_THRESHOLD: f32 = 25.0;
const MIN_SUSTAINED_SECONDS: u64 = 60;
/// Drive health is asked rarely: it does not change second by second.
const HEALTH_REFRESH: Duration = Duration::from_secs(300);

struct CpuTrack {
    name: String,
    app_label: String,
    above_secs: f64,
    total_cpu: f64,
    samples: u32,
}

pub struct Collector {
    system: System,
    disks: Disks,
    networks: Networks,
    lifecycle: Lifecycle,
    processes: Vec<ProcInfo>,
    sustained: Vec<SustainedCpu>,
    tracks: HashMap<u32, CpuTrack>,
    last_process_refresh: Option<Instant>,
    last_network_refresh: Option<Instant>,
    last_disk_refresh: Option<Instant>,
    net_totals: HashMap<String, (u64, u64)>,
    net_rates: NetStats,
    disk_io: DiskIo,
    /// When the last CPU sample was taken, and the window it covered.
    cpu_at: Option<Instant>,
    cpu_window_ms: u64,
    /// False until the first sample that covers a real window.
    cpu_ready: bool,
    /// The processes seen on the last pass, so a new one takes no false rate.
    seen_pids: HashSet<u32>,
    os_name: String,
    host_name: String,
    /// The last 60 seconds, for the overview sparklines. Memory only.
    history: Vec<HistoryPoint>,
    /// When each process was first seen and how much memory it had then.
    mem_start: HashMap<u32, (Instant, u64)>,
    /// PIDs whose memory read Windows refused, with the name they had then.
    /// Asking again on every pass costs time and cannot succeed.
    memory_denied: HashMap<u32, String>,
    top_mover: Option<Mover>,
    /// The drive's own idle and elapsed counters at the last process refresh.
    disk_counters: Option<core::metrics::DiskCounters>,
    disk_counter_at: Option<Instant>,
    disk_busy: Option<f32>,
    /// A line from a drive that said it may fail.
    smart_warning: Option<String>,
    last_health_check: Option<Instant>,
    /// The fingerprint the last tip list and why answer were built from.
    last_fingerprint: Option<u64>,
    last_tips: Vec<core::Tip>,
    last_why: core::why::WhyAnswer,
}

impl Collector {
    pub fn new() -> Self {
        let mut system = System::new_all();
        system.refresh_all();
        let mut networks = Networks::new_with_refreshed_list();
        networks.refresh(true);
        let net_totals = totals(&networks);
        Self {
            system,
            disks: Disks::new_with_refreshed_list(),
            networks,
            lifecycle: Lifecycle::new(),
            processes: Vec::new(),
            sustained: Vec::new(),
            tracks: HashMap::new(),
            last_process_refresh: None,
            last_network_refresh: Some(Instant::now()),
            last_disk_refresh: Some(Instant::now()),
            net_totals,
            net_rates: NetStats::default(),
            disk_io: DiskIo::default(),
            // The counters were read a moment ago. The next sample needs a real
            // window of its own, so the first number the app shows is measured.
            cpu_at: Some(Instant::now()),
            cpu_window_ms: 0,
            cpu_ready: false,
            seen_pids: HashSet::new(),
            os_name: System::name().unwrap_or_else(|| "Windows".to_string()),
            host_name: System::host_name().unwrap_or_default(),
            history: Vec::new(),
            mem_start: HashMap::new(),
            memory_denied: HashMap::new(),
            top_mover: None,
            disk_counters: None,
            disk_counter_at: None,
            disk_busy: None,
            smart_warning: None,
            last_health_check: None,
            last_fingerprint: None,
            last_tips: Vec::new(),
            last_why: core::why::WhyAnswer::default(),
        }
    }

    pub fn snapshot(&mut self) -> Snapshot {
        self.sample_cpu();
        self.system.refresh_memory();
        self.refresh_processes_if_due();
        self.refresh_network_if_due();
        self.refresh_disks_if_due();

        let per_core: Vec<f32> = self
            .system
            .cpus()
            .iter()
            .map(|cpu| round1(cpu.cpu_usage()))
            .collect();
        let cpu = CpuStats {
            brand: self
                .system
                .cpus()
                .first()
                .map(|cpu| cpu.brand().trim().to_string())
                .unwrap_or_default(),
            // One definition: the whole-machine figure is the mean of the cores,
            // so the cores on the screen always add up to the total. A window
            // under a quarter second has no reading, so it shows none.
            usage: core::metrics::cpu_percent_sampled(&per_core, self.cpu_window_ms).unwrap_or(0.0),
            per_core,
        };

        // Cached, committed and the commit limit come from the same source Task
        // Manager reads. If Windows will not answer, they stay "not available".
        let (cached, committed, commit_limit) = crate::winapi_extra::memory_breakdown()
            .map(|(cached, committed, limit)| (Some(cached), Some(committed), Some(limit)))
            .unwrap_or((None, None, None));
        let memory = MemoryStats {
            used: self.system.used_memory(),
            total: self.system.total_memory(),
            available: self.system.available_memory(),
            swap_used: self.system.used_swap(),
            swap_total: self.system.total_swap(),
            cached,
            committed,
            commit_limit,
        };

        let disks = self
            .disks
            .iter()
            .map(|disk| DiskInfo {
                name: disk.name().to_string_lossy().to_string(),
                mount: disk.mount_point().to_string_lossy().to_string(),
                total: disk.total_space(),
                free: disk.available_space(),
                removable: disk.is_removable(),
            })
            .collect::<Vec<_>>();

        let mut snapshot = Snapshot {
            cpu,
            memory,
            disks,
            disk_io: self.disk_io.clone(),
            network: self.net_rates.clone(),
            uptime_secs: System::uptime(),
            processes: self.processes.clone(),
            sustained_cpu: self.sustained.clone(),
            startup: self.lifecycle.startup(),
            power: self.lifecycle.power(),
            is_admin: self.lifecycle.admin(),
            os_name: self.os_name.clone(),
            host_name: self.host_name.clone(),
            collected_at: now_epoch(),
            tips: Vec::new(),
            history: Vec::new(),
            top_mover: None,
            self_cost: SelfCost::default(),
            paused: false,
            why: quadton_core::why::WhyAnswer::default(),
            battery: crate::winapi_extra::battery(),
            temp_free: crate::winapi_extra::temp_free(),
            disk_busy: self.disk_busy,
            smart_warning: self.smart_warning.clone(),
        };
        snapshot.tips = Vec::new();
        snapshot.self_cost = self.self_cost();
        snapshot.top_mover = self.top_mover.clone();
        // The tips and the why answer are pure functions of the snapshot, so
        // build them only when an input the rules read has changed. Between two
        // process refreshes nothing they read has moved, and the last lists are
        // reused instead of built again.
        let fingerprint = rules_fingerprint(&snapshot);
        if self.last_fingerprint != Some(fingerprint) {
            snapshot.tips = core::tips::evaluate(&snapshot);
            snapshot.why = core::why::answer(&snapshot);
            self.last_fingerprint = Some(fingerprint);
            self.last_tips = snapshot.tips.clone();
            self.last_why = snapshot.why.clone();
        } else {
            snapshot.tips = self.last_tips.clone();
            snapshot.why = self.last_why.clone();
        }

        // One point per second: a 0.5 s refresh replaces the current second
        // instead of growing the buffer twice as fast.
        let at = snapshot.collected_at;
        let point = HistoryPoint {
            at,
            cpu: snapshot.cpu.usage,
            memory: snapshot.memory.used,
            disk: snapshot
                .disk_io
                .read_per_sec
                .saturating_add(snapshot.disk_io.write_per_sec),
            net: snapshot
                .network
                .down_per_sec
                .saturating_add(snapshot.network.up_per_sec),
        };
        match self.history.last_mut() {
            Some(last) if last.at == at => *last = point,
            _ => self.history.push(point),
        }
        self.history
            .retain(|point| at.saturating_sub(point.at) <= 60);
        if self.history.len() > 61 {
            let excess = self.history.len() - 61;
            self.history.drain(0..excess);
        }
        snapshot.history = self.history.clone();
        snapshot
    }

    /// Take a CPU sample, but only over a window that can be read.
    ///
    /// The counters need two readings at least `CPU_WINDOW` apart. The first
    /// one after start has no window yet, so this waits it out once, on the
    /// worker thread that collects, and publishes nothing before then. A later
    /// call that comes too soon keeps the last sample and its window.
    fn sample_cpu(&mut self) {
        let now = Instant::now();
        let since = self
            .cpu_at
            .map(|at| now.duration_since(at))
            .unwrap_or(CPU_WINDOW);
        if since < CPU_WINDOW {
            if self.cpu_ready {
                return;
            }
            std::thread::sleep(CPU_WINDOW - since);
        }
        let at = Instant::now();
        let window = self
            .cpu_at
            .map(|first| at.duration_since(first).as_millis() as u64)
            .unwrap_or(0);
        self.system.refresh_cpu_usage();
        self.cpu_at = Some(at);
        self.cpu_window_ms = window;
        self.cpu_ready = true;
    }

    /// What this app itself uses, read from its own process entry.
    fn self_cost(&self) -> SelfCost {
        let pid = sysinfo::Pid::from_u32(std::process::id());
        let cores = self.system.cpus().len().max(1) as f32;
        match self.system.processes().get(&pid) {
            Some(process) => SelfCost {
                // Same reading as the list, so this app's own line matches
                // Task Manager too.
                memory: crate::winapi_extra::private_working_set(pid.as_u32())
                    .unwrap_or_else(|| process.memory()),
                cpu: round1(process.cpu_usage() / cores),
            },
            None => SelfCost::default(),
        }
    }

    pub fn process_name(&self, pid: u32) -> Option<String> {
        self.processes
            .iter()
            .find(|process| process.pid == pid)
            .map(|process| process.name.clone())
    }

    /// Accept either the exe name ("chrome.exe") or the full group key (the
    /// exe path), so one install of an app can be ended on its own.
    pub fn app_pids(&self, key: &str) -> Vec<u32> {
        self.processes
            .iter()
            .filter(|process| process.app == key || process.group_key == key)
            .map(|process| process.pid)
            .collect()
    }

    pub fn app_label(&self, key: &str) -> Option<String> {
        self.processes
            .iter()
            .find(|process| process.app == key || process.group_key == key)
            .map(|process| process.app_label.clone())
    }

    pub fn power(&mut self) -> PowerInfo {
        self.lifecycle.power()
    }

    pub fn set_power(&mut self, info: PowerInfo) {
        self.lifecycle.set_power(info);
    }

    fn refresh_processes_if_due(&mut self) {
        let now = Instant::now();
        let elapsed = self
            .last_process_refresh
            .map(|last| now.duration_since(last))
            .unwrap_or(PROCESS_REFRESH);
        if elapsed < PROCESS_REFRESH && !self.processes.is_empty() {
            return;
        }
        self.last_process_refresh = Some(now);
        self.system.refresh_processes(ProcessesToUpdate::All, true);

        // Drive busy time since the last pass. Busy time is not throughput, so
        // this is the only honest source for a "disk is 100% busy" reading. It
        // is a slow call, so it runs at most once a second.
        let counters_due = self
            .disk_counter_at
            .map(|last| last.elapsed() >= Duration::from_millis(900))
            .unwrap_or(true);
        if counters_due {
            self.disk_counter_at = Some(Instant::now());
        }
        if let Some(counters) = counters_due
            .then(crate::winapi_extra::disk_counters)
            .flatten()
        {
            let current = core::metrics::DiskCounters::new(
                counters.0.max(0) as u64,
                counters.1.max(0) as u64,
            );
            if let Some(previous) = self.disk_counters {
                // A counter that reset, or a window too short to read, gives no
                // percent at all. The last honest reading stays on the screen.
                if let Some(busy) = core::metrics::busy_percent_between(previous, current) {
                    self.disk_busy = Some(busy);
                }
            }
            self.disk_counters = Some(current);
        }
        // Drive health changes slowly; ask every five minutes, not every second.
        let health_due = self
            .last_health_check
            .map(|last| last.elapsed() >= HEALTH_REFRESH)
            .unwrap_or(true);
        if health_due {
            self.smart_warning = crate::winapi_extra::drive_warning();
            self.last_health_check = Some(Instant::now());
        }

        let delta = elapsed.as_secs_f64().max(0.001);
        let cores = self.system.cpus().len().max(1) as f32;
        let visible = crate::winapi::visible_window_pids();
        let hung = crate::winapi_extra::hung_pids();
        let connections = self.lifecycle.connection_counts();

        let mut processes = Vec::with_capacity(self.system.processes().len());
        let mut tracks: HashMap<u32, CpuTrack> = HashMap::new();
        let mut read_per_sec = 0u64;
        let mut write_per_sec = 0u64;

        for (pid, process) in self.system.processes() {
            let pid = pid.as_u32();
            let exe = process.exe().map(|path| path.to_string_lossy().to_string());
            let group_key =
                core::proc::group_key(exe.as_deref(), &process.name().to_string_lossy());
            let app = exe
                .as_deref()
                .and_then(|path| path.rsplit('\\').next())
                .map(|name| name.to_lowercase())
                .unwrap_or_else(|| process.name().to_string_lossy().to_lowercase());
            let label = app_label(&app);
            let usage = process.disk_usage();
            // A process seen for the first time has no previous counter, so its
            // lifetime bytes are not a rate. It waits one pass, then it counts.
            let (read_rate, write_rate) = if self.seen_pids.contains(&pid) {
                (
                    core::metrics::rate_between(0, usage.read_bytes, delta).unwrap_or(0),
                    core::metrics::rate_between(0, usage.written_bytes, delta).unwrap_or(0),
                )
            } else {
                (0, 0)
            };
            read_per_sec = read_per_sec.saturating_add(read_rate);
            write_per_sec = write_per_sec.saturating_add(write_rate);

            let cpu = round1(process.cpu_usage() / cores);
            if cpu >= SUSTAINED_THRESHOLD {
                let track = tracks.entry(pid).or_insert_with(|| CpuTrack {
                    name: process.name().to_string_lossy().to_string(),
                    app_label: label.clone(),
                    above_secs: 0.0,
                    total_cpu: 0.0,
                    samples: 0,
                });
                track.above_secs += delta;
                track.total_cpu += f64::from(cpu);
                track.samples += 1;
            }

            let name = process.name().to_string_lossy().to_string();
            // Task Manager's Memory column is the private working set, the pages
            // this process has to itself. sysinfo answers with the full working
            // set, shared pages included, which is several times larger. A
            // process Windows will not open keeps the full working set, and it
            // is not asked again, so the cost of a protected process is paid
            // once and not on every pass.
            let denied = self
                .memory_denied
                .get(&pid)
                .is_some_and(|denied| denied == &name);
            let memory = if denied {
                process.memory()
            } else {
                match crate::winapi_extra::private_working_set(pid) {
                    Some(bytes) => bytes,
                    None => {
                        self.memory_denied.insert(pid, name.clone());
                        process.memory()
                    }
                }
            };

            processes.push(ProcInfo {
                pid,
                name,
                exe,
                app,
                group_key,
                app_label: label,
                cpu,
                memory,
                disk_read_total: usage.total_read_bytes,
                disk_write_total: usage.total_written_bytes,
                disk_read_per_sec: read_rate,
                disk_write_per_sec: write_rate,
                background: !visible.contains(&pid),
                connections: connections.get(&pid).copied().unwrap_or(0),
                // Only a process with a window can be "not responding".
                responding: visible.contains(&pid).then(|| !hung.contains(&pid)),
            });
        }

        processes.sort_by(|a, b| {
            b.cpu
                .total_cmp(&a.cpu)
                .then_with(|| b.memory.cmp(&a.memory))
        });
        self.sustained = tracks
            .iter()
            .filter(|(_, track)| track.above_secs >= MIN_SUSTAINED_SECONDS as f64)
            .map(|(pid, track)| SustainedCpu {
                pid: *pid,
                name: track.name.clone(),
                app_label: track.app_label.clone(),
                avg_cpu: round1((track.total_cpu / f64::from(track.samples.max(1))) as f32),
                seconds: track.above_secs as u64,
            })
            .collect();
        self.sustained
            .sort_by(|a, b| b.avg_cpu.total_cmp(&a.avg_cpu));
        self.tracks = tracks;

        // Memory growth since each process was first seen. A process must have
        // been watched for most of a minute before it can be the top mover.
        let now_instant = Instant::now();
        let mut mover: Option<Mover> = None;
        for process in &processes {
            let entry = self
                .mem_start
                .entry(process.pid)
                .or_insert((now_instant, process.memory));
            let grown = process.memory.saturating_sub(entry.1);
            if now_instant.duration_since(entry.0).as_secs() >= 55 && grown > 0 {
                let better = match &mover {
                    Some(current) => grown > current.growth,
                    None => true,
                };
                if better {
                    mover = Some(Mover {
                        pid: process.pid,
                        name: process.name.clone(),
                        app_label: process.app_label.clone(),
                        growth: grown,
                    });
                }
            }
        }
        let live: HashSet<u32> = processes.iter().map(|process| process.pid).collect();
        self.mem_start.retain(|pid, _| live.contains(pid));
        self.memory_denied.retain(|pid, _| live.contains(pid));
        self.top_mover = mover;

        self.processes = processes;
        self.seen_pids = self.processes.iter().map(|process| process.pid).collect();
        self.disk_io = DiskIo {
            read_per_sec,
            write_per_sec,
        };
    }

    fn refresh_network_if_due(&mut self) {
        let now = Instant::now();
        let elapsed = self
            .last_network_refresh
            .map(|last| now.duration_since(last))
            .unwrap_or(Duration::ZERO);
        if elapsed < NETWORK_REFRESH {
            return;
        }
        self.last_network_refresh = Some(now);
        self.networks.refresh(true);
        let current = totals(&self.networks);
        let seconds = elapsed.as_secs_f64().max(0.001);
        let mut down = 0u64;
        let mut up = 0u64;
        for (name, (received, sent)) in &current {
            if let Some((old_received, old_sent)) = self.net_totals.get(name) {
                // An interface whose counter restarted, or a window too short to
                // read, adds nothing. It is not a burst of traffic.
                if let Some(rate) = core::metrics::rate_between(*old_received, *received, seconds) {
                    down = down.saturating_add(rate);
                }
                if let Some(rate) = core::metrics::rate_between(*old_sent, *sent, seconds) {
                    up = up.saturating_add(rate);
                }
            }
        }
        let total_down: u64 = current.values().map(|(received, _)| *received).sum();
        let total_up: u64 = current.values().map(|(_, sent)| *sent).sum();
        self.net_rates = NetStats {
            down_per_sec: down,
            up_per_sec: up,
            total_down,
            total_up,
        };
        self.net_totals = current;
    }

    fn refresh_disks_if_due(&mut self) {
        let due = self
            .last_disk_refresh
            .map(|last| last.elapsed() >= DISK_REFRESH)
            .unwrap_or(true);
        if !due {
            return;
        }
        self.last_disk_refresh = Some(Instant::now());
        self.disks.refresh(true);
    }
}

/// A cheap number that changes only when something a tip can talk about changed.
///
/// The rules read the process list, so this mixes in a few rounded values per
/// process plus the slow readings (disks, startup count, battery, drive health).
/// Values that move with every single tick, such as exact CPU use and exact byte
/// rates, are left out: between two process refreshes the answers really are the
/// same, and building them again would be pure waste.
fn rules_fingerprint(snapshot: &Snapshot) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    (snapshot.cpu.usage as i64).hash(&mut hasher);
    (snapshot.memory.percent_used() as i64).hash(&mut hasher);
    snapshot.memory.committed.hash(&mut hasher);
    snapshot.memory.commit_limit.hash(&mut hasher);
    snapshot.memory.total.hash(&mut hasher);
    (snapshot.uptime_secs / 60).hash(&mut hasher);
    snapshot
        .disk_busy
        .map(|busy| busy as i64 / 5)
        .hash(&mut hasher);
    snapshot
        .temp_free
        .map(|free| free / 268_435_456)
        .hash(&mut hasher);
    snapshot.smart_warning.hash(&mut hasher);
    snapshot
        .battery
        .map(|battery| (battery.on_battery, battery.percent))
        .hash(&mut hasher);
    snapshot.power.is_high.hash(&mut hasher);
    snapshot.startup.count.hash(&mut hasher);
    snapshot
        .disks
        .iter()
        .for_each(|disk| (disk.free, disk.total, disk.removable).hash(&mut hasher));
    snapshot.sustained_cpu.len().hash(&mut hasher);
    snapshot.sustained_cpu.iter().for_each(|sample| {
        (sample.pid, sample.avg_cpu.to_bits(), sample.seconds).hash(&mut hasher);
    });
    snapshot
        .top_mover
        .as_ref()
        .map(|mover| (mover.pid, mover.growth))
        .hash(&mut hasher);
    // The big input: a few rounded values per process, not every exact one.
    snapshot.processes.len().hash(&mut hasher);
    snapshot.processes.iter().for_each(|process| {
        process.pid.hash(&mut hasher);
        (process.memory / 1_048_576).hash(&mut hasher);
        (process.cpu as i64).hash(&mut hasher);
        (process.connections / 10).hash(&mut hasher);
        process.background.hash(&mut hasher);
        process.responding.hash(&mut hasher);
        (process
            .disk_read_per_sec
            .saturating_add(process.disk_write_per_sec)
            / 1_048_576)
            .hash(&mut hasher);
    });
    hasher.finish()
}

fn totals(networks: &Networks) -> HashMap<String, (u64, u64)> {
    let mut totals = HashMap::new();
    for (name, data) in networks.iter() {
        totals.insert(
            name.clone(),
            (data.total_received(), data.total_transmitted()),
        );
    }
    totals
}

fn app_label(app: &str) -> String {
    let stem = app.strip_suffix(".exe").unwrap_or(app);
    let mut chars = stem.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
        None => "Unknown app".to_string(),
    }
}

fn round1(value: f32) -> f32 {
    (value * 10.0).round() / 10.0
}

fn now_epoch() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A pass must stay inside a wide budget, so a busy CI runner cannot fail
    /// the build on a single slow tick. The real 15 ms target is the ignored
    /// benchmark below, which is run by hand on a quiet PC.
    #[test]
    fn a_single_pass_stays_inside_the_wide_budget() {
        let (median, _worst) = measure_passes(10);
        assert!(
            median < 150.0,
            "one pass took {median:.1} ms, over the 150 ms budget"
        );
    }

    /// The real target for 0.4.0: 15 ms per pass. Wall time depends on the PC
    /// and on what else is running, so this one is run by hand:
    /// `cargo test -- --ignored --nocapture`.
    #[test]
    #[ignore = "benchmark: measures wall time, so it is not part of the normal run"]
    fn a_single_pass_is_under_fifteen_milliseconds() {
        let (median, worst) = measure_passes(30);
        assert!(
            median < 15.0,
            "one pass took {median:.1} ms, over the 15 ms budget (worst {worst:.1} ms)"
        );
    }

    /// Collection passes in the worst case, so the list, the network and the
    /// disks are all read. Returns the median and the worst time in ms.
    fn measure_passes(passes: usize) -> (f64, f64) {
        let mut collector = Collector::new();
        let _ = collector.snapshot();
        let mut samples = Vec::with_capacity(passes);
        for _ in 0..passes {
            // Force the worst case: a pass that refreshes processes, network
            // and disks, not one that reuses a cached list.
            collector.last_process_refresh = None;
            collector.last_network_refresh = Some(Instant::now() - Duration::from_secs(2));
            collector.last_disk_refresh = Some(Instant::now() - Duration::from_secs(6));
            let start = Instant::now();
            let _ = collector.snapshot();
            samples.push(start.elapsed().as_secs_f64() * 1000.0);
        }
        samples.sort_by(|a, b| a.total_cmp(b));
        let median = samples[samples.len() / 2];
        let worst = samples[samples.len() - 1];
        println!("collection pass: median {median:.2} ms, worst {worst:.2} ms");
        (median, worst)
    }

    /// The fingerprint ignores a tick that changed nothing that a rule reads.
    #[test]
    fn the_fingerprint_ignores_small_ticks_and_sees_real_changes() {
        let mut collector = Collector::new();
        let first = collector.snapshot();
        let mut same = first.clone();
        // A change inside the same whole percent: a rule reads `as i64`, so
        // this must not look like a new answer. The CPU reading is a real one
        // now, so pin the fraction instead of adding a fixed amount.
        same.cpu.usage = first.cpu.usage.trunc() + 0.1;
        // Still the same whole minute, so the fingerprint cannot see it either.
        same.uptime_secs = first.uptime_secs - (first.uptime_secs % 60) + 5;
        assert_eq!(rules_fingerprint(&first), rules_fingerprint(&same));

        let mut changed = first.clone();
        changed.memory.used += 2 * 1024 * 1024 * 1024;
        assert_ne!(rules_fingerprint(&first), rules_fingerprint(&changed));
    }

    /// An unchanged PC must not rebuild the tips and the why answer.
    #[test]
    fn a_tick_that_changes_nothing_reuses_the_last_lists() {
        let mut collector = Collector::new();
        let first = collector.snapshot();
        let fingerprint = collector
            .last_fingerprint
            .expect("a pass sets a fingerprint");
        let second = collector.snapshot();
        if collector.last_fingerprint == Some(fingerprint) {
            assert_eq!(first.tips, second.tips);
            assert_eq!(first.why, second.why);
        } else {
            // The PC really changed between the two passes; the lists were
            // rebuilt, and that is the correct answer.
            assert_eq!(collector.last_fingerprint, Some(rules_fingerprint(&second)));
        }
    }

    /// Long runs must not keep old PIDs or per-process tracks around.
    #[test]
    fn collecting_a_thousand_times_stays_bounded() {
        let mut collector = Collector::new();
        for _ in 0..20 {
            let _ = collector.snapshot();
        }
        let base_processes = collector.processes.len().max(1);

        for _ in 0..1000 {
            let _ = collector.snapshot();
        }

        // Force real process refreshes too: the map must be replaced, not added to.
        for _ in 0..50 {
            collector.last_process_refresh = None;
            let _ = collector.snapshot();
        }

        assert!(
            collector.processes.len() <= base_processes * 2 + 128,
            "process list grew from {base_processes} to {}",
            collector.processes.len()
        );
        assert!(
            collector.tracks.len() <= collector.system.processes().len(),
            "CPU tracks outgrew the process table"
        );
        assert!(collector.sustained.len() <= collector.processes.len());
        assert!(collector.net_totals.len() <= collector.networks.len());
        assert!(
            collector.history.len() <= 61,
            "history grew to {} points",
            collector.history.len()
        );
        assert!(
            collector.mem_start.len() <= collector.processes.len(),
            "memory baselines outgrew the process table"
        );
        assert!(
            collector.memory_denied.len() <= collector.processes.len(),
            "denied PIDs outgrew the process table"
        );
    }
}
