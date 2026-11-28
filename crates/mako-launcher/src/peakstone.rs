//! The Mods page: third-party mods from the Peakstone catalog and mods the player adds from their own disk. Built-in
//! mods are not listed here; they live in the game (Right Shift). Packages are stored per game version under
//! `<config>/peakstone/` with `mako-peakstone`, so the game finds them in one place.

use std::fs;
use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::{Context, Result, anyhow, bail};
use base64::Engine;
use mako_peakstone::catalog::{
    self, MAKO_API, MAX_PACKAGE_BYTES, MAX_SNAPSHOT_BYTES, Project, Snapshot, Version,
    supports_game,
};
use mako_peakstone::package::{self, TRUSTED_KEYS};
use mako_peakstone::store;
use mako_peakstone::sync::{self, Fetch, Reply, Synced};
use reqwest::blocking::Client;
use serde::Serialize;

/// The staging catalog, used by Dev builds until peakstone.app serves the API.
const STAGING_URL: &str = "https://pub-a8e779f70e9648dd8c48043975092c26.r2.dev";
const TIMEOUT: Duration = Duration::from_secs(10);
const MAX_ICON_BYTES: u64 = 512 * 1024;

#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Reach {
    Fresh,
    Offline,
    Unavailable,
}

#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct ModView {
    pub id: String,
    pub name: String,
    pub summary: String,
    pub author: String,
    pub categories: Vec<String>,
    pub permissions: Vec<String>,
    /// The newest version that runs on the chosen game version, if any.
    pub version: Option<String>,
    pub installed: Option<String>,
    pub local: bool,
    pub has_icon: bool,
}

#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct Catalog {
    pub reach: Reach,
    pub message: Option<String>,
    pub catalog: Vec<ModView>,
    pub installed: Vec<ModView>,
}

pub struct Folders {
    catalog: PathBuf,
    mods: PathBuf,
    local: PathBuf,
}

impl Folders {
    pub fn new() -> Result<Self> {
        let root = mako_mods::config_dir()
            .context("Could not find the Mako config folder.")?
            .join("peakstone");
        Ok(Self {
            catalog: root.join("catalog"),
            mods: root.join("mods"),
            local: root.join("local"),
        })
    }

    #[cfg(test)]
    fn at(root: &Path) -> Self {
        Self {
            catalog: root.join("catalog"),
            mods: root.join("mods"),
            local: root.join("local"),
        }
    }
}

fn base_url() -> String {
    std::env::var("MAKO_PEAKSTONE_URL")
        .ok()
        .filter(|url| url.starts_with("https://"))
        .unwrap_or_else(|| {
            if cfg!(feature = "dev") {
                STAGING_URL
            } else {
                catalog::BASE_URL
            }
            .to_owned()
        })
}

fn client() -> Result<Client> {
    Client::builder()
        .timeout(TIMEOUT)
        .user_agent(concat!("MakoLauncher/", env!("CARGO_PKG_VERSION")))
        .build()
        .context("Could not start the download client.")
}

fn download(client: &Client, url: &str, limit: u64) -> std::result::Result<Vec<u8>, String> {
    if !url.starts_with("https://") {
        return Err("the catalog gave a link that is not https".to_owned());
    }
    let response = client
        .get(url)
        .send()
        .and_then(|r| r.error_for_status())
        .map_err(|e| e.to_string())?;
    let mut body = Vec::new();
    response
        .take(limit + 1)
        .read_to_end(&mut body)
        .map_err(|e| e.to_string())?;
    if body.len() as u64 > limit {
        return Err(format!("the download is larger than {limit} bytes"));
    }
    Ok(body)
}

struct Http(Client);

impl Fetch for Http {
    fn get(&self, url: &str, if_none_match: Option<&str>) -> std::result::Result<Reply, String> {
        let mut request = self.0.get(url);
        if let Some(etag) = if_none_match {
            request = request.header("If-None-Match", etag);
        }
        let response = request.send().map_err(|e| e.to_string())?;
        let status = response.status().as_u16();
        let etag = response
            .headers()
            .get("etag")
            .and_then(|v| v.to_str().ok())
            .map(str::to_owned);
        let limit = MAX_SNAPSHOT_BYTES as u64;
        let mut body = Vec::new();
        response
            .take(limit + 1)
            .read_to_end(&mut body)
            .map_err(|e| e.to_string())?;
        if body.len() as u64 > limit {
            return Err("the catalog is too large".to_owned());
        }
        Ok(Reply { status, etag, body })
    }
}

/// The newest version of a project that this launcher can install for `game_version`.
pub fn newest<'a>(project: &'a Project, game_version: &str) -> Option<&'a Version> {
    project
        .versions
        .iter()
        .filter(|v| {
            v.file.is_some()
                && v.mako_api <= MAKO_API
                && supports_game(&v.game_versions, game_version)
        })
        .max_by(|a, b| a.released.cmp(&b.released))
}

fn listed(project: &Project) -> bool {
    !project.built_in && project.content_type == "mako_mod"
}

fn catalog_view(project: &Project, game_version: &str, installed: Option<String>) -> ModView {
    let version = newest(project, game_version);
    ModView {
        id: project.id.clone(),
        name: project.name.clone(),
        summary: project.summary.clone(),
        author: project.author.clone(),
        categories: project.categories.clone(),
        permissions: version.map(|v| v.permissions.clone()).unwrap_or_default(),
        version: version.map(|v| v.version.clone()),
        installed,
        local: false,
        has_icon: project.icon.is_some(),
    }
}

fn read_local(path: &Path) -> Option<package::Verified> {
    package::verify_local(fs::read(path).ok()?).ok()
}

fn local_view(folders: &Folders, game_version: &str, id: &str, version: &str) -> ModView {
    let manifest = store::package_path(&folders.local, game_version, id, version)
        .ok()
        .and_then(|path| read_local(&path))
        .map(|p| p.manifest);
    ModView {
        id: id.to_owned(),
        name: manifest
            .as_ref()
            .map_or_else(|| id.to_owned(), |m| m.name.clone()),
        summary: String::new(),
        author: String::new(),
        categories: Vec::new(),
        permissions: manifest.map(|m| m.permissions).unwrap_or_default(),
        version: Some(version.to_owned()),
        installed: Some(version.to_owned()),
        local: true,
        has_icon: true,
    }
}

/// The catalog and what is installed for `game_version`. Without the network the last saved catalog is used; without
/// either, only installed mods are shown.
pub fn load(
    folders: &Folders,
    fetch: &dyn Fetch,
    base: &str,
    game_version: &str,
) -> Result<Catalog> {
    let (snapshot, reach, message) = match sync::sync(fetch, base, &folders.catalog) {
        Ok((snapshot, Synced::Offline(why))) => (Some(snapshot), Reach::Offline, Some(why)),
        Ok((snapshot, _)) => (Some(snapshot), Reach::Fresh, None),
        Err(e) => (None, Reach::Unavailable, Some(e.to_string())),
    };
    let from_catalog = store::installed(&folders.mods, game_version)?;
    let from_disk = store::installed(&folders.local, game_version)?;
    let installed_version = |id: &str| {
        from_catalog
            .iter()
            .find(|(i, _)| i == id)
            .map(|(_, v)| v.clone())
    };
    let catalog: Vec<ModView> = snapshot
        .as_ref()
        .map(|s| {
            s.projects
                .iter()
                .filter(|p| listed(p))
                .map(|p| catalog_view(p, game_version, installed_version(&p.id)))
                .collect()
        })
        .unwrap_or_default();
    let mut installed: Vec<ModView> = from_catalog
        .iter()
        .map(|(id, version)| {
            snapshot
                .as_ref()
                .and_then(|s| s.project(id))
                .map(|p| catalog_view(p, game_version, Some(version.clone())))
                .unwrap_or_else(|| ModView {
                    id: id.clone(),
                    name: id.clone(),
                    summary: String::new(),
                    author: String::new(),
                    categories: Vec::new(),
                    permissions: Vec::new(),
                    version: None,
                    installed: Some(version.clone()),
                    local: false,
                    has_icon: false,
                })
        })
        .collect();
    installed.extend(
        from_disk
            .iter()
            .map(|(id, version)| local_view(folders, game_version, id, version)),
    );
    Ok(Catalog {
        reach,
        message,
        catalog,
        installed,
    })
}

fn saved_snapshot(folders: &Folders) -> Option<Snapshot> {
    Snapshot::parse(&fs::read(folders.catalog.join("snapshot.json")).ok()?).ok()
}

/// Downloads, verifies and stores the newest version of a catalog mod for `game_version`, replacing an older one.
pub fn install(folders: &Folders, client: &Client, id: &str, game_version: &str) -> Result<String> {
    let snapshot =
        saved_snapshot(folders).context("Open the Mods page first to load the catalog.")?;
    let project = snapshot
        .project(id)
        .filter(|p| listed(p))
        .with_context(|| format!("{id} is not in the catalog."))?;
    let version = newest(project, game_version).with_context(|| {
        format!(
            "{} has no version for Minecraft {game_version}.",
            project.name
        )
    })?;
    let file = version.file.as_ref().context("This version has no file.")?;
    let bytes = download(client, &file.url, MAX_PACKAGE_BYTES)
        .map_err(|e| anyhow!("Could not download {}: {e}", project.name))?;
    let verified = package::verify_package(bytes, project, version, TRUSTED_KEYS)
        .map_err(|e| anyhow!("{} did not pass the safety check: {e}", project.name))?;
    store::remove(&folders.mods, game_version, id)?;
    store::install(&folders.mods, game_version, &verified)?;
    Ok(project.name.clone())
}

/// Stores a mod package from the player's own disk. A catalog mod with the same id is left alone; the game prefers the
/// player's own copy.
pub fn add_local(folders: &Folders, bytes: Vec<u8>, game_version: &str) -> Result<String> {
    let verified =
        package::verify_local(bytes).map_err(|e| anyhow!("This is not a mod package: {e}"))?;
    let m = &verified.manifest;
    if !supports_game(&m.game_versions, game_version) {
        bail!("{} does not support Minecraft {game_version}.", m.name);
    }
    store::remove(&folders.local, game_version, &m.id)?;
    store::install(&folders.local, game_version, &verified)?;
    Ok(m.name.clone())
}

pub fn remove(folders: &Folders, id: &str, local: bool, game_version: &str) -> Result<()> {
    let root = if local { &folders.local } else { &folders.mods };
    store::remove(root, game_version, id).context("Could not remove the mod.")
}

fn image_url(bytes: &[u8]) -> Option<String> {
    let mime = if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        "image/png"
    } else if bytes.starts_with(&[0xff, 0xd8, 0xff]) {
        "image/jpeg"
    } else if bytes.len() > 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        "image/webp"
    } else {
        return None;
    };
    let encoded = base64::engine::general_purpose::STANDARD.encode(bytes);
    Some(format!("data:{mime};base64,{encoded}"))
}

fn local_icon(path: &Path) -> Option<Vec<u8>> {
    let bytes = fs::read(path).ok()?;
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).ok()?;
    let mut icon = Vec::new();
    zip.by_name("icon.png")
        .ok()?
        .take(MAX_ICON_BYTES + 1)
        .read_to_end(&mut icon)
        .ok()?;
    (icon.len() as u64 <= MAX_ICON_BYTES).then_some(icon)
}

/// A mod's icon as a data URL: from the package for the player's own mods, otherwise the catalog's icon, cached.
pub fn icon(
    folders: &Folders,
    client: &Client,
    id: &str,
    local: bool,
    game_version: &str,
) -> Option<String> {
    if local {
        let (_, version) = store::installed(&folders.local, game_version)
            .ok()?
            .into_iter()
            .find(|(i, _)| i == id)?;
        let path = store::package_path(&folders.local, game_version, id, &version).ok()?;
        return image_url(&local_icon(&path)?);
    }
    let snapshot = saved_snapshot(folders)?;
    let url = snapshot.project(id)?.icon.clone()?;
    let cached = folders.catalog.join("icons").join(format!("{id}.img"));
    if let Ok(bytes) = fs::read(&cached)
        && let Some(data) = image_url(&bytes)
    {
        return Some(data);
    }
    let bytes = download(client, &url, MAX_ICON_BYTES).ok()?;
    let data = image_url(&bytes)?;
    let _ = store::write_atomic(&cached, &bytes);
    Some(data)
}

pub fn http() -> Result<(Client, String)> {
    Ok((client()?, base_url()))
}

pub fn fetcher(client: Client) -> impl Fetch {
    Http(client)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    struct Offline;

    impl Fetch for Offline {
        fn get(&self, _: &str, _: Option<&str>) -> std::result::Result<Reply, String> {
            Err("offline".to_owned())
        }
    }

    struct Serve(Vec<u8>);

    impl Fetch for Serve {
        fn get(&self, _: &str, _: Option<&str>) -> std::result::Result<Reply, String> {
            Ok(Reply {
                status: 200,
                etag: None,
                body: self.0.clone(),
            })
        }
    }

    fn mpk(id: &str, games: &[&str]) -> Vec<u8> {
        let manifest = serde_json::json!({
            "id": id, "name": "My HUD", "version": "0.1.0", "content_type": "mako_mod", "mako_api": 1,
            "game_versions": games, "entry": "mod.wasm", "permissions": ["hud"]
        });
        let mut w = zip::ZipWriter::new(Cursor::new(Vec::new()));
        for (name, data) in [
            ("manifest.json", manifest.to_string().into_bytes()),
            ("mod.wasm", b"\0asm\x01\0\0\0".to_vec()),
            ("icon.png", b"\x89PNG\r\n\x1a\nrest".to_vec()),
        ] {
            w.start_file(name, zip::write::SimpleFileOptions::default())
                .expect("zip entry");
            w.write_all(&data).expect("zip write");
        }
        w.finish().expect("zip").into_inner()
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
        let tmp = tempfile::tempdir().expect("tmp");
        let folders = Folders::at(tmp.path());
        let catalog = load(&folders, &Serve(snapshot()), "https://x.test", "1.8.9").expect("load");
        assert_eq!(catalog.reach, Reach::Fresh);
        assert_eq!(catalog.catalog.len(), 1);
        assert_eq!(catalog.catalog[0].id, "travel-stats");
        assert_eq!(catalog.catalog[0].version.as_deref(), Some("1.1.0"));

        let later = load(&folders, &Offline, "https://x.test", "26.1").expect("load");
        assert_eq!(later.reach, Reach::Offline);
        assert_eq!(later.catalog[0].version.as_deref(), Some("2.0.0"));
    }

    #[test]
    fn own_mods_are_listed_removed_and_must_fit_the_game() {
        let tmp = tempfile::tempdir().expect("tmp");
        let folders = Folders::at(tmp.path());
        assert_eq!(
            add_local(&folders, mpk("my-hud", &["1.8.9"]), "1.8.9").expect("add"),
            "My HUD"
        );
        assert!(add_local(&folders, mpk("other", &["26.x"]), "1.8.9").is_err());
        assert!(add_local(&folders, b"nope".to_vec(), "1.8.9").is_err());

        let catalog = load(&folders, &Offline, "https://x.test", "1.8.9").expect("load");
        assert_eq!(catalog.reach, Reach::Unavailable);
        assert_eq!(catalog.installed.len(), 1);
        let own = &catalog.installed[0];
        assert!(own.local);
        assert_eq!(own.name, "My HUD");
        assert_eq!(own.permissions, vec!["hud".to_owned()]);
        let client = client().expect("client");
        assert!(
            icon(&folders, &client, "my-hud", true, "1.8.9")
                .expect("icon")
                .starts_with("data:image/png;base64,")
        );

        remove(&folders, "my-hud", true, "1.8.9").expect("remove");
        let catalog = load(&folders, &Offline, "https://x.test", "1.8.9").expect("load");
        assert!(catalog.installed.is_empty());
    }

    #[test]
    fn only_known_image_types_become_data_urls() {
        assert!(image_url(b"\x89PNG\r\n\x1a\n").is_some());
        assert!(image_url(&[0xff, 0xd8, 0xff, 0xe0]).is_some());
        assert!(image_url(b"<svg/>").is_none());
    }
}
