use crate::blocks::block_def;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SoundType {
    pub dig: &'static str,
    pub step: &'static str,
    pub place: &'static str,
    pub volume: f32,
    pub frequency: f32,
}

const fn kind(dig: &'static str, step: &'static str, volume: f32, frequency: f32) -> SoundType {
    SoundType {
        dig,
        step,
        place: dig,
        volume,
        frequency,
    }
}

pub const STONE: SoundType = kind("dig.stone", "step.stone", 1.0, 1.0);
pub const METAL: SoundType = kind("dig.stone", "step.stone", 1.0, 1.5);
pub const WOOD: SoundType = kind("dig.wood", "step.wood", 1.0, 1.0);
pub const GRAVEL: SoundType = kind("dig.gravel", "step.gravel", 1.0, 1.0);
pub const GRASS: SoundType = kind("dig.grass", "step.grass", 1.0, 1.0);
pub const SAND: SoundType = kind("dig.sand", "step.sand", 1.0, 1.0);
pub const CLOTH: SoundType = kind("dig.cloth", "step.cloth", 1.0, 1.0);
pub const SNOW: SoundType = kind("dig.snow", "step.snow", 1.0, 1.0);
pub const GLASS: SoundType = kind("dig.glass", "step.stone", 1.0, 1.0);
pub const LADDER: SoundType = kind("dig.wood", "step.ladder", 1.0, 1.0);
pub const SLIME: SoundType = kind("mob.slime.big", "mob.slime.small", 1.0, 1.0);
pub const ANVIL: SoundType = SoundType {
    dig: "dig.stone",
    step: "step.stone",
    place: "random.anvil_land",
    volume: 0.3,
    frequency: 1.0,
};

const SNOW_LAYER: u16 = 78;

pub fn is_snow_layer(id: u16) -> bool {
    id == SNOW_LAYER
}

pub fn sound_type(id: u16) -> Option<SoundType> {
    let name = block_def(id).name;
    Some(match name {
        "air" | "flowing_water" | "water" | "flowing_lava" | "lava" | "barrier" => return None,
        "grass" | "sapling" | "tallgrass" | "deadbush" | "yellow_flower" | "red_flower"
        | "brown_mushroom" | "red_mushroom" | "sponge" | "tnt" | "leaves" | "leaves2" | "vine"
        | "waterlily" | "wheat" | "carrots" | "potatoes" | "pumpkin_stem" | "melon_stem"
        | "reeds" | "nether_wart" | "double_plant" | "mycelium" | "hay_block" | "fire" => GRASS,
        "dirt" | "gravel" | "farmland" | "clay" => GRAVEL,
        "sand" | "soul_sand" => SAND,
        "wool" | "carpet" | "cactus" | "cake" => CLOTH,
        "snow" | "snow_layer" => SNOW,
        "glass" | "stained_glass" | "glass_pane" | "stained_glass_pane" | "ice" | "packed_ice"
        | "glowstone" | "redstone_lamp" | "lit_redstone_lamp" | "beacon" | "sea_lantern"
        | "end_portal_frame" | "portal" => GLASS,
        "ladder" => LADDER,
        "slime" => SLIME,
        "anvil" => ANVIL,
        "gold_block"
        | "iron_block"
        | "diamond_block"
        | "emerald_block"
        | "redstone_block"
        | "iron_door"
        | "iron_bars"
        | "cauldron"
        | "hopper"
        | "rail"
        | "golden_rail"
        | "detector_rail"
        | "activator_rail"
        | "command_block"
        | "mob_spawner"
        | "tripwire_hook"
        | "light_weighted_pressure_plate"
        | "heavy_weighted_pressure_plate"
        | "iron_trapdoor" => METAL,
        n if is_wood(n) => WOOD,
        _ => STONE,
    })
}

fn is_wood(name: &str) -> bool {
    matches!(
        name,
        "planks"
            | "log"
            | "log2"
            | "noteblock"
            | "bookshelf"
            | "chest"
            | "trapped_chest"
            | "crafting_table"
            | "jukebox"
            | "fence"
            | "fence_gate"
            | "wooden_door"
            | "trapdoor"
            | "standing_sign"
            | "wall_sign"
            | "wooden_pressure_plate"
            | "wooden_button"
            | "wooden_slab"
            | "double_wooden_slab"
            | "oak_stairs"
            | "spruce_stairs"
            | "birch_stairs"
            | "jungle_stairs"
            | "acacia_stairs"
            | "dark_oak_stairs"
            | "melon_block"
            | "pumpkin"
            | "lit_pumpkin"
            | "brown_mushroom_block"
            | "red_mushroom_block"
            | "torch"
            | "redstone_torch"
            | "unlit_redstone_torch"
            | "daylight_detector"
            | "daylight_detector_inverted"
            | "bed"
            | "cocoa"
            | "lever"
    ) || name.ends_with("_fence")
        || name.ends_with("_fence_gate")
        || name.ends_with("_door") && name != "iron_door"
}

#[cfg(test)]
mod tests {
    use super::*;

    fn by_name(name: &str) -> u16 {
        (0..256u16)
            .find(|&id| block_def(id).name == name)
            .unwrap_or_else(|| panic!("no block {name}"))
    }

    #[test]
    fn common_blocks_have_their_vanilla_sound_types() {
        let cases = [
            ("stone", STONE),
            ("grass", GRASS),
            ("dirt", GRAVEL),
            ("planks", WOOD),
            ("sand", SAND),
            ("wool", CLOTH),
            ("glass", GLASS),
            ("iron_block", METAL),
            ("snow", SNOW),
            ("ladder", LADDER),
            ("spruce_door", WOOD),
            ("acacia_fence", WOOD),
            ("iron_door", METAL),
            ("anvil", ANVIL),
            ("slime", SLIME),
            ("oak_stairs", WOOD),
            ("stone_stairs", STONE),
        ];
        for (name, expected) in cases {
            assert_eq!(sound_type(by_name(name)), Some(expected), "{name}");
        }
    }

    #[test]
    fn air_and_liquids_are_silent_and_unknown_ids_fall_back_to_stone() {
        for name in ["air", "water", "flowing_lava", "barrier"] {
            assert_eq!(sound_type(by_name(name)), None, "{name}");
        }
        assert_eq!(sound_type(4000), Some(STONE));
    }

    #[test]
    fn snow_layer_id_matches_the_block_table() {
        assert_eq!(by_name("snow_layer"), SNOW_LAYER);
        assert!(is_snow_layer(SNOW_LAYER));
    }

    #[test]
    fn metal_is_higher_pitched_and_anvil_is_quiet() {
        assert_eq!(METAL.frequency, 1.5);
        assert_eq!(ANVIL.volume, 0.3);
        assert_eq!(ANVIL.place, "random.anvil_land");
        assert_eq!(GLASS.dig, "dig.glass");
    }
}
