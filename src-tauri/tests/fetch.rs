//! Downloads: resumed after a break, checked by SHA-256, cached by it.
mod common;

use std::fs;
use std::sync::Mutex;

use common::{Server, noise};
use y2_updater::error::Error;
use y2_updater::fetch::{Release, Want, fetch, good_tag, latest_manifest, patch_url, releases, tagged_manifest};
use y2_updater::hash::sha256_bytes;

struct Case {
    server: Server,
    body: Vec<u8>,
    sha: String,
    cache: tempfile::TempDir,
}

fn case() -> Case {
    let server = Server::start();
    let body = noise(300_000, 1);
    server.put("/rom.zip", &body);
    Case { sha: sha256_bytes(&body), server, body, cache: tempfile::tempdir().unwrap() }
}

impl Case {
    async fn get(&self) -> Result<std::path::PathBuf, Error> {
        let url = format!("{}/rom.zip", self.server.url);
        fetch(Want { url: &url, sha256: &self.sha, size: None }, self.cache.path(), &|_, _| {}).await
    }
    fn cached(&self) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(self.cache.path())
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }
}

#[tokio::test]
async fn downloads_and_verifies() {
    let c = case();
    let path = c.get().await.unwrap();
    assert_eq!(fs::read(&path).unwrap(), c.body);
    assert_eq!(c.cached(), vec![c.sha.clone()]);
}

#[tokio::test]
async fn cached_file_is_not_fetched_again() {
    let c = case();
    c.get().await.unwrap();
    c.get().await.unwrap();
    assert_eq!(c.server.requests().len(), 1);
}

#[tokio::test]
async fn resumes_a_partial_download() {
    let c = case();
    c.server.state.lock().unwrap().cut_next_after = Some(100_000);
    let first = c.get().await;
    assert!(matches!(first, Err(Error::Download { .. })), "{first:?}");
    let path = c.get().await.unwrap();
    assert_eq!(fs::read(&path).unwrap(), c.body);
    let requests = c.server.requests();
    assert_eq!(requests.len(), 2);
    assert_eq!(requests[1].1.as_deref(), Some("bytes=100000-"));
}

#[tokio::test]
async fn server_without_range_restarts() {
    let c = case();
    {
        let mut st = c.server.state.lock().unwrap();
        st.cut_next_after = Some(100_000);
        st.honor_range = false;
    }
    assert!(c.get().await.is_err());
    let path = c.get().await.unwrap();
    assert_eq!(fs::read(&path).unwrap(), c.body);
}

#[tokio::test]
async fn wrong_hash_is_deleted_and_retried_once() {
    let c = case();
    c.server.put("/rom.zip", &noise(300_000, 2)); // not what the SHA-256 says
    let r = c.get().await;
    assert!(matches!(r, Err(Error::Checksum { .. })), "{r:?}");
    assert_eq!(c.server.requests().len(), 2);
    assert!(c.cached().is_empty(), "{:?}", c.cached());
}

#[tokio::test]
async fn damaged_cache_file_is_refetched() {
    let c = case();
    let path = c.get().await.unwrap();
    fs::write(&path, b"damaged").unwrap();
    let path = c.get().await.unwrap();
    assert_eq!(fs::read(&path).unwrap(), c.body);
}

#[tokio::test]
async fn a_finished_part_file_needs_no_more_bytes() {
    // the download completed but the app stopped before checking it
    let c = case();
    fs::write(c.cache.path().join(format!("{}.part", c.sha)), &c.body).unwrap();
    let path = c.get().await.unwrap();
    assert_eq!(fs::read(&path).unwrap(), c.body);
}

#[tokio::test]
async fn missing_file_is_a_download_error() {
    let c = case();
    let url = format!("{}/nope", c.server.url);
    let r = fetch(Want { url: &url, sha256: &c.sha, size: None }, c.cache.path(), &|_, _| {}).await;
    assert!(matches!(r, Err(Error::Download { .. })), "{r:?}");
    assert!(c.cached().is_empty());
}

#[tokio::test]
async fn a_download_bigger_than_its_stated_size_is_stopped() {
    // a server that keeps sending must not fill the disk
    let c = case();
    let url = format!("{}/rom.zip", c.server.url);
    let r = fetch(Want { url: &url, sha256: &c.sha, size: Some(1000) }, c.cache.path(), &|_, _| {})
        .await;
    assert!(matches!(r, Err(Error::Checksum { .. })), "{r:?}");
    assert!(c.cached().is_empty(), "{:?}", c.cached());
    assert_eq!(c.server.requests().len(), 1, "no point fetching it again");
}

#[tokio::test]
async fn the_stated_size_is_honoured_when_right() {
    let c = case();
    let url = format!("{}/rom.zip", c.server.url);
    let path = fetch(Want { url: &url, sha256: &c.sha, size: Some(300_000) }, c.cache.path(), &|_, _| {})
        .await
        .unwrap();
    assert_eq!(fs::read(path).unwrap(), c.body);
}

#[tokio::test]
async fn a_huge_manifest_is_refused() {
    let server = Server::start();
    server.put("/releases/latest/download/manifest.json", &vec![b' '; 2 * 1024 * 1024]);
    assert!(matches!(latest_manifest(&server.url).await, Err(Error::Download { .. })));
}

#[tokio::test]
async fn progress_reaches_total() {
    let c = case();
    let seen = Mutex::new(Vec::new());
    let url = format!("{}/rom.zip", c.server.url);
    fetch(Want { url: &url, sha256: &c.sha, size: None }, c.cache.path(), &|done, total| {
        seen.lock().unwrap().push((done, total))
    })
    .await
    .unwrap();
    let seen = seen.into_inner().unwrap();
    assert_eq!(*seen.last().unwrap(), (300_000, 300_000));
    assert!(seen.windows(2).all(|w| w[0].0 <= w[1].0));
}

#[tokio::test]
async fn latest_manifest_comes_from_the_latest_release() {
    let server = Server::start();
    server.put("/releases/latest/download/manifest.json", b"{\"schema\": 1}");
    assert_eq!(latest_manifest(&server.url).await.unwrap(), "{\"schema\": 1}");
    let empty = Server::start();
    assert!(matches!(latest_manifest(&empty.url).await, Err(Error::Download { .. })));
}

#[test]
fn patch_url_names_the_tag() {
    assert_eq!(
        patch_url("https://github.com/o/r", "v1.0.0", "system.img.patch"),
        "https://github.com/o/r/releases/download/v1.0.0/system.img.patch"
    );
}

#[tokio::test]
async fn manifest_of_a_tag_comes_from_that_tag() {
    let server = Server::start();
    server.put("/releases/download/v1.1.1/manifest.json", b"{\"schema\": 1}");
    assert_eq!(tagged_manifest(&server.url, "v1.1.1").await.unwrap(), "{\"schema\": 1}");
    assert_eq!(server.requests()[0].0, "/releases/download/v1.1.1/manifest.json");
}

#[tokio::test]
async fn a_bad_tag_is_refused_without_a_request() {
    let server = Server::start();
    for tag in ["", "../latest", "v1/2", "v1 2", "v1?x=1", &"v".repeat(65)] {
        assert!(matches!(tagged_manifest(&server.url, tag).await, Err(Error::BadManifest(_))), "{tag}");
    }
    assert!(server.requests().is_empty());
}

#[test]
fn a_tag_is_letters_digits_dots_dashes_and_underscores() {
    for tag in ["v1.1.2", "v1.2.0-rc.1", "test_build", "1"] {
        assert!(good_tag(tag), "{tag}");
    }
    for tag in ["", "..", ".", "a/b", "a b", "a%2Fb", "é"] {
        assert!(!good_tag(tag), "{tag}");
    }
}

#[tokio::test]
async fn releases_lists_newest_first_without_drafts() {
    let server = Server::start();
    let body = serde_json::json!([
        {"tag_name": "v2.0.0", "name": "Draft", "published_at": null, "draft": true, "prerelease": false},
        {"tag_name": "v1.2.0-rc.1", "name": "1.2 RC", "published_at": "2026-12-09T10:00:00Z", "draft": false, "prerelease": true},
        {"tag_name": "v1.1.2", "name": null, "published_at": "2026-12-08T10:00:00Z", "draft": false, "prerelease": false},
        {"tag_name": "../evil", "name": "Evil", "published_at": "2026-12-07T10:00:00Z", "draft": false, "prerelease": false},
        {"tag_name": "v1.1.1", "name": "First", "published_at": "2026-12-06T10:00:00Z", "draft": false, "prerelease": false}
    ]);
    server.put("/repos/o/r/releases?per_page=30", body.to_string().as_bytes());
    let got = releases(&format!("{}/repos/o/r/releases", server.url)).await.unwrap();
    let release = |tag: &str, name: &str, day: &str, prerelease: bool, latest: bool| Release {
        tag: tag.into(),
        name: name.into(),
        published: format!("2026-12-{day}T10:00:00Z"),
        prerelease,
        latest,
    };
    assert_eq!(
        got,
        vec![
            release("v1.2.0-rc.1", "1.2 RC", "09", true, false),
            // no name of its own: its tag
            release("v1.1.2", "v1.1.2", "08", false, true),
            release("v1.1.1", "First", "06", false, false),
        ]
    );
}

#[tokio::test]
async fn releases_that_cannot_be_fetched_are_a_download_failure() {
    let server = Server::start();
    let api = format!("{}/repos/o/r/releases", server.url);
    assert!(matches!(releases(&api).await, Err(Error::Download { .. })));
    server.put("/repos/o/r/releases?per_page=30", b"not json");
    assert!(matches!(releases(&api).await, Err(Error::Download { .. })));
}
