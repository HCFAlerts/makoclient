use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::catalog::{supports_game, valid_game_version, valid_id, valid_version};
use crate::package::Verified;

fn invalid(msg: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, msg.to_owned())
}

/// Writes `path` through a temporary file in the same folder, so a crash never leaves half a file behind.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let dir = path.parent().ok_or_else(|| invalid("no parent folder"))?;
    fs::create_dir_all(dir)?;
    let name = path
        .file_name()
        .ok_or_else(|| invalid("no file name"))?
        .to_string_lossy();
    let tmp = dir.join(format!(".{name}.part"));
    fs::write(&tmp, bytes)?;
    fs::rename(&tmp, path)
}

/// `<root>/<game version>/<id>/<version>.mpk`.
pub fn package_path(
    root: &Path,
    game_version: &str,
    id: &str,
    version: &str,
) -> io::Result<PathBuf> {
    if !valid_game_version(game_version) || !valid_id(id) || !valid_version(version) {
        return Err(invalid("not a valid game version, id or version"));
    }
    Ok(root
        .join(game_version)
        .join(id)
        .join(format!("{version}.mpk")))
}

/// Another stored version whose file name differs from `name` only in case. On Windows and macOS file systems the two
/// would be the same file.
fn case_clash(dir: &Path, name: &str) -> io::Result<bool> {
    let entries = match fs::read_dir(dir) {
        Ok(it) => it,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(false),
        Err(e) => return Err(e),
    };
    for entry in entries {
        let other = entry?.file_name().to_string_lossy().into_owned();
        if other != name && other.eq_ignore_ascii_case(name) {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Stores a verified package for a concrete game version it supports (`26.1` is covered by `26.x`).
pub fn install(root: &Path, game_version: &str, package: &Verified) -> io::Result<PathBuf> {
    let m = &package.manifest;
    if game_version.ends_with(".x") {
        return Err(invalid(
            "install for a concrete game version, not a whole line",
        ));
    }
    if !supports_game(&m.game_versions, game_version) {
        return Err(invalid("the package does not support this game version"));
    }
    let path = package_path(root, game_version, &m.id, &m.version)?;
    let (Some(dir), Some(name)) = (path.parent(), path.file_name()) else {
        return Err(invalid("no package folder"));
    };
    if case_clash(dir, &name.to_string_lossy())? {
        return Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            "a version that differs only in case is already installed",
        ));
    }
    write_atomic(&path, package.bytes())?;
    Ok(path)
}

/// Every `(id, version)` stored for a game version, sorted. Unknown files are skipped.
pub fn installed(root: &Path, game_version: &str) -> io::Result<Vec<(String, String)>> {
    if !valid_game_version(game_version) {
        return Err(invalid("not a valid game version"));
    }
    let dir = root.join(game_version);
    let mut out = Vec::new();
    let projects = match fs::read_dir(&dir) {
        Ok(it) => it,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(out),
        Err(e) => return Err(e),
    };
    for project in projects {
        let project = project?;
        let id = project.file_name().to_string_lossy().into_owned();
        if !valid_id(&id) || !project.file_type()?.is_dir() {
            continue;
        }
        for file in fs::read_dir(project.path())? {
            let name = file?.file_name().to_string_lossy().into_owned();
            if let Some(version) = name.strip_suffix(".mpk")
                && valid_version(version)
            {
                out.push((id.clone(), version.to_owned()));
            }
        }
    }
    out.sort();
    Ok(out)
}

/// Removes every stored version of `id` for a game version. Removing a mod that is not there is not an error.
pub fn remove(root: &Path, game_version: &str, id: &str) -> io::Result<()> {
    if !valid_game_version(game_version) || !valid_id(id) {
        return Err(invalid("not a valid game version or id"));
    }
    match fs::remove_dir_all(root.join(game_version).join(id)) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}
