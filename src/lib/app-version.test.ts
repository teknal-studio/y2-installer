import { render, screen, fireEvent } from "@testing-library/svelte";
import { beforeEach, expect, test, vi } from "vitest";
import { getVersion } from "@tauri-apps/api/app";

import Page from "../routes/+page.svelte";
import { readAppVersion } from "./app-version";

vi.mock("@tauri-apps/api/app", () => ({ getVersion: vi.fn() }));
vi.mock("./app-update", async (original) => {
  const actual = await original<typeof import("./app-update")>();
  return {
    ...actual,
    watchAppUpdate: (receive: (status: typeof actual.idleAppUpdate) => void) => {
      receive(actual.idleAppUpdate);
      return () => {};
    },
  };
});
vi.mock("./api", () => ({ onFileDrop: vi.fn(async () => () => {}) }));

beforeEach(() => vi.resetAllMocks());

test("reads native app metadata and tolerates unavailable metadata", async () => {
  vi.mocked(getVersion).mockResolvedValueOnce("1.1.1").mockRejectedValueOnce(new Error());
  await expect(readAppVersion()).resolves.toBe("1.1.1");
  await expect(readAppVersion()).resolves.toBeNull();
});

async function continueToLogo() {
  for (const box of screen.getAllByRole("checkbox")) await fireEvent.click(box);
  await fireEvent.click(screen.getByRole("button", { name: "I have everything" }));
  expect(screen.getByRole("button", { name: "Install on my Y2" })).toBeInTheDocument();
}

test("shares the installed version across checklist navigation with one native read", async () => {
  vi.mocked(getVersion).mockResolvedValue("1.1.1");
  render(Page);
  expect(await screen.findByText("v1.1.1")).toBeInTheDocument();
  await continueToLogo();
  expect(screen.getByText("v1.1.1")).toBeInTheDocument();
  expect(getVersion).toHaveBeenCalledOnce();
});

test("the checklist remains usable when metadata is unavailable", async () => {
  vi.mocked(getVersion).mockRejectedValue(new Error());
  render(Page);
  await continueToLogo();
  expect(screen.queryByText(/^v\d/)).toBeNull();
});
