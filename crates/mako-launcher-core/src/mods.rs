use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Category {
    PvpHud,
    Performance,
    Visual,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Source {
    Builtin,
    Peakstone,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct ModKey {
    pub source: Source,
    pub id: String,
}

#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq)]
pub struct CategoryInfo {
    pub id: Category,
    pub name: &'static str,
}

pub const CATEGORIES: &[CategoryInfo] = &[
    CategoryInfo {
        id: Category::PvpHud,
        name: "PvP HUD",
    },
    CategoryInfo {
        id: Category::Performance,
        name: "Performance",
    },
    CategoryInfo {
        id: Category::Visual,
        name: "Visual",
    },
];

#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq)]
pub struct Mod {
    pub id: &'static str,
    pub name: &'static str,
    pub description: &'static str,
    pub category: Category,
    pub source: Source,
    pub available: bool,
}

const fn planned(id: &'static str, name: &'static str, description: &'static str) -> Mod {
    Mod {
        id,
        name,
        description,
        category: Category::PvpHud,
        source: Source::Builtin,
        available: false,
    }
}

pub const MODS: &[Mod] = &[
    planned(
        "keystrokes",
        "Keystrokes",
        "Shows your movement keys and mouse buttons.",
    ),
    planned("cps", "CPS", "Shows your clicks per second."),
    planned("fps", "FPS", "Shows your frames per second."),
    planned(
        "armor_status",
        "Armor status",
        "Shows your armor and its durability.",
    ),
    planned(
        "potion_status",
        "Potion status",
        "Shows active potion effects and their time left.",
    ),
    planned(
        "coordinates",
        "Coordinates",
        "Shows your position and facing direction.",
    ),
    planned(
        "toggle_sprint",
        "Toggle sprint",
        "Press once to keep sprinting.",
    ),
];

pub fn usable(key: &ModKey) -> bool {
    MODS.iter()
        .any(|item| item.source == key.source && item.id == key.id && item.available)
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    #[test]
    fn catalogue_ids_are_unique_and_nothing_is_usable_yet() {
        let ids: HashSet<_> = MODS.iter().map(|item| item.id).collect();
        assert_eq!(ids.len(), MODS.len());
        let key = |source, id: &str| ModKey {
            source,
            id: id.into(),
        };
        assert!(MODS.iter().all(|item| !usable(&key(item.source, item.id))));
        assert!(!usable(&key(Source::Peakstone, "keystrokes")));
        assert!(!usable(&key(Source::Builtin, "reach")));
        assert_eq!(CATEGORIES.len(), 3);
        assert_eq!(
            serde_json::to_value(MODS[0]).ok(),
            Some(serde_json::json!({
                "id": "keystrokes",
                "name": "Keystrokes",
                "description": "Shows your movement keys and mouse buttons.",
                "category": "pvp_hud",
                "source": "builtin",
                "available": false,
            }))
        );
    }
}
