// What the screens ask the app to do. The only file that talks to Tauri.

import { invoke } from "@tauri-apps/api/core";

/** What the user is told when something can't be done. */
export type Failure = { title: string; body: string; can_retry: boolean };

/**
 * Can this image be the boot logo? Resolves to a picture of it as the Y2
 * will show it (a data URL); rejects with a `Failure` that says why not.
 */
export function checkLogo(path: string): Promise<string> {
  return invoke<string>("check_logo", { path });
}

/** Ask for an image file. Resolves to its path, or null if cancelled. */
export async function chooseLogo(): Promise<string | null> {
  const { open } = await import("@tauri-apps/plugin-dialog");
  const picked = await open({
    multiple: false,
    directory: false,
    filters: [{ name: "Images", extensions: ["png", "jpg", "jpeg", "webp"] }],
  });
  return typeof picked === "string" ? picked : null;
}

export type DropHandlers = {
  /** A file is being held over the window, or no longer is. */
  over: (held: boolean) => void;
  /** A file was let go of over the window. */
  drop: (path: string) => void;
};

/** Listen for a file dragged onto the window. Resolves to "stop listening". */
export async function onLogoDrop(handlers: DropHandlers): Promise<() => void> {
  try {
    const { getCurrentWebview } = await import("@tauri-apps/api/webview");
    return await getCurrentWebview().onDragDropEvent((event) => {
      const kind = event.payload.type;
      if (kind === "enter" || kind === "over") {
        handlers.over(true);
      } else if (kind === "drop") {
        handlers.over(false);
        const path = event.payload.paths[0];
        if (path) handlers.drop(path);
      } else {
        handlers.over(false);
      }
    });
  } catch {
    // not inside the app (a browser preview): nothing to listen to
    return () => {};
  }
}
