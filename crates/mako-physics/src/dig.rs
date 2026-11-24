use mako_world::{ItemStack, Medium, World};

use crate::combat::{Point, eye_medium};

const PICKAXE: u8 = 1;
const AXE: u8 = 2;
const SHOVEL: u8 = 4;

const ANY_TOOL: i8 = -1;
const NEEDS_SHOVEL: i8 = -2;
const NEEDS_BLADE: i8 = -3;

#[derive(Debug, Clone, Copy)]
struct Props {
    hardness: f32,
    known: bool,
    effective: u8,
    harvest: i8,
    sword: f32,
    shears: f32,
}

const UNKNOWN: Props = Props {
    hardness: 0.0,
    known: false,
    effective: 0,
    harvest: ANY_TOOL,
    sword: 1.0,
    shears: 1.0,
};

const SWORD_SOFT: f32 = 1.5;
const BLADE_WEB: f32 = 15.0;
const SHEARS_LEAVES: f32 = 15.0;
const SHEARS_WOOL: f32 = 5.0;

const fn fill(table: &mut [Props; 256], ids: &[u16], props: Props) {
    let mut i = 0;
    while i < ids.len() {
        table[ids[i] as usize] = props;
        i += 1;
    }
}

const fn block(hardness: f32) -> Props {
    Props {
        hardness,
        known: true,
        ..UNKNOWN
    }
}

const fn pickaxe(hardness: f32, level: i8) -> Props {
    Props {
        effective: PICKAXE,
        harvest: level,
        ..block(hardness)
    }
}

const fn tool_class(hardness: f32, class: u8) -> Props {
    Props {
        effective: class,
        ..block(hardness)
    }
}

const fn build_props() -> [Props; 256] {
    let mut t = [UNKNOWN; 256];
    let soft = Props {
        sword: SWORD_SOFT,
        ..block(0.0)
    };
    fill(&mut t, &[6, 31, 32, 37, 38, 39, 40], soft);
    fill(&mut t, &[46, 50, 76], block(0.0));
    fill(&mut t, &[7], pickaxe(-1.0, 0));
    fill(&mut t, &[1, 98], pickaxe(1.5, 0));
    fill(&mut t, &[4, 43, 44, 45, 48, 112], pickaxe(2.0, 0));
    fill(&mut t, &[5, 17, 126, 85, 107], tool_class(2.0, AXE));
    fill(&mut t, &[2, 82, 13], tool_class(0.6, SHOVEL));
    fill(&mut t, &[3, 12, 88], tool_class(0.5, SHOVEL));
    fill(&mut t, &[79, 174], tool_class(0.5, PICKAXE));
    fill(&mut t, &[170], block(0.5));
    fill(&mut t, &[19], block(0.6));
    fill(&mut t, &[14, 41], pickaxe(3.0, 2));
    fill(&mut t, &[15, 21, 22], pickaxe(3.0, 1));
    fill(&mut t, &[16, 121], pickaxe(3.0, 0));
    fill(&mut t, &[56, 73], pickaxe(3.0, 2));
    let leaves = Props {
        sword: SWORD_SOFT,
        shears: SHEARS_LEAVES,
        ..block(0.2)
    };
    fill(&mut t, &[18, 161], leaves);
    fill(&mut t, &[20, 89], block(0.3));
    fill(&mut t, &[24], pickaxe(0.8, 0));
    fill(&mut t, &[25], tool_class(0.8, AXE));
    let wool = Props {
        shears: SHEARS_WOOL,
        ..block(0.8)
    };
    fill(&mut t, &[35], wool);
    let web = Props {
        harvest: NEEDS_BLADE,
        sword: BLADE_WEB,
        shears: BLADE_WEB,
        ..block(4.0)
    };
    fill(&mut t, &[30], web);
    fill(&mut t, &[42], pickaxe(5.0, 1));
    fill(&mut t, &[57, 133], pickaxe(5.0, 2));
    fill(&mut t, &[47], tool_class(1.5, AXE));
    fill(&mut t, &[49], pickaxe(50.0, 3));
    fill(&mut t, &[58], tool_class(2.5, AXE));
    fill(&mut t, &[61], pickaxe(3.5, 0));
    let snow = Props {
        harvest: NEEDS_SHOVEL,
        effective: SHOVEL,
        ..block(0.0)
    };
    fill(
        &mut t,
        &[78],
        Props {
            hardness: 0.1,
            ..snow
        },
    );
    fill(
        &mut t,
        &[80],
        Props {
            hardness: 0.2,
            ..snow
        },
    );
    let gourd = Props {
        effective: AXE,
        sword: SWORD_SOFT,
        ..block(1.0)
    };
    fill(&mut t, &[86, 91, 103], gourd);
    fill(&mut t, &[87], pickaxe(0.4, 0));
    fill(&mut t, &[159, 172], pickaxe(1.25, 0));
    fill(
        &mut t,
        &[51, 55, 75, 93, 94, 131, 132, 140, 149, 150, 165],
        block(0.0),
    );
    let vegetation = Props {
        sword: SWORD_SOFT,
        ..block(0.0)
    };
    fill(
        &mut t,
        &[59, 83, 104, 105, 111, 115, 141, 142, 175],
        vegetation,
    );
    let climbing = Props {
        sword: SWORD_SOFT,
        ..tool_class(0.2, AXE)
    };
    fill(&mut t, &[106, 127], climbing);
    fill(&mut t, &[99, 100, 151, 178], tool_class(0.2, AXE));
    fill(&mut t, &[65], tool_class(0.4, AXE));
    fill(&mut t, &[72], tool_class(0.5, AXE));
    fill(&mut t, &[63, 68, 176, 177], tool_class(1.0, AXE));
    fill(
        &mut t,
        &[
            53, 84, 125, 134, 135, 136, 162, 163, 164, 183, 184, 185, 186, 187, 188, 189, 190, 191,
            192,
        ],
        tool_class(2.0, AXE),
    );
    fill(&mut t, &[54, 146], tool_class(2.5, AXE));
    fill(
        &mut t,
        &[64, 96, 193, 194, 195, 196, 197],
        tool_class(3.0, AXE),
    );
    fill(&mut t, &[60, 110], tool_class(0.6, SHOVEL));
    fill(&mut t, &[27, 28, 66, 157], tool_class(0.7, PICKAXE));
    fill(&mut t, &[26], block(0.2));
    fill(&mut t, &[29, 33, 34, 69, 77, 92, 143], block(0.5));
    fill(&mut t, &[95, 102, 123, 124, 160, 169], block(0.3));
    fill(&mut t, &[81], block(0.4));
    fill(&mut t, &[97], block(0.75));
    fill(&mut t, &[144], block(1.0));
    fill(&mut t, &[171], block(0.1));
    fill(&mut t, &[122, 138], block(3.0));
    fill(&mut t, &[36, 90, 119, 120, 137, 166], block(-1.0));
    fill(&mut t, &[70, 117, 147, 148], pickaxe(0.5, 0));
    fill(&mut t, &[128, 155, 156, 179, 180], pickaxe(0.8, 0));
    fill(&mut t, &[109, 168], pickaxe(1.5, 0));
    fill(
        &mut t,
        &[67, 108, 113, 114, 118, 139, 181, 182],
        pickaxe(2.0, 0),
    );
    fill(&mut t, &[153, 154], pickaxe(3.0, 0));
    fill(&mut t, &[23, 62, 158], pickaxe(3.5, 0));
    fill(
        &mut t,
        &[52, 71, 101, 116, 145, 152, 167, 173],
        pickaxe(5.0, 0),
    );
    fill(&mut t, &[130], pickaxe(22.5, 0));
    fill(&mut t, &[74, 129], pickaxe(3.0, 2));
    t
}

static PROPS: [Props; 256] = build_props();

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Class {
    Pickaxe,
    Axe,
    Shovel,
    Sword,
    Shears,
}

#[derive(Debug, Clone, Copy)]
struct Tool {
    class: Class,
    speed: f32,
    level: i8,
}

const TIER_WOOD: (f32, i8) = (2.0, 0);
const TIER_STONE: (f32, i8) = (4.0, 1);
const TIER_IRON: (f32, i8) = (6.0, 2);
const TIER_DIAMOND: (f32, i8) = (8.0, 3);
const TIER_GOLD: (f32, i8) = (12.0, 0);

const fn tool(class: Class, tier: (f32, i8)) -> Option<Tool> {
    Some(Tool {
        class,
        speed: tier.0,
        level: tier.1,
    })
}

const ITEM_SHEARS: u16 = 359;

fn tool_of(item: u16) -> Option<Tool> {
    match item {
        256 => tool(Class::Shovel, TIER_IRON),
        257 => tool(Class::Pickaxe, TIER_IRON),
        258 => tool(Class::Axe, TIER_IRON),
        267 => tool(Class::Sword, TIER_IRON),
        268 => tool(Class::Sword, TIER_WOOD),
        269 => tool(Class::Shovel, TIER_WOOD),
        270 => tool(Class::Pickaxe, TIER_WOOD),
        271 => tool(Class::Axe, TIER_WOOD),
        272 => tool(Class::Sword, TIER_STONE),
        273 => tool(Class::Shovel, TIER_STONE),
        274 => tool(Class::Pickaxe, TIER_STONE),
        275 => tool(Class::Axe, TIER_STONE),
        276 => tool(Class::Sword, TIER_DIAMOND),
        277 => tool(Class::Shovel, TIER_DIAMOND),
        278 => tool(Class::Pickaxe, TIER_DIAMOND),
        279 => tool(Class::Axe, TIER_DIAMOND),
        283 => tool(Class::Sword, TIER_GOLD),
        284 => tool(Class::Shovel, TIER_GOLD),
        285 => tool(Class::Pickaxe, TIER_GOLD),
        286 => tool(Class::Axe, TIER_GOLD),
        ITEM_SHEARS => tool(Class::Shears, (1.0, 0)),
        _ => None,
    }
}

const fn damageable(item: u16) -> bool {
    matches!(item, 256..=259 | 261 | 267..=279 | 283..=286 | 290..=294 | 298..=317 | 346 | 359 | 398)
}

pub fn same_held_item(a: Option<&ItemStack>, b: Option<&ItemStack>) -> bool {
    match (a, b) {
        (None, None) => true,
        (Some(a), Some(b)) => {
            a.item == b.item
                && a.tag_hash == b.tag_hash
                && (damageable(a.item) || a.damage == b.damage)
        }
        _ => false,
    }
}

pub fn crack_stage(progress: f32) -> Option<u8> {
    let stage = (progress * 10.0) as i32 - 1;
    u8::try_from(stage).ok().filter(|stage| *stage <= 9)
}

pub fn can_harvest_with(tool: Option<u16>, id: u16) -> bool {
    PROPS
        .get(usize::from(id))
        .is_some_and(|props| can_harvest(tool.and_then(tool_of), props))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ToolHint {
    pub item: u16,
    pub required: bool,
}

const ITEM_WOODEN_SHOVEL: u16 = 269;
const ITEM_WOODEN_AXE: u16 = 271;
const PICKAXE_BY_LEVEL: [u16; 4] = [270, 274, 257, 278];

pub fn tool_hint(id: u16) -> Option<ToolHint> {
    let props = PROPS.get(usize::from(id)).filter(|props| props.known)?;
    let required = |item| {
        Some(ToolHint {
            item,
            required: true,
        })
    };
    let faster = |item| {
        Some(ToolHint {
            item,
            required: false,
        })
    };
    match props.harvest {
        NEEDS_SHOVEL => return required(ITEM_WOODEN_SHOVEL),
        NEEDS_BLADE => return required(ITEM_SHEARS),
        ANY_TOOL => {}
        level => {
            let index = usize::try_from(level).ok()?;
            return required(*PICKAXE_BY_LEVEL.get(index)?);
        }
    }
    if props.effective & PICKAXE != 0 {
        faster(PICKAXE_BY_LEVEL[0])
    } else if props.effective & AXE != 0 {
        faster(ITEM_WOODEN_AXE)
    } else if props.effective & SHOVEL != 0 {
        faster(ITEM_WOODEN_SHOVEL)
    } else if props.shears > 1.0 {
        faster(ITEM_SHEARS)
    } else {
        None
    }
}

pub fn hardness(id: u16) -> Option<f32> {
    PROPS
        .get(usize::from(id))
        .filter(|props| props.known)
        .map(|props| props.hardness)
}

pub fn is_sword(item: u16) -> bool {
    matches!(
        tool_of(item),
        Some(Tool {
            class: Class::Sword,
            ..
        })
    )
}

pub fn unbroken_wear(amount: i16, unbreaking: i16, mut below: impl FnMut(u32) -> u32) -> i16 {
    if unbreaking <= 0 {
        return amount;
    }
    let odds = u32::from(unbreaking.unsigned_abs()) + 1;
    (0..amount.max(0)).filter(|_| below(odds) == 0).count() as i16
}

pub fn tool_wear(item: u16) -> u16 {
    match tool_of(item) {
        Some(Tool {
            class: Class::Sword,
            ..
        }) => 2,
        Some(_) => 1,
        None => 0,
    }
}

pub fn is_diggable(id: u16) -> bool {
    PROPS.get(usize::from(id)).is_some_and(|p| p.known)
}

fn eye_in_water(world: &World, eye: Point) -> bool {
    eye_medium(world, eye) == Medium::Water
}

const EFFECT_HASTE: u8 = 3;
const EFFECT_MINING_FATIGUE: u8 = 4;
const ENCHANTMENT_AQUA_AFFINITY: i16 = 6;
const ENCHANTMENT_EFFICIENCY: i16 = 32;
const TOOL_DIVISOR: f32 = 30.0;
const NO_TOOL_DIVISOR: f32 = 100.0;
const EFFECT_STEP: f32 = 0.2;

fn tool_speed(held: Option<Tool>, props: &Props) -> f32 {
    let Some(held) = held else {
        return 1.0;
    };
    match held.class {
        Class::Pickaxe if props.effective & PICKAXE != 0 => held.speed,
        Class::Axe if props.effective & AXE != 0 => held.speed,
        Class::Shovel if props.effective & SHOVEL != 0 => held.speed,
        Class::Sword => props.sword,
        Class::Shears => props.shears,
        _ => 1.0,
    }
}

fn can_harvest(held: Option<Tool>, props: &Props) -> bool {
    if props.harvest == ANY_TOOL {
        return true;
    }
    let Some(held) = held else {
        return false;
    };
    match props.harvest {
        NEEDS_SHOVEL => held.class == Class::Shovel,
        NEEDS_BLADE => matches!(held.class, Class::Sword | Class::Shears),
        level => held.class == Class::Pickaxe && held.level >= level,
    }
}

pub fn damage_per_tick(world: &World, id: u16, on_ground: bool, eye: Point) -> Option<f32> {
    let props = PROPS.get(usize::from(id))?;
    if !props.known {
        return None;
    }
    if props.hardness < 0.0 {
        return Some(0.0);
    }
    let stack = world.inventory.held();
    let held = stack.and_then(|s| tool_of(s.item));
    let mut speed = tool_speed(held, props);
    if speed > 1.0
        && let Some(stack) = stack
    {
        let level = i32::from(stack.enchantment_level(ENCHANTMENT_EFFICIENCY));
        if level > 0 {
            speed += level.wrapping_mul(level).wrapping_add(1) as f32;
        }
    }
    if let Some(haste) = world.effects.get(EFFECT_HASTE) {
        speed *= 1.0 + f32::from(i16::from(haste.amplifier) + 1) * EFFECT_STEP;
    }
    if let Some(fatigue) = world.effects.get(EFFECT_MINING_FATIGUE) {
        speed *= match fatigue.amplifier {
            0 => 0.3,
            1 => 0.09,
            2 => 0.0027,
            _ => 8.1E-4,
        };
    }
    if eye_in_water(world, eye)
        && world
            .inventory
            .max_armor_enchantment_level(ENCHANTMENT_AQUA_AFFINITY)
            <= 0
    {
        speed /= 5.0;
    }
    if !on_ground {
        speed /= 5.0;
    }
    let divisor = if can_harvest(held, props) {
        TOOL_DIVISOR
    } else {
        NO_TOOL_DIVISOR
    };
    Some(speed / props.hardness / divisor)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tool_hints_follow_the_public_harvest_rules() {
        let hint = |item, required| Some(ToolHint { item, required });
        assert_eq!(tool_hint(1), hint(270, true));
        assert_eq!(tool_hint(15), hint(274, true));
        assert_eq!(tool_hint(56), hint(257, true));
        assert_eq!(tool_hint(49), hint(278, true));
        assert_eq!(tool_hint(78), hint(269, true));
        assert_eq!(tool_hint(30), hint(359, true));
        assert_eq!(tool_hint(17), hint(271, false));
        assert_eq!(tool_hint(3), hint(269, false));
        assert_eq!(tool_hint(79), hint(270, false));
        assert_eq!(tool_hint(18), hint(359, false));
        assert_eq!(tool_hint(35), hint(359, false));
        assert_eq!(tool_hint(20), None);
        assert_eq!(tool_hint(0), None);
        assert_eq!(tool_hint(u16::MAX), None);
        for (block, hint) in (0..256).filter_map(|id| tool_hint(id).map(|h| (id, h))) {
            assert_eq!(can_harvest_with(None, block), !hint.required, "{block}");
            assert!(can_harvest_with(Some(hint.item), block), "{block}");
        }
    }

    #[test]
    fn crack_stage_follows_progress_in_tenths_minus_one() {
        assert_eq!(crack_stage(0.0), None);
        assert_eq!(crack_stage(0.05), None);
        assert_eq!(crack_stage(0.099), None);
        assert_eq!(crack_stage(0.1), Some(0));
        assert_eq!(crack_stage(0.199), Some(0));
        assert_eq!(crack_stage(0.2), Some(1));
        assert_eq!(crack_stage(0.55), Some(4));
        assert_eq!(crack_stage(0.9), Some(8));
        assert_eq!(crack_stage(0.999), Some(8));
        assert_eq!(crack_stage(1.0), Some(9));
        assert_eq!(crack_stage(1.09), Some(9));
        assert_eq!(crack_stage(1.1), None);
        assert_eq!(crack_stage(-0.5), None);
        assert_eq!(crack_stage(f32::NAN), None);
    }

    const LIQUIDS: [u16; 4] = [8, 9, 10, 11];

    #[test]
    fn every_solid_survival_block_has_a_hardness_entry() {
        let missing: Vec<u16> = (1u16..=197)
            .filter(|id| !LIQUIDS.contains(id) && !is_diggable(*id))
            .collect();
        assert!(missing.is_empty(), "missing from the table: {missing:?}");
    }

    #[test]
    fn harvest_levels_follow_the_pickaxe_tier() {
        let wood = Some(270);
        let stone = Some(274);
        let iron = Some(257);
        let diamond = Some(278);
        assert!(!can_harvest_with(None, 1));
        assert!(can_harvest_with(wood, 1));
        assert!(!can_harvest_with(wood, 15));
        assert!(can_harvest_with(stone, 15));
        assert!(!can_harvest_with(stone, 56));
        assert!(can_harvest_with(iron, 56));
        assert!(!can_harvest_with(iron, 49));
        assert!(can_harvest_with(diamond, 49));
        assert!(can_harvest_with(None, 3));
        assert!(!can_harvest_with(Some(269), 1));
    }

    #[test]
    fn swords_wear_twice_as_fast_as_other_tools() {
        assert_eq!(tool_wear(276), 2);
        assert_eq!(tool_wear(257), 1);
        assert_eq!(tool_wear(359), 1);
        assert_eq!(tool_wear(1), 0);
        assert_eq!(hardness(1), Some(1.5));
        assert_eq!(hardness(7), Some(-1.0));
        assert_eq!(hardness(8), None);
    }

    #[test]
    fn instant_break_blocks_finish_in_one_click() {
        let world = World::new();
        let eye = [0.0, 70.0, 0.0];
        for id in [
            6u16, 31, 32, 37, 38, 39, 40, 46, 50, 51, 55, 59, 75, 76, 83, 93, 94, 104, 105, 111,
            115, 131, 132, 140, 141, 142, 149, 150, 165, 175,
        ] {
            let damage = damage_per_tick(&world, id, true, eye);
            assert!(damage.is_some_and(|d| d >= 1.0), "block {id}");
        }
    }

    #[test]
    fn slow_blocks_do_not_finish_in_one_click() {
        let world = World::new();
        let eye = [0.0, 70.0, 0.0];
        for id in [1u16, 17, 54, 64, 106, 171] {
            let damage = damage_per_tick(&world, id, true, eye);
            assert!(damage.is_some_and(|d| d < 1.0), "block {id}");
        }
        assert_eq!(damage_per_tick(&world, 7, true, eye), Some(0.0));
        assert_eq!(damage_per_tick(&world, 166, true, eye), Some(0.0));
    }

    #[test]
    fn unbreaking_spares_a_point_unless_the_roll_is_zero() {
        assert_eq!(unbroken_wear(2, 0, |_| 1), 2);
        assert_eq!(unbroken_wear(2, 3, |_| 0), 2);
        assert_eq!(unbroken_wear(2, 3, |_| 1), 0);
        let mut bounds = Vec::new();
        let mut n = 0;
        let worn: i16 = (0..400)
            .map(|_| {
                unbroken_wear(1, 3, |bound| {
                    bounds.push(bound);
                    n += 1;
                    n % bound
                })
            })
            .sum();
        assert_eq!(worn, 100);
        assert!(bounds.iter().all(|&b| b == 4));
        assert_eq!(unbroken_wear(1, i16::MIN, |_| 0), 1);
    }
}
