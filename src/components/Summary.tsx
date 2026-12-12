import { bytes, percent, rate } from "../format";
import type { Snapshot } from "../types";

interface Props {
  snapshot: Snapshot;
}

/** The four numbers a normal person cares about, in one calm row. */
export default function Summary({ snapshot }: Props) {
  const memory = snapshot.memory;
  const memoryPercent = memory.total > 0 ? (memory.used / memory.total) * 100 : 0;
  const diskBusy = snapshot.disk_busy;
  const net = snapshot.network;

  return (
    <section className="summary-strip" aria-label="Summary">
      <div className="summary-stat">
        <div className="stat-label">
          <span>Processor</span>
          <span>{snapshot.cpu.per_core.length || 1} cores</span>
        </div>
        <div className="stat-value">{percent(snapshot.cpu.usage)}</div>
        <div className="stat-note">Whole PC, like Task Manager</div>
        <Meter value={snapshot.cpu.usage} />
      </div>

      <div className="summary-stat">
        <div className="stat-label">
          <span>Memory</span>
          <span>{percent(memoryPercent)}</span>
        </div>
        <div className="stat-value">
          {bytes(memory.used)}
          <span className="muted" style={{ fontSize: 13, fontWeight: 500 }}>
            {" "}
            of {bytes(memory.total)}
          </span>
        </div>
        <div className="stat-note">In use now</div>
        <Meter value={memoryPercent} />
      </div>

      <div className="summary-stat">
        <div className="stat-label">
          <span>Disk busy</span>
          <span>{diskBusy === null ? "—" : "fixed drives"}</span>
        </div>
        <div className="stat-value">
          {diskBusy === null ? "not available" : percent(diskBusy)}
        </div>
        <div className="stat-note">
          {rate(snapshot.disk_io.read_per_sec)} read · {rate(snapshot.disk_io.write_per_sec)}{" "}
          write
        </div>
        <Meter value={diskBusy ?? 0} />
      </div>

      <div className="summary-stat">
        <div className="stat-label">
          <span>Network</span>
          <span>now</span>
        </div>
        <div className="stat-value">
          ↓ {rate(net.down_per_sec)}
          <span className="muted" style={{ fontSize: 13, fontWeight: 500 }}>
            {" "}
            ↑ {rate(net.up_per_sec)}
          </span>
        </div>
        <div className="stat-note">
          Total since start: {bytes(net.total_down)} down, {bytes(net.total_up)} up
        </div>
      </div>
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
