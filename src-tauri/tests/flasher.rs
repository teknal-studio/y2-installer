//! Driving the flasher: reading its lines, running it, stopping it.
//! No test starts the real tool; shell scripts stand in for it.

#[cfg(unix)]
use std::fs;
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
#[cfg(unix)]
use std::path::PathBuf;
use std::time::Duration;
#[cfg(unix)]
use std::time::Instant;

use y2_updater::error::Error;
use y2_updater::flasher::{
    is_busy_name, parse_line, FakeFlasher, FlashEvent, Flasher,
};

#[cfg(unix)]
use y2_updater::flasher::{BusyProgram, MacFlasher};

const OLD_NO_IMAGES: &str = include_str!("../../docs/flasher-output/2026-12-02-no-image-files.txt");
const OLD_WAITING: &str = include_str!("../../docs/flasher-output/2026-12-02-waiting-no-device.txt");
const NEW_NO_IMAGES: &str =
    include_str!("../../docs/flasher-output/2026-12-02-bundled-no-image-files.txt");
const NEW_WAITING: &str =
    include_str!("../../docs/flasher-output/2026-12-02-bundled-waiting-no-device.txt");

fn events(text: &str) -> Vec<FlashEvent> {
    text.lines().filter_map(parse_line).collect()
}

fn steps(ev: &[FlashEvent]) -> Vec<&str> {
    ev.iter()
        .filter_map(|e| match e {
            FlashEvent::Step(s) => Some(s.as_str()),
            _ => None,
        })
        .collect()
}

fn progress(ev: &[FlashEvent]) -> Vec<u8> {
    ev.iter()
        .filter_map(|e| match e {
            FlashEvent::Progress(p) => Some(*p),
            _ => None,
        })
        .collect()
}

fn result(ev: &[FlashEvent]) -> Option<(bool, &str)> {
    ev.iter().find_map(|e| match e {
        FlashEvent::Result { ok, code } => Some((*ok, code.as_str())),
        _ => None,
    })
}

#[test]
fn parses_each_kind_of_line() {
    assert_eq!(parse_line("[STEP] WAITING"), Some(FlashEvent::Step("WAITING".into())));
    assert_eq!(parse_line("[PROGRESS] 42"), Some(FlashEvent::Progress(42)));
    assert_eq!(
        parse_line("[LOG] Found 12 partition image(s)"),
        Some(FlashEvent::Log("Found 12 partition image(s)".into()))
    );
    assert_eq!(
        parse_line("[RESULT] 0 NO_IMAGE_FILES"),
        Some(FlashEvent::Result { ok: false, code: "NO_IMAGE_FILES".into() })
    );
    // a line ending as Windows writes it
    assert_eq!(parse_line("[PROGRESS] 7\r"), Some(FlashEvent::Progress(7)));
}

#[test]
fn parses_action_partition_progress_and_eta() {
    assert_eq!(
        parse_line("[ACTION] Waiting for MTK device... Power off device and connect USB."),
        Some(FlashEvent::Action(
            "Waiting for MTK device... Power off device and connect USB.".into()
        ))
    );
    assert_eq!(
        parse_line("[PARTITION_PROGRESS] ANDROID 1048576/859826928"),
        Some(FlashEvent::Partition { name: "ANDROID".into(), done: 1048576, total: 859826928 })
    );
    assert_eq!(parse_line("[ETA] 95"), Some(FlashEvent::Eta(95)));
    assert_eq!(parse_line("[ETA] 95.4"), Some(FlashEvent::Eta(95)));
}

#[test]
fn ignores_other_lines_and_bad_progress() {
    for line in [
        "",
        "...........",
        "fuse library not installed",
        "Preloader - [LIB]: Status: Handshake failed, retrying...",
        "2026-12-02 23:07:44,742 INFO src.sleep_inhibit: Holding the system awake",
        "[LIBUSB] path=/x/libusb-1.0.dylib loaded=1",
        "[PROGRESS] 101",
        "[PROGRESS] -1",
        "[PROGRESS] lots",
        "[PROGRESS]",
        "[PARTITION_PROGRESS] ANDROID",
        "[PARTITION_PROGRESS] ANDROID x/y",
        "[ETA] soon",
        "[RESULT]",
        "  [STEP] indented is not a tag",
    ] {
        assert_eq!(parse_line(line), None, "{line:?}");
    }
}

#[test]
fn colour_codes_are_stripped() {
    assert_eq!(
        parse_line("\x1b[92m[STEP] WRITE\x1b[0m"),
        Some(FlashEvent::Step("WRITE".into()))
    );
    assert_eq!(parse_line("\x1b[31m...........\x1b[0m"), None);
}

/// While it writes, the bundled engine reports progress to one decimal
/// place. Dropping those lines left the bar still for the whole write.
#[test]
fn progress_with_a_decimal_counts() {
    assert_eq!(parse_line("[PROGRESS] 45.3"), Some(FlashEvent::Progress(45)));
    assert_eq!(parse_line("[PROGRESS] 100.0"), Some(FlashEvent::Progress(100)));
    assert_eq!(parse_line("[PROGRESS] 8.9"), Some(FlashEvent::Progress(8)));
    for line in ["[PROGRESS] 100.5", "[PROGRESS] -0.5", "[PROGRESS] nan", "[PROGRESS] inf"] {
        assert_eq!(parse_line(line), None, "{line}");
    }
}

/// The bundled engine ends a good flash with `[RESULT] 1` and no code; every
/// failure it reports carries one. Seen on Ben's Y2, 2026-12-05.
#[test]
fn a_one_with_no_code_is_success() {
    for line in ["[RESULT] 1", "[RESULT] 1 ", "[RESULT] 1 \r\n"] {
        assert_eq!(
            parse_line(line),
            Some(FlashEvent::Result { ok: true, code: String::new() }),
            "{line:?}"
        );
    }
}

#[test]
fn only_flash_ok_is_success() {
    assert_eq!(
        parse_line("[RESULT] 1 FLASH_OK"),
        Some(FlashEvent::Result { ok: true, code: "FLASH_OK".into() })
    );
    for (line, code) in [
        ("[RESULT] 0 FLASH_OK", "FLASH_OK"),
        ("[RESULT] 1 SOMETHING_ELSE", "SOMETHING_ELSE"),
        ("[RESULT] 0", ""),
        ("[RESULT] 0 DETECT_TIMEOUT", "DETECT_TIMEOUT"),
        ("[RESULT] 0 [Errno 5] Input/output error", "[Errno 5] Input/output error"),
    ] {
        assert_eq!(
            parse_line(line),
            Some(FlashEvent::Result { ok: false, code: code.into() }),
            "{line}"
        );
    }
}

#[test]
fn recorded_no_image_files_run_ends_in_a_failed_result() {
    for text in [OLD_NO_IMAGES, NEW_NO_IMAGES] {
        let ev = events(text);
        assert_eq!(result(&ev), Some((false, "NO_IMAGE_FILES")));
        assert_eq!(ev.last(), Some(&FlashEvent::Result { ok: false, code: "NO_IMAGE_FILES".into() }));
    }
}

#[test]
fn recorded_waiting_run_has_one_step_one_progress_and_no_result() {
    // the manufacturer's 1.1.7 tool, colour codes and all
    let ev = events(OLD_WAITING);
    assert_eq!(steps(&ev), ["WAITING"]);
    assert_eq!(progress(&ev), [8]);
    assert_eq!(result(&ev), None);
    assert!(ev.contains(&FlashEvent::Log("Found 12 partition image(s)".into())));
}

#[test]
fn recorded_waiting_run_of_the_bundled_flasher_stays_at_please_wait() {
    let ev = events(NEW_WAITING);
    assert!(steps(&ev).iter().all(|s| *s == "PLEASE_WAIT"), "{:?}", steps(&ev));
    assert!(!steps(&ev).is_empty());
    assert!(progress(&ev).iter().all(|p| *p == 0));
    assert_eq!(result(&ev), None);
    assert!(ev.contains(&FlashEvent::Action(
        "Waiting for MTK device... Power off device and connect USB.".into()
    )));
}

/// One launcher for every stand-in flasher, kept between test runs. It runs
/// the `script.sh` in the folder it is given as the ROM folder.
///
/// macOS checks a newly written program the first time it is run, which can
/// take over a second: long enough to trip a test's wait timer. A script
/// that `sh` only reads is not checked, so the launcher is the one program
/// and it is written once.
#[cfg(unix)]
fn launcher() -> PathBuf {
    static LAUNCHER: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    LAUNCHER
        .get_or_init(|| {
            let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join("stand-in-y2-flash");
            let text = "#!/bin/sh\nexec /bin/sh \"$2/script.sh\" \"$@\"\n";
            if fs::read_to_string(&path).ok().as_deref() != Some(text) {
                let fresh = path.with_extension(std::process::id().to_string());
                fs::write(&fresh, text).unwrap();
                fs::set_permissions(&fresh, fs::Permissions::from_mode(0o755)).unwrap();
                fs::rename(&fresh, &path).unwrap();
            }
            // pay for the system's first look now, not inside a timed test
            let _ = std::process::Command::new(&path).args(["", "/nowhere"]).output();
            path
        })
        .clone()
}

/// A stand-in flasher: a shell script in its own folder, which is also the
/// ROM folder it is handed.
#[cfg(unix)]
struct Tool {
    dir: tempfile::TempDir,
}

#[cfg(unix)]
impl Tool {
    fn new(body: &str) -> Tool {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("script.sh"), format!("{body}\n")).unwrap();
        Tool { dir }
    }

    fn flasher(&self) -> MacFlasher {
        MacFlasher::at(launcher())
    }

    fn file(&self, name: &str) -> PathBuf {
        self.dir.path().join(name)
    }

    fn run(&self, wait: Duration) -> (Result<(), Error>, Vec<FlashEvent>) {
        let mut seen = Vec::new();
        let r = self.flasher().flash(self.dir.path(), "scatter.txt", wait, &mut |e| seen.push(e));
        (r, seen)
    }
}

#[cfg(unix)]
fn alive(pid: i32) -> bool {
    // signal 0 only asks whether the process exists
    unsafe { libc::kill(pid, 0) == 0 }
}

/// Dead and collected. A killed process whose parent has also gone takes a
/// moment to be collected by the system, so look for up to two seconds.
#[cfg(unix)]
fn gone(pid: i32) -> bool {
    let until = Instant::now() + Duration::from_secs(2);
    while alive(pid) {
        if Instant::now() >= until {
            return false;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    true
}

#[cfg(unix)]
fn pids(file: &Path) -> Vec<i32> {
    fs::read_to_string(file).unwrap().split_whitespace().map(|p| p.parse().unwrap()).collect()
}

fn flash_code(r: Result<(), Error>) -> String {
    match r {
        Err(Error::Flash(code)) => code,
        other => panic!("expected a flasher failure, got {other:?}"),
    }
}

#[cfg(unix)]
#[test]
fn events_arrive_in_order() {
    let tool = Tool::new(
        "echo '[STEP] DETECT'\necho '[PROGRESS] 12'\necho chatter\necho '[STEP] WRITE'\n\
         echo '[PROGRESS] 100'\necho '[RESULT] 1 FLASH_OK'",
    );
    let (r, seen) = tool.run(Duration::from_secs(10));
    assert!(r.is_ok(), "{r:?}");
    assert_eq!(
        seen,
        [
            FlashEvent::Step("DETECT".into()),
            FlashEvent::Progress(12),
            FlashEvent::Step("WRITE".into()),
            FlashEvent::Progress(100),
            FlashEvent::Result { ok: true, code: "FLASH_OK".into() },
        ]
    );
}

#[cfg(unix)]
#[test]
fn the_tool_is_given_the_rom_the_scatter_and_the_chip() {
    let tool = Tool::new("echo \"[LOG] $1|$2|$3|$4\"\necho '[RESULT] 1 FLASH_OK'");
    let (r, seen) = tool.run(Duration::from_secs(10));
    assert!(r.is_ok());
    let rom = tool.dir.path().display().to_string();
    assert_eq!(
        seen[0],
        FlashEvent::Log(format!("--flash-cli|{rom}|{rom}/scatter.txt|MT6582"))
    );
}

#[cfg(unix)]
#[test]
fn lines_on_stderr_are_read_too() {
    let tool = Tool::new("echo '[STEP] DETECT' >&2\nsleep 0.2\necho '[RESULT] 1 FLASH_OK'");
    let (r, seen) = tool.run(Duration::from_secs(10));
    assert!(r.is_ok());
    assert_eq!(steps(&seen), ["DETECT"]);
}

#[cfg(unix)]
#[test]
fn a_failed_result_is_the_flashers_own_code() {
    let tool = Tool::new("echo '[RESULT] 0 NO_IMAGE_FILES'\nexit 1");
    let (r, _) = tool.run(Duration::from_secs(10));
    assert_eq!(flash_code(r), "NO_IMAGE_FILES");
}

#[cfg(unix)]
#[test]
fn process_without_a_result_is_a_failure() {
    let tool = Tool::new("echo '[STEP] DETECT'\necho '[PROGRESS] 50'\nexit 0");
    let (r, seen) = tool.run(Duration::from_secs(10));
    assert_eq!(flash_code(r), "NO_RESULT");
    assert_eq!(progress(&seen), [50]);
}

#[cfg(unix)]
#[test]
fn a_tool_that_waits_forever_is_stopped_and_reported_as_detect_timeout() {
    let tool = Tool::new(
        "echo '[STEP] PLEASE_WAIT'\necho '[PROGRESS] 0'\n\
         echo '[ACTION] Waiting for MTK device...'\n\
         sleep 60 &\necho \"$$ $!\" > \"$(dirname \"$0\")/pids\"\nwait",
    );
    let started = Instant::now();
    let (r, seen) = tool.run(Duration::from_millis(1500));
    assert_eq!(flash_code(r), "DETECT_TIMEOUT");
    assert!(started.elapsed() < Duration::from_secs(8), "{:?}", started.elapsed());
    assert_eq!(steps(&seen), ["PLEASE_WAIT"]);
    // neither the tool nor the helper it started is left behind
    for pid in pids(&tool.file("pids")) {
        assert!(gone(pid), "process {pid} is still running");
    }
}

#[cfg(unix)]
#[test]
fn the_old_tools_waiting_value_does_not_stop_the_timer() {
    let tool = Tool::new("echo '[STEP] WAITING'\necho '[PROGRESS] 8'\nsleep 60");
    let (r, _) = tool.run(Duration::from_millis(1500));
    assert_eq!(flash_code(r), "DETECT_TIMEOUT");
}

#[cfg(unix)]
#[test]
fn a_tool_that_ignores_the_polite_signal_is_killed() {
    let tool = Tool::new("trap '' TERM\necho '[STEP] PLEASE_WAIT'\necho $$ > \"$(dirname \"$0\")/pids\"\nsleep 60");
    let started = Instant::now();
    let (r, _) = tool.run(Duration::from_millis(1500));
    assert_eq!(flash_code(r), "DETECT_TIMEOUT");
    assert!(started.elapsed() < Duration::from_secs(8), "{:?}", started.elapsed());
    for pid in pids(&tool.file("pids")) {
        assert!(gone(pid), "process {pid} is still running");
    }
}

/// Quitting the app while it waits for a player must not leave a flasher
/// behind: it would wait for hours and write the next Y2 plugged in, unseen.
#[cfg(unix)]
#[test]
fn a_waiting_flasher_can_be_stopped_from_outside() {
    let tool = Tool::new("echo '[STEP] PLEASE_WAIT'\necho $$ > \"$(dirname \"$0\")/pids\"\nsleep 60");
    let flasher = tool.flasher();
    let stopper = flasher.stopper();
    let dir = tool.dir.path().to_path_buf();
    let run = std::thread::spawn(move || {
        flasher.flash(&dir, "scatter.txt", Duration::from_secs(30), &mut |_| {})
    });
    let started = Instant::now();
    while !tool.file("pids").exists() {
        assert!(started.elapsed() < Duration::from_secs(5), "the tool never started");
        std::thread::sleep(Duration::from_millis(20));
    }
    stopper.stop();
    assert!(run.join().unwrap().is_err());
    assert!(started.elapsed() < Duration::from_secs(8), "{:?}", started.elapsed());
    for pid in pids(&tool.file("pids")) {
        assert!(gone(pid), "process {pid} is still running");
    }
    // nothing is running now: stopping again must touch nothing
    stopper.stop();
}

#[cfg(unix)]
#[test]
fn the_timer_is_off_once_flashing_starts() {
    let tool = Tool::new(
        "echo '[STEP] DETECT'\necho '[PROGRESS] 12'\nsleep 3\necho '[RESULT] 1 FLASH_OK'",
    );
    let (r, _) = tool.run(Duration::from_millis(1500));
    assert!(r.is_ok(), "{r:?}");
}

#[cfg(unix)]
#[test]
fn a_helper_left_running_after_the_result_does_not_hang_the_app() {
    // the helper keeps the output open; the result has already come
    let tool = Tool::new(
        "sleep 60 &\necho \"$!\" > \"$(dirname \"$0\")/pids\"\necho '[RESULT] 1 FLASH_OK'\nexit 0",
    );
    let started = Instant::now();
    let (r, _) = tool.run(Duration::from_secs(30));
    assert!(r.is_ok(), "{r:?}");
    assert!(started.elapsed() < Duration::from_secs(8), "{:?}", started.elapsed());
    for pid in pids(&tool.file("pids")) {
        assert!(gone(pid), "process {pid} is still running");
    }
}

#[cfg(unix)]
#[test]
fn locate_finds_the_flasher_in_the_apps_resources() {
    let dir = tempfile::tempdir().unwrap();
    fs::create_dir(dir.path().join("y2-flash")).unwrap();
    let program = dir.path().join("y2-flash").join("y2-flash");
    fs::write(&program, "#!/bin/sh\n").unwrap();
    fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
    assert!(MacFlasher::locate(dir.path()).is_ok());
}

#[cfg(unix)]
#[test]
fn locate_fails_when_the_sidecar_is_missing() {
    let dir = tempfile::tempdir().unwrap();
    assert!(matches!(MacFlasher::locate(dir.path()), Err(Error::NoFlasher)));
    // there, but not something that can be run
    fs::create_dir(dir.path().join("y2-flash")).unwrap();
    let program = dir.path().join("y2-flash").join("y2-flash");
    fs::write(&program, "#!/bin/sh\n").unwrap();
    fs::set_permissions(&program, fs::Permissions::from_mode(0o644)).unwrap();
    assert!(matches!(MacFlasher::locate(dir.path()), Err(Error::NoFlasher)));
}

#[test]
fn busy_program_names() {
    for name in [
        "FwUpdateManagerd",
        "DJM-A9 AutoLauncherd",
        "XDJ-AZ AutoLauncher",
        "Android File Transfer Agent",
        "InnioasisUpdater",
        "Innioasis Updater",
        "y2-flash",
        "/Library/Application Support/Pioneer/FwUpdateManagerd",
        "/Applications/InnioasisUpdater.app/Contents/MacOS/InnioasisUpdater",
    ] {
        assert!(is_busy_name(name), "{name}");
    }
    for name in ["Finder", "rekordbox", "launchd", "Android Studio", "y2-updater", ""] {
        assert!(!is_busy_name(name), "{name}");
    }
}

#[cfg(unix)]
#[test]
fn quit_leaves_alone_anything_that_is_not_a_busy_program() {
    let mut child = std::process::Command::new("sleep").arg("30").spawn().unwrap();
    let tool = Tool::new("exit 0");
    let named = [BusyProgram { name: "FwUpdateManagerd".into(), pid: child.id() as i32 }];
    // the name is one we'd quit, but the process with that pid is `sleep`
    tool.flasher().quit(&named).unwrap();
    std::thread::sleep(Duration::from_millis(200));
    assert!(alive(child.id() as i32));
    child.kill().unwrap();
    child.wait().unwrap();
}

#[test]
fn the_fake_flasher_replays_its_script() {
    let ok = FakeFlasher {
        script: vec![
            FlashEvent::Step("WRITE".into()),
            FlashEvent::Result { ok: true, code: "FLASH_OK".into() },
        ],
    };
    let mut seen = Vec::new();
    ok.flash(Path::new("/rom"), "s.txt", Duration::ZERO, &mut |e| seen.push(e)).unwrap();
    assert_eq!(seen, ok.script);
    assert!(ok.busy_programs().is_empty());

    let failed = FakeFlasher {
        script: vec![FlashEvent::Result { ok: false, code: "DETECT_TIMEOUT".into() }],
    };
    assert_eq!(
        flash_code(failed.flash(Path::new("/rom"), "s.txt", Duration::ZERO, &mut |_| {})),
        "DETECT_TIMEOUT"
    );
    let silent = FakeFlasher { script: vec![] };
    assert_eq!(
        flash_code(silent.flash(Path::new("/rom"), "s.txt", Duration::ZERO, &mut |_| {})),
        "NO_RESULT"
    );
}

/// By hand, with the real bundled flasher (`flasher/build.sh`) and no player
/// attached: `cargo test --test flasher -- --ignored --nocapture`.
#[cfg(unix)]
#[test]
#[ignore]
fn the_bundled_flasher_by_hand() {
    let resources = Path::new(env!("CARGO_MANIFEST_DIR")).join("binaries");
    let flasher = MacFlasher::locate(&resources).unwrap();
    let empty = tempfile::tempdir().unwrap();

    let mut seen = Vec::new();
    let r = flasher.flash(empty.path(), "none.txt", Duration::from_secs(60), &mut |e| seen.push(e));
    println!("empty folder: {r:?}\n{seen:#?}");
    assert_eq!(flash_code(r), "NO_IMAGE_FILES");

    if let Ok(rom) = std::env::var("Y2_ROM_DIR") {
        let mut seen = Vec::new();
        let started = Instant::now();
        let r = flasher.flash(
            Path::new(&rom),
            "MT6582_Android_scatter.txt",
            Duration::from_secs(8),
            &mut |e| seen.push(e),
        );
        println!("no player, 8 s: {r:?} after {:.1?}\n{seen:#?}", started.elapsed());
        assert_eq!(flash_code(r), "DETECT_TIMEOUT");
        assert!(flasher.busy_programs().iter().all(|p| p.name != "y2-flash"));
    }
}
