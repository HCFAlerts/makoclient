use mako_world::ItemStack;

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
const DYES: [&str; 16] = [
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
const DYE_TEXTURES: [&str; 16] = [
    "dye_powder_black",
    "dye_powder_red",
    "dye_powder_green",
    "dye_powder_brown",
    "dye_powder_blue",
    "dye_powder_purple",
    "dye_powder_cyan",
    "dye_powder_silver",
    "dye_powder_gray",
    "dye_powder_pink",
    "dye_powder_lime",
    "dye_powder_yellow",
    "dye_powder_light_blue",
    "dye_powder_magenta",
    "dye_powder_orange",
    "dye_powder_white",
];
const SKULLS: [&str; 5] = [
    "skull.skeleton",
    "skull.wither",
    "skull.zombie",
    "skull.char",
    "skull.creeper",
];
const FISH_RAW: [(&str, &str); 4] = [
    ("fish.cod.raw", "fish_cod_raw"),
    ("fish.salmon.raw", "fish_salmon_raw"),
    ("fish.clownfish.raw", "fish_clownfish_raw"),
    ("fish.pufferfish.raw", "fish_pufferfish_raw"),
];
const FISH_COOKED: [(&str, &str); 2] = [
    ("fish.cod.cooked", "fish_cod_cooked"),
    ("fish.salmon.cooked", "fish_salmon_cooked"),
];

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
    pub texture: &'static str,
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

pub fn armor_slot(id: u16) -> Option<u8> {
    match id {
        298..=317 => Some(((id - 298) % 4) as u8),
        _ => None,
    }
}

pub fn is_damaged(stack: &ItemStack) -> bool {
    max_damage(stack.item) > 0 && stack.damage > 0
}

pub fn is_stackable(stack: &ItemStack) -> bool {
    max_stack(stack.item) > 1 && !is_damaged(stack)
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
        Naming::FishRaw => FISH_RAW[meta.min(3)].0.to_string(),
        Naming::FishCooked => FISH_COOKED[meta.min(1)].0.to_string(),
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

pub fn flat_texture(stack: &ItemStack) -> Option<&'static str> {
    let def = item_def(stack.item)?;
    let meta = usize::try_from(stack.damage).unwrap_or(0);
    Some(match def.naming {
        Naming::Coal if meta == 1 => "charcoal",
        Naming::FishRaw => FISH_RAW[meta.min(3)].1,
        Naming::FishCooked => FISH_COOKED[meta.min(1)].1,
        Naming::Dye => DYE_TEXTURES[meta & 15],
        Naming::Potion if stack.damage & 0x4000 != 0 => "potion_bottle_splash",
        _ => def.texture,
    })
}

pub fn flat_texture_names() -> Vec<&'static str> {
    let mut names: Vec<&'static str> = ITEMS.iter().map(|d| d.texture).collect();
    names.extend(DYE_TEXTURES);
    names.extend(FISH_RAW.iter().map(|f| f.1));
    names.extend(FISH_COOKED.iter().map(|f| f.1));
    names.extend([
        "charcoal",
        "potion_bottle_splash",
        "leather_helmet_overlay",
        "leather_chestplate_overlay",
        "leather_leggings_overlay",
        "leather_boots_overlay",
        "potion_overlay",
        "spawn_egg_overlay",
    ]);
    names.sort_unstable();
    names.dedup();
    names
}

pub fn overlay_texture(stack: &ItemStack) -> Option<&'static str> {
    match stack.item {
        298 => Some("leather_helmet_overlay"),
        299 => Some("leather_chestplate_overlay"),
        300 => Some("leather_leggings_overlay"),
        301 => Some("leather_boots_overlay"),
        373 => Some("potion_overlay"),
        383 => Some("spawn_egg_overlay"),
        _ => None,
    }
}

pub fn is_enchantable_glint(stack: &ItemStack) -> bool {
    !stack.enchantments.is_empty() || (stack.item == 322 && stack.damage > 0)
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

    fn stack(item: u16, damage: i16) -> ItemStack {
        ItemStack {
            item,
            count: 1,
            damage,
            enchantments: Vec::new(),
            tag_hash: 0,
            raw_tag: None,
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
            language_key(&stack(1, 3)).as_deref(),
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
}
