use mako_world::tiles::MAX_PATTERNS;
use mako_world::{TileData, TileKind};

use crate::nbt::Nbt;

pub const MAX_TEXT_CHARS: usize = 64;

fn short(text: &str) -> String {
    text.chars().take(MAX_TEXT_CHARS).collect()
}

fn byte(nbt: &Nbt, key: &str) -> u8 {
    nbt.int(key).map_or(0, |v| v as u8)
}

pub fn from_nbt(kind: TileKind, nbt: &Nbt) -> TileData {
    match kind {
        TileKind::Skull => TileData::Skull {
            kind: byte(nbt, "SkullType"),
            rotation: byte(nbt, "Rot") & 15,
            owner: nbt
                .get("Owner")
                .and_then(|owner| owner.str("Name"))
                .map(short),
        },
        TileKind::Banner => TileData::Banner {
            base: byte(nbt, "Base") & 15,
            patterns: nbt
                .get("Patterns")
                .and_then(Nbt::as_list)
                .map(|list| {
                    list.iter()
                        .take(MAX_PATTERNS)
                        .filter_map(|entry| {
                            Some((short(entry.str("Pattern")?), byte(entry, "Color") & 15))
                        })
                        .collect()
                })
                .unwrap_or_default(),
        },
        TileKind::Beacon => TileData::Beacon {
            levels: nbt.int("Levels").unwrap_or(0).clamp(0, 4),
        },
        TileKind::Spawner => TileData::Spawner {
            mob: nbt.str("EntityId").map(short).unwrap_or_default(),
        },
        _ => TileData::None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn compound(entries: Vec<(&str, Nbt)>) -> Nbt {
        Nbt::Compound(
            entries
                .into_iter()
                .map(|(k, v)| (k.to_string(), v))
                .collect(),
        )
    }

    #[test]
    fn skull_reads_type_rotation_and_owner() {
        let nbt = compound(vec![
            ("SkullType", Nbt::Byte(3)),
            ("Rot", Nbt::Byte(21)),
            (
                "Owner",
                compound(vec![("Name", Nbt::String("Notch".into()))]),
            ),
        ]);
        assert_eq!(
            from_nbt(TileKind::Skull, &nbt),
            TileData::Skull {
                kind: 3,
                rotation: 5,
                owner: Some("Notch".into())
            }
        );
    }

    #[test]
    fn banner_reads_base_and_capped_patterns() {
        let pattern = |code: &str, color: i32| {
            compound(vec![
                ("Pattern", Nbt::String(code.into())),
                ("Color", Nbt::Int(color)),
            ])
        };
        let mut list: Vec<Nbt> = (0..40).map(|_| pattern("bs", 1)).collect();
        list.insert(0, compound(vec![("Color", Nbt::Int(1))]));
        let nbt = compound(vec![("Base", Nbt::Int(4)), ("Patterns", Nbt::List(list))]);
        let TileData::Banner { base, patterns } = from_nbt(TileKind::Banner, &nbt) else {
            panic!("expected a banner");
        };
        assert_eq!(base, 4);
        assert_eq!(patterns.len(), MAX_PATTERNS - 1);
        assert_eq!(patterns[0], ("bs".to_string(), 1));
    }

    #[test]
    fn beacon_spawner_and_missing_keys() {
        assert_eq!(
            from_nbt(TileKind::Beacon, &compound(vec![("Levels", Nbt::Int(9))])),
            TileData::Beacon { levels: 4 }
        );
        assert_eq!(
            from_nbt(
                TileKind::Spawner,
                &compound(vec![("EntityId", Nbt::String("Pig".into()))])
            ),
            TileData::Spawner { mob: "Pig".into() }
        );
        assert_eq!(
            from_nbt(TileKind::Banner, &compound(vec![])),
            TileData::Banner {
                base: 0,
                patterns: Vec::new()
            }
        );
        assert_eq!(from_nbt(TileKind::Chest, &compound(vec![])), TileData::None);
    }
}
