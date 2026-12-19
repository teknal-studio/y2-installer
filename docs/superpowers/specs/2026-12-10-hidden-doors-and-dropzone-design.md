# Hidden test doors and an explicit logo dropzone

Approved by Ben on 2026-12-10.

## Why

Ben iterates on the Y2 ROM and needs to flash a test build, or an older
release, from the signed app without rebuilding it. Separately, a user in
testing did not see that step 2 takes a logo: they assumed a later screen
would ask for one.

## Goals

1. **Test ROM from a zip.** On the first screen, Shift+Command+click on the
   "I have everything" button while it is disabled opens a hidden screen that
   flashes a ready-to-flash ROM zip.
2. **Version picker.** The same click while the button is enabled shows the
   ROM project's releases; the one picked is installed instead of the latest.
3. **Logo dropzone.** Step 2 shows a dashed dropzone in the text area so it is
   plain that a logo can be dropped or chosen there.

Non-goals: a visible entry to either door, checksums for a test zip, a logo
step for a test zip, Windows.

Anti-goal: an ordinary user reaching either door by accident, or the ordinary
install changing in any way.

## Approaches

There is one sensible way for each; the alternatives were dropped.

- **Zip:** unpack and hand the folder to the existing flasher (picked). The
  flasher already takes a folder and a scatter. Turning the zip into a "kit"
  with a manifest was dropped: it would need checksums nobody has and a
  build step that does nothing.
- **Versions:** list GitHub releases and fetch the picked tag's
  `manifest.json` (picked). A hard-coded list was dropped: it goes stale with
  every release.
- **Dropzone:** a dashed box in the right-hand body that is also the
  "choose a file" button (picked). Only rewording the caption under the Y2
  was dropped: the user test showed the words there were not seen.

## Design

### Test ROM from a zip

- The zip is what `rom/package_rom.py` in y2-rekordbox-player writes: flat,
  `MT6582_Android_scatter.txt` plus the images the scatter names.
- Hidden screen: "Choose a .zip" (a zip dropped on the window also works),
  the file's name, and "Install this ROM". A way back to the first screen.
- The app unpacks into `work/flash`. It refuses a zip with no scatter at its
  top level, or with any entry that is not a plain file name.
- Then the normal ending: busy programs, card out, power off, plug in,
  flash, done. No firmware, build or logo lines.
- A disabled button gets no click events, so the click is caught on a
  wrapper around the button.

### Version picker

- Releases come from
  `https://api.github.com/repos/teknal-studio/y2-rekordbox-player/releases`,
  newest first, drafts left out, the latest marked.
- Picking one goes on to the logo step. The install then reads
  `releases/download/<tag>/manifest.json` instead of the latest one.
  Checksums, the build and the cache are unchanged.
- A release this app cannot read fails when picked, with the existing
  message.
- The tag is checked before it goes into an address: letters, digits, `.`,
  `-`, `_` only.

### Logo dropzone

- In the body of step 2, a dashed box: "Drop your DJ logo here", "or choose
  a file", "PNG, JPG or WebP · optional". Clicking it opens the file picker.
- Aqua while a file is held over the window. A drop anywhere in the window
  still works, and the Y2 on the left still previews the logo.
- Under it, as today: which logo is in use, the link back to ours, and why an
  image was refused.

## Builder's calls

- Both doors ship in release builds.
- Names of commands, events and components.
- Tests: zip checks, the release list, and the three screens.
