//! What the screens can ask the app to do. Thin: the work is in `install`.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use tauri::{AppHandle, Emitter, Manager, State};

use crate::error::{Error, Failure};
use crate::fetch::KIT_BASE;
use crate::flasher::{Flasher, MacFlasher};
use crate::install::{self, Dirs, Event, KitSource, Options, Session};

/// The event the installing screen listens to. Its payload is an `Event`.
pub const INSTALL_EVENT: &str = "install-event";
/// Where people can tip TEKNAL. With `INSTAGRAM_PAGE`, the only web pages
/// the app opens, and only when asked to; the screens can't hand it any
/// other address.
pub const TIP_PAGE: &str = "https://ko-fi.com/teknal";
/// Where people can ask TEKNAL for help.
pub const INSTAGRAM_PAGE: &str = "https://instagram.com/DJ_TEKNAL";
/// Sent when the user tries to quit while the player is being written.
pub const QUIT_ASKED: &str = "quit-asked";

fn dirs(app: &AppHandle) -> Result<Dirs, Error> {
    let cache = app.path().app_cache_dir().map_err(|e| Error::Io(std::io::Error::other(e)))?;
    Ok(Dirs { work: cache.join("work"), cache })
}

fn flasher(app: &AppHandle) -> Result<Box<dyn Flasher>, Error> {
    #[cfg(debug_assertions)]
    if let Ok(how) = std::env::var("Y2_FAKE_FLASH") {
        return Ok(Box::new(dev::fake_flasher(&how)));
    }
    let resources = app.path().resource_dir().map_err(|_| Error::NoFlasher)?;
    Ok(Box::new(MacFlasher::locate(&resources)?))
}

fn kit() -> KitSource {
    #[cfg(debug_assertions)]
    if let Ok(dir) = std::env::var("Y2_KIT_DIR") {
        return KitSource::Folder(PathBuf::from(dir));
    }
    KitSource::Release { base: KIT_BASE.to_string() }
}

/// Development only, compiled out of release builds: a kit from a folder and
/// a flasher that only pretends, so the screens can be tried with no player.
#[cfg(debug_assertions)]
mod dev {
    use std::path::Path;
    use std::time::Duration;

    use crate::error::Error;
    use crate::flasher::{BusyProgram, FakeFlasher, FlashEvent, Flasher};

    /// A pretend flasher slow enough to watch: it waits before each thing it
    /// reports, the way a person takes a moment to plug the player in.
    pub struct Unhurried(FakeFlasher);

    impl Flasher for Unhurried {
        fn busy_programs(&self) -> Vec<BusyProgram> {
            self.0.busy_programs()
        }

        fn quit(&self, programs: &[BusyProgram]) -> Result<(), Error> {
            self.0.quit(programs)
        }

        fn flash(
            &self,
            rom: &Path,
            scatter: &str,
            wait: Duration,
            on: &mut dyn FnMut(FlashEvent),
        ) -> Result<(), Error> {
            self.0.flash(rom, scatter, wait, &mut |event| {
                let pause = if matches!(event, FlashEvent::Progress(_)) { 400 } else { 2500 };
                std::thread::sleep(Duration::from_millis(pause));
                on(event);
            })
        }
    }

    /// `ok`, or a failure code such as `DETECT_TIMEOUT`.
    pub fn fake_flasher(how: &str) -> Unhurried {
        Unhurried(script(how))
    }

    fn script(how: &str) -> FakeFlasher {
        let mut script = vec![FlashEvent::Step("PLEASE_WAIT".into()), FlashEvent::Progress(0)];
        if how == "ok" {
            script.push(FlashEvent::Step("DETECT".into()));
            script.extend((12..=100).step_by(8).map(FlashEvent::Progress));
            script.push(FlashEvent::Result { ok: true, code: "FLASH_OK".into() });
        } else {
            script.push(FlashEvent::Result { ok: false, code: how.to_string() });
        }
        FakeFlasher { script }
    }
}

/// Can this image be used as the boot logo? If so, how the player will show
/// it, as a picture the screen can draw.
#[tauri::command]
pub async fn check_logo(path: String) -> Result<String, Failure> {
    tokio::task::spawn_blocking(move || install::logo_preview(Path::new(&path)))
        .await
        .map_err(|e| Error::Io(std::io::Error::other(e)).failure())?
        .map_err(|e| e.failure())
}

/// Install on the player. Progress, the end and any failure arrive as
/// `install-event`; the returned failure is the same one, for a caller that
/// wants it. A second install while one runs is refused without an event.
#[tauri::command]
pub async fn install(
    app: AppHandle,
    session: State<'_, Arc<Session>>,
    logo: Option<String>,
) -> Result<(), Failure> {
    let session = session.inner().clone();
    let report = |event: Event| {
        let _ = app.emit(INSTALL_EVENT, event);
    };
    let prepared = dirs(&app).and_then(|dirs| Ok((dirs, flasher(&app)?)));
    let (dirs, flasher) = match prepared {
        Ok(ready) => ready,
        Err(e) => {
            report(Event::Failed(e.failure()));
            return Err(e.failure());
        }
    };
    let opts = Options { logo: logo.map(PathBuf::from), ..Options::new(dirs) };
    install::install(&session, opts, flasher.as_ref(), kit(), &report).await.map_err(|e| e.failure())
}

/// The user agreed to quit the programs named in a `busy` event.
#[tauri::command]
pub fn quit_busy(session: State<'_, Arc<Session>>) {
    session.quit_busy();
}

/// The user took the card out and turned the player off, after a `ready`
/// event.
#[tauri::command]
pub fn player_ready(session: State<'_, Arc<Session>>) {
    session.player_ready();
}

/// Open one of the app's own pages in the user's browser.
fn open_page(page: &'static str) {
    #[cfg(target_os = "macos")]
    let _ = std::process::Command::new("/usr/bin/open").arg(page).spawn();
    #[cfg(not(target_os = "macos"))]
    let _ = page;
}

/// Open the tip page in the user's own browser.
#[tauri::command]
pub fn open_tip_page() {
    open_page(TIP_PAGE);
}

/// Open TEKNAL's Instagram in the user's own browser.
#[tauri::command]
pub fn open_instagram() {
    open_page(INSTAGRAM_PAGE);
}

/// False while the player is being written.
#[tauri::command]
pub fn can_quit(session: State<'_, Arc<Session>>) -> bool {
    session.can_quit()
}

/// The user was warned and chose to quit anyway.
#[tauri::command]
pub fn quit_anyway(app: AppHandle) {
    app.exit(0);
}
