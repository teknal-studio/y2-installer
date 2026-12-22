import { fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import { flushSync } from "svelte";
import { beforeEach, expect, test, vi } from "vitest";
import { checkAppUpdate, restartApp } from "$lib/app-update";
import * as api from "$lib/api";
import type { AppUpdate } from "$lib/app-update";
import Page from "./+page.svelte";

vi.mock("$lib/app-version", async (original) => ({
  ...await original<typeof import("$lib/app-version")>(),
  readAppVersion: vi.fn(async () => "1.1.1"),
}));
vi.mock("$lib/app-update", () => ({ checkAppUpdate: vi.fn(), restartApp: vi.fn() }));
vi.mock("$lib/api", () => ({
  onFileDrop: vi.fn(async () => () => {}),
  chooseZip: vi.fn(async () => "test.zip"),
  releases: vi.fn(async () => []),
  install: vi.fn(() => new Promise(() => {})),
  flashZip: vi.fn(() => new Promise(() => {})),
  onInstallEvent: vi.fn(async () => () => {}),
  onQuitAsked: vi.fn(async () => () => {}),
}));

const update = { version: "1.2.0", install: vi.fn<AppUpdate["install"]>(), close: vi.fn(async () => {}) };
const action = () => screen.queryByRole("button", { name: "Update & Restart" });
const findAction = () => screen.findByRole("button", { name: "Update & Restart" });
const checklistButton = () => screen.getByRole("button", { name: "I have everything" });
const modifiers = { shiftKey: true, metaKey: true };

async function tickChecklist() {
  for (const box of screen.getAllByRole("checkbox")) await fireEvent.click(box);
}

beforeEach(() => {
  vi.resetAllMocks();
  vi.mocked(checkAppUpdate).mockResolvedValue(update);
});

test("defers the result during setup and remembers it when returning to the checklist", async () => {
  let finish!: (value: AppUpdate) => void;
  vi.mocked(checkAppUpdate).mockReturnValue(new Promise((resolve) => (finish = resolve)));
  render(Page);
  expect(action()).toBeNull();
  await fireEvent.click(checklistButton().parentElement!, modifiers);
  finish(update);
  await Promise.resolve();
  expect(action()).toBeNull();
  await fireEvent.click(screen.getByRole("button", { name: /back/i }));
  expect(await findAction()).toBeInTheDocument();
  expect(checkAppUpdate).toHaveBeenCalledOnce();
});

test("reserves the flow synchronously and restarts only after installation", async () => {
  let finish!: () => void;
  update.install.mockReturnValue(new Promise((resolve) => (finish = resolve)));
  render(Page);
  const button = await findAction();
  const next = checklistButton();
  await tickChecklist();

  button.click();
  button.click();
  next.dispatchEvent(new MouseEvent("click", { bubbles: true, ...modifiers }));
  next.dispatchEvent(new MouseEvent("click", { bubbles: true }));
  flushSync();
  expect(checklistButton()).toBeDisabled();
  expect(update.install).toHaveBeenCalledOnce();
  expect(api.install).not.toHaveBeenCalled();
  expect(api.flashZip).not.toHaveBeenCalled();
  expect(restartApp).not.toHaveBeenCalled();
  finish();
  await waitFor(() => expect(restartApp).toHaveBeenCalledOnce());
  expect(update.close).toHaveBeenCalledOnce();
});

test("installation failure offers a retry and restores normal navigation", async () => {
  update.install.mockRejectedValueOnce(new Error());
  render(Page);
  await fireEvent.click(await findAction());
  expect(await screen.findByRole("alert")).toHaveTextContent(/try again/i);
  expect(action()).toBeEnabled();
  await tickChecklist();
  await fireEvent.click(checklistButton());
  expect(screen.getByRole("button", { name: "Install on my Y2" })).toBeInTheDocument();
  expect(action()).toBeNull();
  expect(restartApp).not.toHaveBeenCalled();
});

test("failed relaunch gives reopen guidance and discards the install action", async () => {
  update.install.mockResolvedValueOnce(undefined);
  vi.mocked(restartApp).mockRejectedValueOnce(new Error());
  render(Page);
  const button = await findAction();
  await fireEvent.click(button);
  expect(await screen.findByRole("alert")).toHaveTextContent("Reopen the app to finish updating.");
  expect(action()).toBeNull();
  await fireEvent.click(button);
  expect(update.install).toHaveBeenCalledOnce();
});

test("blocks the hidden ROM door while a desktop update is reserved", async () => {
  update.install.mockReturnValue(new Promise(() => {}));
  render(Page);
  (await findAction()).click();
  await fireEvent.click(checklistButton().parentElement!, modifiers);
  expect(screen.queryByRole("button", { name: "Install this ROM" })).toBeNull();
  expect(api.flashZip).not.toHaveBeenCalled();
});

test.each(["normal", "selected firmware", "test ROM"])(
  "preserves version and defers the app update through %s installation and completion",
  async (path) => {
    let finishCheck!: (value: AppUpdate) => void;
    vi.mocked(checkAppUpdate).mockReturnValue(new Promise((resolve) => (finishCheck = resolve)));
    vi.mocked(api.releases).mockResolvedValue([{
      tag: "v3.0.0",
      name: "Firmware",
      published: "2026-01-01",
      prerelease: false,
      latest: true,
    }]);
    render(Page);
    expect(await screen.findByText("v1.1.1")).toBeInTheDocument();

    if (path === "test ROM") {
      await fireEvent.click(checklistButton().parentElement!, modifiers);
      await fireEvent.click(screen.getByRole("button", { name: /drop a rom/i }));
      await fireEvent.click(screen.getByRole("button", { name: "Install this ROM" }));
      await waitFor(() => expect(api.flashZip).toHaveBeenCalledWith("test.zip"));
    } else {
      await tickChecklist();
      if (path === "selected firmware") {
        await fireEvent.click(checklistButton(), modifiers);
        await fireEvent.click(await screen.findByRole("button", { name: /v3\.0\.0/ }));
      } else {
        await fireEvent.click(checklistButton());
      }
      await fireEvent.click(screen.getByRole("button", { name: "Install on my Y2" }));
      await waitFor(() => expect(api.install).toHaveBeenCalledWith(null, path === "normal" ? null : "v3.0.0"));
    }

    finishCheck(update);
    await Promise.resolve();
    expect(screen.getByText("v1.1.1")).toBeInTheDocument();
    expect(action()).toBeNull();
    vi.mocked(api.onInstallEvent).mock.calls[0][0]({ type: "finished" });
    expect(await screen.findByRole("button", { name: "Flash another device" })).toBeInTheDocument();
    expect(screen.getByText("v1.1.1")).toBeInTheDocument();
    expect(action()).toBeNull();

    await fireEvent.click(screen.getByRole("button", { name: "Flash another device" }));
    if (path !== "normal") await fireEvent.click(screen.getByRole("button", { name: "Back" }));
    expect(await findAction()).toBeInTheDocument();
    expect(checkAppUpdate).toHaveBeenCalledOnce();
  },
);

test("releases an update returned after the route unmounts", async () => {
  let finish!: (value: AppUpdate) => void;
  vi.mocked(checkAppUpdate).mockReturnValue(new Promise((resolve) => (finish = resolve)));
  const { unmount } = render(Page);
  unmount();
  finish(update);
  await waitFor(() => expect(update.close).toHaveBeenCalledOnce());
});
