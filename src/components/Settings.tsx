import { useState } from "react";

import * as api from "../api";
import { errorText } from "../format";
import type { Settings, Snapshot, Theme } from "../types";

interface Props {
  settings: Settings;
  snapshot: Snapshot;
  onChange: (patch: Partial<Settings>) => void;
  onNotice: (text: string, ok: boolean) => void;
}

const THEMES: { value: Theme; label: string }[] = [
  { value: "system", label: "Follow Windows" },
  { value: "light", label: "Light" },
  { value: "dark", label: "Dark" },
];

const RATES = [500, 1000, 2000, 5000];

/** Every tip type the local rules can produce, so any of them can be muted. */
const TIP_TYPES: { id: string; label: string }[] = [
  { id: "ram_high", label: "Memory is almost full" },
  { id: "cpu_sustained", label: "A program stays busy" },
  { id: "disk_low", label: "A drive is almost full" },
  { id: "startup_many", label: "Many startup apps" },
  { id: "disk_busy", label: "Heavy disk use" },
  { id: "background_many", label: "Many background apps" },
  { id: "uptime_long", label: "Long time since a restart" },
  { id: "network_busy", label: "Busy network" },
];

export default function SettingsPanel({ settings, snapshot, onChange, onNotice }: Props) {
  const [diagnostics, setDiagnostics] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  const muted = (id: string) => settings.muted_tips.includes(id);

  const allTypes = () => {
    const types = [...TIP_TYPES];
    for (const tip of snapshot.tips) {
      if (!types.some((type) => type.id === tip.id)) {
        types.push({ id: tip.id, label: tip.title });
      }
    }
    return types;
  };

  const toggleMute = (id: string) => {
    const next = muted(id)
      ? settings.muted_tips.filter((item) => item !== id)
      : [...settings.muted_tips, id];
    onChange({ muted_tips: next });
  };

  const loadDiagnostics = async () => {
    setBusy(true);
    try {
      setDiagnostics(await api.getDiagnostics());
    } catch (error) {
      onNotice(errorText(error), false);
    } finally {
      setBusy(false);
    }
  };

  const copyDiagnostics = async () => {
    if (!diagnostics) {
      return;
    }
    try {
      await api.copySummary(diagnostics);
      onNotice("Diagnostics copied. Paste it into your message.", true);
    } catch (error) {
      onNotice(errorText(error), false);
    }
  };

  return (
    <div className="settings">
      <section className="panel">
        <h2>Appearance</h2>
        <p className="settings-note">
          The light theme uses white cards on a soft grey page. The dark theme uses a deep
          grey window with banana-yellow accents. A change fades the colours down the
          screen, unless Windows has reduce motion turned on.
        </p>
        <div className="choice-row" role="radiogroup" aria-label="Theme">
          {THEMES.map((theme) => (
            <button
              key={theme.value}
              type="button"
              role="radio"
              aria-checked={settings.theme === theme.value}
              className={`choice${settings.theme === theme.value ? " active" : ""}`}
              onClick={() => onChange({ theme: theme.value })}
            >
              {theme.label}
            </button>
          ))}
        </div>
      </section>

      <section className="panel">
        <h2>Refresh rate</h2>
        <p className="settings-note">
          How often Quadton Doctor reads this PC. A slower rate uses less power.
        </p>
        <div className="choice-row" role="radiogroup" aria-label="Refresh rate">
          {RATES.map((rate) => (
            <button
              key={rate}
              type="button"
              role="radio"
              aria-checked={settings.refresh_ms === rate}
              className={`choice${settings.refresh_ms === rate ? " active" : ""}`}
              onClick={() => onChange({ refresh_ms: rate })}
            >
              {rate === 1000 ? "1 s" : `${rate / 1000} s`}
            </button>
          ))}
        </div>
        <label className="switch">
          <input
            type="checkbox"
            checked={settings.paused}
            onChange={(event) => onChange({ paused: event.target.checked })}
          />
          <span>Pause monitoring</span>
        </label>
        <p className="settings-note">
          The Pause button in the header does the same thing. The tray menu can pause it too.
        </p>
      </section>

      <section className="panel">
        <h2>Updates</h2>
        <p className="settings-note">
          Quadton Doctor can ask GitHub for the newest version once a day. When a newer
          version exists, a small line shows its number and opens the release page in your
          browser. Nothing is downloaded or installed in the background, and nothing is
          sent about this PC. This is the only network call the app makes. When the check
          fails or you are offline, the app stays silent.
        </p>
        <label className="switch">
          <input
            type="checkbox"
            checked={settings.update_check}
            onChange={(event) => onChange({ update_check: event.target.checked })}
          />
          <span>Check for updates</span>
        </label>
      </section>

      <section className="panel">
        <h2>Tip types</h2>
        <p className="settings-note">
          Turn off a tip type you do not want to see. It stays off until you turn it back
          on, and a muted tip never changes a number or an action.
        </p>
        <ul className="mute-list">
          {allTypes().map((type) => (
            <li key={type.id}>
              <label className="switch">
                <input
                  type="checkbox"
                  checked={muted(type.id)}
                  onChange={() => toggleMute(type.id)}
                />
                <span>{type.label}</span>
              </label>
            </li>
          ))}
        </ul>
      </section>

      <section className="panel">
        <div className="panel-head">
          <h2>Diagnostics</h2>
          <span className="panel-hint">Local only</span>
        </div>
        <p className="settings-note">
          The same report as <code>Quadton Doctor.exe --diagnostics</code>. Your home folder
          shows as <code>%USERPROFILE%</code>. Nothing is uploaded.
        </p>
        <div className="row">
          <button
            type="button"
            className="button small"
            onClick={() => void loadDiagnostics()}
            disabled={busy}
          >
            {busy ? "Reading…" : "Read diagnostics"}
          </button>
          <button
            type="button"
            className="button primary small"
            onClick={() => void copyDiagnostics()}
            disabled={!diagnostics}
          >
            Copy
          </button>
        </div>
        {diagnostics && (
          <textarea
            className="diagnostics"
            readOnly
            value={diagnostics}
            rows={14}
            aria-label="Diagnostics report"
          />
        )}
      </section>

      <section className="panel about">
        <span className="about-tile">
          <img className="about-banner" src="/banner.png" alt="q quadton" />
        </span>
        <p className="about-text">
          Quadton Doctor 0.4.0. A calm system doctor for Windows. It reads this PC and sends
          nothing about it anywhere.
        </p>
        <p className="settings-note">
          Settings are saved in <code>%APPDATA%\QuadtonDoctor\settings.json</code>. A portable
          copy with a file named <code>portable</code> next to the exe keeps its settings in
          that folder instead. No registry writes, no autostart entry.
        </p>
      </section>
    </div>
  );
}
