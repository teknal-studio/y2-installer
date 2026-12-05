import { beforeEach, describe, expect, test, vi } from "vitest";
import { render, screen, waitFor, within } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";

import type { Failure, InstallEvent } from "./api";

vi.mock("./api", () => ({
  install: vi.fn(),
  onInstallEvent: vi.fn(),
  quitBusy: vi.fn(),
  onQuitAsked: vi.fn(),
  quitAnyway: vi.fn(),
}));

import * as api from "./api";
import Done from "./Done.svelte";
import Installing from "./Installing.svelte";

const install = vi.mocked(api.install);
const onInstallEvent = vi.mocked(api.onInstallEvent);
const quitBusy = vi.mocked(api.quitBusy);
const onQuitAsked = vi.mocked(api.onQuitAsked);
const quitAnyway = vi.mocked(api.quitAnyway);

const MINE = "data:image/png;base64,MINE";

const FIRMWARE = "Getting the firmware";
const BUILD = "Building your ROM";
const LOGO = "Adding your logo";
const CONNECT = "Take the card out, turn the Y2 off, then plug it in";
const FLASH = "Installing on your Y2";

const NOT_SEEN: Failure = {
  title: "We couldn't see your Y2",
  body: "Check that it's turned off, that the cable is the one that came with it, and try another USB port.",
  can_retry: true,
};

/** What the app would send. */
let say: (event: InstallEvent) => void;
let askToQuit: () => void;
let stopped: string[];

beforeEach(() => {
  vi.resetAllMocks();
  stopped = [];
  say = () => {
    throw new Error("nothing is listening to the install");
  };
  askToQuit = () => {
    throw new Error("nothing is listening for quit");
  };
  onInstallEvent.mockImplementation(async (handler) => {
    say = handler;
    return () => stopped.push("install");
  });
  onQuitAsked.mockImplementation(async (handler) => {
    askToQuit = handler;
    return () => stopped.push("quit");
  });
  // an install that is still going
  install.mockReturnValue(new Promise(() => {}));
  quitBusy.mockResolvedValue();
  quitAnyway.mockResolvedValue();
});

/** Render the installing screen and wait until the install was asked for. */
async function start(logo: string | null = null, preview: string | null = null) {
  const view = render(Installing, { logo, preview });
  await waitFor(() => expect(install).toHaveBeenCalled());
  return view;
}

const line = (title: string) => screen.getByText(title).closest("li") as HTMLLIElement;
const state = (title: string) => line(title).dataset.state;
const bar = (title: string) => within(line(title)).queryByRole("progressbar");

describe("the installing screen", () => {
  test("starts_the_install_only_once_it_is_listening", async () => {
    let listening = false;
    onInstallEvent.mockImplementation(async (handler) => {
      await new Promise((r) => setTimeout(r, 5));
      listening = true;
      say = handler;
      return () => {};
    });
    install.mockImplementation(() => {
      expect(listening).toBe(true);
      return new Promise(() => {});
    });
    await start("/somewhere/mine.png", MINE);
    expect(install).toHaveBeenCalledExactlyOnceWith("/somewhere/mine.png");
  });

  test("lines_tick_off_as_events_arrive", async () => {
    await start();
    expect(install).toHaveBeenCalledExactlyOnceWith(null);
    for (const title of [FIRMWARE, BUILD, CONNECT, FLASH]) expect(state(title)).toBe("waiting");

    say({ type: "started", data: "firmware" });
    await waitFor(() => expect(state(FIRMWARE)).toBe("running"));
    say({ type: "progress", data: ["firmware", 40] });
    await waitFor(() => expect(bar(FIRMWARE)).toHaveAttribute("aria-valuenow", "40"));
    expect(state(BUILD)).toBe("waiting");

    say({ type: "done", data: "firmware" });
    say({ type: "started", data: "build" });
    await waitFor(() => expect(state(BUILD)).toBe("running"));
    expect(state(FIRMWARE)).toBe("done");
    expect(bar(FIRMWARE)).toBeNull();

    say({ type: "done", data: "build" });
    say({ type: "started", data: "connect" });
    await waitFor(() => expect(state(CONNECT)).toBe("running"));
    say({ type: "done", data: "connect" });
    say({ type: "started", data: "flash" });
    say({ type: "progress", data: ["flash", 12] });
    await waitFor(() => expect(bar(FLASH)).toHaveAttribute("aria-valuenow", "12"));
    expect(state(CONNECT)).toBe("done");
    expect(state(FLASH)).toBe("running");
  });

  test("building_shows_as_busy_not_as_a_bar", async () => {
    // its progress sits at 0 and jumps to 100: a bar would look stuck
    await start();
    say({ type: "started", data: "build" });
    say({ type: "progress", data: ["build", 0] });
    await waitFor(() => expect(state(BUILD)).toBe("running"));
    expect(bar(BUILD)).toBeNull();
  });

  test("logo_line_only_shows_with_a_custom_logo", async () => {
    const ours = await start();
    expect(screen.queryByText(LOGO)).toBeNull();
    expect((screen.getByTestId("y2-logo") as HTMLImageElement).alt).toBe("TEKNAL STUDIO");
    ours.unmount();

    install.mockClear();
    await start("/somewhere/mine.png", MINE);
    expect(state(LOGO)).toBe("waiting");
    const order = screen.getAllByRole("listitem").map((li) => li.querySelector("b")?.textContent);
    expect(order).toEqual([FIRMWARE, BUILD, LOGO, CONNECT, FLASH]);
    // and the Y2 goes on showing it
    expect((screen.getByTestId("y2-logo") as HTMLImageElement).src).toBe(MINE);
  });

  test("says_to_leave_it_plugged_in_only_while_it_is_being_written", async () => {
    await start();
    const leave = "Leave the Y2 plugged in.";
    say({ type: "started", data: "connect" });
    await waitFor(() => expect(state(CONNECT)).toBe("running"));
    expect(screen.queryByText(leave)).toBeNull();
    say({ type: "done", data: "connect" });
    say({ type: "started", data: "flash" });
    expect(await screen.findByText(leave)).toBeInTheDocument();
  });

  test("busy_event_shows_names_and_the_quit_button", async () => {
    const user = userEvent.setup();
    await start();
    say({
      type: "busy",
      data: [
        { name: "rekordbox", pid: 10 },
        { name: "PioneerDJ USB helper", pid: 11 },
        { name: "rekordbox", pid: 12 },
      ],
    });
    const dialog = await screen.findByRole("alertdialog");
    // each program named once
    expect(dialog).toHaveTextContent(
      "These can stop your Mac from seeing the Y2: rekordbox, PioneerDJ USB helper. Quit them?",
    );
    expect(quitBusy).not.toHaveBeenCalled();
    await user.click(within(dialog).getByRole("button", { name: "Quit them and continue" }));
    expect(quitBusy).toHaveBeenCalledOnce();
    await waitFor(() => expect(screen.queryByRole("alertdialog")).toBeNull());
  });

  test("failed_event_shows_its_title_body_and_try_again", async () => {
    const user = userEvent.setup();
    await start("/somewhere/mine.png", MINE);
    say({ type: "started", data: "firmware" });
    say({ type: "done", data: "firmware" });
    say({ type: "started", data: "connect" });
    say({ type: "failed", data: NOT_SEEN });

    const alert = await screen.findByRole("alert");
    expect(alert).toHaveTextContent(NOT_SEEN.title);
    expect(alert).toHaveTextContent(NOT_SEEN.body);
    expect(screen.queryByText(CONNECT)).toBeNull();

    // again, from the top, with the same logo
    await user.click(screen.getByRole("button", { name: "Try again" }));
    await waitFor(() => expect(install).toHaveBeenCalledTimes(2));
    expect(install).toHaveBeenLastCalledWith("/somewhere/mine.png");
    expect(screen.queryByRole("alert")).toBeNull();
    expect(state(FIRMWARE)).toBe("waiting");
    expect(state(CONNECT)).toBe("waiting");
  });

  test("a_refused_install_shows_its_failure_even_with_no_event", async () => {
    install.mockRejectedValue(NOT_SEEN);
    render(Installing, { logo: null, preview: null });
    expect(await screen.findByRole("alert")).toHaveTextContent(NOT_SEEN.title);
  });

  test("a_failure_closes_the_busy_question", async () => {
    await start();
    say({ type: "busy", data: [{ name: "rekordbox", pid: 10 }] });
    await screen.findByRole("alertdialog");
    say({ type: "failed", data: NOT_SEEN });
    await screen.findByRole("alert");
    expect(screen.queryByRole("alertdialog")).toBeNull();
  });

  test("no_retry_failures_have_no_try_again", async () => {
    await start();
    say({
      type: "failed",
      data: {
        title: "This app is out of date",
        body: "Download the newest TEKNAL STUDIO Y2 Updater to continue.",
        can_retry: false,
      },
    });
    const alert = await screen.findByRole("alert");
    expect(alert).toHaveTextContent("This app is out of date");
    expect(alert).toHaveTextContent("Download the newest TEKNAL STUDIO Y2 Updater to continue.");
    expect(screen.queryByRole("button", { name: "Try again" })).toBeNull();
  });

  test("finished_shows_the_done_screen", async () => {
    await start("/somewhere/mine.png", MINE);
    say({ type: "done", data: "flash" });
    say({ type: "finished" });
    expect(
      await screen.findByText(
        "Unplug the Y2, press the pinhole once with your paperclip, then turn it on. The first start takes a few minutes.",
      ),
    ).toBeInTheDocument();
    expect(screen.getByText("Now put your card in.")).toBeInTheDocument();
    expect(screen.queryByText(FLASH)).toBeNull();
    expect((screen.getByTestId("y2-logo") as HTMLImageElement).src).toBe(MINE);
  });

  test("quitting_while_the_y2_is_written_asks_first", async () => {
    const user = userEvent.setup();
    await start();
    await waitFor(() => expect(onQuitAsked).toHaveBeenCalled());
    askToQuit();
    let dialog = await screen.findByRole("alertdialog");
    expect(dialog).toHaveTextContent(
      "Your Y2 is being written. Quitting now can leave it unable to start.",
    );
    // the safe answer is the one already under the user's finger
    expect(within(dialog).getByRole("button", { name: "Keep going" })).toHaveFocus();
    await user.click(within(dialog).getByRole("button", { name: "Keep going" }));
    expect(screen.queryByRole("alertdialog")).toBeNull();
    expect(quitAnyway).not.toHaveBeenCalled();

    askToQuit();
    dialog = await screen.findByRole("alertdialog");
    await user.click(within(dialog).getByRole("button", { name: "Quit anyway" }));
    expect(quitAnyway).toHaveBeenCalledOnce();
  });

  test("stops_listening_when_it_goes_away", async () => {
    const view = await start();
    await waitFor(() => expect(onQuitAsked).toHaveBeenCalled());
    view.unmount();
    await waitFor(() => expect(stopped.sort()).toEqual(["install", "quit"]));
  });
});

describe("the done screen", () => {
  test("says_what_to_do_next_in_order", () => {
    render(Done, { preview: null });
    const steps = screen.getAllByRole("listitem").map((li) => li.textContent?.trim());
    expect(steps).toEqual([
      "Unplug the Y2, press the pinhole once with your paperclip, then turn it on. The first start takes a few minutes.",
      "Now put your card in.",
    ]);
    expect((screen.getByTestId("y2-logo") as HTMLImageElement).alt).toBe("TEKNAL STUDIO");
  });
});
