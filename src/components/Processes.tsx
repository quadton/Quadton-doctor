import { useEffect, useMemo, useRef, useState } from "react";

import * as api from "../api";
import { bytes, decimal, errorText, rate } from "../format";
import type { ProcInfo, Settings, Snapshot } from "../types";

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
  app: string;
  label: string;
  count: number;
  cpu: number;
  memory: number;
  disk: number;
  names: string[];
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

function cpuText(value: number): string {
  if (value >= 10) {
    return `${Math.round(value)}%`;
  }
  return `${decimal(value)}%`;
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
  const [grouped, setGrouped] = useState(false);
  const [menu, setMenu] = useState<Menu | null>(null);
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

  const groups = useMemo(() => {
    const map = new Map<string, Group>();
    for (const process of rows) {
      const group = map.get(process.app) ?? {
        app: process.app,
        label: process.app_label,
        count: 0,
        cpu: 0,
        memory: 0,
        disk: 0,
        names: [],
      };
      group.count += 1;
      group.cpu += process.cpu;
      group.memory += process.memory;
      group.disk += process.disk_read_per_sec + process.disk_write_per_sec;
      group.names.push(process.name);
      map.set(process.app, group);
    }
    return [...map.values()].sort((a, b) => b.cpu - a.cpu || b.memory - a.memory);
  }, [rows]);

  const sort = (key: SortKey) => {
    if (key === sortKey) {
      setDirection(direction === "desc" ? "asc" : "desc");
    } else {
      setSortKey(key);
      setDirection(key === "name" ? "asc" : "desc");
    }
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
            checked={grouped}
            onChange={(event) => setGrouped(event.target.checked)}
          />
          Group by app
        </label>
        <span className="toolbar-count">
          {rows.length} of {snapshot.processes.length} processes
        </span>
      </div>

      {grouped ? (
        <table className="table">
          <thead>
            <tr>
              <th className="w-app">App</th>
              <th className="num">Processes</th>
              <th className="num">CPU</th>
              <th className="num">Memory</th>
              <th className="num">Disk</th>
              <th className="w-action" aria-label="Action" />
            </tr>
          </thead>
          <tbody>
            {groups.map((group) => (
              <tr key={group.app}>
                <td>
                  <span className="proc-name">{group.label}</span>
                  <span className="proc-app">{group.app}</span>
                </td>
                <td className="num">{group.count}</td>
                <td className="num">{cpuText(group.cpu)}</td>
                <td className="num">{bytes(group.memory)}</td>
                <td className="num">{rate(group.disk)}</td>
                <td className="w-action">
                  <button
                    type="button"
                    className="button danger small"
                    onClick={() => onEndApp(group.app, group.label, group.names)}
                  >
                    End app
                  </button>
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      ) : (
        <table className="table">
          <thead>
            <tr>
              {COLUMNS.map((column) => (
                <th
                  key={column.key}
                  className={column.numeric ? "num" : ""}
                  aria-sort={
                    sortKey === column.key
                      ? direction === "asc"
                        ? "ascending"
                        : "descending"
                      : "none"
                  }
                >
                  <button
                    type="button"
                    className={`sort${sortKey === column.key ? " active" : ""}`}
                    onClick={() => sort(column.key)}
                  >
                    {column.label}
                    {sortKey === column.key && (
                      <span aria-hidden="true">{direction === "asc" ? " ↑" : " ↓"}</span>
                    )}
                  </button>
                </th>
              ))}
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
                onEndProcess={onEndProcess}
                onMenu={(event) => {
                  event.preventDefault();
                  setMenu({ x: event.clientX, y: event.clientY, process });
                }}
              />
            ))}
          </tbody>
        </table>
      )}

      {rows.length === 0 && (
        <p className="empty-inline">No process matches the search and filters.</p>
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

function Row({
  process,
  onEndProcess,
  onMenu,
}: {
  process: ProcInfo;
  onEndProcess: Props["onEndProcess"];
  onMenu: (event: React.MouseEvent<HTMLTableRowElement>) => void;
}) {
  return (
    <tr onContextMenu={onMenu}>
      <td>
        <span className="proc-name">{process.name}</span>
        <span className="proc-app">
          {process.app_label}
          {process.background ? " · background" : ""}
        </span>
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
}
