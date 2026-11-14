use std::collections::VecDeque;

use mako_integrated_server::{BlockPos, BlockSink, ChunkColumn, ChunkStore, Terrain};
use mako_physics::floor_double;
use mako_world::light::light_tables;
use mako_world::{BlockState, Column, ColumnPos, LightData, Section, World};
use rustc_hash::FxHashSet;

use crate::saves::column_from_saved;

const VIEW: i32 = 5;
const BAKED: i32 = 3;
const WORLD_LIMIT: i32 = 32;
const CHUNK_BUDGET: usize = 2;
const LOD_NEAR_CHUNKS: u32 = 3;

pub struct Practice {
    terrain: Terrain,
    saved: ChunkStore,
    origin: (i32, i32),
    center: (i32, i32),
    view: i32,
    loaded: FxHashSet<(i32, i32)>,
    queue: VecDeque<(i32, i32)>,
}

impl Practice {
    pub fn spawn(&self) -> [f64; 3] {
        self.terrain.spawn_pos()
    }

    pub fn lod_near_chunks(&self) -> u32 {
        let inside = (self.center.0 - self.origin.0).abs() <= WORLD_LIMIT - self.view - 1
            && (self.center.1 - self.origin.1).abs() <= WORLD_LIMIT - self.view - 1;
        if inside { LOD_NEAR_CHUNKS } else { 0 }
    }
}

pub fn open(
    terrain: Terrain,
    saved: ChunkStore,
    start: Option<[f64; 3]>,
) -> (Practice, World, [f64; 3]) {
    let spawn = terrain.spawn_pos();
    let origin = (chunk_of(spawn[0]), chunk_of(spawn[2]));
    let start = start.filter(|at| within_limit(origin, at)).unwrap_or(spawn);
    let near = (chunk_of(start[0]), chunk_of(start[2]));
    let mut world = World::new();
    let mut loaded = FxHashSet::default();
    for z in (near.1 - BAKED)..=(near.1 + BAKED) {
        for x in (near.0 - BAKED)..=(near.0 + BAKED) {
            if (x - origin.0).abs() > WORLD_LIMIT || (z - origin.1).abs() > WORLD_LIMIT {
                continue;
            }
            world.insert_column(ColumnPos { x, z }, column_at(&terrain, &saved, x, z));
            loaded.insert((x, z));
        }
    }
    world.compute_light();
    let session = Practice {
        terrain,
        saved,
        origin,
        center: near,
        view: VIEW,
        loaded,
        queue: VecDeque::new(),
    };
    (session, world, start)
}

fn within_limit(origin: (i32, i32), at: &[f64; 3]) -> bool {
    (chunk_of(at[0]) - origin.0).abs() < WORLD_LIMIT
        && (chunk_of(at[2]) - origin.1).abs() < WORLD_LIMIT
}

fn column_at(terrain: &Terrain, saved: &ChunkStore, cx: i32, cz: i32) -> Column {
    match saved.get(cx, cz) {
        Some(chunk) => column_from_saved(chunk),
        None => column_from_chunk(&terrain.chunk(cx, cz)),
    }
}

impl Practice {
    pub fn grow(&mut self, x: f64, z: f64) -> Vec<(i32, i32, Column)> {
        let cx = chunk_of(x);
        let cz = chunk_of(z);
        if self.queue.is_empty() || (cx, cz) != self.center {
            self.center = (cx, cz);
            self.refill();
        }
        let mut added = Vec::new();
        while added.len() < CHUNK_BUDGET {
            let Some((qx, qz)) = self.queue.pop_front() else {
                break;
            };
            if self.loaded.contains(&(qx, qz)) {
                continue;
            }
            if (qx - cx).abs() > self.view || (qz - cz).abs() > self.view {
                continue;
            }
            self.loaded.insert((qx, qz));
            added.push((qx, qz, self.lit_column(qx, qz)));
        }
        added
    }

    fn lit_column(&self, cx: i32, cz: i32) -> Column {
        let mut column = column_at(&self.terrain, &self.saved, cx, cz);
        paint_sky(&mut column);
        column
    }

    fn refill(&mut self) {
        self.queue.clear();
        let (cx, cz) = self.center;
        let mut pending = Vec::new();
        for dz in -self.view..=self.view {
            for dx in -self.view..=self.view {
                let x = cx + dx;
                let z = cz + dz;
                if self.loaded.contains(&(x, z)) {
                    continue;
                }
                if (x - self.origin.0).abs() > WORLD_LIMIT
                    || (z - self.origin.1).abs() > WORLD_LIMIT
                {
                    continue;
                }
                pending.push((dx.abs().max(dz.abs()), dx.abs() + dz.abs(), x, z));
            }
        }
        pending.sort_unstable();
        self.queue
            .extend(pending.into_iter().map(|(_, _, x, z)| (x, z)));
    }
}

fn chunk_of(value: f64) -> i32 {
    floor_double(value).div_euclid(16)
}

pub fn column_from_chunk(chunk: &ChunkColumn) -> Column {
    let mut column = Column::empty();
    chunk.export_non_air(&mut ColumnSink {
        column: &mut column,
    });
    column
}

#[cfg(test)]
pub fn world_from_arena(arena: &mako_integrated_server::PrewarmedArena) -> World {
    let mut world = World::new();
    arena.template().for_each_chunk(|chunk| {
        let cx = chunk.cx();
        let cz = chunk.cz();
        world.insert_column(ColumnPos { x: cx, z: cz }, column_from_chunk(&chunk));
    });
    world
}

fn paint_sky(column: &mut Column) {
    let tables = light_tables();
    let mut levels = vec![0u8; 16 * 256 * 16];
    for lz in 0..16 {
        for lx in 0..16 {
            let mut level = 15u8;
            for y in (0..256).rev() {
                let state = block_in(column, lx, y, lz);
                let cost = if level == 15 {
                    tables.opacity(state)
                } else {
                    tables.opacity(state).max(1)
                };
                level = level.saturating_sub(cost);
                levels[y as usize * 256 + lz * 16 + lx] = level;
                if level == 0 {
                    break;
                }
            }
        }
    }
    for (sy, slot) in column.sections.iter_mut().enumerate() {
        let Some(section) = slot else {
            continue;
        };
        let mut sky = LightData::Uniform(15);
        let base = sy * 16;
        for ly in 0..16 {
            for lz in 0..16 {
                for lx in 0..16 {
                    let level = levels[(base + ly) * 256 + lz * 16 + lx];
                    if level != 15 {
                        sky.set(Section::index(lx, ly, lz), level);
                    }
                }
            }
        }
        let block_light = section.block_light().clone();
        section.set_light(block_light, sky);
    }
}

fn block_in(column: &Column, lx: usize, y: i32, lz: usize) -> BlockState {
    let Some(section) = column.sections[(y >> 4) as usize].as_ref() else {
        return BlockState::AIR;
    };
    section.blocks()[Section::index(lx, (y & 15) as usize, lz)]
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
    use mako_integrated_server::{
        IntegratedServerHandle, KitPreset, ProtocolVersion, SandboxConfig,
    };
    use mako_world::BlockState;

    use super::*;

    fn arena_config() -> SandboxConfig {
        SandboxConfig {
            protocol: ProtocolVersion::V1_8_9,
            bots: 2,
            bot_mode: mako_integrated_server::BotMode::CounterHit,
            render_distance: 4,
            kit: KitPreset::PvPStandard,
        }
    }

    #[test]
    fn arena_loads_spawn_stone_and_a_kit_pad() {
        let arena = IntegratedServerHandle::prewarm_arena(&arena_config());
        let world = world_from_arena(&arena);
        assert_eq!(world.block(0, 64, 0), BlockState::new(1, 0));
        assert_eq!(world.block(-3, 64, -4), BlockState::new(35, 14));
        assert!(world.column(ColumnPos { x: 0, z: 0 }).is_some());
    }

    #[test]
    fn overworld_has_bedrock_spawn_and_grows_outward() {
        let (mut session, world, spawn) = open(Terrain::new(0), ChunkStore::default(), None);
        let x = floor_double(spawn[0]);
        let z = floor_double(spawn[2]);
        let y = floor_double(spawn[1]) - 1;
        assert_eq!(world.block(x, 0, z), BlockState::new(7, 0));
        assert!(!world.block(x, y, z).is_air());
        assert_eq!(world.sky_light_at(x, y + 2, z), 15);
        assert!(session.grow(spawn[0], spawn[2]).len() <= CHUNK_BUDGET);
        let moved = session.grow(spawn[0] + 80.0, spawn[2]);
        assert_eq!(moved.len(), CHUNK_BUDGET);
    }
}
