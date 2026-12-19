# Hidden Test Doors and Logo Dropzone Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Shift+Command on the first screen's button opens a test-ROM zip flasher (button disabled) or a firmware version picker (button enabled); step 2 gets an explicit logo dropzone.

**Architecture:** The flash tail of `install::run` (wait for the go-ahead, then flash) becomes its own function shared by the ordinary install and a new `flash_zip`. A release tag travels from the picker through the logo step into `KitSource::Release`. The screens are two new Svelte components switched by `+page.svelte`.

**Tech Stack:** Tauri 2, Rust (`zip`, `reqwest`, `tokio`), Svelte 5, Vitest.

**Spec:** `docs/superpowers/specs/2026-12-10-hidden-doors-and-dropzone-design.md`

## Global Constraints

- The ordinary install does not change: same events, same copy, same checks.
- Both doors need Shift **and** Command held during the click; nothing on screen hints at them.
- Every word the user reads lives in `src/lib/copy.ts`; `src/lib/api.ts` is the only file that talks to Tauri.
- Scatter file name: `MT6582_Android_scatter.txt`.
- Releases API: `https://api.github.com/repos/teknal-studio/y2-rekordbox-player/releases`.
- A tag is letters, digits, `.`, `-`, `_` only, 1 to 64 characters.
- No commits unless Ben asks; no Claude attribution anywhere.

## Review Focus

- A zip entry named `../x`, `a/b` or an absolute path: refused, nothing written outside `work/flash`.
- A zip that is not a zip, or has no scatter: a plain failure, not a crash, and no flasher started.
- A zip bigger than the free disk space: `NoSpace` before unpacking.
- The releases request failing or being rate-limited: the picker says so and offers the way back; the ordinary install is unaffected.
- Shift+Command+click on the **enabled** button must not also run the ordinary `onDone`.

---

### Task 1: Logo dropzone

**Files:**
- Modify: `src/lib/LogoStep.svelte`, `src/lib/copy.ts`
- Test: `src/lib/screens.test.ts`

- [ ] Tests: `dropzone_says_a_logo_can_be_dropped_here` (texts "Drop your DJ logo here", "PNG, JPG or WebP · optional" are shown); `clicking_the_dropzone_asks_for_a_file` (click the button named /Drop your DJ logo here/ → `chooseLogo` called, its file offered); `dropzone_lights_up_while_a_file_is_held` (`dropHandlers.over(true)` → the dropzone has `data-dropping="true"`).
- [ ] Run `pnpm test`; the three fail.
- [ ] Add `logoStep.zone = { title: "Drop your DJ logo here", or: "or choose a file", kinds: "PNG, JPG or WebP · optional" }` and replace the `h2` with a `<button class="zone" data-dropping={dropping}>` that calls `choose`. Dashed 1.5px border, aqua when dropping. State line, "use ours" link and refusal stay below it. `usingOurs` becomes "Using the TEKNAL STUDIO logo."
- [ ] Run `pnpm test` and `pnpm check`; all pass.

### Task 2: Unpack a ROM zip

**Files:**
- Create: `src-tauri/src/rom_zip.rs`
- Modify: `src-tauri/src/lib.rs`, `src-tauri/src/error.rs`
- Test: `src-tauri/tests/rom_zip.rs`

**Interfaces:**
- Produces: `pub const SCATTER: &str = "MT6582_Android_scatter.txt"`; `pub fn size(zip: &Path) -> Result<u64, Error>` (unpacked bytes, after the checks); `pub fn unpack(zip: &Path, into: &Path) -> Result<(), Error>` (empties `into` first); `Error::BadZip(String)` with failure title "We can't use that zip", `can_retry: false`.

- [ ] Tests: `unpacks_the_scatter_and_images`; `refuses_a_zip_with_no_scatter`; `refuses_a_name_that_is_a_path` (entries `../evil.img`, `dir/x.img`, `/abs.img` each refused and nothing written outside `into`); `refuses_a_file_that_is_not_a_zip`; `size_is_the_unpacked_total`.
- [ ] Run `cargo test --manifest-path src-tauri/Cargo.toml --test rom_zip`; fails to compile.
- [ ] Implement. A name is good when it is non-empty, has no `/` or `\`, and is not `.` or `..`. Directory entries are refused.
- [ ] Run the test; passes.

### Task 3: Flash a zip

**Files:**
- Modify: `src-tauri/src/install.rs`, `src-tauri/src/commands.rs`, `src-tauri/src/lib.rs`
- Test: `src-tauri/tests/install.rs`

**Interfaces:**
- Consumes: `rom_zip::{size, unpack, SCATTER}`.
- Produces: `pub async fn flash_zip(session: &Session, opts: Options, flasher: &dyn Flasher, zip: &Path, on: &(dyn Fn(Event) + Sync)) -> Result<(), Error>`; command `flash_zip(path: String)`. Events in order: `Started(Build)`, `Done(Build)`, `Ready`, `Started(Connect)`, `Done(Connect)`, `Started(Flash)`, `Progress(Flash, n)`…, `Done(Flash)`, `Finished`.

- [ ] Tests: `flash_zip_writes_the_zip_as_it_is` (the recorder flasher sees the zip's files byte for byte and scatter `MT6582_Android_scatter.txt`; no `Firmware` or `Logo` event); `flash_zip_refuses_a_bad_zip_before_any_flasher` (`Failed` event, flasher never called); `flash_zip_needs_room_for_the_zip` (free space below the unpacked size → `NoSpace`).
- [ ] Run; fail.
- [ ] Move the "wait for ready, then flash" tail of `run` into `async fn write(session, opts, flasher, flash_dir: &Path, scatter: &str, on) -> Result<End, Error>`; `run` calls it. `flash_zip` does: running guard, `Awake`, install lock, `rom_zip::size` vs free space, `clear_the_way`, `Started(Build)`, unpack into `work/flash`, `Done(Build)`, `write`.
- [ ] Run all of `cargo test`; passes, existing install tests untouched.

### Task 4: Releases and a chosen tag

**Files:**
- Modify: `src-tauri/src/fetch.rs`, `src-tauri/src/install.rs`, `src-tauri/src/commands.rs`, `src-tauri/src/lib.rs`
- Test: `src-tauri/tests/fetch.rs`, `src-tauri/tests/install.rs`

**Interfaces:**
- Produces: `pub const RELEASES_API: &str`; `#[derive(Serialize)] pub struct Release { pub tag: String, pub name: String, pub published: String, pub prerelease: bool, pub latest: bool }`; `pub async fn releases(api: &str) -> Result<Vec<Release>, Error>`; `pub fn good_tag(tag: &str) -> bool`; `pub async fn manifest(base: &str, tag: Option<&str>) -> Result<String, Error>` (replaces `latest_manifest`); `KitSource::Release { base: String, tag: Option<String> }`; commands `releases()` and `install(logo, tag)`.

- [ ] Tests: `releases_lists_newest_first_without_drafts` (latest = first that is not a prerelease); `releases_drops_a_tag_that_is_not_plain`; `manifest_of_a_tag_comes_from_that_tag` (request path `/releases/download/v1.1.1/manifest.json`); `a_bad_tag_is_refused_without_a_request`; install test `a_chosen_tag_installs_that_release`.
- [ ] Run; fail.
- [ ] Implement; the API wants a `User-Agent` and `Accept: application/vnd.github+json`. Cap the body at 1 MiB like the manifest.
- [ ] Run all of `cargo test`; passes.

### Task 5: The doors and their screens

**Files:**
- Create: `src/lib/TestRom.svelte`, `src/lib/Versions.svelte`
- Modify: `src/lib/Checklist.svelte`, `src/lib/Installing.svelte`, `src/lib/LogoStep.svelte`, `src/lib/api.ts`, `src/lib/copy.ts`, `src/routes/+page.svelte`
- Test: `src/lib/screens.test.ts`, `src/lib/install.test.ts`

**Interfaces:**
- `api.ts`: `install(logo: string | null, tag: string | null)`, `flashZip(path: string)`, `releases(): Promise<Release[]>`, `chooseZip(): Promise<string | null>`, `onFileDrop` (the old `onLogoDrop`, renamed).
- `Checklist` props: `onDone`, `onTestRom`, `onVersions`.
- `TestRom` props: `onInstall(zip: string)`, `onBack()`.
- `Versions` props: `onPick(tag: string)`, `onBack()`.
- `LogoStep` gains `version: string | null`; `Installing` gains `tag: string | null`, `zip: string | null`.

- [ ] Tests (checklist): `shift_command_click_while_disabled_opens_the_test_rom_door`; `a_plain_click_while_disabled_does_nothing`; `shift_command_click_while_enabled_opens_versions_and_not_the_logo_step`; `one_modifier_is_not_enough`.
- [ ] Tests (test ROM): `install_is_disabled_until_a_zip_is_chosen`; `a_dropped_zip_is_taken`; `a_dropped_file_that_is_not_a_zip_is_refused`; `install_hands_over_the_zip`.
- [ ] Tests (versions): `lists_the_releases_and_marks_the_latest`; `picking_one_hands_over_its_tag`; `says_so_when_the_list_cannot_be_fetched`.
- [ ] Tests (installing): `a_zip_is_flashed_not_installed` (`flashZip` called with the path, `install` not; lines are "Unpacking your ROM" and "Installing on your Y2"); `a_tag_is_passed_to_the_install`.
- [ ] Run `pnpm test`; the new ones fail.
- [ ] Implement. The disabled button gets `pointer-events: none` so its wrapper hears the click.
- [ ] Run `pnpm test`, `pnpm check`, `cargo test`; all pass.

### Task 6: Try it in the running app

- [ ] `Y2_FAKE_FLASH=ok pnpm tauri dev`: plain flow unchanged; dropzone visible and working; Shift+Command on the disabled button → zip screen → `rom_y2.zip` unpacks and the fake flash finishes; Shift+Command on the enabled button → the releases list → v1.1.1 goes through to the install.
