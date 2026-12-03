//! Stock firmware plus the kit's patches gives the ROM, checked by SHA-256.
//! Synthetic files only, never firmware.
mod common;

use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;

use common::noise;
use serde_json::json;
use y2_updater::assemble::{apply_patch, assemble};
use y2_updater::error::Error;
use y2_updater::hash::sha256_bytes;
use y2_updater::manifest::{self, Manifest};

const SCATTER: &[u8] = b"- partition_name: ANDROID\n  file_name: system.img\n";

struct Kit {
    dir: tempfile::TempDir,
    stock_system: Vec<u8>,
    new_system: Vec<u8>,
}

impl Kit {
    /// A "vendor" image of noise, and a ROM that moves it and adds our own.
    fn new() -> Kit {
        let stock_system = noise(256 * 1024, 7);
        let mut new_system = b"rockbox".repeat(1000);
        new_system.extend_from_slice(&stock_system[4096..]);
        new_system.extend_from_slice(&stock_system[..4096]);
        Kit { dir: tempfile::tempdir().unwrap(), stock_system, new_system }
    }

    fn path(&self, name: &str) -> PathBuf {
        self.dir.path().join(name)
    }

    fn write(&self, name: &str, data: &[u8]) -> PathBuf {
        let p = self.path(name);
        fs::write(&p, data).unwrap();
        p
    }

    /// The patch, made with the zstd library.
    fn patch(&self) -> PathBuf {
        let out = self.path("system.img.patch");
        let mut enc =
            zstd::stream::write::Encoder::with_ref_prefix(File::create(&out).unwrap(), 19, &self.stock_system)
                .unwrap();
        enc.long_distance_matching(true).unwrap();
        enc.write_all(&self.new_system).unwrap();
        enc.finish().unwrap();
        out
    }

    /// The stock zip, its files under `prefix`, plus extras.
    fn stock_zip(&self, prefix: &str, extras: &[(&str, &[u8])]) -> PathBuf {
        let out = self.path("stock.zip");
        let mut zip = zip::ZipWriter::new(File::create(&out).unwrap());
        let opts = zip::write::SimpleFileOptions::default();
        let mut add = |name: String, data: &[u8]| {
            zip.start_file(name, opts).unwrap();
            zip.write_all(data).unwrap();
        };
        add(format!("{prefix}scatter.txt"), SCATTER);
        add(format!("{prefix}preloader.bin"), b"preloader");
        add(format!("{prefix}system.img"), &self.stock_system);
        for (name, data) in extras {
            add(name.to_string(), data);
        }
        zip.finish().unwrap();
        out
    }

    fn manifest(&self) -> Manifest {
        let patch = fs::read(self.patch()).unwrap();
        manifest::parse(
            &json!({
                "schema": 1, "kit_version": "1.0.0",
                "source": {"repo": "o/r", "tag": "v1.0.0"},
                "stock": {"url": "https://example.com/s.zip", "sha256": sha256_bytes(b""), "size": 0},
                "scatter": "scatter.txt",
                "files": [
                    {"name": "scatter.txt", "size": SCATTER.len(), "sha256": sha256_bytes(SCATTER)},
                    {"name": "preloader.bin", "size": 9, "sha256": sha256_bytes(b"preloader")},
                    {"name": "system.img", "size": self.new_system.len(),
                     "sha256": sha256_bytes(&self.new_system),
                     "stock_sha256": sha256_bytes(&self.stock_system),
                     "patch": {"name": "system.img.patch", "size": patch.len(),
                               "sha256": sha256_bytes(&patch)}}
                ],
                "bootanimation": {"file": "system.img", "size": 16, "ranges": [[0, 16]]}
            })
            .to_string(),
        )
        .unwrap()
    }

    fn assemble(&self, zip: &Path, m: &Manifest) -> Result<PathBuf, Error> {
        let out = self.path("rom");
        assemble(zip, &|name| self.path(name), m, &out, &|_, _| {})?;
        Ok(out)
    }
}

fn names(dir: &Path) -> Vec<String> {
    let mut v: Vec<String> =
        fs::read_dir(dir).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
    v.sort();
    v
}

#[test]
fn rust_made_patch_round_trips() {
    let k = Kit::new();
    let stock = k.write("stock.img", &k.stock_system);
    let patch = k.patch();
    // the vendor data is copied from stock, not carried
    assert!(fs::metadata(&patch).unwrap().len() < 16 * 1024);
    let out = k.path("out.img");
    apply_patch(&stock, &patch, &out).unwrap();
    assert_eq!(fs::read(out).unwrap(), k.new_system);
}

#[test]
fn cli_made_patch_round_trips() {
    // what the release kit really ships: `zstd --patch-from --long=31`
    let k = Kit::new();
    let stock = k.write("stock.img", &k.stock_system);
    let new = k.write("new.img", &k.new_system);
    let patch = k.path("cli.patch");
    let made = Command::new("zstd")
        .args(["-q", "-f", "--long=31", "-19"])
        .arg(format!("--patch-from={}", stock.display()))
        .arg(&new)
        .arg("-o")
        .arg(&patch)
        .status();
    match made {
        Ok(status) => assert!(status.success()),
        Err(_) => {
            eprintln!("SKIPPED cli_made_patch_round_trips: no zstd command on this machine");
            return;
        }
    }
    let out = k.path("out.img");
    apply_patch(&stock, &patch, &out).unwrap();
    assert_eq!(fs::read(out).unwrap(), k.new_system);
}

#[test]
fn a_patch_that_is_not_zstd_fails() {
    let k = Kit::new();
    let stock = k.write("stock.img", &k.stock_system);
    let patch = k.write("bad.patch", b"not a zstd stream");
    assert!(apply_patch(&stock, &patch, &k.path("out.img")).is_err());
}

#[test]
fn assembles_patched_and_unpatched_files() {
    let k = Kit::new();
    let m = k.manifest();
    let rom = k.assemble(&k.stock_zip("", &[]), &m).unwrap();
    assert_eq!(names(&rom), ["preloader.bin", "scatter.txt", "system.img"]);
    assert_eq!(fs::read(rom.join("system.img")).unwrap(), k.new_system);
    assert_eq!(fs::read(rom.join("preloader.bin")).unwrap(), b"preloader");
    assert_eq!(fs::read(rom.join("scatter.txt")).unwrap(), SCATTER);
}

#[test]
fn stock_nested_in_a_folder_is_found() {
    let k = Kit::new();
    let m = k.manifest();
    let rom = k.assemble(&k.stock_zip("rom_y2/files/", &[]), &m).unwrap();
    assert_eq!(fs::read(rom.join("system.img")).unwrap(), k.new_system);
}

#[test]
fn zip_entries_the_manifest_does_not_list_are_ignored() {
    let k = Kit::new();
    let m = k.manifest();
    let zip = k.stock_zip("r/", &[("r/userdata.img", b"x"), ("../escape.txt", b"x"), ("other/system.img", b"x")]);
    let rom = k.assemble(&zip, &m).unwrap();
    assert_eq!(names(&rom), ["preloader.bin", "scatter.txt", "system.img"]);
    assert!(!k.path("escape.txt").exists());
}

#[test]
fn wrong_stock_file_is_refused() {
    let mut k = Kit::new();
    let m = k.manifest();
    k.stock_system[0] ^= 1; // the zip now holds a different stock image
    let r = k.assemble(&k.stock_zip("", &[]), &m);
    assert!(matches!(&r, Err(Error::Checksum { name }) if name == "system.img"), "{r:?}");
    assert!(!k.path("rom").join("system.img").exists());
}

#[test]
fn wrong_unpatched_file_is_refused_and_removed() {
    let k = Kit::new();
    let mut m = k.manifest();
    m.files[1].sha256 = sha256_bytes(b"something else");
    let r = k.assemble(&k.stock_zip("", &[]), &m);
    assert!(matches!(&r, Err(Error::Checksum { name }) if name == "preloader.bin"), "{r:?}");
    assert!(!k.path("rom").join("preloader.bin").exists());
}

#[test]
fn wrong_result_is_refused_and_removed() {
    let k = Kit::new();
    let mut m = k.manifest();
    m.files[2].sha256 = sha256_bytes(b"something else");
    let r = k.assemble(&k.stock_zip("", &[]), &m);
    assert!(matches!(&r, Err(Error::Checksum { name }) if name == "system.img"), "{r:?}");
    assert!(!k.path("rom").join("system.img").exists());
}

#[test]
fn files_bigger_than_the_manifest_says_are_refused() {
    // a patch or zip entry that unpacks to more than expected must not be
    // written out in full
    for which in [1, 2] {
        let k = Kit::new();
        let mut m = k.manifest();
        m.files[which].size = 5;
        let r = k.assemble(&k.stock_zip("", &[]), &m);
        assert!(matches!(&r, Err(Error::Checksum { .. })), "{r:?}");
        assert!(!k.path("rom").join(&m.files[which].name).exists());
    }
}

#[test]
fn a_stock_zip_without_a_listed_file_fails() {
    let k = Kit::new();
    let mut m = k.manifest();
    m.files[1].name = "lk.bin".into();
    assert!(k.assemble(&k.stock_zip("", &[]), &m).is_err());
}

#[test]
fn nothing_is_left_behind_but_the_rom() {
    let k = Kit::new();
    let m = k.manifest();
    let rom = k.assemble(&k.stock_zip("", &[]), &m).unwrap();
    assert!(names(&rom).iter().all(|n| !n.starts_with('.')), "{:?}", names(&rom));
}

#[test]
fn progress_ends_at_the_total() {
    let k = Kit::new();
    let m = k.manifest();
    let seen = std::sync::Mutex::new(Vec::new());
    assemble(&k.stock_zip("", &[]), &|n| k.path(n), &m, &k.path("rom"), &|d, t| {
        seen.lock().unwrap().push((d, t))
    })
    .unwrap();
    let seen = seen.into_inner().unwrap();
    let total: u64 = m.files.iter().map(|f| f.size).sum();
    assert_eq!(*seen.last().unwrap(), (total, total));
}

/// By hand, with real files that never enter this repo:
/// `Y2_KIT_DIR` (manifest.json and the patches) and `Y2_STOCK_ZIP`.
/// Run under `/usr/bin/time -l` to see the peak memory.
#[test]
#[ignore]
fn assembles_the_real_kit() {
    let kit = PathBuf::from(std::env::var("Y2_KIT_DIR").expect("set Y2_KIT_DIR"));
    let stock = PathBuf::from(std::env::var("Y2_STOCK_ZIP").expect("set Y2_STOCK_ZIP"));
    let m = manifest::parse(&fs::read_to_string(kit.join("manifest.json")).unwrap()).unwrap();
    let out = tempfile::tempdir().unwrap();
    let started = std::time::Instant::now();
    assemble(&stock, &|name| kit.join(name), &m, out.path(), &|_, _| {}).unwrap();
    println!("assembled {} files in {:.1?}", m.files.len(), started.elapsed());
    assert_eq!(names(out.path()).len(), m.files.len());
}
