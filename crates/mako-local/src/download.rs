use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};
use crate::fetch::{Fetch, Hashing, cancelled, get, hash_reader, official, sha1_hex};
use crate::fsutil::{safe_relative, write_atomic};
use crate::manifest::{
    Artifact, GAME_VERSION, MAX_FILE_BYTES, MAX_MANIFEST_BYTES, MAX_RUNTIME_BYTES,
    MAX_RUNTIME_FILES, RUNTIME_COMPONENT, RUNTIME_INDEX_URL, RuntimeFile, RuntimeIndex,
    RuntimeManifest, VERSION_MANIFEST_URL, VersionDetails, VersionManifest, parse,
};
use crate::paths::Dirs;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Checking,
    ServerFiles,
    JavaRuntime,
    Starting,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Progress {
    pub phase: Phase,
    pub done: u64,
    pub total: u64,
}

pub type Report<'a> = &'a mut dyn FnMut(Progress);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServerFiles {
    pub jar: PathBuf,
    pub log_config: PathBuf,
}

#[derive(Serialize, Deserialize)]
struct Record {
    size: u64,
    sha1: String,
}

#[derive(Serialize, Deserialize)]
struct ServerReceipt {
    jar: Record,
    log_config: Record,
}

#[derive(Serialize, Deserialize)]
struct RuntimeRecord {
    path: String,
    size: u64,
    sha1: String,
    executable: bool,
}

#[derive(Serialize, Deserialize)]
struct RuntimeReceipt {
    platform: String,
    files: Vec<RuntimeRecord>,
    links: Vec<(String, String)>,
}

fn matches(path: &Path, size: u64, sha1: &str) -> bool {
    let Ok(file) = File::open(path) else {
        return false;
    };
    match hash_reader(file) {
        Ok((length, hash)) => length == size && hash.eq_ignore_ascii_case(sha1),
        Err(_) => false,
    }
}

fn download_to(
    fetch: &dyn Fetch,
    artifact: &Artifact,
    dest: &Path,
    what: &str,
    cancel: &AtomicBool,
) -> Result<()> {
    official(&artifact.url)?;
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let mut part_name = dest
        .file_name()
        .map(|name| name.to_os_string())
        .unwrap_or_default();
    part_name.push(".part");
    let part = dest.with_file_name(part_name);
    let mut sink = Hashing::new(File::create(&part)?, artifact.size, cancel);
    if let Err(error) = fetch.fetch(&artifact.url, &mut sink) {
        drop(sink);
        let _ = std::fs::remove_file(&part);
        return Err(cancelled(cancel, error));
    }
    let (written, hash, file) = sink.finish()?;
    file.sync_all()?;
    drop(file);
    if written != artifact.size || !hash.eq_ignore_ascii_case(&artifact.sha1) {
        let _ = std::fs::remove_file(&part);
        return Err(Error::Checksum { what: what.into() });
    }
    std::fs::rename(&part, dest)?;
    Ok(())
}

fn check_cancel(cancel: &AtomicBool) -> Result<()> {
    if cancel.load(Ordering::Relaxed) {
        Err(Error::Cancelled)
    } else {
        Ok(())
    }
}

fn read_receipt<T: for<'de> Deserialize<'de>>(path: &Path) -> Option<T> {
    serde_json::from_slice(&std::fs::read(path).ok()?).ok()
}

fn write_receipt<T: Serialize>(path: &Path, value: &T) -> Result<()> {
    let bytes =
        serde_json::to_vec_pretty(value).map_err(|error| Error::Manifest(error.to_string()))?;
    write_atomic(path, &bytes)?;
    Ok(())
}

fn server_paths(dirs: &Dirs) -> (PathBuf, PathBuf, PathBuf) {
    let dir = dirs.server_dir();
    (
        dir.join("server.jar"),
        dir.join("log4j2.xml"),
        dir.join("receipt.json"),
    )
}

pub fn verified_server(dirs: &Dirs) -> Option<ServerFiles> {
    let (jar, log_config, receipt) = server_paths(dirs);
    let receipt: ServerReceipt = read_receipt(&receipt)?;
    (matches(&jar, receipt.jar.size, &receipt.jar.sha1)
        && matches(
            &log_config,
            receipt.log_config.size,
            &receipt.log_config.sha1,
        ))
    .then_some(ServerFiles { jar, log_config })
}

fn announce(report: Report<'_>, phase: Phase, done: u64, total: u64) {
    report(Progress { phase, done, total });
}

pub fn ensure_server(
    dirs: &Dirs,
    fetch: &dyn Fetch,
    cancel: &AtomicBool,
    report: Report<'_>,
) -> Result<ServerFiles> {
    announce(report, Phase::Checking, 0, 0);
    if let Some(files) = verified_server(dirs) {
        return Ok(files);
    }
    let (jar, log_config, receipt) = server_paths(dirs);
    let list = get(fetch, VERSION_MANIFEST_URL, MAX_MANIFEST_BYTES, cancel)?;
    let list: VersionManifest = parse(&list, "version list")?;
    let entry = list
        .versions
        .iter()
        .find(|version| version.id == GAME_VERSION)
        .ok_or_else(|| Error::Manifest(format!("version {GAME_VERSION} is not listed")))?;
    let expected = entry
        .sha1
        .as_deref()
        .ok_or_else(|| Error::Manifest("the version entry has no checksum".into()))?;
    official(&entry.url)?;
    let details = get(fetch, &entry.url, MAX_MANIFEST_BYTES, cancel)?;
    if !sha1_hex(&details).eq_ignore_ascii_case(expected) {
        return Err(Error::Checksum {
            what: "version description".into(),
        });
    }
    let details: VersionDetails = parse(&details, "version description")?;
    if details.id.as_deref().is_some_and(|id| id != GAME_VERSION) {
        return Err(Error::Manifest(
            "the version description is for another version".into(),
        ));
    }
    let server = details
        .downloads
        .server
        .ok_or_else(|| Error::Manifest("no server download is listed".into()))?;
    let log = details
        .logging
        .and_then(|logging| logging.client)
        .map(|client| client.file)
        .ok_or_else(|| Error::Manifest("no logging configuration is listed".into()))?;
    server.validate(MAX_FILE_BYTES, false)?;
    log.validate(MAX_MANIFEST_BYTES, false)?;
    let total = server.size + log.size;
    announce(report, Phase::ServerFiles, 0, total);
    download_to(fetch, &server, &jar, "server", cancel)?;
    announce(report, Phase::ServerFiles, server.size, total);
    download_to(fetch, &log, &log_config, "logging configuration", cancel)?;
    announce(report, Phase::ServerFiles, total, total);
    write_receipt(
        &receipt,
        &ServerReceipt {
            jar: Record {
                size: server.size,
                sha1: server.sha1,
            },
            log_config: Record {
                size: log.size,
                sha1: log.sha1,
            },
        },
    )?;
    Ok(ServerFiles { jar, log_config })
}

fn runtime_root(dirs: &Dirs) -> PathBuf {
    dirs.java_dir().join("runtime")
}

pub fn java_executable(dirs: &Dirs) -> PathBuf {
    let name = if cfg!(windows) { "java.exe" } else { "java" };
    runtime_root(dirs).join("bin").join(name)
}

fn runtime_receipt_path(dirs: &Dirs) -> PathBuf {
    dirs.java_dir().join("receipt.json")
}

pub fn verified_java(dirs: &Dirs, platform: &str) -> Option<PathBuf> {
    let receipt: RuntimeReceipt = read_receipt(&runtime_receipt_path(dirs))?;
    if receipt.platform != platform {
        return None;
    }
    let root = runtime_root(dirs);
    for record in &receipt.files {
        let path = root.join(safe_relative(&record.path)?);
        if !matches(&path, record.size, &record.sha1) {
            return None;
        }
    }
    let java = java_executable(dirs);
    java.is_file().then_some(java)
}

#[cfg(unix)]
fn mark_executable(path: &Path) -> Result<()> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755))?;
    Ok(())
}

#[cfg(not(unix))]
fn mark_executable(_: &Path) -> Result<()> {
    Ok(())
}

#[cfg(unix)]
fn make_link(root: &Path, path: &Path, target: &str) -> Result<()> {
    let link = root.join(path);
    if let Some(parent) = link.parent() {
        std::fs::create_dir_all(parent)?;
    }
    if std::fs::symlink_metadata(&link).is_ok() {
        std::fs::remove_file(&link)?;
    }
    std::os::unix::fs::symlink(target, link)?;
    Ok(())
}

#[cfg(not(unix))]
fn make_link(_: &Path, _: &Path, _: &str) -> Result<()> {
    Ok(())
}

fn safe_link_target(link: &Path, target: &str) -> Option<PathBuf> {
    if target.is_empty() || target.contains(['\\', ':', '\0']) || target.starts_with('/') {
        return None;
    }
    let mut stack: Vec<std::path::Component<'_>> = link
        .parent()
        .map(|parent| parent.components().collect())
        .unwrap_or_default();
    for part in target.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                stack.pop()?;
            }
            normal => stack.push(std::path::Component::Normal(normal.as_ref())),
        }
    }
    Some(stack.iter().collect())
}

pub fn ensure_java(
    dirs: &Dirs,
    fetch: &dyn Fetch,
    platform: Option<&str>,
    cancel: &AtomicBool,
    report: Report<'_>,
) -> Result<PathBuf> {
    let platform = platform.ok_or(Error::UnsupportedPlatform)?;
    announce(report, Phase::Checking, 0, 0);
    if let Some(java) = verified_java(dirs, platform) {
        return Ok(java);
    }
    let index = get(fetch, RUNTIME_INDEX_URL, MAX_MANIFEST_BYTES, cancel)?;
    let index: RuntimeIndex = parse(&index, "Java runtime list")?;
    let entry = index
        .0
        .get(platform)
        .and_then(|components| components.get(RUNTIME_COMPONENT))
        .and_then(|entries| entries.first())
        .ok_or(Error::UnsupportedPlatform)?;
    entry.manifest.validate(MAX_MANIFEST_BYTES, false)?;
    official(&entry.manifest.url)?;
    let manifest = get(fetch, &entry.manifest.url, MAX_MANIFEST_BYTES, cancel)?;
    if manifest.len() as u64 != entry.manifest.size
        || !sha1_hex(&manifest).eq_ignore_ascii_case(&entry.manifest.sha1)
    {
        return Err(Error::Checksum {
            what: "Java runtime file list".into(),
        });
    }
    let manifest: RuntimeManifest = parse(&manifest, "Java runtime file list")?;
    if manifest.files.len() > MAX_RUNTIME_FILES {
        return Err(Error::Manifest(
            "the Java runtime has too many files".into(),
        ));
    }

    let root = runtime_root(dirs);
    let mut plan = Vec::new();
    let mut links = Vec::new();
    let mut total = 0u64;
    for (name, file) in &manifest.files {
        let path = safe_relative(name)
            .ok_or_else(|| Error::Manifest("the Java runtime has an unsafe path".into()))?;
        match file {
            RuntimeFile::Directory => std::fs::create_dir_all(root.join(&path))?,
            RuntimeFile::File {
                downloads,
                executable,
            } => {
                downloads.raw.validate(MAX_FILE_BYTES, true)?;
                official(&downloads.raw.url)?;
                total = total.saturating_add(downloads.raw.size);
                plan.push((name.clone(), path, downloads.raw.clone(), *executable));
            }
            RuntimeFile::Link { target } => {
                if safe_link_target(&path, target).is_none() {
                    return Err(Error::Manifest("a link points outside the runtime".into()));
                }
                links.push((name.clone(), target.clone()));
            }
        }
    }
    if total > MAX_RUNTIME_BYTES {
        return Err(Error::Manifest("the Java runtime is too large".into()));
    }

    let mut done = 0u64;
    let mut records = Vec::new();
    for (name, path, artifact, executable) in plan {
        check_cancel(cancel)?;
        announce(report, Phase::JavaRuntime, done, total);
        let dest = root.join(&path);
        if !matches(&dest, artifact.size, &artifact.sha1) {
            download_to(fetch, &artifact, &dest, &name, cancel)?;
        }
        if executable {
            mark_executable(&dest)?;
        }
        done += artifact.size;
        records.push(RuntimeRecord {
            path: name,
            size: artifact.size,
            sha1: artifact.sha1,
            executable,
        });
    }
    announce(report, Phase::JavaRuntime, total, total);
    for (name, target) in &links {
        if let Some(path) = safe_relative(name) {
            make_link(&root, &path, target)?;
        }
    }
    let java = java_executable(dirs);
    if !java.is_file() {
        return Err(Error::Manifest(
            "the Java runtime has no java program".into(),
        ));
    }
    write_receipt(
        &runtime_receipt_path(dirs),
        &RuntimeReceipt {
            platform: platform.into(),
            files: records,
            links,
        },
    )?;
    Ok(java)
}

#[cfg(test)]
mod tests;
