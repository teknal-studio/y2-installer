#![cfg(windows)]

use std::{fs, path::PathBuf, process::Command, sync::OnceLock, time::Duration};

use windows_sys::Win32::{
    Foundation::{CloseHandle, WAIT_OBJECT_0},
    System::Threading::{OpenProcess, PROCESS_SYNCHRONIZE, WaitForSingleObject},
};
use y2_updater::{
    error::Error,
    flasher::{FlashEvent, Flasher, WindowsFlasher},
};

fn fixture() -> &'static PathBuf {
    static PROGRAM: OnceLock<(tempfile::TempDir, PathBuf)> = OnceLock::new();
    &PROGRAM
        .get_or_init(|| {
            let dir = tempfile::tempdir().unwrap();
            let program = dir.path().join("flasher.exe");
            let source =
                PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/flasher.rs");
            assert!(
                Command::new("rustc")
                    .arg(source)
                    .arg("-o")
                    .arg(&program)
                    .status()
                    .unwrap()
                    .success()
            );
            (dir, program)
        })
        .1
}

fn scenario(mode: &str) -> tempfile::TempDir {
    let dir = tempfile::Builder::new()
        .prefix("Y2 測試 ")
        .tempdir()
        .unwrap();
    fs::write(dir.path().join("scenario"), mode).unwrap();
    dir
}

fn assert_child_stopped(dir: &tempfile::TempDir) {
    let pid = fs::read_to_string(dir.path().join("child"))
        .unwrap()
        .parse()
        .unwrap();
    unsafe {
        let handle = OpenProcess(PROCESS_SYNCHRONIZE, 0, pid);
        if !handle.is_null() {
            let state = WaitForSingleObject(handle, 3000);
            CloseHandle(handle);
            assert_eq!(state, WAIT_OBJECT_0);
        }
    }
}

#[test]
fn locate_requires_the_executable_and_runtime() {
    let dir = tempfile::tempdir().unwrap();
    let helper = dir.path().join("y2-flash");
    fs::create_dir(&helper).unwrap();
    fs::copy(fixture(), helper.join("y2-flash.exe")).unwrap();
    assert!(matches!(
        WindowsFlasher::locate(dir.path()),
        Err(Error::NoFlasher)
    ));
    fs::create_dir(helper.join("_internal")).unwrap();
    assert!(WindowsFlasher::locate(dir.path()).is_ok());
}

#[test]
fn timeout_ends_the_tree_and_retry_gets_a_new_run() {
    let dir = scenario("wait");
    let tool = WindowsFlasher::at(fixture().to_path_buf());
    let result = tool.flash(
        dir.path(),
        "scatter.txt",
        Duration::from_secs(2),
        &mut |_| {},
    );
    assert!(matches!(result, Err(Error::Flash(code)) if code == "DETECT_TIMEOUT"));
    assert_child_stopped(&dir);
    fs::write(dir.path().join("scenario"), "failure").unwrap();
    let result = tool.flash(
        dir.path(),
        "scatter.txt",
        Duration::from_secs(3),
        &mut |_| {},
    );
    assert!(matches!(result, Err(Error::Flash(code)) if code == "USB_DRIVER_MISSING"));
}

#[test]
fn stop_ends_a_waiting_tree_but_never_a_detected_write() {
    let tool = WindowsFlasher::at(fixture().to_path_buf());
    let stopper = tool.stopper();
    let waiting = scenario("wait");
    let result = tool.flash(
        waiting.path(),
        "scatter.txt",
        Duration::from_secs(10),
        &mut |event| {
            if event == FlashEvent::Step("PLEASE_WAIT".into()) {
                assert!(stopper.cancel_waiting());
            }
        },
    );
    assert!(result.is_err());
    assert_child_stopped(&waiting);

    let writing = scenario("write");
    tool.flash(
        writing.path(),
        "scatter.txt",
        Duration::from_secs(1),
        &mut |event| {
            if event == FlashEvent::Step("DETECT".into()) {
                assert!(!stopper.cancel_waiting());
            }
        },
    )
    .unwrap();
}

#[test]
fn detection_protects_the_write_before_the_ui_processes_it() {
    let tool = WindowsFlasher::at(fixture().to_path_buf());
    let stopper = tool.stopper();
    let dir = scenario("queued-detection");
    tool.flash(
        dir.path(),
        "scatter.txt",
        Duration::from_secs(1),
        &mut |event| {
            if event == FlashEvent::Step("PLEASE_WAIT".into()) {
                std::thread::sleep(Duration::from_millis(1200));
                assert!(!stopper.cancel_waiting());
            }
        },
    )
    .unwrap();
}

#[test]
fn installed_helpers_exclude_another_writer() {
    let resources = tempfile::tempdir().unwrap();
    let helper = resources.path().join("y2-flash");
    fs::create_dir_all(helper.join("_internal")).unwrap();
    fs::copy(fixture(), helper.join("y2-flash.exe")).unwrap();
    let tool = WindowsFlasher::locate(resources.path()).unwrap();
    let other = WindowsFlasher::locate(resources.path()).unwrap();
    let dir = scenario("write");
    tool.flash(
        dir.path(),
        "scatter.txt",
        Duration::from_secs(1),
        &mut |event| {
            if event == FlashEvent::Step("DETECT".into()) {
                let competing = other.flash(dir.path(), "scatter.txt", Duration::ZERO, &mut |_| {});
                assert!(matches!(competing, Err(Error::OtherFlasher)));
            }
        },
    )
    .unwrap();
}

#[test]
fn a_missing_result_fails_and_a_terminal_result_cleans_up_descendants() {
    let tool = WindowsFlasher::at(fixture().to_path_buf());
    let dir = scenario("missing-result");
    let result = tool.flash(
        dir.path(),
        "scatter.txt",
        Duration::from_secs(3),
        &mut |_| {},
    );
    assert!(matches!(result, Err(Error::Flash(code)) if code == "NO_RESULT"));

    let dir = scenario("result-with-child");
    tool.flash(
        dir.path(),
        "scatter.txt",
        Duration::from_secs(3),
        &mut |_| {},
    )
    .unwrap();
    assert_child_stopped(&dir);
}
