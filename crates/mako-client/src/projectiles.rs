// Started by Grok Bot as a first pass at the "Projectiles" item in docs/13-vanilla-checklist.md; review it and take it over freely.

use std::collections::HashMap;

use glam::Vec3;
use mako_physics::{Aabb, collision_boxes, is_water};
use mako_render::projectiles::ArrowInstance;
use mako_render::{Camera, EntityMesh};
use mako_world::{BlockState, Entities, Entity, EntityKind, FixedPos, World};

use crate::items::ItemIcons;
use crate::sim::TICK_SECONDS;

pub const OBJECT_ARROW: u8 = 60;
pub const OBJECT_SNOWBALL: u8 = 61;
pub const OBJECT_EGG: u8 = 62;
pub const OBJECT_ENDER_PEARL: u8 = 65;
pub const OBJECT_POTION: u8 = 73;
pub const OBJECT_EXP_BOTTLE: u8 = 75;
pub const OBJECT_FISHING_BOBBER: u8 = 90;

const ITEM_SNOWBALL: u16 = 332;
const ITEM_EGG: u16 = 344;
const ITEM_ENDER_PEARL: u16 = 368;
const ITEM_POTION: u16 = 373;
const ITEM_EXP_BOTTLE: u16 = 384;

const VELOCITY_SCALE: f64 = 8000.0;
const THROWN_GRAVITY: f64 = 0.03;
const POTION_GRAVITY: f64 = 0.05;
const EXP_BOTTLE_GRAVITY: f64 = 0.07;
const THROWN_DRAG: f64 = 0.99;
const THROWN_WATER_DRAG: f64 = 0.8;
const ARROW_GRAVITY: f64 = 0.05;
const ARROW_DRAG: f64 = 0.99;
const ARROW_WATER_DRAG: f64 = 0.6;
const ARROW_BACK_OFF: f64 = 0.05;
const ARROW_SHAKE_TICKS: i32 = 7;
const BOBBER_GRAVITY: f64 = 0.04;
const BOBBER_DRAG: f64 = 0.92;
const ROTATION_FOLLOW: f32 = 0.2;
const LERP_STEPS: u32 = 3;
const MAX_CATCH_UP_TICKS: u32 = 10;
const HIT_STEP: f64 = 1.0 / 16.0;
const HIT_REFINE: u32 = 8;
const PROBE: f64 = 1.0e-4;
const ROD_HAND_SIDE: f32 = 0.36;
const ROD_HAND_DROP: f32 = 0.045;
const ROD_HAND_FORWARD: f32 = 0.4;
const ROD_EYE_HEIGHT: f32 = 1.62;
const ROD_SNEAK_DROP: f32 = 0.08;
const ROD_BELOW_EYE: f32 = 0.45;
const ROD_SIDE: f32 = 0.35;
const ROD_FORWARD: f32 = 0.8;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ProjectileView {
    pub eye: Vec3,
    pub right: Vec3,
    pub up: Vec3,
}

pub fn first_person_rod_hand(camera: &Camera) -> Vec3 {
    let forward = camera.forward();
    let right = forward.cross(Vec3::Y).normalize_or_zero();
    let up = right.cross(forward).normalize_or_zero();
    let fov = camera.fov_y.to_degrees() / 100.0;
    camera.position + right * (ROD_HAND_SIDE * fov) - up * (ROD_HAND_DROP * fov)
        + forward * ROD_HAND_FORWARD
}

pub fn rod_hand(feet: Vec3, body_yaw: f32, sneaking: bool) -> Vec3 {
    let (sin, cos) = body_yaw.to_radians().sin_cos();
    let eye = if sneaking {
        ROD_EYE_HEIGHT - ROD_SNEAK_DROP
    } else {
        ROD_EYE_HEIGHT
    };
    feet + Vec3::new(
        -cos * ROD_SIDE - sin * ROD_FORWARD,
        eye - ROD_BELOW_EYE,
        -sin * ROD_SIDE + cos * ROD_FORWARD,
    )
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Kind {
    Arrow,
    Thrown {
        item: u16,
        damage: i16,
        gravity: f64,
    },
    Bobber {
        angler: i32,
    },
}

pub fn kind_of(entity: &Entity) -> Option<Kind> {
    let EntityKind::Object { kind, data } = entity.kind else {
        return None;
    };
    let thrown = |item, damage, gravity| Kind::Thrown {
        item,
        damage,
        gravity,
    };
    Some(match kind {
        OBJECT_ARROW => Kind::Arrow,
        OBJECT_SNOWBALL => thrown(ITEM_SNOWBALL, 0, THROWN_GRAVITY),
        OBJECT_EGG => thrown(ITEM_EGG, 0, THROWN_GRAVITY),
        OBJECT_ENDER_PEARL => thrown(ITEM_ENDER_PEARL, 0, THROWN_GRAVITY),
        OBJECT_POTION => thrown(
            ITEM_POTION,
            i16::try_from(data).unwrap_or(0),
            POTION_GRAVITY,
        ),
        OBJECT_EXP_BOTTLE => thrown(ITEM_EXP_BOTTLE, 0, EXP_BOTTLE_GRAVITY),
        OBJECT_FISHING_BOBBER => Kind::Bobber { angler: data },
        _ => return None,
    })
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sample {
    pub position: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    pub shake: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Projectile {
    pub kind: Kind,
    pos: [f64; 3],
    prev: [f64; 3],
    motion: [f64; 3],
    yaw: f32,
    pitch: f32,
    prev_yaw: f32,
    prev_pitch: f32,
    stuck: Option<([i32; 3], BlockState)>,
    shake: i32,
    seen_pos: FixedPos,
    seen_velocity: u8,
    lerp: Option<([f64; 3], u32)>,
}

fn blocks(pos: FixedPos) -> [f64; 3] {
    let (x, y, z) = pos.to_blocks();
    [x, y, z]
}

fn motion_angles(m: [f64; 3]) -> (f32, f32) {
    let horizontal = (m[0] * m[0] + m[2] * m[2]).sqrt();
    (
        m[0].atan2(m[2]).to_degrees() as f32,
        m[1].atan2(horizontal).to_degrees() as f32,
    )
}

fn unwrap_towards(prev: f32, current: f32) -> f32 {
    let mut prev = prev;
    while current - prev < -180.0 {
        prev -= 360.0;
    }
    while current - prev >= 180.0 {
        prev += 360.0;
    }
    prev
}

fn cell(p: [f64; 3]) -> [i32; 3] {
    p.map(|c| c.floor() as i32)
}

fn in_water(world: &World, p: [f64; 3]) -> bool {
    let [x, y, z] = cell(p);
    is_water(world.block(x, y, z).id())
}

fn solid_at(world: &World, p: [f64; 3], scratch: &mut Vec<Aabb>) -> Option<([i32; 3], BlockState)> {
    let [x, y, z] = cell(p);
    let state = world.block(x, y, z);
    if state.id() == 0 {
        return None;
    }
    scratch.clear();
    let probe = Aabb::new(
        p[0] - PROBE,
        p[1] - PROBE,
        p[2] - PROBE,
        p[0] + PROBE,
        p[1] + PROBE,
        p[2] + PROBE,
    );
    collision_boxes(world, x, y, z, state, &probe, scratch);
    (!scratch.is_empty()).then_some(([x, y, z], state))
}

fn lerp3(a: [f64; 3], b: [f64; 3], t: f64) -> [f64; 3] {
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
    ]
}

fn first_hit(
    world: &World,
    start: [f64; 3],
    end: [f64; 3],
    scratch: &mut Vec<Aabb>,
) -> Option<([f64; 3], [i32; 3], BlockState)> {
    let d = [end[0] - start[0], end[1] - start[1], end[2] - start[2]];
    let length = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
    if !length.is_finite() || length < 1.0e-9 {
        return None;
    }
    let steps = (length / HIT_STEP).ceil().clamp(1.0, 1024.0) as u32;
    let mut outside = 0.0;
    for i in 1..=steps {
        let t = f64::from(i) / f64::from(steps);
        if let Some(mut found) = solid_at(world, lerp3(start, end, t), scratch) {
            let mut inside = t;
            for _ in 0..HIT_REFINE {
                let mid = (outside + inside) / 2.0;
                match solid_at(world, lerp3(start, end, mid), scratch) {
                    Some(hit) => {
                        inside = mid;
                        found = hit;
                    }
                    None => outside = mid,
                }
            }
            return Some((lerp3(start, end, inside), found.0, found.1));
        }
        outside = t;
    }
    None
}

impl Projectile {
    pub fn new(entity: &Entity, kind: Kind) -> Self {
        let pos = blocks(entity.pos);
        let motion = entity.velocity.map(|v| f64::from(v) / VELOCITY_SCALE);
        let (mut yaw, mut pitch) = (entity.yaw_degrees(), entity.pitch_degrees());
        if kind == Kind::Arrow && motion != [0.0; 3] {
            (yaw, pitch) = motion_angles(motion);
        }
        Self {
            kind,
            pos,
            prev: pos,
            motion,
            yaw,
            pitch,
            prev_yaw: yaw,
            prev_pitch: pitch,
            stuck: None,
            shake: 0,
            seen_pos: entity.pos,
            seen_velocity: entity.velocity_updates,
            lerp: None,
        }
    }

    fn sync(&mut self, entity: &Entity) {
        if entity.velocity_updates != self.seen_velocity {
            self.seen_velocity = entity.velocity_updates;
            self.motion = entity.velocity.map(|v| f64::from(v) / VELOCITY_SCALE);
            if self.kind == Kind::Arrow && self.prev_yaw == 0.0 && self.prev_pitch == 0.0 {
                (self.yaw, self.pitch) = motion_angles(self.motion);
                (self.prev_yaw, self.prev_pitch) = (self.yaw, self.pitch);
            }
        }
        if entity.pos != self.seen_pos {
            self.seen_pos = entity.pos;
            let target = blocks(entity.pos);
            match self.kind {
                Kind::Bobber { .. } => self.lerp = Some((target, LERP_STEPS)),
                Kind::Arrow => {
                    self.pos = target;
                    self.yaw = entity.yaw_degrees();
                    self.pitch = entity.pitch_degrees();
                }
                Kind::Thrown { .. } => self.pos = target,
            }
        }
    }

    fn tick(&mut self, world: &World, scratch: &mut Vec<Aabb>) {
        self.prev = self.pos;
        self.prev_yaw = self.yaw;
        self.prev_pitch = self.pitch;
        match self.kind {
            Kind::Arrow => self.tick_arrow(world, scratch),
            Kind::Thrown { gravity, .. } => {
                self.advance_by_motion();
                let drag = if in_water(world, self.pos) {
                    THROWN_WATER_DRAG
                } else {
                    THROWN_DRAG
                };
                self.motion = self.motion.map(|m| m * drag);
                self.motion[1] -= gravity;
            }
            Kind::Bobber { .. } => self.tick_bobber(world, scratch),
        }
    }

    fn advance_by_motion(&mut self) {
        for (p, m) in self.pos.iter_mut().zip(self.motion) {
            *p += m;
        }
    }

    fn tick_arrow(&mut self, world: &World, scratch: &mut Vec<Aabb>) {
        if self.shake > 0 {
            self.shake -= 1;
        }
        if let Some(([x, y, z], state)) = self.stuck {
            if world.block(x, y, z) == state {
                return;
            }
            self.stuck = None;
            self.motion = [0.0; 3];
        } else if let Some(found) = solid_at(world, self.pos, scratch) {
            self.stuck = Some(found);
            return;
        }
        let end = [
            self.pos[0] + self.motion[0],
            self.pos[1] + self.motion[1],
            self.pos[2] + self.motion[2],
        ];
        let hit = first_hit(world, self.pos, end, scratch);
        if let Some((point, block, state)) = hit {
            let m = [
                point[0] - self.pos[0],
                point[1] - self.pos[1],
                point[2] - self.pos[2],
            ];
            let length = (m[0] * m[0] + m[1] * m[1] + m[2] * m[2]).sqrt();
            self.motion = m;
            self.pos = if length > 0.0 {
                [0, 1, 2].map(|i| point[i] - m[i] / length * ARROW_BACK_OFF)
            } else {
                point
            };
            self.stuck = Some((block, state));
            self.shake = ARROW_SHAKE_TICKS;
        } else {
            self.advance_by_motion();
        }
        let (yaw, pitch) = motion_angles(self.motion);
        self.prev_yaw = unwrap_towards(self.prev_yaw, yaw);
        self.prev_pitch = unwrap_towards(self.prev_pitch, pitch);
        self.yaw = self.prev_yaw + (yaw - self.prev_yaw) * ROTATION_FOLLOW;
        self.pitch = self.prev_pitch + (pitch - self.prev_pitch) * ROTATION_FOLLOW;
        if hit.is_none() {
            let drag = if in_water(world, self.pos) {
                ARROW_WATER_DRAG
            } else {
                ARROW_DRAG
            };
            self.motion = self.motion.map(|m| m * drag);
            self.motion[1] -= ARROW_GRAVITY;
        }
    }

    fn tick_bobber(&mut self, world: &World, scratch: &mut Vec<Aabb>) {
        if let Some((target, steps)) = self.lerp {
            self.pos = lerp3(self.pos, target, 1.0 / f64::from(steps.max(1)));
            self.lerp = (steps > 1).then_some((target, steps - 1));
            return;
        }
        if in_water(world, self.pos) {
            return;
        }
        let next = [
            self.pos[0] + self.motion[0],
            self.pos[1] + self.motion[1],
            self.pos[2] + self.motion[2],
        ];
        if solid_at(world, next, scratch).is_some() {
            self.motion = [0.0; 3];
            return;
        }
        self.pos = next;
        self.motion = self.motion.map(|m| m * BOBBER_DRAG);
        self.motion[1] -= BOBBER_GRAVITY;
    }

    pub fn sample(&self, t: f32) -> Sample {
        let p = lerp3(self.prev, self.pos, f64::from(t));
        Sample {
            position: Vec3::new(p[0] as f32, p[1] as f32, p[2] as f32),
            yaw: self.prev_yaw + (self.yaw - self.prev_yaw) * t,
            pitch: self.prev_pitch + (self.pitch - self.prev_pitch) * t,
            shake: (self.shake as f32 - t).max(0.0),
        }
    }
}

#[derive(Debug, Default)]
pub struct Projectiles {
    accumulator: f64,
    by_id: HashMap<i32, Projectile>,
    scratch: Vec<Aabb>,
}

impl Projectiles {
    pub fn clear(&mut self) {
        self.by_id.clear();
        self.accumulator = 0.0;
    }

    pub fn sync(&mut self, entities: &Entities) {
        self.by_id.retain(|id, p| {
            entities
                .get(*id)
                .and_then(kind_of)
                .is_some_and(|kind| kind == p.kind)
        });
        for (id, entity) in entities.iter() {
            let Some(kind) = kind_of(entity) else {
                continue;
            };
            self.by_id
                .entry(*id)
                .and_modify(|p| p.sync(entity))
                .or_insert_with(|| Projectile::new(entity, kind));
        }
    }

    pub fn advance(&mut self, dt: f32, world: &World) {
        self.accumulator += f64::from(dt.max(0.0));
        let mut ticks = 0;
        while self.accumulator >= TICK_SECONDS {
            self.accumulator -= TICK_SECONDS;
            ticks += 1;
            if ticks > MAX_CATCH_UP_TICKS {
                self.accumulator = 0.0;
                break;
            }
            for projectile in self.by_id.values_mut() {
                projectile.tick(world, &mut self.scratch);
            }
        }
    }

    pub fn partial(&self) -> f32 {
        (self.accumulator / TICK_SECONDS).clamp(0.0, 1.0) as f32
    }

    pub fn draw(
        &self,
        mesh: &mut EntityMesh,
        view: &ProjectileView,
        icons: &ItemIcons,
        hand: impl Fn(i32) -> Option<Vec3>,
    ) {
        let t = self.partial();
        for projectile in self.by_id.values() {
            let sample = projectile.sample(t);
            match projectile.kind {
                Kind::Arrow => mesh.arrow(&ArrowInstance {
                    position: sample.position,
                    yaw: sample.yaw,
                    pitch: sample.pitch,
                    shake: sample.shake,
                }),
                Kind::Thrown { item, damage, .. } => mesh.thrown_item(
                    sample.position,
                    view.right,
                    view.up,
                    icons.sprite_layers(item, damage),
                ),
                Kind::Bobber { angler } => {
                    mesh.bobber(sample.position, view.right, view.up);
                    if let Some(hand) = hand(angler) {
                        mesh.fishing_line(sample.position, hand, view.eye);
                    }
                }
            }
        }
    }

    #[cfg(test)]
    fn iter(&self) -> impl Iterator<Item = (&i32, &Projectile)> {
        self.by_id.iter()
    }

    #[cfg(test)]
    fn get(&self, id: i32) -> Option<&Projectile> {
        self.by_id.get(&id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mako_world::{Column, ColumnPos};

    fn object(kind: u8, data: i32, pos: [f64; 3], velocity: [i16; 3]) -> Entity {
        let fixed = FixedPos {
            x: (pos[0] * 32.0) as i32,
            y: (pos[1] * 32.0) as i32,
            z: (pos[2] * 32.0) as i32,
        };
        let mut entity = Entity::new(EntityKind::Object { kind, data }, fixed, 0, 0);
        entity.velocity = velocity;
        entity
    }

    fn floor_world() -> World {
        let mut world = World::default();
        for cx in -1..3 {
            for cz in -1..1 {
                world.insert_column(ColumnPos { x: cx, z: cz }, Column::empty());
            }
        }
        for x in -4..40 {
            for z in -4..4 {
                world.set_block(x, 60, z, BlockState::new(1, 0));
            }
        }
        world
    }

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1.0e-9
    }

    #[test]
    fn only_projectile_objects_are_tracked() {
        let kind = |k, data| kind_of(&object(k, data, [0.0; 3], [0; 3]));
        assert_eq!(kind(OBJECT_ARROW, 5), Some(Kind::Arrow));
        assert_eq!(
            kind(OBJECT_FISHING_BOBBER, 7),
            Some(Kind::Bobber { angler: 7 })
        );
        assert_eq!(
            kind(OBJECT_POTION, 16_421),
            Some(Kind::Thrown {
                item: ITEM_POTION,
                damage: 16_421,
                gravity: POTION_GRAVITY
            })
        );
        assert!(matches!(
            kind(OBJECT_ENDER_PEARL, 0),
            Some(Kind::Thrown {
                item: ITEM_ENDER_PEARL,
                ..
            })
        ));
        assert_eq!(kind(2, 0), None);
        assert_eq!(kind(OBJECT_ARROW + 3, 0), None);
        let zombie = Entity::new(
            EntityKind::Mob { kind: 54 },
            FixedPos { x: 0, y: 0, z: 0 },
            0,
            0,
        );
        assert_eq!(kind_of(&zombie), None);
    }

    #[test]
    fn a_snowball_moves_then_drags_then_falls_each_tick() {
        let world = World::default();
        let mut entities = Entities::default();
        entities.spawn(1, object(OBJECT_SNOWBALL, 0, [0.5, 80.0, 0.5], [0; 3]));
        let mut projectiles = Projectiles::default();
        projectiles.sync(&entities);
        entities.set_velocity(1, [8000, 4000, 0]);
        projectiles.sync(&entities);
        projectiles.advance(TICK_SECONDS as f32, &world);
        let p = projectiles.get(1).unwrap();
        assert!(close(p.pos[0], 1.5) && close(p.pos[1], 80.5));
        assert!(close(p.motion[0], 0.99) && close(p.motion[1], 0.5 * 0.99 - 0.03));
        projectiles.advance(TICK_SECONDS as f32, &world);
        let p = projectiles.get(1).unwrap();
        assert!(close(p.pos[0], 1.5 + 0.99));
        assert!(close(p.pos[1], 80.5 + 0.5 * 0.99 - 0.03));
        let half = p.sample(0.5).position;
        assert!((half.x - (1.5 + 0.99 / 2.0) as f32).abs() < 1e-4, "{half}");
    }

    #[test]
    fn server_positions_replace_the_guess_and_bobbers_glide_in_three_ticks() {
        let world = World::default();
        let mut entities = Entities::default();
        entities.spawn(1, object(OBJECT_ENDER_PEARL, 0, [0.0, 80.0, 0.0], [0; 3]));
        entities.spawn(
            2,
            object(OBJECT_FISHING_BOBBER, 9, [0.0, 80.0, 0.0], [0; 3]),
        );
        let mut projectiles = Projectiles::default();
        projectiles.sync(&entities);
        entities.teleport(
            1,
            FixedPos {
                x: 96,
                y: 2560,
                z: 0,
            },
            0,
            0,
            false,
        );
        entities.teleport(
            2,
            FixedPos {
                x: 96,
                y: 2560,
                z: 0,
            },
            0,
            0,
            false,
        );
        projectiles.sync(&entities);
        assert!(close(projectiles.get(1).unwrap().pos[0], 3.0));
        let mut xs = Vec::new();
        for _ in 0..3 {
            projectiles.advance(TICK_SECONDS as f32, &world);
            xs.push(projectiles.get(2).unwrap().pos[0]);
        }
        assert!(
            close(xs[0], 1.0) && close(xs[1], 2.0) && close(xs[2], 3.0),
            "{xs:?}"
        );
    }

    #[test]
    fn arrows_turn_towards_their_motion_and_stick_in_blocks() {
        let world = floor_world();
        let mut entities = Entities::default();
        entities.spawn(
            5,
            object(OBJECT_ARROW, 1, [0.5, 62.0, 0.5], [16000, -2400, 0]),
        );
        let mut projectiles = Projectiles::default();
        projectiles.sync(&entities);
        let start = projectiles.get(5).unwrap();
        assert!((start.yaw - 90.0).abs() < 1e-4);
        assert!(start.pitch < 0.0);
        let mut landed = None;
        for tick in 0..40 {
            projectiles.advance(TICK_SECONDS as f32, &world);
            let p = projectiles.get(5).unwrap();
            if p.stuck.is_some() {
                landed = Some((tick, *p));
                break;
            }
        }
        let (_, arrow) = landed.expect("the arrow lands on the floor");
        assert_eq!(arrow.stuck.map(|s| s.0[1]), Some(60));
        assert_eq!(arrow.shake, ARROW_SHAKE_TICKS);
        assert!(
            arrow.pos[1] > 61.0 && arrow.pos[1] < 61.1,
            "{:?}",
            arrow.pos
        );
        assert!(arrow.pitch < 0.0);
        let resting = arrow.pos;
        for _ in 0..10 {
            projectiles.advance(TICK_SECONDS as f32, &world);
        }
        let p = projectiles.get(5).unwrap();
        assert_eq!(p.pos, resting);
        assert_eq!(p.shake, 0);
        assert_eq!(p.sample(0.5).shake, 0.0);
    }

    #[test]
    fn arrow_pitch_follows_a_fifth_of_the_way_each_tick() {
        let world = World::default();
        let mut entities = Entities::default();
        entities.spawn(1, object(OBJECT_ARROW, 1, [0.5, 200.0, 0.5], [8000, 0, 0]));
        let mut projectiles = Projectiles::default();
        projectiles.sync(&entities);
        projectiles.advance(TICK_SECONDS as f32, &world);
        let p = projectiles.get(1).unwrap();
        let (_, target) = motion_angles([1.0, 0.0, 0.0]);
        assert_eq!(target, 0.0);
        assert!(p.pitch.abs() < 1e-6);
        projectiles.advance(TICK_SECONDS as f32, &world);
        let p = projectiles.get(1).unwrap();
        let (_, falling) = motion_angles([0.99, -0.05, 0.0]);
        assert!(
            (p.pitch - falling * ROTATION_FOLLOW).abs() < 1e-4,
            "{}",
            p.pitch
        );
    }

    #[test]
    fn the_rod_hand_is_ahead_and_to_the_right_of_the_body() {
        let feet = Vec3::new(0.0, 64.0, 0.0);
        let hand = rod_hand(feet, 0.0, false);
        assert!((hand.z - ROD_FORWARD).abs() < 1e-6 && (hand.x + ROD_SIDE).abs() < 1e-6);
        assert!((hand.y - (64.0 + ROD_EYE_HEIGHT - ROD_BELOW_EYE)).abs() < 1e-5);
        assert!(rod_hand(feet, 0.0, true).y < hand.y);
        let turned = rod_hand(feet, 90.0, false);
        assert!((turned.x + ROD_FORWARD).abs() < 1e-5, "{turned}");
    }

    #[test]
    fn destroyed_or_replaced_entities_are_dropped() {
        let mut entities = Entities::default();
        entities.spawn(1, object(OBJECT_SNOWBALL, 0, [0.0; 3], [0; 3]));
        entities.spawn(2, object(OBJECT_ARROW, 1, [0.0; 3], [0; 3]));
        let mut projectiles = Projectiles::default();
        projectiles.sync(&entities);
        assert_eq!(projectiles.iter().count(), 2);
        entities.remove(1);
        entities.spawn(2, object(OBJECT_EGG, 0, [0.0; 3], [0; 3]));
        projectiles.sync(&entities);
        assert!(projectiles.get(1).is_none());
        assert!(matches!(
            projectiles.get(2).unwrap().kind,
            Kind::Thrown { item: ITEM_EGG, .. }
        ));
    }
}
