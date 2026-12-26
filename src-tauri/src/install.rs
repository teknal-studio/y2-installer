//! The install, start to finish: get the firmware, build the ROM, add the
//! logo, write it to the player. One run at a time, reported as it goes.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicU8, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use tokio::sync::Notify;
use tokio::task::block_in_place;

use crate::assemble::assemble;
use crate::error::{Error, Failure};
use crate::fetch::{self, Want};
use crate::flasher::{device_seen, BusyProgram, FlashEvent, Flasher};
use crate::hash::{sha256_bytes, sha256_file};
use crate::manifest::{self, Manifest};
use crate::rom_zip;
use crate::splash;

/// Free space an install needs: the stock zip, its files unpacked, and the
/// system image twice over.
pub const NEED_FREE: u64 = 2_500_000_000;

/// How long the flasher may wait for a player to be plugged in.
pub const WAIT_FOR_PLAYER: Duration = Duration::from_secs(180);

/// The lines on the installing screen, in order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Step {
    Firmware,
    Build,
    Logo,
    Connect,
    Flash,
}

#[derive(Debug, Clone, PartialEq, serde::Serialize)]
#[serde(tag = "type", content = "data", rename_all = "snake_case")]
pub enum Event {
    Started(Step),
    /// 0 to 100 within the step.
    Progress(Step, u8),
    Done(Step),
    /// These are running and can keep the Mac from seeing the player. The
    /// install waits here for `Session::quit_busy`.
    Busy(Vec<BusyProgram>),
    /// The files are ready and nothing is running yet. The install waits
    /// here for `Session::player_ready`: the user is taking the card out and
    /// turning the player off.
    Ready,
    Finished,
    Failed(Failure),
}

pub struct Dirs {
    /// Kept between runs: downloads and the assembled ROM.
    pub cache: PathBuf,
    /// Scratch: the copy that is flashed.
    pub work: PathBuf,
}

/// Where downloads are kept, each under its SHA-256.
pub fn downloads_dir(dirs: &Dirs) -> PathBuf {
    dirs.cache.join("downloads")
}

pub struct Options {
    /// The user's own boot logo; `None` keeps the kit's.
    pub logo: Option<PathBuf>,
    pub dirs: Dirs,
    pub wait: Duration,
    /// Free bytes on the volume holding a folder.
    pub free_space: fn(&Path) -> io::Result<u64>,
}

impl Options {
    pub fn new(dirs: Dirs) -> Options {
        Options { logo: None, dirs, wait: WAIT_FOR_PLAYER, free_space }
    }
}

/// Where the release kit comes from.
pub enum KitSource {
    /// A release under this address: the one with this tag, or the latest.
    Release { base: String, tag: Option<String> },
    /// A folder holding `manifest.json` and the patches. For development.
    Folder(PathBuf),
}

/// Free bytes on the volume holding `path`.
#[cfg(unix)]
pub fn free_space(path: &Path) -> io::Result<u64> {
    use std::os::unix::ffi::OsStrExt;
    let path = std::ffi::CString::new(path.as_os_str().as_bytes())?;
    let mut stat: libc::statvfs = unsafe { std::mem::zeroed() };
    if unsafe { libc::statvfs(path.as_ptr(), &mut stat) } != 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(stat.f_bavail as u64 * stat.f_frsize as u64)
}

#[cfg(windows)]
pub fn free_space(path: &Path) -> io::Result<u64> {
    use std::{os::windows::ffi::OsStrExt, ptr::null_mut};
    use windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;

    let path = fs::canonicalize(path)?;
    let wide: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
    let mut available = 0;
    let ok = unsafe { GetDiskFreeSpaceExW(wide.as_ptr(), &mut available, null_mut(), null_mut()) };
    if ok == 0 { Err(io::Error::last_os_error()) } else { Ok(available) }
}

#[cfg(not(any(unix, windows)))]
pub fn free_space(_path: &Path) -> io::Result<u64> {
    Ok(u64::MAX)
}

/// Is this image one the logo step can use? For the screen that picks it.
pub fn check_logo(path: &Path) -> Result<(), Error> {
    splash::load_logo(path).map(|_| ())
}

/// The widest a preview needs to be: the drawn player's screen, twice over.
const PREVIEW_WIDTH: u32 = 480;

/// The logo as the player will show it, trimmed, as a PNG data URL the
/// screens can draw. Refuses what `check_logo` refuses.
pub fn logo_preview(path: &Path) -> Result<String, Error> {
    use base64::Engine;
    let mut logo = image::DynamicImage::ImageRgba8(splash::load_logo(path)?);
    if logo.width() > PREVIEW_WIDTH {
        logo = logo.resize(PREVIEW_WIDTH, u32::MAX, image::imageops::FilterType::Triangle);
    }
    let mut png = std::io::Cursor::new(Vec::new());
    logo.write_to(&mut png, image::ImageFormat::Png).map_err(std::io::Error::other)?;
    let data = base64::engine::general_purpose::STANDARD.encode(png.into_inner());
    Ok(format!("data:image/png;base64,{data}"))
}

const IDLE: u8 = 0;
const Y2_INSTALL: u8 = 1;
const APP_UPDATE: u8 = 2;

/// What the app knows about the install in progress, if any.
#[derive(Default)]
pub struct Session {
    activity: AtomicU8,
    flashing: AtomicBool,
    go: Notify,
    /// The user's word that the player is ready to be plugged in.
    ready: Notify,
    /// True while the install waits for that word, with nothing running.
    parked: AtomicBool,
    /// Tells an install that is waiting for that word to give way.
    give_way: Notify,
    /// How to stop the flasher, while one runs.
    flasher: std::sync::Mutex<Option<crate::flasher::Stopper>>,
    #[cfg(windows)]
    closing: AtomicBool,
}

impl Session {
    pub fn new() -> Session {
        Session::default()
    }

    /// False while the player is being written: quitting then can leave it
    /// unable to start.
    pub fn can_quit(&self) -> bool {
        !self.flashing.load(Ordering::SeqCst)
    }

    pub fn y2_running(&self) -> bool {
        self.activity.load(Ordering::SeqCst) == Y2_INSTALL
    }

    pub fn app_updating(&self) -> bool {
        self.activity.load(Ordering::SeqCst) == APP_UPDATE
    }

    pub fn reserve_app_update(self: &Arc<Self>) -> Option<AppUpdateReservation> {
        self.reserve(APP_UPDATE)
            .ok()
            .map(|_| AppUpdateReservation(Arc::clone(self)))
    }

    fn reserve(&self, activity: u8) -> Result<u8, u8> {
        self.activity
            .compare_exchange(IDLE, activity, Ordering::SeqCst, Ordering::SeqCst)
    }

    async fn reserve_y2(&self) -> Result<Running<'_>, Error> {
        #[cfg(windows)]
        if self.background_exit_pending() {
            return Err(Error::AlreadyRunning);
        }
        match self.reserve(Y2_INSTALL) {
            Ok(_) => {}
            Err(Y2_INSTALL) if take_over(self).await => {}
            Err(_) => return Err(Error::AlreadyRunning),
        }
        Ok(Running(self))
    }

    /// The app is quitting. A flasher that is still waiting for a player is
    /// stopped, so that none is left behind to write the next one plugged
    /// in. One that is writing is left alone. True if one was stopped.
    pub fn stop_waiting_flasher(&self) -> bool {
        let flasher = self.flasher.lock().unwrap_or_else(|e| e.into_inner());
        match (&*flasher, self.can_quit()) {
            #[cfg(windows)]
            (Some(stopper), true) => stopper.cancel_waiting(),
            #[cfg(not(windows))]
            (Some(stopper), true) => {
                stopper.stop();
                true
            }
            _ => false,
        }
    }

    #[cfg(windows)]
    pub fn prepare_exit(&self) -> bool {
        let flasher = self.flasher.lock().unwrap_or_else(|e| e.into_inner());
        if !self.can_quit() || flasher.as_ref().is_some_and(|stopper| !stopper.cancel_waiting()) {
            return false;
        }
        self.closing.store(true, Ordering::SeqCst);
        true
    }

    #[cfg(windows)]
    pub fn request_background_exit(&self) {
        self.closing.store(true, Ordering::SeqCst);
    }

    #[cfg(windows)]
    pub fn background_exit_pending(&self) -> bool {
        self.closing.load(Ordering::SeqCst)
    }

    /// The user said to quit the programs named in `Event::Busy` and go on.
    pub fn quit_busy(&self) {
        self.go.notify_one();
    }

    /// The user said the card is out and the player is off: start looking
    /// for it. Only an install that is waiting at `Event::Ready` hears this;
    /// said at any other time it is lost, never saved for the next install.
    pub fn player_ready(&self) {
        self.ready.notify_waiters();
    }
}

/// Marks the session free again however the run ends.
struct Running<'a>(&'a Session);

impl Drop for Running<'_> {
    fn drop(&mut self) {
        *self.0.flasher.lock().unwrap_or_else(|e| e.into_inner()) = None;
        self.0.flashing.store(false, Ordering::SeqCst);
        self.0.parked.store(false, Ordering::SeqCst);
        self.0.activity.store(IDLE, Ordering::SeqCst);
    }
}

pub struct AppUpdateReservation(Arc<Session>);

impl Drop for AppUpdateReservation {
    fn drop(&mut self) {
        self.0.activity.store(IDLE, Ordering::SeqCst);
    }
}

/// Keeps the system awake for the lifetime of an install.
#[cfg(not(windows))]
struct Awake(Option<std::process::Child>);

#[cfg(not(windows))]
impl Awake {
    fn start() -> Awake {
        #[cfg(target_os = "macos")]
        let child = std::process::Command::new("/usr/bin/caffeinate")
            .args(["-i", "-w", &std::process::id().to_string()])
            .stdin(std::process::Stdio::null())
            .spawn()
            .ok();
        #[cfg(not(target_os = "macos"))]
        let child = None;
        Awake(child)
    }
}

#[cfg(not(windows))]
impl Drop for Awake {
    fn drop(&mut self) {
        if let Some(child) = &mut self.0 {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

#[cfg(windows)]
struct Awake(Option<std::os::windows::io::OwnedHandle>);

#[cfg(windows)]
impl Awake {
    fn start() -> Self {
        use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
        use windows_sys::Win32::{
            Foundation::INVALID_HANDLE_VALUE,
            System::{
                Power::{PowerCreateRequest, PowerRequestSystemRequired, PowerSetRequest},
                Threading::{
                    POWER_REQUEST_CONTEXT_SIMPLE_STRING, REASON_CONTEXT, REASON_CONTEXT_0,
                },
            },
        };

        let mut reason: Vec<u16> = "Installing on your Y2".encode_utf16().chain([0]).collect();
        let context = REASON_CONTEXT {
            Version: 0,
            Flags: POWER_REQUEST_CONTEXT_SIMPLE_STRING,
            Reason: REASON_CONTEXT_0 { SimpleReasonString: reason.as_mut_ptr() },
        };
        let request = unsafe { PowerCreateRequest(&context) };
        if request.is_null() || request == INVALID_HANDLE_VALUE {
            return Self(None);
        }
        let handle = unsafe { OwnedHandle::from_raw_handle(request) };
        let ok = unsafe { PowerSetRequest(handle.as_raw_handle(), PowerRequestSystemRequired) };
        Self((ok != 0).then_some(handle))
    }
}

#[cfg(windows)]
impl Drop for Awake {
    fn drop(&mut self) {
        use std::os::windows::io::AsRawHandle;
        use windows_sys::Win32::System::Power::{PowerClearRequest, PowerRequestSystemRequired};

        if let Some(request) = &self.0 {
            unsafe { PowerClearRequest(request.as_raw_handle(), PowerRequestSystemRequired) };
        }
    }
}

/// Reports a step's progress as a percentage, once per whole percent.
struct Meter<'a> {
    step: Step,
    last: AtomicU8,
    on: &'a (dyn Fn(Event) + Sync),
}

impl<'a> Meter<'a> {
    fn new(step: Step, on: &'a (dyn Fn(Event) + Sync)) -> Self {
        Meter { step, last: AtomicU8::new(u8::MAX), on }
    }

    fn at(&self, done: u64, total: u64) {
        let pct = (done.min(total) * 100).checked_div(total).unwrap_or(100) as u8;
        if self.last.swap(pct, Ordering::SeqCst) != pct {
            (self.on)(Event::Progress(self.step, pct));
        }
    }
}

/// Run the install. Everything the user needs to see goes to `on`,
/// including the failure if it stops.
pub async fn install(
    session: &Session,
    opts: Options,
    flasher: &dyn Flasher,
    kit: KitSource,
    on: &(dyn Fn(Event) + Sync),
) -> Result<(), Error> {
    let _running = session.reserve_y2().await?;
    let _awake = Awake::start();
    let result = run(session, &opts, flasher, &kit, on).await;
    match result {
        Ok(End::Installed) => on(Event::Finished),
        // the install that took its place owns the screen now
        Ok(End::GaveWay) => {}
        Err(ref e) => on(Event::Failed(e.failure())),
    }
    result.map(|_| ())
}

/// How a run that did not fail ended.
enum End {
    Installed,
    /// It was waiting for the user's go-ahead and another install was asked
    /// for. Nothing had been started, so it stopped without a word.
    GaveWay,
}

/// An install is running. If all it is doing is waiting for the user's
/// go-ahead, the screen that could give it may be gone (the window was
/// reloaded), so it is told to give way. True if the session is now ours.
async fn take_over(session: &Session) -> bool {
    let until = Instant::now() + Duration::from_secs(2);
    while Instant::now() < until {
        if !session.parked.load(Ordering::SeqCst) {
            return false;
        }
        session.give_way.notify_waiters();
        tokio::time::sleep(Duration::from_millis(10)).await;
        match session.reserve(Y2_INSTALL) {
            Ok(_) => return true,
            Err(APP_UPDATE) => return false,
            Err(_) => {}
        }
    }
    false
}

async fn run(
    session: &Session,
    opts: &Options,
    flasher: &dyn Flasher,
    kit: &KitSource,
    on: &(dyn Fn(Event) + Sync),
) -> Result<End, Error> {
    let dirs = &opts.dirs;
    // A logo that can't be used should say so now, not after the build.
    if let Some(logo) = &opts.logo {
        block_in_place(|| check_logo(logo))?;
    }
    fs::create_dir_all(&dirs.cache)?;
    fs::create_dir_all(&dirs.work)?;
    // held until this run ends, however it ends
    let _only_us = lock_installs(&dirs.cache)?;
    let free = (opts.free_space)(&dirs.work)?;
    if free < NEED_FREE {
        return Err(Error::NoSpace { need: NEED_FREE, free });
    }

    // The firmware. A ROM already built from this exact manifest is kept,
    // and then nothing needs downloading.
    on(Event::Started(Step::Firmware));
    let text = match kit {
        KitSource::Release { base, tag: None } => fetch::latest_manifest(base).await?,
        KitSource::Release { base, tag: Some(tag) } => fetch::tagged_manifest(base, tag).await?,
        KitSource::Folder(dir) => fs::read_to_string(dir.join("manifest.json"))?,
    };
    let m = manifest::parse(&text)?;
    // named by the manifest's own hash: nothing from the manifest is a path
    let rom = dirs.cache.join(format!("rom-{}", &sha256_bytes(text.as_bytes())[..16]));
    let built = block_in_place(|| verified(&rom, &m));

    let meter = Meter::new(Step::Firmware, on);
    let mut sources = None;
    if !built {
        sources = Some(download(&m, kit, &downloads_dir(dirs), &meter).await?);
    }
    meter.at(1, 1);
    on(Event::Done(Step::Firmware));

    on(Event::Started(Step::Build));
    let meter = Meter::new(Step::Build, on);
    if let Some((stock, patches)) = sources {
        block_in_place(|| {
            let _ = fs::remove_dir_all(&rom);
            let found = |name: &str| {
                patches.iter().find(|(n, _)| n == name).map(|(_, p)| p.clone()).unwrap_or_default()
            };
            assemble(&stock, &found, &m, &rom, &|done, total| meter.at(done, total))
        })?;
    }
    meter.at(1, 1);
    on(Event::Done(Step::Build));

    // Before the files to flash are touched: a flasher from an earlier run
    // may still be reading them.
    clear_the_way(session, flasher, on).await?;

    // The copy that gets flashed. The built ROM itself is never changed, so
    // it stays good for the next run.
    let flash_dir = dirs.work.join("flash");
    block_in_place(|| -> Result<(), Error> {
        let _ = fs::remove_dir_all(&flash_dir);
        fs::create_dir_all(&flash_dir)?;
        for f in &m.files {
            fs::copy(rom.join(&f.name), flash_dir.join(&f.name))?;
        }
        Ok(())
    })?;
    if let Some(logo) = &opts.logo {
        on(Event::Started(Step::Logo));
        block_in_place(|| splash::apply(logo, &rom.join("logo.bin"), &flash_dir, &m))?;
        on(Event::Done(Step::Logo));
    }

    write(session, opts, flasher, &flash_dir, &m.scatter, on).await
}

/// The last part of every install: wait for the user to say the player is
/// off, then write the files in `flash_dir` to it.
async fn write(
    session: &Session,
    opts: &Options,
    flasher: &dyn Flasher,
    flash_dir: &Path,
    scatter: &str,
    on: &(dyn Fn(Event) + Sync),
) -> Result<End, Error> {
    // No flasher until the user says the player is off: one that is waiting
    // would write a player that was plugged in early. Listening starts
    // before the screens are told, so their answer can't slip past.
    {
        let go = session.ready.notified();
        let give_way = session.give_way.notified();
        tokio::pin!(go, give_way);
        go.as_mut().enable();
        give_way.as_mut().enable();
        session.parked.store(true, Ordering::SeqCst);
        on(Event::Ready);
        let gave_way = tokio::select! {
            _ = go => false,
            _ = give_way => true,
        };
        session.parked.store(false, Ordering::SeqCst);
        if gave_way {
            return Ok(End::GaveWay);
        }
    }

    on(Event::Started(Step::Connect));
    {
        let mut stopper = session.flasher.lock().unwrap_or_else(|e| e.into_inner());
        #[cfg(windows)]
        if session.background_exit_pending() {
            return Ok(End::GaveWay);
        }
        *stopper = Some(flasher.stopper());
    }
    let mut found = false;
    let flashed = block_in_place(|| {
        flasher.flash(flash_dir, scatter, opts.wait, &mut |event| {
            if !found && device_seen(&event) {
                found = true;
                session.flashing.store(true, Ordering::SeqCst);
                on(Event::Done(Step::Connect));
                on(Event::Started(Step::Flash));
            }
            if let (true, FlashEvent::Progress(p)) = (found, &event) {
                on(Event::Progress(Step::Flash, *p));
            }
        })
    });
    match flashed {
        // found, then stopped: the player may be half written
        Err(Error::Flash(code)) if found => return Err(Error::Midway(code)),
        other => other?,
    }
    if !found {
        on(Event::Done(Step::Connect));
        on(Event::Started(Step::Flash));
    }
    on(Event::Done(Step::Flash));
    Ok(End::Installed)
}

/// Write a ready-to-flash ROM zip to the player, as it is: nothing is
/// downloaded, built or checked against a manifest, and no logo is added.
/// For trying a build that has no release yet. Reported like `install`.
pub async fn flash_zip(
    session: &Session,
    opts: Options,
    flasher: &dyn Flasher,
    zip: &Path,
    on: &(dyn Fn(Event) + Sync),
) -> Result<(), Error> {
    let _running = session.reserve_y2().await?;
    let _awake = Awake::start();
    let result = run_zip(session, &opts, flasher, zip, on).await;
    match result {
        Ok(End::Installed) => on(Event::Finished),
        Ok(End::GaveWay) => {}
        Err(ref e) => on(Event::Failed(e.failure())),
    }
    result.map(|_| ())
}

async fn run_zip(
    session: &Session,
    opts: &Options,
    flasher: &dyn Flasher,
    zip: &Path,
    on: &(dyn Fn(Event) + Sync),
) -> Result<End, Error> {
    let dirs = &opts.dirs;
    fs::create_dir_all(&dirs.cache)?;
    fs::create_dir_all(&dirs.work)?;
    // held until this run ends, however it ends
    let _only_us = lock_installs(&dirs.cache)?;
    // a zip that can't be used says so now, before anyone is asked to quit
    let need = block_in_place(|| rom_zip::size(zip))?;
    let free = (opts.free_space)(&dirs.work)?;
    if free < need {
        return Err(Error::NoSpace { need, free });
    }
    // a flasher from an earlier run may still be reading the files
    clear_the_way(session, flasher, on).await?;

    on(Event::Started(Step::Build));
    let flash_dir = dirs.work.join("flash");
    block_in_place(|| rom_zip::unpack(zip, &flash_dir))?;
    on(Event::Done(Step::Build));

    write(session, opts, flasher, &flash_dir, rom_zip::SCATTER, on).await
}

/// One install at a time on this computer. A second copy of the app shares
/// the cache and the files to flash, and would pull them out from under the
/// first. The lock goes when the file is dropped, or when the app dies.
fn lock_installs(cache: &Path) -> Result<fs::File, Error> {
    let mut options = fs::OpenOptions::new();
    options.create(true).truncate(false).write(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        use windows_sys::Win32::Foundation::ERROR_SHARING_VIOLATION;

        // The NSIS hooks use the same exclusive open. The lock sits beside
        // the cache so removing application data can delete the entire cache.
        let mut path = cache.as_os_str().to_os_string();
        path.push(".install.lock");
        return match options.share_mode(0).open(path) {
            Err(error) if error.raw_os_error() == Some(ERROR_SHARING_VIOLATION as i32) => {
                Err(Error::OtherFlasher)
            }
            result => result.map_err(Error::Io),
        };
    }
    #[cfg(not(windows))]
    let file = options.open(cache.join("install.lock"))?;
    #[cfg(not(windows))]
    match file.try_lock() {
        Ok(()) => Ok(file),
        Err(fs::TryLockError::WouldBlock) => Err(Error::AlreadyRunning),
        Err(fs::TryLockError::Error(e)) => Err(Error::Io(e)),
    }
}

/// Is `rom` the ROM this manifest describes, file for file?
fn verified(rom: &Path, m: &Manifest) -> bool {
    m.files.iter().all(|f| {
        let path = rom.join(&f.name);
        fs::metadata(&path).is_ok_and(|meta| meta.len() == f.size)
            && sha256_file(&path).is_ok_and(|sha| sha == f.sha256)
    })
}

/// Fetch the stock firmware and the patches. Returns the stock zip and each
/// patch's path by name.
async fn download(
    m: &Manifest,
    kit: &KitSource,
    cache: &Path,
    meter: &Meter<'_>,
) -> Result<(PathBuf, Vec<(String, PathBuf)>), Error> {
    let patches: Vec<_> = m.files.iter().filter_map(|f| f.patch.as_ref()).collect();
    let total = m.stock.size + patches.iter().map(|p| p.size).sum::<u64>();
    let before = AtomicU64::new(0);
    let progress = |have: u64, _of: u64| meter.at(before.load(Ordering::SeqCst) + have, total);

    let size = (m.stock.size > 0).then_some(m.stock.size);
    let stock =
        fetch::fetch(Want { url: &m.stock.url, sha256: &m.stock.sha256, size }, cache, &progress)
            .await?;
    before.fetch_add(m.stock.size, Ordering::SeqCst);

    let mut found = Vec::new();
    for p in patches {
        let path = match kit {
            KitSource::Release { base, .. } => {
                let url = fetch::patch_url(base, &m.source.tag, &p.name);
                let want = Want { url: &url, sha256: &p.sha256, size: Some(p.size) };
                fetch::fetch(want, cache, &progress).await?
            }
            KitSource::Folder(dir) => {
                let path = dir.join(&p.name);
                let right = block_in_place(|| sha256_file(&path))? == p.sha256;
                if !right {
                    return Err(Error::Checksum { name: p.name.clone() });
                }
                path
            }
        };
        before.fetch_add(p.size, Ordering::SeqCst);
        found.push((p.name.clone(), path));
    }
    Ok((stock, found))
}

/// If programs that get in the flasher's way are running, tell the user and
/// wait for their go-ahead to quit them. Asked twice at most: after that the
/// install goes on, and a flash that can't see the player says so itself.
/// Unless what is left is an older flasher of ours: then the install stops.
async fn clear_the_way(
    session: &Session,
    flasher: &dyn Flasher,
    on: &(dyn Fn(Event) + Sync),
) -> Result<(), Error> {
    block_in_place(|| flasher.check_available())?;
    for _ask in 0..2 {
        let busy = block_in_place(|| flasher.busy_programs());
        if busy.is_empty() {
            break;
        }
        on(Event::Busy(busy.clone()));
        session.go.notified().await;
        block_in_place(|| flasher.quit(&busy))?;
        let until = Instant::now() + Duration::from_secs(3);
        while Instant::now() < until && !block_in_place(|| flasher.busy_programs()).is_empty() {
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    }
    // Other programs only hide the player. An older flasher of ours may be
    // writing one, from the very files this run is about to replace.
    let flashers = block_in_place(|| flasher.busy_programs());
    if flashers.iter().any(|p| p.name == "y2-flash") {
        return Err(Error::OtherFlasher);
    }
    Ok(())
}
