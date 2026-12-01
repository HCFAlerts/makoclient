#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::fs;
use std::io::{Cursor, Write};

use mako_peakstone::mods::{
    Folders, ModsError, Net, Reach, add_local, icon, image_mime, import_drops, installed_packages,
    load, load_saved, remove,
};
use mako_peakstone::sync::{Fetch, Reply};

struct Offline;

impl Fetch for Offline {
    fn get(&self, _: &str, _: Option<&str>) -> Result<Reply, String> {
        Err("offline".to_owned())
    }
}

impl Net for Offline {
    fn download(&self, _: &str, _: u64) -> Result<Vec<u8>, String> {
        Err("offline".to_owned())
    }
}

struct Serve(Vec<u8>);

impl Fetch for Serve {
    fn get(&self, _: &str, _: Option<&str>) -> Result<Reply, String> {
        Ok(Reply {
            status: 200,
            etag: None,
            body: self.0.clone(),
        })
    }
}

const WASM: &[u8] = b"\0asm\x01\0\0\0";
const PNG: &[u8] = b"\x89PNG\r\n\x1a\nrest";

fn mpk(id: &str, version: &str, games: &[&str]) -> Vec<u8> {
    let manifest = serde_json::json!({
        "id": id, "name": "My HUD", "version": version, "content_type": "mako_mod", "mako_api": 1,
        "game_versions": games, "entry": "mod.wasm", "permissions": ["hud"]
    });
    let mut w = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (name, data) in [
        ("manifest.json", manifest.to_string().into_bytes()),
        ("mod.wasm", WASM.to_vec()),
        ("icon.png", PNG.to_vec()),
    ] {
        w.start_file(name, zip::write::SimpleFileOptions::default())
            .unwrap();
        w.write_all(&data).unwrap();
    }
    w.finish().unwrap().into_inner()
}

fn snapshot() -> Vec<u8> {
    let version = |v: &str, released: &str, games: &[&str]| {
        serde_json::json!({
            "version": v, "game_versions": games, "mako_api": 1, "content_type": "mako_mod",
            "file": {"url": "https://example.test/x.mpk", "sha256": "0000000000000000000000000000000000000000000000000000000000000000", "size": 1},
                "signature": "sig", "key_id": "ps1",
            "permissions": ["hud"], "released": released
        })
    };
    serde_json::json!({
        "schema": 1, "generated": "2026-11-28T00:00:00Z", "cursor": "c_000002",
        "projects": [
            {"id": "keystrokes", "content_type": "mako_mod", "name": "Keystrokes", "built_in": true,
             "versions": [version("1.0.0", "2026-11-01", &["1.8.9"])]},
            {"id": "travel-stats", "content_type": "mako_mod", "name": "Travel stats", "author": "Peakstone",
             "versions": [version("1.0.0", "2026-11-01", &["1.8.9"]), version("1.1.0", "2026-11-20", &["1.8.9"]),
                          version("2.0.0", "2026-11-25", &["26.x"])]}
        ]
    })
    .to_string()
    .into_bytes()
}

#[test]
fn the_catalog_hides_built_in_mods_and_offers_the_newest_fitting_version() {
    let tmp = tempfile::tempdir().unwrap();
    let folders = Folders::at(tmp.path());
    let catalog = load(&folders, &Serve(snapshot()), &["https://x.test"], "1.8.9").unwrap();
    assert_eq!(catalog.reach, Reach::Fresh);
    assert_eq!(catalog.catalog.len(), 1);
    assert_eq!(catalog.catalog[0].id, "travel-stats");
    assert_eq!(catalog.catalog[0].version.as_deref(), Some("1.1.0"));

    let later = load(&folders, &Offline, &["https://x.test"], "26.1").unwrap();
    assert_eq!(later.reach, Reach::Offline);
    assert_eq!(later.catalog[0].version.as_deref(), Some("2.0.0"));
    assert_eq!(load_saved(&folders, "26.1").unwrap().catalog, later.catalog);
}

#[test]
fn own_mods_are_listed_removed_and_must_fit_the_game() {
    let tmp = tempfile::tempdir().unwrap();
    let folders = Folders::at(tmp.path());
    assert_eq!(
        add_local(&folders, mpk("my-hud", "0.1.0", &["1.8.9"]), "1.8.9").unwrap(),
        "My HUD"
    );
    assert!(matches!(
        add_local(&folders, mpk("other", "0.1.0", &["26.x"]), "1.8.9").unwrap_err(),
        ModsError::WrongGame { .. }
    ));
    assert!(matches!(
        add_local(&folders, b"nope".to_vec(), "1.8.9").unwrap_err(),
        ModsError::NotAPackage(_)
    ));

    let catalog = load(&folders, &Offline, &["https://x.test"], "1.8.9").unwrap();
    assert_eq!(catalog.reach, Reach::Unavailable);
    assert_eq!(catalog.installed.len(), 1);
    let own = &catalog.installed[0];
    assert!(own.local);
    assert_eq!(own.name, "My HUD");
    assert_eq!(own.permissions, vec!["hud".to_owned()]);
    assert_eq!(
        icon(&folders, &Offline, "my-hud", true, "1.8.9").as_deref(),
        Some(PNG)
    );

    let run = installed_packages(&folders, "1.8.9");
    assert_eq!(run.len(), 1);
    assert!(run[0].local);
    assert_eq!(run[0].wasm, WASM);

    remove(&folders, "my-hud", true, "1.8.9").unwrap();
    assert!(load_saved(&folders, "1.8.9").unwrap().installed.is_empty());
    assert!(installed_packages(&folders, "1.8.9").is_empty());
}

#[test]
fn dropped_packages_are_added_and_bad_ones_stay() {
    let tmp = tempfile::tempdir().unwrap();
    let folders = Folders::at(tmp.path());
    fs::create_dir_all(&folders.drop).unwrap();
    fs::write(
        folders.drop.join("good.MPK"),
        mpk("dropped", "1.0.0", &["1.8.9"]),
    )
    .unwrap();
    fs::write(folders.drop.join("bad.mpk"), b"nope").unwrap();
    fs::write(folders.drop.join("notes.txt"), b"ignored").unwrap();

    let result = import_drops(&folders, "1.8.9");
    assert_eq!(result.len(), 2);
    assert_eq!(result[0].0, "bad.mpk");
    assert!(result[0].1.is_err());
    assert_eq!(result[1].0, "good.MPK");
    assert_eq!(result[1].1.as_deref().unwrap(), "My HUD");
    assert!(folders.drop.join("bad.mpk").exists());
    assert!(!folders.drop.join("good.MPK").exists());
    assert_eq!(
        installed_packages(&folders, "1.8.9")[0].manifest.id,
        "dropped"
    );
}

#[test]
fn only_known_image_types_count_as_icons() {
    assert_eq!(image_mime(PNG), Some("image/png"));
    assert_eq!(image_mime(&[0xff, 0xd8, 0xff, 0xe0]), Some("image/jpeg"));
    assert_eq!(image_mime(b"<svg/>"), None);
}
