use crate::BlockState;
use crate::blocks::render_tables;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dynamic {
    Static,
    Stairs,
    Fence,
    Pane,
    Wall,
    Gate,
    Door,
    Vine,
}

pub const STAIRS_STRAIGHT: u8 = 0;
pub const STAIRS_INNER_LEFT: u8 = 1;
pub const STAIRS_INNER_RIGHT: u8 = 2;
pub const STAIRS_OUTER_LEFT: u8 = 3;
pub const STAIRS_OUTER_RIGHT: u8 = 4;
pub const WALL_UP: u8 = 16;

const SIDES: [(i32, i32); 4] = [(0, -1), (1, 0), (0, 1), (-1, 0)];
const SIDE_NAMES: [&str; 4] = ["north", "east", "south", "west"];
const FACING_EAST_FIRST: [usize; 4] = [1, 3, 2, 0];
const COLORS: [&str; 16] = [
    "white",
    "orange",
    "magenta",
    "light_blue",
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

const STAIRS: [(u16, &str); 13] = [
    (53, "oak_stairs"),
    (67, "stone_stairs"),
    (108, "brick_stairs"),
    (109, "stone_brick_stairs"),
    (114, "nether_brick_stairs"),
    (128, "sandstone_stairs"),
    (134, "spruce_stairs"),
    (135, "birch_stairs"),
    (136, "jungle_stairs"),
    (156, "quartz_stairs"),
    (163, "acacia_stairs"),
    (164, "dark_oak_stairs"),
    (180, "red_sandstone_stairs"),
];

const FENCES: [(u16, &str); 7] = [
    (85, "fence"),
    (113, "nether_brick_fence"),
    (188, "spruce_fence"),
    (189, "birch_fence"),
    (190, "jungle_fence"),
    (191, "dark_oak_fence"),
    (192, "acacia_fence"),
];

const GATES: [(u16, &str); 6] = [
    (107, "fence_gate"),
    (183, "spruce_fence_gate"),
    (184, "birch_fence_gate"),
    (185, "jungle_fence_gate"),
    (186, "dark_oak_fence_gate"),
    (187, "acacia_fence_gate"),
];

const DOORS: [(u16, &str); 7] = [
    (64, "wooden_door"),
    (71, "iron_door"),
    (193, "spruce_door"),
    (194, "birch_door"),
    (195, "jungle_door"),
    (196, "acacia_door"),
    (197, "dark_oak_door"),
];

const SLAB_FILES: [&str; 8] = [
    "stone_slab",
    "sandstone_slab",
    "wood_old_slab",
    "cobblestone_slab",
    "brick_slab",
    "stone_brick_slab",
    "nether_brick_slab",
    "quartz_slab",
];
const WOOD_SLAB_FILES: [&str; 6] = [
    "oak_slab",
    "spruce_slab",
    "birch_slab",
    "jungle_slab",
    "acacia_slab",
    "dark_oak_slab",
];
const RAIL_SHAPES: [&str; 10] = [
    "north_south",
    "east_west",
    "ascending_east",
    "ascending_west",
    "ascending_north",
    "ascending_south",
    "south_east",
    "south_west",
    "north_west",
    "north_east",
];
const LEVER_FACINGS: [&str; 8] = [
    "down_x", "east", "west", "south", "north", "up_z", "up_x", "down_z",
];
const BUTTON_FACINGS: [&str; 6] = ["down", "east", "west", "south", "north", "up"];
const PISTON_FACINGS: [&str; 6] = ["down", "up", "north", "south", "west", "east"];
const HORIZONTAL: [&str; 4] = ["south", "west", "north", "east"];
const TRAPDOOR_FACINGS: [&str; 4] = ["north", "south", "west", "east"];
const DOOR_FACINGS: [&str; 4] = ["east", "south", "west", "north"];

fn lookup(table: &[(u16, &'static str)], id: u16) -> Option<&'static str> {
    table.iter().find(|(i, _)| *i == id).map(|(_, f)| *f)
}

fn flag(value: bool) -> &'static str {
    if value { "true" } else { "false" }
}

pub fn dynamic(id: u16) -> Option<Dynamic> {
    if lookup(&STAIRS, id).is_some() {
        return Some(Dynamic::Stairs);
    }
    if lookup(&FENCES, id).is_some() {
        return Some(Dynamic::Fence);
    }
    if lookup(&GATES, id).is_some() {
        return Some(Dynamic::Gate);
    }
    if lookup(&DOORS, id).is_some() {
        return Some(Dynamic::Door);
    }
    Some(match id {
        101 | 102 | 160 => Dynamic::Pane,
        139 => Dynamic::Wall,
        106 => Dynamic::Vine,
        26 | 27 | 28 | 29 | 33 | 34 | 44 | 50 | 59 | 60 | 65 | 66 | 69 | 70 | 72 | 75 | 76 | 77
        | 78 | 81 | 92 | 93 | 94 | 96 | 111 | 115 | 116 | 117 | 118 | 120 | 122 | 126 | 127
        | 131 | 141 | 142 | 143 | 145 | 147 | 148 | 149 | 150 | 151 | 154 | 157 | 167 | 171
        | 178 | 182 => Dynamic::Static,
        _ => return None,
    })
}

pub fn code_count(kind: Dynamic) -> usize {
    match kind {
        Dynamic::Static => 1,
        Dynamic::Stairs => 5,
        Dynamic::Fence | Dynamic::Pane => 16,
        Dynamic::Wall => 32,
        Dynamic::Gate | Dynamic::Vine => 2,
        Dynamic::Door => 8,
    }
}

pub fn is_translucent_model(id: u16) -> bool {
    id == 160
}

pub fn model_tint(id: u16) -> u8 {
    match id {
        106 => crate::blocks::tint::FOLIAGE,
        111 => crate::blocks::tint::LILY,
        _ => crate::blocks::tint::NONE,
    }
}

fn connect_bits(bits: u8) -> String {
    let on = |side: u8| flag(bits & (1 << side) != 0);
    format!(
        "east={},north={},south={},west={}",
        on(1),
        on(0),
        on(2),
        on(3)
    )
}

pub fn model_state(state: BlockState, code: u8) -> Option<(String, String)> {
    let id = state.id();
    let meta = state.meta();
    let m = usize::from(meta);
    let own = |file: &str, key: String| Some((file.to_string(), key));
    if let Some(file) = lookup(&STAIRS, id) {
        let facing = ["east", "west", "south", "north"][m & 3];
        let half = if meta & 4 != 0 { "top" } else { "bottom" };
        let shape = [
            "straight",
            "inner_left",
            "inner_right",
            "outer_left",
            "outer_right",
        ][usize::from(code.min(4))];
        return own(file, format!("facing={facing},half={half},shape={shape}"));
    }
    if let Some(file) = lookup(&FENCES, id) {
        return own(file, connect_bits(code));
    }
    if let Some(file) = lookup(&GATES, id) {
        let facing = HORIZONTAL[m & 3];
        return own(
            file,
            format!(
                "facing={facing},in_wall={},open={}",
                flag(code & 1 != 0),
                flag(meta & 4 != 0)
            ),
        );
    }
    if let Some(file) = lookup(&DOORS, id) {
        let key = if meta & 8 == 0 {
            format!(
                "facing={},half=lower,hinge={},open={}",
                DOOR_FACINGS[m & 3],
                if code & 1 != 0 { "right" } else { "left" },
                flag(meta & 4 != 0)
            )
        } else {
            format!(
                "facing={},half=upper,hinge={},open={}",
                DOOR_FACINGS[usize::from(code & 3)],
                if meta & 1 != 0 { "right" } else { "left" },
                flag(code & 4 != 0)
            )
        };
        return own(file, key);
    }
    let torch_facing = || match meta {
        1 => Some("east"),
        2 => Some("west"),
        3 => Some("south"),
        4 => Some("north"),
        5 => Some("up"),
        _ => None,
    };
    match id {
        50 => own("torch", format!("facing={}", torch_facing()?)),
        75 => own(
            "unlit_redstone_torch",
            format!("facing={}", torch_facing()?),
        ),
        76 => own("redstone_torch", format!("facing={}", torch_facing()?)),
        44 => own(
            SLAB_FILES[m & 7],
            format!("half={}", if meta & 8 != 0 { "top" } else { "bottom" }),
        ),
        126 => own(
            WOOD_SLAB_FILES.get(m & 7)?,
            format!("half={}", if meta & 8 != 0 { "top" } else { "bottom" }),
        ),
        182 => own(
            "red_sandstone_slab",
            format!("half={}", if meta & 8 != 0 { "top" } else { "bottom" }),
        ),
        101 => own("iron_bars", connect_bits(code)),
        102 => own("glass_pane", connect_bits(code)),
        160 => own(
            &format!("{}_stained_glass_pane", COLORS[m]),
            connect_bits(code),
        ),
        139 => {
            let file = if meta == 1 {
                "mossy_cobblestone_wall"
            } else {
                "cobblestone_wall"
            };
            let on = |side: u8| flag(code & (1 << side) != 0);
            own(
                file,
                format!(
                    "east={},north={},south={},up={},west={}",
                    on(1),
                    on(0),
                    on(2),
                    flag(code & WALL_UP != 0),
                    on(3)
                ),
            )
        }
        106 => {
            let on = |bit: u8| flag(meta & bit != 0);
            own(
                "vine",
                format!(
                    "east={},north={},south={},up={},west={}",
                    on(8),
                    on(4),
                    on(1),
                    flag(code & 1 != 0),
                    on(2)
                ),
            )
        }
        65 => own(
            "ladder",
            format!(
                "facing={}",
                match m {
                    2 => "north",
                    3 => "south",
                    4 => "west",
                    5 => "east",
                    _ => return None,
                }
            ),
        ),
        78 => own("snow_layer", format!("layers={}", (m & 7) + 1)),
        171 => own(&format!("{}_carpet", COLORS[m]), "normal".to_string()),
        70 => own(
            "stone_pressure_plate",
            format!("powered={}", flag(meta & 1 != 0)),
        ),
        72 => own(
            "wooden_pressure_plate",
            format!("powered={}", flag(meta & 1 != 0)),
        ),
        147 => own("light_weighted_pressure_plate", format!("power={meta}")),
        148 => own("heavy_weighted_pressure_plate", format!("power={meta}")),
        77 | 143 => {
            let file = if id == 77 {
                "stone_button"
            } else {
                "wooden_button"
            };
            own(
                file,
                format!(
                    "facing={},powered={}",
                    BUTTON_FACINGS.get(m & 7)?,
                    flag(meta & 8 != 0)
                ),
            )
        }
        69 => own(
            "lever",
            format!(
                "facing={},powered={}",
                LEVER_FACINGS[m & 7],
                flag(meta & 8 != 0)
            ),
        ),
        66 => (m < 10).then(|| ("rail".to_string(), format!("shape={}", RAIL_SHAPES[m]))),
        27 | 28 | 157 => {
            let file = match id {
                27 => "golden_rail",
                28 => "detector_rail",
                _ => "activator_rail",
            };
            (m & 7 < 6).then(|| {
                (
                    file.to_string(),
                    format!(
                        "powered={},shape={}",
                        flag(meta & 8 != 0),
                        RAIL_SHAPES[m & 7]
                    ),
                )
            })
        }
        59 => own("wheat", format!("age={}", m & 7)),
        141 => own("carrots", format!("age={}", m & 7)),
        142 => own("potatoes", format!("age={}", m & 7)),
        115 => own("nether_wart", format!("age={}", m & 3)),
        81 => own("cactus", "normal".to_string()),
        92 => own("cake", format!("bites={}", m.min(6))),
        60 => own("farmland", format!("moisture={}", m & 7)),
        118 => own("cauldron", format!("level={}", m & 3)),
        117 => own(
            "brewing_stand",
            format!(
                "has_bottle_0={},has_bottle_1={},has_bottle_2={}",
                flag(meta & 1 != 0),
                flag(meta & 2 != 0),
                flag(meta & 4 != 0)
            ),
        ),
        116 => own("enchanting_table", "normal".to_string()),
        122 => own("dragon_egg", "normal".to_string()),
        120 => own(
            "end_portal_frame",
            format!("eye={},facing={}", flag(meta & 4 != 0), HORIZONTAL[m & 3]),
        ),
        154 => own(
            "hopper",
            format!(
                "facing={}",
                match m & 7 {
                    0 => "down",
                    2 => "north",
                    3 => "south",
                    4 => "west",
                    5 => "east",
                    _ => return None,
                }
            ),
        ),
        145 => own(
            "anvil",
            format!("damage={},facing={}", (m >> 2).min(2), HORIZONTAL[m & 3]),
        ),
        151 => own("daylight_detector", format!("power={meta}")),
        178 => own("daylight_detector_inverted", format!("power={meta}")),
        93 | 94 => {
            let file = if id == 93 {
                "unpowered_repeater"
            } else {
                "powered_repeater"
            };
            own(
                file,
                format!(
                    "delay={},facing={},locked=false",
                    (m >> 2) + 1,
                    HORIZONTAL[m & 3]
                ),
            )
        }
        149 | 150 => {
            let file = if id == 149 {
                "unpowered_comparator"
            } else {
                "powered_comparator"
            };
            own(
                file,
                format!(
                    "facing={},mode={},powered={}",
                    HORIZONTAL[m & 3],
                    if meta & 4 != 0 { "subtract" } else { "compare" },
                    flag(id == 150)
                ),
            )
        }
        26 => own(
            "bed",
            format!(
                "facing={},part={}",
                HORIZONTAL[m & 3],
                if meta & 8 != 0 { "head" } else { "foot" }
            ),
        ),
        29 | 33 => {
            let file = if id == 29 { "sticky_piston" } else { "piston" };
            own(
                file,
                format!(
                    "extended={},facing={}",
                    flag(meta & 8 != 0),
                    PISTON_FACINGS.get(m & 7)?
                ),
            )
        }
        34 => own(
            "piston_head",
            format!(
                "facing={},short=false,type={}",
                PISTON_FACINGS.get(m & 7)?,
                if meta & 8 != 0 { "sticky" } else { "normal" }
            ),
        ),
        127 => own(
            "cocoa",
            format!("age={},facing={}", (m >> 2).min(2), HORIZONTAL[m & 3]),
        ),
        131 => own(
            "tripwire_hook",
            format!(
                "attached={},facing={},powered={},suspended=false",
                flag(meta & 4 != 0),
                HORIZONTAL[m & 3],
                flag(meta & 8 != 0)
            ),
        ),
        111 => own("waterlily", "normal".to_string()),
        96 | 167 => {
            let file = if id == 96 {
                "trapdoor"
            } else {
                "iron_trapdoor"
            };
            own(
                file,
                format!(
                    "facing={},half={},open={}",
                    TRAPDOOR_FACINGS[m & 3],
                    if meta & 8 != 0 { "top" } else { "bottom" },
                    flag(meta & 4 != 0)
                ),
            )
        }
        _ => None,
    }
}

fn is_gourd(id: u16) -> bool {
    matches!(id, 86 | 91 | 103)
}

fn is_gate(id: u16) -> bool {
    lookup(&GATES, id).is_some()
}

fn full_block(state: BlockState) -> bool {
    render_tables().state(state).occludes
}

fn stair_facing(state: BlockState) -> Option<(usize, bool)> {
    lookup(&STAIRS, state.id())?;
    let meta = state.meta();
    Some((FACING_EAST_FIRST[usize::from(meta & 3)], meta & 4 != 0))
}

fn stairs_shape<F: Fn(i32, i32, i32) -> BlockState>(state: BlockState, at: &F) -> u8 {
    let Some((facing, top)) = stair_facing(state) else {
        return STAIRS_STRAIGHT;
    };
    let side = |dir: usize| {
        let (dx, dz) = SIDES[dir];
        at(dx, 0, dz)
    };
    let same_stair = |dir: usize| stair_facing(side(dir)) == Some((facing, top));
    let left = (facing + 3) % 4;
    if let Some((front, front_top)) = stair_facing(side(facing))
        && front_top == top
        && front % 2 != facing % 2
        && !same_stair((front + 2) % 4)
    {
        return if front == left {
            STAIRS_OUTER_LEFT
        } else {
            STAIRS_OUTER_RIGHT
        };
    }
    if let Some((back, back_top)) = stair_facing(side((facing + 2) % 4))
        && back_top == top
        && back % 2 != facing % 2
        && !same_stair(back)
    {
        return if back == left {
            STAIRS_INNER_LEFT
        } else {
            STAIRS_INNER_RIGHT
        };
    }
    STAIRS_STRAIGHT
}

fn connections<F: Fn(i32, i32, i32) -> BlockState>(
    at: &F,
    joins: impl Fn(BlockState) -> bool,
) -> u8 {
    let mut bits = 0;
    for (side, (dx, dz)) in SIDES.iter().enumerate() {
        if joins(at(*dx, 0, *dz)) {
            bits |= 1 << side;
        }
    }
    bits
}

pub fn code<F: Fn(i32, i32, i32) -> BlockState>(kind: Dynamic, state: BlockState, at: F) -> u8 {
    match kind {
        Dynamic::Static => 0,
        Dynamic::Stairs => stairs_shape(state, &at),
        Dynamic::Fence => {
            let nether = state.id() == 113;
            connections(&at, |n| {
                let id = n.id();
                (lookup(&FENCES, id).is_some() && (id == 113) == nether)
                    || is_gate(id)
                    || (full_block(n) && !is_gourd(id))
            })
        }
        Dynamic::Pane => connections(&at, |n| {
            matches!(n.id(), 101 | 102 | 160 | 20 | 95) || full_block(n)
        }),
        Dynamic::Wall => {
            let bits = connections(&at, |n| {
                n.id() == 139 || is_gate(n.id()) || (full_block(n) && !is_gourd(n.id()))
            });
            let straight = bits == 0b0101 || bits == 0b1010;
            if straight && at(0, 1, 0).is_air() {
                bits
            } else {
                bits | WALL_UP
            }
        }
        Dynamic::Gate => {
            let across = if state.meta() & 1 == 0 {
                [1, 3]
            } else {
                [0, 2]
            };
            let in_wall = across.iter().any(|&side| {
                let (dx, dz) = SIDES[side];
                at(dx, 0, dz).id() == 139
            });
            u8::from(in_wall)
        }
        Dynamic::Door => {
            if state.meta() & 8 == 0 {
                u8::from(at(0, 1, 0).meta() & 1 != 0)
            } else {
                at(0, -1, 0).meta() & 7
            }
        }
        Dynamic::Vine => u8::from(full_block(at(0, 1, 0))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::blocks::block_def;

    const OAK_STAIRS: u16 = 53;
    const FENCE: u16 = 85;
    const STONE: BlockState = BlockState::new(1, 0);

    fn grid(
        blocks: &[((i32, i32, i32), BlockState)],
    ) -> impl Fn(i32, i32, i32) -> BlockState + use<> {
        let blocks = blocks.to_vec();
        move |x, y, z| {
            blocks
                .iter()
                .find(|(p, _)| *p == (x, y, z))
                .map_or(BlockState::AIR, |(_, s)| *s)
        }
    }

    fn key(state: BlockState, code: u8) -> String {
        let (file, key) = model_state(state, code).unwrap();
        format!("{file}:{key}")
    }

    #[test]
    fn mapped_ids_carry_the_registry_names() {
        for (id, name) in STAIRS.iter().chain(&FENCES).chain(&GATES).chain(&DOORS) {
            assert_eq!(block_def(*id).name, *name, "{id}");
        }
        for (id, name) in [
            (50, "torch"),
            (75, "unlit_redstone_torch"),
            (76, "redstone_torch"),
            (44, "stone_slab"),
            (126, "wooden_slab"),
            (182, "stone_slab2"),
            (65, "ladder"),
            (78, "snow_layer"),
            (171, "carpet"),
            (70, "stone_pressure_plate"),
            (72, "wooden_pressure_plate"),
            (147, "light_weighted_pressure_plate"),
            (148, "heavy_weighted_pressure_plate"),
            (77, "stone_button"),
            (143, "wooden_button"),
            (69, "lever"),
            (66, "rail"),
            (27, "golden_rail"),
            (28, "detector_rail"),
            (157, "activator_rail"),
            (139, "cobblestone_wall"),
            (101, "iron_bars"),
            (102, "glass_pane"),
            (160, "stained_glass_pane"),
            (96, "trapdoor"),
            (167, "iron_trapdoor"),
            (106, "vine"),
            (111, "waterlily"),
            (59, "wheat"),
            (141, "carrots"),
            (142, "potatoes"),
            (115, "nether_wart"),
            (81, "cactus"),
            (92, "cake"),
            (60, "farmland"),
            (118, "cauldron"),
            (117, "brewing_stand"),
            (116, "enchanting_table"),
            (122, "dragon_egg"),
            (120, "end_portal_frame"),
            (154, "hopper"),
            (145, "anvil"),
            (151, "daylight_detector"),
            (178, "daylight_detector_inverted"),
            (93, "unpowered_repeater"),
            (94, "powered_repeater"),
            (149, "unpowered_comparator"),
            (150, "powered_comparator"),
            (26, "bed"),
            (29, "sticky_piston"),
            (33, "piston"),
            (34, "piston_head"),
            (127, "cocoa"),
            (131, "tripwire_hook"),
        ] {
            assert_eq!(block_def(id).name, name, "{id}");
        }
    }

    #[test]
    fn every_block_with_a_model_names_a_variant() {
        for id in 0..=255u16 {
            let Some(kind) = dynamic(id) else { continue };
            let any = (0..16).any(|meta| {
                (0..code_count(kind))
                    .any(|code| model_state(BlockState::new(id, meta), code as u8).is_some())
            });
            assert!(any, "{id}");
        }
    }

    #[test]
    fn torch_and_slab_variants_follow_the_data_values() {
        assert_eq!(key(BlockState::new(50, 5), 0), "torch:facing=up");
        assert_eq!(key(BlockState::new(50, 1), 0), "torch:facing=east");
        assert_eq!(
            key(BlockState::new(76, 4), 0),
            "redstone_torch:facing=north"
        );
        assert!(model_state(BlockState::new(50, 0), 0).is_none());
        assert_eq!(
            key(BlockState::new(44, 3), 0),
            "cobblestone_slab:half=bottom"
        );
        assert_eq!(key(BlockState::new(44, 12), 0), "brick_slab:half=top");
        assert_eq!(key(BlockState::new(126, 4), 0), "acacia_slab:half=bottom");
        assert_eq!(
            key(BlockState::new(182, 8), 0),
            "red_sandstone_slab:half=top"
        );
    }

    #[test]
    fn simple_state_properties_map_from_metadata() {
        assert_eq!(key(BlockState::new(65, 4), 0), "ladder:facing=west");
        assert!(model_state(BlockState::new(65, 0), 0).is_none());
        assert_eq!(key(BlockState::new(78, 2), 0), "snow_layer:layers=3");
        assert_eq!(key(BlockState::new(171, 14), 0), "red_carpet:normal");
        assert_eq!(
            key(BlockState::new(69, 13), 0),
            "lever:facing=up_z,powered=true"
        );
        assert_eq!(
            key(BlockState::new(77, 9), 0),
            "stone_button:facing=east,powered=true"
        );
        assert_eq!(key(BlockState::new(66, 9), 0), "rail:shape=north_east");
        assert!(model_state(BlockState::new(66, 12), 0).is_none());
        assert_eq!(
            key(BlockState::new(27, 9), 0),
            "golden_rail:powered=true,shape=east_west"
        );
        assert_eq!(
            key(BlockState::new(96, 13), 0),
            "trapdoor:facing=south,half=top,open=true"
        );
        assert_eq!(
            key(BlockState::new(160, 3), 0b0101),
            "light_blue_stained_glass_pane:east=false,north=true,south=true,west=false"
        );
        assert_eq!(key(BlockState::new(59, 7), 0), "wheat:age=7");
        assert_eq!(
            key(BlockState::new(145, 6), 0),
            "anvil:damage=1,facing=north"
        );
    }

    #[test]
    fn doors_combine_both_halves() {
        let lower = BlockState::new(64, 0b0110);
        assert_eq!(
            key(lower, 0),
            "wooden_door:facing=west,half=lower,hinge=left,open=true"
        );
        assert_eq!(
            key(lower, 1),
            "wooden_door:facing=west,half=lower,hinge=right,open=true"
        );
        let upper = BlockState::new(64, 0b1001);
        assert_eq!(
            key(upper, 0b110),
            "wooden_door:facing=west,half=upper,hinge=right,open=true"
        );
        let at_lower = grid(&[((0, 1, 0), upper)]);
        assert_eq!(code(Dynamic::Door, lower, at_lower), 1);
        let at_upper = grid(&[((0, -1, 0), lower)]);
        assert_eq!(code(Dynamic::Door, upper, at_upper), 0b110);
    }

    #[test]
    fn fences_join_fences_gates_and_solid_blocks_but_not_pumpkins() {
        let fence = BlockState::new(FENCE, 0);
        let at = grid(&[
            ((0, 0, -1), BlockState::new(FENCE, 0)),
            ((1, 0, 0), STONE),
            ((0, 0, 1), BlockState::new(107, 0)),
            ((-1, 0, 0), BlockState::new(86, 0)),
        ]);
        assert_eq!(code(Dynamic::Fence, fence, at), 0b0111);
        assert_eq!(
            key(fence, 0b0111),
            "fence:east=true,north=true,south=true,west=false"
        );
        let nether = BlockState::new(113, 0);
        let mixed = grid(&[((0, 0, -1), fence), ((1, 0, 0), BlockState::new(113, 0))]);
        assert_eq!(code(Dynamic::Fence, nether, mixed), 0b0010);
    }

    #[test]
    fn panes_join_glass_and_solids() {
        let pane = BlockState::new(102, 0);
        let at = grid(&[
            ((0, 0, -1), BlockState::new(20, 0)),
            ((-1, 0, 0), BlockState::new(160, 4)),
            ((0, 0, 1), BlockState::new(FENCE, 0)),
        ]);
        assert_eq!(code(Dynamic::Pane, pane, at), 0b1001);
    }

    #[test]
    fn walls_drop_the_post_on_open_straight_runs() {
        let wall = BlockState::new(139, 0);
        let line = grid(&[((0, 0, -1), wall), ((0, 0, 1), wall)]);
        assert_eq!(code(Dynamic::Wall, wall, line), 0b0101);
        let capped = grid(&[((0, 0, -1), wall), ((0, 0, 1), wall), ((0, 1, 0), STONE)]);
        assert_eq!(code(Dynamic::Wall, wall, capped), 0b0101 | WALL_UP);
        let corner = grid(&[((0, 0, -1), wall), ((1, 0, 0), wall)]);
        assert_eq!(code(Dynamic::Wall, wall, corner), 0b0011 | WALL_UP);
        assert_eq!(
            key(wall, 0b0011 | WALL_UP),
            "cobblestone_wall:east=true,north=true,south=false,up=true,west=false"
        );
    }

    #[test]
    fn gates_lower_beside_walls() {
        let facing_south = BlockState::new(107, 0);
        let beside = grid(&[((1, 0, 0), BlockState::new(139, 0))]);
        assert_eq!(code(Dynamic::Gate, facing_south, beside), 1);
        let behind = grid(&[((0, 0, 1), BlockState::new(139, 0))]);
        assert_eq!(code(Dynamic::Gate, facing_south, behind), 0);
        let facing_east = BlockState::new(107, 3);
        let across = grid(&[((0, 0, -1), BlockState::new(139, 0))]);
        assert_eq!(code(Dynamic::Gate, facing_east, across), 1);
    }

    #[test]
    fn vines_know_the_block_above() {
        let vine = BlockState::new(106, 0b0101);
        let roof = grid(&[((0, 1, 0), STONE)]);
        assert_eq!(code(Dynamic::Vine, vine, roof), 1);
        assert_eq!(
            key(vine, 1),
            "vine:east=false,north=true,south=true,up=true,west=false"
        );
    }

    fn stairs(meta: u8) -> BlockState {
        BlockState::new(OAK_STAIRS, meta)
    }

    #[test]
    fn lone_stairs_are_straight() {
        let none = grid(&[]);
        assert_eq!(code(Dynamic::Stairs, stairs(0), none), STAIRS_STRAIGHT);
        assert_eq!(
            key(stairs(2), STAIRS_STRAIGHT),
            "oak_stairs:facing=south,half=bottom,shape=straight"
        );
        assert_eq!(
            key(stairs(7), STAIRS_OUTER_LEFT),
            "oak_stairs:facing=north,half=top,shape=outer_left"
        );
    }

    #[test]
    fn stairs_turn_into_outer_corners_when_the_front_neighbour_is_sideways() {
        let at = grid(&[((1, 0, 0), stairs(3))]);
        assert_eq!(code(Dynamic::Stairs, stairs(0), at), STAIRS_OUTER_LEFT);
        let at = grid(&[((1, 0, 0), stairs(2))]);
        assert_eq!(code(Dynamic::Stairs, stairs(0), at), STAIRS_OUTER_RIGHT);
        let continued = grid(&[((1, 0, 0), stairs(3)), ((0, 0, 1), stairs(0))]);
        assert_eq!(code(Dynamic::Stairs, stairs(0), continued), STAIRS_STRAIGHT);
        let other_half = grid(&[((1, 0, 0), stairs(3 | 4))]);
        assert_eq!(
            code(Dynamic::Stairs, stairs(0), other_half),
            STAIRS_STRAIGHT
        );
    }

    #[test]
    fn stairs_turn_into_inner_corners_when_the_back_neighbour_is_sideways() {
        let at = grid(&[((-1, 0, 0), stairs(3))]);
        assert_eq!(code(Dynamic::Stairs, stairs(0), at), STAIRS_INNER_LEFT);
        let at = grid(&[((-1, 0, 0), stairs(2))]);
        assert_eq!(code(Dynamic::Stairs, stairs(0), at), STAIRS_INNER_RIGHT);
        let continued = grid(&[((-1, 0, 0), stairs(3)), ((0, 0, -1), stairs(0))]);
        assert_eq!(code(Dynamic::Stairs, stairs(0), continued), STAIRS_STRAIGHT);
    }
}
