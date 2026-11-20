use std::path::PathBuf;

use mako_mods::{Placement, SettingValue};
use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Client {
    Lunar,
    Feather,
    Dawn,
    Badlion,
    Vanilla,
}

impl Client {
    pub const ALL: [Self; 5] = [
        Self::Lunar,
        Self::Feather,
        Self::Dawn,
        Self::Badlion,
        Self::Vanilla,
    ];

    pub const fn name(self) -> &'static str {
        match self {
            Self::Lunar => "Lunar Client",
            Self::Feather => "Feather Client",
            Self::Dawn => "Dawn",
            Self::Badlion => "Badlion Client",
            Self::Vanilla => "Minecraft",
        }
    }

    pub const fn id(self) -> &'static str {
        match self {
            Self::Lunar => "lunar",
            Self::Feather => "feather",
            Self::Dawn => "dawn",
            Self::Badlion => "badlion",
            Self::Vanilla => "vanilla",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|client| client.id() == id)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Support {
    Supported,
    NotSupportedYet,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Install {
    pub client: Client,
    pub game_dir: PathBuf,
    pub profile: Option<String>,
    pub minecraft_version: Option<String>,
    pub support: Support,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ModChange {
    pub id: &'static str,
    pub enabled: Option<bool>,
    pub placement: Option<Placement>,
    pub settings: Vec<(&'static str, SettingValue)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", content = "mod", rename_all = "snake_case")]
pub enum Reason {
    NoMakoMod,
    NoEquivalent,
    NotAllowed,
    NeedsCheck(&'static str),
    KeyCodesUnknown,
    KeyBindsSkipped,
    ReservedKey,
    NotSupportedYet,
    TooLarge,
    Unreadable,
    Refused,
    BadFormat,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Unmapped {
    pub item: String,
    pub reason: Reason,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ImportReport {
    pub client: Client,
    pub profile: Option<String>,
    pub minecraft_version: Option<String>,
    pub option_lines: Vec<String>,
    pub mod_changes: Vec<ModChange>,
    pub unmapped: Vec<Unmapped>,
}

impl ImportReport {
    pub(crate) fn new(install: &Install) -> Self {
        Self {
            client: install.client,
            profile: install.profile.clone(),
            minecraft_version: install.minecraft_version.clone(),
            option_lines: Vec::new(),
            mod_changes: Vec::new(),
            unmapped: Vec::new(),
        }
    }
}

pub(crate) fn note(item: &str, reason: Reason) -> Unmapped {
    Unmapped {
        item: item.to_string(),
        reason,
    }
}

pub(crate) fn change_for<'a>(
    changes: &'a mut Vec<ModChange>,
    id: &'static str,
) -> &'a mut ModChange {
    let index = match changes.iter().position(|change| change.id == id) {
        Some(index) => index,
        None => {
            changes.push(ModChange {
                id,
                enabled: None,
                placement: None,
                settings: Vec::new(),
            });
            changes.len() - 1
        }
    };
    &mut changes[index]
}
