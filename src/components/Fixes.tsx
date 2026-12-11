import { useState } from "react";

import * as api from "../api";
import { bytes, errorText } from "../format";
import type {
  AdminRequest,
  ConfirmRequest,
  FixInfo,
  RunResult,
  Snapshot,
  Status,
  TempScan,
} from "../types";

interface Props {
  hidden: boolean;
  snapshot: Snapshot;
  status: Status;
  runAction: (run: () => Promise<RunResult>) => Promise<void>;
  requestConfirm: (request: ConfirmRequest) => void;
  requestAdmin: (request: AdminRequest) => void;
  onChooseProcess: () => void;
  onRestartExplorer: () => void;
}

export default function Fixes({
  hidden,
  snapshot,
  status,
  runAction,
  requestConfirm,
  requestAdmin,
  onChooseProcess,
  onRestartExplorer,
}: Props) {
  const [scan, setScan] = useState<TempScan | null>(null);
  const [scanning, setScanning] = useState(false);
  const [scanNote, setScanNote] = useState<string | null>(null);

  if (hidden) {
    return null;
  }

  const fix = (id: string): FixInfo | undefined =>
    status.fixes.find((entry) => entry.id === id);

  const scanNow = async () => {
    setScanning(true);
    setScanNote(null);
    try {
      const next = await api.scanTemp();
      setScan(next);
      setScanNote(
        next.file_count === 0
          ? "Nothing to clean. There are no old temporary files right now."
          : `Found ${next.file_count} files. Nothing has been deleted yet.`,
      );
    } catch (error) {
      setScanNote(errorText(error));
    } finally {
      setScanning(false);
    }
  };

  const confirmClean = () => {
    if (!scan) {
      return;
    }
    const current = scan;
    requestConfirm({
      title: "Delete temporary files?",
      body: `This deletes ${bytes(current.bytes)} in ${current.file_count} files from the folders below. It cannot be undone. Files that are in use are skipped.`,
      detail: current.folders.map(
        (folder) => `${folder.path} — ${folder.files} files, ${bytes(folder.bytes)}`,
      ),
      confirmLabel: `Delete ${bytes(current.bytes)}`,
      danger: true,
      run: async () => {
        const result = await api.cleanTemp();
        setScan(null);
        const skipped = result.skipped
          ? ` Skipped ${result.skipped} files that were in use.`
          : "";
        return {
          text: `Deleted ${result.deleted} files.${skipped}`,
          freed: result.bytes_freed,
        };
      },
    });
  };

  const changePower = (plan: "high" | "balanced") => {
    const target = plan === "high" ? fix("power_high") : fix("power_balanced");
    if (target?.needs_admin) {
      requestAdmin({
        title: "Changing the power plan needs administrator rights",
        reason:
          "Windows protects the power plan, so Quadton Doctor must run as administrator to change it. Restart it with administrator rights, then press this button again.",
      });
      return;
    }
    void runAction(async () => {
      const info = await api.setPowerPlan(plan);
      // A power plan has no number to compare, so this result stays in words.
      return { text: `Power plan is now ${info.active ?? "changed"}.` };
    });
  };

  const openStartup = () => {
    void runAction(async () => ({ text: await api.openStartupSettings() }));
  };

  const activePlan = status.power.active ?? "not available";

  return (
    <div className="fixes">
      {!status.is_admin && (
        <div className="notice">
          Quadton Doctor is running without administrator rights. Fixes marked{" "}
          <span className="badge">needs admin</span> explain why and offer to restart with
          rights. Windows will ask you first; nothing is bypassed.
        </div>
      )}

      <div className="fix-grid">
        <section className="fix-card">
          <div className="fix-head">
            <h2>Clear temporary files</h2>
            <Badge fix={fix("clean_temp")} />
          </div>
          <p>
            Temporary files are leftovers that apps forgot to remove. They take space but are
            safe to delete. Quadton Doctor lists them first, then deletes only that list.
          </p>
          {scan ? (
            <div className="scan-result">
              <div className="scan-total">
                {bytes(scan.bytes)}
                <span>
                  {" "}
                  in {scan.file_count} files
                </span>
              </div>
              <ul className="scan-folders">
                {scan.folders.map((folder) => (
                  <li key={folder.path}>
                    <span className="path">{folder.path}</span>
                    <span>
                      {folder.files} files · {bytes(folder.bytes)}
                    </span>
                  </li>
                ))}
              </ul>
              {scan.sample_paths.length > 0 && (
                <details className="scan-sample">
                  <summary>Show a sample of what will be deleted</summary>
                  <ul>
                    {scan.sample_paths.map((path) => (
                      <li key={path}>{path}</li>
                    ))}
                  </ul>
                </details>
              )}
              <div className="row">
                <button
                  type="button"
                  className="button danger"
                  onClick={confirmClean}
                  disabled={scan.file_count === 0}
                >
                  Delete these files
                </button>
                <button type="button" className="button ghost" onClick={() => void scanNow()}>
                  Scan again
                </button>
              </div>
            </div>
          ) : (
            <button
              type="button"
              className="button primary"
              onClick={() => void scanNow()}
              disabled={scanning}
            >
              {scanning ? "Scanning…" : "Scan temporary files"}
            </button>
          )}
          {scanNote && <p className="fix-note">{scanNote}</p>}
        </section>

        <section className="fix-card">
          <div className="fix-head">
            <h2>Startup apps</h2>
            <Badge fix={fix("startup")} />
          </div>
          <p>
            Apps that start with Windows use memory before you do anything. Quadton Doctor
            opens the Windows page where you can turn them off. It does not change them for
            you.
          </p>
          <p className="fix-note">
            {snapshot.startup.count === null
              ? "Windows did not report the startup list."
              : `${snapshot.startup.count} startup apps are registered right now.`}
          </p>
          {snapshot.startup.names.length > 0 && (
            <details className="startup-list">
              <summary>Show the names ({snapshot.startup.names.length})</summary>
              <ul>
                {snapshot.startup.names.slice(0, 40).map((name) => (
                  <li key={name}>{name}</li>
                ))}
              </ul>
              <p className="card-note">
                This list is read only. Quadton Doctor never turns an app off by itself.
              </p>
            </details>
          )}
          <button type="button" className="button primary" onClick={openStartup}>
            Open Windows startup settings
          </button>
        </section>

        <section className="fix-card">
          <div className="fix-head">
            <h2>Power plan</h2>
          </div>
          <p>
            High performance stops Windows from slowing the processor to save power. It uses
            more battery. Balanced is the normal choice.
          </p>
          <p className="fix-note">
            Active now: <strong>{activePlan}</strong>
          </p>
          <div className="row">
            <button
              type="button"
              className="button primary"
              onClick={() => changePower("high")}
              disabled={status.power.is_high}
            >
              {status.power.is_high ? "High performance is active" : "Use High performance"}
              {fix("power_high")?.needs_admin && <span className="badge">needs admin</span>}
            </button>
            <button
              type="button"
              className="button ghost"
              onClick={() => changePower("balanced")}
              disabled={status.power.is_balanced}
            >
              {status.power.is_balanced ? "Balanced is active" : "Use Balanced"}
              {fix("power_balanced")?.needs_admin && <span className="badge">needs admin</span>}
            </button>
          </div>
        </section>

        <section className="fix-card">
          <div className="fix-head">
            <h2>Restart Explorer</h2>
            <Badge fix={fix("restart_explorer")} />
          </div>
          <p>
            Use this if the taskbar is stuck or icons stop responding. Windows restarts the
            desktop. The taskbar blinks for a few seconds. Your open apps stay open.
          </p>
          <button type="button" className="button primary" onClick={onRestartExplorer}>
            Restart Explorer
          </button>
        </section>

        <section className="fix-card">
          <div className="fix-head">
            <h2>End a task</h2>
            <Badge fix={fix("end_task")} />
          </div>
          <p>
            Pick any running program on the Processes page and end it. Quadton Doctor always
            asks you to confirm and names the program first.
          </p>
          <button type="button" className="button primary" onClick={onChooseProcess}>
            Choose a process
          </button>
        </section>
      </div>
    </div>
  );
}

function Badge({ fix }: { fix: FixInfo | undefined }) {
  if (!fix?.needs_admin) {
    return null;
  }
  return <span className="badge">needs admin</span>;
}
