import { useCallback, useEffect, useState } from "react";

import * as api from "./api";
import AdminDialog from "./components/AdminDialog";
import ConfirmDialog from "./components/ConfirmDialog";
import Fixes from "./components/Fixes";
import Overview from "./components/Overview";
import Processes from "./components/Processes";
import Tips from "./components/Tips";
import { errorText } from "./format";
import type {
  AdminRequest,
  ConfirmRequest,
  Snapshot,
  Status,
  TipAction,
} from "./types";

export type Tab = "overview" | "processes" | "tips" | "fixes";

interface ResultMessage {
  ok: boolean;
  text: string;
}

const TITLES: Record<Tab, string> = {
  overview: "Overview",
  processes: "Processes",
  tips: "What needs attention",
  fixes: "Fixes",
};

const SUBTITLES: Record<Tab, string> = {
  overview: "A live look at this PC, in plain English.",
  processes: "Every running app, sorted the way you need.",
  tips: "Found on this PC, from the numbers above. No internet, no AI.",
  fixes: "Nothing changes until you press a button and confirm.",
};

export default function App() {
  const [tab, setTab] = useState<Tab>("overview");
  const [snapshot, setSnapshot] = useState<Snapshot | null>(null);
  const [status, setStatus] = useState<Status | null>(null);
  const [liveError, setLiveError] = useState<string | null>(null);
  const [confirm, setConfirm] = useState<ConfirmRequest | null>(null);
  const [admin, setAdmin] = useState<AdminRequest | null>(null);
  const [result, setResult] = useState<ResultMessage | null>(null);

  useEffect(() => {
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
    const timer = window.setInterval(tick, 1000);
    return () => {
      cancelled = true;
      window.clearInterval(timer);
    };
  }, []);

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

  const tips = snapshot?.tips ?? [];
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
            +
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
          <div className={`health${important > 0 ? " warn" : ""}`}>
            <span className="health-dot" aria-hidden="true" />
            {snapshot ? health : "Reading this PC…"}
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
          {snapshot && tab === "processes" && (
            <Processes
              snapshot={snapshot}
              onEndProcess={askEndProcess}
              onEndApp={askEndApp}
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
