//! Downloads: resumed after a break, checked by SHA-256, cached by it.
//!
//! A file is kept in the cache folder under its SHA-256. While it downloads
//! it is `<sha256>.part`; it only gets its final name once its SHA-256 is
//! right, so anything with a final name can be trusted after a re-check.

use std::path::{Path, PathBuf};

use futures_util::StreamExt;
use reqwest::StatusCode;
use reqwest::header::RANGE;
use tokio::fs::{self, OpenOptions};
use tokio::io::AsyncWriteExt;

use crate::error::Error;
use crate::hash::sha256_file;

/// Where the release kit is published.
pub const KIT_BASE: &str = "https://github.com/teknal-studio/y2-rekordbox-player";

pub struct Want<'a> {
    pub url: &'a str,
    pub sha256: &'a str,
    /// The size, when the manifest says; otherwise the server's word is used.
    pub size: Option<u64>,
}

/// Download `want` into `cache`, or find it already there. Returns its path.
///
/// A broken connection leaves the partial file for the next call to resume.
/// A file with the wrong SHA-256 is deleted and fetched once more before
/// this fails.
pub async fn fetch(
    want: Want<'_>,
    cache: &Path,
    progress: &(dyn Fn(u64, u64) + Sync),
) -> Result<PathBuf, Error> {
    fs::create_dir_all(cache).await?;
    let done = cache.join(want.sha256);
    let part = cache.join(format!("{}.part", want.sha256));

    if fs::try_exists(&done).await? {
        if matches(&done, want.sha256).await? {
            return Ok(done);
        }
        fs::remove_file(&done).await?;
    }
    for _attempt in 0..2 {
        download(&want, &part, progress).await?;
        if matches(&part, want.sha256).await? {
            fs::rename(&part, &done).await?;
            return Ok(done);
        }
        fs::remove_file(&part).await?;
    }
    Err(Error::Checksum { name: file_name(want.url) })
}

/// The latest release's manifest, as text. Never cached.
pub async fn latest_manifest(base: &str) -> Result<String, Error> {
    let url = format!("{base}/releases/latest/download/manifest.json");
    let fail = |e: reqwest::Error| failed(&url, e);
    let response = client()?.get(&url).send().await.map_err(fail)?;
    let response = response.error_for_status().map_err(fail)?;
    response.text().await.map_err(fail)
}

pub fn patch_url(base: &str, tag: &str, name: &str) -> String {
    format!("{base}/releases/download/{tag}/{name}")
}

/// Bring `part` up to the whole file, continuing from what it already holds.
async fn download(
    want: &Want<'_>,
    part: &Path,
    progress: &(dyn Fn(u64, u64) + Sync),
) -> Result<(), Error> {
    let fail = |e: reqwest::Error| failed(want.url, e);
    let have = fs::metadata(part).await.map(|m| m.len()).unwrap_or(0);

    let mut request = client()?.get(want.url);
    if have > 0 {
        request = request.header(RANGE, format!("bytes={have}-"));
    }
    let response = request.send().await.map_err(fail)?;
    let (mut written, mut file) = match response.status() {
        // the rest of the file
        StatusCode::PARTIAL_CONTENT => {
            (have, OpenOptions::new().append(true).open(part).await?)
        }
        // nothing after what we have: it is already whole (or wrong, which
        // the SHA-256 check will find)
        StatusCode::RANGE_NOT_SATISFIABLE if have > 0 => return Ok(()),
        // the whole file, whether or not we asked for a part
        StatusCode::OK => (0, fs::File::create(part).await?),
        status => {
            return Err(Error::Download {
                url: want.url.to_string(),
                reason: format!("the server answered {status}"),
            });
        }
    };
    let total = want
        .size
        .or_else(|| response.content_length().map(|rest| written + rest))
        .unwrap_or(0);

    progress(written, total.max(written));
    let mut body = response.bytes_stream();
    while let Some(chunk) = body.next().await {
        let chunk = match chunk {
            Ok(chunk) => chunk,
            Err(e) => {
                file.flush().await?;
                return Err(fail(e));
            }
        };
        file.write_all(&chunk).await?;
        written += chunk.len() as u64;
        progress(written, total.max(written));
    }
    file.flush().await?;
    Ok(())
}

async fn matches(path: &Path, sha256: &str) -> Result<bool, Error> {
    let path = path.to_path_buf();
    let got = tokio::task::spawn_blocking(move || sha256_file(&path))
        .await
        .map_err(std::io::Error::other)??;
    Ok(got == sha256)
}

fn client() -> Result<reqwest::Client, Error> {
    reqwest::Client::builder()
        .user_agent("y2-updater")
        .connect_timeout(std::time::Duration::from_secs(20))
        .read_timeout(std::time::Duration::from_secs(60))
        .build()
        .map_err(|e| Error::Download { url: String::new(), reason: e.to_string() })
}

fn failed(url: &str, e: reqwest::Error) -> Error {
    Error::Download { url: url.to_string(), reason: e.to_string() }
}

fn file_name(url: &str) -> String {
    url.rsplit('/').next().unwrap_or(url).to_string()
}
