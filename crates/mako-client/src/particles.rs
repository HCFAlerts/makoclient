use std::collections::HashMap;

use mako_particles::{ParticleSystem, Setting};
use mako_physics::Player;
use mako_protocol::play::particle::Particle as ParticlePacket;
use mako_render::BlockTiles;
use mako_world::{BlockState, EntityKind, World, mob_size, object_size};

const ANIMATION_CRITICAL: u8 = 4;
const ANIMATION_MAGIC_CRITICAL: u8 = 5;
const CRITICAL_EMITTER_CAP: usize = 256;
const BLINDNESS: u8 = 15;
const SHARPNESS: i16 = 16;
const SMITE: i16 = 17;
const BANE_OF_ARTHROPODS: i16 = 18;

#[derive(Debug, Clone, PartialEq)]
pub enum ParticleEvent {
    Packet(ParticlePacket),
    World {
        id: i32,
        position: [i32; 3],
        data: i32,
    },
    Explosion {
        center: [f32; 3],
        radius: f32,
        blocks: Vec<(i32, i32, i32)>,
    },
    Animation {
        entity: i32,
        kind: u8,
    },
}

const META_POTION_COLOUR: usize = 7;
const META_POTION_AMBIENT: usize = 8;
const FLAG_INVISIBLE: u8 = 0x20;
const PLAYER_WIDTH: f32 = 0.6;
const PLAYER_EYE: f64 = 1.62;
const VELOCITY_SCALE: f64 = 8000.0;
const WATER_PROBE: f64 = 0.4;

pub struct Particles {
    pub system: ParticleSystem,
    tiles: Option<BlockTiles>,
    critical_hits: Vec<CriticalHit>,
    own_wet: Option<bool>,
    wet: HashMap<i32, bool>,
}

fn water_at(world: &World, x: f64, y: f64, z: f64) -> bool {
    matches!(
        world
            .block(x.floor() as i32, y.floor() as i32, z.floor() as i32)
            .id(),
        8 | 9
    )
}

#[derive(Clone, Copy)]
struct CriticalHit {
    entity: i32,
    magic: bool,
    remaining: u8,
}

impl CriticalHit {
    fn emit(self, system: &mut ParticleSystem, world: &World) -> bool {
        let Some(entity) = world.entities.get(self.entity) else {
            return false;
        };
        let (width, height) = entity_dimensions(entity.kind);
        let (x, y, z) = entity.pos.to_blocks();
        mako_particles::critical_wave(
            system,
            world,
            [x, y + f64::from(height) / 2.0, z],
            width,
            height,
            self.magic,
        );
        true
    }
}

fn entity_dimensions(kind: EntityKind) -> (f32, f32) {
    let size = match kind {
        EntityKind::Player { .. } => None,
        EntityKind::Mob { kind } => mob_size(kind),
        EntityKind::Object { kind, .. } => object_size(kind),
        EntityKind::Painting { .. } | EntityKind::XpOrb { .. } => return (0.5, 0.5),
    };
    size.map_or((0.6, 1.8), |size| (size.width, size.height))
}

pub fn state_from_data(data: i32) -> BlockState {
    BlockState::new((data & 0xfff) as u16, ((data >> 12) & 0xf) as u8)
}

impl Particles {
    pub fn new() -> Self {
        Self {
            system: ParticleSystem::new(0x4d41_4b4f),
            tiles: None,
            critical_hits: Vec::new(),
            own_wet: None,
            wet: HashMap::new(),
        }
    }

    pub fn entity_effects(&mut self, world: &World, player: &Player) {
        let own_wet = player.in_water;
        if self.own_wet == Some(false) && own_wet {
            mako_particles::water_entry(
                &mut self.system,
                [player.x, player.y, player.z],
                player.bb.min_y,
                PLAYER_WIDTH,
                [player.motion_x, player.motion_y, player.motion_z],
            );
        }
        self.own_wet = Some(own_wet);
        let eye = [player.x, player.y + PLAYER_EYE, player.z];
        self.wet.retain(|id, _| world.entities.get(*id).is_some());
        for (&id, entity) in world.entities.iter() {
            if !matches!(
                entity.kind,
                EntityKind::Player { .. } | EntityKind::Mob { .. }
            ) {
                continue;
            }
            let (x, y, z) = entity.pos.to_blocks();
            let size = entity_dimensions(entity.kind);
            let wet = water_at(world, x, y + WATER_PROBE, z);
            if self.wet.insert(id, wet) == Some(false) && wet {
                let motion = entity.velocity.map(|v| f64::from(v) / VELOCITY_SCALE);
                mako_particles::water_entry(&mut self.system, [x, y, z], y, size.0, motion);
            }
            let colour = entity.meta_int(META_POTION_COLOUR);
            if colour <= 0 || !ParticleSystem::in_range(eye, [x, y, z], false) {
                continue;
            }
            let ambient = entity.meta_int(META_POTION_AMBIENT) & 0xff != 0;
            let rng = &mut self.system.rng;
            let mut show = if entity.flags & FLAG_INVISIBLE == 0 {
                rng.below(2) == 0
            } else {
                rng.below(15) == 0
            };
            if ambient {
                show &= rng.below(5) == 0;
            }
            if show {
                mako_particles::potion_swirl(&mut self.system, [x, y, z], size, colour, ambient);
            }
        }
    }

    pub fn set_tiles(&mut self, tiles: BlockTiles) {
        self.tiles = Some(tiles);
    }

    pub fn set_option(&mut self, option: u8) {
        self.system.setting = Setting::from_option(option);
    }

    pub fn clear(&mut self) {
        self.system.clear();
        self.critical_hits.clear();
        self.own_wet = None;
        self.wet.clear();
    }

    pub fn tick(&mut self, world: &World) {
        self.system.tick(world);
        self.critical_hits.retain_mut(|hit| {
            hit.remaining -= 1;
            hit.emit(&mut self.system, world) && hit.remaining > 0
        });
    }

    fn critical(&mut self, world: &World, entity: i32, magic: bool) {
        let hit = CriticalHit {
            entity,
            magic,
            remaining: 2,
        };
        if hit.emit(&mut self.system, world) && self.critical_hits.len() < CRITICAL_EMITTER_CAP {
            self.critical_hits.push(hit);
        }
    }

    pub fn attack(&mut self, world: &World, player: &Player, target: i32) {
        let Some(entity) = world.entities.get(target) else {
            return;
        };
        let kind = match entity.kind {
            EntityKind::Player { .. } => None,
            EntityKind::Mob { kind } => Some(kind),
            EntityKind::Object { .. } | EntityKind::Painting { .. } | EntityKind::XpOrb { .. } => {
                return;
            }
        };
        if player.fall_distance > 0.0
            && !player.on_ground
            && !player.is_on_ladder(world)
            && !player.in_water
            && world.effects.get(BLINDNESS).is_none()
        {
            self.critical(world, target, false);
        }
        if world.inventory.held().is_some_and(|stack| {
            stack.enchantment_level(SHARPNESS) > 0
                || (matches!(kind, Some(51 | 54 | 57 | 64)) && stack.enchantment_level(SMITE) > 0)
                || (matches!(kind, Some(52 | 59 | 60 | 67))
                    && stack.enchantment_level(BANE_OF_ARTHROPODS) > 0)
        }) {
            self.critical(world, target, true);
        }
    }

    pub fn texture(&self, state: BlockState) -> Option<[f32; 4]> {
        self.tiles.as_ref()?.rect(state)
    }

    pub fn broke(&mut self, block: [i32; 3], state: BlockState) {
        let texture = self.texture(state);
        mako_particles::break_block(&mut self.system, block, texture);
    }

    pub fn hit(&mut self, block: [i32; 3], state: BlockState, face: u8) {
        let texture = self.texture(state);
        mako_particles::hit_block(&mut self.system, block, face, texture);
    }

    pub fn sprint(&mut self, feet: [f64; 3], motion: [f64; 3], below: BlockState) {
        let texture = self.texture(below);
        mako_particles::sprint_dust(&mut self.system, feet, motion, texture);
    }

    pub fn apply(&mut self, events: &[ParticleEvent], eye: [f64; 3], world: &World) {
        for event in events {
            match event {
                ParticleEvent::Packet(packet) => {
                    let tiles = self.tiles.as_ref();
                    mako_particles::from_packet(&mut self.system, packet, eye, |data| {
                        tiles?.rect(state_from_data(data))
                    });
                }
                ParticleEvent::World { id, position, data } => {
                    let texture = match *id {
                        2001 => self.texture(state_from_data(*data)),
                        _ => None,
                    };
                    mako_particles::world_effect(&mut self.system, *id, *position, *data, texture);
                }
                ParticleEvent::Explosion {
                    center,
                    radius,
                    blocks,
                } => mako_particles::explosion(&mut self.system, *center, *radius, blocks),
                ParticleEvent::Animation { entity, kind } => match *kind {
                    ANIMATION_CRITICAL => self.critical(world, *entity, false),
                    ANIMATION_MAGIC_CRITICAL => self.critical(world, *entity, true),
                    _ => {}
                },
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mako_particles::Sprite;
    use mako_world::{Enchantment, FixedPos, ItemStack, inventory::HOTBAR_START};
    use serde_json::Value;

    #[test]
    fn block_data_splits_id_and_meta() {
        let state = state_from_data(35 | (14 << 12));
        assert_eq!((state.id(), state.meta()), (35, 14));
    }

    #[test]
    fn crit_event_without_the_entity_spawns_nothing() {
        let mut particles = Particles::new();
        let world = World::new();
        particles.apply(
            &[ParticleEvent::Animation { entity: 7, kind: 4 }],
            [0.0; 3],
            &world,
        );
        assert!(particles.system.is_empty());
    }

    #[test]
    fn hit_particle_kinds_and_ages_match_the_vanilla_recording() -> anyhow::Result<()> {
        for (trace, from_packet, enchanted) in [
            (
                include_str!("../tests/fixtures/critical_animation.json"),
                true,
                false,
            ),
            (
                include_str!("../tests/fixtures/critical_plain.json"),
                false,
                false,
            ),
            (
                include_str!("../tests/fixtures/critical_enchanted.json"),
                false,
                true,
            ),
        ] {
            let trace: Value = serde_json::from_str(trace)?;
            let mut world = World::new();
            let position = FixedPos {
                x: 16,
                y: 128,
                z: 96,
            };
            world.entities.spawn(
                90000,
                mako_world::Entity::new(EntityKind::Player { uuid: 0 }, position, 0, 0),
            );
            if enchanted {
                let mut sword = ItemStack::new(276, 1, 0);
                sword.enchantments.push(Enchantment {
                    id: SHARPNESS,
                    level: 1,
                });
                world.inventory.set_slot(HOTBAR_START, Some(sword));
            }
            let mut player = Player::new(0.5, 4.0, 0.5, 0.0, 0.0);
            let ticks = trace["ticks"]
                .as_array()
                .ok_or_else(|| anyhow::anyhow!("missing ticks"))?;
            let mut particles = Particles::new();
            for start in [1, 7] {
                particles.clear();
                let mut born = [0; 2];
                if from_packet {
                    particles.apply(
                        &[ParticleEvent::Animation {
                            entity: 90000,
                            kind: if start == 1 {
                                ANIMATION_CRITICAL
                            } else {
                                ANIMATION_MAGIC_CRITICAL
                            },
                        }],
                        [0.0; 3],
                        &world,
                    );
                } else {
                    player.on_ground = start == 1;
                    player.fall_distance = if player.on_ground { 0.0 } else { 2.0 };
                    particles.attack(&world, &player, 90000);
                }
                for wave in 0..4 {
                    if wave > 0 {
                        particles.tick(&world);
                    }
                    for spark in particles.system.particles().iter().filter(|p| p.age == 1) {
                        match spark.sprite {
                            Sprite::Sheet { cell: [1, 4] } => born[0] += 1,
                            Sprite::Sheet { cell: [2, 4] } => born[1] += 1,
                            sprite => panic!("unexpected hit particle sprite {sprite:?}"),
                        }
                        assert!((4..=9).contains(&spark.max_age));
                    }
                }
                let mut vanilla = [0; 2];
                for tick in &ticks[start + 1..start + 5] {
                    for spark in tick["hit_particles"].as_array().into_iter().flatten() {
                        assert_eq!(spark["age"], 1);
                        assert_eq!(spark["field_5936"], 4);
                        match spark["field_5935"].as_u64() {
                            Some(1) => vanilla[0] += 1,
                            Some(2) => vanilla[1] += 1,
                            cell => panic!("unknown oracle hit particle cell {cell:?}"),
                        }
                    }
                }
                assert_eq!(born.map(|count| count > 0), vanilla.map(|count| count > 0));
            }
        }
        Ok(())
    }

    #[test]
    fn explosion_event_spawns_particles() {
        let mut particles = Particles::new();
        particles.apply(
            &[ParticleEvent::Explosion {
                center: [0.0, 5.0, 0.0],
                radius: 4.0,
                blocks: vec![(1, 5, 0)],
            }],
            [0.0; 3],
            &World::new(),
        );
        assert_eq!(particles.system.len(), 2);
        assert_eq!(particles.system.emitter_count(), 1);
    }
}
