import { invoke, isTauri } from "@tauri-apps/api/core";
import { relaunch } from "@tauri-apps/plugin-process";
import { check, type DownloadEvent, type Update } from "@tauri-apps/plugin-updater";
import { beforeEach, expect, test, vi } from "vitest";
import { checkAppUpdate, restartApp } from "./app-update";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn(), isTauri: vi.fn() }));
vi.mock("@tauri-apps/plugin-process", () => ({ relaunch: vi.fn() }));
vi.mock("@tauri-apps/plugin-updater", () => ({ check: vi.fn() }));

beforeEach(() => {
  vi.resetAllMocks();
  vi.mocked(isTauri).mockReturnValue(true);
  vi.mocked(invoke).mockResolvedValue(true);
});

test("skips browser previews and native builds without updater support", async () => {
  vi.mocked(isTauri).mockReturnValueOnce(false);
  await expect(checkAppUpdate()).resolves.toBeNull();
  expect(invoke).not.toHaveBeenCalled();

  vi.mocked(invoke).mockResolvedValueOnce(false);
  await expect(checkAppUpdate()).resolves.toBeNull();
  expect(check).not.toHaveBeenCalled();
});

test("uses a finite check timeout and hides an unavailable update", async () => {
  vi.mocked(check).mockResolvedValueOnce(null).mockRejectedValueOnce(new Error());
  await expect(checkAppUpdate()).resolves.toBeNull();
  await expect(checkAppUpdate()).resolves.toBeNull();
  const timeout = vi.mocked(check).mock.calls[0][0]?.timeout;
  expect(timeout).toBeGreaterThan(0);
  expect(Number.isFinite(timeout)).toBe(true);
});

test.each([
  { length: undefined, expected: [null, null, null] },
  { length: 100, expected: [0, 40, 100] },
])("reports progress for content length $length and delegates verified installation", async ({ length, expected }) => {
  const close = vi.fn();
  const downloadAndInstall = vi.fn(async (emit: (event: DownloadEvent) => void) => {
    emit({ event: "Started", data: { contentLength: length } });
    emit({ event: "Progress", data: { chunkLength: 40 } });
    emit({ event: "Progress", data: { chunkLength: 70 } });
  });
  vi.mocked(check).mockResolvedValue({ version: "1.2.0", downloadAndInstall, close } as unknown as Update);

  const update = (await checkAppUpdate())!;
  const progress = vi.fn();
  expect(update.version).toBe("1.2.0");
  await update.install(progress);
  expect(progress.mock.calls.flat()).toEqual(expected);
  await update.close();
  expect(close).toHaveBeenCalledOnce();
});

test("propagates installation failure and delegates restart", async () => {
  const failure = new Error("install failed");
  vi.mocked(check).mockResolvedValue({
    version: "1.2.0",
    downloadAndInstall: vi.fn().mockRejectedValue(failure),
  } as unknown as Update);
  await expect((await checkAppUpdate())!.install(vi.fn())).rejects.toBe(failure);
  await restartApp();
  expect(relaunch).toHaveBeenCalledOnce();
});
