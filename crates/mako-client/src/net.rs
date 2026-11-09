use std::sync::mpsc::TryRecvError;
use std::time::{Duration, Instant};

use anyhow::{Context, Result, anyhow};
use glam::Vec3;
use mako_protocol::client::{Connection, ServerEvent, connect_offline};
use mako_protocol::play::ClientPacket;
use mako_protocol::play::serverbound::PlayerPositionAndLook;
use mako_render::{Camera, sections_affected_by};
use mako_world::{Column, ColumnPos, SECTIONS_PER_COLUMN, SectionPos, World};

pub const EYE_HEIGHT: f32 = 1.62;
const MOVE_INTERVAL: Duration = Duration::from_millis(50);
const MAX_EVENTS_PER_POLL: usize = 4096;

#[derive(Debug, Clone)]
pub struct Target {
    pub host: String,
    pub port: u16,
    pub name: String,
}

impl Target {
    pub fn parse(address: &str, name: &str) -> Result<Self> {
        let (host, port) = match address.rsplit_once(':') {
            Some((host, port)) => (host, port.parse().context("invalid port")?),
            None => (address, 25565),
        };
        Ok(Self {
            host: host.to_string(),
            port,
            name: name.to_string(),
        })
    }
}

#[derive(Debug, Default, Clone, Copy)]
pub struct NetStats {
    pub chunks_loaded: usize,
    pub chunks_unloaded: usize,
    pub block_changes: usize,
    pub teleports: usize,
}

#[derive(Debug, Default)]
pub struct Changes {
    pub dirty: Vec<SectionPos>,
    pub teleported: bool,
}

pub struct NetSession {
    connection: Connection,
    last_move: Instant,
    joined: bool,
    stats: NetStats,
    scratch: Vec<SectionPos>,
}

impl NetSession {
    pub fn connect(target: &Target) -> Result<Self> {
        let connection = connect_offline(&target.host, target.port, &target.name)
            .with_context(|| format!("cannot join {}:{}", target.host, target.port))?;
        log::info!(
            "logged in to {}:{} as {}",
            target.host,
            target.port,
            target.name
        );
        Ok(Self {
            connection,
            last_move: Instant::now(),
            joined: false,
            stats: NetStats::default(),
            scratch: Vec::new(),
        })
    }

    pub fn stats(&self) -> NetStats {
        self.stats
    }

    pub fn poll(&mut self, world: &mut World, camera: &mut Camera) -> Result<Changes> {
        let mut changes = Changes::default();
        for _ in 0..MAX_EVENTS_PER_POLL {
            let event = match self.connection.try_recv() {
                Ok(event) => event,
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => return Err(anyhow!("connection closed")),
            };
            self.handle(event, world, camera, &mut changes)?;
        }
        changes.dirty.sort_unstable_by_key(|p| (p.x, p.z, p.y));
        changes.dirty.dedup();
        Ok(changes)
    }

    fn handle(
        &mut self,
        event: ServerEvent,
        world: &mut World,
        camera: &mut Camera,
        changes: &mut Changes,
    ) -> Result<()> {
        match event {
            ServerEvent::Joined {
                entity_id,
                gamemode,
                dimension,
                ..
            } => {
                self.joined = true;
                log::info!(
                    "joined: entity {entity_id}, gamemode {gamemode}, dimension {dimension}"
                );
            }
            ServerEvent::PositionAndLook {
                x,
                y,
                z,
                yaw,
                pitch,
                ..
            } => {
                camera.position = Vec3::new(x as f32, y as f32 + EYE_HEIGHT, z as f32);
                camera.yaw = std::f32::consts::PI - yaw.to_radians();
                camera.pitch = -pitch.to_radians();
                self.stats.teleports += 1;
                changes.teleported = true;
            }
            ServerEvent::ChunkLoaded(pos, column) => {
                world.insert_column(pos, column);
                mark_column(pos, &mut changes.dirty);
                self.stats.chunks_loaded += 1;
            }
            ServerEvent::ChunkUpdated(pos, update) => {
                let column = merge(world.remove_column(pos), update);
                world.insert_column(pos, column);
                mark_column(pos, &mut changes.dirty);
            }
            ServerEvent::ChunkUnloaded(pos) => {
                world.remove_column(pos);
                mark_column(pos, &mut changes.dirty);
                self.stats.chunks_unloaded += 1;
            }
            ServerEvent::BlockChanged { x, y, z, state } => {
                if world.set_block(x, y, z, state).is_some() {
                    self.scratch.clear();
                    sections_affected_by(x, y, z, &mut self.scratch);
                    changes.dirty.extend_from_slice(&self.scratch);
                    self.stats.block_changes += 1;
                }
            }
            ServerEvent::Chat(json) => log::info!("chat: {json}"),
            ServerEvent::Respawn { dimension, .. } => {
                log::info!("respawn in dimension {dimension}");
                let loaded: Vec<ColumnPos> = world.columns().map(|(pos, _)| *pos).collect();
                for pos in loaded {
                    world.remove_column(pos);
                    mark_column(pos, &mut changes.dirty);
                }
            }
            ServerEvent::Disconnected(reason) => return Err(anyhow!("disconnected: {reason}")),
            _ => {}
        }
        Ok(())
    }

    pub fn send_movement(&mut self, camera: &Camera) -> Result<()> {
        if !self.joined || self.last_move.elapsed() < MOVE_INTERVAL {
            return Ok(());
        }
        self.last_move = Instant::now();
        self.connection
            .send(ClientPacket::PositionAndLook(PlayerPositionAndLook {
                x: f64::from(camera.position.x),
                y: f64::from(camera.position.y - EYE_HEIGHT),
                z: f64::from(camera.position.z),
                yaw: (std::f32::consts::PI - camera.yaw).to_degrees(),
                pitch: -camera.pitch.to_degrees(),
                on_ground: false,
            }))
            .context("cannot send movement")
    }
}

fn merge(existing: Option<Column>, update: Column) -> Column {
    let Some(mut column) = existing else {
        return update;
    };
    for (slot, section) in column.sections.iter_mut().zip(update.sections) {
        if section.is_some() {
            *slot = section;
        }
    }
    if update.biomes.is_some() {
        column.biomes = update.biomes;
    }
    column
}

fn mark_column(pos: ColumnPos, out: &mut Vec<SectionPos>) {
    for (dx, dz) in [(0, 0), (1, 0), (-1, 0), (0, 1), (0, -1)] {
        for y in 0..SECTIONS_PER_COLUMN as i32 {
            out.push(SectionPos {
                x: pos.x + dx,
                y,
                z: pos.z + dz,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mako_world::{BlockState, Section};

    #[test]
    fn parses_targets() {
        let t = Target::parse("localhost:25570", "Tester").unwrap();
        assert_eq!((t.host.as_str(), t.port), ("localhost", 25570));
        let t = Target::parse("mc.example.net", "Tester").unwrap();
        assert_eq!(t.port, 25565);
        assert!(Target::parse("host:notaport", "x").is_err());
    }

    #[test]
    fn merge_keeps_old_sections() {
        let mut old = Column::empty();
        old.sections[0] = Some(Section::empty());
        let mut update = Column::empty();
        let mut s = Section::empty();
        s.set(0, 0, 0, BlockState::new(1, 0));
        update.sections[3] = Some(s);
        let merged = merge(Some(old), update);
        assert!(merged.sections[0].is_some());
        assert!(merged.sections[3].is_some());
        assert!(merged.sections[1].is_none());
    }

    #[test]
    fn column_marks_neighbours() {
        let mut out = Vec::new();
        mark_column(ColumnPos { x: 2, z: -3 }, &mut out);
        assert_eq!(out.len(), 5 * SECTIONS_PER_COLUMN);
        assert!(out.contains(&SectionPos { x: 3, y: 15, z: -3 }));
        assert!(out.contains(&SectionPos { x: 2, y: 0, z: -4 }));
    }

    #[test]
    fn yaw_round_trips_between_minecraft_and_camera() {
        let mc_yaw = 37.5_f32;
        let camera_yaw = std::f32::consts::PI - mc_yaw.to_radians();
        let back = (std::f32::consts::PI - camera_yaw).to_degrees();
        assert!((back - mc_yaw).abs() < 1e-4);
        let camera = Camera::new(Vec3::ZERO, std::f32::consts::PI, 0.0);
        let forward = camera.forward();
        assert!(
            forward.z > 0.99,
            "minecraft yaw 0 must face +Z, got {forward}"
        );
    }
}
