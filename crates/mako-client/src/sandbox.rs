use std::collections::VecDeque;
use std::sync::mpsc::{Receiver, Sender, channel};

use mako_integrated_server::{BlockPos, BlockSink, ChunkColumn, ChunkStore, SavedChunk, Terrain};
use mako_physics::floor_double;
use mako_world::light::light_tables;
use mako_world::{BlockState, Column, ColumnPos, LightData, Section, World};
use rustc_hash::FxHashSet;

use crate::saves::column_from_saved;

const MIN_VIEW: i32 = 2;
const MAX_VIEW: i32 = 64;
const BAKED: i32 = 3;
const UNLOAD_MARGIN: i32 = 2;
const CHUNK_BUDGET: usize = 2;
const LOD_NEAR_CHUNKS: u32 = 3;
const MAX_IN_FLIGHT: usize = 8;
const MAX_DELIVERED: usize = 4;

pub struct Practice {
    terrain: Terrain,
    saved: ChunkStore,
    center: (i32, i32),
    view: i32,
    stale: bool,
    evicted: Vec<(i32, i32, SavedChunk)>,
    loaded: FxHashSet<(i32, i32)>,
    queue: VecDeque<(i32, i32)>,
    requests: Sender<(i32, i32)>,
    results: Receiver<Delivery>,
    in_flight: usize,
}

impl Practice {
    pub fn spawn(&self) -> [f64; 3] {
        self.terrain.spawn_pos()
    }

    pub fn set_view(&mut self, chunks: u8) {
        let view = i32::from(chunks).clamp(MIN_VIEW, MAX_VIEW);
        if view != self.view {
            self.view = view;
            self.queue.clear();
            self.stale = true;
        }
    }

    pub fn lod_near_chunks(&self) -> u32 {
        LOD_NEAR_CHUNKS
    }

    pub fn saved_mut(&mut self) -> &mut ChunkStore {
        &mut self.saved
    }

    pub fn keep_edited(&mut self, cx: i32, cz: i32, chunk: SavedChunk) {
        self.saved.insert(cx, cz, chunk.clone());
        self.evicted.push((cx, cz, chunk));
    }

    pub fn take_evicted(&mut self) -> Vec<(i32, i32, SavedChunk)> {
        std::mem::take(&mut self.evicted)
    }

    fn unload_far(&mut self) -> Vec<(i32, i32)> {
        let (cx, cz) = self.center;
        let keep = self.view + UNLOAD_MARGIN;
        let far: Vec<(i32, i32)> = self
            .loaded
            .iter()
            .copied()
            .filter(|(x, z)| (x - cx).abs() > keep || (z - cz).abs() > keep)
            .collect();
        for column in &far {
            self.loaded.remove(column);
        }
        far
    }
}

pub fn open(
    terrain: Terrain,
    saved: ChunkStore,
    start: Option<[f64; 3]>,
) -> (Practice, World, [f64; 3]) {
    let spawn = terrain.spawn_pos();
    let start = start.unwrap_or(spawn);
    let near = (chunk_of(start[0]), chunk_of(start[2]));
    let mut world = World::new();
    let (requests, results) = spawn_generator(terrain);
    let mut loaded = FxHashSet::default();
    for z in (near.1 - BAKED)..=(near.1 + BAKED) {
        for x in (near.0 - BAKED)..=(near.0 + BAKED) {
            world.insert_column(ColumnPos { x, z }, column_at(&terrain, &saved, x, z));
            loaded.insert((x, z));
        }
    }
    world.compute_light();
    let session = Practice {
        terrain,
        saved,
        center: near,
        view: 12,
        stale: true,
        evicted: Vec::new(),
        loaded,
        queue: VecDeque::new(),
        requests,
        results,
        in_flight: 0,
    };
    (session, world, start)
}

fn column_at(terrain: &Terrain, saved: &ChunkStore, cx: i32, cz: i32) -> Column {
    let mut column = match saved.get(cx, cz) {
        Some(chunk) => column_from_saved(chunk),
        None => column_from_chunk(&terrain.chunk(cx, cz)),
    };
    column.biomes = terrain.biomes(cx, cz);
    column
}

fn lit_column(terrain: &Terrain, saved: &ChunkStore, cx: i32, cz: i32) -> Column {
    let mut column = column_at(terrain, saved, cx, cz);
    paint_sky(&mut column);
    column
}

type Delivery = (i32, i32, Column);

pub struct Grown {
    pub added: Vec<(i32, i32, Column)>,
    pub removed: Vec<(i32, i32)>,
}

fn spawn_generator(terrain: Terrain) -> (Sender<(i32, i32)>, Receiver<Delivery>) {
    let (requests, wanted) = channel::<(i32, i32)>();
    let (sender, results) = channel();
    let spawned = std::thread::Builder::new()
        .name("mako-terrain".into())
        .spawn(move || {
            let none = ChunkStore::default();
            while let Ok((cx, cz)) = wanted.recv() {
                let column = lit_column(&terrain, &none, cx, cz);
                if sender.send((cx, cz, column)).is_err() {
                    break;
                }
            }
        });
    if let Err(error) = spawned {
        log::warn!("cannot start the terrain thread: {error}");
    }
    (requests, results)
}

impl Practice {
    pub fn grow(&mut self, x: f64, z: f64) -> Grown {
        let cx = chunk_of(x);
        let cz = chunk_of(z);
        let mut removed = Vec::new();
        if self.stale || (cx, cz) != self.center {
            self.center = (cx, cz);
            self.stale = false;
            removed = self.unload_far();
            self.refill();
        }
        let mut added: Vec<(i32, i32, Column)> =
            self.results.try_iter().take(MAX_DELIVERED).collect();
        self.in_flight -= added.len();
        added.retain(|(x, z, _)| self.loaded.contains(&(*x, *z)));
        let mut from_save = 0;
        while from_save < CHUNK_BUDGET && self.in_flight < MAX_IN_FLIGHT {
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
            if self.saved.get(qx, qz).is_some() {
                added.push((qx, qz, lit_column(&self.terrain, &self.saved, qx, qz)));
                from_save += 1;
            } else if self.requests.send((qx, qz)).is_ok() {
                self.in_flight += 1;
            }
        }
        Grown { added, removed }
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
        assert!(session.grow(spawn[0], spawn[2]).added.len() <= CHUNK_BUDGET);
        let mut moved = Vec::new();
        for _ in 0..600 {
            moved.extend(session.grow(spawn[0] + 80.0, spawn[2]).added);
            if moved.len() >= CHUNK_BUDGET {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert!(moved.len() >= CHUNK_BUDGET);
    }

    #[test]
    fn a_view_of_64_queues_every_column_of_the_world_nearest_first() {
        let (mut session, _world, _spawn) = open(Terrain::new(0), ChunkStore::default(), None);
        session.set_view(64);
        assert_eq!(session.view, 64);
        session.refill();
        let side = (64 * 2 + 1) as usize;
        let baked = (BAKED * 2 + 1) as usize;
        assert_eq!(session.queue.len(), side * side - baked * baked);
        let (cx, cz) = session.center;
        let rings: Vec<i32> = session
            .queue
            .iter()
            .map(|(x, z)| (x - cx).abs().max((z - cz).abs()))
            .collect();
        assert!(rings.windows(2).all(|pair| pair[0] <= pair[1]));
        assert_eq!(rings[0], BAKED + 1);
    }

    #[test]
    fn a_small_view_queues_only_the_square_around_the_player() {
        let (mut session, _world, _spawn) = open(Terrain::new(0), ChunkStore::default(), None);
        session.set_view(8);
        session.refill();
        let side = 8 * 2 + 1;
        let baked = (BAKED * 2 + 1) as usize;
        assert_eq!(session.queue.len(), side * side - baked * baked);
    }

    fn settle(session: &mut Practice, world: &mut World, x: f64, z: f64) {
        for _ in 0..4000 {
            let grown = session.grow(x, z);
            for (cx, cz) in grown.removed {
                world.remove_column(ColumnPos { x: cx, z: cz });
            }
            for (cx, cz, column) in grown.added {
                world.insert_column(ColumnPos { x: cx, z: cz }, column);
            }
            if session.queue.is_empty() && session.in_flight == 0 {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        panic!("the world did not settle");
    }

    #[test]
    fn the_world_refills_around_a_player_far_from_spawn() {
        let (mut session, mut world, _spawn) = open(Terrain::new(0), ChunkStore::default(), None);
        session.set_view(2);
        let (x, z) = (160_000.5, -240_000.5);
        settle(&mut session, &mut world, x, z);
        let (cx, cz) = (chunk_of(x), chunk_of(z));
        for dz in -2..=2 {
            for dx in -2..=2 {
                let pos = ColumnPos {
                    x: cx + dx,
                    z: cz + dz,
                };
                assert!(world.column(pos).is_some(), "missing {dx},{dz}");
            }
        }
        assert!(session.lod_near_chunks() > 0);
    }

    #[test]
    fn a_long_walk_keeps_the_loaded_columns_bounded() {
        let (mut session, mut world, spawn) = open(Terrain::new(0), ChunkStore::default(), None);
        let view = 2;
        session.set_view(view as u8);
        let limit = ((2 * view + 5) * (2 * view + 5)) as usize;
        let mut most = 0;
        for step in 0..200 {
            let x = spawn[0] + f64::from(step) * 16.0;
            settle(&mut session, &mut world, x, spawn[2]);
            most = most.max(world.columns().count());
            assert!(world.columns().count() <= limit, "step {step}");
            assert!(session.loaded.len() <= limit);
        }
        assert!(most > ((2 * view + 1) * (2 * view + 1)) as usize);
        let here = chunk_of(spawn[0] + 199.0 * 16.0);
        assert!(
            world
                .column(ColumnPos {
                    x: here,
                    z: chunk_of(spawn[2])
                })
                .is_some()
        );
        assert!(
            world
                .column(ColumnPos {
                    x: here - 20,
                    z: chunk_of(spawn[2])
                })
                .is_none()
        );
    }

    #[test]
    fn an_edited_column_survives_unloading_and_loading_again() {
        let (mut session, mut world, spawn) = open(Terrain::new(0), ChunkStore::default(), None);
        session.set_view(2);
        let (bx, bz) = (floor_double(spawn[0]), floor_double(spawn[2]));
        world.set_block(bx, 200, bz, BlockState::new(20, 0));
        let pos = ColumnPos {
            x: bx.div_euclid(16),
            z: bz.div_euclid(16),
        };
        assert!(world.is_edited(pos));
        let removed = world.is_edited(pos);
        let column = world.remove_column(pos).expect("column");
        assert!(removed);
        session.keep_edited(pos.x, pos.z, crate::saves::saved_chunk(&column));
        assert_eq!(session.take_evicted().len(), 1);
        let back = column_at(&session.terrain, &session.saved, pos.x, pos.z);
        assert_eq!(
            block_in(
                &back,
                bx.rem_euclid(16) as usize,
                200,
                bz.rem_euclid(16) as usize
            ),
            BlockState::new(20, 0)
        );
    }
}
