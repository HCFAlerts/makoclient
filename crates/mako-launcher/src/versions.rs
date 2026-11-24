use serde::Serialize;

#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq)]
pub struct GameVersion {
    pub id: &'static str,
    pub name: &'static str,
    pub summary: &'static str,
    pub protocol: Option<i32>,
    pub available: bool,
}

pub const DEFAULT: &str = "1.8.9";

macro_rules! upcoming {
    ($id:literal) => {
        GameVersion {
            id: $id,
            name: concat!("Minecraft ", $id),
            summary: "",
            protocol: None,
            available: false,
        }
    };
}

pub const VERSIONS: &[GameVersion] = &[
    upcoming!("26.3"),
    upcoming!("26.2"),
    upcoming!("26.1.2"),
    upcoming!("26.1.1"),
    upcoming!("26.1"),
    GameVersion {
        id: "1.21.11",
        name: "Minecraft 1.21.11",
        summary: "Modern SMP",
        protocol: Some(774),
        available: false,
    },
    upcoming!("1.21.10"),
    upcoming!("1.21.9"),
    upcoming!("1.21.8"),
    upcoming!("1.21.7"),
    upcoming!("1.21.6"),
    upcoming!("1.21.5"),
    upcoming!("1.21.4"),
    upcoming!("1.21.3"),
    upcoming!("1.21.2"),
    upcoming!("1.21.1"),
    upcoming!("1.21"),
    upcoming!("1.20.6"),
    upcoming!("1.20.5"),
    upcoming!("1.20.4"),
    upcoming!("1.20.3"),
    upcoming!("1.20.2"),
    upcoming!("1.20.1"),
    upcoming!("1.20"),
    upcoming!("1.19.4"),
    upcoming!("1.19.3"),
    upcoming!("1.19.2"),
    upcoming!("1.19.1"),
    upcoming!("1.19"),
    upcoming!("1.18.2"),
    upcoming!("1.18.1"),
    upcoming!("1.18"),
    upcoming!("1.17.1"),
    upcoming!("1.17"),
    upcoming!("1.16.5"),
    upcoming!("1.16.4"),
    upcoming!("1.16.3"),
    upcoming!("1.16.2"),
    upcoming!("1.16.1"),
    upcoming!("1.16"),
    upcoming!("1.15.2"),
    upcoming!("1.15.1"),
    upcoming!("1.15"),
    upcoming!("1.14.4"),
    upcoming!("1.14.3"),
    upcoming!("1.14.2"),
    upcoming!("1.14.1"),
    upcoming!("1.14"),
    upcoming!("1.13.2"),
    upcoming!("1.13.1"),
    upcoming!("1.13"),
    upcoming!("1.12.2"),
    upcoming!("1.12.1"),
    upcoming!("1.12"),
    upcoming!("1.11.2"),
    upcoming!("1.11.1"),
    upcoming!("1.11"),
    upcoming!("1.10.2"),
    upcoming!("1.10.1"),
    upcoming!("1.10"),
    upcoming!("1.9.4"),
    upcoming!("1.9.3"),
    upcoming!("1.9.2"),
    upcoming!("1.9.1"),
    upcoming!("1.9"),
    GameVersion {
        id: "1.8.9",
        name: "Minecraft 1.8.9",
        summary: "Legacy PvP",
        protocol: Some(47),
        available: true,
    },
    upcoming!("1.8.8"),
    upcoming!("1.8.7"),
    upcoming!("1.8.6"),
    upcoming!("1.8.5"),
    upcoming!("1.8.4"),
    upcoming!("1.8.3"),
    upcoming!("1.8.2"),
    upcoming!("1.8.1"),
    upcoming!("1.8"),
    upcoming!("1.7.10"),
    upcoming!("1.7.9"),
    upcoming!("1.7.8"),
    upcoming!("1.7.7"),
    upcoming!("1.7.6"),
    upcoming!("1.7.5"),
    upcoming!("1.7.4"),
    upcoming!("1.7.3"),
    upcoming!("1.7.2"),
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
        assert_eq!(
            playable(DEFAULT).map(|version| version.protocol),
            Some(Some(47))
        );
        assert!(find("1.21.11").is_some());
        assert!(playable("1.21.11").is_none());
        assert_eq!(
            VERSIONS.iter().filter(|version| version.available).count(),
            1
        );
        assert!(find("1.8").is_some());
        assert!(playable("1.8").is_none());
        assert!(find("--help").is_none());
    }
}
