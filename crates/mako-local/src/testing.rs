use std::collections::HashMap;
use std::io::Write;
use std::sync::Mutex;

use crate::error::{Error, Result};
use crate::fetch::{Fetch, sha1_hex};
use crate::manifest::{RUNTIME_INDEX_URL, VERSION_MANIFEST_URL};

pub const DETAILS_URL: &str = "https://piston-meta.mojang.com/v1/packages/aa/1.8.9.json";
pub const JAR_URL: &str = "https://piston-data.mojang.com/v1/objects/bb/server.jar";
pub const LOG_URL: &str = "https://piston-data.mojang.com/v1/objects/cc/log4j2_17-111.xml";
pub const RUNTIME_URL: &str = "https://piston-meta.mojang.com/v1/packages/dd/runtime.json";
pub const JAR: &[u8] = b"pretend server jar";
pub const LOG: &[u8] = b"<Configuration/>";
pub const PLATFORM: &str = "windows-x64";

#[derive(Default)]
pub struct FakeFetch {
    pub files: Mutex<HashMap<String, Vec<u8>>>,
    pub calls: Mutex<Vec<String>>,
}

impl FakeFetch {
    pub fn put(&self, url: &str, bytes: &[u8]) {
        if let Ok(mut files) = self.files.lock() {
            files.insert(url.into(), bytes.to_vec());
        }
    }

    pub fn calls(&self) -> Vec<String> {
        self.calls.lock().map(|c| c.clone()).unwrap_or_default()
    }

    pub fn clear_calls(&self) {
        if let Ok(mut calls) = self.calls.lock() {
            calls.clear();
        }
    }
}

impl Fetch for FakeFetch {
    fn fetch(&self, url: &str, sink: &mut dyn Write) -> Result<()> {
        if let Ok(mut calls) = self.calls.lock() {
            calls.push(url.into());
        }
        let bytes = self
            .files
            .lock()
            .ok()
            .and_then(|files| files.get(url).cloned())
            .ok_or_else(|| Error::Network(format!("no such file {url}")))?;
        sink.write_all(&bytes)?;
        Ok(())
    }
}

pub fn java_name() -> &'static str {
    if cfg!(windows) {
        "bin/java.exe"
    } else {
        "bin/java"
    }
}

pub fn artifact(url: &str, bytes: &[u8]) -> String {
    format!(
        "{{\"sha1\":\"{}\",\"size\":{},\"url\":\"{url}\"}}",
        sha1_hex(bytes),
        bytes.len()
    )
}

pub fn publish_version(fetch: &FakeFetch, details: &str) {
    let list = format!(
        "{{\"versions\":[{{\"id\":\"1.8.8\",\"url\":\"https://piston-meta.mojang.com/other.json\",\"sha1\":\"00\"}},{{\"id\":\"1.8.9\",\"url\":\"{DETAILS_URL}\",\"sha1\":\"{}\"}}]}}",
        sha1_hex(details.as_bytes())
    );
    fetch.put(VERSION_MANIFEST_URL, list.as_bytes());
    fetch.put(DETAILS_URL, details.as_bytes());
}

pub fn details_with(server_url: &str) -> String {
    format!(
        "{{\"id\":\"1.8.9\",\"downloads\":{{\"server\":{}}},\"logging\":{{\"client\":{{\"file\":{}}}}}}}",
        artifact(server_url, JAR),
        artifact(LOG_URL, LOG)
    )
}

pub fn official_world() -> FakeFetch {
    let fetch = FakeFetch::default();
    publish_version(&fetch, &details_with(JAR_URL));
    fetch.put(JAR_URL, JAR);
    fetch.put(LOG_URL, LOG);
    fetch
}

pub fn runtime_files() -> Vec<(String, Vec<u8>)> {
    vec![
        (java_name().to_string(), b"pretend java program".to_vec()),
        ("lib/rt.jar".to_string(), b"pretend class library".to_vec()),
        ("lib/empty.txt".to_string(), Vec::new()),
    ]
}

pub fn runtime_url(name: &str) -> String {
    format!(
        "https://piston-data.mojang.com/v1/objects/ee/{}",
        name.replace('/', "_")
    )
}

pub fn with_runtime(fetch: &FakeFetch, extra_entries: &str) {
    let mut entries = vec![
        "\"bin\":{\"type\":\"directory\"}".to_string(),
        "\"lib\":{\"type\":\"directory\"}".to_string(),
    ];
    for (name, bytes) in runtime_files() {
        let url = runtime_url(&name);
        fetch.put(&url, &bytes);
        entries.push(format!(
            "\"{name}\":{{\"type\":\"file\",\"executable\":true,\"downloads\":{{\"raw\":{}}}}}",
            artifact(&url, &bytes)
        ));
    }
    if !extra_entries.is_empty() {
        entries.push(extra_entries.to_string());
    }
    let manifest = format!("{{\"files\":{{{}}}}}", entries.join(","));
    fetch.put(RUNTIME_URL, manifest.as_bytes());
    let index = format!(
        "{{\"{PLATFORM}\":{{\"jre-legacy\":[{{\"manifest\":{}}}]}},\"linux\":{{\"jre-legacy\":[]}}}}",
        artifact(RUNTIME_URL, manifest.as_bytes())
    );
    fetch.put(RUNTIME_INDEX_URL, index.as_bytes());
}

pub fn temp_dir(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("mako-local-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::create_dir_all(&dir);
    dir
}
