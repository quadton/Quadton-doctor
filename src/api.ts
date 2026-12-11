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

export const getSnapshot = () => invoke<Snapshot>("get_snapshot");

export const getStatus = () => invoke<Status>("get_status");

export const getSettings = () => invoke<Settings>("get_settings");

export const saveSettings = (settings: Settings) =>
  invoke<Settings>("save_settings", { settings });

export const setPaused = (paused: boolean) =>
  invoke<void>("set_paused", { paused });

export const getDiagnostics = () => invoke<string>("get_diagnostics");

export const copySummary = (text: string) =>
  invoke<void>("copy_summary", { text });

/**
 * The backend refuses a destructive command unless the exact target was just
 * confirmed here. The confirm dialog is the only caller.
 */
const confirmed = async <T>(
  action: string,
  target: string,
  run: () => Promise<T>,
): Promise<T> => {
  await invoke<void>("confirm_action", { action, target });
  return run();
};

export const endProcess = (pid: number, name: string) =>
  confirmed("end_process", String(pid), () =>
    invoke<string>("end_process", { pid, name }),
  );

export const endApp = (app: string) =>
  confirmed("end_app", app, () => invoke<GroupEnd>("end_app", { app }));

export const scanTemp = () => invoke<TempScan>("scan_temp");

export const cleanTemp = () =>
  confirmed("clean_temp", "temp", () => invoke<TempCleanResult>("clean_temp"));

export const openStartupSettings = () => invoke<string>("open_startup_settings");

export const setPowerPlan = (plan: "high" | "balanced") =>
  invoke<PowerInfo>("set_power_plan", { plan });

export const restartExplorer = () =>
  confirmed("restart_explorer", "explorer", () =>
    invoke<string>("restart_explorer"),
  );

export const relaunchAsAdmin = () => invoke<string>("relaunch_as_admin");

/** Icons and publishers, keyed by the lowercase exe path. */
export const getAppDetails = (paths: string[]) =>
  invoke<Record<string, AppDetails>>("get_app_details", { paths });

/** Both readings are whole snapshots, so the diff uses the same code twice. */
export const describeFix = (
  before: Snapshot,
  after: Snapshot,
  freed: number | null,
) => invoke<FixReport>("describe_fix", { before, after, freed });

export const checkUpdate = () => invoke<UpdateInfo | null>("check_update");

export const openRelease = (url: string) =>
  invoke<void>("open_release", { url });
