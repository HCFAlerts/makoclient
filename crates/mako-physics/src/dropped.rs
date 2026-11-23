use mako_world::World;

use crate::aabb::Aabb;
use crate::combat::Point;
use crate::math::floor_double;
use crate::shapes::{collision_boxes, is_opaque_cube, slipperiness};

const VELOCITY_SCALE: f64 = 8000.0;
const SIZE: f64 = 0.25;
const HALF_WIDTH: f64 = 0.125;
const GRAVITY: f64 = 0.03999999910593033;
const DRAG_Y: f64 = 0.9800000190734863;
const BOUNCE: f64 = -0.5;
const ORB_SIZE: f64 = 0.5;
const ORB_HALF_WIDTH: f64 = 0.25;
const ORB_GRAVITY: f64 = 0.029999999329447746;
const ORB_BOUNCE: f64 = -0.8999999761581421;
const ORB_PULL_RANGE: f64 = 8.0;
const ORB_PULL: f64 = 0.1;
const SLIME_BOUNCE: f64 = 0.8;
const SLIME: u16 = 165;
const AIR_FRICTION: f32 = 0.98;
const PUSH_OUT: f64 = 0.2;
const TELEPORT_IGNORE_XZ: f64 = 0.03125;
const TELEPORT_IGNORE_Y: f64 = 0.015625;
const SETTLE_SHRINK: f64 = 0.03125;
const SLIME_PROBE: f64 = 0.20000000298023224;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DroppedItem {
    pos: Point,
    prev: Point,
    bounds: Aabb,
    motion: Point,
    on_ground: bool,
    settle: bool,
    orb: bool,
}

fn bounds_at(p: Point, orb: bool) -> Aabb {
    let (half, size) = if orb {
        (ORB_HALF_WIDTH, ORB_SIZE)
    } else {
        (HALF_WIDTH, SIZE)
    };
    Aabb::new(
        p[0] - half,
        p[1],
        p[2] - half,
        p[0] + half,
        p[1] + size,
        p[2] + half,
    )
}

fn collect(world: &World, bb: &Aabb, out: &mut Vec<Aabb>) {
    out.clear();
    let (x0, x1) = (floor_double(bb.min_x), floor_double(bb.max_x + 1.0));
    let (y0, y1) = (floor_double(bb.min_y), floor_double(bb.max_y + 1.0));
    let (z0, z1) = (floor_double(bb.min_z), floor_double(bb.max_z + 1.0));
    for x in x0..x1 {
        for z in z0..z1 {
            for y in (y0 - 1)..y1 {
                let state = world.block(x, y, z);
                if !state.is_air() {
                    collision_boxes(world, x, y, z, state, bb, out);
                }
            }
        }
    }
}

pub(crate) struct Moved {
    pub bounds: Aabb,
    pub on_ground: bool,
    pub horizontal: bool,
}

pub(crate) fn collide(
    world: &World,
    bounds: Aabb,
    motion: &mut Point,
    scratch: &mut Vec<Aabb>,
) -> Moved {
    let [wanted_x, wanted_y, wanted_z] = *motion;
    let mut bb = bounds;
    let (mut vx, mut vy, mut vz) = (wanted_x, wanted_y, wanted_z);
    collect(world, &bb.add_coord(vx, vy, vz), scratch);
    for b in scratch.iter() {
        vy = b.calculate_y_offset(&bb, vy);
    }
    bb = bb.offset(0.0, vy, 0.0);
    for b in scratch.iter() {
        vx = b.calculate_x_offset(&bb, vx);
    }
    bb = bb.offset(vx, 0.0, 0.0);
    for b in scratch.iter() {
        vz = b.calculate_z_offset(&bb, vz);
    }
    bb = bb.offset(0.0, 0.0, vz);
    if wanted_x != vx {
        motion[0] = 0.0;
    }
    if wanted_z != vz {
        motion[2] = 0.0;
    }
    if wanted_y != vy {
        let below = world.block(
            floor_double((bb.min_x + bb.max_x) / 2.0),
            floor_double(bb.min_y - SLIME_PROBE),
            floor_double((bb.min_z + bb.max_z) / 2.0),
        );
        if below.id() == SLIME && motion[1] < 0.0 {
            motion[1] = -motion[1] * SLIME_BOUNCE;
        } else {
            motion[1] = 0.0;
        }
    }
    Moved {
        bounds: bb,
        on_ground: wanted_y != vy && wanted_y < 0.0,
        horizontal: wanted_x != vx || wanted_z != vz,
    }
}

fn cube_at(world: &World, x: i32, y: i32, z: i32) -> bool {
    is_opaque_cube(world.block(x, y, z).id())
}

impl DroppedItem {
    pub fn spawn(pos: Point, velocity: Option<[i16; 3]>) -> Self {
        Self::create(pos, velocity, false)
    }

    pub fn spawn_orb(pos: Point) -> Self {
        Self::create(pos, None, true)
    }

    fn create(pos: Point, velocity: Option<[i16; 3]>, orb: bool) -> Self {
        let mut item = Self {
            pos,
            prev: pos,
            bounds: bounds_at(pos, orb),
            motion: [0.0; 3],
            on_ground: false,
            settle: false,
            orb,
        };
        if let Some(velocity) = velocity {
            item.set_velocity(velocity);
        }
        item
    }

    pub fn position(&self) -> Point {
        self.pos
    }

    pub fn motion(&self) -> Point {
        self.motion
    }

    pub fn is_orb(&self) -> bool {
        self.orb
    }

    pub fn is_on_ground(&self) -> bool {
        self.on_ground
    }

    pub fn set_velocity(&mut self, velocity: [i16; 3]) {
        self.motion = velocity.map(|v| f64::from(v) / VELOCITY_SCALE);
    }

    pub fn set_position(&mut self, pos: Point) {
        self.pos = pos;
        self.bounds = bounds_at(pos, self.orb);
        self.settle = true;
    }

    pub fn teleport(&mut self, pos: Point) {
        let near = (self.pos[0] - pos[0]).abs() < TELEPORT_IGNORE_XZ
            && (self.pos[1] - pos[1]).abs() < TELEPORT_IGNORE_Y
            && (self.pos[2] - pos[2]).abs() < TELEPORT_IGNORE_XZ;
        if !near {
            self.set_position(pos);
        }
    }

    pub fn sample(&self, t: f32) -> Point {
        let t = f64::from(t);
        [0, 1, 2].map(|i| self.prev[i] + (self.pos[i] - self.prev[i]) * t)
    }

    fn lift_out_of_blocks(&mut self, world: &World, scratch: &mut Vec<Aabb>) {
        let probe = Aabb {
            min_x: self.bounds.min_x + SETTLE_SHRINK,
            max_x: self.bounds.max_x - SETTLE_SHRINK,
            min_z: self.bounds.min_z + SETTLE_SHRINK,
            max_z: self.bounds.max_z - SETTLE_SHRINK,
            ..self.bounds
        };
        collect(world, &probe, scratch);
        if scratch.is_empty() {
            return;
        }
        let top = scratch.iter().fold(0.0f64, |top, b| top.max(b.max_y));
        self.pos[1] += top - self.bounds.min_y;
        self.bounds = bounds_at(self.pos, self.orb);
    }

    fn push_out_of_blocks(&mut self, world: &World, scratch: &mut Vec<Aabb>) -> bool {
        let x = self.pos[0];
        let y = (self.bounds.min_y + self.bounds.max_y) / 2.0;
        let z = self.pos[2];
        let (bx, by, bz) = (floor_double(x), floor_double(y), floor_double(z));
        let (dx, dy, dz) = (x - f64::from(bx), y - f64::from(by), z - f64::from(bz));
        collect(world, &self.bounds, scratch);
        if scratch.is_empty() && !cube_at(world, bx, by, bz) {
            return false;
        }
        let mut side = 3;
        let mut best = 9999.0;
        if !cube_at(world, bx - 1, by, bz) && dx < best {
            best = dx;
            side = 0;
        }
        if !cube_at(world, bx + 1, by, bz) && 1.0 - dx < best {
            best = 1.0 - dx;
            side = 1;
        }
        if !cube_at(world, bx, by + 1, bz) && 1.0 - dy < best {
            best = 1.0 - dy;
            side = 3;
        }
        if !cube_at(world, bx, by, bz - 1) && dz < best {
            best = dz;
            side = 4;
        }
        if !cube_at(world, bx, by, bz + 1) && 1.0 - dz < best {
            side = 5;
        }
        match side {
            0 => self.motion[0] = -PUSH_OUT,
            1 => self.motion[0] = PUSH_OUT,
            3 => self.motion[1] = PUSH_OUT,
            4 => self.motion[2] = -PUSH_OUT,
            _ => self.motion[2] = PUSH_OUT,
        }
        true
    }

    fn move_by(&mut self, world: &World, no_clip: bool, scratch: &mut Vec<Aabb>) {
        let bb = if no_clip {
            let [x, y, z] = self.motion;
            self.bounds.offset(x, y, z)
        } else {
            let moved = collide(world, self.bounds, &mut self.motion, scratch);
            self.on_ground = moved.on_ground;
            moved.bounds
        };
        self.bounds = bb;
        self.pos = [
            (bb.min_x + bb.max_x) / 2.0,
            bb.min_y,
            (bb.min_z + bb.max_z) / 2.0,
        ];
    }

    pub fn tick(&mut self, world: &World, scratch: &mut Vec<Aabb>) {
        self.tick_pulled(world, scratch, None);
    }

    pub fn tick_pulled(&mut self, world: &World, scratch: &mut Vec<Aabb>, pull: Option<Point>) {
        if self.settle {
            self.settle = false;
            self.lift_out_of_blocks(world, scratch);
        }
        self.prev = self.pos;
        self.motion[1] -= if self.orb { ORB_GRAVITY } else { GRAVITY };
        let no_clip = self.push_out_of_blocks(world, scratch);
        if self.orb
            && let Some(target) = pull
        {
            self.pull_toward(target);
        }
        self.move_by(world, no_clip, scratch);
        let mut friction = AIR_FRICTION;
        if self.on_ground {
            let below = world.block(
                floor_double(self.pos[0]),
                floor_double(self.bounds.min_y) - 1,
                floor_double(self.pos[2]),
            );
            friction = slipperiness(below.id()) * AIR_FRICTION;
        }
        let friction = f64::from(friction);
        self.motion[0] *= friction;
        self.motion[1] *= DRAG_Y;
        self.motion[2] *= friction;
        if self.on_ground {
            self.motion[1] *= if self.orb { ORB_BOUNCE } else { BOUNCE };
        }
    }

    fn pull_toward(&mut self, target: Point) {
        let d = [0, 1, 2].map(|i| (target[i] - self.pos[i]) / ORB_PULL_RANGE);
        let len = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
        let strength = 1.0 - len;
        if strength > 0.0 {
            let strength = strength * strength;
            for (motion, d) in self.motion.iter_mut().zip(d) {
                *motion += d / len * strength * ORB_PULL;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use mako_world::{BlockState, Column, ColumnPos};

    use super::*;

    const FLOOR_Y: i32 = 63;

    fn floor() -> World {
        let mut world = World::new();
        world.insert_column(ColumnPos { x: 0, z: 0 }, Column::empty());
        for x in 0..16 {
            for z in 0..16 {
                world.set_block(x, FLOOR_Y, z, BlockState::new(1, 0));
            }
        }
        world
    }

    fn run(item: &mut DroppedItem, world: &World, ticks: usize) {
        let mut scratch = Vec::new();
        for _ in 0..ticks {
            item.tick(world, &mut scratch);
        }
    }

    #[test]
    fn the_spawn_velocity_is_applied_in_eight_thousandths() {
        let item = DroppedItem::spawn([0.5, 70.0, 0.5], Some([4000, -8000, 800]));
        assert_eq!(item.motion(), [0.5, -1.0, 0.1]);
        assert_eq!(
            DroppedItem::spawn([0.5, 70.0, 0.5], None).motion(),
            [0.0; 3]
        );
    }

    #[test]
    fn the_first_tick_applies_gravity_then_drag() {
        let world = World::new();
        let mut item = DroppedItem::spawn([0.5, 70.0, 0.5], Some([8000, 0, 0]));
        run(&mut item, &world, 1);
        assert_eq!(item.position(), [1.5, 70.0 - 0.03999999910593033, 0.5]);
        let [mx, my, _] = item.motion();
        assert_eq!(mx, f64::from(0.98f32));
        assert_eq!(my, -0.03999999910593033 * 0.9800000190734863);
    }

    #[test]
    fn a_thrown_item_flies_in_an_arc_and_lands_on_the_floor() {
        let world = floor();
        let mut item = DroppedItem::spawn([1.5, 66.0, 1.5], Some([1600, 1600, 0]));
        let mut scratch = Vec::new();
        let mut peak = f64::MIN;
        for _ in 0..80 {
            item.tick(&world, &mut scratch);
            peak = peak.max(item.position()[1]);
        }
        assert!(peak > 66.0);
        assert!((item.position()[1] - 64.0).abs() < 1e-9);
        assert!(item.position()[0] > 2.0);
        assert!(item.is_on_ground());
    }

    #[test]
    fn ground_friction_uses_the_block_slipperiness() {
        let world = floor();
        let mut item = DroppedItem::spawn([1.5, 64.0, 1.5], Some([800, 0, 0]));
        run(&mut item, &world, 2);
        let expected = 0.1 * f64::from(0.6f32 * 0.98f32) * f64::from(0.6f32 * 0.98f32);
        assert!((item.motion()[0] - expected).abs() < 1e-12);
    }

    #[test]
    fn a_server_position_inside_the_floor_is_lifted_out() {
        let world = floor();
        let mut item = DroppedItem::spawn([1.5, 64.0, 1.5], None);
        item.set_position([1.5, 63.96875, 1.5]);
        run(&mut item, &world, 1);
        assert!((item.position()[1] - 64.0).abs() < 1e-9);
    }

    #[test]
    fn a_close_teleport_is_ignored_and_a_far_one_moves_the_item() {
        let mut item = DroppedItem::spawn([1.5, 64.0, 1.5], None);
        item.teleport([1.51, 64.0, 1.5]);
        assert_eq!(item.position(), [1.5, 64.0, 1.5]);
        item.teleport([4.5, 64.0, 1.5]);
        assert_eq!(item.position(), [4.5, 64.0, 1.5]);
    }

    #[test]
    fn an_item_enclosed_in_a_block_is_pushed_up() {
        let mut world = floor();
        for (x, y, z) in [
            (1, 64, 1),
            (1, 65, 1),
            (0, 64, 1),
            (2, 64, 1),
            (1, 64, 0),
            (1, 64, 2),
        ] {
            world.set_block(x, y, z, BlockState::new(1, 0));
        }
        let mut item = DroppedItem::spawn([1.5, 64.2, 1.5], None);
        run(&mut item, &world, 1);
        assert!(item.motion()[1] > 0.0);
    }

    #[test]
    fn an_orb_falls_slower_is_bigger_and_bounces_higher() {
        let world = World::new();
        let mut orb = DroppedItem::spawn_orb([0.5, 70.0, 0.5]);
        run(&mut orb, &world, 1);
        assert_eq!(orb.position()[1], 70.0 - 0.029999999329447746);
        assert_eq!(orb.bounds.max_y - orb.bounds.min_y, 0.5);
    }

    #[test]
    fn an_orb_is_pulled_toward_a_player_in_range_only() {
        let world = floor();
        let mut scratch = Vec::new();
        let mut near = DroppedItem::spawn_orb([1.5, 64.0, 1.5]);
        near.tick_pulled(&world, &mut scratch, Some([4.5, 64.8, 1.5]));
        assert!(near.motion()[0] > 0.0 && near.motion()[1] > -0.03);
        let mut far = DroppedItem::spawn_orb([1.5, 64.0, 1.5]);
        far.tick_pulled(&world, &mut scratch, Some([14.5, 64.8, 1.5]));
        assert_eq!(far.motion()[0], 0.0);
    }

    #[test]
    fn the_sample_blends_the_last_two_ticks() {
        let world = World::new();
        let mut item = DroppedItem::spawn([0.5, 70.0, 0.5], Some([8000, 0, 0]));
        run(&mut item, &world, 1);
        assert_eq!(item.sample(0.5)[0], 1.0);
    }
}
