use mako_particles::{ParticleSystem, Setting};
use mako_protocol::play::particle::Particle as ParticlePacket;
use mako_render::BlockTiles;
use mako_world::{BlockState, World};

const ANIMATION_CRITICAL: u8 = 4;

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

pub struct Particles {
    pub system: ParticleSystem,
    tiles: Option<BlockTiles>,
}

pub fn state_from_data(data: i32) -> BlockState {
    BlockState::new((data & 0xfff) as u16, ((data >> 12) & 0xf) as u8)
}

impl Particles {
    pub fn new() -> Self {
        Self {
            system: ParticleSystem::new(0x4d41_4b4f),
            tiles: None,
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
    }

    pub fn texture(&self, state: BlockState) -> Option<[f32; 4]> {
        self.tiles.as_ref()?.rect(state)
    }

    pub fn broke(&mut self, block: [i32; 3], id: u16) {
        let texture = self.texture(BlockState::new(id, 0));
        mako_particles::break_block(&mut self.system, block, texture);
    }

    pub fn hit(&mut self, block: [i32; 3], id: u16, face: u8) {
        let texture = self.texture(BlockState::new(id, 0));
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
                ParticleEvent::Animation { entity, kind } => {
                    if let Some(entity) = world.entities.get(*entity) {
                        let (x, y, z) = entity.pos.to_blocks();
                        mako_particles::critical(
                            &mut self.system,
                            [x, y + 0.9, z],
                            *kind != ANIMATION_CRITICAL,
                        );
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
        assert_eq!(particles.system.len(), 3);
    }
}
