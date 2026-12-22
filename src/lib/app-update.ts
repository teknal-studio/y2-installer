import { invoke, isTauri } from "@tauri-apps/api/core";

export interface AppUpdateStatus {
  phase: "idle" | "checking" | "available" | "downloading" | "installing" | "restarting" | "reopen";
  version: string | null;
  progress: number | null;
  failed: boolean;
  attempt: number;
  y2Running: boolean;
}

export const idleAppUpdate: AppUpdateStatus = {
  phase: "idle",
  version: null,
  progress: null,
  failed: false,
  attempt: 0,
  y2Running: false,
};

export function watchAppUpdate(onStatus: (status: AppUpdateStatus) => void): () => void {
  if (!isTauri()) {
    onStatus(idleAppUpdate);
    return () => {};
  }

  let stopped = false;
  let receivedStatus = false;
  let timer: ReturnType<typeof setTimeout>;
  async function refresh() {
    try {
      const status = await invoke<AppUpdateStatus>("app_update_status");
      receivedStatus = true;
      if (!stopped) onStatus(status);
    } catch {
      if (!stopped && !receivedStatus) onStatus(idleAppUpdate);
    }
    if (!stopped) timer = setTimeout(refresh, 250);
  }
  void refresh();
  return () => {
    stopped = true;
    clearTimeout(timer);
  };
}

export function startAppUpdate(): Promise<void> {
  return invoke("start_app_update");
}
