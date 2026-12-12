import { invoke } from "@tauri-apps/api/core";

import type {
  AppDetails,
  FixReport,
  GroupEnd,
  PowerInfo,
  Settings,
  Snapshot,
  Status,
  TempCleanResult,
  TempScan,
  UpdateInfo,
} from "./types";

/**
 * Every backend call goes through here.
 *
 * In development the page can be opened with `?mock=1` to answer from
 * `mock.ts` instead of Tauri, so the UI can be looked at in a plain browser.
 * The mock is a dynamic import inside a branch that production builds delete,
 * so it is never part of the shipped app.
 */
async function call<T>(command: string, args?: Record<string, unknown>): Promise<T> {
  if (import.meta.env.DEV && window.location.search.includes("mock")) {
    const mock = await import("./mock");
    const answer = mock.mockCommand(command, args);
    if (answer !== null) {
      return answer as T;
    }
    // Commands with no mock answer fall through to the real backend.
  }
  return invoke<T>(command, args as never);
}

export const getSnapshot = () => call<Snapshot>("get_snapshot");

export const getStatus = () => call<Status>("get_status");

export const getSettings = () => call<Settings>("get_settings");

export const saveSettings = (settings: Settings) =>
  call<Settings>("save_settings", { settings });

export const setPaused = (paused: boolean) => call<void>("set_paused", { paused });

export const getDiagnostics = () => call<string>("get_diagnostics");

export const copySummary = (text: string) => call<void>("copy_summary", { text });

/**
 * The backend refuses a destructive command unless the exact target was just
 * confirmed here. The confirm dialog is the only caller.
 */
const confirmed = async <T>(
  action: string,
  target: string,
  run: () => Promise<T>,
): Promise<T> => {
  await call<void>("confirm_action", { action, target });
  return run();
};

export const endProcess = (pid: number, name: string) =>
  confirmed("end_process", String(pid), () => call<string>("end_process", { pid, name }));

export const endApp = (app: string) =>
  confirmed("end_app", app, () => call<GroupEnd>("end_app", { app }));

export const scanTemp = () => call<TempScan>("scan_temp");

export const cleanTemp = () =>
  confirmed("clean_temp", "temp", () => call<TempCleanResult>("clean_temp"));

export const openStartupSettings = () => call<string>("open_startup_settings");

export const setPowerPlan = (plan: "high" | "balanced") =>
  call<PowerInfo>("set_power_plan", { plan });

export const restartExplorer = () =>
  confirmed("restart_explorer", "explorer", () => call<string>("restart_explorer"));

export const relaunchAsAdmin = () => call<string>("relaunch_as_admin");

/** Icons and publishers, keyed by the lowercase exe path. */
export const getAppDetails = (paths: string[]) =>
  call<Record<string, AppDetails>>("get_app_details", { paths });

/** Both readings are whole snapshots, so the diff uses the same code twice. */
export const describeFix = (
  before: Snapshot,
  after: Snapshot,
  freed: number | null,
) => call<FixReport>("describe_fix", { before, after, freed });

export const checkUpdate = () => call<UpdateInfo | null>("check_update");

export const openRelease = (url: string) => call<void>("open_release", { url });
