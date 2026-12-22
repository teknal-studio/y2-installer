import { invoke, isTauri } from "@tauri-apps/api/core";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { idleAppUpdate, startAppUpdate, watchAppUpdate } from "./app-update";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn(), isTauri: vi.fn() }));

beforeEach(() => {
  vi.resetAllMocks();
  vi.useFakeTimers();
  vi.mocked(isTauri).mockReturnValue(true);
});

afterEach(() => vi.useRealTimers());

test("skips native IPC in browser previews", () => {
  vi.mocked(isTauri).mockReturnValue(false);
  const status = vi.fn();
  watchAppUpdate(status)();
  expect(status).toHaveBeenCalledWith(idleAppUpdate);
  expect(invoke).not.toHaveBeenCalled();
});

test("a new webview observes the existing native update without starting another", async () => {
  const downloading = { ...idleAppUpdate, phase: "downloading", progress: 30 };
  vi.mocked(invoke).mockResolvedValue(downloading);
  const first = vi.fn();
  const second = vi.fn();
  const stop = watchAppUpdate(first);
  stop();
  const stopSecond = watchAppUpdate(second);
  await vi.advanceTimersByTimeAsync(250);
  expect(first).not.toHaveBeenCalled();
  expect(second).toHaveBeenLastCalledWith(downloading);
  expect(vi.mocked(invoke).mock.calls.every(([name]) => name === "app_update_status")).toBe(true);
  stopSecond();
  const reads = vi.mocked(invoke).mock.calls.length;
  await vi.advanceTimersByTimeAsync(250);
  expect(invoke).toHaveBeenCalledTimes(reads);
});

test("leaves the checklist usable when native status is initially unavailable", async () => {
  vi.mocked(invoke).mockRejectedValueOnce(new Error());
  const status = vi.fn();
  const stop = watchAppUpdate(status);
  await vi.advanceTimersByTimeAsync(0);
  expect(status).toHaveBeenCalledWith(idleAppUpdate);
  stop();
});

test("requests a native update and propagates a refused reservation", async () => {
  const error = new Error("Installer is busy");
  vi.mocked(invoke).mockRejectedValue(error);
  await expect(startAppUpdate()).rejects.toBe(error);
  expect(invoke).toHaveBeenCalledWith("start_app_update");
});
