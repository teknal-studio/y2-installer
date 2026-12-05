//! The user's own boot logo: logo.bin and the boot animation.
//! Every image here is made in the test; nothing comes from a real device.
mod common;

use std::fs;
use std::io::{Cursor, Read, Write};
use std::path::{Path, PathBuf};

use common::noise;
use flate2::Compression;
use flate2::read::ZlibDecoder;
use flate2::write::ZlibEncoder;
use image::{Rgb, RgbImage, Rgba, RgbaImage};
use serde_json::json;
use y2_updater::error::Error;
use y2_updater::hash::sha256_bytes;
use y2_updater::manifest;
use y2_updater::splash::{
    FRAMES, H, W, animation_zip, apply, encode_frames, load_logo, logo_bin, render_frames, rgb565,
    write_ranges,
};

const SLOT: u64 = 658280;

// ---- helpers ---------------------------------------------------------------

fn solid(w: u32, h: u32, c: [u8; 4]) -> RgbaImage {
    RgbaImage::from_pixel(w, h, Rgba(c))
}

/// Left half red, right half blue.
fn two_tone() -> RgbaImage {
    RgbaImage::from_fn(200, 100, |x, _| {
        if x < 100 { Rgba([255, 0, 0, 255]) } else { Rgba([0, 0, 255, 255]) }
    })
}

fn is(p: &Rgb<u8>, what: &str) -> bool {
    let [r, g, b] = p.0;
    match what {
        "red" => r > 200 && g < 50 && b < 50,
        "blue" => r < 50 && g < 50 && b > 200,
        "white" => r > 200 && g > 200 && b > 200,
        "black" => r < 8 && g < 8 && b < 8,
        _ => unreachable!(),
    }
}

fn zlib(data: &[u8]) -> Vec<u8> {
    let mut e = ZlibEncoder::new(Vec::new(), Compression::default());
    e.write_all(data).unwrap();
    e.finish().unwrap()
}

/// An MTK logo.bin holding these raw images.
fn make_logo_bin(images: &[Vec<u8>]) -> Vec<u8> {
    let blobs: Vec<Vec<u8>> = images.iter().map(|i| zlib(i)).collect();
    let n = blobs.len() as u32;
    let mut offs = Vec::new();
    let mut pos = 8 + 4 * n;
    for b in &blobs {
        offs.push(pos);
        pos += b.len() as u32;
    }
    let mut body = Vec::new();
    body.extend(n.to_le_bytes());
    body.extend(pos.to_le_bytes());
    for o in offs {
        body.extend(o.to_le_bytes());
    }
    for b in &blobs {
        body.extend(b);
    }
    let mut out = Vec::new();
    out.extend(0x5888_1688u32.to_le_bytes());
    out.extend((body.len() as u32).to_le_bytes());
    out.extend(b"LOGO");
    out.resize(40, 0);
    out.resize(512, 0xFF);
    out.extend(body);
    out
}

fn read_logo_bin(data: &[u8]) -> Vec<Vec<u8>> {
    let size = u32::from_le_bytes(data[4..8].try_into().unwrap()) as usize;
    let body = &data[512..512 + size];
    let n = u32::from_le_bytes(body[0..4].try_into().unwrap()) as usize;
    let total = u32::from_le_bytes(body[4..8].try_into().unwrap()) as usize;
    let mut offs: Vec<usize> = (0..n)
        .map(|i| u32::from_le_bytes(body[8 + 4 * i..12 + 4 * i].try_into().unwrap()) as usize)
        .collect();
    offs.push(total);
    (0..n)
        .map(|i| {
            let mut raw = Vec::new();
            ZlibDecoder::new(&body[offs[i]..offs[i + 1]]).read_to_end(&mut raw).unwrap();
            raw
        })
        .collect()
}

/// A stock-like logo.bin: the boot image twice, a charging screen between.
fn stock_logo_bin() -> (Vec<u8>, Vec<u8>, Vec<u8>) {
    let boot = vec![0x11u8; (W * H * 2) as usize];
    let charging = vec![0x22u8; 64];
    (make_logo_bin(&[boot.clone(), charging.clone(), boot.clone()]), boot, charging)
}

fn save(dir: &Path, name: &str, img: &RgbaImage) -> PathBuf {
    let p = dir.join(name);
    img.save(&p).unwrap();
    p
}

fn refused(r: Result<RgbaImage, Error>) {
    assert!(matches!(r, Err(Error::BadLogo(_))), "{:?}", r.map(|i| i.dimensions()));
}

// ---- logo.bin ----------------------------------------------------------------

#[test]
fn rgb565_packs_red_high() {
    let img = RgbImage::from_fn(3, 1, |x, _| match x {
        0 => Rgb([255, 0, 0]),
        1 => Rgb([0, 255, 0]),
        _ => Rgb([0, 0, 255]),
    });
    // little-endian 0xF800, 0x07E0, 0x001F
    assert_eq!(rgb565(&img), [0x00, 0xF8, 0xE0, 0x07, 0x1F, 0x00]);
}

#[test]
fn logo_bin_replaces_every_copy_of_the_boot_image_and_nothing_else() {
    let (stock, _boot, charging) = stock_logo_bin();
    let still = RgbImage::from_pixel(W, H, Rgb([255, 0, 0]));
    let out = logo_bin(&stock, &still).unwrap();
    let images = read_logo_bin(&out);
    assert_eq!(images.len(), 3);
    assert_eq!(images[0], rgb565(&still));
    assert_eq!(images[2], rgb565(&still));
    assert_eq!(images[1], charging);
    // the header the bootloader expects
    assert_eq!(&out[0..4], &0x5888_1688u32.to_le_bytes());
    assert_eq!(u32::from_le_bytes(out[4..8].try_into().unwrap()) as usize, out.len() - 512);
    assert_eq!(&out[8..12], b"LOGO");
    assert!(out[12..40].iter().all(|b| *b == 0));
    assert!(out[40..512].iter().all(|b| *b == 0xFF));
}

#[test]
fn logo_bin_refuses_files_that_are_not_a_logo_bin() {
    let still = RgbImage::new(W, H);
    let (stock, _, _) = stock_logo_bin();
    assert!(logo_bin(b"", &still).is_err());
    assert!(logo_bin(&vec![0u8; 4096], &still).is_err());
    assert!(logo_bin(&stock[..600], &still).is_err(), "cut short");
    let mut wrong_magic = stock.clone();
    wrong_magic[0] ^= 1;
    assert!(logo_bin(&wrong_magic, &still).is_err());
    // a boot image that isn't this screen's size
    let other = make_logo_bin(&[vec![0u8; 100]]);
    assert!(logo_bin(&other, &still).is_err());
    // a still that isn't the screen's size
    assert!(logo_bin(&stock, &RgbImage::new(10, 10)).is_err());
}

// ---- the animation's frames --------------------------------------------------

#[test]
fn frames_are_40_at_480x360() {
    let frames = render_frames(&solid(100, 100, [255, 0, 0, 255]));
    assert_eq!(frames.len(), 40);
    assert_eq!(FRAMES, 40);
    assert!(frames.iter().all(|f| f.dimensions() == (480, 360)));
}

#[test]
fn first_frame_shows_the_logo_centred_and_240_wide() {
    let frames = render_frames(&solid(100, 100, [255, 0, 0, 255]));
    let f = &frames[0];
    assert!(is(f.get_pixel(240, 180), "red"));
    assert!(is(f.get_pixel(0, 0), "black"));
    // 240 px wide and tall: 120 either side of the centre
    assert!(is(f.get_pixel(240 - 115, 180), "red"));
    assert!(is(f.get_pixel(240 + 115, 180), "red"));
    assert!(is(f.get_pixel(240 - 125, 180), "black"));
    assert!(is(f.get_pixel(240 + 125, 180), "black"));
    assert!(is(f.get_pixel(240, 180 - 115), "red"));
    assert!(is(f.get_pixel(240, 180 - 125), "black"));
}

#[test]
fn edge_on_frames_are_blank() {
    let frames = render_frames(&solid(100, 100, [255, 0, 0, 255]));
    for i in [10, 30] {
        assert!(frames[i].pixels().all(|p| is(p, "black")), "frame {i}");
    }
}

#[test]
fn the_logo_narrows_as_it_turns() {
    let frames = render_frames(&solid(100, 100, [255, 0, 0, 255]));
    let width = |f: &RgbImage| (0..W).filter(|x| is(f.get_pixel(*x, 180), "red")).count();
    assert!(width(&frames[0]) > width(&frames[5]));
    assert!(width(&frames[5]) > width(&frames[9]));
    assert!(width(&frames[9]) > 0);
}

#[test]
fn halfway_round_the_logo_is_seen_from_behind() {
    let frames = render_frames(&two_tone());
    assert!(is(frames[0].get_pixel(200, 180), "red"));
    assert!(is(frames[0].get_pixel(280, 180), "blue"));
    assert!(is(frames[20].get_pixel(200, 180), "blue"));
    assert!(is(frames[20].get_pixel(280, 180), "red"));
    // and it is exactly the mirror image
    let flipped = image::imageops::flip_horizontal(&frames[0]);
    let worst = flipped
        .pixels()
        .zip(frames[20].pixels())
        .flat_map(|(a, b)| (0..3).map(move |i| a.0[i].abs_diff(b.0[i])))
        .max()
        .unwrap();
    assert!(worst <= 2, "differs by {worst}");
}

#[test]
fn transparent_parts_show_the_black_background() {
    let mut logo = solid(100, 100, [255, 255, 255, 255]);
    for y in 40..60 {
        for x in 40..60 {
            logo.put_pixel(x, y, Rgba([255, 255, 255, 0]));
        }
    }
    let f = &render_frames(&logo)[0];
    assert!(is(f.get_pixel(240, 180), "black"));
    assert!(is(f.get_pixel(240 - 100, 180), "white"));
}

#[test]
fn tall_logo_fits_inside_the_screen() {
    let f = &render_frames(&solid(50, 400, [255, 255, 255, 255]))[0];
    assert!(is(f.get_pixel(240, 180), "white"));
    // at most 300 px tall: rows 30 to 330
    assert!(is(f.get_pixel(240, 40), "white"));
    assert!((0..W).all(|x| is(f.get_pixel(x, 25), "black")));
    assert!((0..W).all(|x| is(f.get_pixel(x, 335), "black")));
}

// ---- the animation zip ---------------------------------------------------------

fn unzip(data: &[u8]) -> Vec<(String, Vec<u8>, bool)> {
    let mut zip = zip::ZipArchive::new(Cursor::new(data)).unwrap();
    (0..zip.len())
        .map(|i| {
            let mut f = zip.by_index(i).unwrap();
            let mut body = Vec::new();
            f.read_to_end(&mut body).unwrap();
            (f.name().to_string(), body, f.compression() == zip::CompressionMethod::Stored)
        })
        .collect()
}

#[test]
fn zip_is_exactly_the_slot_size_and_stored() {
    let frames = render_frames(&two_tone());
    let data = animation_zip(&frames, SLOT).unwrap();
    assert_eq!(data.len() as u64, SLOT);
    let entries = unzip(&data);
    assert!(entries.iter().all(|e| e.2), "every entry is stored, not compressed");
    let names: Vec<&str> = entries.iter().map(|e| e.0.as_str()).collect();
    let mut want = vec!["desc.txt".to_string()];
    want.extend((0..40).map(|i| format!("part0/{i:05}.jpg")));
    want.push("padding.bin".to_string());
    assert_eq!(names, want);
    assert_eq!(entries[0].1, b"480 360 20\np 0 0 part0\n");
    for e in &entries[1..41] {
        let img = image::load_from_memory_with_format(&e.1, image::ImageFormat::Jpeg).unwrap();
        assert_eq!((img.width(), img.height()), (480, 360));
    }
    let padding = &entries[41].1;
    assert!(!padding.is_empty());
    assert!(padding.iter().all(|b| *b == 0xFF), "zeros would become holes in the image");
}

fn noisy_logo() -> RgbaImage {
    let n = noise(480 * 300 * 3, 3);
    RgbaImage::from_fn(480, 300, |x, y| {
        let i = ((y * 480 + x) * 3) as usize;
        Rgba([n[i], n[i + 1], n[i + 2], 255])
    })
}

#[test]
fn noisy_logo_drops_quality_to_fit() {
    let frames = render_frames(&noisy_logo());
    let at_85: usize = encode_frames(&frames, 85).unwrap().iter().map(Vec::len).sum();
    assert!(at_85 as u64 > SLOT, "the test needs frames that don't fit at quality 85");
    let data = animation_zip(&frames, SLOT).unwrap();
    assert_eq!(data.len() as u64, SLOT);
    assert_eq!(unzip(&data).len(), 42);
}

#[test]
fn a_logo_that_cannot_fit_is_refused() {
    let frames = render_frames(&noisy_logo());
    assert!(matches!(animation_zip(&frames, 20_000), Err(Error::BadLogo(_))));
}

// ---- writing into the image ----------------------------------------------------

#[test]
fn write_ranges_splits_data_across_ranges_and_touches_nothing_else() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("system.img");
    fs::write(&file, vec![0u8; 100]).unwrap();
    // out of order on purpose: the data's order is the ranges' order
    write_ranges(&file, &[(50, 3), (10, 2)], b"abcde").unwrap();
    let got = fs::read(&file).unwrap();
    assert_eq!(got.len(), 100);
    assert_eq!(&got[50..53], b"abc");
    assert_eq!(&got[10..12], b"de");
    let touched = got.iter().filter(|b| **b != 0).count();
    assert_eq!(touched, 5);
}

#[test]
fn write_ranges_refuses_data_of_the_wrong_length_or_past_the_end() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("system.img");
    fs::write(&file, vec![0u8; 100]).unwrap();
    assert!(write_ranges(&file, &[(50, 3), (10, 2)], b"abcd").is_err());
    assert!(write_ranges(&file, &[(50, 3), (10, 2)], b"abcdef").is_err());
    assert!(write_ranges(&file, &[(98, 5)], b"abcde").is_err());
    assert_eq!(fs::read(&file).unwrap(), vec![0u8; 100], "nothing written");
}

// ---- which logos are accepted ----------------------------------------------------

#[test]
fn logo_is_trimmed_to_its_visible_pixels() {
    let dir = tempfile::tempdir().unwrap();
    let mut img = solid(200, 200, [0, 0, 0, 0]);
    for y in 50..90 {
        for x in 20..120 {
            img.put_pixel(x, y, Rgba([255, 0, 0, 255]));
        }
    }
    let logo = load_logo(&save(dir.path(), "logo.png", &img)).unwrap();
    assert_eq!(logo.dimensions(), (100, 40));
}

#[test]
fn jpeg_without_alpha_animates() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("logo.jpg");
    RgbImage::from_pixel(300, 200, Rgb([255, 255, 255])).save(&p).unwrap();
    let logo = load_logo(&p).unwrap();
    assert_eq!(logo.dimensions(), (300, 200));
    assert!(is(render_frames(&logo)[0].get_pixel(240, 180), "white"));
}

#[test]
fn a_file_with_the_wrong_extension_is_judged_by_its_contents() {
    let dir = tempfile::tempdir().unwrap();
    let png = save(dir.path(), "logo.png", &solid(64, 64, [255, 0, 0, 255]));
    let renamed = dir.path().join("logo.jpg");
    fs::rename(png, &renamed).unwrap();
    assert_eq!(load_logo(&renamed).unwrap().dimensions(), (64, 64));
}

#[test]
fn huge_photo_is_scaled_down_and_animates() {
    let dir = tempfile::tempdir().unwrap();
    let p = save(dir.path(), "photo.png", &solid(6000, 1500, [255, 255, 255, 255]));
    let logo = load_logo(&p).unwrap();
    assert_eq!(logo.dimensions(), (2048, 512));
    assert_eq!(render_frames(&logo).len(), 40);
}

#[test]
fn transparent_png_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    refused(load_logo(&save(dir.path(), "clear.png", &solid(100, 100, [255, 255, 255, 0]))));
}

#[test]
fn tiny_images_are_refused() {
    let dir = tempfile::tempdir().unwrap();
    refused(load_logo(&save(dir.path(), "dot.png", &solid(1, 1, [255, 0, 0, 255]))));
    refused(load_logo(&save(dir.path(), "sliver.png", &solid(300, 8, [255, 0, 0, 255]))));
}

#[test]
fn files_that_are_not_images_are_refused() {
    let dir = tempfile::tempdir().unwrap();
    let text = dir.path().join("notes.png");
    fs::write(&text, b"this is not an image").unwrap();
    refused(load_logo(&text));
    let empty = dir.path().join("empty.png");
    fs::write(&empty, b"").unwrap();
    refused(load_logo(&empty));
    // a real image, but not a kind we take
    let gif = dir.path().join("logo.gif");
    fs::write(&gif, b"GIF89a\x01\x00\x01\x00\x00\x00\x00;").unwrap();
    refused(load_logo(&gif));
    // a PNG cut short
    let png = save(dir.path(), "whole.png", &solid(64, 64, [255, 0, 0, 255]));
    let bytes = fs::read(png).unwrap();
    let cut = dir.path().join("cut.png");
    fs::write(&cut, &bytes[..bytes.len() / 2]).unwrap();
    refused(load_logo(&cut));
}

/// Not a test: writes the frames for a logo so they can be looked at beside
/// `tools/make_splash.py`'s. Run with
/// `Y2_PREVIEW_LOGO=logo.png Y2_PREVIEW_DIR=out cargo test --test splash -- --ignored preview`.
#[test]
#[ignore]
fn preview() {
    let logo = std::env::var("Y2_PREVIEW_LOGO").expect("set Y2_PREVIEW_LOGO");
    let out = PathBuf::from(std::env::var("Y2_PREVIEW_DIR").expect("set Y2_PREVIEW_DIR"));
    fs::create_dir_all(&out).unwrap();
    let frames = render_frames(&load_logo(Path::new(&logo)).unwrap());
    for (i, frame) in frames.iter().enumerate() {
        frame.save(out.join(format!("{i:05}.png"))).unwrap();
    }
    fs::write(out.join("bootanimation.zip"), animation_zip(&frames, SLOT).unwrap()).unwrap();
}

// ---- the whole step ----------------------------------------------------------------

#[test]
fn apply_rewrites_logo_bin_and_the_animation_inside_the_image() {
    let dir = tempfile::tempdir().unwrap();
    let rom = dir.path().join("rom");
    fs::create_dir(&rom).unwrap();
    let (stock, _, charging) = stock_logo_bin();
    fs::write(rom.join("logo.bin"), &stock).unwrap();
    let image_len = 1 << 20;
    fs::write(rom.join("system.img"), vec![0u8; image_len]).unwrap();
    let ranges = [(700_000u64, 300_000u64), (4096, 358_280)];
    let m = manifest::parse(
        &json!({
            "schema": 1, "kit_version": "1", "source": {"repo": "o/r", "tag": "t"},
            "stock": {"url": "https://e/s.zip", "sha256": sha256_bytes(b""), "size": 0},
            "scatter": "logo.bin",
            "files": [
                {"name": "logo.bin", "size": stock.len(), "sha256": sha256_bytes(&stock)},
                {"name": "system.img", "size": image_len, "sha256": sha256_bytes(b"")}
            ],
            "bootanimation": {"file": "system.img", "size": SLOT, "ranges": ranges}
        })
        .to_string(),
    )
    .unwrap();
    let logo = save(dir.path(), "logo.png", &two_tone());

    apply(&logo, &rom.join("logo.bin"), &rom, &m).unwrap();

    // logo.bin: the boot image is frame 0, the charging screen is untouched
    let images = read_logo_bin(&fs::read(rom.join("logo.bin")).unwrap());
    let frames = render_frames(&load_logo(&logo).unwrap());
    assert_eq!(images[0], rgb565(&frames[0]));
    assert_eq!(images[1], charging);
    // the animation: the ranges, read back in order, are the zip
    let img = fs::read(rom.join("system.img")).unwrap();
    assert_eq!(img.len(), image_len);
    let mut zip = Vec::new();
    for (off, len) in ranges {
        zip.extend_from_slice(&img[off as usize..(off + len) as usize]);
    }
    assert_eq!(unzip(&zip).len(), 42);
    // and nothing outside them changed
    assert!(img[..4096].iter().all(|b| *b == 0));
    assert!(img[4096 + 358_280..700_000].iter().all(|b| *b == 0));
    assert!(img[1_000_000..].iter().all(|b| *b == 0));
}

#[test]
fn apply_with_a_bad_logo_changes_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let rom = dir.path().join("rom");
    fs::create_dir(&rom).unwrap();
    let (stock, _, _) = stock_logo_bin();
    fs::write(rom.join("logo.bin"), &stock).unwrap();
    fs::write(rom.join("system.img"), vec![0u8; 1 << 20]).unwrap();
    let m = manifest::parse(
        &json!({
            "schema": 1, "kit_version": "1", "source": {"repo": "o/r", "tag": "t"},
            "stock": {"url": "https://e/s.zip", "sha256": sha256_bytes(b""), "size": 0},
            "scatter": "logo.bin",
            "files": [
                {"name": "logo.bin", "size": stock.len(), "sha256": sha256_bytes(&stock)},
                {"name": "system.img", "size": 1 << 20, "sha256": sha256_bytes(b"")}
            ],
            "bootanimation": {"file": "system.img", "size": SLOT, "ranges": [[4096, SLOT]]}
        })
        .to_string(),
    )
    .unwrap();
    let bad = dir.path().join("bad.png");
    fs::write(&bad, b"nope").unwrap();
    assert!(matches!(apply(&bad, &rom.join("logo.bin"), &rom, &m), Err(Error::BadLogo(_))));
    assert_eq!(fs::read(rom.join("logo.bin")).unwrap(), stock);
    assert!(fs::read(rom.join("system.img")).unwrap().iter().all(|b| *b == 0));
}
