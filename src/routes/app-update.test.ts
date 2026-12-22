import { fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import { flushSync } from "svelte";
import { beforeEach, expect, test, vi } from "vitest";
import { idleAppUpdate, startAppUpdate, watchAppUpdate, type AppUpdateStatus } from "$lib/app-update";
import * as api from "$lib/api";
import Page from "./+page.svelte";

vi.mock("$lib/app-version", async (original) => ({
  ...await original<typeof import("$lib/app-version")>(),
  readAppVersion: vi.fn(async () => "1.1.1"),
}));
vi.mock("$lib/app-update", async (original) => ({
  ...await original<typeof import("$lib/app-update")>(),
  watchAppUpdate: vi.fn(),
  startAppUpdate: vi.fn(),
}));
vi.mock("$lib/api", () => ({
  onFileDrop: vi.fn(async () => () => {}),
  chooseZip: vi.fn(async () => "test.zip"),
  releases: vi.fn(async () => []),
  install: vi.fn(() => new Promise(() => {})),
  flashZip: vi.fn(() => new Promise(() => {})),
  onInstallEvent: vi.fn(async () => () => {}),
  onQuitAsked: vi.fn(async () => () => {}),
}));

const available: AppUpdateStatus = { ...idleAppUpdate, phase: "available", version: "1.2.0" };
let nativeStatus: AppUpdateStatus;
let report: (status: AppUpdateStatus) => void;

function publish(status: AppUpdateStatus) {
  nativeStatus = status;
  report(status);
}
const updateAction = /Click to Update and restart/;
const action = () => screen.queryByRole("button", { name: updateAction });
const findAction = () => screen.findByRole("button", { name: updateAction });
const checklistButton = () => screen.getByRole("button", { name: "I have everything" });
const modifiers = { shiftKey: true, metaKey: true };

async function tickChecklist() {
  for (const box of screen.getAllByRole("checkbox")) await fireEvent.click(box);
}

beforeEach(() => {
  vi.resetAllMocks();
  nativeStatus = available;
  vi.mocked(watchAppUpdate).mockImplementation((receive) => {
    report = receive;
    receive(nativeStatus);
    return () => {};
  });
  vi.mocked(startAppUpdate).mockImplementation(async () => {
    publish({ ...available, phase: "downloading", attempt: nativeStatus.attempt + 1 });
  });
});

test("defers the result during setup and remembers it when returning to the checklist", async () => {
  nativeStatus = { ...idleAppUpdate, phase: "checking" };
  render(Page);
  expect(action()).toBeNull();
  await fireEvent.click(checklistButton().parentElement!, modifiers);
  publish(available);
  await Promise.resolve();
  expect(action()).toBeNull();
  await fireEvent.click(screen.getByRole("button", { name: /back/i }));
  expect(await findAction()).toBeInTheDocument();
});

test("reserves the flow synchronously and shows native update progress", async () => {
  render(Page);
  const button = await findAction();
  expect(button).toHaveAccessibleName("v1.2.0 available! You are on v1.1.1. Click to Update and restart");
  expect(screen.queryByText("v1.1.1")).toBeNull();
  const next = checklistButton();
  await tickChecklist();

  button.click();
  button.click();
  next.dispatchEvent(new MouseEvent("click", { bubbles: true, ...modifiers }));
  next.dispatchEvent(new MouseEvent("click", { bubbles: true }));
  flushSync();
  expect(checklistButton()).toBeDisabled();
  expect(startAppUpdate).toHaveBeenCalledOnce();
  expect(api.install).not.toHaveBeenCalled();
  expect(api.flashZip).not.toHaveBeenCalled();
  publish({ ...nativeStatus, progress: 40 });
  expect(await screen.findByText(/Downloading update… 40%/)).toBeInTheDocument();
  publish({ ...nativeStatus, phase: "restarting" });
  expect(await screen.findByText("Restarting…")).toBeInTheDocument();
});

test("installation failure offers a retry and restores normal navigation", async () => {
  render(Page);
  await fireEvent.click(await findAction());
  publish({ ...available, attempt: 1, failed: true });
  expect(await screen.findByRole("alert")).toHaveTextContent(/try again/i);
  expect(action()).toBeEnabled();
  await fireEvent.click(action()!);
  expect(startAppUpdate).toHaveBeenCalledTimes(2);
  publish({ ...available, attempt: 2, failed: true });
  await tickChecklist();
  await fireEvent.click(checklistButton());
  expect(screen.getByRole("button", { name: "Install on my Y2" })).toBeInTheDocument();
  expect(action()).toBeNull();
});

test("failed relaunch gives reopen guidance and discards the install action", async () => {
  render(Page);
  const button = await findAction();
  await fireEvent.click(button);
  publish({ ...idleAppUpdate, phase: "reopen", attempt: 1 });
  expect(await screen.findByRole("alert")).toHaveTextContent("Reopen the app to finish updating.");
  expect(action()).toBeNull();
  await fireEvent.click(button);
  expect(startAppUpdate).toHaveBeenCalledOnce();
});

test("blocks the hidden ROM door while a desktop update is reserved", async () => {
  render(Page);
  (await findAction()).click();
  await fireEvent.click(checklistButton().parentElement!, modifiers);
  expect(screen.queryByRole("button", { name: "Install this ROM" })).toBeNull();
  expect(api.flashZip).not.toHaveBeenCalled();
});

test.each(["normal", "selected firmware", "test ROM"])(
  "preserves version and defers the app update through %s installation and completion",
  async (path) => {
    nativeStatus = { ...idleAppUpdate, phase: "checking" };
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

    publish(available);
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
  },
);

test("a reloaded checklist hides the offer while native Y2 work owns the session", async () => {
  const { unmount } = render(Page);
  await findAction();
  publish({ ...available, y2Running: true });
  unmount();
  render(Page);
  expect(await screen.findByText("Y2 installation in progress…")).toBeInTheDocument();
  expect(action()).toBeNull();
  publish(available);
  expect(await findAction()).toBeInTheDocument();
});

test("a reloaded checklist keeps navigation disabled during a native app update", async () => {
  const { unmount } = render(Page);
  await fireEvent.click(await findAction());
  unmount();
  render(Page);
  await tickChecklist();
  expect(checklistButton()).toBeDisabled();
  expect(action()).toBeNull();
  expect(await screen.findByText("Downloading update…")).toBeInTheDocument();
  publish({ ...available, attempt: 1, failed: true });
  expect(await findAction()).toBeEnabled();
});
