use std::collections::HashMap;

use glam::Vec3;
use mako_physics::{Aabb, Projectile, ProjectileKind};
use mako_render::projectiles::ArrowInstance;
use mako_render::{Camera, EntityMesh};
use mako_world::{Entities, Entity, EntityKind, World};

use crate::items::ItemIcons;
use crate::sim::TICK_SECONDS;

const OBJECT_SNOWBALL: u8 = 61;
const OBJECT_EGG: u8 = 62;
const OBJECT_ENDER_PEARL: u8 = 65;
const OBJECT_POTION: u8 = 73;
const OBJECT_EXP_BOTTLE: u8 = 75;
const OBJECT_FISHING_BOBBER: u8 = 90;
const ITEM_SNOWBALL: u16 = 332;
const ITEM_EGG: u16 = 344;
const ITEM_ENDER_PEARL: u16 = 368;
const ITEM_POTION: u16 = 373;
const ITEM_EXP_BOTTLE: u16 = 384;
const MAX_CATCH_UP_TICKS: u32 = 10;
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
pub enum Look {
    Arrow,
    Item { item: u16, damage: i16 },
    Bobber { angler: i32 },
}

pub fn look_of(entity: &Entity) -> Option<Look> {
    let EntityKind::Object { kind, data } = entity.kind else {
        return None;
    };
    let item = |item| Look::Item { item, damage: 0 };
    Some(match kind {
        OBJECT_SNOWBALL => item(ITEM_SNOWBALL),
        OBJECT_EGG => item(ITEM_EGG),
        OBJECT_ENDER_PEARL => item(ITEM_ENDER_PEARL),
        OBJECT_POTION => Look::Item {
            item: ITEM_POTION,
            damage: i16::try_from(data).unwrap_or(0),
        },
        OBJECT_EXP_BOTTLE => item(ITEM_EXP_BOTTLE),
        OBJECT_FISHING_BOBBER => Look::Bobber { angler: data },
        _ => match ProjectileKind::of_object(kind)? {
            ProjectileKind::Arrow => Look::Arrow,
            _ => return None,
        },
    })
}

fn blocks(entity: &Entity) -> [f64; 3] {
    let (x, y, z) = entity.pos.to_blocks();
    [x, y, z]
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Seen {
    velocity: u8,
    moves: u8,
    looks: u8,
    teleports: u8,
}

impl Seen {
    fn of(entity: &Entity) -> Self {
        Self {
            velocity: entity.velocity_updates,
            moves: entity.moves,
            looks: entity.looks,
            teleports: entity.teleports,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Tracked {
    look: Look,
    projectile: Projectile,
    seen: Seen,
}

impl Tracked {
    fn new(entity: &Entity, look: Look) -> Option<Self> {
        let EntityKind::Object { kind, data } = entity.kind else {
            return None;
        };
        let velocity = (data != 0 || entity.velocity_updates != 0).then_some(entity.velocity);
        Some(Self {
            look,
            projectile: Projectile::spawn(
                kind,
                blocks(entity),
                entity.yaw_degrees(),
                entity.pitch_degrees(),
                velocity,
            )?,
            seen: Seen::of(entity),
        })
    }

    fn sync(&mut self, entity: &Entity) {
        let now = Seen::of(entity);
        if now.velocity != self.seen.velocity {
            self.projectile.set_velocity(entity.velocity);
        }
        let angles = (entity.yaw_degrees(), entity.pitch_degrees());
        if now.teleports != self.seen.teleports {
            self.projectile.teleport(blocks(entity), angles.0, angles.1);
        } else if now.moves != self.seen.moves || now.looks != self.seen.looks {
            let look = (now.looks != self.seen.looks).then_some(angles);
            self.projectile.set_position(blocks(entity), look);
        }
        self.seen = now;
    }
}

#[derive(Debug, Default)]
pub struct Projectiles {
    accumulator: f64,
    by_id: HashMap<i32, Tracked>,
    scratch: Vec<Aabb>,
}

impl Projectiles {
    pub fn clear(&mut self) {
        self.by_id.clear();
        self.accumulator = 0.0;
    }

    pub fn sync(&mut self, entities: &Entities) {
        self.by_id.retain(|id, t| {
            entities
                .get(*id)
                .and_then(look_of)
                .is_some_and(|look| look == t.look)
        });
        for (id, entity) in entities.iter() {
            let Some(look) = look_of(entity) else {
                continue;
            };
            if let Some(tracked) = self.by_id.get_mut(id) {
                tracked.sync(entity);
            } else if let Some(tracked) = Tracked::new(entity, look) {
                self.by_id.insert(*id, tracked);
            }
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
            for tracked in self.by_id.values_mut() {
                tracked.projectile.tick(world, &mut self.scratch);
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
        for tracked in self.by_id.values() {
            let sample = tracked.projectile.sample(t);
            let [x, y, z] = sample.position;
            let position = Vec3::new(x as f32, y as f32, z as f32);
            match tracked.look {
                Look::Arrow => mesh.arrow(&ArrowInstance {
                    position,
                    yaw: sample.yaw,
                    pitch: sample.pitch,
                    shake: sample.shake,
                }),
                Look::Item { item, damage } => mesh.thrown_item(
                    position,
                    view.right,
                    view.up,
                    icons.sprite_layers(item, damage),
                ),
                Look::Bobber { angler } => {
                    mesh.bobber(position, view.right, view.up);
                    if let Some(hand) = hand(angler) {
                        mesh.fishing_line(position, hand, view.eye);
                    }
                }
            }
        }
    }

    #[cfg(test)]
    fn get(&self, id: i32) -> Option<&Projectile> {
        self.by_id.get(&id).map(|t| &t.projectile)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mako_world::FixedPos;

    const OBJECT_ARROW: u8 = 60;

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

    #[test]
    fn only_projectile_objects_are_drawn_as_projectiles() {
        let look = |k, data| look_of(&object(k, data, [0.0; 3], [0; 3]));
        assert_eq!(look(OBJECT_ARROW, 5), Some(Look::Arrow));
        assert_eq!(
            look(OBJECT_FISHING_BOBBER, 7),
            Some(Look::Bobber { angler: 7 })
        );
        assert_eq!(
            look(OBJECT_POTION, 16_421),
            Some(Look::Item {
                item: ITEM_POTION,
                damage: 16_421
            })
        );
        assert_eq!(look(2, 0), None);
        assert_eq!(look(63, 0), None);
        let zombie = Entity::new(
            EntityKind::Mob { kind: 54 },
            FixedPos { x: 0, y: 0, z: 0 },
            0,
            0,
        );
        assert_eq!(look_of(&zombie), None);
    }

    #[test]
    fn velocity_and_position_updates_reach_the_simulation() {
        let world = World::default();
        let mut entities = Entities::default();
        entities.spawn(1, object(OBJECT_SNOWBALL, 0, [0.5, 80.0, 0.5], [0; 3]));
        let mut projectiles = Projectiles::default();
        projectiles.sync(&entities);
        entities.set_velocity(1, [8000, 0, 0]);
        projectiles.sync(&entities);
        projectiles.advance(TICK_SECONDS as f32, &world);
        assert_eq!(projectiles.get(1).unwrap().position()[0], 1.5);
        entities.move_relative(1, [0, 0, 0], false);
        projectiles.sync(&entities);
        assert_eq!(projectiles.get(1).unwrap().position()[0], 0.5);
        entities.teleport(
            1,
            FixedPos {
                x: 96,
                y: 2560,
                z: 16,
            },
            0,
            0,
            false,
        );
        projectiles.sync(&entities);
        assert_eq!(projectiles.get(1).unwrap().position()[0], 3.0);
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
        assert_eq!(projectiles.by_id.len(), 2);
        entities.remove(1);
        entities.spawn(2, object(OBJECT_EGG, 0, [0.0; 3], [0; 3]));
        projectiles.sync(&entities);
        assert!(projectiles.get(1).is_none());
        assert_eq!(
            projectiles.by_id[&2].look,
            Look::Item {
                item: ITEM_EGG,
                damage: 0
            }
        );
    }
}
