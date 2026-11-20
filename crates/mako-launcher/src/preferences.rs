use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::Path;

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};

use crate::account::DEV_BUILD;
use crate::mods::{self, ModKey};
use crate::update::Channel;
use crate::versions;

const MAX_CONFIG_BYTES: u64 = 65536;
pub const GRAPHICS_FAILURE_LIMIT: u8 = 2;

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum GraphicsApi {
    Dx12,
    Vulkan,
    Gl,
}

impl GraphicsApi {
    pub fn offered() -> &'static [Self] {
        if cfg!(windows) {
            &[Self::Dx12, Self::Vulkan]
        } else {
            &[Self::Vulkan, Self::Gl]
        }
    }

    pub fn flag(self) -> &'static str {
        match self {
            Self::Dx12 => "dx12",
            Self::Vulkan => "vulkan",
            Self::Gl => "gl",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ImportHint {
    #[default]
    Open,
    Dismissed,
    Imported,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(default)]
pub struct Preferences {
    pub player_name: String,
    pub vsync: bool,
    pub checker: bool,
    pub auto_update: bool,
    pub update_channel: Channel,
    pub game_version: String,
    pub enabled_mods: Vec<ModKey>,
    pub analytics: Option<bool>,
    pub crash_reports: bool,
    pub graphics_api: Option<GraphicsApi>,
    pub graphics_failures: u8,
    pub quick_setup_offered: bool,
    pub import_hint: ImportHint,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            player_name: "MakoDev".into(),
            vsync: true,
            checker: false,
            auto_update: true,
            update_channel: Channel::Stable,
            game_version: versions::DEFAULT.into(),
            enabled_mods: Vec::new(),
            analytics: None,
            crash_reports: true,
            graphics_api: None,
            graphics_failures: 0,
            quick_setup_offered: false,
            import_hint: ImportHint::Open,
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
        if versions::playable(&self.game_version).is_none() {
            bail!("Choose an available Minecraft version.");
        }
        for (index, key) in self.enabled_mods.iter().enumerate() {
            if !mods::usable(key) || self.enabled_mods[..index].contains(key) {
                bail!("Mods are not available yet.");
            }
        }
        if self
            .graphics_api
            .is_some_and(|api| !GraphicsApi::offered().contains(&api))
        {
            bail!("This graphics API is not available on this system.");
        }
        Ok(())
    }

    pub fn record_session(&mut self, failed: bool) -> bool {
        if self.graphics_api.is_none() {
            self.graphics_failures = 0;
            return false;
        }
        if !failed {
            self.graphics_failures = 0;
            return false;
        }
        self.graphics_failures = self.graphics_failures.saturating_add(1);
        if self.graphics_failures < GRAPHICS_FAILURE_LIMIT {
            return false;
        }
        self.graphics_api = None;
        self.graphics_failures = 0;
        true
    }

    pub fn keep_dev_only(&mut self, dev_build: bool) {
        if !dev_build {
            self.checker = false;
        }
    }

    fn settle(&mut self) {
        self.keep_dev_only(DEV_BUILD);
        if versions::playable(&self.game_version).is_none() {
            self.game_version = versions::DEFAULT.into();
        }
        let mut kept: Vec<ModKey> = Vec::new();
        for key in std::mem::take(&mut self.enabled_mods) {
            if mods::usable(&key) && !kept.contains(&key) {
                kept.push(key);
            }
        }
        self.enabled_mods = kept;
        if self
            .graphics_api
            .is_some_and(|api| !GraphicsApi::offered().contains(&api))
        {
            self.graphics_api = None;
        }
        if self.graphics_api.is_none() {
            self.graphics_failures = 0;
        }
    }
}
pub fn load(path: &Path) -> Result<Preferences> {
    let mut bytes = Vec::new();
    File::open(path)?
        .take(MAX_CONFIG_BYTES + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX_CONFIG_BYTES {
        bail!("Preferences file is too large.");
    }
    let mut preferences: Preferences =
        serde_json::from_slice(&bytes).context("Preferences file is not valid JSON.")?;
    preferences.settle();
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
    fn rejects_invalid_names_versions_and_mods() {
        let mut preferences = Preferences::default();
        for name in ["ab", "a name", "--help", "abcdefghijklmnopq", "Žralok"] {
            preferences.player_name = name.into();
            assert!(preferences.validate().is_err(), "{name}");
        }
        preferences.player_name = "Jan_1k".into();
        assert!(preferences.validate().is_ok());
        for version in ["1.21.11", "--connect", "", "1.8"] {
            preferences.game_version = version.into();
            assert!(preferences.validate().is_err(), "{version}");
        }
        preferences.game_version = "1.8.9".into();
        preferences.enabled_mods = vec![ModKey {
            source: mods::Source::Builtin,
            id: "keystrokes".into(),
        }];
        assert!(preferences.validate().is_err());
    }

    #[test]
    fn old_files_with_servers_still_load() -> Result<()> {
        let directory =
            std::env::temp_dir().join(format!("mako-old-servers-{}", std::process::id()));
        let path = directory.join("preferences.json");
        fs::create_dir_all(&directory)?;
        fs::write(
            &path,
            r#"{"player_name":"Jan1k","vsync":false,"servers":[{"name":"Local test server","address":"localhost:25570"},{"name":"x","address":"--bad"}]}"#,
        )?;
        let loaded = load(&path)?;
        assert_eq!(loaded.player_name, "Jan1k");
        assert!(!loaded.vsync);
        assert_eq!(loaded.game_version, "1.8.9");
        assert!(loaded.enabled_mods.is_empty());
        save(&path, &loaded)?;
        assert!(!fs::read_to_string(&path)?.contains("servers"));
        fs::remove_dir_all(directory)?;
        Ok(())
    }

    #[test]
    fn unknown_versions_and_mods_fall_back_on_load() -> Result<()> {
        let directory = std::env::temp_dir().join(format!("mako-settle-{}", std::process::id()));
        let path = directory.join("preferences.json");
        fs::create_dir_all(&directory)?;
        fs::write(
            &path,
            r#"{"game_version":"1.21.11","enabled_mods":[{"source":"peakstone","id":"x"},{"source":"builtin","id":"cps"}]}"#,
        )?;
        let loaded = load(&path)?;
        assert_eq!(loaded.game_version, "1.8.9");
        assert!(loaded.enabled_mods.is_empty());
        fs::write(
            &path,
            r#"{"enabled_mods":[{"source":"curseforge","id":"x"}]}"#,
        )?;
        assert!(load(&path).is_err());
        fs::remove_dir_all(directory)?;
        Ok(())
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

    #[test]
    fn checker_textures_are_dev_only() -> Result<()> {
        let mut normal = Preferences {
            checker: true,
            ..Preferences::default()
        };
        normal.keep_dev_only(false);
        assert!(!normal.checker);
        let mut dev = Preferences {
            checker: true,
            ..Preferences::default()
        };
        dev.keep_dev_only(true);
        assert!(dev.checker);
        let directory = std::env::temp_dir().join(format!("mako-checker-{}", std::process::id()));
        let path = directory.join("preferences.json");
        fs::create_dir_all(&directory)?;
        fs::write(&path, r#"{"player_name":"Jan1k","checker":true}"#)?;
        assert_eq!(load(&path)?.checker, DEV_BUILD);
        fs::remove_dir_all(directory)?;
        Ok(())
    }

    #[test]
    fn a_graphics_api_that_keeps_crashing_goes_back_to_automatic() {
        let api = GraphicsApi::offered()[0];
        let mut preferences = Preferences {
            graphics_api: Some(api),
            ..Preferences::default()
        };
        assert!(!preferences.record_session(true));
        assert!(!preferences.record_session(false));
        assert_eq!(preferences.graphics_failures, 0);
        assert!(!preferences.record_session(true));
        assert!(preferences.record_session(true));
        assert_eq!(preferences.graphics_api, None);
        assert_eq!(preferences.graphics_failures, 0);
        assert!(!preferences.record_session(true));
        assert_eq!(preferences.graphics_failures, 0);
    }

    #[test]
    fn graphics_apis_from_other_systems_fall_back_to_automatic() -> Result<()> {
        let foreign = if cfg!(windows) { "gl" } else { "dx12" };
        let mut preferences = Preferences {
            graphics_api: serde_json::from_str(&format!("\"{foreign}\""))?,
            ..Preferences::default()
        };
        assert!(preferences.validate().is_err());
        preferences.settle();
        assert_eq!(preferences.graphics_api, None);
        let old: Preferences = serde_json::from_str(r#"{"player_name":"Jan1k"}"#)?;
        assert_eq!(old.graphics_api, None);
        assert!(serde_json::from_str::<Preferences>(r#"{"graphics_api":"metal"}"#).is_err());
        Ok(())
    }

    #[test]
    fn privacy_choices_default_to_unasked_and_crash_reports_on() -> Result<()> {
        let defaults = Preferences::default();
        assert_eq!(defaults.analytics, None);
        assert!(defaults.crash_reports);
        let old: Preferences = serde_json::from_str(r#"{"player_name":"Jan1k"}"#)?;
        assert_eq!(old.analytics, None);
        assert!(old.crash_reports);
        let directory = std::env::temp_dir().join(format!("mako-privacy-{}", std::process::id()));
        let path = directory.join("preferences.json");
        for analytics in [Some(true), Some(false), None] {
            let preferences = Preferences {
                analytics,
                crash_reports: false,
                ..Preferences::default()
            };
            save(&path, &preferences)?;
            let loaded = load(&path)?;
            assert_eq!(loaded.analytics, analytics);
            assert!(!loaded.crash_reports);
        }
        fs::remove_dir_all(directory)?;
        Ok(())
    }

    #[test]
    fn import_hint_defaults_open_and_persists() -> Result<()> {
        let old: Preferences = serde_json::from_str(r#"{"player_name":"Jan1k"}"#)?;
        assert_eq!(old.import_hint, ImportHint::Open);
        assert!(serde_json::from_str::<Preferences>(r#"{"import_hint":"later"}"#).is_err());
        let directory =
            std::env::temp_dir().join(format!("mako-import-hint-{}", std::process::id()));
        let path = directory.join("preferences.json");
        for import_hint in [ImportHint::Dismissed, ImportHint::Imported] {
            let preferences = Preferences {
                import_hint,
                ..Preferences::default()
            };
            save(&path, &preferences)?;
            assert_eq!(load(&path)?.import_hint, import_hint);
        }
        assert!(fs::read_to_string(&path)?.contains(r#""import_hint": "imported""#));
        fs::remove_dir_all(directory)?;
        Ok(())
    }
}
