# Getting the Y2 ready, one step at a time: Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Replace the installing screen's line "Take the card out, turn the Y2 off, then plug it in" with three steps shown one at a time, each with a picture on the drawn Y2, and hold the flasher until the user says the Y2 is off.

**Architecture:** The install pipeline gains one pause: after the files to flash are ready it sends `Event::Ready` and waits for `Session::player_ready()`, then starts the flasher as before. The installing screen shows steps 1 and 2 on `ready`, calls `player_ready` on the second button, shows step 3 until `started: flash`, then returns to its list. The drawn Y2 gains a `show` prop for the three pictures.

**Tech Stack:** Rust + Tauri 2 (`src-tauri/`), Svelte 5 + TypeScript (`src/`), Vitest + `@testing-library/svelte`. Test commands: `cargo test --manifest-path src-tauri/Cargo.toml`, `pnpm test`, `pnpm check`.

**Spec:** `docs/superpowers/specs/2026-12-05-connect-steps-design.md`. It amends screen 3 of `docs/superpowers/plans/2026-12-02-mac-app.md`, whose Global Constraints still hold.

## Global Constraints

- **Nothing is flashed without Ben's explicit OK, and Ben does the flashing.** No task here runs a flasher with a Y2 plugged in. Dry runs use `Y2_FAKE_FLASH=ok` or `DETECT_TIMEOUT` with `Y2_KIT_DIR`.
- No Claude or Anthropic attribution in commits. Commit as the repo's configured git identity. Do not push.
- Never touch the `DJ_CRATE` card in the Mac's SD slot.
- Every user-facing string lives in `src/lib/copy.ts`. Exact copy:
  - Step 1 heading "Remove the microSD card if one is inserted"; button "My device does not have an SD card in it".
  - Step 2 heading "Make sure the device is turned off"; under it `Hold the small bottom button on the right side until it says "Powering off".`; button "My device is powered off".
  - Step 3 heading "Connect the device with a USB-C cable"; under it "Waiting for your Y2…".
  - The Y2's own screen in the step 2 picture reads "Powering off".
- Colours: Aqua `#12EEDB` (`var(--aqua)`) for state highlights; Violet only on the main button (`.btn`); no gradient, no glow or shadow.
- With `prefers-reduced-motion: reduce` every animation is a still picture: card half out, side button highlighted, plug in.
- The flasher is never started before `player_ready`.

## Review Focus

1. **A double click on "My device is powered off".** Expected: the second click does nothing, and does not let the next install (after "Try again") skip its wait. Rust test in Task 1, screen test in Task 3.
2. **"Try again" after "We couldn't see your Y2".** Expected: the list runs again and all three steps show again from step 1. Screen test in Task 3.
3. **The "quit these programs" question arriving while a step is showing** (the pipeline asks before `ready`, but a late event must not break the screen). Expected: the dialog shows over the step; the step is still there after it closes. Screen test in Task 3.
4. **Quitting the app while it waits on step 1 or 2.** Expected: the app quits at once with no question, and no flasher was ever started. Rust test in Task 1 (`can_quit` is true while waiting; the recorder has no flash call).
5. **A Y2 plugged in before step 3.** Expected: nothing is written until the second button; then it is found at once and the screen goes straight from step 3 to the list. Screen test in Task 3 (`started: flash` right after `started: connect`).

---

## File structure

```
src-tauri/src/install.rs    Event::Ready, Session::player_ready, the wait
src-tauri/src/commands.rs   the `player_ready` command
src-tauri/src/lib.rs        registers it
src-tauri/tests/install.rs  pause tests; World helper answers `ready` by default
src/lib/api.ts              `ready` in InstallEvent; playerReady()
src/lib/copy.ts             `prepare` (the three steps); `installing.lines.connect` goes
src/lib/Y2.svelte           `show` prop: the card, side button and plug pictures
src/lib/Frame.svelte        passes `show` to Y2
src/lib/Installing.svelte   list without the connect line; the three steps
src/lib/install.test.ts, screens.test.ts
```

---

### Task 1: The pipeline waits for the go-ahead

**Files:** Modify `src-tauri/src/install.rs`, `src-tauri/src/commands.rs`, `src-tauri/src/lib.rs`; Test `src-tauri/tests/install.rs`.

**Interfaces:** Produces:

```rust
// install.rs
pub enum Event { /* … */ Ready, /* serialises as {"type":"ready"} */ }
impl Session { pub fn player_ready(&self); }
// commands.rs
#[tauri::command] pub fn player_ready(session: State<'_, Arc<Session>>);
```

Order inside `run`, changed part only: … `Done(Build)` → `clear_the_way` → copy to `flash/` → logo step → **`Ready`, wait** → `Started(Connect)` → flasher, as before.

The wait uses its own `tokio::sync::Notify` field on `Session` (not `go`). `player_ready` calls `notify_waiters()`, which stores nothing, so a click with no install waiting is lost rather than saved up. To lose no click of a waiting install, the `notified()` future is created, pinned and `enable()`d **before** `Ready` is sent, then awaited.

- [ ] **Step 1: Make the existing tests answer `ready`.** In `tests/install.rs`, the `World` helper that runs an install wraps the event callback so that on `Event::Ready` it calls `session.player_ready()` (after recording the event), unless the test opts out through a new `World` field `hold_at_ready: bool` (default false). This compiles only after Step 3; write it now with the tests below.
- [ ] **Step 2: Write the failing tests:**
  - `the_flasher_is_not_started_until_the_player_is_said_to_be_ready`: `hold_at_ready`; run the install in a task; wait until `Ready` is recorded; sleep 200 ms; assert the `Recorder` has no flash call, `session.can_quit()` is true, the files in `flash/` exist with the manifest's hashes, and no `Started(Connect)` was sent; call `player_ready()`; the install finishes with `Finished` and one flash call.
  - `ready_comes_after_the_logo_and_before_connect`: custom logo; in the recorded events `Done(Logo)` < `Ready` < `Started(Connect)`; default logo: `Done(Build)` < `Ready` < `Started(Connect)`.
  - `a_go_ahead_with_nothing_waiting_is_not_saved_up` (Review Focus 1): call `player_ready()` twice before any install; then run with `hold_at_ready`; after `Ready`, sleep 200 ms; assert no flash call yet; then `player_ready()` and it finishes.
  - In `events_reach_the_screens_in_the_shape_they_expect`: `serde_json::to_value(Event::Ready) == json!({"type": "ready"})`.
  - In `events_come_in_step_order`: add `Ready` to the expected sequence just before `Started(Connect)`.
- [ ] **Step 3:** Run `cargo test --manifest-path src-tauri/Cargo.toml --test install`. Expected: FAIL to compile (`Event::Ready`, `player_ready` not found).
- [ ] **Step 4:** Implement `Event::Ready` (doc comment: "The files are ready and nothing is running yet. The install waits here for `Session::player_ready`."), the `Session` field and `player_ready`, the wait in `run`, the command, and its registration beside `commands::quit_busy` in `lib.rs`.
- [ ] **Step 5:** Run `cargo test --manifest-path src-tauri/Cargo.toml`. Expected: all pass (110 before this task, plus 3).
- [ ] **Step 6:** Commit "Install: wait for the user's go-ahead before starting the flasher".

### Task 2: The three pictures on the drawn Y2

**Files:** Modify `src/lib/Y2.svelte`, `src/lib/Frame.svelte`, `src/lib/copy.ts`; Test `src/lib/screens.test.ts`.

**Interfaces:** Produces:

```ts
// Y2.svelte and Frame.svelte both take
show?: "logo" | "card" | "power" | "cable"   // default "logo"
// Y2's root element carries data-show={show}
// copy.ts
export const prepare = {
  card:  { title: "Remove the microSD card if one is inserted", button: "My device does not have an SD card in it" },
  power: { title: "Make sure the device is turned off",
           note: 'Hold the small bottom button on the right side until it says "Powering off".',
           button: "My device is powered off", onScreen: "Powering off" },
  cable: { title: "Connect the device with a USB-C cable", note: "Waiting for your Y2…" },
} as const;
```

What each `show` draws, around the same 300 px body (the body must not move or resize between values):
- `logo`: as today.
- `card`: the logo still turning; a microSD card (`data-testid="y2-card"`, about 34×44 px, dark with a notch, drawn sideways) in a slot on the **left** edge at about the height of the wheel's top. Loop of about 3 s: sits flush, is pushed in about 4 px, springs out about 26 px, pauses, resets. Reduced motion: still, 16 px out.
- `power`: two small buttons drawn on the **right** edge; the lower one (`data-testid="y2-power"`) pulses in Aqua (opacity or a flat outline, no glow). The screen shows the text `prepare.power.onScreen` in place of the logo, then goes black; loop of about 4 s. Reduced motion: button Aqua, text showing.
- `cable`: screen black, no logo; a USB-C plug with a short length of cord (`data-testid="y2-cable"`) below the centre of the **bottom** edge rises about 30 px until the plug's tip is hidden in the body, pauses, resets; loop of about 3 s. Reduced motion: still, plugged in.

The extra shapes are `aria-hidden` and absolutely placed inside a wrapper that has room for them, so the stage's layout does not jump. The logo `<img data-testid="y2-logo">` exists only for `logo` and `card`.

- [ ] **Step 1: Write the failing tests** in `screens.test.ts`, a new `describe("the drawn Y2")` rendering `Y2` with a logo and each `show`:
  - `shows_the_logo_alone_by_default`: `y2-logo` present; `y2-card`, `y2-power`, `y2-cable` absent.
  - `card_shows_the_card_and_keeps_the_logo`.
  - `power_shows_the_button_and_says_powering_off`: `y2-power` present, text "Powering off" present, `y2-logo` absent.
  - `cable_shows_the_plug_on_a_dark_screen`: `y2-cable` present, `y2-logo` absent, no "Powering off".
- [ ] **Step 2:** Run `pnpm test`. Expected: the four FAIL.
- [ ] **Step 3:** Implement the prop, the pictures, their CSS animations and reduced-motion stills; `Frame` passes `show` through; add `prepare` to `copy.ts`.
- [ ] **Step 4:** Run `pnpm test` and `pnpm check`. Expected: all pass, 0 errors.
- [ ] **Step 5: Look at them.** Add nothing to the app for this: render each `show` in a browser at 960×640 (a throwaway route or `pnpm dev` with the prop set by hand, removed before committing), in normal and reduced motion. Check: nothing is clipped by the stage, the body does not shift between pictures, the card is on the left, the button on the lower right, the plug at the bottom, and the brand rules hold. Save one screenshot of each to the scratchpad for Ben.
- [ ] **Step 6:** Commit "Y2: pictures for taking the card out, turning it off and plugging it in".

### Task 3: The steps on the installing screen

**Files:** Modify `src/lib/api.ts`, `src/lib/Installing.svelte`, `src/lib/copy.ts`; Test `src/lib/install.test.ts`.

**Interfaces:** Consumes Task 1's `ready` event and `player_ready` command; Task 2's `show` prop and `prepare` copy. Produces in `api.ts`: `| { type: "ready" }` in `InstallEvent`, and `export function playerReady(): Promise<void>` invoking `player_ready`.

Behaviour of `Installing.svelte`:
- A state `preparing: null | "card" | "power" | "cable"`, null at the start of every `run()`.
- The list's steps are `firmware`, `build`, `logo` (custom logo only), `flash`. `installing.lines.connect` is removed from `copy.ts`; `"connect"` stays in the `Step` type because the app still sends it.
- `ready` → `preparing = "card"`. Step 1's button → `"power"`, nothing sent. Step 2's button → `"cable"` and `playerReady()` once; the button is gone with the step, so a second click can't send again.
- `started: flash` → `preparing = null` (the list returns; `firmware`, `build`, `logo` ticked, `flash` running with its bar). `failed` and `finished` also clear it.
- While `preparing` is set and there is no failure: the list is not rendered; the body shows an `<h2>` with the step's title and its `note` if it has one (step 3's note sits beside the same going-round mark the list uses); the foot holds the step's `.btn` button if it has one; `Frame` gets `show={preparing}`. Otherwise `show` is `"logo"`.
- The busy and quit dialogs are unchanged and render over a step.

- [ ] **Step 1: Write the failing tests** in `install.test.ts` (the existing `start()` and event helpers; `playerReady` mocked like `quitBusy`). Update existing tests that name the connect line or send `started: connect` expecting a list line.
  - `ready_shows_the_card_step_in_place_of_the_list`: after `done: build` and `ready`: heading "Remove the microSD card if one is inserted" and its button present; "Getting the firmware" absent; the Y2 has `data-show="card"`.
  - `the_first_button_shows_the_power_step_and_sends_nothing`: heading "Make sure the device is turned off", the `Hold the small bottom button…` sentence, button "My device is powered off"; `playerReady` not called; `data-show="power"`.
  - `the_second_button_sends_the_go_ahead_once_and_shows_the_cable_step`: `playerReady` called once; heading "Connect the device with a USB-C cable", "Waiting for your Y2…"; no button in the foot; `data-show="cable"`. (Review Focus 1.)
  - `the_list_comes_back_when_the_y2_is_found`: then `started: connect`, `done: connect`, `started: flash`, `progress: [flash, 40]`: "Installing on your Y2" is running with a bar at 40, "Building your ROM" is done, no step heading, `data-show="logo"`. (Review Focus 5.)
  - `the_list_never_has_a_connect_line`: before `ready`, the list has no text matching /plug it in/ and has "Installing on your Y2" waiting.
  - `a_failure_during_the_cable_step_shows_the_failure`: `failed` with the `DETECT_TIMEOUT` failure: title and "Try again" shown, no step heading.
  - `try_again_goes_through_the_steps_again`: click "Try again"; `install` called a second time; after `ready` the card step shows, not the cable step. (Review Focus 2.)
  - `the_busy_question_can_sit_over_a_step`: `ready`, then `busy`: the dialog shows; click "Quit them and continue"; the card step is still showing. (Review Focus 3.)
- [ ] **Step 2:** Run `pnpm test`. Expected: the new tests FAIL.
- [ ] **Step 3:** Implement `api.ts`, `copy.ts` and `Installing.svelte` as above.
- [ ] **Step 4:** Run `pnpm test`, `pnpm check`, `pnpm lint` if the repo has it, and `cargo test --manifest-path src-tauri/Cargo.toml`. Expected: all pass.
- [ ] **Step 5: Dry run in the app, no Y2 plugged in.** `Y2_KIT_DIR=<the test kit> Y2_FAKE_FLASH=ok pnpm tauri dev`, default logo: list → step 1 → step 2 → step 3 → list with the bar → done. Again with `Y2_FAKE_FLASH=DETECT_TIMEOUT`: step 3 → "We couldn't see your Y2" → "Try again" → step 1. If the window can't be driven, say so in the report and leave the click-through to Ben; do not claim it was seen.
- [ ] **Step 6:** In `docs/superpowers/plans/2026-12-02-mac-app.md`, under "Progress and rulings", add one entry dated 2026-12-05: the erase warning was removed from screen 2 (internal storage is left alone); the connect line became three steps with a pause before the flasher (this plan and its spec); what was and was not seen in the app window.
- [ ] **Step 7:** Commit "Installing: card, power and cable as three steps, one at a time".
