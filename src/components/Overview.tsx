import { useMemo, type ReactNode } from "react";

import { bytes, duration, percent, rate } from "../format";
import { series } from "../history";
import type { Snapshot } from "../types";
import type { Tab } from "../App";

interface Props {
  snapshot: Snapshot;
  onOpen: (tab: Tab) => void;
  onCopyReport: () => void;
}

export default function Overview({ snapshot, onOpen, onCopyReport }: Props) {
  const memory = snapshot.memory;
  const memoryPercent = memory.total > 0 ? (memory.used / memory.total) * 100 : 0;
  const disks = [...snapshot.disks]
    .filter((disk) => disk.total > 0)
    .sort((a, b) => Number(a.removable) - Number(b.removable) || b.total - a.total);
  const mainDisk = disks[0];
  const tips = snapshot.tips;
  const history = snapshot.history;
  const mover = snapshot.top_mover;
  const self = snapshot.self_cost;
  // The four lines live in fixed buffers; a tick writes into them instead of
  // building a new array for every card.
  const cpuLine = useMemo(() => series("cpu").update(history, (p) => p.cpu), [history]);
  const memoryLine = useMemo(
    () => series("memory").update(history, (p) => p.memory),
    [history],
  );
  const diskLine = useMemo(
    () => series("disk").update(history, (p) => p.disk),
    [history],
  );
  const netLine = useMemo(() => series("net").update(history, (p) => p.net), [history]);

  return (
    <div className="overview">
      <section className={`why${snapshot.why.missing ? " missing" : ""}`}>
        <h2>Why is my PC slow right now?</h2>
        <p className="why-answer">{snapshot.why.headline}</p>
        {snapshot.why.evidence && <p className="why-evidence">{snapshot.why.evidence}</p>}
        <div className="why-actions">
          <span className="panel-hint">From the numbers on this page, right now</span>
          <button type="button" className="button ghost small" onClick={onCopyReport}>
            Copy full report
          </button>
        </div>
      </section>

      <div className="cards">
        <Card title="Processor" hint={snapshot.cpu.brand || "Not available"}>
          <div className="big">{percent(snapshot.cpu.usage)}</div>
          <p className="card-sub">
            {snapshot.cpu.per_core.length > 0
              ? `${snapshot.cpu.per_core.length} cores`
              : "Not available"}
          </p>
          <Sparkline
            values={cpuLine.values}
            length={cpuLine.filled}
            label="Processor use over the last minute"
          />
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

        <Card title="Memory" hint={`${percent(memoryPercent)} used`}>
          <div className="big">{bytes(memory.used)}</div>
          <p className="card-sub">of {bytes(memory.total)}</p>
          <Meter value={memoryPercent} />
          <Sparkline
            values={memoryLine.values}
            length={memoryLine.filled}
            label="Memory use over the last minute"
          />
          {memory.swap_total > 0 && (
            <p className="card-note">
              Virtual memory: {bytes(memory.swap_used)} of {bytes(memory.swap_total)}
            </p>
          )}
        </Card>

        <Card title="Disk space" hint={mainDisk?.mount ?? "Not available"}>
          <div className="big">
            {mainDisk ? bytes(mainDisk.free) : "not available"}
          </div>
          <p className="card-sub">free</p>
          {mainDisk && (
            <>
              <Meter value={mainDisk.total > 0 ? (mainDisk.free / mainDisk.total) * 100 : 0} />
              <p className="card-note">
                {percent(mainDisk.total > 0 ? (mainDisk.free / mainDisk.total) * 100 : 0)} free
                of {bytes(mainDisk.total)}
              </p>
            </>
          )}
          {disks.length > 1 && (
            <ul className="mini-list">
              {disks.slice(1, 4).map((disk) => (
                <li key={disk.mount}>
                  <span>{disk.mount}</span>
                  <span>{bytes(disk.free)} free</span>
                </li>
              ))}
            </ul>
          )}
        </Card>

        <Card title="Disk activity" hint="Live read and write speed">
          <div className="pair">
            <div>
              <div className="big small">{rate(snapshot.disk_io.read_per_sec)}</div>
              <p className="card-sub">read</p>
            </div>
            <div>
              <div className="big small">{rate(snapshot.disk_io.write_per_sec)}</div>
              <p className="card-sub">write</p>
            </div>
          </div>
          <Sparkline
            values={diskLine.values}
            length={diskLine.filled}
            label="Disk activity over the last minute"
          />
          <p className="card-note">
            Windows does not share one exact busy figure, so this shows the bytes moving.
          </p>
        </Card>

        <Card title="Network" hint="Only what is moving now">
          <div className="pair">
            <div>
              <div className="big small">{rate(snapshot.network.down_per_sec)}</div>
              <p className="card-sub">down</p>
            </div>
            <div>
              <div className="big small">{rate(snapshot.network.up_per_sec)}</div>
              <p className="card-sub">up</p>
            </div>
          </div>
          <Sparkline
            values={netLine.values}
            length={netLine.filled}
            label="Network activity over the last minute"
          />
          <p className="card-note">
            Total since start: {bytes(snapshot.network.total_down)} down,{" "}
            {bytes(snapshot.network.total_up)} up.
          </p>
        </Card>

        <Card title="Uptime" hint={snapshot.host_name || "This PC"}>
          <div className="big small">{duration(snapshot.uptime_secs)}</div>
          <p className="card-sub">since the last restart</p>
          <p className="card-note">
            {snapshot.os_name || "Windows"} · {snapshot.startup.count ?? "not available"} startup
            apps
          </p>
        </Card>
      </div>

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
        <p className="card-note">
          This is the process to look at first when the PC feels slow right now.
        </p>
      </section>

      <p className="self-cost">
        Quadton Doctor: {bytes(self.memory)}, {self.cpu.toFixed(1)}% CPU
      </p>

      <section className="panel">
        <div className="panel-head">
          <h2>What Quadton Doctor sees</h2>
          <button type="button" className="button ghost small" onClick={() => onOpen("tips")}>
            View all tips
          </button>
        </div>
        {tips.length === 0 ? (
          <p className="empty-inline">
            Nothing looks wrong right now. This page checks again as often as your refresh rate.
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
          <h2>Good to know</h2>
        </div>
        <ul className="facts">
          <li>
            <strong>PID</strong> is just the number Windows gives a running program. You can
            ignore it.
          </li>
          <li>
            <strong>Processor</strong> numbers here are for the whole PC, like Task Manager.
          </li>
          <li>
            Everything on this page is read from this PC. The app sends no data. The only
            network call is the optional once-a-day update check, which asks GitHub for the
            newest version number and nothing else.
          </li>
          <li>
            A value shows <em>not available</em> when Windows does not report it. Nothing
            crashes or guesses.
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

function Meter({ value }: { value: number }) {
  const width = Number.isFinite(value) ? Math.min(100, Math.max(0, value)) : 0;
  return (
    <div className="meter" aria-hidden="true">
      <div className="meter-fill" style={{ width: `${width}%` }} />
    </div>
  );
}

/** A one-minute line: no axes, no labels, just the shape. */
function Sparkline({
  values,
  length,
  label,
}: {
  values: Float32Array;
  length: number;
  label: string;
}) {
  if (length < 2) {
    return <div className="spark spark-empty" aria-hidden="true" />;
  }
  // One pass over a fixed buffer: no spread, no intermediate array.
  let max = 1;
  for (let index = 0; index < length; index += 1) {
    if (values[index] > max) {
      max = values[index];
    }
  }
  const step = 100 / (length - 1);
  const parts: string[] = new Array(length);
  for (let index = 0; index < length; index += 1) {
    const height = 26 - (Math.max(0, values[index]) / max) * 24;
    parts[index] = `${(index * step).toFixed(2)},${height.toFixed(2)}`;
  }
  const points = parts.join(" ");
  return (
    <svg
      className="spark"
      viewBox="0 0 100 28"
      preserveAspectRatio="none"
      role="img"
      aria-label={label}
    >
      <polyline points={points} />
    </svg>
  );
}
