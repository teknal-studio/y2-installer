// What the screens ask the app to do. The only file that talks to Tauri.

import { invoke } from "@tauri-apps/api/core";

/** What the user is told when something can't be done. */
export type Failure = { title: string; body: string; can_retry: boolean; release_help?: boolean };

/** The parts of an install, in order. All but `connect` are lines on the installing screen. */
export type Step = "firmware" | "build" | "logo" | "connect" | "flash";

/** A program that can keep the Mac from seeing the Y2. */
export type BusyProgram = { name: string; pid: number };

/** What the app says while it installs. */
export type InstallEvent =
  | { type: "started"; data: Step }
  /** 0 to 100 within the step */
  | { type: "progress"; data: [Step, number] }
  | { type: "done"; data: Step }
  /** the install waits here for `quitBusy` */
  | { type: "busy"; data: BusyProgram[] }
  /** the ROM is ready; the install waits here for `playerReady` */
  | { type: "ready" }
  | { type: "finished" }
  | { type: "failed"; data: Failure };

/** Listen to the Tauri event `name`. Resolves to "stop listening". */
async function listenTo<T>(name: string, handler: (payload: T) => void): Promise<() => void> {
  try {
    const { listen } = await import("@tauri-apps/api/event");
    return await listen<T>(name, (event) => handler(event.payload));
  } catch {
    // not inside the app (a browser preview): nothing to listen to
    return () => {};
  }
}

/** A published version of the firmware. */
export type Release = {
  tag: string;
  /** its title, or its tag if it has none */
  name: string;
  /** when it was published (ISO 8601), or "" */
  published: string;
  prerelease: boolean;
  /** the one an ordinary install gets */
  latest: boolean;
};

/**
 * Install on the Y2, with the user's logo file or (null) ours: the version
 * with this tag, or (null) the latest. How it goes arrives through
 * `onInstallEvent`; this rejects with the `Failure` it ended in, if it did.
 */
export function install(logo: string | null, tag: string | null): Promise<void> {
  return invoke<void>("install", { logo, tag });
}

/**
 * Write a ready-to-flash ROM zip to the Y2, exactly as it is. Reported the
 * way `install` is.
 */
export function flashZip(path: string): Promise<void> {
  return invoke<void>("flash_zip", { path });
}

/** The versions that can be installed, newest first. */
export function releases(): Promise<Release[]> {
  return invoke<Release[]>("releases");
}

export function onInstallEvent(handler: (event: InstallEvent) => void): Promise<() => void> {
  return listenTo("install-event", handler);
}

/** The user agreed to quit the programs a `busy` event named. */
export function quitBusy(): Promise<void> {
  return invoke<void>("quit_busy");
}

/** The user took the card out and turned the Y2 off, after a `ready` event. */
export function playerReady(): Promise<void> {
  return invoke<void>("player_ready");
}

/** Open TEKNAL's tip page in the user's browser. The app knows the address. */
export function openTipPage(): Promise<void> {
  return invoke<void>("open_tip_page");
}

/** Open TEKNAL's Instagram in the user's browser. The app knows the address. */
export function openInstagram(): Promise<void> {
  return invoke<void>("open_instagram");
}

export function openReleasePage(): Promise<void> {
  return invoke<void>("open_release_page");
}

/** The user tried to quit while the Y2 is being written. */
export function onQuitAsked(handler: () => void): Promise<() => void> {
  return listenTo<unknown>("quit-asked", () => handler());
}

/** The user was warned and wants to quit all the same. */
export function quitAnyway(): Promise<void> {
  return invoke<void>("quit_anyway");
}

/**
 * Can this image be the boot logo? Resolves to a picture of it as the Y2
 * will show it (a data URL); rejects with a `Failure` that says why not.
 */
export function checkLogo(path: string): Promise<string> {
  return invoke<string>("check_logo", { path });
}

/** Ask for a file of one of these kinds. Resolves to its path, or null if cancelled. */
async function chooseFile(name: string, extensions: string[]): Promise<string | null> {
  const { open } = await import("@tauri-apps/plugin-dialog");
  const picked = await open({
    multiple: false,
    directory: false,
    filters: [{ name, extensions }],
  });
  return typeof picked === "string" ? picked : null;
}

/** Ask for an image file. Resolves to its path, or null if cancelled. */
export function chooseLogo(): Promise<string | null> {
  return chooseFile("Images", ["png", "jpg", "jpeg", "webp"]);
}

/** Ask for a ROM zip. Resolves to its path, or null if cancelled. */
export function chooseZip(): Promise<string | null> {
  return chooseFile("ROM zip", ["zip"]);
}

export type DropHandlers = {
  /** A file is being held over the window, or no longer is. */
  over: (held: boolean) => void;
  /** A file was let go of over the window. */
  drop: (path: string) => void;
};

/** Listen for a file dragged onto the window. Resolves to "stop listening". */
export async function onFileDrop(handlers: DropHandlers): Promise<() => void> {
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
