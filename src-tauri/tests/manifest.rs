//! The kit's manifest: what `rom/make_kit.py` in y2-rekordbox-player writes.
use serde_json::{Value, json};
use y2_updater::error::Error;
use y2_updater::manifest::parse;

const A: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const B: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";

fn kit() -> Value {
    json!({
        "schema": 1,
        "kit_version": "1.0.0",
        "source": {"repo": "teknal-studio/y2-rekordbox-player", "tag": "v1.0.0"},
        "stock": {"url": "https://example.com/rom_y2.zip", "sha256": A, "size": 1234},
        "scatter": "scatter.txt",
        "files": [
            {"name": "scatter.txt", "size": 10, "sha256": A},
            {"name": "preloader.bin", "size": 9, "sha256": B},
            {"name": "system.img", "size": 100000, "sha256": A, "stock_sha256": B,
             "patch": {"name": "system.img.patch", "size": 50, "sha256": B}}
        ],
        "bootanimation": {"file": "system.img", "size": 300,
                          "ranges": [[4096, 100], [8192, 200]]}
    })
}

fn with(change: impl FnOnce(&mut Value)) -> Result<y2_updater::manifest::Manifest, Error> {
    let mut v = kit();
    change(&mut v);
    parse(&v.to_string())
}

fn bad(change: impl FnOnce(&mut Value)) {
    match with(change) {
        Err(Error::BadManifest(_)) => {}
        other => panic!("expected BadManifest, got {other:?}"),
    }
}

#[test]
fn parses_a_kit() {
    let m = with(|_| {}).unwrap();
    assert_eq!(m.schema, 1);
    assert_eq!(m.kit_version, "1.0.0");
    assert_eq!(m.source.tag, "v1.0.0");
    assert_eq!(m.stock.size, 1234);
    assert_eq!(m.scatter, "scatter.txt");
    assert_eq!(m.files.len(), 3);
    assert!(m.files[1].patch.is_none());
    let sys = &m.files[2];
    assert_eq!(sys.stock_sha256.as_deref(), Some(B));
    assert_eq!(sys.patch.as_ref().unwrap().name, "system.img.patch");
    assert_eq!(m.bootanimation.ranges, vec![(4096, 100), (8192, 200)]);
}

#[test]
fn newer_schema_is_newer_kit() {
    // even when the rest no longer has a shape this app knows
    let r = parse(&json!({"schema": 2, "anything": true}).to_string());
    assert!(matches!(r, Err(Error::NewerKit(2))), "{r:?}");
}

#[test]
fn not_json_is_a_bad_manifest() {
    assert!(matches!(parse("<html>"), Err(Error::BadManifest(_))));
    assert!(matches!(parse("{}"), Err(Error::BadManifest(_))));
}

#[test]
fn refuses_names_that_are_paths() {
    for name in ["../a", "a/b", "/a", "a\\b", "", ".", ".."] {
        bad(|v| v["files"][1]["name"] = json!(name));
        bad(|v| v["files"][2]["patch"]["name"] = json!(name));
        bad(|v| v["scatter"] = json!(name));
        bad(|v| v["bootanimation"]["file"] = json!(name));
    }
}

#[test]
fn refuses_bad_hashes() {
    for h in ["", "abc", &A.to_uppercase(), &format!("{}g", &A[1..])] {
        bad(|v| v["files"][0]["sha256"] = json!(h));
        bad(|v| v["files"][2]["stock_sha256"] = json!(h));
        bad(|v| v["files"][2]["patch"]["sha256"] = json!(h));
        bad(|v| v["stock"]["sha256"] = json!(h));
    }
}

#[test]
fn patch_needs_stock_hash() {
    bad(|v| {
        v["files"][2].as_object_mut().unwrap().remove("stock_sha256");
    });
}

#[test]
fn the_same_file_twice_is_refused() {
    bad(|v| v["files"][1]["name"] = json!("scatter.txt"));
}

#[test]
fn scatter_and_animation_file_must_be_listed() {
    bad(|v| v["scatter"] = json!("other.txt"));
    bad(|v| v["bootanimation"]["file"] = json!("other.img"));
}

#[test]
fn animation_ranges_must_fit() {
    // lengths that don't add up to the size
    bad(|v| v["bootanimation"]["size"] = json!(301));
    // past the end of the file
    bad(|v| v["bootanimation"]["ranges"] = json!([[99900, 100], [99950, 200]]));
    bad(|v| v["bootanimation"]["ranges"] = json!([[u64::MAX, 100], [8192, 200]]));
    // overlapping
    bad(|v| v["bootanimation"]["ranges"] = json!([[4096, 100], [4100, 200]]));
    // an empty range
    bad(|v| v["bootanimation"]["ranges"] = json!([[4096, 0], [8192, 300]]));
    bad(|v| {
        v["bootanimation"]["ranges"] = json!([]);
        v["bootanimation"]["size"] = json!(0);
    });
}

#[test]
fn stock_url_must_be_https() {
    bad(|v| v["stock"]["url"] = json!("http://example.com/rom_y2.zip"));
    bad(|v| v["stock"]["url"] = json!("file:///etc/passwd"));
}
