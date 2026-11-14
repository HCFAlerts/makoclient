use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};

pub const VERSION_MANIFEST_URL: &str =
    "https://piston-meta.mojang.com/mc/game/version_manifest_v2.json";
pub const RUNTIME_INDEX_URL: &str = "https://launchermeta.mojang.com/v1/products/java-runtime/2ec0cc96c44e5a76b9c8b7c39df7210883d12871/all.json";
pub const GAME_VERSION: &str = "1.8.9";
pub const RUNTIME_COMPONENT: &str = "jre-legacy";

pub const MAX_MANIFEST_BYTES: u64 = 16 * 1024 * 1024;
pub const MAX_FILE_BYTES: u64 = 256 * 1024 * 1024;
pub const MAX_RUNTIME_BYTES: u64 = 1024 * 1024 * 1024;
pub const MAX_RUNTIME_FILES: usize = 20_000;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Artifact {
    pub sha1: String,
    pub size: u64,
    pub url: String,
}

impl Artifact {
    pub fn validate(&self, max: u64, allow_empty: bool) -> Result<()> {
        let hash_ok = self.sha1.len() == 40 && self.sha1.bytes().all(|b| b.is_ascii_hexdigit());
        if !hash_ok || (self.size == 0 && !allow_empty) || self.size > max {
            return Err(Error::Manifest(
                "a file entry has a bad hash or size".into(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Deserialize)]
pub struct VersionManifest {
    pub versions: Vec<VersionRef>,
}

#[derive(Debug, Deserialize)]
pub struct VersionRef {
    pub id: String,
    pub url: String,
    pub sha1: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct VersionDetails {
    pub id: Option<String>,
    pub downloads: Downloads,
    pub logging: Option<Logging>,
}

#[derive(Debug, Deserialize)]
pub struct Downloads {
    pub server: Option<Artifact>,
}

#[derive(Debug, Deserialize)]
pub struct Logging {
    pub client: Option<LoggingClient>,
}

#[derive(Debug, Deserialize)]
pub struct LoggingClient {
    pub file: Artifact,
}

#[derive(Debug, Deserialize)]
pub struct RuntimeIndex(pub BTreeMap<String, BTreeMap<String, Vec<RuntimeEntry>>>);

#[derive(Debug, Deserialize)]
pub struct RuntimeEntry {
    pub manifest: Artifact,
}

#[derive(Debug, Deserialize)]
pub struct RuntimeManifest {
    pub files: BTreeMap<String, RuntimeFile>,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum RuntimeFile {
    Directory,
    File {
        downloads: FileDownloads,
        #[serde(default)]
        executable: bool,
    },
    Link {
        target: String,
    },
}

#[derive(Debug, Deserialize)]
pub struct FileDownloads {
    pub raw: Artifact,
}

pub fn platform_key() -> Option<&'static str> {
    platform_key_for(std::env::consts::OS, std::env::consts::ARCH)
}

pub fn platform_key_for(os: &str, arch: &str) -> Option<&'static str> {
    match (os, arch) {
        ("windows", "x86_64") => Some("windows-x64"),
        ("windows", "x86") => Some("windows-x86"),
        ("windows", "aarch64") => Some("windows-arm64"),
        ("linux", "x86_64") => Some("linux"),
        ("linux", "x86") => Some("linux-i386"),
        ("macos", "x86_64") => Some("mac-os"),
        ("macos", "aarch64") => Some("mac-os-arm64"),
        _ => None,
    }
}

pub fn parse<T: for<'de> Deserialize<'de>>(bytes: &[u8], what: &str) -> Result<T> {
    serde_json::from_slice(bytes).map_err(|error| Error::Manifest(format!("{what}: {error}")))
}
