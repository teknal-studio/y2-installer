//! Everything that can go wrong during an install.

#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// The kit's manifest has a schema this app doesn't know.
    #[error("the kit needs a newer app (manifest schema {0})")]
    NewerKit(u32),
    #[error("bad manifest: {0}")]
    BadManifest(String),
    #[error("downloading {url} failed: {reason}")]
    Download { url: String, reason: String },
    #[error("{name} doesn't match its SHA-256")]
    Checksum { name: String },
    #[error("not enough disk space: need {need} bytes, {free} free")]
    NoSpace { need: u64, free: u64 },
    #[error("can't use this logo: {0}")]
    BadLogo(String),
    /// A test ROM zip that can't be flashed. The reason follows "can't use
    /// this zip:" and is shown to the user.
    #[error("can't use this zip: {0}")]
    BadZip(String),
    #[error("the bundled flasher is missing")]
    NoFlasher,
    /// The flasher's own result code, like `DETECT_TIMEOUT`.
    #[error("the flasher stopped: {0}")]
    Flash(String),
    /// The same, after the player was found: it may be half written.
    #[error("the flasher stopped after it found the player: {0}")]
    Midway(String),
    #[error("an install is already running")]
    AlreadyRunning,
    /// A flasher from an earlier run is still going and would not quit.
    #[error("another flasher is still running")]
    OtherFlasher,
    #[error(transparent)]
    Io(#[from] std::io::Error),
}

/// What the user is told when an install stops. Plain words only: no file
/// paths, no internals beyond a short code they can pass on.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct Failure {
    pub title: String,
    pub body: String,
    /// Whether "Try again" is worth offering.
    pub can_retry: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub release_help: bool,
}

impl Error {
    pub fn failure(&self) -> Failure {
        let say = |title: &str, body: &str, can_retry: bool| Failure {
            title: title.to_string(),
            body: body.to_string(),
            can_retry,
            release_help: false,
        };
        #[cfg(windows)]
        let release_help = |title, body, can_retry| Failure {
            release_help: true,
            ..say(title, body, can_retry)
        };
        let stopped = |code: &str| {
            say(
                "The install stopped",
                &format!(
                    "Nothing you did wrong. Try again; if it stops again, tell us this code: {code}."
                ),
                true,
            )
        };
        match self {
            Error::Flash(code) => match code.as_str() {
                #[cfg(windows)]
                "DETECT_TIMEOUT" => release_help(
                    "We couldn't see your Y2",
                    "Check that the Y2 is off and try another USB port with its original cable. If Windows shows a device setup error, check the USB setup instructions on the release page.",
                    true,
                ),
                #[cfg(not(windows))]
                "DETECT_TIMEOUT" => say(
                    "We couldn't see your Y2",
                    "Check that it's turned off, that the cable is the one that came with it, and try another USB port.",
                    true,
                ),
                "CONNECTION_FAILED" => say(
                    "The Y2 dropped the connection",
                    "Unplug it, press the pinhole once, and try again with the Y2 turned off.",
                    true,
                ),
                #[cfg(windows)]
                "ROOT_REQUIRED" | "USB_DRIVER_MISSING" | "DRIVER_NOT_INSTALLED" | "DRIVER_REQUIRED" => release_help(
                    "Windows couldn't open your Y2",
                    "Check the Windows USB setup instructions on the release page. Reconnect your Y2 when setup is complete, then try again.",
                    true,
                ),
                #[cfg(windows)]
                "USB_LIBRARY_UNAVAILABLE" => release_help(
                    "This copy of the app couldn't load its USB library",
                    "Download the Windows setup file from the release page and reinstall the app.",
                    false,
                ),
                #[cfg(not(windows))]
                "ROOT_REQUIRED" => say(
                    "Your Mac wouldn't let us write to the Y2",
                    "Try again and enter your Mac password when asked.",
                    true,
                ),
                // the flasher's code may be a sentence; keep what we show short
                code => stopped(&code.chars().take(60).collect::<String>()),
            },
            Error::Midway(code) => say(
                "The install stopped partway",
                &format!(
                    "Your Y2 may not start until the install finishes. Unplug it, press the \
                     pinhole once, plug it back in and try again. If it stops again, tell us \
                     this code: {}.",
                    code.chars().take(60).collect::<String>()
                ),
                true,
            ),
            Error::OtherFlasher => say(
                "Another install is still running",
                "It may still be writing a Y2. Wait a few minutes, then try again.",
                true,
            ),
            Error::Download { .. } => say(
                "The download stopped",
                "Check your internet connection. We'll carry on from where it stopped.",
                true,
            ),
            Error::Checksum { .. } => say(
                "A file didn't download correctly",
                "We've thrown it away. Try again to fetch it fresh.",
                true,
            ),
            Error::NoSpace { need, free } => {
                // in tenths of a GB, rounded up: freeing what we say is enough
                let tenths = need.saturating_sub(*free).div_ceil(100_000_000).max(1);
                say(
                    if cfg!(windows) { "Not enough room on this PC" } else { "Not enough room on this Mac" },
                    &format!("Free up {}.{} GB and try again.", tenths / 10, tenths % 10),
                    true,
                )
            }
            Error::NewerKit(_) => say(
                "This app is out of date",
                "Download the newest TEKNAL STUDIO Y2 Updater to continue.",
                false,
            ),
            Error::NoFlasher => say(
                "This copy of the app is damaged",
                "Download TEKNAL STUDIO Y2 Updater again and replace this copy.",
                false,
            ),
            Error::BadLogo(why) => {
                // the reasons are written to follow "can't use this logo:"
                let mut chars = why.chars();
                let body = match chars.next() {
                    Some(first) => format!("{}{}.", first.to_uppercase(), chars.as_str()),
                    None => String::new(),
                };
                say("We can't use that image", &body, true)
            }
            Error::BadZip(why) => {
                let mut chars = why.chars();
                let body = match chars.next() {
                    Some(first) => format!("{}{}.", first.to_uppercase(), chars.as_str()),
                    None => String::new(),
                };
                say("We can't use that zip", &body, false)
            }
            Error::BadManifest(_) => stopped("KIT"),
            Error::AlreadyRunning => stopped("BUSY"),
            Error::Io(_) => stopped("FILES"),
        }
    }
}
