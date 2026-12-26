//! The whole install as one run: fetch, build, logo, flash, with progress.
//! A local server stands in for the release, a recorder for the flasher.
//! Synthetic files only, never firmware.
mod common;

use std::collections::HashMap;
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use common::{noise, Server};
use flate2::write::ZlibEncoder;
use flate2::Compression;
use serde_json::{json, Value};
use y2_updater::error::{Error, Failure};
use y2_updater::flasher::{BusyProgram, FlashEvent, Flasher};
use y2_updater::hash::sha256_bytes;
use y2_updater::install::{
    check_logo, downloads_dir, flash_zip, install, logo_preview, Dirs, Event, KitSource, Options, Session, Step, NEED_FREE,
};
use y2_updater::splash::{H, W};

const SCATTER: &[u8] = b"- partition_name: ANDROID\n  file_name: system.img\n";
/// The real slot's size: forty JPEG frames have to fit.
const SLOT: u64 = 658_280;
const RANGES: [(u64, u64); 2] = [(4096, 300_000), (400_000, 358_280)];

/// An MTK logo.bin holding these raw images (see tests/splash.rs).
fn make_logo_bin(images: &[Vec<u8>]) -> Vec<u8> {
    let blobs: Vec<Vec<u8>> = images
        .iter()
        .map(|i| {
            let mut e = ZlibEncoder::new(Vec::new(), Compression::default());
            e.write_all(i).unwrap();
            e.finish().unwrap()
        })
        .collect();
    let n = blobs.len() as u32;
    let mut offs = Vec::new();
    let mut pos = 8 + 4 * n;
    for b in &blobs {
        offs.push(pos);
        pos += b.len() as u32;
    }
    let mut body = Vec::new();
    body.extend(n.to_le_bytes());
    body.extend(pos.to_le_bytes());
    for o in offs {
        body.extend(o.to_le_bytes());
    }
    for b in &blobs {
        body.extend(b);
    }
    let mut out = Vec::new();
    out.extend(0x5888_1688u32.to_le_bytes());
    out.extend((body.len() as u32).to_le_bytes());
    out.extend(b"LOGO");
    out.resize(40, 0);
    out.resize(512, 0xFF);
    out.extend(body);
    out
}

/// One flash: the scatter name, and every file in the folder by name.
type Flashed = (String, HashMap<String, Vec<u8>>);

/// A flasher that keeps what it was handed and plays back a script.
struct Recorder {
    session: Arc<Session>,
    script: Vec<FlashEvent>,
    busy: Mutex<Vec<BusyProgram>>,
    quits: Mutex<usize>,
    /// programs that ignore being asked to quit
    stubborn: Mutex<bool>,
    flashes: Mutex<Vec<Flashed>>,
    /// could the app be quit, after each scripted line
    could_quit: Mutex<Vec<bool>>,
    /// would quitting have stopped the flasher, after each scripted line
    would_stop: Mutex<Vec<bool>>,
}

impl Flasher for Recorder {
    fn busy_programs(&self) -> Vec<BusyProgram> {
        self.busy.lock().unwrap().clone()
    }

    fn quit(&self, _programs: &[BusyProgram]) -> Result<(), Error> {
        *self.quits.lock().unwrap() += 1;
        if !*self.stubborn.lock().unwrap() {
            self.busy.lock().unwrap().clear();
        }
        Ok(())
    }

    fn flash(
        &self,
        rom: &Path,
        scatter: &str,
        _wait: Duration,
        on: &mut dyn FnMut(FlashEvent),
    ) -> Result<(), Error> {
        let files = fs::read_dir(rom)
            .unwrap()
            .map(|e| e.unwrap())
            .map(|e| (e.file_name().into_string().unwrap(), fs::read(e.path()).unwrap()))
            .collect();
        self.flashes.lock().unwrap().push((scatter.to_string(), files));
        let mut result = None;
        for event in &self.script {
            if let FlashEvent::Result { ok, code } = event {
                result = Some((*ok, code.clone()));
            }
            on(event.clone());
            self.could_quit.lock().unwrap().push(self.session.can_quit());
            self.would_stop.lock().unwrap().push(self.session.stop_waiting_flasher());
        }
        match result {
            Some((true, _)) => Ok(()),
            Some((false, code)) => Err(Error::Flash(code)),
            None => Err(Error::Flash("NO_RESULT".into())),
        }
    }
}

fn good_run() -> Vec<FlashEvent> {
    vec![
        FlashEvent::Step("PLEASE_WAIT".into()),
        FlashEvent::Progress(0),
        FlashEvent::Step("DETECT".into()),
        FlashEvent::Progress(12),
        FlashEvent::Progress(50),
        FlashEvent::Result { ok: true, code: "FLASH_OK".into() },
    ]
}

/// A release on a local server, a seeded cache, and somewhere to work.
struct World {
    server: Server,
    dir: tempfile::TempDir,
    session: Arc<Session>,
    events: Arc<Mutex<Vec<Event>>>,
    /// leave `Event::Ready` unanswered: the test gives the go-ahead itself
    hold_at_ready: Arc<AtomicBool>,
    manifest: Value,
    /// the ROM the release should produce
    rom: HashMap<String, Vec<u8>>,
}

impl World {
    fn new() -> World {
        let dir = tempfile::tempdir().unwrap();
        let stock_system = noise(1024 * 1024, 7);
        let mut new_system = stock_system.clone();
        new_system[2_000..9_000].copy_from_slice(&b"rockbox".repeat(1000));
        let boot = vec![0u8; (W * H * 2) as usize];
        let logo_bin = make_logo_bin(&[boot.clone(), vec![7u8; 64], boot]);

        // the stock zip, already in the cache: its real address is https
        let zip_path = dir.path().join("stock.zip");
        let mut zip = zip::ZipWriter::new(File::create(&zip_path).unwrap());
        let opts = zip::write::SimpleFileOptions::default();
        for (name, data) in [
            ("rom/scatter.txt", SCATTER),
            ("rom/preloader.bin", b"preloader".as_slice()),
            ("rom/logo.bin", &logo_bin),
            ("rom/system.img", &stock_system),
        ] {
            zip.start_file(name, opts).unwrap();
            zip.write_all(data).unwrap();
        }
        zip.finish().unwrap();
        let stock_zip = fs::read(&zip_path).unwrap();

        let mut patch = Vec::new();
        let mut enc = zstd::stream::write::Encoder::with_ref_prefix(&mut patch, 19, &stock_system).unwrap();
        enc.long_distance_matching(true).unwrap();
        enc.write_all(&new_system).unwrap();
        enc.finish().unwrap();

        let plain = |name: &str, data: &[u8]| json!({"name": name, "size": data.len(), "sha256": sha256_bytes(data)});
        let manifest = json!({
            "schema": 1, "kit_version": "1.0.0",
            "source": {"repo": "o/r", "tag": "v1.0.0"},
            "stock": {"url": "https://example.invalid/stock.zip",
                      "sha256": sha256_bytes(&stock_zip), "size": stock_zip.len()},
            "scatter": "scatter.txt",
            "files": [
                plain("scatter.txt", SCATTER),
                plain("preloader.bin", b"preloader"),
                plain("logo.bin", &logo_bin),
                {"name": "system.img", "size": new_system.len(),
                 "sha256": sha256_bytes(&new_system),
                 "stock_sha256": sha256_bytes(&stock_system),
                 "patch": {"name": "system.img.patch", "size": patch.len(),
                           "sha256": sha256_bytes(&patch)}}
            ],
            "bootanimation": {"file": "system.img", "size": SLOT, "ranges": RANGES}
        });

        let server = Server::start();
        server.put("/releases/download/v1.0.0/system.img.patch", &patch);
        let world = World {
            server,
            dir,
            session: Arc::new(Session::new()),
            events: Arc::default(),
            hold_at_ready: Arc::default(),
            manifest,
            rom: HashMap::from([
                ("scatter.txt".to_string(), SCATTER.to_vec()),
                ("preloader.bin".to_string(), b"preloader".to_vec()),
                ("logo.bin".to_string(), logo_bin),
                ("system.img".to_string(), new_system),
            ]),
        };
        world.publish();
        let downloads = downloads_dir(&world.dirs());
        fs::create_dir_all(&downloads).unwrap();
        fs::write(downloads.join(sha256_bytes(&stock_zip)), &stock_zip).unwrap();
        fs::write(world.dir.path().join("system.img.patch"), &patch).unwrap();
        world
    }

    /// Put the manifest, as it is now, on the server and in the kit folder.
    fn publish(&self) {
        let text = self.manifest.to_string();
        self.server.put("/releases/latest/download/manifest.json", text.as_bytes());
        fs::write(self.dir.path().join("manifest.json"), text).unwrap();
    }

    fn dirs(&self) -> Dirs {
        Dirs { cache: self.dir.path().join("cache"), work: self.dir.path().join("work") }
    }

    fn options(&self) -> Options {
        Options::new(self.dirs())
    }

    fn release(&self) -> KitSource {
        KitSource::Release { base: self.server.url.clone(), tag: None }
    }

    fn recorder(&self, script: Vec<FlashEvent>) -> Recorder {
        Recorder {
            session: self.session.clone(),
            script,
            busy: Mutex::default(),
            stubborn: Mutex::default(),
            would_stop: Mutex::default(),
            quits: Mutex::default(),
            flashes: Mutex::default(),
            could_quit: Mutex::default(),
        }
    }

    /// Keeps every event, and answers `Ready` the way a user who has done
    /// both steps would, unless the test holds it.
    fn report(&self) -> impl Fn(Event) + Sync {
        let (events, session, hold) =
            (self.events.clone(), self.session.clone(), self.hold_at_ready.clone());
        move |e| {
            let ready = e == Event::Ready;
            events.lock().unwrap().push(e);
            if ready && !hold.load(Ordering::SeqCst) {
                session.player_ready();
            }
        }
    }

    async fn run(&self, opts: Options, flasher: &Recorder) -> Result<(), Error> {
        install(&self.session, opts, flasher, self.release(), &self.report()).await
    }

    /// Wait (up to 5 s) for an event to have been sent.
    async fn until(&self, event: &Event) {
        for _ in 0..500 {
            if self.events().contains(event) {
                return;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        panic!("never sent {event:?}; got {:?}", self.marks());
    }

    fn events(&self) -> Vec<Event> {
        self.events.lock().unwrap().clone()
    }

    /// The events that mark a line on screen 3 starting or finishing.
    fn marks(&self) -> Vec<Event> {
        self.events().into_iter().filter(|e| !matches!(e, Event::Progress(..))).collect()
    }

    fn requests_for(&self, what: &str) -> usize {
        self.server.requests().iter().filter(|(path, _)| path.contains(what)).count()
    }

    fn logo(&self) -> PathBuf {
        let path = self.dir.path().join("logo.png");
        let mut img = image::RgbaImage::from_pixel(200, 100, image::Rgba([255, 255, 255, 255]));
        for x in 0..100 {
            for y in 0..100 {
                img.put_pixel(x, y, image::Rgba([18, 238, 219, 255]));
            }
        }
        img.save(&path).unwrap();
        path
    }
}

fn failure(e: &Event) -> &Failure {
    match e {
        Event::Failed(f) => f,
        other => panic!("expected a failure, got {other:?}"),
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn default_logo_flashes_the_kit_byte_for_byte() {
    let w = World::new();
    let flasher = w.recorder(good_run());
    w.run(w.options(), &flasher).await.unwrap();
    let flashes = flasher.flashes.lock().unwrap();
    assert_eq!(flashes.len(), 1);
    assert_eq!(flashes[0].0, "scatter.txt");
    assert_eq!(flashes[0].1, w.rom);
}

#[tokio::test(flavor = "multi_thread")]
async fn custom_logo_changes_only_logo_bin_and_the_animation_ranges() {
    let w = World::new();
    let flasher = w.recorder(good_run());
    let opts = Options { logo: Some(w.logo()), ..w.options() };
    w.run(opts, &flasher).await.unwrap();
    let flashes = flasher.flashes.lock().unwrap();
    let got = &flashes[0].1;
    assert_eq!(got["scatter.txt"], w.rom["scatter.txt"]);
    assert_eq!(got["preloader.bin"], w.rom["preloader.bin"]);
    assert_ne!(got["logo.bin"], w.rom["logo.bin"]);

    let (ours, kit) = (&got["system.img"], &w.rom["system.img"]);
    assert_eq!(ours.len(), kit.len());
    let inside = |i: u64| RANGES.iter().any(|(start, len)| i >= *start && i < start + len);
    let changed: Vec<u64> = (0..ours.len() as u64).filter(|i| ours[*i as usize] != kit[*i as usize]).collect();
    assert!(!changed.is_empty());
    assert!(changed.iter().all(|i| inside(*i)), "a byte outside the animation's slot changed");
    // the slot starts with a zip now
    assert_eq!(&ours[4096..4100], b"PK\x03\x04");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_custom_logo_does_not_spoil_the_next_default_install() {
    let w = World::new();
    let flasher = w.recorder(good_run());
    let opts = Options { logo: Some(w.logo()), ..w.options() };
    w.run(opts, &flasher).await.unwrap();
    w.run(w.options(), &flasher).await.unwrap();
    assert_eq!(flasher.flashes.lock().unwrap()[1].1, w.rom);
}

#[tokio::test(flavor = "multi_thread")]
async fn second_install_reuses_the_assembled_rom() {
    let w = World::new();
    let flasher = w.recorder(good_run());
    w.run(w.options(), &flasher).await.unwrap();
    // if it built again it would fail: the stock firmware is gone
    fs::remove_dir_all(downloads_dir(&w.dirs())).unwrap();
    w.run(w.options(), &flasher).await.unwrap();
    assert_eq!(w.requests_for("system.img.patch"), 1);
    assert_eq!(w.requests_for("manifest.json"), 2);
    assert_eq!(flasher.flashes.lock().unwrap()[1].1, w.rom);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_damaged_assembled_rom_is_built_again() {
    let w = World::new();
    let flasher = w.recorder(good_run());
    w.run(w.options(), &flasher).await.unwrap();
    let rom = fs::read_dir(w.dirs().cache)
        .unwrap()
        .map(|e| e.unwrap().path())
        .find(|p| p.file_name().unwrap().to_str().unwrap().starts_with("rom-"))
        .unwrap();
    fs::write(rom.join("preloader.bin"), b"scribbled").unwrap();
    w.run(w.options(), &flasher).await.unwrap();
    assert_eq!(flasher.flashes.lock().unwrap()[1].1, w.rom);
}

#[tokio::test(flavor = "multi_thread")]
async fn events_come_in_step_order() {
    use Event::*;
    let w = World::new();
    let flasher = w.recorder(good_run());
    w.run(w.options(), &flasher).await.unwrap();
    assert_eq!(
        w.marks(),
        [
            Started(Step::Firmware),
            Done(Step::Firmware),
            Started(Step::Build),
            Done(Step::Build),
            Ready,
            Started(Step::Connect),
            Done(Step::Connect),
            Started(Step::Flash),
            Done(Step::Flash),
            Finished,
        ]
    );
    let all = w.events();
    assert!(all.contains(&Progress(Step::Flash, 50)));
    assert!(all.contains(&Progress(Step::Firmware, 100)));
    assert!(all.contains(&Progress(Step::Build, 100)));
    // the flasher's waiting value is not flashing progress
    assert!(!all.contains(&Progress(Step::Flash, 0)));
}

#[tokio::test(flavor = "multi_thread")]
async fn the_logo_step_shows_only_with_a_custom_logo() {
    let w = World::new();
    let flasher = w.recorder(good_run());
    let opts = Options { logo: Some(w.logo()), ..w.options() };
    w.run(opts, &flasher).await.unwrap();
    let marks = w.marks();
    let at = |e: Event| marks.iter().position(|m| *m == e).unwrap();
    assert!(at(Event::Done(Step::Build)) < at(Event::Started(Step::Logo)));
    assert!(at(Event::Done(Step::Logo)) < at(Event::Started(Step::Connect)));
}

#[tokio::test(flavor = "multi_thread")]
async fn no_space_fails_before_any_download() {
    let w = World::new();
    let flasher = w.recorder(good_run());
    let opts = Options { free_space: |_| Ok(1_000_000_000), ..w.options() };
    let r = w.run(opts, &flasher).await;
    assert!(
        matches!(r, Err(Error::NoSpace { need, free }) if need == NEED_FREE && free == 1_000_000_000),
        "{r:?}"
    );
    assert!(w.server.requests().is_empty());
    assert!(flasher.flashes.lock().unwrap().is_empty());
    let events = w.events();
    let f = failure(events.last().unwrap());
    let expected = if cfg!(windows) { "Not enough room on this PC" } else { "Not enough room on this Mac" };
    assert_eq!(f.title, expected);
    assert_eq!(f.body, "Free up 1.5 GB and try again.");
}

#[tokio::test(flavor = "multi_thread")]
async fn busy_programs_pause_until_quit() {
    let w = Arc::new(World::new());
    let flasher = Arc::new(w.recorder(good_run()));
    let pioneer = BusyProgram { name: "FwUpdateManagerd".into(), pid: 4242 };
    flasher.busy.lock().unwrap().push(pioneer.clone());

    let task = tokio::spawn({
        let (w, flasher) = (w.clone(), flasher.clone());
        async move { w.run(w.options(), &flasher).await }
    });
    let asked = Event::Busy(vec![pioneer]);
    for _ in 0..500 {
        if w.events().contains(&asked) {
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    assert!(w.events().contains(&asked));
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert!(flasher.flashes.lock().unwrap().is_empty(), "flashed before the user answered");
    assert_eq!(*flasher.quits.lock().unwrap(), 0);

    // a second install while this one is waiting is refused, and harms nothing
    let second = w.run(w.options(), &flasher).await;
    assert!(matches!(second, Err(Error::AlreadyRunning)), "{second:?}");
    assert!(!w.events().iter().any(|e| matches!(e, Event::Failed(_))));

    w.session.quit_busy();
    task.await.unwrap().unwrap();
    assert_eq!(*flasher.quits.lock().unwrap(), 1);
    assert_eq!(flasher.flashes.lock().unwrap().len(), 1);
}

/// The user is shown how to get the player ready, a step at a time. Until
/// they say it is off, no flasher runs: one that is waiting would write a
/// player that was plugged in early.
#[tokio::test(flavor = "multi_thread")]
async fn the_flasher_is_not_started_until_the_player_is_said_to_be_ready() {
    let w = Arc::new(World::new());
    w.hold_at_ready.store(true, Ordering::SeqCst);
    let flasher = Arc::new(w.recorder(good_run()));
    let task = tokio::spawn({
        let (w, flasher) = (w.clone(), flasher.clone());
        async move { w.run(w.options(), &flasher).await }
    });
    w.until(&Event::Ready).await;
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert!(flasher.flashes.lock().unwrap().is_empty(), "flashed before the go-ahead");
    assert!(!w.events().contains(&Event::Started(Step::Connect)));
    // nothing is being written, so the app can simply be quit
    assert!(w.session.can_quit());
    assert!(!w.session.stop_waiting_flasher());
    // and the files to flash are already there, whole
    for (name, data) in &w.rom {
        assert_eq!(&fs::read(w.dirs().work.join("flash").join(name)).unwrap(), data, "{name}");
    }

    w.session.player_ready();
    task.await.unwrap().unwrap();
    assert_eq!(flasher.flashes.lock().unwrap().len(), 1);
    assert_eq!(w.events().last(), Some(&Event::Finished));
}

#[tokio::test(flavor = "multi_thread")]
async fn ready_comes_after_the_logo_and_before_connect() {
    for logo in [false, true] {
        let w = World::new();
        let flasher = w.recorder(good_run());
        let opts = Options { logo: logo.then(|| w.logo()), ..w.options() };
        w.run(opts, &flasher).await.unwrap();
        let marks = w.marks();
        let at = |e: Event| marks.iter().position(|m| *m == e).unwrap();
        let before = if logo { Event::Done(Step::Logo) } else { Event::Done(Step::Build) };
        assert!(at(before) < at(Event::Ready), "{marks:?}");
        assert!(at(Event::Ready) < at(Event::Started(Step::Connect)), "{marks:?}");
    }
}

/// A go-ahead nobody is waiting for (a second click, or one left from an
/// install that failed) must not let the next install skip its wait.
#[tokio::test(flavor = "multi_thread")]
async fn a_go_ahead_with_nothing_waiting_is_not_saved_up() {
    let w = Arc::new(World::new());
    w.session.player_ready();
    w.session.player_ready();
    w.hold_at_ready.store(true, Ordering::SeqCst);
    let flasher = Arc::new(w.recorder(good_run()));
    let task = tokio::spawn({
        let (w, flasher) = (w.clone(), flasher.clone());
        async move { w.run(w.options(), &flasher).await }
    });
    w.until(&Event::Ready).await;
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert!(flasher.flashes.lock().unwrap().is_empty(), "an old go-ahead was used");
    w.session.player_ready();
    task.await.unwrap().unwrap();
    assert_eq!(flasher.flashes.lock().unwrap().len(), 1);
}

/// The window can be reloaded while an install waits for the go-ahead; the
/// screen that asked is gone and nobody can answer. A new install then takes
/// its place, quietly, instead of being refused for ever.
#[tokio::test(flavor = "multi_thread")]
async fn a_new_install_replaces_one_waiting_for_the_go_ahead() {
    let w = Arc::new(World::new());
    w.hold_at_ready.store(true, Ordering::SeqCst);
    let flasher = Arc::new(w.recorder(good_run()));
    let first = tokio::spawn({
        let (w, flasher) = (w.clone(), flasher.clone());
        async move { w.run(w.options(), &flasher).await }
    });
    w.until(&Event::Ready).await;

    assert!(w.session.y2_running());
    assert!(w.session.reserve_app_update().is_none());

    // the new screen's install: this one is answered
    w.hold_at_ready.store(false, Ordering::SeqCst);
    w.run(w.options(), &flasher).await.unwrap();
    first.await.unwrap().unwrap();

    let events = w.events();
    assert!(!events.iter().any(|e| matches!(e, Event::Failed(_))), "{:?}", w.marks());
    assert_eq!(events.iter().filter(|e| **e == Event::Finished).count(), 1);
    assert_eq!(events.iter().filter(|e| **e == Event::Ready).count(), 2);
    assert_eq!(flasher.flashes.lock().unwrap().len(), 1, "the one that gave way flashed nothing");
    assert!(w.session.can_quit());
    // and the session is free again
    w.run(w.options(), &flasher).await.unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn native_update_reservation_blocks_both_y2_paths_from_a_new_view() {
    let w = World::new();
    let flasher = w.recorder(good_run());
    let update = w.session.reserve_app_update().unwrap();
    let reloaded_session = Arc::clone(&w.session);

    assert!(reloaded_session.app_updating());
    assert!(reloaded_session.reserve_app_update().is_none());
    assert!(matches!(
        w.run(w.options(), &flasher).await,
        Err(Error::AlreadyRunning)
    ));
    assert!(matches!(
        flash_zip(
            &reloaded_session, w.options(), &flasher, Path::new("unused.zip"), &|_| {}
        ).await,
        Err(Error::AlreadyRunning)
    ));
    assert!(w.events().is_empty());
    drop(update);
    w.run(w.options(), &flasher).await.unwrap();
}

/// Once the player has been found, a failure may have left it half written.
/// The user is told so, and how to get it connected again.
#[tokio::test(flavor = "multi_thread")]
async fn a_failure_after_the_player_was_found_says_it_may_not_start() {
    let w = World::new();
    let flasher = w.recorder(vec![
        FlashEvent::Step("PLEASE_WAIT".into()),
        FlashEvent::Step("DETECT".into()),
        FlashEvent::Progress(40),
        FlashEvent::Result { ok: false, code: "WRITE_FAILED".into() },
    ]);
    let r = w.run(w.options(), &flasher).await;
    assert!(matches!(&r, Err(Error::Midway(code)) if code == "WRITE_FAILED"), "{r:?}");
    let events = w.events();
    let f = failure(events.last().unwrap());
    assert_eq!(f.title, "The install stopped partway");
    assert_eq!(
        f.body,
        "Your Y2 may not start until the install finishes. Unplug it, press the pinhole once, \
         plug it back in and try again. If it stops again, tell us this code: WRITE_FAILED."
    );
    assert!(f.can_retry);
}

/// An older flasher that will not quit may still be writing a player from
/// the files to flash. The install stops there instead of replacing them.
#[tokio::test(flavor = "multi_thread")]
async fn an_older_flasher_that_will_not_quit_stops_the_install() {
    let w = Arc::new(World::new());
    let flasher = Arc::new(w.recorder(good_run()));
    let other = BusyProgram { name: "y2-flash".into(), pid: 4244 };
    flasher.busy.lock().unwrap().push(other.clone());
    *flasher.stubborn.lock().unwrap() = true;
    let in_use = w.options().dirs.work.join("flash").join("system.img");
    fs::create_dir_all(in_use.parent().unwrap()).unwrap();
    fs::write(&in_use, b"being written by the other flasher").unwrap();

    let task = tokio::spawn({
        let (w, flasher) = (w.clone(), flasher.clone());
        async move { w.run(w.options(), &flasher).await }
    });
    // say yes each time it asks
    let asked = Event::Busy(vec![other]);
    let mut answered = 0;
    while !task.is_finished() {
        let asks = w.events().iter().filter(|e| **e == asked).count();
        if asks > answered {
            answered = asks;
            w.session.quit_busy();
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    let r = task.await.unwrap();
    assert!(matches!(r, Err(Error::OtherFlasher)), "{r:?}");
    assert!(flasher.flashes.lock().unwrap().is_empty());
    assert!(fs::read(&in_use).unwrap() == b"being written by the other flasher");
    let events = w.events();
    let f = failure(events.last().unwrap());
    assert_eq!(f.title, "Another install is still running");
    assert_eq!(f.body, "It may still be writing a Y2. Wait a few minutes, then try again.");
    assert!(f.can_retry);
}

/// A second copy of the app shares the cache and the files to flash. While
/// one installs, the other is refused before it touches anything.
#[tokio::test(flavor = "multi_thread")]
async fn a_second_copy_of_the_app_cannot_install_at_the_same_time() {
    let w = World::new();
    let cache = w.options().dirs.cache;
    fs::create_dir_all(&cache).unwrap();
    // what the other copy holds while it installs
    #[cfg(windows)]
    let theirs = {
        use std::os::windows::fs::OpenOptionsExt;
        let mut lock = cache.as_os_str().to_os_string();
        lock.push(".install.lock");
        fs::OpenOptions::new().write(true).create_new(true).share_mode(0).open(lock).unwrap()
    };
    #[cfg(not(windows))]
    let theirs = fs::File::create(cache.join("install.lock")).unwrap();
    #[cfg(not(windows))]
    theirs.try_lock().unwrap();

    let flasher = w.recorder(good_run());
    let r = w.run(w.options(), &flasher).await;
    #[cfg(windows)]
    assert!(matches!(r, Err(Error::OtherFlasher)), "{r:?}");
    #[cfg(not(windows))]
    assert!(matches!(r, Err(Error::AlreadyRunning)), "{r:?}");
    assert!(flasher.flashes.lock().unwrap().is_empty());
    assert!(!w.options().dirs.work.join("flash").exists(), "touched the files to flash");

    // once the other copy is done, this one can go
    drop(theirs);
    w.run(w.options(), &flasher).await.unwrap();
    // and it lets go of the lock itself when it ends
    w.run(w.options(), &flasher).await.unwrap();
}

/// Another flasher may still be using the files from an earlier run. They
/// are not replaced until the user has been asked about it.
#[tokio::test(flavor = "multi_thread")]
async fn the_files_to_flash_are_left_alone_until_busy_programs_are_dealt_with() {
    let w = Arc::new(World::new());
    let flasher = Arc::new(w.recorder(good_run()));
    let other = BusyProgram { name: "y2-flash".into(), pid: 4243 };
    flasher.busy.lock().unwrap().push(other.clone());
    let in_use = w.options().dirs.work.join("flash").join("system.img");
    fs::create_dir_all(in_use.parent().unwrap()).unwrap();
    fs::write(&in_use, b"being written by the other flasher").unwrap();

    let task = tokio::spawn({
        let (w, flasher) = (w.clone(), flasher.clone());
        async move { w.run(w.options(), &flasher).await }
    });
    let asked = Event::Busy(vec![other]);
    for _ in 0..500 {
        if w.events().contains(&asked) {
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    assert!(w.events().contains(&asked));
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert!(
        fs::read(&in_use).unwrap() == b"being written by the other flasher",
        "the files were replaced before the user answered"
    );

    w.session.quit_busy();
    task.await.unwrap().unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn flasher_failure_becomes_failed_with_its_code() {
    let w = World::new();
    let flasher = w.recorder(vec![
        FlashEvent::Step("PLEASE_WAIT".into()),
        FlashEvent::Result { ok: false, code: "DETECT_TIMEOUT".into() },
    ]);
    let r = w.run(w.options(), &flasher).await;
    assert!(matches!(&r, Err(Error::Flash(code)) if code == "DETECT_TIMEOUT"), "{r:?}");
    let events = w.events();
    let f = failure(events.last().unwrap());
    assert_eq!(f.title, "We couldn't see your Y2");
    assert!(f.can_retry);
    assert!(!events.contains(&Event::Finished));
    // and it can be tried again
    let again = w.recorder(good_run());
    w.run(w.options(), &again).await.unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn cannot_quit_while_flashing() {
    let w = World::new();
    assert!(w.session.can_quit());
    let flasher = w.recorder(good_run());
    w.run(w.options(), &flasher).await.unwrap();
    // after: PLEASE_WAIT, 0, DETECT, 12, 50, the result
    assert_eq!(*flasher.could_quit.lock().unwrap(), [true, true, false, false, false, false]);
    // quitting stops a flasher that only waits, and never one that writes
    assert_eq!(*flasher.would_stop.lock().unwrap(), [true, true, false, false, false, false]);
    assert!(w.session.can_quit());
    // with no install running there is nothing to stop
    assert!(!w.session.stop_waiting_flasher());

    // a failed flash gives quitting back too
    let failing = w.recorder(vec![
        FlashEvent::Step("WRITE".into()),
        FlashEvent::Result { ok: false, code: "CONNECTION_FAILED".into() },
    ]);
    assert!(w.run(w.options(), &failing).await.is_err());
    assert!(w.session.can_quit());
}

#[tokio::test(flavor = "multi_thread")]
async fn nothing_is_flashed_when_assembly_fails() {
    let mut w = World::new();
    // the release says system.img should come out as something else
    w.manifest["files"][3]["sha256"] = json!(sha256_bytes(b"something else"));
    w.publish();
    let flasher = w.recorder(good_run());
    let r = w.run(w.options(), &flasher).await;
    assert!(matches!(&r, Err(Error::Checksum { name }) if name == "system.img"), "{r:?}");
    assert!(flasher.flashes.lock().unwrap().is_empty());
    assert!(!w.events().contains(&Event::Started(Step::Connect)));
    let events = w.events();
    assert_eq!(failure(events.last().unwrap()).title, "A file didn't download correctly");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_kit_folder_is_used_instead_of_the_release() {
    let w = World::new();
    let flasher = w.recorder(good_run());
    let kit = KitSource::Folder(w.dir.path().to_path_buf());
    install(&w.session, w.options(), &flasher, kit, &w.report()).await.unwrap();
    assert!(w.server.requests().is_empty());
    assert_eq!(flasher.flashes.lock().unwrap()[0].1, w.rom);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_bad_logo_stops_before_the_flasher() {
    let w = World::new();
    let flasher = w.recorder(good_run());
    let not_an_image = w.dir.path().join("notes.png");
    fs::write(&not_an_image, "hello").unwrap();
    let opts = Options { logo: Some(not_an_image), ..w.options() };
    let r = w.run(opts, &flasher).await;
    assert!(matches!(r, Err(Error::BadLogo(_))), "{r:?}");
    assert!(flasher.flashes.lock().unwrap().is_empty());
    // and before any time is spent downloading or building
    assert!(w.server.requests().is_empty());
    assert!(!w.events().contains(&Event::Started(Step::Firmware)));
}

#[test]
fn check_logo_accepts_an_image_and_refuses_text() {
    let w = World::new();
    assert!(check_logo(&w.logo()).is_ok());
    let text = w.dir.path().join("notes.txt");
    fs::write(&text, "hello").unwrap();
    assert!(matches!(check_logo(&text), Err(Error::BadLogo(_))));
}

/// The picture a preview URL carries.
fn preview_image(url: &str) -> image::RgbaImage {
    use base64::Engine;
    let data = url.strip_prefix("data:image/png;base64,").expect("a PNG data URL");
    let png = base64::engine::general_purpose::STANDARD.decode(data).unwrap();
    image::load_from_memory_with_format(&png, image::ImageFormat::Png).unwrap().to_rgba8()
}

#[test]
fn the_preview_is_the_logo_as_the_player_will_show_it() {
    let w = World::new();
    let shown = preview_image(&logo_preview(&w.logo()).unwrap());
    assert_eq!(shown.dimensions(), (200, 100));
    assert_eq!(shown.get_pixel(10, 10).0, [18, 238, 219, 255]);

    // trimmed to what can be seen, and no wider than the screen needs
    let big = w.dir.path().join("big.png");
    let mut img = image::RgbaImage::new(1400, 500);
    for x in 100..1300 {
        for y in 100..400 {
            img.put_pixel(x, y, image::Rgba([255, 255, 255, 255]));
        }
    }
    img.save(&big).unwrap();
    assert_eq!(preview_image(&logo_preview(&big).unwrap()).dimensions(), (480, 120));
}

#[test]
fn no_preview_of_a_file_that_is_not_an_image() {
    let w = World::new();
    let text = w.dir.path().join("notes.txt");
    fs::write(&text, "hello").unwrap();
    assert!(matches!(logo_preview(&text), Err(Error::BadLogo(_))));
}

#[test]
fn what_the_user_is_told() {
    let flash = |code: &str| Error::Flash(code.into()).failure();
    assert_eq!(flash("DETECT_TIMEOUT").title, "We couldn't see your Y2");
    #[cfg(not(windows))]
    assert_eq!(
        flash("DETECT_TIMEOUT").body,
        "Check that it's turned off, that the cable is the one that came with it, and try another USB port."
    );
    assert_eq!(flash("CONNECTION_FAILED").title, "The Y2 dropped the connection");
    #[cfg(not(windows))]
    assert_eq!(flash("ROOT_REQUIRED").title, "Your Mac wouldn't let us write to the Y2");
    #[cfg(windows)]
    {
        assert!(flash("DETECT_TIMEOUT").body.contains("original cable"));
        assert_eq!(flash("USB_DRIVER_MISSING").title, "Windows couldn't open your Y2");
        assert!(!flash("USB_LIBRARY_UNAVAILABLE").can_retry);
    }
    assert_eq!(flash("MTK_OUTPUT_STALLED").title, "The install stopped");
    assert_eq!(
        flash("MTK_OUTPUT_STALLED").body,
        "Nothing you did wrong. Try again; if it stops again, tell us this code: MTK_OUTPUT_STALLED."
    );
    assert!(flash("MTK_OUTPUT_STALLED").can_retry);

    let download = Error::Download { url: "https://x/y".into(), reason: "reset".into() }.failure();
    assert_eq!(download.title, "The download stopped");
    assert_eq!(download.body, "Check your internet connection. We'll carry on from where it stopped.");
    assert_eq!(Error::Checksum { name: "a".into() }.failure().body, "We've thrown it away. Try again to fetch it fresh.");

    let newer = Error::NewerKit(2).failure();
    assert_eq!(newer.title, "This app is out of date");
    assert_eq!(newer.body, "Download the newest TEKNAL STUDIO Y2 Updater to continue.");
    assert!(!newer.can_retry);
    let damaged = Error::NoFlasher.failure();
    assert_eq!(damaged.title, "This copy of the app is damaged");
    assert_eq!(damaged.body, "Download TEKNAL STUDIO Y2 Updater again and replace this copy.");
    assert!(!damaged.can_retry);

    // rounded up, so that freeing what it says is always enough
    let space = Error::NoSpace { need: 2_500_000_000, free: 2_440_000_000 }.failure();
    assert_eq!(space.body, "Free up 0.1 GB and try again.");

    let logo = Error::BadLogo("that file isn't an image".into()).failure();
    assert_eq!(logo.title, "We can't use that image");
    assert_eq!(logo.body, "That file isn't an image.");

    // nothing the user is shown names a file path or an internal detail
    let io = Error::Io(std::io::Error::other("/Users/someone/secret: denied")).failure();
    assert_eq!(io.title, "The install stopped");
    assert!(!io.body.contains("/Users"), "{}", io.body);
}

#[test]
fn every_error_has_copy() {
    let w = World::new();
    // a real refusal from the image reader: a PNG's first bytes, then nothing
    let broken = w.dir.path().join("broken.png");
    fs::write(&broken, b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR").unwrap();
    let unreadable = logo_preview(&broken).unwrap_err();
    assert!(matches!(unreadable, Error::BadLogo(_)));
    // the image reader's own words stay out of it
    assert_eq!(unreadable.failure().body, "It is damaged or can't be read.");

    let nasty = "/Users/someone/work/rom.img: Os { code: 13, kind: PermissionDenied }";
    let mut all = vec![
        Error::NewerKit(9),
        Error::BadManifest(nasty.into()),
        Error::Download { url: "https://example.com/a/b.patch".into(), reason: nasty.into() },
        Error::Checksum { name: "system.img.patch".into() },
        Error::NoSpace { need: 2_500_000_000, free: 0 },
        Error::BadLogo("it is too small".into()),
        Error::BadZip("it isn't a zip file".into()),
        unreadable,
        Error::NoFlasher,
        Error::AlreadyRunning,
        Error::OtherFlasher,
        Error::Io(std::io::Error::other(nasty)),
    ];
    for code in ["DETECT_TIMEOUT", "CONNECTION_FAILED", "ROOT_REQUIRED", "NO_IMAGE_FILES", "FLASH_FAILED"] {
        all.push(Error::Flash(code.into()));
        all.push(Error::Midway(code.into()));
    }
    for e in &all {
        let said = e.failure();
        assert!(!said.title.is_empty() && !said.body.is_empty(), "{e:?}");
        for tell in ["/", "\\", "Error", "error", "{", "::", "Os ", ".img", ".patch", "http"] {
            assert!(!said.title.contains(tell) && !said.body.contains(tell), "{e:?} says {said:?}");
        }
        assert!(said.body.ends_with('.'), "{said:?}");
    }
}

/// A test ROM as `package_rom.py` writes it: the scatter and its images, flat.
fn rom_zip(dir: &Path, files: &[(&str, &[u8])]) -> PathBuf {
    let path = dir.join("rom_y2.zip");
    let mut zip = zip::ZipWriter::new(File::create(&path).unwrap());
    let opts = zip::write::SimpleFileOptions::default();
    for (name, data) in files {
        zip.start_file(*name, opts).unwrap();
        zip.write_all(data).unwrap();
    }
    zip.finish().unwrap();
    path
}

const ZIP_SCATTER: &str = "MT6582_Android_scatter.txt";

#[tokio::test(flavor = "multi_thread")]
async fn flash_zip_writes_the_zip_as_it_is() {
    let w = World::new();
    let flasher = w.recorder(good_run());
    let system = noise(200_000, 3);
    let zip = rom_zip(w.dir.path(), &[(ZIP_SCATTER, SCATTER), ("system.img", &system)]);
    flash_zip(&w.session, w.options(), &flasher, &zip, &w.report()).await.unwrap();

    let flashes = flasher.flashes.lock().unwrap();
    assert_eq!(flashes.len(), 1);
    assert_eq!(flashes[0].0, ZIP_SCATTER);
    assert_eq!(
        flashes[0].1,
        HashMap::from([
            (ZIP_SCATTER.to_string(), SCATTER.to_vec()),
            ("system.img".to_string(), system),
        ])
    );
    // nothing fetched, nothing built from a kit, no logo
    assert!(w.server.requests().is_empty());
    assert_eq!(
        w.marks(),
        vec![
            Event::Started(Step::Build),
            Event::Done(Step::Build),
            Event::Ready,
            Event::Started(Step::Connect),
            Event::Done(Step::Connect),
            Event::Started(Step::Flash),
            Event::Done(Step::Flash),
            Event::Finished,
        ]
    );
    assert!(w.session.can_quit());
}

#[tokio::test(flavor = "multi_thread")]
async fn flash_zip_waits_for_the_player_to_be_off() {
    let w = Arc::new(World::new());
    w.hold_at_ready.store(true, Ordering::SeqCst);
    let zip = rom_zip(w.dir.path(), &[(ZIP_SCATTER, SCATTER), ("system.img", b"system")]);
    let flasher = Arc::new(w.recorder(good_run()));
    let run = tokio::spawn({
        let (w, flasher) = (w.clone(), flasher.clone());
        async move {
            flash_zip(&w.session, w.options(), flasher.as_ref(), &zip, &w.report()).await
        }
    });
    w.until(&Event::Ready).await;
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert!(flasher.flashes.lock().unwrap().is_empty());
    w.session.player_ready();
    run.await.unwrap().unwrap();
    assert_eq!(flasher.flashes.lock().unwrap().len(), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn flash_zip_refuses_a_bad_zip_before_any_flasher() {
    let w = World::new();
    let flasher = w.recorder(good_run());
    let zip = rom_zip(w.dir.path(), &[("system.img", b"system")]);
    let r = flash_zip(&w.session, w.options(), &flasher, &zip, &w.report()).await;
    assert!(matches!(r, Err(Error::BadZip(_))), "{r:?}");
    assert!(flasher.flashes.lock().unwrap().is_empty());
    let events = w.events();
    assert_eq!(failure(events.last().unwrap()).title, "We can't use that zip");
    assert!(!events.contains(&Event::Ready));
    // and the next one can run
    assert!(w.session.can_quit());
}

#[tokio::test(flavor = "multi_thread")]
async fn flash_zip_needs_room_for_the_zip() {
    let w = World::new();
    let flasher = w.recorder(good_run());
    let zip = rom_zip(w.dir.path(), &[(ZIP_SCATTER, &[0u8; 100]), ("system.img", &[0u8; 5000])]);
    let opts = Options { free_space: |_| Ok(10), ..w.options() };
    let r = flash_zip(&w.session, opts, &flasher, &zip, &w.report()).await;
    assert!(matches!(r, Err(Error::NoSpace { need: 5100, free: 10 })), "{r:?}");
    assert!(flasher.flashes.lock().unwrap().is_empty());
    assert!(!w.dirs().work.join("flash").join("system.img").exists());
}

#[tokio::test(flavor = "multi_thread")]
async fn flash_zip_deals_with_busy_programs_first() {
    let w = Arc::new(World::new());
    let zip = rom_zip(w.dir.path(), &[(ZIP_SCATTER, SCATTER), ("system.img", b"system")]);
    let flasher = Arc::new(w.recorder(good_run()));
    let busy = vec![BusyProgram { name: "Android File Transfer".into(), pid: 42 }];
    *flasher.busy.lock().unwrap() = busy.clone();
    let run = tokio::spawn({
        let (w, flasher) = (w.clone(), flasher.clone());
        async move {
            flash_zip(&w.session, w.options(), flasher.as_ref(), &zip, &w.report()).await
        }
    });
    w.until(&Event::Busy(busy)).await;
    assert!(flasher.flashes.lock().unwrap().is_empty());
    w.session.quit_busy();
    run.await.unwrap().unwrap();
    assert_eq!(*flasher.quits.lock().unwrap(), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_chosen_tag_installs_that_release() {
    let w = World::new();
    // the latest release is something else entirely
    w.server.put("/releases/latest/download/manifest.json", b"{\"schema\": 99}");
    w.server.put("/releases/download/v1.0.0/manifest.json", w.manifest.to_string().as_bytes());
    let flasher = w.recorder(good_run());
    let kit = KitSource::Release { base: w.server.url.clone(), tag: Some("v1.0.0".into()) };
    install(&w.session, w.options(), &flasher, kit, &w.report()).await.unwrap();
    assert_eq!(w.requests_for("/releases/latest/"), 0);
    assert_eq!(flasher.flashes.lock().unwrap()[0].1, w.rom);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_tag_that_is_not_plain_is_refused_without_a_request() {
    let w = World::new();
    let flasher = w.recorder(good_run());
    let kit = KitSource::Release { base: w.server.url.clone(), tag: Some("../../evil".into()) };
    let r = install(&w.session, w.options(), &flasher, kit, &w.report()).await;
    assert!(matches!(r, Err(Error::BadManifest(_))), "{r:?}");
    assert!(w.server.requests().is_empty());
    assert!(flasher.flashes.lock().unwrap().is_empty());
}

/// The screens read these exact shapes (`InstallEvent` in `src/lib/api.ts`).
#[test]
fn events_reach_the_screens_in_the_shape_they_expect() {
    let wire = |e: Event| serde_json::to_value(e).unwrap();
    assert_eq!(wire(Event::Started(Step::Firmware)), json!({"type": "started", "data": "firmware"}));
    assert_eq!(wire(Event::Started(Step::Build)), json!({"type": "started", "data": "build"}));
    assert_eq!(wire(Event::Started(Step::Logo)), json!({"type": "started", "data": "logo"}));
    assert_eq!(wire(Event::Done(Step::Connect)), json!({"type": "done", "data": "connect"}));
    assert_eq!(wire(Event::Progress(Step::Flash, 40)), json!({"type": "progress", "data": ["flash", 40]}));
    assert_eq!(
        wire(Event::Busy(vec![BusyProgram { name: "rekordbox".into(), pid: 7 }])),
        json!({"type": "busy", "data": [{"name": "rekordbox", "pid": 7}]})
    );
    assert_eq!(wire(Event::Ready), json!({"type": "ready"}));
    assert_eq!(wire(Event::Finished), json!({"type": "finished"}));
    assert_eq!(
        wire(Event::Failed(Error::NoFlasher.failure())),
        json!({"type": "failed", "data": {
            "title": "This copy of the app is damaged",
            "body": "Download TEKNAL STUDIO Y2 Updater again and replace this copy.",
            "can_retry": false,
        }})
    );
}

/// By hand, with real files that never enter this repo and the real bundled
/// flasher, no player attached: `Y2_KIT_DIR` (manifest.json and patches),
/// `Y2_STOCK_ZIP`, and optionally `Y2_LOGO`.
#[tokio::test(flavor = "multi_thread")]
#[ignore]
#[cfg(unix)]
async fn the_real_kit_and_flasher_by_hand() {
    use y2_updater::flasher::MacFlasher;
    let kit = PathBuf::from(std::env::var("Y2_KIT_DIR").expect("set Y2_KIT_DIR"));
    let stock = PathBuf::from(std::env::var("Y2_STOCK_ZIP").expect("set Y2_STOCK_ZIP"));
    let dir = tempfile::tempdir().unwrap();
    let dirs = || Dirs { cache: dir.path().join("cache"), work: dir.path().join("work") };
    let downloads = downloads_dir(&dirs());
    fs::create_dir_all(&downloads).unwrap();
    let sha = y2_updater::hash::sha256_file(&stock).unwrap();
    fs::copy(&stock, downloads.join(sha)).unwrap();

    let flasher =
        MacFlasher::locate(&Path::new(env!("CARGO_MANIFEST_DIR")).join("binaries")).unwrap();
    let session = Arc::new(Session::new());
    let started = std::time::Instant::now();
    let go = session.clone();
    let report = move |e: Event| {
        if e == Event::Ready {
            go.player_ready();
        }
        if !matches!(e, Event::Progress(_, p) if p % 25 != 0) {
            println!("{:>6.1?}  {e:?}", started.elapsed());
        }
    };
    for round in ["first run", "second run"] {
        println!("--- {round}");
        let opts = Options {
            logo: std::env::var("Y2_LOGO").ok().map(PathBuf::from),
            wait: Duration::from_secs(8),
            ..Options::new(dirs())
        };
        let r = install(&session, opts, &flasher, KitSource::Folder(kit.clone()), &report).await;
        assert!(matches!(&r, Err(Error::Flash(code)) if code == "DETECT_TIMEOUT"), "{r:?}");
        assert!(session.can_quit());
    }
}
