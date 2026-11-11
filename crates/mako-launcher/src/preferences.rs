use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::Path;

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};

use crate::update::Channel;

const MAX_CONFIG_BYTES: u64 = 65536;
pub const MAX_SERVERS: usize = 32;

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct Server {
    pub name: String,
    pub address: String,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(default)]
pub struct Preferences {
    pub player_name: String,
    pub vsync: bool,
    pub checker: bool,
    pub auto_update: bool,
    pub update_channel: Channel,
    pub servers: Vec<Server>,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            player_name: "MakoDev".into(),
            vsync: true,
            checker: false,
            auto_update: true,
            update_channel: Channel::Stable,
            servers: vec![Server {
                name: "Local test server".into(),
                address: "localhost:25570".into(),
            }],
        }
    }
}

impl Preferences {
    pub fn validate(&self) -> Result<()> {
        if !(3..=16).contains(&self.player_name.len())
            || !self
                .player_name
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || c == b'_')
        {
            bail!("Player name must use 3–16 letters, numbers or underscores.");
        }
        if self.servers.len() > MAX_SERVERS {
            bail!("You can save up to {MAX_SERVERS} servers.");
        }
        for server in &self.servers {
            if server.name.trim().is_empty()
                || server.name.chars().count() > 40
                || server.name.chars().any(char::is_control)
            {
                bail!("Server names must contain 1–40 characters.");
            }
            validate_address(&server.address)?;
        }
        Ok(())
    }
}

fn validate_address(address: &str) -> Result<()> {
    let (host, port) = match address.split_once(':') {
        Some((host, port)) => (host, Some(port)),
        None => (address, None),
    };
    if host.is_empty()
        || host.len() > 253
        || host.split('.').any(|part| {
            part.is_empty()
                || part.len() > 63
                || part.starts_with('-')
                || part.ends_with('-')
                || !part.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-')
        })
    {
        bail!("Enter a hostname or IPv4 address, optionally followed by :port.");
    }
    if let Some(port) = port
        && (port.parse::<u16>().ok().filter(|&p| p > 0).is_none()
            || !port.bytes().all(|c| c.is_ascii_digit()))
    {
        bail!("Server port must be a number from 1 to 65535.");
    }
    Ok(())
}

pub fn load(path: &Path) -> Result<Preferences> {
    let mut bytes = Vec::new();
    File::open(path)?
        .take(MAX_CONFIG_BYTES + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX_CONFIG_BYTES {
        bail!("Preferences file is too large.");
    }
    let preferences: Preferences =
        serde_json::from_slice(&bytes).context("Preferences file is not valid JSON.")?;
    preferences.validate()?;
    Ok(preferences)
}

pub fn save(path: &Path, preferences: &Preferences) -> Result<()> {
    preferences.validate()?;
    let bytes = serde_json::to_vec_pretty(preferences)?;
    if bytes.len() as u64 > MAX_CONFIG_BYTES {
        bail!("Preferences file is too large.");
    }
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).context("Could not create launcher preferences folder.")?;
    }
    let temporary = path.with_extension("tmp");
    let mut file = File::create(&temporary).context("Could not save launcher preferences.")?;
    file.write_all(&bytes)
        .and_then(|()| file.sync_all())
        .context("Could not save launcher preferences.")?;
    drop(file);
    fs::rename(temporary, path).context("Could not replace launcher preferences.")?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_invalid_names_and_oversized_server_lists() {
        let mut preferences = Preferences::default();
        for name in ["ab", "a name", "--help", "abcdefghijklmnopq", "Žralok"] {
            preferences.player_name = name.into();
            assert!(preferences.validate().is_err(), "{name}");
        }
        preferences.player_name = "Jan_1k".into();
        assert!(preferences.validate().is_ok());
        preferences.servers = vec![preferences.servers[0].clone(); MAX_SERVERS + 1];
        assert!(preferences.validate().is_err());
    }

    #[test]
    fn addresses_cannot_be_flags_urls_or_invalid_ports() {
        for address in [
            "",
            "--headless",
            "https://localhost",
            "a b",
            "a/b",
            "localhost:0",
            "localhost:65536",
            "localhost:",
            "localhost:+10",
            "::1",
            "a..b",
            "a:1:2",
        ] {
            assert!(validate_address(address).is_err(), "{address}");
        }
        for address in [
            "localhost",
            "localhost:25570",
            "127.0.0.1:1",
            "mc.example.com:65535",
        ] {
            assert!(validate_address(address).is_ok(), "{address}");
        }
    }

    #[test]
    fn preferences_round_trip_and_replace_without_accepting_corrupt_data() -> Result<()> {
        let directory =
            std::env::temp_dir().join(format!("mako-preferences-{}", std::process::id()));
        let path = directory.join("preferences.json");
        let mut preferences = Preferences::default();
        save(&path, &preferences)?;
        assert_eq!(load(&path)?, preferences);
        preferences.player_name = "Jan1k".into();
        save(&path, &preferences)?;
        assert_eq!(load(&path)?, preferences);
        let mut invalid = preferences.clone();
        invalid.player_name = "bad name".into();
        assert!(save(&path, &invalid).is_err());
        assert_eq!(load(&path)?, preferences);
        fs::write(&path, b"{")?;
        assert!(load(&path).is_err());
        fs::write(&path, vec![b' '; MAX_CONFIG_BYTES as usize + 1])?;
        assert!(load(&path).is_err());
        fs::remove_dir_all(directory)?;
        Ok(())
    }

    #[test]
    fn automatic_updates_default_on_and_persist() -> Result<()> {
        assert!(Preferences::default().auto_update);
        let old: Preferences = serde_json::from_str(r#"{"player_name":"Jan1k"}"#)?;
        assert!(old.auto_update);
        assert_eq!(old.update_channel, Channel::Stable);
        let beta: Preferences = serde_json::from_str(r#"{"update_channel":"experimental"}"#)?;
        assert_eq!(beta.update_channel, Channel::Experimental);
        assert!(serde_json::from_str::<Preferences>(r#"{"update_channel":"nightly"}"#).is_err());
        let directory =
            std::env::temp_dir().join(format!("mako-auto-update-{}", std::process::id()));
        let path = directory.join("preferences.json");
        let preferences = Preferences {
            auto_update: false,
            ..Preferences::default()
        };
        save(&path, &preferences)?;
        assert!(!load(&path)?.auto_update);
        fs::remove_dir_all(directory)?;
        Ok(())
    }
}
