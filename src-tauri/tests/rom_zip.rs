//! A ready-to-flash ROM zip, as `rom/package_rom.py` writes it: unpacked
//! only if every name in it is a plain file name and the scatter is there.
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};

use y2_updater::error::Error;
use y2_updater::rom_zip::{size, unpack, SCATTER};

fn make_zip(dir: &Path, entries: &[(&str, &[u8])]) -> PathBuf {
    let path = dir.join("rom_y2.zip");
    let mut zip = zip::ZipWriter::new(File::create(&path).unwrap());
    let opts = zip::write::SimpleFileOptions::default();
    for (name, data) in entries {
        zip.start_file(*name, opts).unwrap();
        zip.write_all(data).unwrap();
    }
    zip.finish().unwrap();
    path
}

fn names(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

#[test]
fn unpacks_the_scatter_and_images() {
    let dir = tempfile::tempdir().unwrap();
    let zip = make_zip(dir.path(), &[(SCATTER, b"scatter"), ("system.img", b"system"), ("boot.img", b"boot")]);
    let into = dir.path().join("flash");
    // what an earlier run left is not flashed with this one
    fs::create_dir_all(&into).unwrap();
    fs::write(into.join("old.img"), b"old").unwrap();

    unpack(&zip, &into).unwrap();
    assert_eq!(names(&into), vec![SCATTER, "boot.img", "system.img"]);
    assert_eq!(fs::read(into.join("system.img")).unwrap(), b"system");
    assert_eq!(fs::read(into.join(SCATTER)).unwrap(), b"scatter");
}

#[test]
fn size_is_the_unpacked_total() {
    let dir = tempfile::tempdir().unwrap();
    let zip = make_zip(dir.path(), &[(SCATTER, &[0u8; 100]), ("system.img", &[0u8; 5000])]);
    assert_eq!(size(&zip).unwrap(), 5100);
}

#[test]
fn refuses_a_zip_with_no_scatter() {
    let dir = tempfile::tempdir().unwrap();
    let zip = make_zip(dir.path(), &[("system.img", b"system")]);
    let into = dir.path().join("flash");
    assert!(matches!(size(&zip), Err(Error::BadZip(_))));
    assert!(matches!(unpack(&zip, &into), Err(Error::BadZip(_))));
    assert!(!into.join("system.img").exists());
}

#[test]
fn refuses_a_name_that_is_a_path() {
    for bad in ["../evil.img", "dir/x.img", "/abs.img", "dir\\x.img", "rom/"] {
        let dir = tempfile::tempdir().unwrap();
        let zip = make_zip(dir.path(), &[(SCATTER, b"scatter"), (bad, b"evil")]);
        let into = dir.path().join("work").join("flash");
        assert!(matches!(unpack(&zip, &into), Err(Error::BadZip(_))), "{bad}");
        // nothing at all was written, inside or out
        assert!(!into.join(SCATTER).exists(), "{bad}");
        assert_eq!(names(dir.path()), vec!["rom_y2.zip"], "{bad}");
    }
}

#[cfg(windows)]
#[test]
fn refuses_device_names_and_file_aliases() {
    let dir = tempfile::tempdir().unwrap();
    for bad in ["NUL.bin", "lpt².img", "aux .img", "scatter.txt.", "boot.img "] {
        let zip = make_zip(dir.path(), &[(SCATTER, b"scatter"), (bad, b"data")]);
        assert!(matches!(size(&zip), Err(Error::BadZip(_))), "{bad}");
    }
}

#[test]
fn refuses_a_file_that_is_not_a_zip() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("notes.zip");
    fs::write(&path, b"these are notes").unwrap();
    assert!(matches!(unpack(&path, &dir.path().join("flash")), Err(Error::BadZip(_))));
    assert!(matches!(size(&dir.path().join("gone.zip")), Err(Error::BadZip(_))));
}

#[test]
fn the_user_is_told_in_plain_words() {
    let dir = tempfile::tempdir().unwrap();
    // the zip's own names never reach the user
    let zip = make_zip(dir.path(), &[(SCATTER, b"scatter"), ("../../Users/someone/evil.img", b"evil")]);
    let said = unpack(&zip, &dir.path().join("flash")).unwrap_err().failure();
    assert_eq!(said.title, "We can't use that zip");
    assert_eq!(said.body, "It holds folders, and a ROM zip holds only files.");
    assert!(!said.can_retry);
}
