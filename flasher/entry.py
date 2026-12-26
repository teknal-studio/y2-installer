"""y2-flash: the headless flashing engine, and nothing else.

    y2-flash --flash-cli <rom dir> <scatter path> MT6582
    y2-flash --mtk-reset

This is the `--flash-cli` and `--mtk-reset` branches of `main()` in Updater
CE's `src/app.py` (MIT), at the commit named in `flasher/PIN`, kept line for
line so the engine behaves as it does there. `src/app.py` itself is not
imported: it brings in the window, the tray, the catalogue and the update
checks, none of which belong in a helper the TEKNAL STUDIO app runs.

`--mtk-reset` is here because the engine starts itself with it to reset the
device (`src/mtk_api.py`, `fire_mtk_reset`).
"""

import logging
import os
import signal
import sys
import time
from pathlib import Path

if not getattr(sys, "frozen", False):
    # from a checkout: flasher/upstream holds the `src` package
    sys.path.insert(0, str(Path(__file__).resolve().parent / "upstream"))


def mtk_reset() -> None:
    from argparse import ArgumentParser, Namespace

    from src import mtk_api

    mtk_api._ensure_imports()
    from mtkclient.Library.mtk_main import Main

    args = Namespace(
        cmd="reset",
        debugmode=False,
        loglevel=logging.INFO,
        loader=None,
        preloader=None,
        auth=None,
        cert=None,
        is_brom=False,
        ptype=None,
        socid=None,
        crash=None,
        gpt_num_part_entries=None,
        gpt_part_entry_size=None,
        gpt_part_entry_start_lba=None,
        offset=None,
        length=None,
        step=None,
        sectors=None,
        filename=None,
        parttype=None,
        subcmd=None,
        metamode=None,
    )
    try:
        Main(args).run(ArgumentParser())
        sys.exit(0)
    except SystemExit as se:
        sys.exit(se.code)
    except Exception as e:
        logging.getLogger(__name__).debug("mtk reset error: %s", e)
        sys.exit(1)


def flash_cli() -> None:
    from PySide6.QtCore import QCoreApplication, Qt

    from src import flash_service, mtk_api, process_guard
    from src.flash_service import FlashWorker

    # The one place the engine reaches into the window code: a backend's
    # display name, for a dialog this program never shows (a checksum stall
    # where SP Flash Tool is also available). The window code is not bundled,
    # so give the name directly instead of letting that import fail mid-flash.
    flash_service._install_method_label = lambda method: {
        "mtk": "MTKClient",
        "sp": "SP Flash Tool",
    }.get(method, str(method))

    cli_app = QCoreApplication(sys.argv)  # noqa: F841  (the worker's signals need it alive)
    libusb = mtk_api.libusb_status()
    print(
        f"[LIBUSB] path={libusb.get('path') or 'not found'} "
        f"loaded={int(bool(libusb.get('loaded')))}",
        flush=True,
    )
    cli_pos = [a for a in sys.argv[2:] if not a.startswith("--")]
    extract_dir = cli_pos[0]
    scatter_file = cli_pos[1]
    scatter_platform = cli_pos[2] if len(cli_pos) >= 3 else ""
    package_path = cli_pos[3] if len(cli_pos) >= 4 else ""
    model = cli_pos[4] if len(cli_pos) >= 5 else ""
    da_file = cli_pos[5] if len(cli_pos) >= 6 else ""
    auth_file = cli_pos[6] if len(cli_pos) >= 7 else ""

    worker = FlashWorker(
        package_path=package_path or "dummy.zip",
        method="mtk",
        pre_extracted_dir=extract_dir,
        model=model,
        da_file=da_file,
        auth_file=auth_file,
        keep_data="--keep-data" in sys.argv,
        is_rockbox="--rockbox" in sys.argv,
    )
    worker.progress.connect(lambda x: print(f"[PROGRESS] {x}", flush=True))
    worker.step_changed.connect(lambda x: print(f"[STEP] {x}", flush=True))
    worker.log_message.connect(lambda x: print(f"[LOG] {x}", flush=True))
    worker.action_changed.connect(lambda x: print(f"[ACTION] {x}", flush=True))
    worker.partition_progress_changed.connect(
        lambda x: print(f"[PARTITION_PROGRESS] {x}", flush=True)
    )
    worker.eta_changed.connect(lambda x: print(f"[ETA] {x}", flush=True))

    process_guard.begin_install_session(reason="headless install")

    result_emitted = False

    def on_finished(ok, msg):
        nonlocal result_emitted
        result_emitted = True
        print(f"[RESULT] {int(ok)} {msg}", flush=True)
        process_guard.end_install_session(reason="headless install finished")
        os._exit(0 if ok else 1)

    worker.finished.connect(on_finished, Qt.ConnectionType.DirectConnection)

    def handle_sigterm(signum=None, frame=None):
        worker.cancel()
        process_guard.end_install_session(reason="headless install interrupted")
        time.sleep(0.5)
        os._exit(1)

    if os.name != "nt":
        signal.signal(signal.SIGTERM, handle_sigterm)
        signal.signal(signal.SIGINT, handle_sigterm)

    try:
        worker._flash_via_mtkclient_core(
            Path(extract_dir),
            Path(scatter_file),
            scatter_platform,
            da_file=da_file,
            auth_file=auth_file,
        )
    except SystemExit:
        raise
    except BaseException as e:
        if not result_emitted:
            print(f"[RESULT] 0 {e}", flush=True)
            process_guard.end_install_session(reason="headless install exception")
        os._exit(1)

    if not result_emitted:
        print("[RESULT] 0 MTK_FLASH_UNEXPECTED_EXIT", flush=True)
        process_guard.end_install_session(reason="headless install unexpected exit")
        os._exit(1)


def main() -> None:
    if os.name == "nt":
        # The app reads both redirected streams as UTF-8, including paths
        # that cannot be written with the current Windows ANSI code page.
        for stream in (sys.stdout, sys.stderr):
            if stream is not None:
                stream.reconfigure(encoding="utf-8", errors="backslashreplace")

    from src import quiet_subprocess, runtime_guard

    quiet_subprocess.install()
    runtime_guard.pin_singletons()
    # as upstream, but to stderr only: no log file in the user's folders
    logging.basicConfig(
        level=logging.INFO,
        format="%(asctime)s %(levelname)s %(name)s: %(message)s",
    )

    mode = sys.argv[1] if len(sys.argv) >= 2 else ""
    if mode in ("--mtk-reset", "--reset"):
        mtk_reset()
    elif mode == "--flash-cli" and len(sys.argv) >= 4:
        flash_cli()
    else:
        print("usage: y2-flash --flash-cli <rom dir> <scatter path> MT6582", file=sys.stderr)
        sys.exit(2)


if __name__ == "__main__":
    main()
