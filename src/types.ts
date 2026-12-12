export type Severity = "info" | "warning" | "critical";

export type TipAction =
  | { kind: "end_process"; pid: number; name: string }
  | { kind: "end_app"; app: string; label: string }
  | { kind: "open_startup" }
  | { kind: "open_fixes" }
  | { kind: "restart_explorer" }
  | { kind: "none" };

export interface CpuStats {
  brand: string;
  usage: number;
  per_core: number[];
}

export interface MemoryStats {
  used: number;
  total: number;
  available: number;
  swap_used: number;
  swap_total: number;
  /** Standby and cache pages, as Task Manager's "Cached". */
  cached: number | null;
  /** Committed memory, page file included. */
  committed: number | null;
  commit_limit: number | null;
}

export interface DiskInfo {
  name: string;
  mount: string;
  total: number;
  free: number;
  removable: boolean;
}

export interface DiskIo {
  read_per_sec: number;
  write_per_sec: number;
}

export interface NetStats {
  down_per_sec: number;
  up_per_sec: number;
  total_down: number;
  total_up: number;
}

export interface StartupStats {
  count: number | null;
  names: string[];
}

export interface PowerInfo {
  active: string | null;
  scheme: string | null;
  is_high: boolean;
  is_balanced: boolean;
}

export interface ProcInfo {
  pid: number;
  name: string;
  exe: string | null;
  app: string;
  group_key: string;
  app_label: string;
  cpu: number;
  memory: number;
  disk_read_total: number;
  disk_write_total: number;
  disk_read_per_sec: number;
  disk_write_per_sec: number;
  background: boolean;
  connections: number;
  /** false when Windows calls the window hung; null when it has no window. */
  responding: boolean | null;
}

export interface SustainedCpu {
  pid: number;
  name: string;
  app_label: string;
  avg_cpu: number;
  seconds: number;
}

export interface Tip {
  id: string;
  severity: Severity;
  title: string;
  why: string;
  evidence: string[];
  suggestion: string;
  action: TipAction;
}

export interface HistoryPoint {
  at: number;
  cpu: number;
  memory: number;
  disk: number;
  net: number;
}

export interface Mover {
  pid: number;
  name: string;
  app_label: string;
  growth: number;
}

export interface SelfCost {
  memory: number;
  cpu: number;
}

export type Theme = "system" | "light" | "dark";

export interface Settings {
  theme: Theme;
  refresh_ms: number;
  paused: boolean;
  muted_tips: string[];
  only_apps: boolean;
  hide_windows: boolean;
  app_filter: string | null;
  group_by_app: boolean;
  update_check: boolean;
}

export interface WhyAnswer {
  headline: string;
  evidence: string | null;
  missing: boolean;
}

export interface UpdateInfo {
  version: string;
  url: string;
}

export interface AppDetails {
  publisher: string | null;
  icon: string | null;
}

export interface FixReport {
  line: string;
  measured: boolean;
}

export interface Snapshot {
  cpu: CpuStats;
  memory: MemoryStats;
  disks: DiskInfo[];
  disk_io: DiskIo;
  network: NetStats;
  uptime_secs: number;
  processes: ProcInfo[];
  sustained_cpu: SustainedCpu[];
  startup: StartupStats;
  power: PowerInfo;
  is_admin: boolean;
  os_name: string;
  host_name: string;
  collected_at: number;
  tips: Tip[];
  history: HistoryPoint[];
  top_mover: Mover | null;
  self_cost: SelfCost;
  paused: boolean;
  why: WhyAnswer;
  /** Busy time of the fixed drives, as a percent. null when not reported. */
  disk_busy: number | null;
  battery: BatteryStatus | null;
  temp_free: number | null;
  smart_warning: string | null;
}

export interface BatteryStatus {
  on_battery: boolean;
  percent: number | null;
}

export interface FixInfo {
  id: string;
  title: string;
  summary: string;
  requires_admin: boolean;
  needs_admin: boolean;
}

export interface Status {
  is_admin: boolean;
  power: PowerInfo;
  fixes: FixInfo[];
}

export interface TempFolder {
  path: string;
  files: number;
  bytes: number;
}

export interface TempScan {
  folders: TempFolder[];
  file_count: number;
  bytes: number;
  sample_paths: string[];
}

export interface TempCleanResult {
  bytes_freed: number;
  deleted: number;
  skipped: number;
}

export interface GroupEnd {
  ended: number;
  total: number;
  failures: string[];
}

/** What a fix reports back: a sentence, plus the bytes it freed if any. */
export interface RunResult {
  text: string;
  freed?: number;
}

export interface ConfirmRequest {
  title: string;
  body: string;
  detail?: string[];
  confirmLabel: string;
  danger?: boolean;
  run: () => Promise<RunResult>;
}

export interface AdminRequest {
  title: string;
  reason: string;
}

/** Everything the details panel shows for one process. */
export interface ProcessDetails {
  pid: number;
  name: string;
  command_line: string | null;
  user: string | null;
  parent_pid: number | null;
  parent_name: string | null;
  started_at: number | null;
  /** Total processor time since it started, in seconds. Not a percent. */
  cpu_time_secs: number | null;
  working_set: number | null;
  private_bytes: number | null;
}

/** One account's share of the running processes. */
export interface UserGroup {
  account: string | null;
  processes: number;
  cpu: number;
  memory: number;
}

export type ServiceState =
  | "running"
  | "stopped"
  | "paused"
  | "starting"
  | "stopping"
  | "unknown";

export type StartType =
  | "automatic"
  | "automatic_delayed"
  | "manual"
  | "disabled"
  | "unknown";

export interface ServiceInfo {
  name: string;
  display_name: string;
  state: ServiceState;
  start_type: StartType;
  account: string | null;
  can_stop: boolean;
  can_start: boolean;
}

/** The startup impact rating Windows shows in Task Manager. */
export type StartupImpact = "none" | "low" | "medium" | "high" | "notmeasured";

export interface StartupApp {
  name: string;
  publisher: string | null;
  source: string;
  /** null when Windows keeps no approval record for this entry. */
  enabled: boolean | null;
  impact: StartupImpact;
  impact_measure: string | null;
  command: string | null;
  can_toggle: boolean;
}
