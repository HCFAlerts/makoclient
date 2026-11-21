use serde::Serialize;

#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq)]
pub struct GameVersion {
    pub id: &'static str,
    pub name: &'static str,
    pub summary: &'static str,
    pub protocol: i32,
    pub available: bool,
}

pub const DEFAULT: &str = "1.8.9";

pub const VERSIONS: &[GameVersion] = &[
    GameVersion {
        id: "1.8.9",
        name: "Minecraft 1.8.9",
        summary: "Legacy PvP",
        protocol: 47,
        available: true,
    },
    GameVersion {
        id: "1.21.11",
        name: "Minecraft 1.21.11",
        summary: "Modern SMP",
        protocol: 774,
        available: false,
    },
    GameVersion {
        id: "1.20.6",
        name: "Minecraft 1.20.6",
        summary: "Modern",
        protocol: 766,
        available: false,
    },
    GameVersion {
        id: "1.16.5",
        name: "Minecraft 1.16.5",
        summary: "Modern PvP",
        protocol: 754,
        available: false,
    },
    GameVersion {
        id: "1.12.2",
        name: "Minecraft 1.12.2",
        summary: "Classic",
        protocol: 340,
        available: false,
    },
    GameVersion {
        id: "1.7.10",
        name: "Minecraft 1.7.10",
        summary: "Old-school PvP",
        protocol: 5,
        available: false,
    },
];

pub fn find(id: &str) -> Option<&'static GameVersion> {
    VERSIONS.iter().find(|version| version.id == id)
}

pub fn playable(id: &str) -> Option<&'static GameVersion> {
    find(id).filter(|version| version.available)
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    #[test]
    fn registry_has_unique_ids_and_a_playable_default() {
        let ids: HashSet<_> = VERSIONS.iter().map(|version| version.id).collect();
        assert_eq!(ids.len(), VERSIONS.len());
        assert_eq!(playable(DEFAULT).map(|version| version.protocol), Some(47));
        assert!(find("1.21.11").is_some());
        assert!(playable("1.21.11").is_none());
        assert_eq!(
            VERSIONS.iter().filter(|version| version.available).count(),
            1
        );
        assert!(find("--help").is_none());
    }
}
