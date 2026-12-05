//! The user's own boot logo: `logo.bin` and the boot animation.
//!
//! A port of `tools/make_splash.py` in y2-rekordbox-player. The output has
//! to look the same as that tool's, not match it byte for byte:
//!
//! - `logo.bin`: the still the bootloader and kernel show first. The stock
//!   file with its boot image replaced; the charging screens stay.
//! - the boot animation: the logo turning once about its vertical axis, as
//!   a stored zip of JPEG frames, exactly the size of the slot the release
//!   build left for it inside the system image.
//!
//! The still and the animation's first frame are the same picture, so the
//! hand-off between them doesn't jump.

use std::fs::{self, OpenOptions};
use std::io::{self, Cursor, Read, Seek, SeekFrom, Write};
use std::path::Path;

use flate2::Compression;
use flate2::read::ZlibDecoder;
use flate2::write::ZlibEncoder;
use image::codecs::jpeg::JpegEncoder;
use image::imageops::{self, FilterType};
use image::{ImageFormat, ImageReader, RgbImage, RgbaImage};

use crate::error::Error;
use crate::manifest::Manifest;

/// The Y2's screen.
pub const W: u32 = 480;
pub const H: u32 = 360;
/// One turn: 40 frames at 20 a second.
pub const FRAMES: u32 = 40;
pub const FPS: u32 = 20;

/// The logo's width on screen, and the most height it may take.
const LOGO_W: u32 = 240;
const LOGO_H_MAX: u32 = 300;
/// Viewing distance in logo widths; smaller means stronger perspective.
const DEPTH: f64 = 2.5;
/// Frames are drawn at this many times the size, then shrunk, for clean edges.
const SS: u32 = 2;
/// A bigger picture than this is shrunk before anything else.
const LONG_SIDE_MAX: u32 = 2048;
/// A logo smaller than this, after trimming, is a mistake.
const SIDE_MIN: u32 = 16;
const QUALITY_START: u8 = 85;
const QUALITY_FLOOR: u8 = 40;
const PAD_NAME: &str = "padding.bin";
const LOGO_MAGIC: u32 = 0x5888_1688;
const LOGO_HEADER: usize = 512;
/// No image in a logo.bin is near this big.
const RAW_IMAGE_MAX: u64 = 16 << 20;

fn bad_logo(why: impl Into<String>) -> Error {
    Error::BadLogo(why.into())
}

fn bad_stock(why: &str) -> Error {
    Error::Io(io::Error::new(io::ErrorKind::InvalidData, format!("logo.bin: {why}")))
}

/// Read a logo and trim it to its visible pixels.
///
/// PNG, JPEG and WebP, judged by content, not by the file's name. A picture
/// with no transparency is used whole.
pub fn load_logo(path: &Path) -> Result<RgbaImage, Error> {
    let reader = ImageReader::open(path)?.with_guessed_format()?;
    match reader.format() {
        Some(ImageFormat::Png | ImageFormat::Jpeg | ImageFormat::WebP) => {}
        _ => return Err(bad_logo("it isn't a PNG, JPEG or WebP image")),
    }
    let mut img = reader.decode().map_err(|_| bad_logo("it is damaged or can't be read"))?;
    if img.width().max(img.height()) > LONG_SIDE_MAX {
        img = img.resize(LONG_SIDE_MAX, LONG_SIDE_MAX, FilterType::Triangle);
    }
    let img = img.to_rgba8();

    let (mut x0, mut y0, mut x1, mut y1) = (u32::MAX, u32::MAX, 0, 0);
    for (x, y, p) in img.enumerate_pixels() {
        if p.0[3] > 0 {
            x0 = x0.min(x);
            y0 = y0.min(y);
            x1 = x1.max(x);
            y1 = y1.max(y);
        }
    }
    if x0 == u32::MAX {
        return Err(bad_logo("it is completely transparent"));
    }
    let (w, h) = (x1 - x0 + 1, y1 - y0 + 1);
    if w < SIDE_MIN || h < SIDE_MIN {
        return Err(bad_logo("it is too small"));
    }
    Ok(imageops::crop_imm(&img, x0, y0, w, h).to_image())
}

/// The logo turning once about its vertical axis, on black.
pub fn render_frames(logo: &RgbaImage) -> Vec<RgbImage> {
    // scale to the logo's width on screen, or to the height limit if that
    // would make it too tall
    let (lw, lh) = (f64::from(logo.width()), f64::from(logo.height()));
    let mut w = LOGO_W * SS;
    let mut h = (lh * f64::from(w) / lw).round() as u32;
    if h > LOGO_H_MAX * SS {
        h = LOGO_H_MAX * SS;
        w = (lw * f64::from(h) / lh).round() as u32;
    }
    let (w, h) = (w.max(1), h.max(1));
    let scaled = imageops::resize(logo, w, h, FilterType::Lanczos3);
    // colour already multiplied by opacity: what the logo adds to black
    let pre: Vec<[f32; 3]> = scaled
        .pixels()
        .map(|p| {
            let a = f32::from(p.0[3]) / 255.0;
            [f32::from(p.0[0]) * a, f32::from(p.0[1]) * a, f32::from(p.0[2]) * a]
        })
        .collect();
    (0..FRAMES)
        .map(|i| spin_frame(&pre, w, h, 360.0 * f64::from(i) / f64::from(FRAMES)))
        .collect()
}

/// One frame: the logo turned `angle` degrees, in perspective.
///
/// Each screen pixel is traced back to the point of the logo it shows. A
/// logo point (x, y), measured from the logo's centre, lands on screen at
/// (x·cos·k, y·k) with k = f / (f + x·sin), f being the viewing distance.
fn spin_frame(logo: &[[f32; 3]], w: u32, h: u32, angle: f64) -> RgbImage {
    let (big_w, big_h) = (W * SS, H * SS);
    let mut frame = RgbImage::new(W, H);
    let (sin, cos) = angle.to_radians().sin_cos();
    if cos.abs() < 0.02 {
        return frame; // edge-on: nothing to draw
    }
    let f = f64::from(w) * DEPTH;
    let (cx, cy) = (f64::from(big_w) / 2.0, f64::from(big_h) / 2.0);
    let (half_w, half_h) = (f64::from(w) / 2.0, f64::from(h) / 2.0);
    let texel = |x: i64, y: i64| -> [f32; 3] {
        if x < 0 || y < 0 || x >= i64::from(w) || y >= i64::from(h) {
            [0.0; 3]
        } else {
            logo[(y as usize) * (w as usize) + x as usize]
        }
    };

    let mut sums = vec![[0f32; 3]; (W * H) as usize];
    for py in 0..big_h {
        let dy = f64::from(py) + 0.5 - cy;
        for px in 0..big_w {
            let dx = f64::from(px) + 0.5 - cx;
            let den = cos * f - dx * sin;
            if den.abs() < 1e-9 {
                continue;
            }
            let x = dx * f / den;
            let depth = f + x * sin;
            if depth <= 0.0 {
                continue;
            }
            let y = dy * depth / f;
            // in the logo's own pixels, measured to pixel centres
            let (u, v) = (x + half_w - 0.5, y + half_h - 0.5);
            if u <= -1.0 || v <= -1.0 || u >= f64::from(w) || v >= f64::from(h) {
                continue;
            }
            let (u0, v0) = (u.floor(), v.floor());
            let (fu, fv) = ((u - u0) as f32, (v - v0) as f32);
            let (u0, v0) = (u0 as i64, v0 as i64);
            let (a, b) = (texel(u0, v0), texel(u0 + 1, v0));
            let (c, d) = (texel(u0, v0 + 1), texel(u0 + 1, v0 + 1));
            let sum = &mut sums[((py / SS) * W + px / SS) as usize];
            for i in 0..3 {
                let top = a[i] + (b[i] - a[i]) * fu;
                let bottom = c[i] + (d[i] - c[i]) * fu;
                sum[i] += top + (bottom - top) * fv;
            }
        }
    }
    let samples = (SS * SS) as f32;
    for (pixel, sum) in frame.pixels_mut().zip(&sums) {
        for (channel, total) in pixel.0.iter_mut().zip(sum) {
            *channel = (total / samples).round().clamp(0.0, 255.0) as u8;
        }
    }
    frame
}

/// The frames as JPEGs.
pub fn encode_frames(frames: &[RgbImage], quality: u8) -> Result<Vec<Vec<u8>>, Error> {
    frames
        .iter()
        .map(|frame| {
            let mut jpeg = Vec::new();
            JpegEncoder::new_with_quality(&mut jpeg, quality)
                .encode_image(frame)
                .map_err(|e| Error::Io(io::Error::other(e)))?;
            Ok(jpeg)
        })
        .collect()
}

/// The boot animation zip, exactly `size` bytes.
///
/// The zip is stored, not compressed, as Android needs. A last entry of
/// padding brings it to the slot's size; the padding is 0xFF because the
/// release build's image tool turns blocks of zeros into holes. If the
/// frames don't fit, the JPEG quality comes down until they do.
pub fn animation_zip(frames: &[RgbImage], size: u64) -> Result<Vec<u8>, Error> {
    let size = usize::try_from(size).map_err(|_| bad_stock("the animation slot is too big"))?;
    let mut quality = QUALITY_START;
    loop {
        let jpegs = encode_frames(frames, quality)?;
        let unpadded = build_zip(&jpegs, 0)?.len();
        if unpadded <= size {
            let zip = build_zip(&jpegs, size - unpadded)?;
            if zip.len() != size {
                return Err(Error::Io(io::Error::other("the animation zip came out the wrong size")));
            }
            return Ok(zip);
        }
        if quality <= QUALITY_FLOOR {
            return Err(bad_logo("it has too much detail to fit; try a simpler image"));
        }
        quality -= 5;
    }
}

fn build_zip(jpegs: &[Vec<u8>], padding: usize) -> Result<Vec<u8>, Error> {
    let zip_err = |e: zip::result::ZipError| Error::Io(io::Error::other(e));
    let stored = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Stored);
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    zip.start_file("desc.txt", stored).map_err(zip_err)?;
    zip.write_all(format!("{W} {H} {FPS}\np 0 0 part0\n").as_bytes())?;
    for (i, jpeg) in jpegs.iter().enumerate() {
        zip.start_file(format!("part0/{i:05}.jpg"), stored).map_err(zip_err)?;
        zip.write_all(jpeg)?;
    }
    // top-level, so the boot animation ignores it
    zip.start_file(PAD_NAME, stored).map_err(zip_err)?;
    zip.write_all(&vec![0xFF; padding])?;
    Ok(zip.finish().map_err(zip_err)?.into_inner())
}

/// RGB565, little-endian, red in the high bits: how logo.bin stores pixels.
pub fn rgb565(img: &RgbImage) -> Vec<u8> {
    let mut out = Vec::with_capacity(img.as_raw().len() / 3 * 2);
    for p in img.pixels() {
        let [r, g, b] = p.0;
        let v = (u16::from(r >> 3) << 11) | (u16::from(g >> 2) << 5) | u16::from(b >> 3);
        out.extend_from_slice(&v.to_le_bytes());
    }
    out
}

fn u32_at(data: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(data.get(at..at.checked_add(4)?)?.try_into().ok()?))
}

/// The raw images inside an MTK logo.bin.
fn read_logo_bin(data: &[u8]) -> Result<Vec<Vec<u8>>, Error> {
    let cut = || bad_stock("the file is cut short");
    if u32_at(data, 0) != Some(LOGO_MAGIC) || data.get(8..12) != Some(b"LOGO") {
        return Err(bad_stock("not an MTK logo.bin"));
    }
    if data.get(40..LOGO_HEADER).is_none_or(|pad| pad.iter().any(|b| *b != 0xFF)) {
        return Err(bad_stock("an unexpected header"));
    }
    let size = u32_at(data, 4).ok_or_else(cut)? as usize;
    let body = data
        .get(LOGO_HEADER..LOGO_HEADER.checked_add(size).ok_or_else(cut)?)
        .ok_or_else(cut)?;
    let count = u32_at(body, 0).ok_or_else(cut)? as usize;
    let total = u32_at(body, 4).ok_or_else(cut)? as usize;
    if count == 0 || count > 1024 {
        return Err(bad_stock("an unexpected number of images"));
    }
    let mut offsets = Vec::with_capacity(count + 1);
    for i in 0..count {
        offsets.push(u32_at(body, 8 + 4 * i).ok_or_else(cut)? as usize);
    }
    offsets.push(total);
    offsets
        .windows(2)
        .map(|pair| {
            let blob = body.get(pair[0]..pair[1]).ok_or_else(cut)?;
            let mut raw = Vec::new();
            ZlibDecoder::new(blob)
                .take(RAW_IMAGE_MAX)
                .read_to_end(&mut raw)
                .map_err(|_| bad_stock("an image that can't be unpacked"))?;
            Ok(raw)
        })
        .collect()
}

/// The stock logo.bin with every copy of its boot image replaced by `still`.
pub fn logo_bin(stock: &[u8], still: &RgbImage) -> Result<Vec<u8>, Error> {
    if still.dimensions() != (W, H) {
        return Err(bad_stock("the still isn't the size of the screen"));
    }
    let images = read_logo_bin(stock)?;
    let boot = images[0].clone();
    if boot.len() != (W * H * 2) as usize {
        return Err(bad_stock("the boot image isn't the size of the screen"));
    }
    let new = rgb565(still);
    let mut blobs = Vec::with_capacity(images.len());
    for raw in &images {
        let mut packer = ZlibEncoder::new(Vec::new(), Compression::best());
        packer.write_all(if *raw == boot { &new } else { raw })?;
        blobs.push(packer.finish()?);
    }

    let table = 8 + 4 * blobs.len();
    let body_len = table + blobs.iter().map(Vec::len).sum::<usize>();
    let as_u32 = |n: usize| u32::try_from(n).map_err(|_| bad_stock("too big"));
    let mut body = Vec::with_capacity(body_len);
    body.extend_from_slice(&as_u32(blobs.len())?.to_le_bytes());
    body.extend_from_slice(&as_u32(body_len)?.to_le_bytes());
    let mut at = table;
    for blob in &blobs {
        body.extend_from_slice(&as_u32(at)?.to_le_bytes());
        at += blob.len();
    }
    for blob in &blobs {
        body.extend_from_slice(blob);
    }

    let mut out = Vec::with_capacity(LOGO_HEADER + body.len());
    out.extend_from_slice(&LOGO_MAGIC.to_le_bytes());
    out.extend_from_slice(&as_u32(body.len())?.to_le_bytes());
    out.extend_from_slice(b"LOGO");
    out.resize(40, 0);
    out.resize(LOGO_HEADER, 0xFF);
    out.extend_from_slice(&body);
    Ok(out)
}

/// Write `data` over the byte ranges of `file`, in the ranges' order.
///
/// The ranges are (offset, length). Nothing is written unless the data is
/// exactly as long as the ranges and every range lies inside the file.
pub fn write_ranges(file: &Path, ranges: &[(u64, u64)], data: &[u8]) -> Result<(), Error> {
    let wrong = |why: &str| Error::Io(io::Error::new(io::ErrorKind::InvalidInput, why.to_string()));
    let file_len = fs::metadata(file)?.len();
    let mut total = 0u64;
    for (offset, len) in ranges {
        let end = offset.checked_add(*len).ok_or_else(|| wrong("a range overflows"))?;
        if end > file_len {
            return Err(wrong("a range lies past the end of the file"));
        }
        total = total.checked_add(*len).ok_or_else(|| wrong("the ranges overflow"))?;
    }
    if total != data.len() as u64 {
        return Err(wrong("the data isn't the length of the ranges"));
    }
    let mut out = OpenOptions::new().write(true).open(file)?;
    let mut rest = data;
    for (offset, len) in ranges {
        let (chunk, tail) = rest.split_at(*len as usize);
        out.seek(SeekFrom::Start(*offset))?;
        out.write_all(chunk)?;
        rest = tail;
    }
    out.flush()?;
    Ok(())
}

/// Put the user's logo into an assembled ROM: rewrite `<rom>/logo.bin` and
/// the animation inside the system image. Nothing is written unless the
/// logo is usable.
pub fn apply(logo: &Path, stock_logo_bin: &Path, rom: &Path, m: &Manifest) -> Result<(), Error> {
    let frames = render_frames(&load_logo(logo)?);
    let still = logo_bin(&fs::read(stock_logo_bin)?, &frames[0])?;
    let animation = animation_zip(&frames, m.bootanimation.size)?;
    write_ranges(&rom.join(&m.bootanimation.file), &m.bootanimation.ranges, &animation)?;
    fs::write(rom.join("logo.bin"), still)?;
    Ok(())
}
