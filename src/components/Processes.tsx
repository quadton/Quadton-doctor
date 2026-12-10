import { useMemo, useState } from "react";

import { bytes, decimal, rate } from "../format";
import type { ProcInfo, Snapshot } from "../types";

type SortKey = "cpu" | "memory" | "name" | "disk";
type Direction = "asc" | "desc";

interface Props {
  snapshot: Snapshot;
  onEndProcess: (pid: number, name: string, appLabel: string) => void;
  onEndApp: (app: string, label: string, names: string[]) => void;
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

const COLUMNS: { key: SortKey; label: string; numeric: boolean }[] = [
  { key: "name", label: "Process", numeric: false },
  { key: "cpu", label: "CPU", numeric: true },
  { key: "memory", label: "Memory", numeric: true },
  { key: "disk", label: "Disk", numeric: true },
];

function cpuText(value: number): string {
  if (value >= 10) {
    return `${Math.round(value)}%`;
  }
  return `${decimal(value)}%`;
}

export default function Processes({ snapshot, onEndProcess, onEndApp }: Props) {
  const [query, setQuery] = useState("");
  const [sortKey, setSortKey] = useState<SortKey>("cpu");
  const [direction, setDirection] = useState<Direction>("desc");
  const [grouped, setGrouped] = useState(false);

  const search = query.trim().toLowerCase();

  const rows = useMemo(() => {
    const filtered = snapshot.processes.filter((process) => {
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
              : a.disk_read_per_sec +
                a.disk_write_per_sec -
                (b.disk_read_per_sec + b.disk_write_per_sec);
      return order * sign;
    });
  }, [snapshot.processes, search, sortKey, direction]);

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

  return (
    <div className="processes">
      <div className="toolbar">
        <input
          className="search"
          type="search"
          value={query}
          placeholder="Search by app name or PID"
          onChange={(event) => setQuery(event.target.value)}
          aria-label="Search processes"
        />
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
                      <span aria-hidden="true">{direction === "asc" ? " \u2191" : " \u2193"}</span>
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
              />
            ))}
          </tbody>
        </table>
      )}

      {rows.length === 0 && (
        <p className="empty-inline">No process matches “{query}”.</p>
      )}

      <p className="hint">
        Ending a task closes that running program. Windows protects some processes; if it
        refuses, Quadton Doctor shows the real reason and offers to restart with administrator
        rights.
      </p>
    </div>
  );
}

function Row({
  process,
  onEndProcess,
}: {
  process: ProcInfo;
  onEndProcess: Props["onEndProcess"];
}) {
  return (
    <tr>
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
