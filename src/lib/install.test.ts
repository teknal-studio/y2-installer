import { beforeEach, describe, expect, test, vi } from "vitest";
import { fireEvent, render, screen, waitFor, within } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";

import type { Failure, InstallEvent } from "./api";

vi.mock("./api", () => ({
  install: vi.fn(),
  flashZip: vi.fn(),
  onInstallEvent: vi.fn(),
  quitBusy: vi.fn(),
  playerReady: vi.fn(),
  openTipPage: vi.fn(),
  openInstagram: vi.fn(),
  openReleasePage: vi.fn(),
  onQuitAsked: vi.fn(),
  quitAnyway: vi.fn(),
}));

import * as api from "./api";
import Done from "./Done.svelte";
import Installing from "./Installing.svelte";

const install = vi.mocked(api.install);
const flashZip = vi.mocked(api.flashZip);
const onInstallEvent = vi.mocked(api.onInstallEvent);
const quitBusy = vi.mocked(api.quitBusy);
const playerReady = vi.mocked(api.playerReady);
const openTipPage = vi.mocked(api.openTipPage);
const openInstagram = vi.mocked(api.openInstagram);
const onQuitAsked = vi.mocked(api.onQuitAsked);
const quitAnyway = vi.mocked(api.quitAnyway);

const MINE = "data:image/png;base64,MINE";

const FIRMWARE = "Getting the firmware";
const BUILD = "Building your ROM";
const LOGO = "Adding your logo";

const CARD = "Remove the microSD card if one is inserted";
const NO_CARD = "My device does not have an SD card in it";
const POWER = "Make sure the device is turned off";
const HOLD = 'Hold the small bottom button on the right side until it says "Powering off".';
const IS_OFF = "My device is powered off";
const CABLE = "Connect the device with a USB-C cable";
const LOOKING = "Waiting for your Y2…";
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
  flashZip.mockReturnValue(new Promise(() => {}));
  quitBusy.mockResolvedValue();
  playerReady.mockResolvedValue();
  openTipPage.mockResolvedValue();
  openInstagram.mockResolvedValue();
  quitAnyway.mockResolvedValue();
});

/** Render the installing screen and wait until the install was asked for. */
async function start(
  logo: string | null = null,
  preview: string | null = null,
  onAgain: () => void = () => {},
) {
  const view = render(Installing, { logo, preview, onAgain });
  await waitFor(() => expect(install).toHaveBeenCalled());
  return view;
}

const line = (title: string) => screen.getByText(title).closest("li") as HTMLLIElement;
const state = (title: string) => line(title).dataset.state;
const bar = (title: string) => within(line(title)).queryByRole("progressbar");

describe("the hidden doors' installs", () => {
  test("a_tag_is_passed_to_the_install", async () => {
    render(Installing, { logo: "/mine.png", preview: MINE, tag: "v1.1.1", onAgain: () => {} });
    await waitFor(() => expect(install).toHaveBeenCalledExactlyOnceWith("/mine.png", "v1.1.1"));
    expect(flashZip).not.toHaveBeenCalled();
  });

  test("a_zip_is_flashed_not_installed", async () => {
    render(Installing, { logo: null, preview: null, zip: "/out/rom_y2.zip", onAgain: () => {} });
    await waitFor(() => expect(flashZip).toHaveBeenCalledExactlyOnceWith("/out/rom_y2.zip"));
    expect(install).not.toHaveBeenCalled();
    // two lines: no firmware to get, no logo to add
    expect(screen.getAllByRole("listitem").map((li) => li.textContent?.trim())).toEqual([
      "Unpacking your ROM",
      FLASH,
    ]);
    expect(screen.queryByText(FIRMWARE)).toBeNull();
    expect(screen.queryByText(BUILD)).toBeNull();
  });

  test("a_zip_goes_through_the_same_steps_to_the_y2", async () => {
    const user = userEvent.setup();
    render(Installing, { logo: null, preview: null, zip: "/out/rom_y2.zip", onAgain: () => {} });
    await waitFor(() => expect(flashZip).toHaveBeenCalled());
    say({ type: "started", data: "build" });
    await waitFor(() => expect(state("Unpacking your ROM")).toBe("running"));
    say({ type: "done", data: "build" });
    say({ type: "ready" });
    await user.click(await screen.findByRole("button", { name: NO_CARD }));
    await user.click(await screen.findByRole("button", { name: IS_OFF }));
    expect(playerReady).toHaveBeenCalledOnce();
    expect(await screen.findByText(LOOKING)).toBeInTheDocument();
  });

  test("a_zip_that_cannot_be_used_offers_the_way_back", async () => {
    const user = userEvent.setup();
    const onAgain = vi.fn();
    render(Installing, { logo: null, preview: null, zip: "/out/notes.zip", onAgain });
    await waitFor(() => expect(flashZip).toHaveBeenCalled());
    say({
      type: "failed",
      data: { title: "We can't use that zip", body: "It isn't a zip file.", can_retry: false },
    });
    expect(await screen.findByText("We can't use that zip")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Try again" })).toBeNull();
    await user.click(screen.getByRole("button", { name: "Back" }));
    expect(onAgain).toHaveBeenCalledOnce();
  });

  test("a_picked_version_that_fails_offers_the_way_back_too", async () => {
    const user = userEvent.setup();
    const onAgain = vi.fn();
    render(Installing, { logo: null, preview: null, tag: "v0.0.1", onAgain });
    await waitFor(() => expect(install).toHaveBeenCalled());
    say({ type: "failed", data: NOT_SEEN });
    await user.click(await screen.findByRole("button", { name: "Back" }));
    expect(onAgain).toHaveBeenCalledOnce();
  });

  test("an_ordinary_install_that_fails_has_no_back", async () => {
    await start();
    say({ type: "failed", data: NOT_SEEN });
    await screen.findByRole("button", { name: "Try again" });
    expect(screen.queryByRole("button", { name: "Back" })).toBeNull();
  });

  test("trying_a_zip_again_flashes_the_zip_again", async () => {
    const user = userEvent.setup();
    render(Installing, { logo: null, preview: null, zip: "/out/rom_y2.zip", onAgain: () => {} });
    await waitFor(() => expect(flashZip).toHaveBeenCalledTimes(1));
    say({ type: "failed", data: NOT_SEEN });
    await user.click(await screen.findByRole("button", { name: "Try again" }));
    expect(flashZip).toHaveBeenCalledTimes(2);
    expect(install).not.toHaveBeenCalled();
  });
});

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
    expect(install).toHaveBeenCalledExactlyOnceWith("/somewhere/mine.png", null);
  });

  test("lines_tick_off_as_events_arrive", async () => {
    await start();
    expect(install).toHaveBeenCalledExactlyOnceWith(null, null);
    for (const title of [FIRMWARE, BUILD, FLASH]) expect(state(title)).toBe("waiting");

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
    say({ type: "done", data: "connect" });
    say({ type: "started", data: "flash" });
    say({ type: "progress", data: ["flash", 12] });
    await waitFor(() => expect(bar(FLASH)).toHaveAttribute("aria-valuenow", "12"));
    expect(state(BUILD)).toBe("done");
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
    expect(order).toEqual([FIRMWARE, BUILD, LOGO, FLASH]);
    // and the Y2 goes on showing it
    expect((screen.getByTestId("y2-logo") as HTMLImageElement).src).toBe(MINE);
  });

  test("says_to_leave_it_plugged_in_only_while_it_is_being_written", async () => {
    await start();
    const leave = "Leave the Y2 plugged in.";
    say({ type: "started", data: "build" });
    await waitFor(() => expect(state(BUILD)).toBe("running"));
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
    expect(screen.queryByText(FIRMWARE)).toBeNull();

    // again, from the top, with the same logo
    await user.click(screen.getByRole("button", { name: "Try again" }));
    await waitFor(() => expect(install).toHaveBeenCalledTimes(2));
    expect(install).toHaveBeenLastCalledWith("/somewhere/mine.png", null);
    expect(screen.queryByRole("alert")).toBeNull();
    expect(state(FIRMWARE)).toBe("waiting");
    expect(state(FLASH)).toBe("waiting");
  });

  test("a_refused_install_shows_its_failure_even_with_no_event", async () => {
    install.mockRejectedValue(NOT_SEEN);
    render(Installing, { logo: null, preview: null, onAgain: () => {} });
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

  test("flash_another_device_on_the_done_screen_asks_to_start_again", async () => {
    const user = userEvent.setup();
    const onAgain = vi.fn();
    await start(null, null, onAgain);
    say({ type: "finished" });
    await user.click(await screen.findByRole("button", { name: "Flash another device" }));
    expect(onAgain).toHaveBeenCalledOnce();
  });

  test("quitting_while_the_y2_is_written_asks_first", async () => {
    const user = userEvent.setup();
    await start();
    await waitFor(() => expect(onQuitAsked).toHaveBeenCalled());
    askToQuit();
    let dialog = await screen.findByRole("alertdialog");
    expect(dialog).toHaveTextContent("Your Y2 is being written.");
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

  test("a USB setup failure links to the releases page", async () => {
    const user = userEvent.setup();
    await start();
    say({
      type: "failed",
      data: {
        title: "Windows couldn't open your Y2",
        body: "Check the Windows USB setup instructions on the release page.",
        can_retry: true,
        release_help: true,
      },
    });
    await user.click(await screen.findByRole("button", { name: "Open GitHub Releases" }));
    expect(api.openReleasePage).toHaveBeenCalledOnce();
  });

  test("stops_listening_when_it_goes_away", async () => {
    const view = await start();
    await waitFor(() => expect(onQuitAsked).toHaveBeenCalled());
    view.unmount();
    await waitFor(() => expect(stopped.sort()).toEqual(["install", "quit"]));
  });
});

describe("getting the Y2 ready", () => {
  const heading = (name: string) => screen.queryByRole("heading", { name });
  const button = (name: string) => screen.getByRole("button", { name });
  const picture = () => (screen.getByTestId("y2") as HTMLElement).dataset.show;

  /** The ROM is built and the app waits for the user. */
  async function ready() {
    await start();
    say({ type: "started", data: "firmware" });
    say({ type: "done", data: "firmware" });
    say({ type: "started", data: "build" });
    say({ type: "done", data: "build" });
    say({ type: "ready" });
    await waitFor(() => expect(heading(CARD)).toBeInTheDocument());
  }

  test("the_list_never_has_a_connect_line", async () => {
    await start();
    expect(screen.queryByText(/plug it in/)).toBeNull();
    expect(state(FLASH)).toBe("waiting");
    expect(picture()).toBe("logo");
  });

  test("ready_shows_the_card_step_in_place_of_the_list", async () => {
    await ready();
    expect(button(NO_CARD)).toBeEnabled();
    expect(screen.queryByText(FIRMWARE)).toBeNull();
    expect(screen.queryByText(FLASH)).toBeNull();
    expect(picture()).toBe("card");
  });

  test("the_first_button_shows_the_power_step_and_sends_nothing", async () => {
    const user = userEvent.setup();
    await ready();
    await user.click(button(NO_CARD));
    expect(heading(POWER)).toBeInTheDocument();
    expect(screen.getByText(HOLD)).toBeInTheDocument();
    expect(button(IS_OFF)).toBeEnabled();
    expect(heading(CARD)).toBeNull();
    expect(playerReady).not.toHaveBeenCalled();
    expect(picture()).toBe("power");
  });

  test("the_second_button_sends_the_go_ahead_once_and_shows_the_cable_step", async () => {
    const user = userEvent.setup();
    await ready();
    await user.click(button(NO_CARD));
    // a hurried double click
    await user.dblClick(button(IS_OFF));
    expect(playerReady).toHaveBeenCalledOnce();
    expect(heading(CABLE)).toBeInTheDocument();
    expect(screen.getByText(LOOKING)).toBeInTheDocument();
    expect(screen.queryAllByRole("button")).toEqual([]);
    expect(picture()).toBe("cable");
  });

  // The two buttons sit in the same place, so the second click of a double
  // click on the first lands on the second.
  test("a_double_click_on_the_first_button_does_not_skip_the_power_step", async () => {
    const user = userEvent.setup();
    await ready();
    await user.click(button(NO_CARD));
    await fireEvent.click(button(IS_OFF), { detail: 2 });
    expect(playerReady).not.toHaveBeenCalled();
    expect(heading(POWER)).toBeInTheDocument();
    // a click of its own counts
    await fireEvent.click(button(IS_OFF), { detail: 1 });
    expect(playerReady).toHaveBeenCalledOnce();
    expect(heading(CABLE)).toBeInTheDocument();
  });

  // The install waits on these steps, so a screen reader has to be told.
  test("each_step_takes_the_focus_and_waiting_is_a_status", async () => {
    const user = userEvent.setup();
    await ready();
    expect(heading(CARD)).toHaveFocus();
    await user.click(button(NO_CARD));
    await waitFor(() => expect(heading(POWER)).toHaveFocus());
    await user.click(button(IS_OFF));
    await waitFor(() => expect(heading(CABLE)).toHaveFocus());
    expect(screen.getByRole("status")).toHaveTextContent(LOOKING);
  });

  test("the_list_comes_back_when_the_y2_is_found", async () => {
    const user = userEvent.setup();
    await ready();
    await user.click(button(NO_CARD));
    await user.click(button(IS_OFF));
    // it was plugged in already: found at once
    say({ type: "started", data: "connect" });
    say({ type: "done", data: "connect" });
    say({ type: "started", data: "flash" });
    say({ type: "progress", data: ["flash", 40] });
    await waitFor(() => expect(bar(FLASH)).toHaveAttribute("aria-valuenow", "40"));
    expect(state(FLASH)).toBe("running");
    expect(state(BUILD)).toBe("done");
    expect(heading(CABLE)).toBeNull();
    expect(picture()).toBe("logo");
  });

  test("the_cable_step_stays_while_the_app_looks_for_the_y2", async () => {
    const user = userEvent.setup();
    await ready();
    await user.click(button(NO_CARD));
    await user.click(button(IS_OFF));
    say({ type: "started", data: "connect" });
    await Promise.resolve();
    expect(heading(CABLE)).toBeInTheDocument();
    expect(picture()).toBe("cable");
  });

  test("a_failure_during_the_cable_step_shows_the_failure", async () => {
    const user = userEvent.setup();
    await ready();
    await user.click(button(NO_CARD));
    await user.click(button(IS_OFF));
    say({ type: "started", data: "connect" });
    say({ type: "failed", data: NOT_SEEN });
    expect(await screen.findByRole("alert")).toHaveTextContent(NOT_SEEN.title);
    expect(heading(CABLE)).toBeNull();
    expect(button("Try again")).toBeEnabled();
    expect(picture()).toBe("logo");
  });

  test("try_again_goes_through_the_steps_again", async () => {
    const user = userEvent.setup();
    await ready();
    await user.click(button(NO_CARD));
    await user.click(button(IS_OFF));
    say({ type: "failed", data: NOT_SEEN });
    await user.click(await screen.findByRole("button", { name: "Try again" }));
    await waitFor(() => expect(install).toHaveBeenCalledTimes(2));
    // the list first, then the steps from the first one
    expect(state(FIRMWARE)).toBe("waiting");
    say({ type: "ready" });
    await waitFor(() => expect(heading(CARD)).toBeInTheDocument());
    expect(heading(CABLE)).toBeNull();
    expect(playerReady).toHaveBeenCalledOnce();
  });

  test("the_busy_question_can_sit_over_a_step", async () => {
    const user = userEvent.setup();
    await ready();
    say({ type: "busy", data: [{ name: "rekordbox", pid: 10 }] });
    const dialog = await screen.findByRole("alertdialog");
    await user.click(within(dialog).getByRole("button", { name: "Quit them and continue" }));
    await waitFor(() => expect(screen.queryByRole("alertdialog")).toBeNull());
    expect(heading(CARD)).toBeInTheDocument();
    expect(button(NO_CARD)).toBeEnabled();
  });
});

describe("the done screen", () => {
  const CARD_TIP =
    "Make sure your microSD card is fully rekordbox compatible. Export your library as if it were your USB stick to play a gig somewhere.";
  const WHEEL_TIP = "Clockwise motion on the click wheel to go down. Counter-clockwise to go up.";
  const HOLD_TIP =
    "Hold the back/menu button for 3 seconds to turn on HOLD mode and stop any accidental button presses.";
  const names = () => screen.getAllByRole("button").map((b) => b.textContent?.trim());
  const press = (name: string) => screen.getByRole("button", { name });
  const picture = () => screen.getByTestId("y2").dataset.show;

  test("offers_the_walkthrough_a_coffee_and_another_device", async () => {
    const user = userEvent.setup();
    const onAgain = vi.fn();
    render(Done, { preview: null, onAgain });
    expect(names()).toEqual(["How to use your Y2", "Buy TEKNAL a coffee", "Flash another device"]);

    await user.click(press("Buy TEKNAL a coffee"));
    expect(openTipPage).toHaveBeenCalledOnce();
    expect(onAgain).not.toHaveBeenCalled();
    await user.click(press("Flash another device"));
    expect(onAgain).toHaveBeenCalledOnce();
  });

  test("the_walkthrough_goes_card_wheel_hold_one_at_a_time", async () => {
    const user = userEvent.setup();
    render(Done, { preview: null, onAgain: vi.fn() });
    await user.click(press("How to use your Y2"));
    expect(screen.getByText(CARD_TIP)).toBeInTheDocument();
    expect(screen.queryByText("Now put your card in.")).toBeNull();
    expect(names()).toEqual(["Next"]);
    expect(picture()).toBe("logo");

    await user.click(press("Next"));
    expect(screen.getByText(WHEEL_TIP)).toBeInTheDocument();
    expect(screen.queryByText(CARD_TIP)).toBeNull();
    expect(names()).toEqual(["Next"]);
    expect(picture()).toBe("wheel");

    await user.click(press("Next"));
    expect(screen.getByText(HOLD_TIP)).toBeInTheDocument();
    expect(picture()).toBe("hold");
  });

  test("the_walkthrough_ends_with_a_coffee_and_another_device", async () => {
    const user = userEvent.setup();
    const onAgain = vi.fn();
    render(Done, { preview: null, onAgain });
    await user.click(press("How to use your Y2"));
    await user.click(press("Next"));
    await user.click(press("Next"));
    expect(names()).toEqual(["@DJ_TEKNAL", "Buy TEKNAL a coffee", "Flash another device"]);
    await user.click(press("Buy TEKNAL a coffee"));
    expect(openTipPage).toHaveBeenCalledOnce();
    await user.click(press("Flash another device"));
    expect(onAgain).toHaveBeenCalledOnce();
  });

  test("the_last_step_says_how_to_unlock_and_points_at_instagram", async () => {
    const user = userEvent.setup();
    render(Done, { preview: null, onAgain: vi.fn() });
    await user.click(press("How to use your Y2"));
    await user.click(press("Next"));
    expect(screen.queryByText(/Instagram/)).toBeNull();
    await user.click(press("Next"));
    expect(
      screen.getByText("Turn off HOLD mode by holding back/menu another 3 seconds."),
    ).toBeInTheDocument();
    expect(
      screen.getByText("Enjoy your new device! Yell at me on Instagram for more help."),
    ).toBeInTheDocument();
    await user.click(press("DJ_TEKNAL on Instagram"));
    expect(openInstagram).toHaveBeenCalledOnce();
    expect(openTipPage).not.toHaveBeenCalled();
  });

  test("each_walkthrough_step_takes_the_focus", async () => {
    const user = userEvent.setup();
    render(Done, { preview: null, onAgain: vi.fn() });
    await user.click(press("How to use your Y2"));
    await waitFor(() => expect(screen.getByRole("heading", { level: 2 })).toHaveFocus());
    const first = screen.getByRole("heading", { level: 2 });
    await user.click(press("Next"));
    await waitFor(() => expect(screen.getByRole("heading", { level: 2 })).toHaveFocus());
    expect(screen.getByRole("heading", { level: 2 })).not.toBe(first);
  });

  test("says_what_to_do_next_in_order", () => {
    render(Done, { preview: null, onAgain: vi.fn() });
    const steps = screen.getAllByRole("listitem").map((li) => li.textContent?.trim());
    expect(steps).toEqual([
      "Unplug the Y2, press the pinhole once with your paperclip, then turn it on. The first start takes a few minutes.",
      "Now put your card in.",
    ]);
    expect((screen.getByTestId("y2-logo") as HTMLImageElement).alt).toBe("TEKNAL STUDIO");
  });

  test("shows_the_paperclip_going_into_the_pinhole", () => {
    render(Done, { preview: null, onAgain: vi.fn() });
    expect(screen.getByTestId("y2").dataset.show).toBe("pin");
    expect(screen.getByTestId("y2-pin")).toBeInTheDocument();
  });
});
