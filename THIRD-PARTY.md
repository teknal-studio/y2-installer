# Third-party software

The app is GPL-3.0-or-later (see `LICENSE`). It ships `y2-flash`, a helper
built from other people's work. `flasher/README.md` says how it is built.

| Part | Licence | Source |
|---|---|---|
| mtkclient, the Y1 community's fork (Bjoern Kerler and contributors) | GPL-3.0 | `vendor/mtkclient` in [y1-community/updater-ce-neo](https://github.com/y1-community/updater-ce-neo) at the commit in `flasher/PIN` |
| Updater CE's install engine (`src/`, Ryan Specter and contributors) | MIT, see the note below | the same repository and commit |
| PySide6 and Qt (QtCore only) | LGPL-3.0 | <https://code.qt.io/cgit/pyside/pyside-setup.git/> |
| pyusb | BSD-3-Clause | <https://github.com/pyusb/pyusb> |
| libusb | LGPL-2.1 | <https://github.com/libusb/libusb> |
| libusb-package | Apache-2.0 | <https://github.com/pyocd/libusb-package> |
| PyCryptodome, PyCryptodomeX | BSD-2-Clause, with parts public domain or MIT | <https://github.com/Legrandin/pycryptodome> |
| pyserial | BSD-3-Clause | <https://github.com/pyserial/pyserial> |
| Capstone | BSD-3-Clause | <https://github.com/capstone-engine/capstone> |
| colorama | BSD-3-Clause | <https://github.com/tartley/colorama> |
| Python | PSF-2.0 | <https://www.python.org> |
| PyInstaller bootloader | GPL-2.0-or-later with an exception for bundled programs | <https://github.com/pyinstaller/pyinstaller> |

Exact versions are in `flasher/requirements.txt` and `flasher/PIN`.
The Windows x64 bundle includes the user-mode `libusb-1.0.dll` from
`vendor/mtkclient/mtkclient/Windows` at that pin.

The app's two typefaces ship inside it:

| Typeface | Licence | Source |
|---|---|---|
| Chakra Petch (The Chakra Petch Project Authors) | OFL-1.1 | <https://github.com/m4rc1e/Chakra-Petch> |
| Atkinson Hyperlegible Next (The Atkinson Hyperlegible Next Project Authors) | OFL-1.1 | <https://github.com/googlefonts/atkinson-hyperlegible-next> |

## Notes

**Updater CE's licence line.** Its `LICENSE` says the code in `src/` "is
provided for evaluation under the MIT License, unless the project maintainers
choose otherwise before distribution." We use it as MIT. `flasher/entry.py`
contains two branches of its `src/app.py`.

**MediaTek download agents.** mtkclient carries MediaTek's download agent
binaries in `mtkclient/Loader`, and the engine sends one to the player to
flash it. They come with mtkclient as its repository publishes them. They are
MediaTek's, not covered by the GPL.

**Qt under the LGPL.** `y2-flash` is a folder, not one file, so the Qt and
PySide6 libraries in it can be replaced.
