import { useEffect, useRef, useState } from "react";

import { errorText } from "../format";
import type { Snapshot } from "../types";

interface Props {
  snapshot: Snapshot | null;
  health: string;
  important: number;
  paused: boolean;
  onTogglePause: () => void;
  refreshMs: number;
  onRefreshChange: (ms: number) => void;
  onCopyReport: () => void;
  onOpenSettings: () => void;
  onOpenAttention: () => void;
  liveError: string | null;
}

const RATES: { ms: number; label: string }[] = [
  { ms: 500, label: "Twice a second" },
  { ms: 1000, label: "Every second" },
  { ms: 2000, label: "Every 2 seconds" },
  { ms: 5000, label: "Every 5 seconds" },
  { ms: 10000, label: "Every 10 seconds" },
];

/** One top bar: who this is, what is happening, and the three controls. */
export default function TopBar({
  snapshot,
  health,
  important,
  paused,
  onTogglePause,
  refreshMs,
  onRefreshChange,
  onCopyReport,
  onOpenSettings,
  onOpenAttention,
  liveError,
}: Props) {
  const [menu, setMenu] = useState(false);
  const wrap = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (!menu) {
      return;
    }
    const close = (event: MouseEvent) => {
      if (!wrap.current?.contains(event.target as Node)) {
        setMenu(false);
      }
    };
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        setMenu(false);
      }
    };
    window.addEventListener("mousedown", close);
    window.addEventListener("keydown", onKey);
    return () => {
      window.removeEventListener("mousedown", close);
      window.removeEventListener("keydown", onKey);
    };
  }, [menu]);

  const headline = liveError
    ? "Live data is not available right now"
    : !snapshot
      ? "Reading this PC…"
      : paused
        ? "Monitoring is paused"
        : snapshot.why.headline;

  const sub = liveError
    ? errorText(liveError)
    : paused
      ? "Press Resume to keep reading. Nothing is measured while paused."
      : (snapshot?.why.evidence ?? "The numbers below come from this PC, right now.");

  return (
    <header className="top">
      <div className="top-brand">
        <span className="brand-mark" aria-hidden="true">
          <img src="/q-mark.png" alt="" />
        </span>
        <span className="wordmark">
          quadton
          <small>doctor</small>
        </span>
      </div>

      <div className="top-status">
        <p className="status-line" title={headline}>
          {headline}
        </p>
        <p className="status-sub" title={sub}>
          {sub}
        </p>
      </div>

      <div className="top-actions">
        <label className="pill" title="How often the numbers are read">
          <select
            className="bare-select"
            value={refreshMs}
            onChange={(event) => onRefreshChange(Number(event.target.value))}
            aria-label="Refresh rate"
          >
            {RATES.map((rate) => (
              <option key={rate.ms} value={rate.ms}>
                {rate.label}
              </option>
            ))}
          </select>
        </label>
        <button
          type="button"
          className={`pill${paused ? "" : " active"}`}
          onClick={onTogglePause}
          title={paused ? "Start reading again" : "Stop reading for now"}
        >
          {paused ? "Resume" : "Pause"}
        </button>
        <button
          type="button"
          className={`pill${important > 0 ? " hot" : ""}`}
          onClick={onOpenAttention}
          title="Open the ranked list of things to look at"
        >
          <span className={`dot ${important > 0 ? "warning" : "info"}`} aria-hidden="true" />
          {health}
        </button>
        <div className="menu-wrap" ref={wrap}>
          <button
            type="button"
            className="pill"
            aria-haspopup="menu"
            aria-expanded={menu}
            onClick={() => setMenu((open) => !open)}
            title="More actions"
          >
            ⋯
          </button>
          {menu && (
            <div className="menu" role="menu">
              <button
                type="button"
                role="menuitem"
                onClick={() => {
                  setMenu(false);
                  onCopyReport();
                }}
              >
                Copy full report
                <span className="muted">plain text</span>
              </button>
              <button
                type="button"
                role="menuitem"
                onClick={() => {
                  setMenu(false);
                  onOpenAttention();
                }}
              >
                What needs attention
              </button>
              <button
                type="button"
                role="menuitem"
                onClick={() => {
                  setMenu(false);
                  onOpenSettings();
                }}
              >
                Settings, theme and diagnostics
              </button>
              <p className="menu-note">Nothing changes without your confirmation.</p>
            </div>
          )}
        </div>
      </div>
    </header>
  );
}
