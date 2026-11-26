use mako_world::ItemStack;

use crate::block_keys::BLOCK_KEYS;
use crate::item_table::{BLOCK_ITEMS, ITEMS};

pub const DEFAULT_MAX_STACK: u8 = 64;

const COLORS: [&str; 16] = [
    "white",
    "orange",
    "magenta",
    "lightBlue",
    "yellow",
    "lime",
    "pink",
    "gray",
    "silver",
    "cyan",
    "purple",
    "blue",
    "brown",
    "green",
    "red",
    "black",
];
pub const DYES: [&str; 16] = [
    "black",
    "red",
    "green",
    "brown",
    "blue",
    "purple",
    "cyan",
    "silver",
    "gray",
    "pink",
    "lime",
    "yellow",
    "lightBlue",
    "magenta",
    "orange",
    "white",
];
const SKULLS: [&str; 5] = [
    "skull.skeleton",
    "skull.wither",
    "skull.zombie",
    "skull.char",
    "skull.creeper",
];
const FISH_RAW: [&str; 4] = [
    "fish.cod.raw",
    "fish.salmon.raw",
    "fish.clownfish.raw",
    "fish.pufferfish.raw",
];
const FISH_COOKED: [&str; 2] = ["fish.cod.cooked", "fish.salmon.cooked"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Naming {
    Plain,
    Multi(&'static [&'static str]),
    Multi3(&'static [&'static str]),
    Multi7(&'static [&'static str]),
    Color,
    Anvil,
    Quartz,
    Coal,
    GoldenApple,
    FishRaw,
    FishCooked,
    Dye,
    Potion,
    SpawnEgg,
    Skull,
    Banner,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ItemDef {
    pub id: u16,
    pub key: &'static str,
    pub max_stack: u8,
    pub max_damage: u16,
    pub naming: Naming,
}

pub fn item_def(id: u16) -> Option<&'static ItemDef> {
    ITEMS
        .binary_search_by_key(&id, |def| def.id)
        .ok()
        .map(|i| &ITEMS[i])
}

fn block_def(id: u16) -> Option<&'static (u16, &'static str, Naming)> {
    BLOCK_ITEMS
        .binary_search_by_key(&id, |def| def.0)
        .ok()
        .map(|i| &BLOCK_ITEMS[i])
}

pub fn is_known(id: u16) -> bool {
    item_def(id).is_some() || block_def(id).is_some()
}

pub fn is_block_item(id: u16) -> bool {
    id < 256
}

pub fn max_stack(id: u16) -> u8 {
    item_def(id).map_or(DEFAULT_MAX_STACK, |def| def.max_stack)
}

pub fn max_damage(id: u16) -> u16 {
    item_def(id).map_or(0, |def| def.max_damage)
}

pub fn has_subtypes(id: u16) -> bool {
    match id {
        263 | 322 | 349 | 350 | 351 | 373 | 383 | 397 | 425 => true,
        _ if id < 256 => block_def(id).is_some_and(|d| !matches!(d.2, Naming::Plain)),
        _ => false,
    }
}

fn block_damage(block: u16, meta: i16) -> i16 {
    if block == 38 {
        return meta & 15;
    }
    match block_def(block).map(|d| d.2) {
        Some(Naming::Color) => meta & 15,
        Some(Naming::Multi3(_)) => meta & 3,
        Some(Naming::Multi7(_)) => meta & 7,
        Some(Naming::Quartz) => meta.min(2),
        Some(Naming::Anvil) => (meta >> 2) & 3,
        Some(Naming::Multi(_)) => meta & 7,
        _ => 0,
    }
}

pub fn pick_block_item(block: u16, meta: u8) -> Option<(u16, i16)> {
    let meta = i16::from(meta);
    if let Some(special) = pick_special(block, meta) {
        return Some(special);
    }
    let (item, damage) = match block {
        0 | 8 | 9 | 10 | 11 | 34 | 36 | 51 | 90 | 119 => return None,
        16 => (263, 0),
        21 => (351, 4),
        56 => (264, 0),
        73 | 74 => (331, 0),
        129 => (388, 0),
        153 => (406, 0),
        60 | 62 => (3, 0),
        75 => (76, 0),
        43 => (44, meta & 7),
        125 => (126, meta & 7),
        181 => (182, meta & 7),
        _ => (block, block_damage(block, meta)),
    };
    Some((item, damage))
}

fn pick_special(block: u16, meta: i16) -> Option<(u16, i16)> {
    Some(match block {
        55 => (331, 0),
        26 => (355, 0),
        64 => (324, 0),
        71 => (330, 0),
        63 | 68 => (323, 0),
        92 => (354, 0),
        118 => (380, 0),
        117 => (379, 0),
        140 => (390, 0),
        93 | 94 => (356, 0),
        149 | 150 => (404, 0),
        59 => (295, 0),
        141 => (391, 0),
        142 => (392, 0),
        115 => (372, 0),
        132 => (287, 0),
        144 => (397, meta & 7),
        83 => (338, 0),
        104 => (361, 0),
        105 => (362, 0),
        127 => (351, 3),
        176 | 177 => (425, meta & 15),
        _ => return None,
    })
}

pub fn armor_slot(id: u16) -> Option<u8> {
    match id {
        298..=317 => Some(((id - 298) % 4) as u8),
        _ => None,
    }
}

pub fn armor_points(id: u16) -> u8 {
    const POINTS: [[u8; 4]; 5] = [
        [1, 3, 2, 1],
        [2, 5, 4, 1],
        [2, 6, 5, 2],
        [3, 8, 6, 3],
        [2, 5, 3, 1],
    ];
    match id {
        298..=317 => {
            let offset = usize::from(id - 298);
            POINTS[offset / 4][offset % 4]
        }
        _ => 0,
    }
}

pub fn container_item(id: u16) -> Option<u16> {
    match id {
        326 | 327 | 335 => Some(325),
        _ => None,
    }
}

pub fn is_damaged(stack: &ItemStack) -> bool {
    max_damage(stack.item) > 0 && stack.damage > 0
}

pub fn is_stackable(stack: &ItemStack) -> bool {
    max_stack(stack.item) > 1 && !is_damaged(stack)
}

pub fn block_language_key(block: u16) -> Option<String> {
    let key = match block {
        1 => "tile.stone.stone.name",
        6 => "tile.sapling.oak.name",
        19 => "tile.sponge.dry.name",
        64 | 193..=197 => "tile.doorWood.name",
        93 | 94 => "item.diode.name",
        117 => "item.brewingStand.name",
        139 => "tile.cobbleWall.normal.name",
        140 => "item.flowerPot.name",
        144 => "item.skull.skeleton.name",
        149 | 150 => "item.comparator.name",
        168 => "tile.prismarine.rough.name",
        176 | 177 => "item.banner.black.name",
        181 | 182 => "tile.stoneSlab2.red_sandstone.name",
        _ => {
            return BLOCK_KEYS
                .get(usize::from(block))
                .map(|key| format!("tile.{key}.name"));
        }
    };
    Some(key.to_owned())
}

pub fn language_key(stack: &ItemStack) -> Option<String> {
    let meta = usize::try_from(stack.damage).unwrap_or(0);
    if stack.item < 256 {
        let def = block_def(stack.item)?;
        let suffix = match def.2 {
            Naming::Plain => None,
            Naming::Multi(names) => names.get(meta).copied().map(str::to_string),
            Naming::Multi3(names) => names.get(meta & 3).copied().map(str::to_string),
            Naming::Multi7(names) => names.get(meta & 7).copied().map(str::to_string),
            Naming::Color => Some(COLORS[meta & 15].to_string()),
            Naming::Anvil => {
                Some(["intact", "slightlyDamaged", "veryDamaged"][(meta >> 2).min(2)].to_string())
            }
            Naming::Quartz => Some(["default", "chiseled", "lines"][meta.min(2)].to_string()),
            _ => None,
        };
        let mut key = format!("tile.{}", def.1);
        if let Some(suffix) = suffix {
            key.push('.');
            key.push_str(&suffix);
        }
        key.push_str(".name");
        return Some(key);
    }
    let def = item_def(stack.item)?;
    let key = match def.naming {
        Naming::Plain => def.key.to_string(),
        Naming::Coal => if meta == 1 { "charcoal" } else { "coal" }.to_string(),
        Naming::GoldenApple => "appleGold".to_string(),
        Naming::FishRaw => FISH_RAW[meta.min(3)].to_string(),
        Naming::FishCooked => FISH_COOKED[meta.min(1)].to_string(),
        Naming::Dye => format!("dyePowder.{}", DYES[meta & 15]),
        Naming::Skull => SKULLS[meta.min(4)].to_string(),
        Naming::Banner => format!("banner.{}", DYES[meta & 15]),
        Naming::Potion => {
            if meta == 0 {
                "emptyPotion".to_string()
            } else {
                "potion".to_string()
            }
        }
        Naming::SpawnEgg => "monsterPlacer".to_string(),
        _ => def.key.to_string(),
    };
    Some(format!("item.{key}.name"))
}

pub fn same_item(a: &ItemStack, b: &ItemStack) -> bool {
    a.item == b.item && a.damage == b.damage
}

pub fn tags_equal(a: &ItemStack, b: &ItemStack) -> bool {
    a.tag_hash == b.tag_hash
}

pub fn can_merge(onto: &ItemStack, stack: &ItemStack) -> bool {
    onto.item == stack.item
        && (!has_subtypes(stack.item) || onto.damage == stack.damage)
        && tags_equal(onto, stack)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn block_names_use_the_keys_the_language_file_has() {
        for (block, key) in [
            (1, "tile.stone.stone.name"),
            (3, "tile.dirt.name"),
            (6, "tile.sapling.oak.name"),
            (64, "tile.doorWood.name"),
            (71, "tile.doorIron.name"),
            (139, "tile.cobbleWall.normal.name"),
            (168, "tile.prismarine.rough.name"),
            (197, "tile.doorWood.name"),
        ] {
            assert_eq!(block_language_key(block).as_deref(), Some(key), "{block}");
        }
        assert_eq!(block_language_key(198), None);
    }

    fn stack(item: u16, damage: i16) -> ItemStack {
        ItemStack {
            item,
            count: 1,
            damage,
            enchantments: Vec::new(),
            tag_hash: 0,
            raw_tag: None,
            dye: None,
            skull_owner: None,
        }
    }

    #[test]
    fn tables_are_sorted_for_binary_search() {
        assert!(ITEMS.windows(2).all(|w| w[0].id < w[1].id));
        assert!(BLOCK_ITEMS.windows(2).all(|w| w[0].0 < w[1].0));
    }

    #[test]
    fn limits_match_the_game() {
        assert_eq!(max_stack(1), 64);
        assert_eq!(max_stack(267), 1);
        assert_eq!(max_stack(332), 16);
        assert_eq!(max_stack(368), 16);
        assert_eq!(max_stack(373), 1);
        assert_eq!(max_damage(276), 1561);
        assert_eq!(max_damage(298), 55);
        assert_eq!(armor_slot(306), Some(0));
        assert_eq!(armor_slot(309), Some(3));
        assert_eq!(armor_slot(318), None);
    }

    #[test]
    fn armor_points_follow_the_material_tables() {
        let sum = |first: u16| (first..first + 4).map(armor_points).sum::<u8>();
        assert_eq!(sum(298), 7);
        assert_eq!(sum(302), 12);
        assert_eq!(sum(306), 15);
        assert_eq!(sum(310), 20);
        assert_eq!(sum(314), 11);
        assert_eq!(armor_points(311), 8);
        assert_eq!(armor_points(317), 1);
        assert_eq!(armor_points(297), 0);
        assert_eq!(armor_points(318), 0);
    }

    #[test]
    fn names_follow_metadata() {
        assert_eq!(
            language_key(&stack(35, 14)).as_deref(),
            Some("tile.cloth.red.name")
        );
        assert_eq!(
            language_key(&stack(351, 4)).as_deref(),
            Some("item.dyePowder.blue.name")
        );
        assert_eq!(
            language_key(&stack(1, 4)).as_deref(),
            Some("tile.stone.dioriteSmooth.name")
        );
        assert_eq!(
            language_key(&stack(267, 0)).as_deref(),
            Some("item.swordIron.name")
        );
        assert_eq!(
            language_key(&stack(263, 1)).as_deref(),
            Some("item.charcoal.name")
        );
    }

    #[test]
    fn merging_respects_subtypes() {
        assert!(can_merge(&stack(35, 1), &stack(35, 1)));
        assert!(!can_merge(&stack(35, 1), &stack(35, 2)));
        assert!(can_merge(&stack(260, 0), &stack(260, 5)));
    }

    #[test]
    fn pick_block_maps_blocks_to_items() {
        assert_eq!(pick_block_item(1, 0), Some((1, 0)));
        assert_eq!(pick_block_item(1, 3), Some((1, 3)));
        assert_eq!(pick_block_item(35, 5), Some((35, 5)));
        assert_eq!(pick_block_item(35, 14), Some((35, 14)));
        assert_eq!(pick_block_item(5, 2), Some((5, 2)));
        assert_eq!(pick_block_item(17, 3), Some((17, 3)));
        assert_eq!(pick_block_item(44, 7), Some((44, 7)));
        assert_eq!(pick_block_item(43, 7), Some((44, 7)));
        assert_eq!(pick_block_item(125, 1), Some((126, 1)));
        assert_eq!(pick_block_item(55, 0), Some((331, 0)));
        assert_eq!(pick_block_item(26, 0), Some((355, 0)));
        assert_eq!(pick_block_item(64, 0), Some((324, 0)));
        assert_eq!(pick_block_item(71, 0), Some((330, 0)));
        assert_eq!(pick_block_item(63, 0), Some((323, 0)));
        assert_eq!(pick_block_item(68, 0), Some((323, 0)));
        assert_eq!(pick_block_item(92, 0), Some((354, 0)));
        assert_eq!(pick_block_item(118, 0), Some((380, 0)));
        assert_eq!(pick_block_item(117, 0), Some((379, 0)));
        assert_eq!(pick_block_item(140, 0), Some((390, 0)));
        assert_eq!(pick_block_item(93, 0), Some((356, 0)));
        assert_eq!(pick_block_item(94, 0), Some((356, 0)));
        assert_eq!(pick_block_item(149, 0), Some((404, 0)));
        assert_eq!(pick_block_item(150, 0), Some((404, 0)));
        assert_eq!(pick_block_item(59, 7), Some((295, 0)));
        assert_eq!(pick_block_item(141, 0), Some((391, 0)));
        assert_eq!(pick_block_item(142, 0), Some((392, 0)));
        assert_eq!(pick_block_item(115, 0), Some((372, 0)));
        assert_eq!(pick_block_item(132, 0), Some((287, 0)));
        assert_eq!(pick_block_item(144, 1), Some((397, 1)));
        assert_eq!(pick_block_item(83, 0), Some((338, 0)));
        assert_eq!(pick_block_item(127, 0), Some((351, 3)));
        assert_eq!(pick_block_item(16, 0), Some((263, 0)));
        assert_eq!(pick_block_item(21, 0), Some((351, 4)));
        assert_eq!(pick_block_item(56, 0), Some((264, 0)));
        assert_eq!(pick_block_item(73, 0), Some((331, 0)));
        assert_eq!(pick_block_item(129, 0), Some((388, 0)));
        assert_eq!(pick_block_item(153, 0), Some((406, 0)));
        assert_eq!(pick_block_item(0, 0), None);
        assert_eq!(pick_block_item(8, 0), None);
    }
}
