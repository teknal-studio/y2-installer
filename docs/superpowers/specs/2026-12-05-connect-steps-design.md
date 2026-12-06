# Getting the Y2 ready: three steps, one at a time

Short design, 2026-12-05. Changes screen 3 of the Mac app (`docs/superpowers/plans/2026-12-02-mac-app.md`).

## Why

The line "Take the card out, turn the Y2 off, then plug it in" asks for three things at once, with no picture and no check that any of them was done. Ben: "This is way too much. It needs to be simpler."

## What the user sees

1. The list as today, without the connect line: "Getting the firmware", "Building your ROM", "Adding your logo" (custom logo only), "Installing on your Y2".
2. When the ROM is built (and the logo added), the list gives way to three steps. Each takes over the whole right side, one at a time, and the drawn Y2 on the left shows what to do.

| | Heading | Under it | Left side | Moves on when |
|---|---|---|---|---|
| 1 | Remove the microSD card if one is inserted | nothing | a microSD card in the left edge of the Y2 is pushed in, clicks, and springs out; repeats | button "My device does not have an SD card in it" |
| 2 | Make sure the device is turned off | Hold the small bottom button on the right side until it says "Powering off". | the lower button on the right edge pulses in Aqua; the Y2's screen shows "Powering off" and goes dark; repeats | button "My device is powered off" |
| 3 | Connect the device with a USB-C cable | "Waiting for your Y2…" with the going-round mark | a USB-C plug rises into the bottom of the Y2, screen dark; repeats | the app sees the Y2 |

3. When the Y2 is seen, the list comes back with everything ticked down to "Installing on your Y2" and its progress bar, as today.

The headings, the sentence under step 2 and the two button labels are Ben's words. Claude's additions, for Ben to reword in `src/lib/copy.ts`: "Waiting for your Y2…"; the pulsing button and dark screen in step 2 (Ben asked for no animation there).

## Rules

- **The flasher does not start until "My device is powered off" is clicked.** Its 3-minute wait for a player starts at that click, so the timer runs only during step 3, and a Y2 plugged in early is not written while the screen still says to remove the card.
- No way back from a step to the one before. The steps are short and nothing is lost by going on.
- "We couldn't see your Y2" then "Try again" runs the install from the start, as today. The kept build makes that a few seconds, and all three steps show again: a Y2 that was not really off is the usual cause.
- The "quit these programs" question stays where it is, straight after the build and before the steps.
- Quitting during the steps needs no question: nothing is being written.
- With `prefers-reduced-motion`, each animation is one still picture: the card half out, the button highlighted, the plug in.
- Brand rules hold: Aqua for the highlight (state), Violet only on the main button, no gradient, no glow.

## Approaches

1. **The app waits (picked).** The install pipeline stops after the logo step, sends a new event `ready`, and waits for a new command `player_ready`, the same way it already waits for `quit_busy`. The screen shows steps 1 and 2 on `ready` and sends `player_ready` on the second click. Costs one event, one command, and a line in each existing pipeline test.
2. **Only the screen waits.** The flasher starts as today and the screen holds the user on steps 1 and 2. No change to the Rust side, but the 3-minute timer runs while the user reads, and a Y2 that is plugged in early is written under a screen that says "remove the card". Dropped.
3. **Steps before the build.** Ask for the card and power-off while the firmware downloads. Saves the user some waiting, but a first install downloads 356 MB, and a Y2 turned off minutes early may be turned on again. Dropped; Ben asked for the steps after the first two lines.

## Parts

- `src-tauri/src/install.rs`: `Event::Ready`; `Session::player_ready()` on its own `Notify` (not the one `quit_busy` uses, so one click can't answer both); the wait sits just before `Started(Connect)`.
- `src-tauri/src/commands.rs`, `main.rs`: the command `player_ready`. The test that pins the event shapes gains `ready`.
- `src/lib/api.ts`: the `ready` event and `playerReady()`.
- `src/lib/copy.ts`: the three steps' words; the old connect line goes.
- `src/lib/Y2.svelte`: a `show` prop (`logo`, `card`, `power`, `cable`) drawing the card, the side button and the plug around the same body. `Frame.svelte` passes it through.
- `src/lib/Installing.svelte`: the list without the connect line; the three steps; back to the list at `started: flash`.

## Tests

- Rust: the flasher is not started before `player_ready` (the fake flasher records calls); `ready` comes after `done: build`/`done: logo` and before `started: connect`; a second install's leftover go-ahead does not skip the wait.
- Screen: `ready` shows step 1 and hides the list; the first button shows step 2 and sends nothing; the second button sends `player_ready` and shows step 3; `started: flash` brings the list back with the bar; a failure during step 3 shows the failure and "Try again"; each step puts the right picture on the Y2.

## Left to the builder

The drawing and timing of the three animations, within the rules above. They are to be looked at in the app window with `Y2_FAKE_FLASH` before Ben sees them.

## Not in this change

Checking that the card is really out or the Y2 really off (the app can't see either). Clearing the Y2's internal storage. The other open items in the plan.
