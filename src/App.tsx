import { useCallback, useEffect, useRef, useState } from "react";

import * as api from "./api";
import AdminDialog from "./components/AdminDialog";
import ConfirmDialog from "./components/ConfirmDialog";
import Fixes from "./components/Fixes";
import Overview from "./components/Overview";
import Processes from "./components/Processes";
import SettingsPanel from "./components/Settings";
import Tips from "./components/Tips";
import { errorText } from "./format";
import { buildReport } from "./report";
import type {
  AdminRequest,
  ConfirmRequest,
  RunResult,
  Settings,
  Snapshot,
  Status,
  TipAction,
  UpdateInfo,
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

const WIPE_MS = 340;

/** A downward colour wipe for a theme change. Never on start, never if reduced motion is on. */
function animateThemeChange(dark: boolean) {
  const root = document.documentElement;
  if (window.matchMedia("(prefers-reduced-motion: reduce)").matches) {
    return;
  }
  root.classList.remove("theme-animating");
  root.dataset.wipe = dark ? "dark" : "light";
  // Read a layout value so the class re-add restarts the animation.
  void root.offsetWidth;
  root.classList.add("theme-animating");
  window.setTimeout(() => root.classList.remove("theme-animating"), WIPE_MS);
}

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
  const [update, setUpdate] = useState<UpdateInfo | null>(null);

  // The last snapshot, read by the before-and-after measurement.
  const snapshotRef = useRef<Snapshot | null>(null);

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
  const firstTheme = useRef(true);
  useEffect(() => {
    if (!settings) {
      return;
    }
    const media = window.matchMedia("(prefers-color-scheme: dark)");
    const apply = () => {
      const dark =
        settings.theme === "dark" ||
        (settings.theme === "system" && media.matches);
      const next = dark ? "dark" : "light";
      const current = document.documentElement.dataset.theme;
      if (current === next) {
        return;
      }
      if (!firstTheme.current) {
        animateThemeChange(dark);
      }
      document.documentElement.dataset.theme = next;
    };
    apply();
    firstTheme.current = false;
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
          snapshotRef.current = next;
          setSnapshot(next);
          setLiveError(null);
        }
      } catch (error) {
        if (!cancelled) {
          setLiveError(errorText(error));
        }
      }
    };
    // No timer runs while the window is hidden or monitoring is paused: the
    // app asks for nothing, so it costs nothing. Showing the window again
    // starts one fresh reading at once, then the normal rate.
    let timer: number | null = null;
    const start = () => {
      if (timer !== null || settings.paused) {
        return;
      }
      void tick();
      timer = window.setInterval(tick, settings.refresh_ms);
    };
    const stop = () => {
      if (timer !== null) {
        window.clearInterval(timer);
        timer = null;
      }
    };
    const onVisibility = () => {
      if (document.hidden) {
        stop();
      } else {
        start();
      }
    };
    if (!document.hidden) {
      start();
    }
    document.addEventListener("visibilitychange", onVisibility);
    return () => {
      cancelled = true;
      stop();
      document.removeEventListener("visibilitychange", onVisibility);
    };
  }, [settings]);

  // One quiet update check per start, at most once a day, silent on any failure.
  useEffect(() => {
    if (!settings?.update_check) {
      return;
    }
    let cancelled = false;
    api
      .checkUpdate()
      .then((info) => {
        if (!cancelled) {
          setUpdate(info);
        }
      })
      .catch(() => {
        // Offline or refused: say nothing.
      });
    return () => {
      cancelled = true;
    };
  }, [settings?.update_check]);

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
      snapshotRef.current = fresh;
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

  /**
   * Take the reading, run the fix, take the reading again, and add the short
   * result line. Both readings come from the same snapshot code.
   */
  const measured = useCallback(
    async (run: () => Promise<RunResult>): Promise<RunResult> => {
      const before = snapshotRef.current;
      const outcome = await run();
      let after: Snapshot | null = null;
      try {
        after = await api.getSnapshot();
        snapshotRef.current = after;
        setSnapshot(after);
      } catch {
        // Keep the words; numbers are optional.
      }
      if (!before || !after) {
        return outcome;
      }
      try {
        const report = await api.describeFix(before, after, outcome.freed ?? null);
        if (!report.measured) {
          return outcome;
        }
        return { ...outcome, text: `${outcome.text} ${report.line}` };
      } catch {
        return outcome;
      }
    },
    [],
  );

  const runAction = useCallback(
    async (run: () => Promise<RunResult>) => {
      try {
        const outcome = await measured(run);
        setResult({ ok: true, text: outcome.text });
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
    [measured, refreshStatus],
  );

  const askEndProcess = useCallback(
    (pid: number, name: string, appLabel: string) => {
      setConfirm({
        title: `End ${name}?`,
        body: `This closes ${appLabel}. Anything ${name} has not saved will be lost.`,
        detail: [`Process: ${name}`, `PID: ${pid}`, `App: ${appLabel}`],
        confirmLabel: "End task",
        danger: true,
        run: () =>
          measured(async () => ({
            text: await api.endProcess(pid, name),
          })),
      });
    },
    [measured],
  );

  const askEndApp = useCallback(
    (app: string, label: string, names: string[]) => {
      const count = names.length;
      setConfirm({
        title: `End all of ${label}?`,
        body: `This closes ${count} ${count === 1 ? "process" : "processes"} that belong to ${label}. Unsaved work in these processes will be lost.`,
        detail: names.slice(0, 10),
        confirmLabel: count === 1 ? "End 1 process" : `End ${count} processes`,
        danger: true,
        run: () =>
          measured(async () => {
            const group = await api.endApp(app);
            const failures = group.failures.length
              ? ` ${group.failures.length} could not be ended. ${group.failures[0]}`
              : "";
            return {
              text: `Ended ${group.ended} of ${group.total} ${label} processes.${failures}`,
            };
          }),
      });
    },
    [measured],
  );

  const askRestartExplorer = useCallback(() => {
    setConfirm({
      title: "Restart Explorer?",
      body: "Windows restarts the desktop and taskbar. The taskbar will blink for a few seconds. Open apps keep running.",
      detail: ["Fix: Restart Explorer", "Effect: the taskbar and desktop icons restart"],
      confirmLabel: "Restart Explorer",
      run: () =>
        measured(async () => ({ text: await api.restartExplorer() })),
    });
  }, [measured]);

  const copyReport = useCallback(async () => {
    const current = snapshotRef.current;
    if (!current) {
      return;
    }
    try {
      await api.copySummary(buildReport(current));
      setResult({ ok: true, text: "Full report copied to the clipboard." });
    } catch (error) {
      setResult({ ok: false, text: errorText(error) });
    }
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
          void runAction(async () => ({
            text: await api.openStartupSettings(),
          }));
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
          <p>Works offline. The only network call is an optional update check.</p>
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
            {update && (
              <p className="update-line">
                Version {update.version} is available.{" "}
                <button
                  type="button"
                  className="link"
                  onClick={() => void api.openRelease(update.url).catch(() => undefined)}
                >
                  See what is new
                </button>
              </p>
            )}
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
            <Overview
              snapshot={snapshot}
              onOpen={setTab}
              onCopyReport={() => void copyReport()}
            />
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
