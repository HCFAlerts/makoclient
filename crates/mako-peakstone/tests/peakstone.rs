#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::cell::RefCell;
use std::io::{Cursor, Write};

use mako_peakstone::catalog::{FileRef, Project, Snapshot, Version};
use mako_peakstone::link::parse_install_link;
use mako_peakstone::package::{PackageError, TrustedKey, verify_package};
use mako_peakstone::store::{install, installed, package_path};
use mako_peakstone::sync::{Fetch, Reply, Synced, sync};
use sha2::{Digest, Sha256};

struct Signer {
    pk: minisign::PublicKey,
    sk: minisign::SecretKey,
}

impl Signer {
    fn new() -> Self {
        let pair = minisign::KeyPair::generate_unencrypted_keypair().unwrap();
        Self {
            pk: pair.pk,
            sk: pair.sk,
        }
    }

    fn key(&self, id: &'static str) -> TrustedKey {
        TrustedKey {
            id,
            public_key: Box::leak(self.pk.to_base64().into_boxed_str()),
        }
    }

    fn sign(&self, data: &[u8]) -> String {
        minisign::sign(Some(&self.pk), &self.sk, Cursor::new(data), None, None)
            .unwrap()
            .into_string()
    }
}

fn zip_of(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let mut w = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (name, data) in entries {
        w.start_file(*name, zip::write::SimpleFileOptions::default())
            .unwrap();
        w.write_all(data).unwrap();
    }
    w.finish().unwrap().into_inner()
}

fn manifest(id: &str, version: &str, permissions: &[&str]) -> Vec<u8> {
    serde_json::to_vec(&serde_json::json!({
        "id": id, "name": "Keystrokes", "version": version, "content_type": "mako_mod", "mako_api": 1,
        "game_versions": ["1.8.9"], "entry": "mod.wasm", "permissions": permissions,
        "author": "Mako", "license": "Proprietary"
    }))
    .unwrap()
}

fn package(manifest: &[u8]) -> Vec<u8> {
    zip_of(&[
        ("manifest.json", manifest),
        ("mod.wasm", b"\0asm\x01\0\0\0"),
        ("icon.png", b"png"),
    ])
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn entry(bytes: &[u8], signature: String) -> (Project, Version) {
    let version = Version {
        version: "1.0.0".to_owned(),
        game_versions: vec!["1.8.9".to_owned()],
        mako_api: 1,
        content_type: "mako_mod".to_owned(),
        file: Some(FileRef {
            url: "https://peakstone.app/api/mako/v1/files/x/keystrokes-1.0.0.mpk".to_owned(),
            sha256: hex(&Sha256::digest(bytes)),
            size: bytes.len() as u64,
        }),
        signature: Some(signature),
        key_id: Some("ps1".to_owned()),
        permissions: vec!["input".to_owned(), "hud".to_owned()],
        released: "2026-11-27".to_owned(),
        changelog: String::new(),
    };
    let project = Project {
        id: "keystrokes".to_owned(),
        content_type: "mako_mod".to_owned(),
        name: "Keystrokes".to_owned(),
        summary: String::new(),
        author: "Mako".to_owned(),
        built_in: false,
        icon: None,
        page: String::new(),
        categories: vec![],
        license: "Proprietary".to_owned(),
        versions: vec![version.clone()],
    };
    (project, version)
}

#[test]
fn a_signed_matching_package_verifies_and_installs() {
    let s = Signer::new();
    let bytes = package(&manifest("keystrokes", "1.0.0", &["hud", "input"]));
    let (project, version) = entry(&bytes, s.sign(&bytes));
    let ok = verify_package(bytes.clone(), &project, &version, &[s.key("ps1")]).unwrap();
    assert_eq!(ok.manifest.id, "keystrokes");

    let root = tempfile::tempdir().unwrap();
    let path = install(root.path(), "1.8.9", &ok).unwrap();
    assert_eq!(
        path,
        package_path(root.path(), "1.8.9", "keystrokes", "1.0.0").unwrap()
    );
    assert_eq!(std::fs::read(&path).unwrap(), bytes);
    assert_eq!(
        installed(root.path(), "1.8.9").unwrap(),
        [("keystrokes".to_owned(), "1.0.0".to_owned())]
    );
    assert!(installed(root.path(), "26.1").unwrap().is_empty());
    assert!(install(root.path(), "26.1", &ok).is_err());
}

#[test]
fn every_mismatch_is_rejected() {
    let s = Signer::new();
    let other = Signer::new();
    let bytes = package(&manifest("keystrokes", "1.0.0", &["hud", "input"]));
    let (project, version) = entry(&bytes, s.sign(&bytes));
    let keys = [s.key("ps1")];
    let check = |b: Vec<u8>, v: &Version| verify_package(b, &project, v, &keys).unwrap_err();

    assert_eq!(
        verify_package(bytes.clone(), &project, &version, &[]).unwrap_err(),
        PackageError::UnknownKey("ps1".to_owned())
    );
    assert_eq!(
        verify_package(bytes.clone(), &project, &version, &[other.key("ps1")]).unwrap_err(),
        PackageError::Signature
    );

    let mut cut = bytes.clone();
    cut.pop();
    assert!(matches!(check(cut, &version), PackageError::Size { .. }));

    let mut flipped = bytes.clone();
    let last = flipped.len() - 1;
    flipped[last] ^= 1;
    assert_eq!(check(flipped, &version), PackageError::Sha256);

    let mut unsigned = version.clone();
    unsigned.signature = Some(other.sign(&bytes));
    assert_eq!(check(bytes.clone(), &unsigned), PackageError::Signature);

    let mut perm = version.clone();
    perm.permissions.push("network".to_owned());
    assert_eq!(
        check(bytes.clone(), &perm),
        PackageError::Permission("network".to_owned())
    );

    let mut api = version.clone();
    api.mako_api = 2;
    assert_eq!(check(bytes.clone(), &api), PackageError::MakoApi(2));

    for (m, field) in [
        (manifest("fps", "1.0.0", &["hud", "input"]), "id"),
        (
            manifest("keystrokes", "1.0.1", &["hud", "input"]),
            "version",
        ),
        (manifest("keystrokes", "1.0.0", &["hud"]), "permissions"),
    ] {
        let b = package(&m);
        let (_, v) = entry(&b, s.sign(&b));
        assert_eq!(check(b, &v), PackageError::Mismatch(field));
    }

    let no_icon = zip_of(&[
        (
            "manifest.json",
            &manifest("keystrokes", "1.0.0", &["hud", "input"]),
        ),
        ("mod.wasm", b"x"),
    ]);
    let (_, v) = entry(&no_icon, s.sign(&no_icon));
    assert_eq!(
        check(no_icon, &v),
        PackageError::Missing("icon.png".to_owned())
    );

    let escape = zip_of(&[
        ("../evil", b"x"),
        (
            "manifest.json",
            &manifest("keystrokes", "1.0.0", &["hud", "input"]),
        ),
        ("icon.png", b"x"),
        ("mod.wasm", b"x"),
    ]);
    let (_, v) = entry(&escape, s.sign(&escape));
    assert!(matches!(check(escape, &v), PackageError::Limits(_)));

    let junk = b"not a zip".to_vec();
    let (_, v) = entry(&junk, s.sign(&junk));
    assert_eq!(check(junk, &v), PackageError::Zip);
}

fn snapshot_json(cursor: &str, projects: serde_json::Value) -> Vec<u8> {
    serde_json::to_vec(&serde_json::json!({"schema": 1, "generated": "2026-11-27T10:00:00Z", "cursor": cursor, "projects": projects, "future": true})).unwrap()
}

#[test]
fn bad_entries_are_dropped_and_unknown_fields_ignored() {
    let file = serde_json::json!({"url": "https://peakstone.app/f.mpk", "sha256": "a".repeat(64), "size": 10});
    let v = |file: serde_json::Value| serde_json::json!({"version": "1.0.0", "game_versions": ["1.8.9"], "mako_api": 1, "content_type": "mako_mod", "file": file, "signature": "s", "key_id": "ps1", "permissions": ["hud"], "released": "2026-11-27", "new_field": 1});
    let p = |id: &str, built_in: bool, versions: serde_json::Value| serde_json::json!({"id": id, "content_type": "mako_mod", "name": id, "built_in": built_in, "versions": versions});
    let body = snapshot_json(
        "c_000042",
        serde_json::json!([
            p("keystrokes", false, serde_json::json!([v(file.clone())])),
            p("Bad_Id", false, serde_json::json!([v(file.clone())])),
            p(
                "plain-http",
                false,
                serde_json::json!([v(
                    serde_json::json!({"url": "http://x/f.mpk", "sha256": "a".repeat(64), "size": 10})
                )])
            ),
            p("fps", true, serde_json::json!([v(serde_json::Value::Null)])),
            p("keystrokes", false, serde_json::json!([])),
        ]),
    );
    let s = Snapshot::parse(&body).unwrap();
    assert_eq!(s.cursor_seq(), 42);
    let ids: Vec<&str> = s.projects.iter().map(|p| p.id.as_str()).collect();
    assert_eq!(ids, ["keystrokes", "plain-http", "fps"]);
    assert_eq!(s.project("keystrokes").unwrap().versions.len(), 1);
    assert!(s.project("plain-http").unwrap().versions.is_empty());
    assert!(s.version("fps", "1.0.0").is_some());

    assert!(
        Snapshot::parse(
            &serde_json::to_vec(
                &serde_json::json!({"schema": 2, "generated": "", "cursor": "c_1", "projects": []})
            )
            .unwrap()
        )
        .is_err()
    );
    assert!(Snapshot::parse(b"{").is_err());
    assert!(Snapshot::parse(&snapshot_json("42", serde_json::json!([]))).is_err());
}

struct Fake {
    replies: RefCell<Vec<Result<Reply, String>>>,
    seen: RefCell<Vec<Option<String>>>,
}

impl Fake {
    fn new(replies: Vec<Result<Reply, String>>) -> Self {
        Self {
            replies: RefCell::new(replies),
            seen: RefCell::new(vec![]),
        }
    }
}

impl Fetch for Fake {
    fn get(&self, url: &str, if_none_match: Option<&str>) -> Result<Reply, String> {
        assert_eq!(url, "https://peakstone.app/api/mako/v1/snapshot.json");
        self.seen
            .borrow_mut()
            .push(if_none_match.map(str::to_owned));
        self.replies.borrow_mut().remove(0)
    }
}

fn ok(cursor: &str, etag: &str) -> Result<Reply, String> {
    Ok(Reply {
        status: 200,
        etag: Some(etag.to_owned()),
        body: snapshot_json(cursor, serde_json::json!([])),
    })
}

#[test]
fn sync_keeps_the_last_good_catalog() {
    let cache = tempfile::tempdir().unwrap();
    let dir = cache.path();

    assert!(sync(&Fake::new(vec![Err("offline".to_owned())]), dir).is_err());

    let (s, how) = sync(&Fake::new(vec![ok("c_000005", "\"a\"")]), dir).unwrap();
    assert_eq!((s.cursor.as_str(), how), ("c_000005", Synced::Fresh));

    let fake = Fake::new(vec![Ok(Reply {
        status: 304,
        etag: None,
        body: vec![],
    })]);
    let (s, how) = sync(&fake, dir).unwrap();
    assert_eq!((s.cursor.as_str(), how), ("c_000005", Synced::Unchanged));
    assert_eq!(fake.seen.borrow()[0].as_deref(), Some("\"a\""));

    for reply in [
        Err("timeout".to_owned()),
        Ok(Reply {
            status: 503,
            etag: None,
            body: vec![],
        }),
        Ok(Reply {
            status: 200,
            etag: None,
            body: b"{".to_vec(),
        }),
        ok("c_000004", "\"old\""),
    ] {
        let (s, how) = sync(&Fake::new(vec![reply]), dir).unwrap();
        assert_eq!(s.cursor, "c_000005");
        assert!(matches!(how, Synced::Offline(_)), "{how:?}");
    }

    let (s, how) = sync(&Fake::new(vec![ok("c_000009", "\"b\"")]), dir).unwrap();
    assert_eq!((s.cursor.as_str(), how), ("c_000009", Synced::Fresh));
}

#[test]
fn install_links() {
    assert_eq!(
        parse_install_link("mako://install/keystrokes@1.0.0"),
        Some(("keystrokes".to_owned(), "1.0.0".to_owned()))
    );
    assert!(parse_install_link("mako://install/keystrokes@1.0.0/").is_some());
    for bad in [
        "mako://install/keystrokes",
        "mako://install/Key@1.0.0",
        "mako://install/a@../1",
        "https://install/keystrokes@1.0.0",
        "mako://install/keystrokes@1.0.0/extra",
    ] {
        assert_eq!(parse_install_link(bad), None, "{bad}");
    }
}
