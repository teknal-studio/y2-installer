import { beforeEach, describe, expect, test, vi } from "vitest";
import { fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import userEvent from "@testing-library/user-event";

import type { DropHandlers } from "./api";

vi.mock("./api", () => ({
  checkLogo: vi.fn(),
  chooseLogo: vi.fn(),
  chooseZip: vi.fn(),
  onFileDrop: vi.fn(),
  releases: vi.fn(),
}));

import * as api from "./api";
import Checklist from "./Checklist.svelte";
import LogoStep from "./LogoStep.svelte";
import TestRom from "./TestRom.svelte";
import Versions from "./Versions.svelte";
import Y2 from "./Y2.svelte";

const checkLogo = vi.mocked(api.checkLogo);
const chooseLogo = vi.mocked(api.chooseLogo);
const chooseZip = vi.mocked(api.chooseZip);
const releases = vi.mocked(api.releases);
const onFileDrop = vi.mocked(api.onFileDrop);

const MINE = "data:image/png;base64,MINE";
const OTHER = "data:image/png;base64,OTHER";

/** The picture on the drawn Y2's screen. */
function onTheY2(): HTMLImageElement {
  return screen.getByTestId("y2-logo") as HTMLImageElement;
}

let dropHandlers: DropHandlers | undefined;

beforeEach(() => {
  vi.resetAllMocks();
  dropHandlers = undefined;
  onFileDrop.mockImplementation(async (handlers) => {
    dropHandlers = handlers;
    return () => {};
  });
});

describe("the checklist", () => {
  const required = [
    "An Innioasis Y2 player",
    "A microSD card",
    "A paperclip or SIM ejector tool",
    "A USB-C cable",
  ];
  const box = (name: string) => screen.getByRole("checkbox", { name: new RegExp(`^${name}`) });
  const button = () => screen.getByRole("button", { name: "I have everything" });

  test("button_is_disabled_until_the_four_required_items_are_ticked", async () => {
    const user = userEvent.setup();
    const onDone = vi.fn();
    render(Checklist, { onDone });
    expect(button()).toBeDisabled();

    // the optional one doesn't count
    await user.click(box("Optional: your DJ logo"));
    expect(button()).toBeDisabled();

    for (const name of required.slice(0, 3)) {
      await user.click(box(name));
      expect(button()).toBeDisabled();
    }
    await user.click(button());
    expect(onDone).not.toHaveBeenCalled();

    await user.click(box(required[3]));
    expect(button()).toBeEnabled();
    await user.click(button());
    expect(onDone).toHaveBeenCalledOnce();
  });

  test("the_optional_item_is_not_needed", async () => {
    const user = userEvent.setup();
    render(Checklist, { onDone: vi.fn() });
    for (const name of required) await user.click(box(name));
    expect(box("Optional: your DJ logo")).not.toBeChecked();
    expect(button()).toBeEnabled();
  });

  test("ticking_and_unticking_updates_the_button", async () => {
    const user = userEvent.setup();
    render(Checklist, { onDone: vi.fn() });
    for (const name of required) await user.click(box(name));
    expect(button()).toBeEnabled();
    await user.click(box("A USB-C cable"));
    expect(button()).toBeDisabled();
    await user.click(box("A USB-C cable"));
    expect(button()).toBeEnabled();
  });

  test("the_boxes_work_from_the_keyboard", async () => {
    const user = userEvent.setup();
    render(Checklist, { onDone: vi.fn() });
    await user.tab();
    expect(box("An Innioasis Y2 player")).toHaveFocus();
    await user.keyboard(" ");
    expect(box("An Innioasis Y2 player")).toBeChecked();
  });

  describe("the hidden doors", () => {
    const both = { metaKey: true, shiftKey: true };
    const doors = () => ({ onDone: vi.fn(), onTestRom: vi.fn(), onVersions: vi.fn() });
    /** Where a click on the disabled button lands: it lets clicks through. */
    const aroundTheButton = () => button().parentElement as HTMLElement;

    test("shift_command_click_while_disabled_opens_the_test_rom_door", async () => {
      const on = doors();
      render(Checklist, on);
      expect(button()).toBeDisabled();
      await fireEvent.click(aroundTheButton(), both);
      expect(on.onTestRom).toHaveBeenCalledOnce();
      expect(on.onVersions).not.toHaveBeenCalled();
      expect(on.onDone).not.toHaveBeenCalled();
    });

    test("a_plain_click_while_disabled_does_nothing", async () => {
      const on = doors();
      render(Checklist, on);
      await fireEvent.click(aroundTheButton());
      await fireEvent.click(aroundTheButton(), { metaKey: true });
      await fireEvent.click(aroundTheButton(), { shiftKey: true });
      await fireEvent.click(aroundTheButton(), { ctrlKey: true, shiftKey: true });
      expect(on.onTestRom).not.toHaveBeenCalled();
      expect(on.onVersions).not.toHaveBeenCalled();
      expect(on.onDone).not.toHaveBeenCalled();
    });

    test("shift_command_click_while_enabled_opens_versions_and_not_the_logo_step", async () => {
      const user = userEvent.setup();
      const on = doors();
      render(Checklist, on);
      for (const name of required) await user.click(box(name));
      await fireEvent.click(button(), both);
      expect(on.onVersions).toHaveBeenCalledOnce();
      expect(on.onDone).not.toHaveBeenCalled();
      expect(on.onTestRom).not.toHaveBeenCalled();
    });

    test("one_modifier_is_not_enough_while_enabled", async () => {
      const user = userEvent.setup();
      const on = doors();
      render(Checklist, on);
      for (const name of required) await user.click(box(name));
      await fireEvent.click(button(), { metaKey: true });
      await fireEvent.click(button(), { shiftKey: true });
      expect(on.onDone).toHaveBeenCalledTimes(2);
      expect(on.onVersions).not.toHaveBeenCalled();
    });

    test("nothing_on_the_screen_gives_the_doors_away", () => {
      render(Checklist, doors());
      expect(screen.getAllByRole("button")).toHaveLength(1);
      expect(screen.queryByText(/zip|version|test/i)).toBeNull();
    });
  });

  test("says_what_the_card_is_for_in_bens_words", () => {
    render(Checklist, { onDone: vi.fn() });
    expect(screen.getByRole("heading", { name: "Your Crate In Your Pocket" })).toBeInTheDocument();
    expect(
      screen.getByText(
        "This card will act as if it were your USB stick plugged into club standard DJ gear. Export your library onto this card.",
      ),
    ).toBeInTheDocument();
  });
});

describe("the logo step", () => {
  const install = () => screen.getByRole("button", { name: "Install on my Y2" });
  const choose = () => screen.getByRole("button", { name: "choose a file" });

  test("starts_with_our_logo_and_no_erase_warning", () => {
    render(LogoStep, { onInstall: vi.fn() });
    expect(onTheY2().alt).toBe("TEKNAL STUDIO");
    expect(screen.queryByText(/erases/)).toBeNull();
    expect(screen.queryByRole("button", { name: "Use the TEKNAL STUDIO logo" })).toBeNull();
  });

  test("choosing_a_logo_shows_it_on_the_y2", async () => {
    const user = userEvent.setup();
    chooseLogo.mockResolvedValue("/somewhere/mine.png");
    checkLogo.mockResolvedValue(MINE);
    render(LogoStep, { onInstall: vi.fn() });
    await user.click(choose());
    await waitFor(() => expect(onTheY2().src).toBe(MINE));
    expect(checkLogo).toHaveBeenCalledWith("/somewhere/mine.png");
    expect(onTheY2().alt).toBe("Your logo");
  });

  test("dropping_a_logo_shows_it_on_the_y2", async () => {
    checkLogo.mockResolvedValue(MINE);
    render(LogoStep, { onInstall: vi.fn() });
    await waitFor(() => expect(dropHandlers).toBeDefined());
    dropHandlers!.drop("/dropped/mine.webp");
    await waitFor(() => expect(onTheY2().src).toBe(MINE));
    expect(checkLogo).toHaveBeenCalledWith("/dropped/mine.webp");
  });

  const zone = () => screen.getByRole("button", { name: /Drop your DJ logo here/ });

  test("dropzone_says_a_logo_can_be_dropped_here", () => {
    render(LogoStep, { onInstall: vi.fn() });
    expect(zone()).toHaveTextContent("Drop your DJ logo here");
    expect(zone()).toHaveTextContent("or choose a file");
    expect(zone()).toHaveTextContent("PNG, JPG or WebP · optional");
    expect(screen.getByText("Using the TEKNAL STUDIO logo.")).toBeInTheDocument();
  });

  test("clicking_the_dropzone_asks_for_a_file", async () => {
    const user = userEvent.setup();
    chooseLogo.mockResolvedValue("/somewhere/mine.png");
    checkLogo.mockResolvedValue(MINE);
    render(LogoStep, { onInstall: vi.fn() });
    await user.click(zone());
    await waitFor(() => expect(onTheY2().src).toBe(MINE));
    expect(checkLogo).toHaveBeenCalledWith("/somewhere/mine.png");
    expect(screen.getByText("Using your logo.")).toBeInTheDocument();
  });

  test("dropzone_lights_up_while_a_file_is_held", async () => {
    render(LogoStep, { onInstall: vi.fn() });
    await waitFor(() => expect(dropHandlers).toBeDefined());
    expect(zone()).toHaveAttribute("data-dropping", "false");
    dropHandlers!.over(true);
    await waitFor(() => expect(zone()).toHaveAttribute("data-dropping", "true"));
    dropHandlers!.over(false);
    await waitFor(() => expect(zone()).toHaveAttribute("data-dropping", "false"));
  });

  test("says_which_version_was_picked_and_nothing_when_none_was", () => {
    const { unmount } = render(LogoStep, { onInstall: vi.fn() });
    expect(screen.queryByText(/^Version/)).toBeNull();
    unmount();
    render(LogoStep, { onInstall: vi.fn(), version: "v1.1.1" });
    expect(screen.getByText("Version v1.1.1")).toBeInTheDocument();
  });

  test("cancelling_the_file_picker_changes_nothing", async () => {
    const user = userEvent.setup();
    chooseLogo.mockResolvedValue(null);
    render(LogoStep, { onInstall: vi.fn() });
    await user.click(choose());
    expect(checkLogo).not.toHaveBeenCalled();
    expect(onTheY2().alt).toBe("TEKNAL STUDIO");
  });

  test("a_refused_logo_shows_its_message_and_keeps_the_previous_logo", async () => {
    const user = userEvent.setup();
    const onInstall = vi.fn();
    render(LogoStep, { onInstall });

    // a good one first
    chooseLogo.mockResolvedValue("/somewhere/mine.png");
    checkLogo.mockResolvedValue(MINE);
    await user.click(choose());
    await waitFor(() => expect(onTheY2().src).toBe(MINE));

    // then one that can't be used
    chooseLogo.mockResolvedValue("/somewhere/notes.txt");
    checkLogo.mockRejectedValue({
      title: "We can't use that image",
      body: "It isn't a PNG, JPEG or WebP image.",
      can_retry: true,
    });
    await user.click(choose());
    const alert = await screen.findByRole("alert");
    expect(alert).toHaveTextContent("We can't use that image");
    expect(alert).toHaveTextContent("It isn't a PNG, JPEG or WebP image.");
    expect(onTheY2().src).toBe(MINE);

    // and the install uses the one that was kept
    await user.click(install());
    expect(onInstall).toHaveBeenCalledWith("/somewhere/mine.png", MINE);
  });

  test("a_good_logo_clears_the_earlier_message", async () => {
    const user = userEvent.setup();
    render(LogoStep, { onInstall: vi.fn() });
    chooseLogo.mockResolvedValue("/a.txt");
    checkLogo.mockRejectedValue({ title: "We can't use that image", body: "No.", can_retry: true });
    await user.click(choose());
    await screen.findByRole("alert");
    chooseLogo.mockResolvedValue("/b.png");
    checkLogo.mockResolvedValue(OTHER);
    await user.click(choose());
    await waitFor(() => expect(screen.queryByRole("alert")).toBeNull());
  });

  test("going_back_to_our_logo", async () => {
    const user = userEvent.setup();
    const onInstall = vi.fn();
    chooseLogo.mockResolvedValue("/somewhere/mine.png");
    checkLogo.mockResolvedValue(MINE);
    render(LogoStep, { onInstall });
    await user.click(choose());
    await waitFor(() => expect(onTheY2().src).toBe(MINE));

    await user.click(screen.getByRole("button", { name: "Use the TEKNAL STUDIO logo" }));
    expect(onTheY2().alt).toBe("TEKNAL STUDIO");
    await user.click(install());
    expect(onInstall).toHaveBeenCalledWith(null, null);
  });

  test("install_with_our_logo_passes_no_file", async () => {
    const user = userEvent.setup();
    const onInstall = vi.fn();
    render(LogoStep, { onInstall });
    await user.click(install());
    expect(onInstall).toHaveBeenCalledWith(null, null);
  });

  test("install_waits_while_an_image_is_being_checked", async () => {
    // pressing it mid-check would install the logo that was showing before
    let finish: (url: string) => void = () => {};
    checkLogo.mockImplementation(() => new Promise((resolve) => (finish = resolve)));
    render(LogoStep, { onInstall: vi.fn() });
    await waitFor(() => expect(dropHandlers).toBeDefined());
    dropHandlers!.drop("/mine.png");
    await waitFor(() => expect(install()).toBeDisabled());
    finish(MINE);
    await waitFor(() => expect(install()).toBeEnabled());
  });

  test("the_slower_of_two_checks_does_not_win", async () => {
    // drop A (slow to check), then B (fast): B is what the user sees and gets
    const onInstall = vi.fn();
    let finishA: (url: string) => void = () => {};
    checkLogo.mockImplementation((path) =>
      path === "/a.png" ? new Promise((resolve) => (finishA = resolve)) : Promise.resolve(OTHER),
    );
    render(LogoStep, { onInstall });
    await waitFor(() => expect(dropHandlers).toBeDefined());
    dropHandlers!.drop("/a.png");
    dropHandlers!.drop("/b.png");
    await waitFor(() => expect(onTheY2().src).toBe(OTHER));
    finishA(MINE);
    await new Promise((r) => setTimeout(r, 10));
    expect(onTheY2().src).toBe(OTHER);
    await userEvent.setup().click(install());
    expect(onInstall).toHaveBeenCalledWith("/b.png", OTHER);
  });
});

describe("the test ROM screen", () => {
  const install = () => screen.getByRole("button", { name: "Install this ROM" });
  const zone = () => screen.getByRole("button", { name: /Drop a ROM \.zip here/ });
  const show = () => {
    const on = { onInstall: vi.fn(), onBack: vi.fn() };
    render(TestRom, on);
    return on;
  };

  test("install_is_disabled_until_a_zip_is_chosen", async () => {
    const user = userEvent.setup();
    const on = show();
    expect(install()).toBeDisabled();
    chooseZip.mockResolvedValue("/builds/out/rom_y2.zip");
    await user.click(zone());
    await waitFor(() => expect(install()).toBeEnabled());
    // its name, not where it is
    expect(screen.getByText("rom_y2.zip")).toBeInTheDocument();
    await user.click(install());
    expect(on.onInstall).toHaveBeenCalledExactlyOnceWith("/builds/out/rom_y2.zip");
  });

  test("cancelling_the_file_picker_changes_nothing", async () => {
    const user = userEvent.setup();
    show();
    chooseZip.mockResolvedValue(null);
    await user.click(zone());
    expect(install()).toBeDisabled();
  });

  test("a_dropped_zip_is_taken", async () => {
    const on = show();
    await waitFor(() => expect(dropHandlers).toBeDefined());
    dropHandlers!.drop("/builds/out/keep/rom_y2-known-good.ZIP");
    await waitFor(() => expect(install()).toBeEnabled());
    await userEvent.setup().click(install());
    expect(on.onInstall).toHaveBeenCalledWith("/builds/out/keep/rom_y2-known-good.ZIP");
  });

  test("a_dropped_file_that_is_not_a_zip_is_refused_and_the_zip_before_it_kept", async () => {
    show();
    await waitFor(() => expect(dropHandlers).toBeDefined());
    dropHandlers!.drop("/builds/out/rom_y2.zip");
    await waitFor(() => expect(install()).toBeEnabled());
    dropHandlers!.drop("/builds/out/system.img");
    expect(await screen.findByRole("alert")).toHaveTextContent("That isn't a .zip file.");
    expect(screen.getByText("rom_y2.zip")).toBeInTheDocument();
    expect(install()).toBeEnabled();
  });

  test("back_goes_back", async () => {
    const on = show();
    await userEvent.setup().click(screen.getByRole("button", { name: "Back" }));
    expect(on.onBack).toHaveBeenCalledOnce();
    expect(on.onInstall).not.toHaveBeenCalled();
  });

  test("says_that_this_is_not_the_ordinary_install", () => {
    show();
    expect(screen.getByText(/written to the Y2 exactly as it is/)).toBeInTheDocument();
  });
});

describe("the versions screen", () => {
  const LIST = [
    { tag: "v1.2.0-rc.1", name: "1.2 RC", published: "2026-12-09T10:00:00Z", prerelease: true, latest: false },
    { tag: "v1.1.2", name: "v1.1.2", published: "2026-12-08T10:00:00Z", prerelease: false, latest: true },
    { tag: "v1.1.1", name: "First", published: "2026-12-06T10:00:00Z", prerelease: false, latest: false },
  ];
  const show = () => {
    const on = { onPick: vi.fn(), onBack: vi.fn() };
    render(Versions, on);
    return on;
  };

  test("lists_the_releases_and_marks_the_latest", async () => {
    releases.mockResolvedValue(LIST);
    show();
    const rows = await screen.findAllByRole("button", { name: /^v1\./ });
    expect(rows.map((row) => row.textContent)).toEqual([
      expect.stringContaining("v1.2.0-rc.1"),
      expect.stringContaining("v1.1.2"),
      expect.stringContaining("v1.1.1"),
    ]);
    expect(rows[0]).toHaveTextContent("Pre-release");
    expect(rows[1]).toHaveTextContent("Latest");
    expect(rows[2]).not.toHaveTextContent("Latest");
    // a title that says more than the tag is shown too
    expect(rows[2]).toHaveTextContent("First");
  });

  test("picking_one_hands_over_its_tag", async () => {
    releases.mockResolvedValue(LIST);
    const on = show();
    await userEvent.setup().click(await screen.findByRole("button", { name: /^v1\.1\.1/ }));
    expect(on.onPick).toHaveBeenCalledExactlyOnceWith("v1.1.1");
  });

  test("says_it_is_getting_the_list", async () => {
    releases.mockReturnValue(new Promise(() => {}));
    show();
    expect(await screen.findByRole("status")).toHaveTextContent("Getting the list…");
  });

  test("says_so_when_the_list_cannot_be_fetched_and_tries_again", async () => {
    releases.mockRejectedValueOnce({
      title: "The download stopped",
      body: "Check your internet connection.",
      can_retry: true,
    });
    show();
    expect(await screen.findByText("The download stopped")).toBeInTheDocument();
    releases.mockResolvedValue(LIST);
    await userEvent.setup().click(screen.getByRole("button", { name: "Try again" }));
    expect(await screen.findByRole("button", { name: /^v1\.1\.2/ })).toBeInTheDocument();
    expect(screen.queryByText("The download stopped")).toBeNull();
  });

  test("an_empty_list_says_so", async () => {
    releases.mockResolvedValue([]);
    show();
    expect(await screen.findByText("No versions have been released yet.")).toBeInTheDocument();
  });

  test("back_goes_back", async () => {
    releases.mockResolvedValue(LIST);
    const on = show();
    await userEvent.setup().click(screen.getByRole("button", { name: "Back" }));
    expect(on.onBack).toHaveBeenCalledOnce();
  });
});

describe("the drawn Y2", () => {
  const parts = ["y2-card", "y2-power", "y2-cable", "y2-pin", "y2-thumb", "y2-ring", "y2-press"];
  const draw = (show?: "logo" | "card" | "power" | "cable" | "pin" | "wheel" | "hold") =>
    render(Y2, { logo: MINE, alt: "Your logo", show });
  const drawn = () => parts.filter((part) => screen.queryByTestId(part));

  test("shows_the_logo_alone_by_default", () => {
    draw();
    expect(onTheY2().src).toBe(MINE);
    expect(drawn()).toEqual([]);
  });

  test("card_shows_the_card_and_keeps_the_logo", () => {
    draw("card");
    expect(drawn()).toEqual(["y2-card"]);
    expect(onTheY2().src).toBe(MINE);
  });

  test("power_shows_the_button_and_says_powering_off", () => {
    draw("power");
    expect(drawn()).toEqual(["y2-power"]);
    expect(screen.getByText("Powering off")).toBeInTheDocument();
    expect(screen.queryByTestId("y2-logo")).toBeNull();
  });

  test("cable_shows_the_plug_on_a_dark_screen", () => {
    draw("cable");
    expect(drawn()).toEqual(["y2-cable"]);
    expect(screen.queryByTestId("y2-logo")).toBeNull();
    expect(screen.queryByText("Powering off")).toBeNull();
  });

  test("cable_has_the_y2_ask_to_be_plugged_in", () => {
    draw("cable");
    expect(screen.getByText("PLUG ME IN, BABE")).toBeInTheDocument();
  });

  test("wheel_shows_a_thumb_going_round_and_a_list_on_the_screen", () => {
    draw("wheel");
    expect(drawn()).toEqual(["y2-thumb"]);
    expect(screen.getByTestId("y2-list")).toBeInTheDocument();
    expect(screen.queryByTestId("y2-logo")).toBeNull();
  });

  test("hold_shows_the_y2s_own_countdown_and_the_menu_button_held", () => {
    draw("hold");
    expect(drawn()).toEqual(["y2-ring", "y2-press"]);
    expect(screen.getByText("HOLD")).toBeInTheDocument();
    expect(screen.getByText("HOLD TO LOCK")).toBeInTheDocument();
    expect(screen.getByText("HOLD ON")).toBeInTheDocument();
    expect(screen.queryByTestId("y2-logo")).toBeNull();
  });

  test("pin_shows_the_paperclip_and_keeps_the_logo", () => {
    draw("pin");
    expect(drawn()).toEqual(["y2-pin"]);
    expect(onTheY2().src).toBe(MINE);
  });
});
