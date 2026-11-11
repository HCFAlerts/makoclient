use mako_world::{BlockState, ItemStack, World};

use crate::aabb::Aabb;

const AIR: u16 = 0;
const FLOWING_WATER: u16 = 8;
const LAVA: u16 = 11;
const FIRE: u16 = 51;
const SNOW_LAYER: u16 = 78;
const TALL_GRASS: u16 = 31;
const DEAD_BUSH: u16 = 32;
const VINE: u16 = 106;
const WORLD_TOP: i32 = 256;
const FACE_OFFSETS: [[i32; 3]; 6] = [
    [0, -1, 0],
    [0, 1, 0],
    [0, 0, -1],
    [0, 0, 1],
    [-1, 0, 0],
    [1, 0, 0],
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Placement {
    Refused,
    Assumed,
    Placed { at: [i32; 3], state: BlockState },
}

pub(crate) fn is_block_item(item: u16) -> bool {
    item != AIR && item < 256
}

fn is_replaceable(state: BlockState) -> bool {
    match state.id() {
        AIR | FLOWING_WATER..=LAVA | TALL_GRASS | DEAD_BUSH | VINE | FIRE => true,
        SNOW_LAYER => state.meta() == 0,
        _ => false,
    }
}

fn is_plain_cube(item: u16) -> bool {
    matches!(
        item,
        1..=5
            | 7
            | 12..=16
            | 19..=22
            | 24
            | 35
            | 41
            | 42
            | 45
            | 47..=49
            | 56
            | 57
            | 73
            | 80
            | 82
            | 87
            | 89
            | 95
            | 98
            | 112
            | 121
            | 133
            | 159
            | 172..=174
    )
}

pub(crate) fn place(
    world: &World,
    stack: &ItemStack,
    block: [i32; 3],
    face: u8,
    player_box: &Aabb,
    blockers: &[Aabb],
) -> Placement {
    let clicked = world.block(block[0], block[1], block[2]);
    let at = if is_replaceable(clicked) {
        block
    } else {
        let offset = FACE_OFFSETS[usize::from(face.min(5))];
        [
            block[0] + offset[0],
            block[1] + offset[1],
            block[2] + offset[2],
        ]
    };
    if stack.count == 0 || !(0..WORLD_TOP).contains(&at[1]) {
        return Placement::Refused;
    }
    let cube = Aabb::new(
        f64::from(at[0]),
        f64::from(at[1]),
        f64::from(at[2]),
        f64::from(at[0] + 1),
        f64::from(at[1] + 1),
        f64::from(at[2] + 1),
    );
    if cube.intersects(player_box) || blockers.iter().any(|other| cube.intersects(other)) {
        return Placement::Refused;
    }
    let existing = world.block(at[0], at[1], at[2]);
    if existing.id() != AIR && !is_replaceable(existing) {
        return Placement::Refused;
    }
    if !is_plain_cube(stack.item) {
        return Placement::Assumed;
    }
    Placement::Placed {
        at,
        state: BlockState::new(stack.item, (stack.damage & 15) as u8),
    }
}
