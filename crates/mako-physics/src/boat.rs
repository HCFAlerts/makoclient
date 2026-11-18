use std::f64::consts::PI;

use mako_world::{BlockState, World};

use crate::aabb::Aabb;
use crate::combat::{Point, entity_box};
use crate::math::floor_double;
use crate::shapes::{collision_boxes, is_water};

const WIDTH: f32 = 1.5;
const HEIGHT: f32 = 0.6;
const WATER_SLICES: i32 = 5;
const SLICE_DROP: f64 = 0.125;
const BUOYANCY: f64 = 0.03999999910593033;
const SUBMERGED_LIFT: f64 = 0.007000000216066837;
const PADDLE: f64 = 0.05000000074505806;
const MAX_SPEED: f64 = 0.35;
const MIN_MULTIPLIER: f64 = 0.07;
const MULTIPLIER_DIVISOR: f64 = 35.0;
const GROUND_DRAG: f64 = 0.5;
const DRAG_XZ: f64 = 0.9900000095367432;
const DRAG_Y: f64 = 0.949999988079071;
const CRASH_SPEED: f64 = 0.2;
const TURN_THRESHOLD: f64 = 0.001;
const MAX_TURN: f64 = 20.0;
const CORNER_SPREAD: f64 = 0.8;
const RIDER_SHIFT: f64 = 0.4;
const SNOW_LAYER: u16 = 78;
const LILY_PAD: u16 = 111;
const SLIME: u16 = 165;
const SLIME_PROBE: f64 = 0.20000000298023224;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Boat {
    pub pos: Point,
    pub motion: Point,
    pub yaw: f32,
    pub on_ground: bool,
    speed: f64,
    bb: Aabb,
}

fn wrap_degrees(angle: f64) -> f64 {
    let mut a = angle % 360.0;
    if a >= 180.0 {
        a -= 360.0;
    }
    if a < -180.0 {
        a += 360.0;
    }
    a
}

fn in_water(world: &World, bb: &Aabb) -> bool {
    for x in floor_double(bb.min_x)..floor_double(bb.max_x + 1.0) {
        for y in floor_double(bb.min_y)..floor_double(bb.max_y + 1.0) {
            for z in floor_double(bb.min_z)..floor_double(bb.max_z + 1.0) {
                let state = world.block(x, y, z);
                if !is_water(state.id()) {
                    continue;
                }
                let mut top = f64::from(y + 1);
                if state.meta() < 8 {
                    top = f64::from(y + 1) - f64::from(state.meta()) / 8.0;
                }
                if top >= bb.min_y {
                    return true;
                }
            }
        }
    }
    false
}

pub(crate) fn collect(world: &World, bb: &Aabb, out: &mut Vec<Aabb>) {
    out.clear();
    for x in floor_double(bb.min_x)..floor_double(bb.max_x + 1.0) {
        for z in floor_double(bb.min_z)..floor_double(bb.max_z + 1.0) {
            for y in (floor_double(bb.min_y) - 1)..floor_double(bb.max_y + 1.0) {
                let state = world.block(x, y, z);
                if !state.is_air() {
                    collision_boxes(world, x, y, z, state, bb, out);
                }
            }
        }
    }
}

impl Boat {
    pub fn new(pos: Point, yaw: f32, motion: Point, on_ground: bool) -> Self {
        Self {
            pos,
            motion,
            yaw,
            on_ground,
            speed: MIN_MULTIPLIER,
            bb: entity_box(pos[0], pos[1], pos[2], WIDTH, HEIGHT),
        }
    }

    pub fn set_position(&mut self, pos: Point) {
        self.pos = pos;
        self.bb = entity_box(pos[0], pos[1], pos[2], WIDTH, HEIGHT);
    }

    fn bounds(&self) -> Aabb {
        self.bb
    }

    pub fn rider_anchor(&self) -> Point {
        let turn = f64::from(self.yaw) * PI / 180.0;
        [
            self.pos[0] + turn.cos() * RIDER_SHIFT,
            self.pos[1],
            self.pos[2] + turn.sin() * RIDER_SHIFT,
        ]
    }

    fn water_depth(&self, world: &World) -> f64 {
        let bb = self.bounds();
        let mut depth = 0.0;
        for i in 0..WATER_SLICES {
            let low = bb.min_y + (bb.max_y - bb.min_y) * f64::from(i) / f64::from(WATER_SLICES)
                - SLICE_DROP;
            let high = bb.min_y
                + (bb.max_y - bb.min_y) * f64::from(i + 1) / f64::from(WATER_SLICES)
                - SLICE_DROP;
            let slice = Aabb::new(bb.min_x, low, bb.min_z, bb.max_x, high, bb.max_z);
            if in_water(world, &slice) {
                depth += 1.0 / f64::from(WATER_SLICES);
            }
        }
        depth
    }

    fn crush_snow_and_lilies(&self, world: &mut World, cleared: &mut Vec<[i32; 3]>) {
        for corner in 0..4 {
            let x = floor_double(self.pos[0] + (f64::from(corner % 2) - 0.5) * CORNER_SPREAD);
            let z = floor_double(self.pos[2] + (f64::from(corner / 2) - 0.5) * CORNER_SPREAD);
            for dy in 0..2 {
                let y = floor_double(self.pos[1]) + dy;
                if matches!(world.block(x, y, z).id(), SNOW_LAYER | LILY_PAD) {
                    world.set_block(x, y, z, BlockState::new(0, 0));
                    cleared.push([x, y, z]);
                }
            }
        }
    }

    fn move_by(&mut self, world: &World, scratch: &mut Vec<Aabb>) -> bool {
        let [wanted_x, wanted_y, wanted_z] = self.motion;
        let (mut vx, mut vy, mut vz) = (wanted_x, wanted_y, wanted_z);
        let mut bb = self.bounds();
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
        self.bb = bb;
        self.pos = [
            (bb.min_x + bb.max_x) / 2.0,
            bb.min_y,
            (bb.min_z + bb.max_z) / 2.0,
        ];
        self.on_ground = wanted_y != vy && wanted_y < 0.0;
        if wanted_x != vx {
            self.motion[0] = 0.0;
        }
        if wanted_z != vz {
            self.motion[2] = 0.0;
        }
        if wanted_y != vy {
            let below = world.block(
                floor_double(self.pos[0]),
                floor_double(self.pos[1] - SLIME_PROBE),
                floor_double(self.pos[2]),
            );
            if below.id() == SLIME && self.motion[1] < 0.0 {
                self.motion[1] = -self.motion[1];
            } else {
                self.motion[1] = 0.0;
            }
        }
        wanted_x != vx || wanted_z != vz
    }

    pub fn tick(
        &mut self,
        world: &mut World,
        rider_forward: f32,
        rider_yaw: f32,
        scratch: &mut Vec<Aabb>,
        cleared: &mut Vec<[i32; 3]>,
    ) {
        let prev = self.pos;
        let depth = self.water_depth(world);
        let old_speed = (self.motion[0] * self.motion[0] + self.motion[2] * self.motion[2]).sqrt();
        if depth < 1.0 {
            let lift = depth * 2.0 - 1.0;
            self.motion[1] += BUOYANCY * lift;
        } else {
            if self.motion[1] < 0.0 {
                self.motion[1] /= 2.0;
            }
            self.motion[1] += SUBMERGED_LIFT;
        }
        if rider_forward != 0.0 {
            let facing = f64::from(rider_yaw * std::f32::consts::PI / 180.0);
            let power = f64::from(rider_forward);
            self.motion[0] += -facing.sin() * self.speed * power * PADDLE;
            self.motion[2] += facing.cos() * self.speed * power * PADDLE;
        }
        let mut speed = (self.motion[0] * self.motion[0] + self.motion[2] * self.motion[2]).sqrt();
        if speed > MAX_SPEED {
            let scale = MAX_SPEED / speed;
            self.motion[0] *= scale;
            self.motion[2] *= scale;
            speed = MAX_SPEED;
        }
        if speed > old_speed && self.speed < MAX_SPEED {
            self.speed += (MAX_SPEED - self.speed) / MULTIPLIER_DIVISOR;
            if self.speed > MAX_SPEED {
                self.speed = MAX_SPEED;
            }
        } else {
            self.speed -= (self.speed - MIN_MULTIPLIER) / MULTIPLIER_DIVISOR;
            if self.speed < MIN_MULTIPLIER {
                self.speed = MIN_MULTIPLIER;
            }
        }
        self.crush_snow_and_lilies(world, cleared);
        if self.on_ground {
            self.motion = self.motion.map(|m| m * GROUND_DRAG);
        }
        let crashed = self.move_by(world, scratch);
        if !(crashed && old_speed > CRASH_SPEED) {
            self.motion[0] *= DRAG_XZ;
            self.motion[1] *= DRAG_Y;
            self.motion[2] *= DRAG_XZ;
        }
        let mut heading = f64::from(self.yaw);
        let dx = prev[0] - self.pos[0];
        let dz = prev[2] - self.pos[2];
        if dx * dx + dz * dz > TURN_THRESHOLD {
            heading = f64::from((dz.atan2(dx) * 180.0 / PI) as f32);
        }
        let turn = wrap_degrees(heading - f64::from(self.yaw)).clamp(-MAX_TURN, MAX_TURN);
        self.yaw = ((f64::from(self.yaw) + turn) as f32) % 360.0;
    }
}

#[cfg(test)]
mod tests {
    use mako_world::{Column, ColumnPos};

    use super::*;

    fn lake() -> World {
        let mut world = World::new();
        world.insert_column(ColumnPos { x: 0, z: 0 }, Column::empty());
        for x in 0..16 {
            for z in 0..16 {
                world.set_block(x, 60, z, BlockState::new(3, 0));
                world.set_block(x, 61, z, BlockState::new(9, 0));
            }
        }
        world
    }

    fn run(boat: &mut Boat, world: &mut World, paddling: bool, ticks: usize) {
        let forward = if paddling { 1.0 } else { 0.0 };
        let mut scratch = Vec::new();
        let mut cleared = Vec::new();
        for _ in 0..ticks {
            boat.tick(world, forward, 0.0, &mut scratch, &mut cleared);
        }
    }

    #[test]
    fn a_resting_boat_floats_near_the_surface() {
        let mut world = lake();
        let mut boat = Boat::new([8.0, 61.5, 8.0], 0.0, [0.0; 3], false);
        run(&mut boat, &mut world, false, 200);
        assert!((61.6..62.2).contains(&boat.pos[1]), "{:?}", boat.pos);
        assert!(boat.motion[1].abs() < 0.05);
        assert_eq!((boat.pos[0], boat.pos[2]), (8.0, 8.0));
    }

    #[test]
    fn paddling_forward_moves_toward_the_rider_facing_and_caps_speed() {
        let mut world = lake();
        let mut boat = Boat::new([2.0, 61.8, 2.0], 0.0, [0.0; 3], false);
        run(&mut boat, &mut world, true, 1);
        assert!(boat.motion[0].abs() < 1e-12);
        assert!(boat.motion[2] > 0.0);
        run(&mut boat, &mut world, true, 40);
        let speed = (boat.motion[0].powi(2) + boat.motion[2].powi(2)).sqrt();
        assert!(speed <= MAX_SPEED, "{speed}");
        assert!(boat.pos[2] > 4.0);
    }

    #[test]
    fn the_multiplier_creeps_between_its_limits() {
        let mut world = lake();
        let mut boat = Boat::new([8.0, 61.8, 8.0], 0.0, [0.0; 3], false);
        run(&mut boat, &mut world, true, 1);
        assert_eq!(
            boat.speed,
            MIN_MULTIPLIER + (MAX_SPEED - MIN_MULTIPLIER) / 35.0
        );
        run(&mut boat, &mut world, false, 400);
        assert!((boat.speed - MIN_MULTIPLIER).abs() < 1e-3);
    }

    #[test]
    fn the_hull_turns_toward_its_motion_at_most_twenty_degrees_a_tick() {
        let mut world = lake();
        let mut boat = Boat::new([8.0, 61.8, 8.0], 0.0, [0.0, 0.0, 0.2], false);
        run(&mut boat, &mut world, false, 1);
        assert_eq!(boat.yaw, -20.0);
        run(&mut boat, &mut world, false, 3);
        assert_eq!(boat.yaw, -80.0);
    }

    #[test]
    fn the_rider_sits_four_tenths_along_the_hull() {
        let boat = Boat::new([1.0, 2.0, 3.0], 0.0, [0.0; 3], false);
        assert_eq!(boat.rider_anchor(), [1.4, 2.0, 3.0]);
        let boat = Boat::new([1.0, 2.0, 3.0], 90.0, [0.0; 3], false);
        let anchor = boat.rider_anchor();
        assert!((anchor[0] - 1.0).abs() < 1e-12 && (anchor[2] - 3.4).abs() < 1e-12);
    }

    #[test]
    fn the_hull_crushes_snow_layers_and_lily_pads() {
        let mut world = lake();
        world.set_block(8, 62, 8, BlockState::new(111, 0));
        let mut boat = Boat::new([8.2, 61.8, 8.2], 0.0, [0.0; 3], false);
        let mut cleared = Vec::new();
        boat.tick(&mut world, 0.0, 0.0, &mut Vec::new(), &mut cleared);
        assert_eq!(world.block(8, 62, 8).id(), 0);
        assert_eq!(cleared, [[8, 62, 8]]);
    }
}
