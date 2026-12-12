import type {
  AppDetails,
  ServiceInfo,
  StartupApp,
  BatteryStatus,
  CpuStats,
  DiskIo,
  DiskInfo,
  FixInfo,
  HistoryPoint,
  MemoryStats,
  NetStats,
  PowerInfo,
  ProcInfo,
  Settings,
  Snapshot,
  StartupStats,
  Status,
  Tip,
  WhyAnswer,
} from "./types";

/**
 * Mock data for looking at the app in a plain browser.
 *
 * This module is only ever loaded in development, and only when the page is
 * opened with `?mock=1`. `api.ts` imports it with a dynamic `import()` inside a
 * branch that production builds delete, so none of it ships in the app.
 */

const MB = 1024 * 1024;
const GB = 1024 * MB;

const APPS: [string, string][] = [
  ["chrome.exe", "Chrome"],
  ["msedge.exe", "Edge"],
  ["code.exe", "Code"],
  ["explorer.exe", "Explorer"],
  ["teams.exe", "Teams"],
  ["spotify.exe", "Spotify"],
  ["discord.exe", "Discord"],
  ["steam.exe", "Steam"],
  ["notepad.exe", "Notepad"],
  ["word.exe", "Word"],
  ["excel.exe", "Excel"],
  ["obs64.exe", "OBS Studio"],
  ["vlc.exe", "VLC"],
  ["slack.exe", "Slack"],
  ["zoom.exe", "Zoom"],
  ["firefox.exe", "Firefox"],
  ["onedrive.exe", "OneDrive"],
  ["dropbox.exe", "Dropbox"],
  ["7zfm.exe", "7-Zip"],
  ["paint.exe", "Paint"],
];

const HELPERS: string[] = [
  "svchost.exe",
  "RuntimeBroker.exe",
  "dllhost.exe",
  "conhost.exe",
  "SearchIndexer.exe",
  "MsMpEng.exe",
  "TiWorker.exe",
  "ctfmon.exe",
  "taskhostw.exe",
  "sihost.exe",
  "spoolsv.exe",
  "audiodg.exe",
  "wudfhost.exe",
  "fontdrvhost.exe",
];

/** A small stable pseudo random generator, so screenshots look the same twice. */
function seeded(seed: number): () => number {
  let value = seed >>> 0;
  return () => {
    value = (value * 1664525 + 1013904223) >>> 0;
    return value / 4294967296;
  };
}

function label(app: string): string {
  const stem = app.replace(/\.exe$/i, "");
  return stem.charAt(0).toUpperCase() + stem.slice(1);
}

function processes(): ProcInfo[] {
  const random = seeded(20261212);
  const list: ProcInfo[] = [];
  let pid = 100;

  const push = (app: string, background: boolean, scale: number) => {
    pid += Math.floor(random() * 7) + 1;
    const cpu = Number((random() * 6 * scale).toFixed(1));
    const memory = Math.floor((60 + random() * 900) * scale * MB);
    list.push({
      pid,
      name: app,
      exe: `C:\\Program Files\\${label(app)}\\${app}`,
      app,
      group_key: `C:\\Program Files\\${label(app)}\\${app}`,
      app_label: label(app),
      cpu,
      memory,
      disk_read_total: Math.floor(random() * 900 * MB),
      disk_write_total: Math.floor(random() * 400 * MB),
      disk_read_per_sec: Math.floor(random() * 900_000 * scale),
      disk_write_per_sec: Math.floor(random() * 300_000 * scale),
      background,
      connections: background ? 0 : Math.floor(random() * 40),
      responding: background ? null : random() > 0.03,
    });
  };

  // A few apps stand out, so the list has something to say.
  push("msedge.exe", false, 1.6);
  push("chrome.exe", false, 1.2);
  push("code.exe", false, 1.1);
  push("explorer.exe", false, 0.6);
  list[0].cpu = 26.4;
  list[0].memory = 1.9 * GB;
  list[1].cpu = 12.8;
  list[1].memory = 1.2 * GB;

  for (let index = 0; index < 40; index += 1) {
    const pair = APPS[index % APPS.length];
    push(pair[0], false, 0.8);
  }
  for (let index = 0; index < 240; index += 1) {
    push(HELPERS[index % HELPERS.length], true, 0.35);
  }
  // One window that stopped answering, for the status column.
  push("paint.exe", false, 0.5);
  list[list.length - 1].responding = false;
  list[list.length - 1].memory = 720 * MB;

  return list.sort((a, b) => b.cpu - a.cpu || b.memory - a.memory);
}

function history(): HistoryPoint[] {
  const random = seeded(7);
  const points: HistoryPoint[] = [];
  const now = Math.floor(Date.now() / 1000);
  for (let index = 60; index >= 0; index -= 1) {
    points.push({
      at: now - index,
      cpu: Number((14 + random() * 26).toFixed(1)),
      memory: Math.floor((9.2 + random() * 1.4) * GB),
      disk: Math.floor(random() * 7 * MB),
      net: Math.floor(random() * 2.4 * MB),
    });
  }
  return points;
}

const TIPS: Tip[] = [
  {
    id: "diag_disk_busy_slow",
    severity: "critical",
    title: "C:\\ is almost fully busy but barely moving",
    why: "The drive is waiting, not working hard. That usually means a failing drive, a very slow drive, or many tiny reads and writes. It makes the whole PC feel frozen.",
    evidence: [
      "The fixed drives are busy 96% of the time while moving only 512 KB per second.",
      "Free space on C:\\: 212 GB.",
      "Drive: Samsung SSD 970",
    ],
    suggestion:
      "Check the drive for errors, and back up your files. If the drive is a hard disk, a solid-state drive will feel much faster.",
    action: { kind: "open_fixes" },
  },
  {
    id: "cpu_sustained",
    severity: "warning",
    title: "Edge is using a lot of the processor",
    why: "A program that stays busy in the background heats the PC, drains the battery and makes other apps feel slow.",
    evidence: [
      "Average 26% of the processor for 1 minute 15 seconds.",
      "Process: msedge.exe (PID 147).",
    ],
    suggestion: "End it if you do not need it, or let it finish its work.",
    action: { kind: "end_process", pid: 147, name: "msedge.exe" },
  },
  {
    id: "diag_not_responding",
    severity: "warning",
    title: "Paint is not responding",
    why: "The window has stopped answering Windows. It may be waiting for a disk read, a network answer, or it may have crashed.",
    evidence: [
      "Windows reports the window as not responding (PID 512).",
      "Memory in use by it: 720 MB.",
      "Processor use: 0.4%.",
    ],
    suggestion:
      "Wait a few seconds. If it stays stuck, end it; unsaved work in it will be lost.",
    action: { kind: "end_process", pid: 512, name: "paint.exe" },
  },
  {
    id: "startup_many",
    severity: "info",
    title: "Many apps start with Windows",
    why: "Every app that starts with Windows uses memory and processor time before you touch anything.",
    evidence: [
      "14 apps start with Windows.",
      "Examples: OneDrive, Steam, Discord, Teams.",
    ],
    suggestion:
      "Open Windows startup settings and turn off apps you do not need at login.",
    action: { kind: "open_startup" },
  },
];

const WHY: WhyAnswer = {
  headline: "Edge is using 26% of your processor, so other apps have to wait.",
  evidence: "The whole PC is at 41% of the processor.",
  missing: false,
};

const BATTERY: BatteryStatus = { on_battery: false, percent: 86 };

const MEMORY: MemoryStats = {
  used: 11.4 * GB,
  total: 16 * GB,
  available: 4.6 * GB,
  swap_used: 1.2 * GB,
  swap_total: 6 * GB,
  cached: 3.2 * GB,
  committed: 9.8 * GB,
  commit_limit: 24 * GB,
};

const CPU: CpuStats = {
  brand: "AMD Ryzen 7 5800X 8-Core Processor",
  usage: 41,
  per_core: [58, 31, 12, 44, 26, 61, 9, 33, 47, 22, 38, 14, 51, 29, 36, 18],
};

const DISKS: DiskInfo[] = [
  {
    name: "Samsung SSD 970",
    mount: "C:\\",
    total: 500 * GB,
    free: 212 * GB,
    removable: false,
  },
  {
    name: "Backup drive",
    mount: "D:\\",
    total: 2000 * GB,
    free: 940 * GB,
    removable: false,
  },
];

const DISK_IO: DiskIo = { read_per_sec: 3.4 * MB, write_per_sec: 1.1 * MB };
const NETWORK: NetStats = {
  down_per_sec: 2.1 * MB,
  up_per_sec: 340_000,
  total_down: 41.2 * GB,
  total_up: 3.4 * GB,
};

const STARTUP: StartupStats = {
  count: 14,
  names: ["OneDrive", "Steam", "Discord", "Teams", "Spotify"],
};

const POWER: PowerInfo = {
  active: "Balanced",
  scheme: "381b4222-f694-41f0-9685-ff5bb260df2e",
  is_high: false,
  is_balanced: true,
};

export const MOCK_SETTINGS: Settings = {
  theme: "system",
  refresh_ms: 1000,
  paused: false,
  muted_tips: [],
  only_apps: false,
  hide_windows: false,
  app_filter: null,
  group_by_app: false,
  update_check: true,
};

const FIXES: FixInfo[] = [
  {
    id: "clean_temp",
    title: "Clear temporary files",
    summary:
      "Windows and your apps leave temporary files behind. Deleting them frees space.",
    requires_admin: false,
    needs_admin: false,
  },
  {
    id: "power_plan",
    title: "Use the Balanced power plan",
    summary:
      "Balanced keeps the processor at a sane speed. High performance is only worth it on mains power.",
    requires_admin: true,
    needs_admin: false,
  },
  {
    id: "restart_explorer",
    title: "Restart Explorer",
    summary: "The taskbar and desktop restart. Open apps keep running.",
    requires_admin: false,
    needs_admin: false,
  },
];

export function mockSnapshot(): Snapshot {
  return {
    cpu: CPU,
    memory: MEMORY,
    disks: DISKS,
    disk_io: DISK_IO,
    network: NETWORK,
    uptime_secs: 4 * 86_400 + 7 * 3_600 + 12 * 60,
    processes: processes(),
    sustained_cpu: [
      { pid: 147, name: "msedge.exe", app_label: "Edge", avg_cpu: 26.4, seconds: 75 },
    ],
    startup: STARTUP,
    power: POWER,
    is_admin: false,
    os_name: "Windows 11 Pro",
    host_name: "BUNNY-PC",
    collected_at: Math.floor(Date.now() / 1000),
    tips: TIPS,
    history: history(),
    top_mover: { pid: 220, name: "teams.exe", app_label: "Teams", growth: 268 * MB },
    self_cost: { memory: 38 * MB, cpu: 0.4 },
    paused: false,
    why: WHY,
    disk_busy: 96,
    battery: BATTERY,
    temp_free: 18 * GB,
    smart_warning: null,
  };
}

export function mockStatus(): Status {
  return { is_admin: false, power: POWER, fixes: FIXES };
}

export function mockDetails(paths: string[]): Record<string, AppDetails> {
  const answers: Record<string, AppDetails> = {};
  for (const path of paths) {
    answers[path.toLowerCase()] = {
      publisher: path.includes("Program Files") ? "Microsoft Corporation" : null,
      icon: null,
    };
  }
  return answers;
}

const SERVICES: ServiceInfo[] = [
  {
    name: "Audiosrv",
    display_name: "Windows Audio",
    state: "running",
    start_type: "automatic",
    account: "NT AUTHORITY\\LocalService",
    can_stop: true,
    can_start: false,
  },
  {
    name: "Spooler",
    display_name: "Print Spooler",
    state: "running",
    start_type: "automatic",
    account: "LocalSystem",
    can_stop: true,
    can_start: false,
  },
  {
    name: "WSearch",
    display_name: "Windows Search",
    state: "running",
    start_type: "automatic_delayed",
    account: "LocalSystem",
    can_stop: true,
    can_start: false,
  },
  {
    name: "wuauserv",
    display_name: "Windows Update",
    state: "stopped",
    start_type: "manual",
    account: "LocalSystem",
    can_stop: false,
    can_start: true,
  },
  {
    name: "DiagTrack",
    display_name: "Connected User Experiences and Telemetry",
    state: "running",
    start_type: "automatic",
    account: "LocalSystem",
    can_stop: true,
    can_start: false,
  },
  {
    name: "BITS",
    display_name: "Background Intelligent Transfer Service",
    state: "running",
    start_type: "manual",
    account: "LocalSystem",
    can_stop: true,
    can_start: false,
  },
  {
    name: "SysMain",
    display_name: "SysMain",
    state: "running",
    start_type: "automatic",
    account: "LocalSystem",
    can_stop: true,
    can_start: false,
  },
  {
    name: "Themes",
    display_name: "Themes",
    state: "running",
    start_type: "automatic",
    account: "LocalSystem",
    can_stop: true,
    can_start: false,
  },
  {
    name: "Fax",
    display_name: "Fax",
    state: "stopped",
    start_type: "disabled",
    account: "LocalSystem",
    can_stop: false,
    can_start: false,
  },
  {
    name: "WinDefend",
    display_name: "Microsoft Defender Antivirus Service",
    state: "running",
    start_type: "automatic",
    account: "LocalSystem",
    can_stop: false,
    can_start: false,
  },
  {
    name: "LanmanWorkstation",
    display_name: "Workstation",
    state: "running",
    start_type: "automatic",
    account: "NT AUTHORITY\\NetworkService",
    can_stop: true,
    can_start: false,
  },
  {
    name: "TermService",
    display_name: "Remote Desktop Services",
    state: "stopped",
    start_type: "manual",
    account: "NT AUTHORITY\\NetworkService",
    can_stop: false,
    can_start: true,
  },
];

const STARTUP_APPS: StartupApp[] = [
  {
    name: "OneDrive",
    publisher: "Microsoft Corporation",
    source: "Run (this user)",
    enabled: true,
    impact: "medium",
    impact_measure:
      "Windows recorded 480 ms of delay at its last startup measurement (startup diagnostics log).",
    command: '"C:\\Users\\Bunny\\AppData\\Local\\Microsoft\\OneDrive\\OneDrive.exe" /background',
    can_toggle: true,
  },
  {
    name: "Steam",
    publisher: "Valve Corporation",
    source: "Run (this user)",
    enabled: true,
    impact: "high",
    impact_measure:
      "Windows recorded 1,240 ms of delay at its last startup measurement (startup diagnostics log).",
    command: '"C:\\Program Files (x86)\\Steam\\steam.exe" -silent',
    can_toggle: true,
  },
  {
    name: "Discord",
    publisher: "Discord Inc.",
    source: "Run (this user)",
    enabled: false,
    impact: "none",
    impact_measure: "Turned off, so it did not run at startup.",
    command: '"C:\\Users\\Bunny\\AppData\\Local\\Discord\\Update.exe" --processStart Discord.exe',
    can_toggle: true,
  },
  {
    name: "Teams",
    publisher: "Microsoft Corporation",
    source: "Run (this user)",
    enabled: true,
    impact: "notmeasured",
    impact_measure:
      "Windows has no startup measurement for this app yet. Restart the PC to measure it.",
    command: '"C:\\Users\\Bunny\\AppData\\Local\\Microsoft\\Teams\\Update.exe" --processStart Teams.exe',
    can_toggle: true,
  },
  {
    name: "SecurityHealth",
    publisher: "Microsoft Corporation",
    source: "Run (all users)",
    enabled: true,
    impact: "low",
    impact_measure:
      "Windows recorded 90 ms of delay at its last startup measurement (startup diagnostics log).",
    command: "%windir%\\system32\\SecurityHealthSystray.exe",
    can_toggle: true,
  },
  {
    name: "Spotify.lnk",
    publisher: "Spotify AB",
    source: "Startup folder (this user)",
    enabled: true,
    impact: "low",
    impact_measure:
      "Windows recorded 120 ms of delay at its last startup measurement (startup diagnostics log).",
    command: "C:\\Users\\Bunny\\AppData\\Roaming\\Microsoft\\Windows\\Start Menu\\Programs\\Startup\\Spotify.lnk",
    can_toggle: true,
  },
  {
    name: "LegacyHelper",
    publisher: null,
    source: "Run (all users)",
    enabled: null,
    impact: "notmeasured",
    impact_measure:
      "Windows keeps no startup approval record for this entry, so it is listed read-only.",
    command: "C:\\ProgramData\\LegacyHelper\\helper.exe",
    can_toggle: false,
  },
];

/** Answers a command with mock data, or null when the command is real. */
export function mockCommand(command: string, args?: Record<string, unknown>): unknown {
  switch (command) {
    case "get_snapshot":
      return mockSnapshot();
    case "get_settings":
      return MOCK_SETTINGS;
    case "save_settings":
      return args?.settings ?? MOCK_SETTINGS;
    case "get_status":
      return mockStatus();
    case "get_app_details":
      return mockDetails((args?.paths as string[]) ?? []);
    case "get_process_details": {
      const pid = Number(args?.pid ?? 0);
      const row = processes().find((process) => process.pid === pid);
      return {
        pid,
        name: row?.name ?? "unknown.exe",
        command_line: row
          ? `"${row.exe}" --background --profile default`
          : null,
        user: row ? (row.background ? "NT AUTHORITY\\SYSTEM" : "BUNNY-PC\\Bunny") : null,
        parent_pid: row ? Math.max(4, row.pid - 12) : null,
        parent_name: row ? "explorer.exe" : null,
        started_at: Math.floor(Date.now() / 1000) - 5_400,
        cpu_time_secs: row ? Math.round(row.cpu * 13) + 42 : null,
        working_set: row?.memory ?? null,
        private_bytes: row ? Math.round(row.memory * 0.82) : null,
      };
    }
    case "get_users": {
      // Two accounts, with the same whole-PC totals the summary strip shows.
      const rows = processes();
      const foreground = rows.filter((row) => !row.background);
      const background = rows.filter((row) => row.background);
      const split = (share: number, cpu: number) => Math.round(cpu * share * 10) / 10;
      return [
        {
          account: "NT AUTHORITY\\SYSTEM",
          processes: background.length,
          cpu: split(0.68, CPU.usage),
          memory: Math.round(MEMORY.used * 0.69),
        },
        {
          account: "BUNNY-PC\\Bunny",
          processes: foreground.length,
          cpu: split(0.32, CPU.usage),
          memory: Math.round(MEMORY.used * 0.31),
        },
      ].sort((a, b) => b.memory - a.memory);
    }
    case "get_services":
      return SERVICES;
    case "service_control": {
      const name = String(args?.name ?? "");
      const action = String(args?.action ?? "");
      return `${name} ${action === "start" ? "is starting" : "stopped"}. (Mock data.)`;
    }
    case "get_startup_apps":
      return STARTUP_APPS;
    case "set_startup": {
      const name = String(args?.name ?? "");
      return args?.enabled
        ? `${name} will start with Windows again. (Mock data.)`
        : `${name} will not start with Windows. It stays installed. (Mock data.)`;
    }
    case "check_update":
      return null;
    case "get_diagnostics":
      return "Quadton Doctor diagnostics (mock data).\nNo live readings in the browser.";
    case "scan_temp":
      return {
        folders: [
          { path: "C:\\Users\\Bunny\\AppData\\Local\\Temp", files: 412, bytes: 1.4 * GB },
        ],
        file_count: 412,
        bytes: 1.4 * GB,
        sample_paths: ["C:\\Users\\Bunny\\AppData\\Local\\Temp\\chrome_installer.log"],
      };
    case "clean_temp":
      return { bytes_freed: 1.4 * GB, deleted: 412, skipped: 3 };
    case "describe_fix":
      return { line: "Measured: memory in use fell by 620 MB.", measured: true };
    case "end_process":
      return "Ended 1 process.";
    case "end_app":
      return { ended: 4, total: 4, failures: [] };
    case "set_power_plan":
      return POWER;
    case "restart_explorer":
      return "Explorer restarted.";
    case "open_startup_settings":
      return "Windows startup settings is opening.";
    case "relaunch_as_admin":
      return "A new administrator window is opening.";
    case "set_paused":
    case "copy_summary":
    case "open_release":
      return null;
    default:
      return null;
  }
}
