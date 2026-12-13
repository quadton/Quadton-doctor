import { bytes, duration, percent, rate } from "./format";
import type { Snapshot } from "./types";

/** Keep the clipboard text inside the backend's 4000 character limit. */
const LIMIT = 3900;

/** A plain-text report of what is on screen, for pasting into a message. */
export function buildReport(snapshot: Snapshot): string {
  const lines: string[] = ["Quadton Doctor report"];
  lines.push(`Why: ${snapshot.why.headline}`);
  if (snapshot.why.evidence) {
    lines.push(`     ${snapshot.why.evidence}`);
  }
  lines.push("");
  lines.push(
    `CPU: ${percent(snapshot.cpu.usage)} (${snapshot.cpu.per_core.length || "not available"} cores)`,
  );
  lines.push(
    `Memory: ${bytes(snapshot.memory.used)} of ${bytes(snapshot.memory.total)} (${percent(
      snapshot.memory.total > 0
        ? (snapshot.memory.used / snapshot.memory.total) * 100
        : 0,
    )})`,
  );
  for (const disk of snapshot.disks) {
    lines.push(
      `${disk.mount} ${disk.name}: ${bytes(disk.free)} free of ${bytes(disk.total)}${
        disk.removable ? " (removable)" : ""
      }`,
    );
  }
  lines.push(
    `Disk activity: ${rate(snapshot.disk_io.read_per_sec)} read, ${rate(
      snapshot.disk_io.write_per_sec,
    )} write`,
  );
  lines.push(
    `Network: ${rate(snapshot.network.down_per_sec)} down, ${rate(snapshot.network.up_per_sec)} up`,
  );
  lines.push(
    `Uptime: ${duration(snapshot.uptime_secs)}; startup apps: ${
      snapshot.startup.count ?? "not available"
    }`,
  );
  lines.push("");
  lines.push("Top apps by memory (private working set, helper processes added):");
  for (const app of topApps(snapshot).slice(0, 8)) {
    lines.push(
      `- ${app.label}: ${bytes(app.memory)}, ${percent(app.cpu)} CPU, ${app.count} ${
        app.count === 1 ? "process" : "processes"
      }`,
    );
  }
  if (snapshot.tips.length > 0) {
    lines.push("");
    lines.push("Tips:");
    for (const tip of snapshot.tips) {
      lines.push(`- [${tip.severity}] ${tip.title}: ${tip.evidence[0] ?? tip.why}`);
    }
  }
  const text = lines.join("\n");
  return text.length > LIMIT ? `${text.slice(0, LIMIT - 3)}...` : text;
}

interface AppTotal {
  label: string;
  memory: number;
  cpu: number;
  count: number;
}

/** One line per app, so a browser with 14 processes does not fill the report. */
export function topApps(snapshot: Snapshot): AppTotal[] {
  const totals = new Map<string, AppTotal>();
  for (const process of snapshot.processes) {
    const key = process.group_key || process.app;
    const entry = totals.get(key) ?? {
      label: process.app_label,
      memory: 0,
      cpu: 0,
      count: 0,
    };
    entry.memory += process.memory;
    entry.cpu += process.cpu;
    entry.count += 1;
    totals.set(key, entry);
  }
  return [...totals.values()].sort((a, b) => b.memory - a.memory);
}
