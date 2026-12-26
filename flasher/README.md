# y2-flash: the bundled flashing engine

The app does not write its own flashing code. It runs `y2-flash`, a frozen
copy of the headless install mode (`--flash-cli`) of
[Updater CE](https://github.com/y1-community/updater-ce-neo), at the commit in
`PIN`. That engine drives a fork of mtkclient that the Y1 community keeps
working on these players; upstream mtkclient fails on them.

```
y2-flash --flash-cli <rom dir> <scatter path> MT6582
```

## Building

```bash
flasher/build.sh
```

Needs [uv](https://docs.astral.sh/uv/). It fetches the pinned source into
`flasher/upstream/` (git-ignored), makes a Python environment from
`requirements.txt`, and writes `src-tauri/binaries/y2-flash/` (git-ignored):
the program and an `_internal` folder that must stay beside it. It builds for
the machine it runs on. The app's own build needs that folder to exist.

Measured on 2026-12-02 (Apple silicon): 117 MB, of which 54 MB is mtkclient's
`Loader` folder.

On Windows x64, run `pwsh -File flasher/build.ps1` with Git for Windows and uv
on PATH. The Windows build uses the same pin and Python requirements. It
produces `y2-flash.exe` with its `_internal` folder beside it. The x64
`libusb-1.0.dll` from the pinned mtkclient tree goes in `_internal`, where the
engine's bundle lookup can load it. The setup file ships this user-mode
library and the QtCore runtime. USB device drivers are handled by Windows
and the release-specific setup instructions.

To smoke-test the Windows helper without a Y2, run it with no arguments and
check for usage output and exit code 2. Then run it with `--flash-cli`, the
path to an empty folder, `none.txt`, and `MT6582`. Expect `[LIBUSB]` with
`loaded=1`, `[RESULT] 0 NO_IMAGE_FILES`, and exit code 1.

## What is in it

`entry.py` is the `--flash-cli` and `--mtk-reset` branches of `main()` in
upstream's `src/app.py`, copied line for line. `src/app.py` itself is not
used, because it imports the window. Run on the test ROM with no device,
upstream's `python -m src.app --flash-cli` and `y2-flash` print the same lines.

Modules of upstream's `src` that the path loads (seen with
`python -X importtime`, no device attached):

`config`, `downloads`, `flash_service`, `fw_package`, `i18n`,
`instance_marker`, `linux_sp_flash`, `mtk_api`, `mtk_legacy_layout`,
`network`, `paths`, `process_guard`, `progress_model`, `quiet_subprocess`,
`runtime_guard`, `sleep_inhibit`, and `_build_brand` if present.

Not loaded and not run: the window (`src.ui`), the tray, the catalogue, the
update checks, the donation dialog, device tracking.

Left out of the build: `src.ui`, `src.tray`, every Qt module but QtCore,
`requests`, mtkclient's own GUI and its Windows drivers, and the
`hwparam.json` in upstream's `vendor/mtkclient`.

Other modules of `src` are bundled because the engine imports them lazily in
places a no-device run does not reach. Leaving one out could fail in the
middle of a flash, so they stay.

### Things to know

- **`network` is loaded but not called.** `downloads` and `linux_sp_flash`
  import a helper from it at the top. During a 15-second no-device run the
  process had no open network connection (`lsof -i`).
- **One stand-in.** `flash_service._install_method_label` imports the window
  code for a display name. `entry.py` replaces it with a two-entry table. It
  is only reached on a checksum stall where SP Flash Tool is also available,
  which is never the case on a Mac.
- **It uses a folder in the user's Library.** The engine keeps a small cache
  and a marker under `~/Library/Application Support/Innioasis Updater/`, the
  same folder the Innioasis Updater app uses.
- **It keeps the Mac awake itself** while it runs (`sleep_inhibit`).
- **It waits for a device forever.** The app runs its own timer.
- **Its output is not the 1.1.7 app's.** See `docs/flasher-output/`. While
  waiting it prints `[STEP] PLEASE_WAIT`, `[PROGRESS] 0` and
  `[ACTION] Waiting for MTK device...`, then rows of dots. The partition list
  the 1.1.7 app printed does not appear. A device being seen is
  `[STEP] DETECT` and `[PROGRESS] 12`.

## Checks run on 2026-12-02, no Y2 attached

| Check | Result |
|---|---|
| Empty folder | `[RESULT] 0 NO_IMAGE_FILES`, exit 1 |
| No arguments | usage line, exit 2 |
| Test ROM, 30 seconds | waits; no window, no child process, no network connection |
| SIGTERM while waiting | exits within 2 seconds |

Not checked: a flash. No Y2 has been flashed with this build.

## mtkclient here against the 1.1.7 app's

`vendor/mtkclient/mtkclient` at the pin, compared with
`InnioasisUpdater.app` 1.1.7 `Contents/Resources/mtkclient/mtkclient`, the
copy that has flashed Y2s. The `Loader` folder (the download agents) is
identical. Seven files differ, all under `Library/`:

| File | Changed lines | What |
|---|---|---|
| `DA/legacy/dalegacy_lib.py` | 110 | short USB replies while setting up RAM are reported as errors instead of raising |
| `Hardware/__init__.py` | 84 | a new `HWRegister` helper class |
| `gui_utils.py` | 14 | progress output |
| `utils.py` | 7 | small |
| `Connection/usblib.py` | 6 | USB reads pass a timeout |
| `Filesystem/mtkdafs.py` | 4 | small |
| `Exploit/heapbait.py` | 2 | small |

Only at the pin: `Library/Hardware/hwcrypto_ssr.py`, `Darwin/` (libusb),
`Windows/arm64`.

The larger difference is not in mtkclient. The code that decides what to write
where (`src/flash_service.py`, `src/mtk_legacy_layout.py`) is Updater CE's,
not the 1.1.7 app's own, and it also patches mtkclient at run time
(`src/mtk_api.py`, `_apply_runtime_patches`).
