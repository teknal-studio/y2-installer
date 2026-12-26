# -*- mode: python ; coding: utf-8 -*-
# PyInstaller spec for y2-flash, the headless flashing engine.
# Run by flasher/build.sh. Modelled on upstream's macos.spec, without the app.

import ast
import importlib.util
import sys
from pathlib import Path

from PyInstaller.utils.hooks import collect_data_files, collect_submodules

HERE = Path(SPECPATH)  # noqa: F821
UPSTREAM = HERE / "upstream"
VENDOR_MTK = UPSTREAM / "vendor" / "mtkclient"
MTK_PACKAGE = VENDOR_MTK / "mtkclient"

sys.path.insert(0, str(UPSTREAM))
sys.path.insert(0, str(VENDOR_MTK))


def mtkclient_runtime_imports():
    """Modules the vendored mtkclient imports.

    mtkclient ships as plain source beside the program and is imported at run
    time, as upstream does, so PyInstaller never sees what it imports. This is
    upstream's own scan (macos.spec, `_mtkclient_runtime_imports`).
    """
    names = set()
    for py in MTK_PACKAGE.rglob("*.py"):
        try:
            tree = ast.parse(py.read_text(encoding="utf-8", errors="ignore"))
        except SyntaxError:
            continue
        for node in ast.walk(tree):
            if isinstance(node, ast.Import):
                names.update(alias.name for alias in node.names)
            elif isinstance(node, ast.ImportFrom) and node.module and node.level == 0:
                names.add(node.module)
                names.update(
                    f"{node.module}.{alias.name}" for alias in node.names if alias.name != "*"
                )
    found = set()
    for name in names:
        if name.split(".")[0] in ("mtkclient", "__future__"):
            continue
        try:
            if importlib.util.find_spec(name) is not None:
                found.add(name)
        except (ImportError, ValueError, AttributeError):
            pass
    return sorted(found)


# The engine's source goes in as data, in the layout `src/paths.py` looks for:
# <bundle>/mtkclient/mtkclient/... Left out: the Windows drivers, mtkclient's
# own GUI, and anything outside the package (upstream's repo has a
# hwparam.json there, which is device data and not ours to ship).
def mtkclient_datas():
    out = []
    skip_dirs = {"Windows", "gui", "__pycache__"}
    if sys.platform == "win32":
        skip_dirs.add("Darwin")
    for path in MTK_PACKAGE.rglob("*"):
        if not path.is_file():
            continue
        rel = path.relative_to(MTK_PACKAGE)
        if skip_dirs & set(rel.parts[:-1]) or path.suffix == ".pyc":
            continue
        out.append((str(path), str(Path("mtkclient") / "mtkclient" / rel.parent)))
    out.append((str(VENDOR_MTK / "LICENSE"), "mtkclient"))
    return out


datas = mtkclient_datas() + collect_data_files("libusb_package")

if sys.platform == "win32":
    # The pinned engine checks the PyInstaller bundle root for this DLL.
    # The parallel arm64 and libusb32 copies are for other architectures.
    LIBUSB = MTK_PACKAGE / "Windows" / "libusb-1.0.dll"
    if not LIBUSB.is_file():
        raise FileNotFoundError(LIBUSB)
    binaries = [(str(LIBUSB), ".")]
else:
    LIBUSB = MTK_PACKAGE / "Darwin" / "libusb-1.0.dylib"
    binaries = [(str(LIBUSB), ".")] if LIBUSB.exists() else []

hiddenimports = (
    collect_submodules("Cryptodome")
    + collect_submodules("usb")
    + collect_submodules("serial")
    + collect_submodules("libusb_package")
    + mtkclient_runtime_imports()
    + ["colorama", "capstone", "logging.config", "shiboken6", "src.mtk_api", "src.flash_service"]
)

a = Analysis(  # noqa: F821
    [str(HERE / "entry.py")],
    pathex=[str(UPSTREAM)],
    binaries=binaries,
    datas=datas,
    hiddenimports=hiddenimports,
    hookspath=[],
    runtime_hooks=[],
    # mtkclient is data (above). The rest is the app around the engine: the
    # window and what it draws with. The engine reaches `src.ui` in one place
    # only, a display name for an error dialog this program never shows.
    excludes=[
        "mtkclient",
        "src.ui",
        "src.tray",
        "PySide6.QtWidgets",
        "PySide6.QtGui",
        "PySide6.QtNetwork",
        "PySide6.QtSvg",
        "tkinter",
        "requests",
    ],
    noarchive=False,
)
pyz = PYZ(a.pure)  # noqa: F821
exe = EXE(  # noqa: F821
    pyz,
    a.scripts,
    [],
    exclude_binaries=True,
    name="y2-flash",
    console=True,
    upx=False,
    strip=False,
)
coll = COLLECT(exe, a.binaries, a.datas, name="y2-flash", upx=False, strip=False)  # noqa: F821
