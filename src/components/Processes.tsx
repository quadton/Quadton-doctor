import { Fragment, memo, useCallback, useEffect, useMemo, useRef, useState } from "react";

import * as api from "../api";
import { bytes, decimal, errorText, rate } from "../format";
import type { AppDetails, ProcInfo, Settings, Snapshot } from "../types";

type SortKey = "cpu" | "memory" | "name" | "disk";
type Direction = "asc" | "desc";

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
  memory: number;
  disk: number;
  names: string[];
  processes: ProcInfo[];
}

interface Menu {
  x: number;
  y: number;
  process: ProcInfo;
}

const COLUMNS: { key: SortKey; label: string; numeric: boolean }[] = [
  { key: "name", label: "Process", numeric: false },
  { key: "cpu", label: "CPU", numeric: true },
  { key: "memory", label: "Memory", numeric: true },
  { key: "disk", label: "Disk", numeric: true },
];

/** Windows' own machinery. Hidden only when the owner asks for it. */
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
  if (value >= 10) {
    return `${Math.round(value)}%`;
  }
  return `${decimal(value)}%`;
}

function appMemoryLabel(count: number): string {
  return `${count} ${count === 1 ? "process" : "processes"}`;
}

function keyOf(process: ProcInfo): string {
  return process.group_key || process.app;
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
  const [query, setQuery] = useState("");
  const [sortKey, setSortKey] = useState<SortKey>("cpu");
  const [direction, setDirection] = useState<Direction>("desc");
  const [menu, setMenu] = useState<Menu | null>(null);
  const [details, setDetails] = useState<Record<string, AppDetails>>(() => {
    return Object.fromEntries(DETAIL_CACHE.entries());
  });
  const [selected, setSelected] = useState<number | null>(null);
  const [openGroups, setOpenGroups] = useState<string[]>([]);
  const searchRef = useRef<HTMLInputElement>(null);

  const search = query.trim().toLowerCase();

  useEffect(() => {
    if (focusSignal > 0) {
      searchRef.current?.focus();
      searchRef.current?.select();
    }
  }, [focusSignal]);

  // Escape closes the right-click menu; a click anywhere closes it too.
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

  const apps = useMemo(() => {
    const map = new Map<string, string>();
    for (const process of snapshot.processes) {
      map.set(process.app, process.app_label);
    }
    return [...map.entries()].sort((a, b) => a[1].localeCompare(b[1]));
  }, [snapshot.processes]);

  const rows = useMemo(() => {
    const filtered = snapshot.processes.filter((process) => {
      if (settings.only_apps && process.background) {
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
              : a.disk_read_per_sec + a.disk_write_per_sec - (b.disk_read_per_sec + b.disk_write_per_sec);
      return order * sign;
    });
  }, [snapshot.processes, search, sortKey, direction, settings]);

  // Group by the exe path, so two installs of one name stay two rows.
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
        disk: 0,
        names: [],
        processes: [],
      };
      group.count += 1;
      group.cpu += process.cpu;
      group.memory += process.memory;
      group.disk += process.disk_read_per_sec + process.disk_write_per_sec;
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
              : a.disk - b.disk;
      return order * sign || b.memory - a.memory;
    });
  }, [rows, sortKey, direction]);

  // Ask for the icons and publishers of the apps on screen, once each.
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

  // A selected process that was ended has no panel left to show.
  useEffect(() => {
    if (selected !== null && !snapshot.processes.some((process) => process.pid === selected)) {
      setSelected(null);
    }
  }, [snapshot.processes, selected]);

  const infoFor = (process: ProcInfo): AppDetails | undefined =>
    process.exe ? details[process.exe.toLowerCase()] : undefined;

  const sort = (key: SortKey) => {
    if (key === sortKey) {
      setDirection(direction === "desc" ? "asc" : "desc");
    } else {
      setSortKey(key);
      setDirection(key === "name" ? "asc" : "desc");
    }
  };

  const toggleGroup = (key: string) => {
    setOpenGroups((previous) =>
      previous.includes(key)
        ? previous.filter((entry) => entry !== key)
        : [...previous, key],
    );
  };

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

  // Stable handlers: a row that did not change keeps its last render.
  const selectRow = useCallback((pid: number) => setSelected(pid), []);
  const openMenu = useCallback(
    (x: number, y: number, process: ProcInfo) => setMenu({ x, y, process }),
    [],
  );

  const header = (label: string, key: SortKey, numeric: boolean) => (
    <th
      key={key}
      className={numeric ? "num" : ""}
      aria-sort={
        sortKey === key ? (direction === "asc" ? "ascending" : "descending") : "none"
      }
    >
      <button
        type="button"
        className={`sort${sortKey === key ? " active" : ""}`}
        onClick={() => sort(key)}
      >
        {label}
        {sortKey === key && (
          <span aria-hidden="true">{direction === "asc" ? " ↑" : " ↓"}</span>
        )}
      </button>
    </th>
  );

  return (
    <div className="processes">
      <div className="toolbar">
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
            checked={settings.only_apps}
            onChange={(event) => onSettingsChange({ only_apps: event.target.checked })}
          />
          Only apps
        </label>
        <label className="toggle">
          <input
            type="checkbox"
            checked={settings.hide_windows}
            onChange={(event) => onSettingsChange({ hide_windows: event.target.checked })}
          />
          Hide Windows processes
        </label>
        <label className="toggle">
          App
          <select
            className="select"
            value={settings.app_filter ?? ""}
            onChange={(event) =>
              onSettingsChange({ app_filter: event.target.value || null })
            }
            aria-label="Filter by app"
          >
            <option value="">All apps</option>
            {apps.map(([app, label]) => (
              <option key={app} value={app}>
                {label}
              </option>
            ))}
          </select>
        </label>
        <label className="toggle">
          <input
            type="checkbox"
            checked={settings.group_by_app}
            onChange={(event) =>
              onSettingsChange({ group_by_app: event.target.checked })
            }
          />
          Group by app
        </label>
        <span className="toolbar-count">
          {rows.length} of {snapshot.processes.length} processes
        </span>
      </div>

      {settings.group_by_app ? (
        <table className="table">
          <thead>
            <tr>
              {header("App", "name", false)}
              <th className="num">Processes</th>
              {header("CPU", "cpu", true)}
              {header("Memory", "memory", true)}
              {header("Disk", "disk", true)}
              <th className="w-action" aria-label="Action" />
            </tr>
          </thead>
          <tbody>
            {groups.map((group) => {
              const open = openGroups.includes(group.key);
              const detailsForGroup = group.exe ? details[group.exe.toLowerCase()] : undefined;
              return (
                <Fragment key={group.key}>
                  <tr className={`group-row${open ? " open" : ""}`}>
                    <td>
                      <div className="proc-cell">
                        <button
                          type="button"
                          className="group-toggle"
                          aria-expanded={open}
                          onClick={() => toggleGroup(group.key)}
                        >
                          <span aria-hidden="true">{open ? "▾" : "▸"}</span>
                          <AppIcon details={detailsForGroup} />
                          <span className="proc-name">
                            {group.label} · {appMemoryLabel(group.count)}
                          </span>
                        </button>
                      </div>
                      <span className="proc-app">{group.exe ?? group.key}</span>
                    </td>
                    <td className="num">{group.count}</td>
                    <td className="num">{cpuText(group.cpu)}</td>
                    <td className="num">{bytes(group.memory)}</td>
                    <td className="num">{rate(group.disk)}</td>
                    <td className="w-action">
                      <button
                        type="button"
                        className="button danger small"
                        onClick={() => onEndApp(group.key, group.label, group.names)}
                      >
                        End app
                      </button>
                    </td>
                  </tr>
                  {open &&
                    group.processes.map((process) => (
                      <tr key={`${group.key}-${process.pid}`} className="group-member">
                        <td colSpan={2}>
                          <div className="proc-cell member">
                            <AppIcon details={infoFor(process)} />
                            <div>
                              <span className="proc-name">{process.name}</span>
                              <span className="proc-app">
                                PID {process.pid}
                                {process.background ? " · background" : ""}
                              </span>
                            </div>
                          </div>
                        </td>
                        <td className="num">{cpuText(process.cpu)}</td>
                        <td className="num">{bytes(process.memory)}</td>
                        <td className="num">
                          {rate(process.disk_read_per_sec + process.disk_write_per_sec)}
                        </td>
                        <td className="w-action">
                          <button
                            type="button"
                            className="button ghost small"
                            onClick={() =>
                              onEndProcess(process.pid, process.name, process.app_label)
                            }
                          >
                            End task
                          </button>
                        </td>
                      </tr>
                    ))}
                </Fragment>
              );
            })}
          </tbody>
        </table>
      ) : (
        <table className="table">
          <thead>
            <tr>
              {COLUMNS.map((column) => header(column.label, column.key, column.numeric))}
              <th className="num">PID</th>
              <th className="num">Disk read / write</th>
              <th className="w-action" aria-label="Action" />
            </tr>
          </thead>
          <tbody>
            {rows.map((process) => (
              <Row
                key={process.pid}
                process={process}
                details={infoFor(process)}
                selected={process.pid === selected}
                onSelect={selectRow}
                onEndProcess={onEndProcess}
                onMenu={openMenu}
              />
            ))}
          </tbody>
        </table>
      )}

      {rows.length === 0 && (
        <p className="empty-inline">No process matches the search and filters.</p>
      )}

      {selectedProcess && (
        <section className="panel process-details">
          <div className="panel-head">
            <h2>App details</h2>
            <button
              type="button"
              className="link"
              onClick={() => setSelected(null)}
            >
              Close
            </button>
          </div>
          <dl className="detail-grid">
            <div>
              <dt>Process</dt>
              <dd>{selectedProcess.name}</dd>
            </div>
            <div>
              <dt>App</dt>
              <dd>{selectedProcess.app_label}</dd>
            </div>
            <div>
              <dt>Publisher</dt>
              <dd>{detailText(infoFor(selectedProcess)?.publisher)}</dd>
            </div>
            <div>
              <dt>PID</dt>
              <dd>{selectedProcess.pid}</dd>
            </div>
            <div>
              <dt>CPU</dt>
              <dd>{cpuText(selectedProcess.cpu)}</dd>
            </div>
            <div>
              <dt>Memory</dt>
              <dd>{bytes(selectedProcess.memory)}</dd>
            </div>
            <div>
              <dt>Open connections</dt>
              <dd>{selectedProcess.connections}</dd>
            </div>
            <div>
              <dt>Running in the background</dt>
              <dd>{selectedProcess.background ? "Yes" : "No, it has a window"}</dd>
            </div>
            <div className="wide">
              <dt>File</dt>
              <dd className="path">{selectedProcess.exe ?? "Not available"}</dd>
            </div>
          </dl>
          <p className="card-note">
            The publisher comes from the file's own version information. A protected
            process may not share it; that is shown as not available, not as an error.
          </p>
        </section>
      )}

      <p className="hint">
        Right-click a process to copy a clean summary. Ending a task closes that running
        program. Windows protects some processes; if it refuses, Quadton Doctor shows the real
        reason and offers to restart with administrator rights.
      </p>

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
    </div>
  );
}

function detailText(value: string | null | undefined): string {
  return value && value.trim().length > 0 ? value : "Not available";
}

/** The exe icon, or a calm grey placeholder when the file cannot be read. */
function AppIcon({ details }: { details?: AppDetails }) {
  if (details?.icon) {
    return <img className="app-icon" src={details.icon} alt="" />;
  }
  return <span className="app-icon placeholder" aria-hidden="true" />;
}

interface RowProps {
  process: ProcInfo;
  details?: AppDetails;
  selected: boolean;
  onSelect: (pid: number) => void;
  onEndProcess: Props["onEndProcess"];
  onMenu: (x: number, y: number, process: ProcInfo) => void;
}

/** Only the fields this row prints decide whether it has to render again. */
function sameRow(a: RowProps, b: RowProps): boolean {
  const left = a.process;
  const right = b.process;
  return (
    a.selected === b.selected &&
    a.details === b.details &&
    a.onSelect === b.onSelect &&
    a.onEndProcess === b.onEndProcess &&
    a.onMenu === b.onMenu &&
    left.pid === right.pid &&
    left.name === right.name &&
    left.app_label === right.app_label &&
    left.cpu === right.cpu &&
    left.memory === right.memory &&
    left.background === right.background &&
    left.disk_read_per_sec === right.disk_read_per_sec &&
    left.disk_write_per_sec === right.disk_write_per_sec
  );
}

const Row = memo(function Row({
  process,
  details,
  selected,
  onSelect,
  onEndProcess,
  onMenu,
}: RowProps) {
  return (
    <tr
      onContextMenu={(event) => {
        event.preventDefault();
        onMenu(event.clientX, event.clientY, process);
      }}
      onClick={() => onSelect(process.pid)}
      className={selected ? "selected" : ""}
    >
      <td>
        <div className="proc-cell">
          <AppIcon details={details} />
          <div>
            <span className="proc-name">{process.name}</span>
            <span className="proc-app">
              {process.app_label}
              {process.background ? " · background" : ""}
            </span>
          </div>
        </div>
      </td>
      <td className="num">{cpuText(process.cpu)}</td>
      <td className="num">{bytes(process.memory)}</td>
      <td className="num">{rate(process.disk_read_per_sec + process.disk_write_per_sec)}</td>
      <td className="num">{process.pid}</td>
      <td className="num">
        {rate(process.disk_read_per_sec)} / {rate(process.disk_write_per_sec)}
      </td>
      <td className="w-action">
        <button
          type="button"
          className="button ghost small"
          onClick={() => onEndProcess(process.pid, process.name, process.app_label)}
        >
          End task
        </button>
      </td>
    </tr>
  );
}, sameRow);
