use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};
use crate::eula::{Acceptance, write_eula_file};
use crate::fsutil::write_atomic;
use crate::properties::Properties;
use crate::server::world_in_use;

const META_FILE: &str = "mako-world.json";
const PROPERTIES_FILE: &str = "server.properties";
pub const MAX_WORLDS: usize = 256;
pub const MAX_NAME_CHARS: usize = 64;
pub const MAX_SEED_CHARS: usize = 64;
const MAX_SLUG_CHARS: usize = 40;
const DEFAULT_NAME: &str = "New World";
const RESERVED: [&str; 22] = [
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
    "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum GameMode {
    Survival,
    Hardcore,
    Creative,
    Adventure,
}

impl GameMode {
    pub const ALL: [Self; 4] = [
        Self::Survival,
        Self::Hardcore,
        Self::Creative,
        Self::Adventure,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Survival => "Survival",
            Self::Hardcore => "Hardcore",
            Self::Creative => "Creative",
            Self::Adventure => "Adventure",
        }
    }

    fn number(self) -> &'static str {
        match self {
            Self::Survival | Self::Hardcore => "0",
            Self::Creative => "1",
            Self::Adventure => "2",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WorldType {
    Default,
    Flat,
    LargeBiomes,
    Amplified,
}

impl WorldType {
    pub const ALL: [Self; 4] = [
        Self::Default,
        Self::Flat,
        Self::LargeBiomes,
        Self::Amplified,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Default => "Default",
            Self::Flat => "Superflat",
            Self::LargeBiomes => "Large Biomes",
            Self::Amplified => "Amplified",
        }
    }

    fn server_value(self) -> &'static str {
        match self {
            Self::Default => "DEFAULT",
            Self::Flat => "FLAT",
            Self::LargeBiomes => "LARGEBIOMES",
            Self::Amplified => "AMPLIFIED",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewWorld {
    pub name: String,
    pub seed: String,
    pub mode: GameMode,
    pub world_type: WorldType,
    pub generate_structures: bool,
    pub allow_cheats: bool,
}

impl Default for NewWorld {
    fn default() -> Self {
        Self {
            name: DEFAULT_NAME.into(),
            seed: String::new(),
            mode: GameMode::Survival,
            world_type: WorldType::Default,
            generate_structures: true,
            allow_cheats: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorldInfo {
    #[serde(skip)]
    pub id: String,
    pub name: String,
    pub seed: String,
    pub mode: GameMode,
    pub world_type: WorldType,
    pub generate_structures: bool,
    pub allow_cheats: bool,
    pub created_ms: u64,
    pub last_played_ms: Option<u64>,
}

#[derive(Debug, Clone)]
pub struct WorldStore {
    root: PathBuf,
}

pub fn clean_name(name: &str) -> Result<String> {
    let name = name.trim();
    if name.chars().any(char::is_control) {
        return Err(Error::World(
            "The world name has invalid characters.".into(),
        ));
    }
    if name.chars().count() > MAX_NAME_CHARS {
        return Err(Error::World("The world name is too long.".into()));
    }
    Ok(if name.is_empty() {
        DEFAULT_NAME.into()
    } else {
        name.into()
    })
}

pub fn slug(name: &str) -> String {
    let mut slug: String = name
        .chars()
        .map(|c| {
            if c.is_control() || "<>:\"/\\|?*".contains(c) {
                '_'
            } else {
                c
            }
        })
        .take(MAX_SLUG_CHARS)
        .collect();
    while slug.ends_with(['.', ' ']) {
        slug.pop();
    }
    let slug = slug.trim_start().to_string();
    let stem = slug
        .split('.')
        .next()
        .unwrap_or_default()
        .to_ascii_uppercase();
    if slug.is_empty() || slug.starts_with('.') || RESERVED.contains(&stem.as_str()) {
        format!("_{slug}")
    } else {
        slug
    }
}

fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 80
        && !id.contains(['/', '\\', ':', '\0'])
        && id != "."
        && id != ".."
        && id.trim() == id
}

impl WorldStore {
    pub fn new(root: PathBuf) -> Self {
        Self { root }
    }

    pub fn world_dir(&self, id: &str) -> Result<PathBuf> {
        if !valid_id(id) {
            return Err(Error::World("That world does not exist.".into()));
        }
        let dir = self.root.join(id);
        if dir.join(META_FILE).is_file() {
            Ok(dir)
        } else {
            Err(Error::World("That world does not exist.".into()))
        }
    }

    fn read(&self, id: &str) -> Option<WorldInfo> {
        let bytes = std::fs::read(self.root.join(id).join(META_FILE)).ok()?;
        let mut info: WorldInfo = serde_json::from_slice(&bytes).ok()?;
        info.id = id.to_string();
        Some(info)
    }

    fn write(&self, info: &WorldInfo) -> Result<()> {
        let bytes = serde_json::to_vec_pretty(info).map_err(|e| Error::World(e.to_string()))?;
        write_atomic(&self.root.join(&info.id).join(META_FILE), &bytes)?;
        Ok(())
    }

    pub fn get(&self, id: &str) -> Result<WorldInfo> {
        self.world_dir(id)?;
        self.read(id)
            .ok_or_else(|| Error::World("The world data is damaged.".into()))
    }

    pub fn list(&self) -> Vec<WorldInfo> {
        let Ok(entries) = std::fs::read_dir(&self.root) else {
            return Vec::new();
        };
        let mut worlds: Vec<WorldInfo> = entries
            .flatten()
            .filter_map(|entry| {
                let id = entry.file_name().into_string().ok()?;
                valid_id(&id).then(|| self.read(&id)).flatten()
            })
            .collect();
        worlds.sort_by(|a, b| {
            let key = |w: &WorldInfo| w.last_played_ms.unwrap_or(w.created_ms);
            key(b).cmp(&key(a)).then_with(|| a.name.cmp(&b.name))
        });
        worlds.truncate(MAX_WORLDS);
        worlds
    }

    pub fn create(&self, new: &NewWorld, now_ms: u64) -> Result<WorldInfo> {
        let name = clean_name(&new.name)?;
        if self.list().len() >= MAX_WORLDS {
            return Err(Error::World("There are too many worlds.".into()));
        }
        let seed: String = new.seed.trim().chars().take(MAX_SEED_CHARS).collect();
        if seed.chars().any(char::is_control) {
            return Err(Error::World("The seed has invalid characters.".into()));
        }
        std::fs::create_dir_all(&self.root)?;
        let base = slug(&name);
        let mut id = base.clone();
        let mut counter = 1;
        loop {
            match std::fs::create_dir(self.root.join(&id)) {
                Ok(()) => break,
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
                    counter += 1;
                    id = format!("{base}-{counter}");
                }
                Err(error) => return Err(error.into()),
            }
        }
        let info = WorldInfo {
            id,
            name,
            seed,
            mode: new.mode,
            world_type: new.world_type,
            generate_structures: new.generate_structures,
            allow_cheats: new.allow_cheats,
            created_ms: now_ms,
            last_played_ms: None,
        };
        let written = self.write(&info).and_then(|()| {
            let mut properties = Properties::default();
            apply_world_settings(&mut properties, &info);
            properties.save(&self.root.join(&info.id).join(PROPERTIES_FILE))
        });
        if let Err(error) = written {
            let _ = std::fs::remove_dir_all(self.root.join(&info.id));
            return Err(error);
        }
        Ok(info)
    }

    fn ensure_idle(&self, id: &str) -> Result<()> {
        if world_in_use(&self.world_dir(id)?) {
            return Err(Error::World(
                "That world is still running. Wait until it has stopped.".into(),
            ));
        }
        Ok(())
    }

    pub fn rename(&self, id: &str, name: &str) -> Result<WorldInfo> {
        self.ensure_idle(id)?;
        let mut info = self.get(id)?;
        info.name = clean_name(name)?;
        self.write(&info)?;
        Ok(info)
    }

    pub fn delete(&self, id: &str) -> Result<()> {
        let dir = self.world_dir(id)?;
        self.ensure_idle(id)?;
        std::fs::remove_dir_all(dir)?;
        Ok(())
    }

    pub fn mark_played(&self, id: &str, now_ms: u64) -> Result<()> {
        let mut info = self.get(id)?;
        info.last_played_ms = Some(now_ms);
        self.write(&info)
    }

    pub fn prepare(&self, id: &str, port: u16, proof: &Acceptance) -> Result<(PathBuf, WorldInfo)> {
        let dir = self.world_dir(id)?;
        let info = self.get(id)?;
        let path = dir.join(PROPERTIES_FILE);
        let mut properties = Properties::load(&path);
        apply_world_settings_if_missing(&mut properties, &info);
        enforce_local_only(&mut properties, port);
        properties.save(&path)?;
        write_eula_file(&dir, proof)?;
        write_atomic(&dir.join("ops.json"), b"[]")?;
        Ok((dir, info))
    }
}

fn apply_world_settings(properties: &mut Properties, info: &WorldInfo) {
    let hardcore = info.mode == GameMode::Hardcore;
    properties.set("level-name", "world");
    properties.set("level-seed", &info.seed);
    properties.set("level-type", info.world_type.server_value());
    properties.set("gamemode", info.mode.number());
    properties.set("hardcore", if hardcore { "true" } else { "false" });
    properties.set("difficulty", if hardcore { "3" } else { "2" });
    properties.set(
        "generate-structures",
        if info.generate_structures {
            "true"
        } else {
            "false"
        },
    );
    properties.set("max-players", "8");
    properties.set("spawn-protection", "0");
    properties.set("allow-nether", "true");
    properties.set("view-distance", "10");
    properties.set("snooper-enabled", "false");
    properties.set("motd", &info.name);
}

fn apply_world_settings_if_missing(properties: &mut Properties, info: &WorldInfo) {
    if properties.get("level-name").is_none() {
        apply_world_settings(properties, info);
    }
}

fn enforce_local_only(properties: &mut Properties, port: u16) {
    properties.set("online-mode", "false");
    properties.set("server-ip", "127.0.0.1");
    properties.set("server-port", &port.to_string());
    properties.set("max-tick-time", "-1");
    properties.set("enable-query", "false");
    properties.set("enable-rcon", "false");
    properties.set("op-permission-level", "2");
    properties.set("level-name", "world");
}

#[cfg(test)]
mod tests;
