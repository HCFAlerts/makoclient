use crate::entities::{Entity, EntityKind, OBJECT_ITEM_FRAME};

pub const OBJECT_LEASH_KNOT: u8 = 77;
const HANGING_OFFSET: f64 = 0.46875;
const FRAME_PIXELS: u32 = 12;
const KNOT_HALF_WIDTH: f64 = 0.1875;
const KNOT_HALF_HEIGHT: f64 = 0.25;
const KNOT_LIFT: f64 = 0.125;

pub const PAINTING_PIXELS: [(u32, u32); 26] = [
    (16, 16),
    (16, 16),
    (16, 16),
    (16, 16),
    (16, 16),
    (16, 16),
    (16, 16),
    (32, 16),
    (32, 16),
    (32, 16),
    (32, 16),
    (32, 16),
    (16, 32),
    (16, 32),
    (32, 32),
    (32, 32),
    (32, 32),
    (32, 32),
    (32, 32),
    (32, 32),
    (64, 32),
    (64, 64),
    (64, 64),
    (64, 64),
    (64, 48),
    (64, 48),
];

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HangingBox {
    pub center: [f64; 3],
    pub bounds: [f64; 6],
}

fn facing_step(direction: u8) -> [i32; 2] {
    match direction & 3 {
        0 => [0, 1],
        1 => [-1, 0],
        2 => [0, -1],
        _ => [1, 0],
    }
}

fn centering(pixels: u32) -> f64 {
    if pixels.is_multiple_of(32) { 0.5 } else { 0.0 }
}

pub fn hanging_box(block: [i32; 3], direction: u8, width: u32, height: u32) -> HangingBox {
    let [fx, fz] = facing_step(direction);
    let [rx, rz] = [fz, -fx];
    let mut x = f64::from(block[0]) + 0.5;
    let mut y = f64::from(block[1]) + 0.5;
    let mut z = f64::from(block[2]) + 0.5;
    x -= f64::from(fx) * HANGING_OFFSET;
    z -= f64::from(fz) * HANGING_OFFSET;
    y += centering(height);
    let side = centering(width);
    x += side * f64::from(rx);
    z += side * f64::from(rz);
    let (mut half_x, mut half_z) = (f64::from(width), f64::from(width));
    if fx == 0 {
        half_z = 1.0;
    } else {
        half_x = 1.0;
    }
    let half_x = half_x / 32.0;
    let half_y = f64::from(height) / 32.0;
    let half_z = half_z / 32.0;
    HangingBox {
        center: [x, y, z],
        bounds: [
            x - half_x,
            y - half_y,
            z - half_z,
            x + half_x,
            y + half_y,
            z + half_z,
        ],
    }
}

pub fn leash_knot_box(block: [i32; 3]) -> HangingBox {
    let [x, y, z] = block.map(|v| f64::from(v) + 0.5);
    HangingBox {
        center: [x, y, z],
        bounds: [
            x - KNOT_HALF_WIDTH,
            y - KNOT_HALF_HEIGHT + KNOT_LIFT,
            z - KNOT_HALF_WIDTH,
            x + KNOT_HALF_WIDTH,
            y + KNOT_HALF_HEIGHT + KNOT_LIFT,
            z + KNOT_HALF_WIDTH,
        ],
    }
}

impl Entity {
    pub fn hanging_block(&self) -> [i32; 3] {
        [self.pos.x, self.pos.y, self.pos.z].map(|v| v.div_euclid(32))
    }

    pub fn hanging_box(&self) -> Option<HangingBox> {
        let block = self.hanging_block();
        match self.kind {
            EntityKind::Painting { motive, direction } => {
                let (width, height) = *PAINTING_PIXELS.get(usize::from(motive))?;
                Some(hanging_box(block, direction, width, height))
            }
            EntityKind::Object {
                kind: OBJECT_ITEM_FRAME,
                data,
            } => Some(hanging_box(
                block,
                (data & 3) as u8,
                FRAME_PIXELS,
                FRAME_PIXELS,
            )),
            EntityKind::Object {
                kind: OBJECT_LEASH_KNOT,
                ..
            } => Some(leash_knot_box(block)),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::{Entity, EntityKind, FixedPos};

    use super::*;

    #[test]
    fn an_item_frame_is_a_thin_twelve_pixel_board_against_its_wall() {
        let south = hanging_box([0, 64, 0], 0, 12, 12);
        assert_eq!(south.center, [0.5, 64.5, 0.03125]);
        assert_eq!(south.bounds, [0.125, 64.125, 0.0, 0.875, 64.875, 0.0625]);
        let east = hanging_box([0, 64, 0], 3, 12, 12);
        assert_eq!(east.bounds, [0.0, 64.125, 0.125, 0.0625, 64.875, 0.875]);
    }

    #[test]
    fn even_sized_paintings_shift_half_a_block_sideways_and_up() {
        let pool = hanging_box([10, 64, 10], 2, 32, 16);
        assert_eq!(pool.center, [10.0, 64.5, 10.96875]);
        assert_eq!(pool.bounds, [9.0, 64.0, 10.9375, 11.0, 65.0, 11.0]);
        let pointer = hanging_box([10, 64, 10], 0, 64, 64);
        assert_eq!(pointer.center, [11.0, 65.0, 10.03125]);
        assert_eq!(pointer.bounds, [9.0, 63.0, 10.0, 13.0, 67.0, 10.0625]);
    }

    #[test]
    fn a_leash_knot_sits_on_the_fence_post() {
        let knot = leash_knot_box([2, 70, -3]);
        assert_eq!(
            knot.bounds,
            [2.3125, 70.375, -2.6875, 2.6875, 70.875, -2.3125]
        );
    }

    #[test]
    fn spawn_data_selects_the_shape() {
        let at = FixedPos {
            x: -32,
            y: 64 * 32,
            z: 0,
        };
        let frame = Entity::new(EntityKind::Object { kind: 71, data: 1 }, at, 0, 0);
        assert_eq!(frame.hanging_block(), [-1, 64, 0]);
        assert_eq!(
            frame.hanging_box().unwrap(),
            hanging_box([-1, 64, 0], 1, 12, 12)
        );
        let painting = Entity::new(
            EntityKind::Painting {
                motive: 25,
                direction: 2,
            },
            at,
            0,
            0,
        );
        assert_eq!(
            painting.hanging_box().unwrap(),
            hanging_box([-1, 64, 0], 2, 64, 48)
        );
        let pig = Entity::new(EntityKind::Mob { kind: 90 }, at, 0, 0);
        assert!(pig.hanging_box().is_none());
    }
}
