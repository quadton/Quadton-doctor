import { Fragment, memo, useCallback, useEffect, useMemo, useRef, useState } from "react";

import * as api from "../api";
import { bytes, decimal, errorText, rate } from "../format";
import type { AppDetails, ProcInfo, ProcessDetails, Settings, Snapshot } from "../types";

type SortKey = "name" | "cpu" | "memory" | "disk" | "network" | "status";
type Direction = "asc" | "desc";
type Tab = "apps" | "background" | "all";

interface Props {
  snapshot: Snapshot;
  settings: Settings;
  focusSignal: number;
  onSettingsChange: (patch: Partial<Settings>) => void;
  onEndProcess: (pid: number, name: string, appLabel: string) => void;
  onEndApp: (app: string, label: string, names: string[]) => void;
  onNotice: (text: string, ok: boolean) => void;
}

interface Group {
  key: string;
  label: string;
  exe: string | null;
  count: number;
  cpu: number;
  /** The sum of the app's processes. Each value is a private working set. */
  memory: number;
  /** The largest process on its own, so a sum never hides the main app. */
  mainBytes: number;
  mainName: string;
  disk: number;
  network: number;
  names: string[];
  processes: ProcInfo[];
}

const ROW_HEIGHT = 44;
const OVERSCAN = 8;

const WINDOWS_PROCESSES = new Set([
  "system",
  "registry",
  "memory compression",
  "smss.exe",
  "csrss.exe",
  "wininit.exe",
  "services.exe",
  "lsass.exe",
  "winlogon.exe",
  "svchost.exe",
  "fontdrvhost.exe",
  "dwm.exe",
  "ctfmon.exe",
  "sihost.exe",
  "taskhostw.exe",
  "runtimebroker.exe",
  "searchindexer.exe",
  "spoolsv.exe",
  "audiodg.exe",
  "conhost.exe",
  "dllhost.exe",
  "msmpeng.exe",
  "securityhealthservice.exe",
  "wudfhost.exe",
  "lsaiso.exe",
]);

/** Icons and publishers are read once per exe and kept for the session. */
const DETAIL_CACHE = new Map<string, AppDetails>();

function cpuText(value: number): string {
  return value >= 10 ? `${Math.round(value)}%` : `${decimal(value)}%`;
}

function keyOf(process: ProcInfo): string {
  return process.group_key || process.app;
}

function statusOf(process: ProcInfo): { label: string; tone: string } {
  if (process.responding === false) {
    return { label: "Not responding", tone: "hung" };
  }
  if (process.background) {
    return { label: "Background", tone: "" };
  }
  return { label: "Running", tone: "good" };
}

function summary(process: ProcInfo): string {
  return [
    `${process.name} (${process.app_label})`,
    `PID: ${process.pid}`,
    `CPU: ${cpuText(process.cpu)}`,
    `Memory: ${bytes(process.memory)}`,
  ].join("\n");
}

export default function Processes({
  snapshot,
  settings,
  focusSignal,
  onSettingsChange,
  onEndProcess,
  onEndApp,
  onNotice,
}: Props) {
  const [tab, setTab] = useState<Tab>("apps");
  const [query, setQuery] = useState("");
  const [sortKey, setSortKey] = useState<SortKey>("cpu");
  const [direction, setDirection] = useState<Direction>("desc");
  const [selected, setSelected] = useState<number | null>(null);
  const [openGroups, setOpenGroups] = useState<string[]>([]);
  const [menu, setMenu] = useState<{ x: number; y: number; process: ProcInfo } | null>(
    null,
  );
  const [details, setDetails] = useState<Record<string, AppDetails>>(() =>
    Object.fromEntries(DETAIL_CACHE.entries()),
  );
  const [info, setInfo] = useState<ProcessDetails | null>(null);
  const [scrollTop, setScrollTop] = useState(0);
  const [viewport, setViewport] = useState(520);
  const searchRef = useRef<HTMLInputElement>(null);
  const scrollRef = useRef<HTMLDivElement>(null);

  const search = query.trim().toLowerCase();
  const grouped = settings.group_by_app;

  useEffect(() => {
    if (focusSignal > 0) {
      searchRef.current?.focus();
      searchRef.current?.select();
    }
  }, [focusSignal]);

  useEffect(() => {
    if (!menu) {
      return;
    }
    const close = () => setMenu(null);
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        setMenu(null);
      }
    };
    window.addEventListener("click", close);
    window.addEventListener("keydown", onKey);
    return () => {
      window.removeEventListener("click", close);
      window.removeEventListener("keydown", onKey);
    };
  }, [menu]);

  // Keep the viewport size in step with the window.
  useEffect(() => {
    const element = scrollRef.current;
    if (!element) {
      return;
    }
    const measure = () => setViewport(element.clientHeight || 520);
    measure();
    const observer = new ResizeObserver(measure);
    observer.observe(element);
    return () => observer.disconnect();
  }, []);

  const counts = useMemo(() => {
    let apps = 0;
    let background = 0;
    for (const process of snapshot.processes) {
      if (process.background) {
        background += 1;
      } else {
        apps += 1;
      }
    }
    return { apps, background, all: snapshot.processes.length };
  }, [snapshot.processes]);

  const rows = useMemo(() => {
    const filtered = snapshot.processes.filter((process) => {
      if (tab === "apps" && process.background) {
        return false;
      }
      if (tab === "background" && !process.background) {
        return false;
      }
      if (settings.hide_windows && WINDOWS_PROCESSES.has(process.name.toLowerCase())) {
        return false;
      }
      if (settings.app_filter && process.app !== settings.app_filter) {
        return false;
      }
      if (search.length === 0) {
        return true;
      }
      return (
        process.name.toLowerCase().includes(search) ||
        process.app_label.toLowerCase().includes(search) ||
        String(process.pid) === search
      );
    });
    const sign = direction === "asc" ? 1 : -1;
    return filtered.sort((a, b) => {
      const order =
        sortKey === "name"
          ? a.app_label.localeCompare(b.app_label) || a.pid - b.pid
          : sortKey === "cpu"
            ? a.cpu - b.cpu
            : sortKey === "memory"
              ? a.memory - b.memory
              : sortKey === "network"
                ? a.connections - b.connections
                : sortKey === "status"
                  ? Number(a.responding === false) - Number(b.responding === false)
                  : a.disk_read_per_sec +
                    a.disk_write_per_sec -
                    (b.disk_read_per_sec + b.disk_write_per_sec);
      return order * sign;
    });
  }, [snapshot.processes, tab, search, sortKey, direction, settings]);

  const groups = useMemo(() => {
    const map = new Map<string, Group>();
    for (const process of rows) {
      const key = keyOf(process);
      const group = map.get(key) ?? {
        key,
        label: process.app_label,
        exe: process.exe,
        count: 0,
        cpu: 0,
        memory: 0,
        mainBytes: 0,
        mainName: process.name,
        disk: 0,
        network: 0,
        names: [],
        processes: [],
      };
      group.count += 1;
      group.cpu += process.cpu;
      group.memory += process.memory;
      if (process.memory > group.mainBytes) {
        group.mainBytes = process.memory;
        group.mainName = process.name;
      }
      group.disk += process.disk_read_per_sec + process.disk_write_per_sec;
      group.network += process.connections;
      group.names.push(process.name);
      group.processes.push(process);
      map.set(key, group);
    }
    const sign = direction === "asc" ? 1 : -1;
    return [...map.values()].sort((a, b) => {
      const order =
        sortKey === "name"
          ? a.label.localeCompare(b.label)
          : sortKey === "cpu"
            ? a.cpu - b.cpu
            : sortKey === "memory"
              ? a.memory - b.memory
              : sortKey === "network"
                ? a.network - b.network
                : a.disk - b.disk;
      return order * sign || b.memory - a.memory;
    });
  }, [rows, sortKey, direction]);

  // Icons for the paths on screen: one call per new set of paths.
  const exeKey = useMemo(() => {
    const seen = new Set<string>();
    const paths: string[] = [];
    for (const process of rows) {
      if (!process.exe) {
        continue;
      }
      const key = process.exe.toLowerCase();
      if (seen.has(key) || DETAIL_CACHE.has(key)) {
        continue;
      }
      seen.add(key);
      paths.push(process.exe);
      if (paths.length >= 80) {
        break;
      }
    }
    return paths.join("|");
  }, [rows]);

  useEffect(() => {
    const paths = exeKey.length > 0 ? exeKey.split("|") : [];
    if (paths.length === 0) {
      return;
    }
    let cancelled = false;
    api
      .getAppDetails(paths)
      .then((map) => {
        if (cancelled) {
          return;
        }
        const next: Record<string, AppDetails> = {};
        for (const [key, value] of Object.entries(map)) {
          DETAIL_CACHE.set(key, value);
          next[key] = value;
        }
        setDetails((previous) => ({ ...previous, ...next }));
      })
      .catch(() => {
        // A failed read only means a placeholder icon. Never an error row.
      });
    return () => {
      cancelled = true;
    };
  }, [exeKey]);

  useEffect(() => {
    if (selected !== null && !snapshot.processes.some((process) => process.pid === selected)) {
      setSelected(null);
    }
  }, [snapshot.processes, selected]);

  // The details panel reads the deeper fields once per pick. The list keeps
  // running while it loads, so nothing jumps.
  useEffect(() => {
    if (selected === null) {
      setInfo(null);
      return;
    }
    let cancelled = false;
    setInfo(null);
    api
      .getProcessDetails(selected)
      .then((next) => {
        if (!cancelled) {
          setInfo(next);
        }
      })
      .catch(() => {
        // A protected process refuses: the drawer says not available.
      });
    return () => {
      cancelled = true;
    };
  }, [selected]);

  const infoFor = useCallback(
    (process: ProcInfo) =>
      process.exe ? details[process.exe.toLowerCase()] : undefined,
    [details],
  );

  const sort = (key: SortKey) => {
    if (key === sortKey) {
      setDirection(direction === "desc" ? "asc" : "desc");
    } else {
      setSortKey(key);
      setDirection(key === "name" ? "asc" : "desc");
    }
  };

  const selectRow = useCallback((pid: number) => setSelected(pid), []);
  const openMenu = useCallback(
    (x: number, y: number, process: ProcInfo) => setMenu({ x, y, process }),
    [],
  );

  const copy = async (process: ProcInfo) => {
    setMenu(null);
    try {
      await api.copySummary(summary(process));
      onNotice(`Copied the summary for ${process.name}.`, true);
    } catch (error) {
      onNotice(errorText(error), false);
    }
  };

  const selectedProcess =
    selected === null
      ? null
      : snapshot.processes.find((process) => process.pid === selected) ?? null;

  // Virtual window: only the rows near the viewport exist in the page.
  const total = rows.length;
  const start = Math.max(0, Math.floor(scrollTop / ROW_HEIGHT) - OVERSCAN);
  const visible = Math.ceil(viewport / ROW_HEIGHT) + OVERSCAN * 2;
  const end = Math.min(total, start + visible);
  const windowed = grouped ? [] : rows.slice(start, end);

  const header = (label: string, key: SortKey) => (
    <button
      type="button"
      className={`${sortKey === key ? "active" : ""} ${key === "name" ? "" : "num"}`}
      onClick={() => sort(key)}
    >
      {label}
      {sortKey === key && <span aria-hidden="true">{direction === "asc" ? "↑" : "↓"}</span>}
    </button>
  );

  return (
    <>
      <div className="proc-toolbar">
        <div className="segmented" role="tablist" aria-label="Which processes">
          <button
            type="button"
            role="tab"
            aria-selected={tab === "apps"}
            className={tab === "apps" ? "active" : ""}
            onClick={() => setTab("apps")}
          >
            Apps · {counts.apps}
          </button>
          <button
            type="button"
            role="tab"
            aria-selected={tab === "background"}
            className={tab === "background" ? "active" : ""}
            onClick={() => setTab("background")}
          >
            Background · {counts.background}
          </button>
          <button
            type="button"
            role="tab"
            aria-selected={tab === "all"}
            className={tab === "all" ? "active" : ""}
            onClick={() => setTab("all")}
          >
            All · {counts.all}
          </button>
        </div>
        <input
          ref={searchRef}
          className="search"
          type="search"
          value={query}
          placeholder="Search by app name or PID (Ctrl+F)"
          onChange={(event) => setQuery(event.target.value)}
          aria-label="Search processes"
        />
        <label className="toggle">
          <input
            type="checkbox"
            checked={grouped}
            onChange={(event) => onSettingsChange({ group_by_app: event.target.checked })}
          />
          Group by app
        </label>
        <label className="toggle">
          <input
            type="checkbox"
            checked={settings.hide_windows}
            onChange={(event) => onSettingsChange({ hide_windows: event.target.checked })}
          />
          Hide Windows
        </label>
      </div>

      <div className="proc-split">
        <div className="list-pane">
          <p className="card-note" style={{ margin: "0 0 6px" }}>
            Memory is the private working set, the same number Task Manager shows for a
            process. A row with several processes adds its helper processes and shows the
            main process on its own.
          </p>
          <div className="head-row" role="row">
            {header("Process", "name")}
            {header("CPU", "cpu")}
            {header("Memory", "memory")}
            {header("Disk", "disk")}
            {header("Network", "network")}
            {header("Status", "status")}
          </div>

          <div
            className="list-scroll"
            ref={scrollRef}
            onScroll={(event) => setScrollTop(event.currentTarget.scrollTop)}
          >
            {grouped ? (
              <div style={{ padding: "6px 0 12px" }}>
                {groups.map((group) => {
                  const open = openGroups.includes(group.key);
                  const groupInfo = group.exe ? details[group.exe.toLowerCase()] : undefined;
                  return (
                    <Fragment key={group.key}>
                      <div
                        className="body-row"
                        style={{ position: "static", height: 52, cursor: "pointer" }}
                        onClick={() =>
                          setOpenGroups((previous) =>
                            previous.includes(group.key)
                              ? previous.filter((entry) => entry !== group.key)
                              : [...previous, group.key],
                          )
                        }
                      >
                        <div className="proc-name-cell">
                          <span aria-hidden="true">{open ? "▾" : "▸"}</span>
                          <AppIcon details={groupInfo} />
                          <span className="names">
                            <b>
                              {group.label} · {group.count}{" "}
                              {group.count === 1 ? "process" : "processes"}
                              {group.count > 1 ? ", includes helper processes" : ""}
                            </b>
                            <span>{group.exe ?? group.key}</span>
                          </span>
                        </div>
                        <span className="num">{cpuText(group.cpu)}</span>
                        <span className="num">
                          {bytes(group.memory)}
                          {group.count > 1 && (
                            <span className="muted small">
                              {" "}
                              ({bytes(group.mainBytes)} main)
                            </span>
                          )}
                        </span>
                        <span className="num">{rate(group.disk)}</span>
                        <span className="num">{group.network || "—"}</span>
                        <span className="num">
                          <button
                            type="button"
                            className="button danger small"
                            onClick={(event) => {
                              event.stopPropagation();
                              onEndApp(group.key, group.label, group.names);
                            }}
                          >
                            End app
                          </button>
                        </span>
                      </div>
                      {open &&
                        group.processes.map((process) => (
                          <div
                            className="body-row"
                            key={`${group.key}-${process.pid}`}
                            style={{ position: "static", height: 40, paddingLeft: 46 }}
                            onClick={() => setSelected(process.pid)}
                          >
                            <div className="proc-name-cell">
                              <span className="names">
                                <b>{process.name}</b>
                                <span>
                                  PID {process.pid}
                                  {process.background ? " · background" : ""}
                                </span>
                              </span>
                            </div>
                            <span className="num">{cpuText(process.cpu)}</span>
                            <span className="num">{bytes(process.memory)}</span>
                            <span className="num">
                              {rate(process.disk_read_per_sec + process.disk_write_per_sec)}
                            </span>
                            <span className="num">{process.connections || "—"}</span>
                            <span className="num">
                              <StatusPill process={process} />
                            </span>
                          </div>
                        ))}
                    </Fragment>
                  );
                })}
              </div>
            ) : (
              <div className="list-spacer" style={{ height: total * ROW_HEIGHT }}>
                {windowed.map((process, index) => (
                  <Row
                    key={process.pid}
                    process={process}
                    details={infoFor(process)}
                    selected={process.pid === selected}
                    top={(start + index) * ROW_HEIGHT}
                    onSelect={selectRow}
                    onMenu={openMenu}
                  />
                ))}
              </div>
            )}
            {rows.length === 0 && (
              <p className="empty-state">No process matches the search and filters.</p>
            )}
          </div>
        </div>

        {selectedProcess && (
          <aside className="drawer" aria-label="App details">
            <div className="drawer-head">
              <div>
                <h2>{selectedProcess.app_label}</h2>
                <p className="sub">{selectedProcess.exe ?? "Path not available"}</p>
              </div>
              <button type="button" className="link" onClick={() => setSelected(null)}>
                Close
              </button>
            </div>
            <dl className="facts-list">
              <dt>Process</dt>
              <dd>{selectedProcess.name}</dd>
              <dt>Publisher</dt>
              <dd>{detailText(infoFor(selectedProcess)?.publisher)}</dd>
              <dt>PID</dt>
              <dd>{selectedProcess.pid}</dd>
              <dt>Status</dt>
              <dd>{statusOf(selectedProcess).label}</dd>
              <dt>User</dt>
              <dd>{textOr(info?.user)}</dd>
              <dt>CPU now</dt>
              <dd>{cpuText(selectedProcess.cpu)}</dd>
              <dt>CPU time</dt>
              <dd>{info?.cpu_time_secs == null ? NOT_AVAILABLE : cpuTime(info.cpu_time_secs)}</dd>
              <dt>Memory (private working set)</dt>
              <dd>{bytes(selectedProcess.memory)}</dd>
              <dt>Working set (all pages, shared ones included)</dt>
              <dd>{info?.working_set == null ? NOT_AVAILABLE : bytes(info.working_set)}</dd>
              <dt>Commit size</dt>
              <dd>{info?.private_bytes == null ? NOT_AVAILABLE : bytes(info.private_bytes)}</dd>
              <dt>Started</dt>
              <dd>{info?.started_at == null ? NOT_AVAILABLE : startedText(info.started_at)}</dd>
              <dt>Parent</dt>
              <dd>{parentText(info)}</dd>
              <dt>Disk read</dt>
              <dd>{rate(selectedProcess.disk_read_per_sec)}</dd>
              <dt>Disk write</dt>
              <dd>{rate(selectedProcess.disk_write_per_sec)}</dd>
              <dt>Connections</dt>
              <dd>{selectedProcess.connections}</dd>
              <dt>Window</dt>
              <dd>{selectedProcess.background ? "No, it runs in the background" : "Yes"}</dd>
            </dl>
            <div className="command-line">
              <span className="field-label">Command line</span>
              <p>{textOr(info?.command_line)}</p>
            </div>
            <div className="drawer-actions">
              <button
                type="button"
                className="button danger small"
                onClick={() =>
                  onEndProcess(
                    selectedProcess.pid,
                    selectedProcess.name,
                    selectedProcess.app_label,
                  )
                }
              >
                End task
              </button>
              <button
                type="button"
                className="button ghost small"
                onClick={() =>
                  onEndApp(
                    selectedProcess.app,
                    selectedProcess.app_label,
                    snapshot.processes
                      .filter((process) => process.app === selectedProcess.app)
                      .map((process) => process.name),
                  )
                }
              >
                End all of {selectedProcess.app_label}
              </button>
              <button
                type="button"
                className="button ghost small"
                onClick={() => void copy(selectedProcess)}
              >
                Copy summary
              </button>
            </div>
            <p className="drawer-note">
              The publisher comes from the file's own version information. Windows hides
              some fields for protected processes, such as system services and antivirus.
              A hidden field says not available on this PC; it is never shown as a zero.
            </p>
          </aside>
        )}
      </div>

      {menu && (
        <div
          className="context-menu"
          style={{ left: menu.x, top: menu.y }}
          role="menu"
          onClick={(event) => event.stopPropagation()}
        >
          <button type="button" role="menuitem" onClick={() => void copy(menu.process)}>
            Copy summary
          </button>
        </div>
      )}
    </>
  );
}

const NOT_AVAILABLE = "Not available on this PC";

function textOr(value: string | null | undefined): string {
  return value && value.trim().length > 0 ? value : NOT_AVAILABLE;
}

/** Total processor time in plain words: "3 min 4 s", "2 h 5 min". */
function cpuTime(seconds: number): string {
  if (seconds < 60) {
    return `${seconds} s`;
  }
  const minutes = Math.floor(seconds / 60);
  if (minutes < 60) {
    const rest = seconds % 60;
    return rest === 0 ? `${minutes} min` : `${minutes} min ${rest} s`;
  }
  const hours = Math.floor(minutes / 60);
  const rest = minutes % 60;
  return rest === 0 ? `${hours} h` : `${hours} h ${rest} min`;
}

/** The start time, in the PC's own date and time format. */
function startedText(secondsSinceEpoch: number): string {
  const date = new Date(secondsSinceEpoch * 1000);
  if (Number.isNaN(date.getTime())) {
    return NOT_AVAILABLE;
  }
  return date.toLocaleString();
}

/** The parent process: name and PID when Windows gave them, never guessed. */
function parentText(details: ProcessDetails | null): string {
  if (!details) {
    return "Reading…";
  }
  if (details.parent_name && details.parent_pid) {
    return `${details.parent_name} (PID ${details.parent_pid})`;
  }
  if (details.parent_pid) {
    return `PID ${details.parent_pid}`;
  }
  return NOT_AVAILABLE;
}

function detailText(value: string | null | undefined): string {
  return value && value.trim().length > 0 ? value : "Not available";
}

function AppIcon({ details }: { details?: AppDetails }) {
  if (details?.icon) {
    return <img className="app-icon" src={details.icon} alt="" />;
  }
  return <span className="app-icon placeholder" aria-hidden="true" />;
}

function StatusPill({ process }: { process: ProcInfo }) {
  const status = statusOf(process);
  return <span className={`state ${status.tone}`}>{status.label}</span>;
}

interface RowProps {
  process: ProcInfo;
  details?: AppDetails;
  selected: boolean;
  top: number;
  onSelect: (pid: number) => void;
  onMenu: (x: number, y: number, process: ProcInfo) => void;
}

function sameRow(a: RowProps, b: RowProps): boolean {
  const left = a.process;
  const right = b.process;
  return (
    a.selected === b.selected &&
    a.top === b.top &&
    a.details === b.details &&
    a.onSelect === b.onSelect &&
    a.onMenu === b.onMenu &&
    left.pid === right.pid &&
    left.name === right.name &&
    left.app_label === right.app_label &&
    left.cpu === right.cpu &&
    left.memory === right.memory &&
    left.background === right.background &&
    left.responding === right.responding &&
    left.connections === right.connections &&
    left.disk_read_per_sec === right.disk_read_per_sec &&
    left.disk_write_per_sec === right.disk_write_per_sec
  );
}

const Row = memo(function Row({
  process,
  details,
  selected,
  top,
  onSelect,
  onMenu,
}: RowProps) {
  return (
    <div
      className={`body-row${selected ? " selected" : ""}`}
      style={{ top }}
      role="row"
      onContextMenu={(event) => {
        event.preventDefault();
        onMenu(event.clientX, event.clientY, process);
      }}
      onClick={() => onSelect(process.pid)}
    >
      <div className="proc-name-cell">
        <AppIcon details={details} />
        <span className="names">
          <b>{process.name}</b>
          <span>{process.app_label}</span>
        </span>
      </div>
      <span className="num">{cpuText(process.cpu)}</span>
      <span className="num">{bytes(process.memory)}</span>
      <span className="num">
        {rate(process.disk_read_per_sec + process.disk_write_per_sec)}
      </span>
      <span className="num">{process.connections || "—"}</span>
      <span className="num">
        <StatusPill process={process} />
      </span>
    </div>
  );
}, sameRow);
