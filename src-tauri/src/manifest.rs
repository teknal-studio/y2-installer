//! The release kit's manifest: which files to flash, their SHA-256s, which
//! stock firmware the patches apply to, and where the boot animation sits.
//! Written by `rom/make_kit.py` in y2-rekordbox-player.
//!
//! The manifest comes off the network, and its names become paths, so
//! nothing here is trusted until `parse` has checked it.

use std::collections::HashSet;

use serde::Deserialize;

use crate::error::Error;

/// The manifest schema this app understands.
pub const SCHEMA: u32 = 1;

#[derive(Debug, Clone, Deserialize)]
pub struct Manifest {
    pub schema: u32,
    pub kit_version: String,
    pub source: Source,
    pub stock: Stock,
    /// The scatter file's name; it is also one of `files`.
    pub scatter: String,
    pub files: Vec<RomFile>,
    pub bootanimation: BootAnimation,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Source {
    pub repo: String,
    pub tag: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Stock {
    pub url: String,
    pub sha256: String,
    pub size: u64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct RomFile {
    pub name: String,
    pub size: u64,
    pub sha256: String,
    /// Set, with `patch`, when the file differs from the stock one.
    pub stock_sha256: Option<String>,
    pub patch: Option<Patch>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Patch {
    pub name: String,
    pub size: u64,
    pub sha256: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct BootAnimation {
    /// Which of `files` holds the animation.
    pub file: String,
    pub size: u64,
    /// (offset, length) pairs, in the animation's own byte order.
    pub ranges: Vec<(u64, u64)>,
}

/// Parse and check a manifest.
pub fn parse(json: &str) -> Result<Manifest, Error> {
    let bad = |why: String| Error::BadManifest(why);
    let value: serde_json::Value =
        serde_json::from_str(json).map_err(|e| bad(format!("not JSON: {e}")))?;
    // the schema first: a newer kit may not have this shape at all
    let schema = value
        .get("schema")
        .and_then(|s| s.as_u64())
        .ok_or_else(|| bad("no schema number".into()))?;
    if schema > u64::from(SCHEMA) {
        return Err(Error::NewerKit(u32::try_from(schema).unwrap_or(u32::MAX)));
    }
    if schema != u64::from(SCHEMA) {
        return Err(bad(format!("schema {schema}")));
    }
    let m: Manifest = serde_json::from_value(value).map_err(|e| bad(e.to_string()))?;
    check(&m).map_err(bad)?;
    Ok(m)
}

fn check(m: &Manifest) -> Result<(), String> {
    if !m.stock.url.starts_with("https://") {
        return Err("the stock firmware's address isn't https".into());
    }
    sha256(&m.stock.sha256)?;
    file_name(&m.scatter)?;
    file_name(&m.bootanimation.file)?;

    let mut names = HashSet::new();
    for f in &m.files {
        file_name(&f.name)?;
        sha256(&f.sha256)?;
        if !names.insert(f.name.as_str()) {
            return Err(format!("{} is listed twice", f.name));
        }
        if let Some(h) = &f.stock_sha256 {
            sha256(h)?;
        }
        if let Some(p) = &f.patch {
            file_name(&p.name)?;
            sha256(&p.sha256)?;
            if f.stock_sha256.is_none() {
                return Err(format!("{} has a patch but no stock SHA-256", f.name));
            }
        }
    }
    if !names.contains(m.scatter.as_str()) {
        return Err(format!("the scatter {} isn't one of the files", m.scatter));
    }

    let anim = &m.bootanimation;
    let holder = m
        .files
        .iter()
        .find(|f| f.name == anim.file)
        .ok_or_else(|| format!("the boot animation's file {} isn't one of the files", anim.file))?;
    if anim.ranges.is_empty() {
        return Err("the boot animation has no ranges".into());
    }
    let mut total = 0u64;
    let mut sorted = anim.ranges.clone();
    sorted.sort_unstable();
    let mut last_end = 0u64;
    for (offset, len) in sorted {
        let end = offset
            .checked_add(len)
            .filter(|end| *end <= holder.size && len > 0)
            .ok_or_else(|| format!("a boot animation range doesn't fit in {}", anim.file))?;
        if offset < last_end {
            return Err("boot animation ranges overlap".into());
        }
        last_end = end;
        total += len;
    }
    if total != anim.size {
        return Err(format!(
            "the boot animation's ranges hold {total} bytes, not {}",
            anim.size
        ));
    }
    Ok(())
}

/// A plain file name: nothing that could lead out of the folder it goes in.
fn file_name(name: &str) -> Result<(), String> {
    if is_plain_filename(name) { Ok(()) } else { Err(format!("{name:?} isn't a plain file name")) }
}

pub(crate) fn is_plain_filename(name: &str) -> bool {
    if name.is_empty() || name == "." || name == ".." || name.contains(['/', '\\', '\0', ':']) {
        return false;
    }
    #[cfg(windows)]
    {
        // Windows interprets these as device paths even when a directory and
        // extension are supplied. Trailing dots and spaces also alias names.
        let stem = name.split('.').next().unwrap_or_default().trim_end_matches(' ').to_ascii_uppercase();
        if matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$")
            || stem.strip_prefix("COM").or_else(|| stem.strip_prefix("LPT"))
                .is_some_and(|n| matches!(n, "0" | "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³"))
            || name.ends_with(['.', ' '])
            || name.contains(|c: char| c.is_ascii_control() || "<>\"|?*".contains(c))
        {
            return false;
        }
    }
    true
}

fn sha256(s: &str) -> Result<(), String> {
    let ok = s.len() == 64 && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'));
    if ok { Ok(()) } else { Err(format!("{s:?} isn't a SHA-256")) }
}
