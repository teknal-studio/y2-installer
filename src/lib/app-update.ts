import { invoke, isTauri } from "@tauri-apps/api/core";
import { relaunch } from "@tauri-apps/plugin-process";
import { check } from "@tauri-apps/plugin-updater";

export interface AppUpdate {
  version: string;
  install(onProgress: (percent: number | null) => void): Promise<void>;
  close(): Promise<void>;
}

export async function checkAppUpdate(): Promise<AppUpdate | null> {
  try {
    if (!isTauri() || !(await invoke<boolean>("app_update_enabled"))) return null;
    const update = await check({ timeout: 10_000 });
    if (!update) return null;

    return {
      version: update.version,
      async install(onProgress) {
        let total = 0;
        let downloaded = 0;
        await update.downloadAndInstall((message) => {
          switch (message.event) {
            case "Started":
              total = message.data.contentLength ?? 0;
              onProgress(total > 0 ? 0 : null);
              break;
            case "Progress":
              downloaded += message.data.chunkLength;
              onProgress(total > 0 ? Math.min(100, Math.floor(downloaded / total * 100)) : null);
              break;
          }
        }, { timeout: 120_000 });
      },
      close: () => update.close(),
    };
  } catch {
    return null;
  }
}

export function restartApp(): Promise<void> {
  return relaunch();
}
