use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};

pub const SHOWN: usize = 3;
const PING_TIMEOUT: Duration = Duration::from_secs(3);
const MAX_ADDRESS: usize = 255;
const MAX_NAME: usize = 64;
const MAX_ICON: usize = 64 * 1024;
const ICON_PREFIX: &str = "data:image/png;base64,";
const DEFAULT_PORT: u16 = 25565;

#[derive(Deserialize)]
struct Entry {
    name: String,
    address: String,
    #[serde(default)]
    icon: Option<String>,
}

#[derive(Serialize, Clone, Debug, PartialEq, Eq)]
pub struct Saved {
    pub name: String,
    pub address: String,
    pub icon: Option<String>,
}

#[derive(Serialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Reach {
    pub online: i32,
    pub max: i32,
    pub latency_ms: u64,
}

pub fn game_config_dir() -> Option<PathBuf> {
    if let Some(dir) = std::env::var_os("MAKO_CONFIG_DIR").filter(|d| !d.is_empty()) {
        return Some(PathBuf::from(dir));
    }
    if cfg!(windows) {
        return std::env::var_os("APPDATA").map(|p| PathBuf::from(p).join("mako-client"));
    }
    let home = std::env::var_os("HOME").map(PathBuf::from);
    if cfg!(target_os = "macos") {
        return home.map(|h| h.join("Library/Application Support/mako-client"));
    }
    std::env::var_os("XDG_CONFIG_HOME")
        .filter(|d| !d.is_empty())
        .map(PathBuf::from)
        .or_else(|| home.map(|h| h.join(".config")))
        .map(|d| d.join("mako-client"))
}

pub fn load(dir: Option<&Path>) -> Vec<Saved> {
    let Some(text) = dir.and_then(|dir| std::fs::read_to_string(dir.join("servers.json")).ok())
    else {
        return Vec::new();
    };
    let Ok(entries) = serde_json::from_str::<Vec<Entry>>(&text) else {
        return Vec::new();
    };
    entries
        .into_iter()
        .filter(|entry| valid_address(&entry.address))
        .take(SHOWN)
        .map(|entry| Saved {
            name: entry.name.chars().take(MAX_NAME).collect(),
            address: entry.address,
            icon: entry.icon.filter(|icon| valid_icon(icon)),
        })
        .collect()
}

pub fn valid_address(address: &str) -> bool {
    !address.is_empty()
        && address.len() <= MAX_ADDRESS
        && !address.starts_with('-')
        && address
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | ':'))
        && split(address).is_ok()
}

fn valid_icon(icon: &str) -> bool {
    icon.len() <= MAX_ICON
        && icon.strip_prefix(ICON_PREFIX).is_some_and(|payload| {
            !payload.is_empty()
                && payload
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'/' | b'='))
        })
}

fn split(address: &str) -> Result<(&str, u16)> {
    let (host, port) = match address.rsplit_once(':') {
        Some((host, port)) => (host, port.parse().context("invalid port")?),
        None => (address, DEFAULT_PORT),
    };
    if host.is_empty() || host.contains(':') {
        bail!("invalid server address");
    }
    Ok((host, port))
}

pub fn ping(address: &str) -> Result<Reach> {
    if !valid_address(address) {
        bail!("invalid server address");
    }
    let (host, port) = split(address)?;
    let status = mako_protocol::status::ping(host, port, PING_TIMEOUT)
        .with_context(|| format!("{address} did not answer"))?;
    Ok(Reach {
        online: status.players.online,
        max: status.players.max,
        latency_ms: u64::try_from(status.latency.as_millis()).unwrap_or(u64::MAX),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_only_plain_addresses() {
        assert!(valid_address("mc.hypixel.net"));
        assert!(valid_address("127.0.0.1:25570"));
        assert!(!valid_address(""));
        assert!(!valid_address("--headless"));
        assert!(!valid_address("host:99999"));
        assert!(!valid_address("a b"));
        assert!(!valid_address("::1"));
        assert_eq!(split("example.org").ok(), Some(("example.org", 25565)));
    }

    #[test]
    fn loads_the_first_valid_servers_and_safe_icons() {
        let dir =
            std::env::temp_dir().join(format!("mako-launcher-servers-{}", std::process::id()));
        std::fs::create_dir_all(&dir).ok();
        std::fs::write(
            dir.join("servers.json"),
            r#"[
                {"name": "Bad", "address": "--connect"},
                {"name": "One", "address": "one.example", "icon": "data:image/png;base64,AAAA"},
                {"name": "Two", "address": "two.example:25570", "icon": "javascript:alert(1)"},
                {"name": "Three", "address": "three.example"},
                {"name": "Four", "address": "four.example"}
            ]"#,
        )
        .ok();
        let list = load(Some(&dir));
        std::fs::remove_dir_all(&dir).ok();
        assert_eq!(
            list.iter().map(|s| s.name.as_str()).collect::<Vec<_>>(),
            ["One", "Two", "Three"]
        );
        assert_eq!(list[0].icon.as_deref(), Some("data:image/png;base64,AAAA"));
        assert_eq!(list[1].icon, None);
        assert!(load(None).is_empty());
    }
}
