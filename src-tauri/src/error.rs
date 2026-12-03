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
    #[error("the bundled flasher is missing")]
    NoFlasher,
    /// The flasher's own result code, like `DETECT_TIMEOUT`.
    #[error("the flasher stopped: {0}")]
    Flash(String),
    #[error(transparent)]
    Io(#[from] std::io::Error),
}
