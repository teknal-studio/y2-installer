//! Stock firmware plus the kit's patches gives the ROM.
//!
//! A patch is a zstd stream made with the stock file as its dictionary
//! (`zstd --patch-from=<stock> --long=31`), so it copies from the stock file
//! whatever the stock file already has. Every finished file is checked
//! against the manifest's SHA-256: what comes out is, byte for byte, the ROM
//! the release was built as.

use std::fs::{self, File};
use std::io::{self, BufReader, BufWriter, Read, Write};
use std::path::{Path, PathBuf};

use memmap2::Mmap;

use crate::error::Error;
use crate::hash::sha256_file;
use crate::manifest::Manifest;

/// The largest window a patch may ask for: `--long=31`.
const WINDOW_LOG_MAX: u32 = 31;

/// Rebuild a file from its stock version and a patch.
pub fn apply_patch(stock: &Path, patch: &Path, out: &Path) -> Result<(), Error> {
    patch_into(stock, patch, out, u64::MAX)
}

/// `apply_patch`, writing at most `limit` bytes: a patch that unpacks to
/// more than its file should hold must not fill the disk.
fn patch_into(stock: &Path, patch: &Path, out: &Path, limit: u64) -> Result<(), Error> {
    let stock_file = File::open(stock)?;
    // an empty file can't be mapped
    let map = if stock_file.metadata()?.len() == 0 {
        None
    } else {
        // SAFETY: the file is our own copy in the work folder; nothing else
        // writes to it while it is mapped.
        Some(unsafe { Mmap::map(&stock_file)? })
    };
    let prefix: &[u8] = map.as_deref().unwrap_or(&[]);

    let mut decoder =
        zstd::stream::read::Decoder::with_ref_prefix(BufReader::new(File::open(patch)?), prefix)?;
    decoder.window_log_max(WINDOW_LOG_MAX)?;
    let mut writer = BufWriter::new(File::create(out)?);
    io::copy(&mut decoder.take(limit), &mut writer)?;
    writer.flush()?;
    Ok(())
}

/// No stock file is near this size; the largest is under 1 GiB.
const STOCK_FILE_MAX: u64 = 4 << 30;

/// Build the ROM in `out` from the stock zip and the patches.
///
/// Only the files the manifest lists are taken from the zip. The zip may
/// hold them in a folder: wherever the scatter file is, is the root.
/// `patches` gives the local path of a patch by its name.
pub fn assemble(
    stock_zip: &Path,
    patches: &dyn Fn(&str) -> PathBuf,
    m: &Manifest,
    out: &Path,
    progress: &dyn Fn(u64, u64),
) -> Result<(), Error> {
    let mut zip = zip::ZipArchive::new(BufReader::new(File::open(stock_zip)?))
        .map_err(|e| Error::BadManifest(format!("the stock firmware isn't a zip: {e}")))?;
    let root = zip
        .file_names()
        .find(|n| n.rsplit('/').next() == Some(m.scatter.as_str()))
        .map(|n| n[..n.len() - m.scatter.len()].to_string())
        .ok_or_else(|| Error::BadManifest(format!("the stock firmware has no {}", m.scatter)))?;

    fs::create_dir_all(out)?;
    let scratch = out.join(".stock");
    let _ = fs::remove_dir_all(&scratch);
    fs::create_dir_all(&scratch)?;

    let total: u64 = m.files.iter().map(|f| f.size).sum();
    let mut done = 0u64;
    progress(done, total);
    let result = (|| {
        for f in &m.files {
            let dest = out.join(&f.name);
            let entry = zip.by_name(&format!("{root}{}", f.name)).map_err(|_| {
                Error::BadManifest(format!("the stock firmware has no {}", f.name))
            })?;
            match (&f.patch, &f.stock_sha256) {
                (Some(patch), Some(stock_sha)) => {
                    let stock = scratch.join(&f.name);
                    io::copy(&mut entry.take(STOCK_FILE_MAX), &mut File::create(&stock)?)?;
                    if sha256_file(&stock)? != *stock_sha {
                        return Err(Error::Checksum { name: f.name.clone() });
                    }
                    // one byte over is enough to fail the size check below
                    let limit = f.size.saturating_add(1);
                    let patched = patch_into(&stock, &patches(&patch.name), &dest, limit);
                    fs::remove_file(&stock)?;
                    if let Err(e) = patched {
                        let _ = fs::remove_file(&dest);
                        return Err(e);
                    }
                }
                _ => {
                    let limit = f.size.saturating_add(1);
                    io::copy(&mut entry.take(limit), &mut File::create(&dest)?)?;
                }
            }
            let right = fs::metadata(&dest)?.len() == f.size && sha256_file(&dest)? == f.sha256;
            if !right {
                fs::remove_file(&dest)?;
                return Err(Error::Checksum { name: f.name.clone() });
            }
            done += f.size;
            progress(done, total);
        }
        Ok(())
    })();
    let _ = fs::remove_dir_all(&scratch);
    result
}
