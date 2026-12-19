//! A ready-to-flash ROM in a zip: the scatter and the images it names, flat,
//! as `rom/package_rom.py` in y2-rekordbox-player writes it. For testing a
//! build that has no release yet. Nothing in it is checked against a
//! manifest, because there is none; only that it can be unpacked safely.

use std::fs::{self, File};
use std::io;
use std::path::Path;

use zip::ZipArchive;

use crate::error::Error;

/// The scatter's name in every Y2 ROM.
pub const SCATTER: &str = "MT6582_Android_scatter.txt";

/// A plain file name: nothing that could lead out of the folder it goes in.
fn plain(name: &str) -> bool {
    !name.is_empty() && name != "." && name != ".." && !name.contains(['/', '\\', '\0', ':'])
}

/// Open the zip and check every name in it. Returns it with its unpacked size.
fn open(zip: &Path) -> Result<(ZipArchive<File>, u64), Error> {
    let bad = |why: &str| Error::BadZip(why.to_string());
    let file = File::open(zip).map_err(|_| bad("it can't be opened"))?;
    let mut archive = ZipArchive::new(file).map_err(|_| bad("it isn't a zip file"))?;
    let mut total = 0u64;
    let mut scatter = false;
    for i in 0..archive.len() {
        let entry = archive.by_index_raw(i).map_err(|_| bad("it is damaged"))?;
        if !plain(entry.name()) {
            return Err(bad("it holds folders, and a ROM zip holds only files"));
        }
        scatter |= entry.name() == SCATTER;
        total = total.saturating_add(entry.size());
    }
    if !scatter {
        return Err(bad("it has no scatter file, so it isn't a Y2 ROM"));
    }
    Ok((archive, total))
}

/// How many bytes the zip unpacks to, if it is one that can be flashed.
pub fn size(zip: &Path) -> Result<u64, Error> {
    open(zip).map(|(_, total)| total)
}

/// Unpack the zip into `into`, which is emptied first. Nothing is written
/// unless every name in the zip is a plain file name and the scatter is
/// among them.
pub fn unpack(zip: &Path, into: &Path) -> Result<(), Error> {
    let (mut archive, total) = open(zip)?;
    let _ = fs::remove_dir_all(into);
    fs::create_dir_all(into)?;
    let mut written = 0u64;
    for i in 0..archive.len() {
        let entry = archive.by_index(i).map_err(|_| Error::BadZip("it is damaged".into()))?;
        // checked in `open`; the name is the only part of the zip that
        // becomes a path
        let name = entry.name().to_string();
        let mut out = File::create(into.join(&name))?;
        // No more than the zip said it holds, whatever its data unpacks to.
        // Read and written apart: a full disk is not a damaged zip.
        let room = total - written;
        let mut limited = io::Read::take(entry, room + 1);
        let mut buf = vec![0u8; 1 << 20];
        let mut n = 0u64;
        loop {
            let got = io::Read::read(&mut limited, &mut buf)
                .map_err(|_| Error::BadZip("it is damaged".into()))?;
            if got == 0 {
                break;
            }
            io::Write::write_all(&mut out, &buf[..got])?;
            n += got as u64;
        }
        if n > room {
            let _ = fs::remove_dir_all(into);
            return Err(Error::BadZip("it is damaged".into()));
        }
        written += n;
    }
    Ok(())
}
