import { invoke } from "@tauri-apps/api/core";

import type {
  GroupEnd,
  PowerInfo,
  Snapshot,
  Status,
  TempCleanResult,
  TempScan,
} from "./types";

export const getSnapshot = () => invoke<Snapshot>("get_snapshot");

export const getStatus = () => invoke<Status>("get_status");

export const endProcess = (pid: number, name: string) =>
  invoke<string>("end_process", { pid, name });

export const endApp = (app: string) => invoke<GroupEnd>("end_app", { app });

export const scanTemp = () => invoke<TempScan>("scan_temp");

export const cleanTemp = () => invoke<TempCleanResult>("clean_temp");

export const openStartupSettings = () => invoke<string>("open_startup_settings");

export const setPowerPlan = (plan: "high" | "balanced") =>
  invoke<PowerInfo>("set_power_plan", { plan });

export const restartExplorer = () => invoke<string>("restart_explorer");

export const relaunchAsAdmin = () => invoke<string>("relaunch_as_admin");
