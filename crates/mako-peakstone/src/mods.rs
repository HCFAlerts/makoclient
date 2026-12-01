//! Installed mods for the launcher's Mods page and the game's Peakstone menu: the catalog as the player sees it, mods
//! installed from it (signature checked) and the player's own packages (no signature). Everything lives under one
//! root, per game version, so the launcher and the game read and write the same files.

use std::fs;
use std::io::{self, Cursor, Read};
use std::path::{Path, PathBuf};

use serde::Serialize;
use thiserror::Error;

use crate::catalog::{MAKO_API, MAX_PACKAGE_BYTES, Project, Snapshot, Version, supports_game};
use crate::package::{self, Manifest, PackageError, TRUSTED_KEYS, Verified};
use crate::store;
use crate::sync::{self, Fetch, Synced};

const MAX_ICON_BYTES: u64 = 512 * 1024;
const PACKAGE_EXT: &str = "mpk";

/// Downloads a package or an icon. The launcher and the game implement it with their HTTP client.
pub trait Net: Fetch {
    fn download(&self, url: &str, limit: u64) -> Result<Vec<u8>, String>;
}

#[derive(Debug, Error)]
pub enum ModsError {
    #[error("The catalog is not loaded yet.")]
    NoCatalog,
    #[error("{0} is not in the catalog.")]
    Unknown(String),
    #[error("{name} has no version for Minecraft {game}.")]
    NoVersion { name: String, game: String },
    #[error("Could not download {name}: {why}")]
    Download { name: String, why: String },
    #[error("{name} did not pass the safety check: {source}")]
    Unsafe { name: String, source: PackageError },
    #[error("This is not a mod package: {0}")]
    NotAPackage(PackageError),
    #[error("{name} does not support Minecraft {game}.")]
    WrongGame { name: String, game: String },
    #[error("Could not save the mod: {0}")]
    Io(#[from] io::Error),
}

#[derive(Clone, Debug)]
pub struct Folders {
    pub catalog: PathBuf,
    pub mods: PathBuf,
    pub local: PathBuf,
    /// Per-mod settings the game keeps for mods with the `config` permission.
    pub settings: PathBuf,
    /// `.mpk` files the player drops here are checked and added as their own mods.
    pub drop: PathBuf,
}

impl Folders {
    /// The folders under `<config>/peakstone`.
    pub fn at(root: &Path) -> Self {
        Self {
            catalog: root.join("catalog"),
            mods: root.join("mods"),
            local: root.join("local"),
            settings: root.join("settings"),
            drop: root.join("add"),
        }
    }
}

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

/// One package the game should run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Installed {
    pub manifest: Manifest,
    pub local: bool,
    pub path: PathBuf,
    pub wasm: Vec<u8>,
}

/// The newest version of a project that can be installed for `game_version`.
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

fn read_package(path: &Path) -> Option<Verified> {
    package::verify_local(fs::read(path).ok()?).ok()
}

fn local_view(folders: &Folders, game_version: &str, id: &str, version: &str) -> ModView {
    let manifest = store::package_path(&folders.local, game_version, id, version)
        .ok()
        .and_then(|path| read_package(&path))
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

fn gone_view(id: &str, version: &str) -> ModView {
    ModView {
        id: id.to_owned(),
        name: id.to_owned(),
        summary: String::new(),
        author: String::new(),
        categories: Vec::new(),
        permissions: Vec::new(),
        version: None,
        installed: Some(version.to_owned()),
        local: false,
        has_icon: false,
    }
}

/// The catalog and what is installed for `game_version`. Without the network the last saved catalog is used; without
/// either, only installed mods are shown.
pub fn load(
    folders: &Folders,
    fetch: &dyn Fetch,
    bases: &[&str],
    game_version: &str,
) -> Result<Catalog, ModsError> {
    let (snapshot, reach, message) = match sync::sync_from(fetch, bases, &folders.catalog) {
        Ok((snapshot, Synced::Offline(why))) => (Some(snapshot), Reach::Offline, Some(why)),
        Ok((snapshot, _)) => (Some(snapshot), Reach::Fresh, None),
        Err(e) => (None, Reach::Unavailable, Some(e.to_string())),
    };
    Ok(view(
        folders,
        snapshot.as_ref(),
        reach,
        message,
        game_version,
    )?)
}

/// Like [`load`], from the last saved catalog only. For the game, which must not wait on the network every frame.
pub fn load_saved(folders: &Folders, game_version: &str) -> Result<Catalog, ModsError> {
    let snapshot = saved_snapshot(folders);
    let reach = if snapshot.is_some() {
        Reach::Offline
    } else {
        Reach::Unavailable
    };
    Ok(view(folders, snapshot.as_ref(), reach, None, game_version)?)
}

fn view(
    folders: &Folders,
    snapshot: Option<&Snapshot>,
    reach: Reach,
    message: Option<String>,
    game_version: &str,
) -> io::Result<Catalog> {
    let from_catalog = store::installed(&folders.mods, game_version)?;
    let from_disk = store::installed(&folders.local, game_version)?;
    let installed_version = |id: &str| {
        from_catalog
            .iter()
            .find(|(i, _)| i == id)
            .map(|(_, v)| v.clone())
    };
    let catalog = snapshot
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
                .and_then(|s| s.project(id))
                .map(|p| catalog_view(p, game_version, Some(version.clone())))
                .unwrap_or_else(|| gone_view(id, version))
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
pub fn install(
    folders: &Folders,
    net: &dyn Net,
    id: &str,
    game_version: &str,
) -> Result<String, ModsError> {
    let snapshot = saved_snapshot(folders).ok_or(ModsError::NoCatalog)?;
    let project = snapshot
        .project(id)
        .filter(|p| listed(p))
        .ok_or_else(|| ModsError::Unknown(id.to_owned()))?;
    let name = project.name.clone();
    let version = newest(project, game_version).ok_or_else(|| ModsError::NoVersion {
        name: name.clone(),
        game: game_version.to_owned(),
    })?;
    let file = version.file.as_ref().ok_or_else(|| ModsError::NoVersion {
        name: name.clone(),
        game: game_version.to_owned(),
    })?;
    let bytes = net
        .download(&file.url, MAX_PACKAGE_BYTES)
        .map_err(|why| ModsError::Download {
            name: name.clone(),
            why,
        })?;
    let verified =
        package::verify_package(bytes, project, version, TRUSTED_KEYS).map_err(|source| {
            ModsError::Unsafe {
                name: name.clone(),
                source,
            }
        })?;
    store::remove(&folders.mods, game_version, id)?;
    store::install(&folders.mods, game_version, &verified)?;
    Ok(name)
}

/// Stores a mod package from the player's own disk. A catalog mod with the same id stays; the game runs the player's
/// own copy instead.
pub fn add_local(
    folders: &Folders,
    bytes: Vec<u8>,
    game_version: &str,
) -> Result<String, ModsError> {
    let verified = package::verify_local(bytes).map_err(ModsError::NotAPackage)?;
    let m = &verified.manifest;
    if !supports_game(&m.game_versions, game_version) {
        return Err(ModsError::WrongGame {
            name: m.name.clone(),
            game: game_version.to_owned(),
        });
    }
    store::remove(&folders.local, game_version, &m.id)?;
    store::install(&folders.local, game_version, &verified)?;
    Ok(m.name.clone())
}

pub fn remove(
    folders: &Folders,
    id: &str,
    local: bool,
    game_version: &str,
) -> Result<(), ModsError> {
    let root = if local { &folders.local } else { &folders.mods };
    Ok(store::remove(root, game_version, id)?)
}

/// Adds every `.mpk` in the drop folder as the player's own mod and deletes the file. Returns what was added and what
/// was refused, by file name; a refused file stays so the player can see it.
pub fn import_drops(
    folders: &Folders,
    game_version: &str,
) -> Vec<(String, Result<String, ModsError>)> {
    let Ok(entries) = fs::read_dir(&folders.drop) else {
        return Vec::new();
    };
    let mut files: Vec<PathBuf> = entries
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| {
            p.is_file()
                && p.extension()
                    .is_some_and(|e| e.eq_ignore_ascii_case(PACKAGE_EXT))
        })
        .collect();
    files.sort();
    files
        .into_iter()
        .map(|path| {
            let name = path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            let added = fs::read(&path)
                .map_err(ModsError::Io)
                .and_then(|bytes| add_local(folders, bytes, game_version));
            if added.is_ok() {
                let _ = fs::remove_file(&path);
            }
            (name, added)
        })
        .collect()
}

/// The packages the game runs for `game_version`: catalog mods and the player's own, where the player's own copy
/// replaces a catalog mod with the same id. Unreadable packages are skipped.
pub fn installed_packages(folders: &Folders, game_version: &str) -> Vec<Installed> {
    let mut out: Vec<Installed> = Vec::new();
    for (root, local) in [(&folders.local, true), (&folders.mods, false)] {
        let Ok(list) = store::installed(root, game_version) else {
            continue;
        };
        for (id, version) in list {
            if out.iter().any(|m| m.manifest.id == id) {
                continue;
            }
            let Ok(path) = store::package_path(root, game_version, &id, &version) else {
                continue;
            };
            let Some(verified) = read_package(&path) else {
                continue;
            };
            let Some(wasm) = entry_bytes(verified.bytes(), package::MOD_ENTRY, MAX_PACKAGE_BYTES)
            else {
                continue;
            };
            out.push(Installed {
                manifest: verified.manifest,
                local,
                path,
                wasm,
            });
        }
    }
    out.sort_by(|a, b| a.manifest.id.cmp(&b.manifest.id));
    out
}

fn entry_bytes(zip: &[u8], name: &str, limit: u64) -> Option<Vec<u8>> {
    let mut archive = zip::ZipArchive::new(Cursor::new(zip)).ok()?;
    let mut out = Vec::new();
    archive
        .by_name(name)
        .ok()?
        .take(limit + 1)
        .read_to_end(&mut out)
        .ok()?;
    (out.len() as u64 <= limit).then_some(out)
}

/// `image/png`, `image/jpeg` or `image/webp` from the first bytes, else `None`.
pub fn image_mime(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some("image/png")
    } else if bytes.starts_with(&[0xff, 0xd8, 0xff]) {
        Some("image/jpeg")
    } else if bytes.len() > 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        Some("image/webp")
    } else {
        None
    }
}

/// A mod's icon: from the package for the player's own mods, otherwise the catalog's icon, cached on disk.
pub fn icon(
    folders: &Folders,
    net: &dyn Net,
    id: &str,
    local: bool,
    game_version: &str,
) -> Option<Vec<u8>> {
    if local {
        let (_, version) = store::installed(&folders.local, game_version)
            .ok()?
            .into_iter()
            .find(|(i, _)| i == id)?;
        let path = store::package_path(&folders.local, game_version, id, &version).ok()?;
        let icon = entry_bytes(&fs::read(path).ok()?, "icon.png", MAX_ICON_BYTES)?;
        return image_mime(&icon).map(|_| icon);
    }
    let snapshot = saved_snapshot(folders)?;
    let url = snapshot.project(id)?.icon.clone()?;
    let cached = folders.catalog.join("icons").join(format!("{id}.img"));
    if let Ok(bytes) = fs::read(&cached)
        && image_mime(&bytes).is_some()
    {
        return Some(bytes);
    }
    let bytes = net.download(&url, MAX_ICON_BYTES).ok()?;
    image_mime(&bytes)?;
    let _ = store::write_atomic(&cached, &bytes);
    Some(bytes)
}
