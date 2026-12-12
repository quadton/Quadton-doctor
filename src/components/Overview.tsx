import { useMemo, type ReactNode } from "react";

import { bytes, duration, percent, rate } from "../format";
import { series } from "../history";
import type { Snapshot } from "../types";
import type { AppTotals, Tab } from "../App";

interface Props {
  snapshot: Snapshot;
  history: Snapshot["history"];
  onOpen: (tab: Tab) => void;
  onCopyReport: () => void;
  appHistory: AppTotals[];
  onClearHistory: () => void;
}

export default function Overview({
  snapshot,
  onOpen,
  onCopyReport,
  history,
  appHistory,
  onClearHistory,
}: Props) {
  const memory = snapshot.memory;
  const memoryPercent = memory.total > 0 ? (memory.used / memory.total) * 100 : 0;
  const disks = [...snapshot.disks]
    .filter((disk) => disk.total > 0)
    .sort((a, b) => Number(a.removable) - Number(b.removable) || b.total - a.total);
  const mainDisk = disks[0];
  const tips = snapshot.tips;
  const mover = snapshot.top_mover;

  // The lines live in fixed buffers; a tick writes into them.
  const cpuLine = useMemo(() => series("cpu").update(history, (p) => p.cpu), [history]);
  const memoryLine = useMemo(
    () => series("memory").update(history, (p) => p.memory),
    [history],
  );
  const diskLine = useMemo(() => series("disk").update(history, (p) => p.disk), [history]);
  const netLine = useMemo(() => series("net").update(history, (p) => p.net), [history]);

  return (
    <div className="overview">
      <div className="cards">
        <Card title="Memory" hint={`${percent(memoryPercent)} used`}>
          <div className="big">{bytes(memory.used)}</div>
          <p className="card-sub">of {bytes(memory.total)} in use</p>
          <Meter value={memoryPercent} />
          <p className="card-note">
            Cached {memory.cached === null ? "not available" : bytes(memory.cached)} ·
            Committed{" "}
            {memory.committed === null || memory.commit_limit === null
              ? "not available"
              : `${bytes(memory.committed)} of ${bytes(memory.commit_limit)}`}
          </p>
          {memory.swap_total > 0 && (
            <p className="card-note">
              Page file: {bytes(memory.swap_used)} of {bytes(memory.swap_total)}
            </p>
          )}
        </Card>

        <Card title="Disk" hint={mainDisk?.mount ?? "Not available"}>
          <div className="big small">
            {snapshot.disk_busy === null
              ? "not available"
              : `Drives busy ${percent(snapshot.disk_busy)} of the time`}
          </div>
          <p className="card-sub">
            {rate(snapshot.disk_io.read_per_sec)} read ·{" "}
            {rate(snapshot.disk_io.write_per_sec)} write
          </p>
          <Sparkline values={diskLine} label="Disk activity over the last minute" />
          {mainDisk && (
            <p className="card-note">
              {mainDisk.mount} has {bytes(mainDisk.free)} free of {bytes(mainDisk.total)}
            </p>
          )}
        </Card>

        <Card title="Processor" hint={snapshot.cpu.brand || "Not available"}>
          <div className="big">{percent(snapshot.cpu.usage)}</div>
          <p className="card-sub">
            {snapshot.cpu.per_core.length > 0
              ? `${snapshot.cpu.per_core.length} cores`
              : "Not available"}
          </p>
          <Sparkline values={cpuLine} label="Processor use over the last minute" />
          {snapshot.cpu.per_core.length > 0 && (
            <div className="cores">
              {snapshot.cpu.per_core.map((usage, index) => (
                <div className="core" key={index}>
                  <span className="core-label">{index + 1}</span>
                  <Meter value={usage} />
                </div>
              ))}
            </div>
          )}
        </Card>

        <Card title="Network" hint="Only what is moving now">
          <div className="big small">
            ↓ {rate(snapshot.network.down_per_sec)} · ↑ {rate(snapshot.network.up_per_sec)}
          </div>
          <p className="card-sub">
            Total since start: {bytes(snapshot.network.total_down)} down,{" "}
            {bytes(snapshot.network.total_up)} up
          </p>
          <Sparkline values={netLine} label="Network activity over the last minute" />
          <p className="card-note">
            Memory line over the last minute:{" "}
            {bytes(memoryLine.values[memoryLine.filled - 1] ?? memory.used)}
          </p>
        </Card>
      </div>

      <section className="panel">
        <div className="panel-head">
          <h2>Performance</h2>
          <span className="panel-hint">Last 60 seconds</span>
        </div>
        <div className="grid-2">
          <GraphCard
            title="Processor"
            value={percent(snapshot.cpu.usage)}
            values={cpuLine.values}
            length={cpuLine.filled}
          >
            <div className="cores-grid">
              {snapshot.cpu.per_core.map((usage, index) => (
                <div className="core-row" key={index}>
                  <span>{index + 1}</span>
                  <Meter value={usage} />
                  <span>{Math.round(usage)}%</span>
                </div>
              ))}
            </div>
          </GraphCard>
          <GraphCard
            title="Memory"
            value={`${bytes(memory.used)} of ${bytes(memory.total)}`}
            values={memoryLine.values}
            length={memoryLine.filled}
          >
            <p className="card-note">
              In use {bytes(memory.used)} · Cached{" "}
              {memory.cached === null ? "not available" : bytes(memory.cached)} · Committed{" "}
              {memory.committed === null ? "not available" : bytes(memory.committed)}
            </p>
          </GraphCard>
          <GraphCard
            title="Disk"
            value={
              snapshot.disk_busy === null
                ? "busy time not available"
                : `${percent(snapshot.disk_busy)} busy`
            }
            values={diskLine.values}
            length={diskLine.filled}
          >
            <p className="card-note">
              Moving {rate(snapshot.disk_io.read_per_sec)} read and{" "}
              {rate(snapshot.disk_io.write_per_sec)} write
            </p>
          </GraphCard>
          <GraphCard
            title="Network"
            value={`↓ ${rate(snapshot.network.down_per_sec)} · ↑ ${rate(snapshot.network.up_per_sec)}`}
            values={netLine.values}
            length={netLine.filled}
          >
            <p className="card-note">Up for {duration(snapshot.uptime_secs)}</p>
          </GraphCard>
        </div>
      </section>

      <section className="panel mover">
        <div className="panel-head">
          <h2>Top mover</h2>
          <span className="panel-hint">Last 60 seconds</span>
        </div>
        {mover ? (
          <p className="mover-line">
            <strong>{mover.name}</strong> grew by <strong>{bytes(mover.growth)}</strong>
            <span className="muted"> · {mover.app_label} · PID {mover.pid}</span>
          </p>
        ) : (
          <p className="empty-inline">
            No process gained much memory in the last minute. That is a good sign.
          </p>
        )}
      </section>

      <section className="panel">
        <div className="panel-head">
          <h2>What Quadton Doctor sees</h2>
          <button type="button" className="button ghost small" onClick={() => onOpen("tips")}>
            View all
          </button>
        </div>
        {tips.length === 0 ? (
          <p className="empty-inline">
            Nothing looks wrong right now. This page checks again as often as your refresh
            rate.
          </p>
        ) : (
          <ul className="tip-preview">
            {tips.slice(0, 3).map((tip) => (
              <li key={tip.id}>
                <span className={`dot ${tip.severity}`} aria-hidden="true" />
                <div>
                  <strong>{tip.title}</strong>
                  <p>{tip.evidence[0] ?? tip.why}</p>
                </div>
              </li>
            ))}
          </ul>
        )}
      </section>

      <section className="panel">
        <div className="panel-head">
          <h2>App history</h2>
          <button type="button" className="button ghost small" onClick={onClearHistory}>
            Clear
          </button>
        </div>
        {appHistory.length === 0 ? (
          <p className="empty-inline">
            Nothing recorded yet. Each reading adds this app's numbers to the totals below.
          </p>
        ) : (
          <table className="history-table">
            <thead>
              <tr>
                <th>App</th>
                <th>Processes</th>
                <th>Peak CPU</th>
                <th>Memory now</th>
                <th>Disk read and write</th>
              </tr>
            </thead>
            <tbody>
              {appHistory.map((entry) => (
                <tr key={entry.label}>
                  <td>{entry.label}</td>
                  <td>{entry.processes}</td>
                  <td>{percent(entry.peakCpu)}</td>
                  <td>{bytes(entry.memory)}</td>
                  <td>{bytes(entry.io)}</td>
                </tr>
              ))}
            </tbody>
          </table>
        )}
        <p className="card-note">
          Totals for this run only, from the readings already on this page. They are not
          saved and they go away when you close the app.
        </p>
      </section>

      <section className="panel">
        <div className="panel-head">
          <h2>This PC</h2>
          <button type="button" className="button ghost small" onClick={onCopyReport}>
            Copy full report
          </button>
        </div>
        <ul className="facts">
          <li>
            <strong>GPU</strong> and <strong>temperature</strong> are shown only when Windows
            gives a real reading. This version has no source for them, so it says not
            available on this PC instead of showing a zero.
          </li>
          <li>
            <strong>Processor</strong> numbers are for the whole PC, and the cores add up to
            the total.
          </li>
          <li>
            {snapshot.os_name || "Windows"} · {snapshot.startup.count ?? "not available"}{" "}
            startup apps · up {duration(snapshot.uptime_secs)}
          </li>
          <li>
            {snapshot.battery
              ? snapshot.battery.percent === null
                ? "Battery state: on the battery or on mains"
                : `Battery ${snapshot.battery.percent}%${snapshot.battery.on_battery ? ", on the battery" : ", on mains power"}`
              : "Battery: not available on this PC"}
          </li>
        </ul>
      </section>
    </div>
  );
}

function Card({
  title,
  hint,
  children,
}: {
  title: string;
  hint?: string;
  children: ReactNode;
}) {
  return (
    <section className="card">
      <div className="card-head">
        <h2>{title}</h2>
        {hint && <span className="card-hint">{hint}</span>}
      </div>
      {children}
    </section>
  );
}

function GraphCard({
  title,
  value,
  values,
  length,
  children,
}: {
  title: string;
  value: string;
  values: Float32Array;
  length: number;
  children?: ReactNode;
}) {
  return (
    <div className="graph-card">
      <div className="graph-head">
        <h3>{title}</h3>
        <span>{value}</span>
      </div>
      <Graph values={values} length={length} />
      {children && <div style={{ marginTop: 10 }}>{children}</div>}
    </div>
  );
}

function Graph({ values, length }: { values: Float32Array; length: number }) {
  if (length < 2) {
    return <div className="graph spark-empty" />;
  }
  let max = 1;
  for (let index = 0; index < length; index += 1) {
    if (values[index] > max) {
      max = values[index];
    }
  }
  const step = 100 / (length - 1);
  const line: string[] = [];
  for (let index = 0; index < length; index += 1) {
    const height = 40 - (Math.max(0, values[index]) / max) * 36;
    line.push(`${(index * step).toFixed(2)},${height.toFixed(2)}`);
  }
  const points = line.join(" ");
  const area = `0,40 ${points} 100,40`;
  return (
    <svg className="graph" viewBox="0 0 100 40" preserveAspectRatio="none" aria-hidden="true">
      <polygon className="area" points={area} />
      <polyline className="line" points={points} />
    </svg>
  );
}

function Meter({ value }: { value: number }) {
  const width = Number.isFinite(value) ? Math.min(100, Math.max(0, value)) : 0;
  return (
    <div className="meter" aria-hidden="true">
      <div className="meter-fill" style={{ width: `${width}%` }} />
    </div>
  );
}

/** A one-minute line: no axes, no labels, just the shape. */
function Sparkline({ values, label }: { values: ReturnType<typeof series>; label: string }) {
  if (values.filled < 2) {
    return <div className="spark spark-empty" aria-hidden="true" />;
  }
  let max = 1;
  for (let index = 0; index < values.filled; index += 1) {
    if (values.values[index] > max) {
      max = values.values[index];
    }
  }
  const step = 100 / (values.filled - 1);
  const parts: string[] = new Array(values.filled);
  for (let index = 0; index < values.filled; index += 1) {
    const height = 26 - (Math.max(0, values.values[index]) / max) * 24;
    parts[index] = `${(index * step).toFixed(2)},${height.toFixed(2)}`;
  }
  return (
    <svg
      className="spark"
      viewBox="0 0 100 28"
      preserveAspectRatio="none"
      role="img"
      aria-label={label}
    >
      <polyline points={parts.join(" ")} />
    </svg>
  );
}
