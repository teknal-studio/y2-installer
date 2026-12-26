//! Driving the bundled flasher, `y2-flash`.
//!
//! The flasher talks in lines: `[STEP] WRITE`, `[PROGRESS] 40`,
//! `[RESULT] 1 FLASH_OK`. Everything else it prints (mtkclient's own
//! chatter, rows of dots, Python logging) is ignored.

use std::path::Path;
use std::time::Duration;

use crate::error::Error;

#[cfg(unix)]
mod mac;
#[cfg(unix)]
pub use mac::MacFlasher;
#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use windows::{Stopper, WindowsFlasher};

/// The chip in the Y2, as the flasher wants it named.
pub const PLATFORM: &str = "MT6582";

/// A good flash ends with a 1 and no code; an older tool wrote this one.
const SUCCESS: &str = "FLASH_OK";

/// A way to stop a flasher from outside the call that runs it: for the app
/// quitting while the flasher still waits for a player. It holds the
/// flasher's process group while one runs, and nothing otherwise.
#[derive(Clone, Default)]
#[cfg(not(windows))]
pub struct Stopper(std::sync::Arc<std::sync::Mutex<Option<i32>>>);

#[cfg(not(windows))]
impl Stopper {
    /// Stop the flasher and everything it started, now. Does nothing when
    /// none is running. Never call this while the player is being written.
    pub fn stop(&self) {
        let running = self.0.lock().unwrap_or_else(|e| e.into_inner());
        #[cfg(unix)]
        if let Some(group) = *running {
            // held under the lock: the flasher is not collected, and its id
            // not reused, until `clear` has had the lock
            unsafe { libc::kill(-group, libc::SIGKILL) };
        }
        drop(running);
    }

    pub(crate) fn set(&self, group: i32) {
        *self.0.lock().unwrap_or_else(|e| e.into_inner()) = Some(group);
    }

    pub(crate) fn clear(&self) {
        *self.0.lock().unwrap_or_else(|e| e.into_inner()) = None;
    }
}

/// One line of the flasher's output that the app acts on.
#[derive(Debug, Clone, PartialEq)]
pub enum FlashEvent {
    /// The stage: `PLEASE_WAIT`, `DETECT`, `DOWNLOAD_DA`, `WRITE`, `DONE`...
    Step(String),
    /// Overall progress, 0 to 100.
    Progress(u8),
    /// What it is doing right now, in words.
    Action(String),
    /// Bytes written of one partition.
    Partition { name: String, done: u64, total: u64 },
    /// Seconds it expects to need.
    Eta(u32),
    Log(String),
    /// The last word. `code` is the flasher's own, like `DETECT_TIMEOUT`.
    Result { ok: bool, code: String },
}

/// Remove terminal colour codes: ESC `[`, parameters, one final letter.
fn strip_ansi(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\x1b' && chars.peek() == Some(&'[') {
            chars.next();
            for c in chars.by_ref() {
                if ('\x40'..='\x7e').contains(&c) {
                    break;
                }
            }
        } else {
            out.push(c);
        }
    }
    out
}

/// What follows `tag` on the line, if the line starts with exactly that tag.
fn after<'a>(line: &'a str, tag: &str) -> Option<&'a str> {
    let rest = line.strip_prefix(tag)?;
    if rest.is_empty() || rest.starts_with(' ') {
        Some(rest.trim())
    } else {
        None
    }
}

/// Read one line of the flasher's output. `None` for a line that isn't ours
/// to act on, or one of ours that makes no sense.
pub fn parse_line(line: &str) -> Option<FlashEvent> {
    let line = strip_ansi(line);
    let line = line.trim_end_matches(['\r', '\n']);
    let text = |rest: &str| (!rest.is_empty()).then(|| rest.to_string());

    if let Some(rest) = after(line, "[PROGRESS]") {
        // whole numbers while it waits, one decimal place while it writes
        let amount = rest.parse::<f64>().ok()?;
        return (0.0..=100.0).contains(&amount).then_some(FlashEvent::Progress(amount as u8));
    }
    if let Some(rest) = after(line, "[STEP]") {
        return text(rest).map(FlashEvent::Step);
    }
    if let Some(rest) = after(line, "[ACTION]") {
        return text(rest).map(FlashEvent::Action);
    }
    if let Some(rest) = after(line, "[LOG]") {
        return text(rest).map(FlashEvent::Log);
    }
    if let Some(rest) = after(line, "[ETA]") {
        let seconds = rest.parse::<f64>().ok()?;
        return (seconds.is_finite() && (0.0..=u32::MAX as f64).contains(&seconds))
            .then_some(FlashEvent::Eta(seconds as u32));
    }
    if let Some(rest) = after(line, "[PARTITION_PROGRESS]") {
        let (name, amounts) = rest.rsplit_once(' ')?;
        let (done, total) = amounts.split_once('/')?;
        return Some(FlashEvent::Partition {
            name: name.trim().to_string(),
            done: done.parse().ok()?,
            total: total.parse().ok()?,
        });
    }
    if let Some(rest) = after(line, "[RESULT]") {
        if rest.is_empty() {
            return None;
        }
        let (digit, code) = rest.split_once(' ').unwrap_or((rest, ""));
        let code = code.trim();
        return Some(FlashEvent::Result {
            // the bundled engine gives a good flash no code at all
            ok: digit == "1" && (code.is_empty() || code == SUCCESS),
            code: code.to_string(),
        });
    }
    None
}

/// Has the flasher found the player? Until it has, it is only waiting, and
/// the app may give up on it. After, it is never interrupted.
pub(crate) fn device_seen(event: &FlashEvent) -> bool {
    match event {
        // 8 is where the manufacturer's 1.1.7 tool sat while waiting; the
        // bundled one sits at 0 and reports 12 when the player answers.
        FlashEvent::Progress(p) => *p > 8,
        FlashEvent::Step(s) => !matches!(s.as_str(), "PLEASE_WAIT" | "WAITING" | "EXTRACTING"),
        FlashEvent::Partition { .. } => true,
        _ => false,
    }
}

/// A running program that is known to get between the flasher and the player.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct BusyProgram {
    pub name: String,
    pub pid: i32,
}

/// Is this a program that holds on to USB devices, or another flasher?
/// `name` may be a full path.
///
/// Pioneer's firmware and auto-launch helpers have blocked flashes for days
/// at a time; Android File Transfer grabs any Android device it sees.
pub fn is_busy_name(name: &str) -> bool {
    let name = name.rsplit('/').next().unwrap_or(name);
    name == "FwUpdateManagerd"
        || name.ends_with("AutoLauncher")
        || name.ends_with("AutoLauncherd")
        || name == "Android File Transfer Agent"
        || name == "InnioasisUpdater"
        || name == "Innioasis Updater"
        || name == "y2-flash"
}

pub trait Flasher: Send + Sync {
    /// A previous helper may still be writing from the shared scratch files.
    fn check_available(&self) -> Result<(), Error> {
        Ok(())
    }

    /// Programs running now that should be quit before flashing.
    fn busy_programs(&self) -> Vec<BusyProgram>;

    /// Ask those programs to quit. Only programs that `busy_programs` would
    /// list right now are touched, whatever is passed in.
    fn quit(&self, programs: &[BusyProgram]) -> Result<(), Error>;

    /// A handle that stops this flasher's run from outside. One that can't
    /// be stopped hands out a handle that does nothing.
    fn stopper(&self) -> Stopper {
        Stopper::default()
    }

    /// Write the ROM in `rom` to the player, reporting as it goes.
    ///
    /// `wait` is how long to wait for the player to be plugged in. Once the
    /// flasher has found it, there is no time limit.
    fn flash(
        &self,
        rom: &Path,
        scatter: &str,
        wait: Duration,
        on: &mut dyn FnMut(FlashEvent),
    ) -> Result<(), Error>;
}

/// The outcome of a run, from the last result line seen.
pub(crate) fn outcome(result: Option<(bool, String)>) -> Result<(), Error> {
    match result {
        Some((true, _)) => Ok(()),
        Some((false, code)) => Err(Error::Flash(code)),
        None => Err(Error::Flash("NO_RESULT".into())),
    }
}

/// A flasher that plays back a script. For tests and for trying the screens
/// without a player.
pub struct FakeFlasher {
    pub script: Vec<FlashEvent>,
}

impl Flasher for FakeFlasher {
    fn busy_programs(&self) -> Vec<BusyProgram> {
        Vec::new()
    }

    fn quit(&self, _programs: &[BusyProgram]) -> Result<(), Error> {
        Ok(())
    }

    fn flash(
        &self,
        _rom: &Path,
        _scatter: &str,
        _wait: Duration,
        on: &mut dyn FnMut(FlashEvent),
    ) -> Result<(), Error> {
        let mut result = None;
        for event in &self.script {
            if let FlashEvent::Result { ok, code } = event {
                result = Some((*ok, code.clone()));
            }
            on(event.clone());
        }
        outcome(result)
    }
}
