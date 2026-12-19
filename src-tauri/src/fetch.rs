//! Downloads: resumed after a break, checked by SHA-256, cached by it.
//!
//! A file is kept in the cache folder under its SHA-256. While it downloads
//! it is `<sha256>.part`; it only gets its final name once its SHA-256 is
//! right, so anything with a final name can be trusted after a re-check.

use std::path::{Path, PathBuf};

use futures_util::StreamExt;
use reqwest::StatusCode;
use reqwest::header::{ACCEPT, CONTENT_RANGE, RANGE};
use tokio::fs::{self, OpenOptions};
use tokio::io::AsyncWriteExt;

use crate::error::Error;
use crate::hash::sha256_file;

/// Where the release kit is published.
pub const KIT_BASE: &str = "https://github.com/teknal-studio/y2-rekordbox-player";

pub struct Want<'a> {
    pub url: &'a str,
    pub sha256: &'a str,
    /// The size, when the manifest says: the download is stopped if it goes
    /// past it. Without one the server's word is used and there is no cap,
    /// so give one for anything large.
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
    small_text(&format!("{base}/releases/latest/download/manifest.json"), "the manifest", None).await
}

/// The manifest of one release, by its tag. Never cached.
pub async fn tagged_manifest(base: &str, tag: &str) -> Result<String, Error> {
    if !good_tag(tag) {
        return Err(Error::BadManifest("the release's tag isn't a plain one".into()));
    }
    small_text(&format!("{base}/releases/download/{tag}/manifest.json"), "the manifest", None).await
}

/// A tag that can go into an address as it is: letters, digits, `.`, `-`
/// and `_`, and not a way up out of the folder.
pub fn good_tag(tag: &str) -> bool {
    (1..=64).contains(&tag.len())
        && tag != "."
        && tag != ".."
        && tag.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_'))
}

/// Where the list of releases is asked for.
pub const RELEASES_API: &str =
    "https://api.github.com/repos/teknal-studio/y2-rekordbox-player/releases";

/// A published release of the kit.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct Release {
    pub tag: String,
    /// Its title, or its tag if it has none.
    pub name: String,
    /// When it was published, as the server says it (ISO 8601).
    pub published: String,
    pub prerelease: bool,
    /// The one an ordinary install gets.
    pub latest: bool,
}

/// The releases, newest first, without drafts. One whose tag couldn't be
/// put into an address is left out.
pub async fn releases(api: &str) -> Result<Vec<Release>, Error> {
    #[derive(serde::Deserialize)]
    struct Listed {
        tag_name: String,
        name: Option<String>,
        published_at: Option<String>,
        #[serde(default)]
        draft: bool,
        #[serde(default)]
        prerelease: bool,
    }
    let url = format!("{api}?per_page=30");
    let text = small_text(&url, "the list", Some("application/vnd.github+json")).await?;
    let listed: Vec<Listed> = serde_json::from_str(&text)
        .map_err(|_| Error::Download { url, reason: "the list isn't one we can read".into() })?;
    let mut found: Vec<Release> = listed
        .into_iter()
        .filter(|r| !r.draft && good_tag(&r.tag_name))
        .map(|r| Release {
            name: r.name.filter(|n| !n.trim().is_empty()).unwrap_or_else(|| r.tag_name.clone()),
            tag: r.tag_name,
            published: r.published_at.unwrap_or_default(),
            prerelease: r.prerelease,
            latest: false,
        })
        .collect();
    if let Some(latest) = found.iter_mut().find(|r| !r.prerelease) {
        latest.latest = true;
    }
    Ok(found)
}

/// A small text file, read whole. `what` names it in a failure.
async fn small_text(url: &str, what: &str, accept: Option<&str>) -> Result<String, Error> {
    let fail = |e: reqwest::Error| failed(url, e);
    let mut request = client()?.get(url);
    if let Some(accept) = accept {
        request = request.header(ACCEPT, accept);
    }
    let response = request.send().await.map_err(fail)?;
    let response = response.error_for_status().map_err(fail)?;
    let mut text = Vec::new();
    let mut body = response.bytes_stream();
    while let Some(chunk) = body.next().await {
        text.extend_from_slice(&chunk.map_err(fail)?);
        if text.len() > MANIFEST_MAX {
            return Err(Error::Download { url: url.to_string(), reason: format!("{what} is too big") });
        }
    }
    String::from_utf8(text)
        .map_err(|_| Error::Download { url: url.to_string(), reason: format!("{what} isn't text") })
}

/// A real manifest is a few kilobytes, and a list of releases not much more.
const MANIFEST_MAX: usize = 1024 * 1024;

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
    let mut have = fs::metadata(part).await.map(|m| m.len()).unwrap_or(0);
    if want.size.is_some_and(|size| have > size) {
        fs::remove_file(part).await?;
        have = 0;
    }

    let mut request = client()?.get(want.url);
    if have > 0 {
        request = request.header(RANGE, format!("bytes={have}-"));
    }
    let response = request.send().await.map_err(fail)?;
    let (mut written, mut file) = match response.status() {
        // the rest of the file
        StatusCode::PARTIAL_CONTENT => {
            let from = response
                .headers()
                .get(CONTENT_RANGE)
                .and_then(|v| v.to_str().ok())
                .and_then(|v| v.strip_prefix("bytes "))
                .and_then(|v| v.split('-').next())
                .and_then(|n| n.parse::<u64>().ok());
            if from != Some(have) {
                // not the part we asked for: start again next time
                fs::remove_file(part).await?;
                return Err(Error::Download {
                    url: want.url.to_string(),
                    reason: "the server sent a different part of the file".into(),
                });
            }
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
        written += chunk.len() as u64;
        if want.size.is_some_and(|size| written > size) {
            // more than the file is meant to hold: it can't be the right
            // file, and a server that never stops must not fill the disk
            drop(file);
            fs::remove_file(part).await?;
            return Err(Error::Checksum { name: file_name(want.url) });
        }
        file.write_all(&chunk).await?;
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
