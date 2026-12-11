import { useCallback, useEffect, useState } from "react";

import * as api from "./api";
import AdminDialog from "./components/AdminDialog";
import ConfirmDialog from "./components/ConfirmDialog";
import Fixes from "./components/Fixes";
import Overview from "./components/Overview";
import Processes from "./components/Processes";
import SettingsPanel from "./components/Settings";
import Tips from "./components/Tips";
import { errorText } from "./format";
import type {
  AdminRequest,
  ConfirmRequest,
  Settings,
  Snapshot,
  Status,
  TipAction,
} from "./types";

export type Tab = "overview" | "processes" | "tips" | "fixes" | "settings";

interface ResultMessage {
  ok: boolean;
  text: string;
}

const TITLES: Record<Tab, string> = {
  overview: "Overview",
  processes: "Processes",
  tips: "What needs attention",
  fixes: "Fixes",
  settings: "Settings",
};

const SUBTITLES: Record<Tab, string> = {
  overview: "A live look at this PC, in plain English.",
  processes: "Every running app, sorted the way you need.",
  tips: "Found on this PC, from the numbers above. No internet, no AI.",
  fixes: "Nothing changes until you press a button and confirm.",
  settings: "Theme, refresh rate, tips and diagnostics. Saved on this PC only.",
};

export default function App() {
  const [tab, setTab] = useState<Tab>("overview");
  const [snapshot, setSnapshot] = useState<Snapshot | null>(null);
  const [status, setStatus] = useState<Status | null>(null);
  const [settings, setSettings] = useState<Settings | null>(null);
  const [liveError, setLiveError] = useState<string | null>(null);
  const [confirm, setConfirm] = useState<ConfirmRequest | null>(null);
  const [admin, setAdmin] = useState<AdminRequest | null>(null);
  const [result, setResult] = useState<ResultMessage | null>(null);
  const [focusSignal, setFocusSignal] = useState(0);

  useEffect(() => {
    let cancelled = false;
    api
      .getSettings()
      .then((next) => {
        if (!cancelled) {
          setSettings(next);
        }
      })
      .catch((error) => {
        if (!cancelled) {
          setLiveError(errorText(error));
        }
      });
    return () => {
      cancelled = true;
    };
  }, []);

  // Follow Windows unless the owner picked Light or Dark.
  useEffect(() => {
    if (!settings) {
      return;
    }
    const media = window.matchMedia("(prefers-color-scheme: dark)");
    const apply = () => {
      const dark =
        settings.theme === "dark" ||
        (settings.theme === "system" && media.matches);
      document.documentElement.dataset.theme = dark ? "dark" : "light";
    };
    apply();
    media.addEventListener("change", apply);
    return () => media.removeEventListener("change", apply);
  }, [settings]);

  useEffect(() => {
    if (!settings) {
      return;
    }
    let cancelled = false;
    const tick = async () => {
      try {
        const next = await api.getSnapshot();
        if (!cancelled) {
          setSnapshot(next);
          setLiveError(null);
        }
      } catch (error) {
        if (!cancelled) {
          setLiveError(errorText(error));
        }
      }
    };
    void tick();
    if (settings.paused) {
      return () => {
        cancelled = true;
      };
    }
    const timer = window.setInterval(tick, settings.refresh_ms);
    return () => {
      cancelled = true;
      window.clearInterval(timer);
    };
  }, [settings]);

  const refreshStatus = useCallback(async () => {
    try {
      const next = await api.getStatus();
      setStatus(next);
    } catch (error) {
      setLiveError(errorText(error));
    }
  }, []);

  useEffect(() => {
    void refreshStatus();
    const timer = window.setInterval(refreshStatus, 20000);
    return () => window.clearInterval(timer);
  }, [refreshStatus]);

  const updateSettings = useCallback(
    (patch: Partial<Settings>) => {
      if (!settings) {
        return;
      }
      const next = { ...settings, ...patch };
      setSettings(next);
      api
        .saveSettings(next)
        .then((saved) => setSettings(saved))
        .catch((error) => setLiveError(errorText(error)));
    },
    [settings],
  );

  const paused = snapshot?.paused ?? settings?.paused ?? false;

  const togglePause = useCallback(async () => {
    const next = !paused;
    if (settings) {
      setSettings({ ...settings, paused: next });
    }
    try {
      await api.setPaused(next);
      const fresh = await api.getSnapshot();
      setSnapshot(fresh);
    } catch (error) {
      setLiveError(errorText(error));
    }
  }, [paused, settings]);

  // Ctrl+F jumps to the process search from anywhere.
  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "f") {
        event.preventDefault();
        setTab("processes");
        setFocusSignal((value) => value + 1);
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  const runAction = useCallback(
    async (run: () => Promise<string>) => {
      try {
        const text = await run();
        setResult({ ok: true, text });
      } catch (error) {
        const text = errorText(error);
        setResult({ ok: false, text });
        if (/access denied/i.test(text)) {
          setAdmin({
            title: "Windows refused this action",
            reason: `${text} Restart Quadton Doctor with administrator rights and try again.`,
          });
        }
      }
      void refreshStatus();
    },
    [refreshStatus],
  );

  const askEndProcess = useCallback((pid: number, name: string, appLabel: string) => {
    setConfirm({
      title: `End ${name}?`,
      body: `This closes ${appLabel}. Anything ${name} has not saved will be lost.`,
      detail: [`Process: ${name}`, `PID: ${pid}`, `App: ${appLabel}`],
      confirmLabel: "End task",
      danger: true,
      run: () => api.endProcess(pid, name),
    });
  }, []);

  const askEndApp = useCallback(
    (app: string, label: string, names: string[]) => {
      const count = names.length;
      setConfirm({
        title: `End all of ${label}?`,
        body: `This closes ${count} ${count === 1 ? "process" : "processes"} that belong to ${label}. Unsaved work in these processes will be lost.`,
        detail: names.slice(0, 10),
        confirmLabel: count === 1 ? "End 1 process" : `End ${count} processes`,
        danger: true,
        run: async () => {
          const group = await api.endApp(app);
          const failures = group.failures.length
            ? ` ${group.failures.length} could not be ended. ${group.failures[0]}`
            : "";
          return `Ended ${group.ended} of ${group.total} ${label} processes.${failures}`;
        },
      });
    },
    [],
  );

  const askRestartExplorer = useCallback(() => {
    setConfirm({
      title: "Restart Explorer?",
      body: "Windows restarts the desktop and taskbar. The taskbar will blink for a few seconds. Open apps keep running.",
      detail: ["Fix: Restart Explorer", "Effect: the taskbar and desktop icons restart"],
      confirmLabel: "Restart Explorer",
      run: () => api.restartExplorer(),
    });
  }, []);

  const handleTipAction = useCallback(
    (action: TipAction) => {
      switch (action.kind) {
        case "end_process":
          askEndProcess(action.pid, action.name, action.name);
          break;
        case "end_app": {
          const group = (snapshot?.processes ?? []).filter(
            (process) => process.app === action.app,
          );
          askEndApp(
            action.app,
            action.label,
            group.map((process) => process.name),
          );
          break;
        }
        case "open_startup":
          void runAction(api.openStartupSettings);
          break;
        case "open_fixes":
          setTab("fixes");
          break;
        case "restart_explorer":
          askRestartExplorer();
          break;
        default:
          break;
      }
    },
    [askEndApp, askEndProcess, askRestartExplorer, runAction, snapshot],
  );

  const allTips = snapshot?.tips ?? [];
  const tips = allTips.filter(
    (tip) => !settings?.muted_tips.includes(tip.id),
  );
  const important = tips.filter((tip) => tip.severity !== "info").length;
  const health =
    tips.length === 0
      ? "Everything looks fine"
      : important === 0
        ? `${tips.length} small suggestion${tips.length === 1 ? "" : "s"}`
        : `${important} thing${important === 1 ? "" : "s"} to look at`;

  return (
    <div className="app">
      <aside className="sidebar">
        <div className="brand">
          <span className="brand-mark" aria-hidden="true">
            <img src="/q-mark.png" alt="" />
          </span>
          <span className="brand-name">
            Quadton
            <small>Doctor</small>
          </span>
        </div>
        <nav className="nav">
          {(Object.keys(TITLES) as Tab[]).map((key) => (
            <button
              key={key}
              type="button"
              className={`nav-item${tab === key ? " active" : ""}`}
              onClick={() => setTab(key)}
            >
              <span>{key === "tips" ? "Attention" : TITLES[key]}</span>
              {key === "tips" && tips.length > 0 && (
                <span className={`nav-count${important > 0 ? " hot" : ""}`}>{tips.length}</span>
              )}
            </button>
          ))}
        </nav>
        <div className="sidebar-foot">
          <p>Works offline. Nothing leaves this PC.</p>
          {snapshot && (
            <p className="self-cost">
              Quadton Doctor: {formatBytes(snapshot.self_cost.memory)},{" "}
              {snapshot.self_cost.cpu.toFixed(1)}% CPU
            </p>
          )}
          <p className={status?.is_admin ? "admin-chip" : "admin-chip muted"}>
            {status === null
              ? "Checking permissions…"
              : status.is_admin
                ? "Running as administrator"
                : "Running without administrator rights"}
          </p>
        </div>
      </aside>

      <main className="main">
        <header className="topbar">
          <div>
            <h1>{TITLES[tab]}</h1>
            <p className="subtitle">{SUBTITLES[tab]}</p>
          </div>
          <div className="topbar-actions">
            <button
              type="button"
              className={`button small${paused ? " primary" : ""}`}
              onClick={() => void togglePause()}
            >
              {paused ? "Resume" : "Pause"}
            </button>
            <div className={`health${important > 0 ? " warn" : ""}`}>
              <span className="health-dot" aria-hidden="true" />
              {snapshot ? (paused ? "Monitoring paused" : health) : "Reading this PC…"}
            </div>
          </div>
        </header>

        {liveError && (
          <div className="banner error" role="alert">
            <span>Live data is not available right now. {liveError}</span>
            <button type="button" className="link" onClick={() => setLiveError(null)}>
              Dismiss
            </button>
          </div>
        )}

        {result && (
          <div className={`banner ${result.ok ? "ok" : "error"}`} role="status">
            <span>{result.text}</span>
            <button type="button" className="link" onClick={() => setResult(null)}>
              Dismiss
            </button>
          </div>
        )}

        <div className="page">
          {!snapshot && !liveError && <div className="empty">Reading this PC…</div>}
          {snapshot && tab === "overview" && (
            <Overview snapshot={snapshot} onOpen={setTab} />
          )}
          {snapshot && tab === "processes" && settings && (
            <Processes
              snapshot={snapshot}
              settings={settings}
              focusSignal={focusSignal}
              onSettingsChange={updateSettings}
              onEndProcess={askEndProcess}
              onEndApp={askEndApp}
              onNotice={(text, ok) => setResult({ ok, text })}
            />
          )}
          {snapshot && tab === "tips" && (
            <Tips tips={tips} onAction={handleTipAction} />
          )}
          {snapshot && status && (
            <Fixes
              hidden={tab !== "fixes"}
              snapshot={snapshot}
              status={status}
              runAction={runAction}
              requestConfirm={setConfirm}
              requestAdmin={setAdmin}
              onChooseProcess={() => setTab("processes")}
              onRestartExplorer={askRestartExplorer}
            />
          )}
          {snapshot && settings && tab === "settings" && (
            <SettingsPanel
              settings={settings}
              snapshot={snapshot}
              onChange={updateSettings}
              onNotice={(text, ok) => setResult({ ok, text })}
            />
          )}
        </div>
      </main>

      {confirm && (
        <ConfirmDialog
          request={confirm}
          onClose={() => setConfirm(null)}
          onFinished={(ok, text) => {
            setConfirm(null);
            setResult({ ok, text });
            void refreshStatus();
            if (!ok && /access denied/i.test(text)) {
              setAdmin({
                title: "Windows refused this action",
                reason: `${text} Restart Quadton Doctor with administrator rights and try again.`,
              });
            }
          }}
        />
      )}

      {admin && (
        <AdminDialog
          request={admin}
          onClose={() => setAdmin(null)}
          onFinished={(ok, text) => {
            setAdmin(null);
            setResult({ ok, text });
          }}
        />
      )}
    </div>
  );
}

function formatBytes(value: number): string {
  if (!Number.isFinite(value) || value <= 0) {
    return "0 MB";
  }
  const mb = value / 1_048_576;
  return mb >= 1024 ? `${(mb / 1024).toFixed(1)} GB` : `${Math.round(mb)} MB`;
}
