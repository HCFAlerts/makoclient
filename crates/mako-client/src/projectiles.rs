use std::collections::HashMap;

use mako_physics::{Aabb, DroppedItem, Projectile, ProjectileKind, ProjectileSample};
use mako_world::{Entities, Entity, EntityKind, OBJECT_ITEM, World};

use crate::sim::TICK_SECONDS;

const MAX_CATCH_UP_TICKS: u32 = 10;
const MAX_IMPACTS: usize = 256;
const PLAYER_HALF_EYE: f64 = 0.81;

fn simulated_kind(entity: &Entity) -> Option<u8> {
    match entity.kind {
        EntityKind::Object { kind, .. } => ProjectileKind::of_object(kind).map(|_| kind),
        _ => None,
    }
}

fn blocks(entity: &Entity) -> [f64; 3] {
    let (x, y, z) = entity.pos.to_blocks();
    [x, y, z]
}

fn nearest_player(world: &World, own: Option<[f64; 3]>, from: [f64; 3]) -> Option<[f64; 3]> {
    let distance = |at: [f64; 3]| (0..3).map(|i| (at[i] - from[i]).powi(2)).sum::<f64>();
    let others = world
        .entities
        .iter()
        .filter(|(_, entity)| matches!(entity.kind, EntityKind::Player { .. }))
        .map(|(_, entity)| {
            let [x, y, z] = blocks(entity);
            [x, y + PLAYER_HALF_EYE, z]
        });
    own.into_iter()
        .chain(others)
        .min_by(|a, b| distance(*a).total_cmp(&distance(*b)))
}

pub fn shaken_pitch(sample: &ProjectileSample) -> f32 {
    sample.pitch - (sample.shake * 3.0).sin() * sample.shake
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
    object: u8,
    projectile: Projectile,
    seen: Seen,
}

impl Tracked {
    fn new(entity: &Entity) -> Option<Self> {
        let EntityKind::Object { kind, data } = entity.kind else {
            return None;
        };
        let velocity = (data != 0 || entity.velocity_updates != 0).then_some(entity.velocity);
        Some(Self {
            object: kind,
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

fn is_dropped_item(entity: &Entity) -> bool {
    matches!(
        entity.kind,
        EntityKind::Object {
            kind: OBJECT_ITEM,
            ..
        } | EntityKind::XpOrb { .. }
    )
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct TrackedDrop {
    item: DroppedItem,
    seen: Seen,
}

impl TrackedDrop {
    fn new(entity: &Entity) -> Self {
        let data = match entity.kind {
            EntityKind::Object { data, .. } => data,
            _ => 0,
        };
        let velocity = (data != 0 || entity.velocity_updates != 0).then_some(entity.velocity);
        let item = if matches!(entity.kind, EntityKind::XpOrb { .. }) {
            DroppedItem::spawn_orb(blocks(entity))
        } else {
            DroppedItem::spawn(blocks(entity), velocity)
        };
        Self {
            item,
            seen: Seen::of(entity),
        }
    }

    fn sync(&mut self, entity: &Entity) {
        let now = Seen::of(entity);
        if now.velocity != self.seen.velocity {
            self.item.set_velocity(entity.velocity);
        }
        if now.teleports != self.seen.teleports {
            self.item.teleport(blocks(entity));
        } else if now.moves != self.seen.moves {
            self.item.set_position(blocks(entity));
        }
        self.seen = now;
    }
}

#[derive(Debug, Default)]
pub struct Projectiles {
    accumulator: f64,
    by_id: HashMap<i32, Tracked>,
    drops: HashMap<i32, TrackedDrop>,
    scratch: Vec<Aabb>,
    impacts: Vec<(u8, [f64; 3])>,
}

impl Projectiles {
    pub fn clear(&mut self) {
        self.by_id.clear();
        self.drops.clear();
        self.impacts.clear();
        self.accumulator = 0.0;
    }

    pub fn drain_impacts(&mut self) -> std::vec::Drain<'_, (u8, [f64; 3])> {
        self.impacts.drain(..)
    }

    pub fn sync(&mut self, entities: &Entities) {
        self.by_id.retain(|id, t| {
            entities
                .get(*id)
                .and_then(simulated_kind)
                .is_some_and(|kind| kind == t.object)
        });
        for (id, entity) in entities.iter() {
            if simulated_kind(entity).is_none() {
                continue;
            }
            if let Some(tracked) = self.by_id.get_mut(id) {
                tracked.sync(entity);
            } else if let Some(tracked) = Tracked::new(entity) {
                self.by_id.insert(*id, tracked);
            }
        }
        self.drops
            .retain(|id, _| entities.get(*id).is_some_and(is_dropped_item));
        for (id, entity) in entities.iter() {
            if !is_dropped_item(entity) {
                continue;
            }
            if let Some(tracked) = self.drops.get_mut(id) {
                tracked.sync(entity);
            } else {
                self.drops.insert(*id, TrackedDrop::new(entity));
            }
        }
    }

    pub fn advance(&mut self, dt: f32, world: &World, own: Option<[f64; 3]>) {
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
                if let Some(at) = tracked.projectile.take_impact()
                    && self.impacts.len() < MAX_IMPACTS
                {
                    self.impacts.push((tracked.object, at));
                }
            }
            for tracked in self.drops.values_mut() {
                let pull = tracked
                    .item
                    .is_orb()
                    .then(|| nearest_player(world, own, tracked.item.position()))
                    .flatten();
                tracked.item.tick_pulled(world, &mut self.scratch, pull);
            }
        }
    }

    pub fn sample(&self, id: i32) -> Option<ProjectileSample> {
        let t = (self.accumulator / TICK_SECONDS).clamp(0.0, 1.0) as f32;
        if let Some(tracked) = self.drops.get(&id) {
            return Some(ProjectileSample {
                position: tracked.item.sample(t),
                yaw: 0.0,
                pitch: 0.0,
                shake: 0.0,
            });
        }
        self.by_id
            .get(&id)
            .map(|tracked| tracked.projectile.sample(t))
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
    const OBJECT_SNOWBALL: u8 = 61;
    const OBJECT_EGG: u8 = 62;
    const OBJECT_POTION: u8 = 73;
    const OBJECT_BOBBER: u8 = 90;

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
    fn only_projectile_objects_are_simulated() {
        let kind = |k, data| simulated_kind(&object(k, data, [0.0; 3], [0; 3]));
        assert_eq!(kind(OBJECT_ARROW, 5), Some(OBJECT_ARROW));
        assert_eq!(kind(OBJECT_BOBBER, 7), Some(OBJECT_BOBBER));
        assert_eq!(kind(OBJECT_POTION, 16_421), Some(OBJECT_POTION));
        assert_eq!(kind(2, 0), None);
        assert_eq!(kind(63, 0), None);
        let zombie = Entity::new(
            EntityKind::Mob { kind: 54 },
            FixedPos { x: 0, y: 0, z: 0 },
            0,
            0,
        );
        assert_eq!(simulated_kind(&zombie), None);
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
        projectiles.advance(TICK_SECONDS as f32, &world, None);
        assert_eq!(projectiles.get(1).unwrap().position()[0], 1.5);
        assert!((projectiles.sample(1).unwrap().position[0] - 0.5).abs() < 1e-3);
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
    fn thrown_objects_report_block_impacts_without_changing_their_flight() {
        let mut world = World::default();
        world.insert_column(
            mako_world::ColumnPos { x: 0, z: 0 },
            mako_world::Column::empty(),
        );
        world.set_block(3, 80, 0, mako_world::BlockState::new(1, 0));
        assert_eq!(world.block(3, 80, 0).id(), 1);
        let mut entities = Entities::default();
        entities.spawn(1, object(OBJECT_EGG, 0, [0.5, 80.2, 0.5], [0; 3]));
        let mut projectiles = Projectiles::default();
        projectiles.sync(&entities);
        entities.set_velocity(1, [8000, 0, 0]);
        projectiles.sync(&entities);
        projectiles.advance(TICK_SECONDS as f32, &world, None);
        assert!(projectiles.drain_impacts().next().is_none());
        projectiles.advance(TICK_SECONDS as f32, &world, None);
        projectiles.advance(TICK_SECONDS as f32, &world, None);
        let impacts: Vec<_> = projectiles.drain_impacts().collect();
        assert_eq!(impacts.first().map(|(kind, _)| *kind), Some(OBJECT_EGG));
        assert!(projectiles.get(1).unwrap().position()[0] > 3.0);
    }

    #[test]
    fn dropped_items_fly_between_server_updates() {
        let world = World::default();
        let mut entities = Entities::default();
        entities.spawn(1, object(2, 1, [0.5, 80.0, 0.5], [800, 1600, 0]));
        let mut projectiles = Projectiles::default();
        projectiles.sync(&entities);
        let start = projectiles.sample(1).unwrap().position;
        let mut peak = start[1];
        for _ in 0..10 {
            projectiles.advance(TICK_SECONDS as f32, &world, None);
            peak = peak.max(projectiles.sample(1).unwrap().position[1]);
        }
        let later = projectiles.sample(1).unwrap().position;
        assert!(later[0] > start[0] + 0.5);
        assert!(peak > start[1] + 0.3);
        assert!(later[1] < peak);
    }

    #[test]
    fn xp_orbs_fly_toward_a_nearby_player() {
        let world = World::default();
        let mut entities = Entities::default();
        let fixed = FixedPos {
            x: 16,
            y: 2560,
            z: 16,
        };
        entities.spawn(1, Entity::new(EntityKind::XpOrb { count: 3 }, fixed, 0, 0));
        let mut projectiles = Projectiles::default();
        projectiles.sync(&entities);
        let start = projectiles.sample(1).unwrap().position;
        for _ in 0..5 {
            projectiles.advance(TICK_SECONDS as f32, &world, Some([4.5, 80.8, 0.5]));
        }
        assert!(projectiles.sample(1).unwrap().position[0] > start[0] + 0.1);
    }

    #[test]
    fn dropped_items_take_server_velocity_and_positions() {
        let world = World::default();
        let mut entities = Entities::default();
        entities.spawn(1, object(2, 1, [0.5, 80.0, 0.5], [0; 3]));
        let mut projectiles = Projectiles::default();
        projectiles.sync(&entities);
        entities.set_velocity(1, [8000, 0, 0]);
        projectiles.sync(&entities);
        projectiles.advance(TICK_SECONDS as f32, &world, None);
        assert_eq!(projectiles.drops[&1].item.position()[0], 1.5);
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
        assert_eq!(projectiles.drops[&1].item.position()[0], 3.0);
        entities.remove(1);
        projectiles.sync(&entities);
        assert!(projectiles.sample(1).is_none());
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
        assert!(projectiles.sample(1).is_none());
        assert_eq!(projectiles.by_id[&2].object, OBJECT_EGG);
    }

    #[test]
    fn a_shaking_arrow_wobbles_its_pitch() {
        let sample = |shake| ProjectileSample {
            position: [0.0; 3],
            yaw: 0.0,
            pitch: 10.0,
            shake,
        };
        assert_eq!(shaken_pitch(&sample(0.0)), 10.0);
        assert!((shaken_pitch(&sample(6.5)) - 10.0).abs() > 1.0);
    }
}
