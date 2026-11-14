use crate::blocks::{
    ARROW, BOW, DIAMOND_SWORD, ENDER_PEARL, GLASS, GLOWSTONE, GOLDEN_APPLE, ICE, LEAVES, PLANKS,
    REDSTONE_BLOCK, REDSTONE_WIRE, SANDSTONE, STAINED_GLASS, STEAK, STONE, TALLGRASS, WOOL,
};
use crate::messages::KitPreset;

pub fn kit_hotbar(kit: KitPreset) -> [u16; 9] {
    match kit {
        KitPreset::PvPStandard => [
            DIAMOND_SWORD,
            ENDER_PEARL,
            STEAK,
            BOW,
            ARROW,
            GOLDEN_APPLE,
            STONE,
            0,
            0,
        ],
        KitPreset::Bridging => [WOOL, SANDSTONE, STONE, PLANKS, ICE, 0, 0, 0, 0],
        KitPreset::Parkour => [0, 0, 0, 0, 0, 0, 0, 0, 0],
        KitPreset::FpsStress => [
            GLASS,
            STAINED_GLASS,
            LEAVES,
            REDSTONE_BLOCK,
            REDSTONE_WIRE,
            GLOWSTONE,
            TALLGRASS,
            0,
            0,
        ],
    }
}

pub fn kit_from_wool(meta: u8) -> Option<KitPreset> {
    match meta {
        14 => Some(KitPreset::PvPStandard),
        4 => Some(KitPreset::Bridging),
        5 => Some(KitPreset::Parkour),
        3 => Some(KitPreset::FpsStress),
        _ => None,
    }
}
