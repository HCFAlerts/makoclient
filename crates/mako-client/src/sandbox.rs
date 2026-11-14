use std::sync::Arc;
use std::sync::mpsc::{Receiver, channel};

use mako_integrated_server::{
    BlockPos, BlockSink, ChunkColumn, IntegratedServerHandle, KitPreset, LocalMessage, PlayerInput,
    PrewarmedArena, ProtocolVersion, SPAWN_POS, SandboxConfig,
};
use mako_physics::Player;
use mako_world::inventory::HOTBAR_START;
use mako_world::{BlockState, Column, ColumnPos, ItemStack, Section, World};

use crate::net::{PlayerUpdate, Teleport};

pub struct Practice {
    handle: IntegratedServerHandle,
}

pub fn prewarm() -> Receiver<Arc<PrewarmedArena>> {
    let (tx, rx) = channel();
    let built = std::thread::Builder::new()
        .name("mako-arena-prewarm".into())
        .spawn(move || {
            let _ = tx.send(IntegratedServerHandle::prewarm_arena(&config()));
        });
    if built.is_err() {
        let _ = IntegratedServerHandle::prewarm_arena(&config());
    }
    rx
}

pub fn open(
    ready: Option<Arc<PrewarmedArena>>,
) -> Result<(Practice, World), mako_integrated_server::ServerError> {
    let config = config();
    let arena = ready.unwrap_or_else(|| IntegratedServerHandle::prewarm_arena(&config));
    let mut world = world_from_arena(&arena);
    fill_hotbar(&mut world);
    world.compute_light();
    let handle = IntegratedServerHandle::spawn_with(config, arena)?;
    Ok((Practice { handle }, world))
}

pub fn spawn_pos() -> [f64; 3] {
    SPAWN_POS
}

impl Practice {
    pub fn poll(&mut self) -> Vec<mako_integrated_server::ClientMessage> {
        let mut messages = Vec::new();
        loop {
            match self.handle.try_recv() {
                Ok(Some(message)) => messages.push(message),
                Ok(None) => break,
                Err(_) => break,
            }
        }
        messages
    }

    pub fn send_input(&self, player: &Player) {
        let _ = self.handle.send(LocalMessage::PlayerInput(PlayerInput {
            pos: [player.x, player.y, player.z],
            vel: [player.motion_x, player.motion_y, player.motion_z],
            yaw: player.yaw,
            pitch: player.pitch,
            on_ground: player.on_ground,
            sprinting: player.sprinting,
            sneaking: player.sneaking,
        }));
    }

    pub fn send_attack(&self, entity_id: i32) {
        if entity_id <= 0 {
            return;
        }
        let _ = self.handle.send(LocalMessage::AttackEntity {
            entity_id: entity_id as u32,
            client_reach: 3.0,
        });
    }
}

pub fn column_from_chunk(chunk: &ChunkColumn) -> Column {
    let mut column = Column::empty();
    chunk.export_non_air(&mut ColumnSink {
        column: &mut column,
    });
    column
}

pub fn world_from_arena(arena: &PrewarmedArena) -> World {
    let mut world = World::new();
    arena.template().for_each_chunk(|chunk| {
        let cx = chunk.cx();
        let cz = chunk.cz();
        world.insert_column(ColumnPos { x: cx, z: cz }, column_from_chunk(&chunk));
    });
    world
}

pub fn fixed_pos(pos: [f64; 3]) -> mako_world::FixedPos {
    mako_world::FixedPos {
        x: (pos[0] * 32.0).round() as i32,
        y: (pos[1] * 32.0).round() as i32,
        z: (pos[2] * 32.0).round() as i32,
    }
}

pub fn yaw_byte(yaw: f32) -> i8 {
    (yaw.rem_euclid(360.0) / 360.0 * 256.0).round() as i8
}

pub fn teleport_from(pos: [f64; 3], yaw: f32, pitch: f32) -> Teleport {
    Teleport {
        x: pos[0],
        y: pos[1],
        z: pos[2],
        yaw,
        pitch,
        flags: 0,
    }
}

pub fn knockback_update(knockback: [f64; 3]) -> Option<PlayerUpdate> {
    if knockback == [0.0, 0.0, 0.0] {
        None
    } else {
        Some(PlayerUpdate::AddMotion(knockback))
    }
}

fn config() -> SandboxConfig {
    SandboxConfig {
        protocol: ProtocolVersion::V1_8_9,
        bots: 2,
        bot_mode: mako_integrated_server::BotMode::CounterHit,
        render_distance: 4,
        kit: KitPreset::PvPStandard,
    }
}

fn fill_hotbar(world: &mut World) {
    let items = [
        (276, 1u8),
        (368, 16),
        (364, 8),
        (261, 1),
        (262, 16),
        (322, 4),
        (35, 64),
        (24, 64),
        (1, 64),
    ];
    for (index, (item, count)) in items.into_iter().enumerate() {
        world
            .inventory
            .set_slot(HOTBAR_START + index, Some(ItemStack::new(item, count, 0)));
    }
}

struct ColumnSink<'a> {
    column: &'a mut Column,
}

impl BlockSink for ColumnSink<'_> {
    fn set_block(&mut self, pos: BlockPos, state: u16) {
        if !(0..256).contains(&pos.y) {
            return;
        }
        let section = &mut self.column.sections[(pos.y >> 4) as usize];
        let section = section.get_or_insert_with(Section::empty);
        section.set(
            pos.x.rem_euclid(16) as usize,
            (pos.y & 15) as usize,
            pos.z.rem_euclid(16) as usize,
            BlockState(state),
        );
    }
}

#[cfg(test)]
mod tests {
    use mako_world::BlockState;

    use super::*;

    #[test]
    fn arena_loads_spawn_stone_and_a_kit_pad() {
        let arena = IntegratedServerHandle::prewarm_arena(&config());
        let world = world_from_arena(&arena);
        assert_eq!(world.block(0, 64, 0), BlockState::new(1, 0));
        assert_eq!(world.block(-3, 64, -4), BlockState::new(35, 14));
        assert!(world.column(ColumnPos { x: 0, z: 0 }).is_some());
    }
}
