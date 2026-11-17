use std::collections::VecDeque;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};

use mako_integrated_server::{BlockPos, BlockSink, ChunkColumn, ChunkStore, SavedChunk, Terrain};
use mako_physics::floor_double;
use mako_world::light::light_alone;
use mako_world::{BlockState, Column, ColumnPos, Section, World};
use rustc_hash::FxHashSet;

use crate::saves::column_from_saved;

const MIN_VIEW: i32 = 2;
const MAX_VIEW: i32 = 64;
const BAKED: i32 = 3;
const UNLOAD_MARGIN: i32 = 2;
const CHUNK_BUDGET: usize = 2;
const LOD_NEAR_CHUNKS: u32 = 3;
const MAX_IN_FLIGHT: usize = 8;
const MAX_GENERATORS: usize = 4;
const MAX_DELIVERED: usize = 4;

pub struct Practice {
    terrain: Terrain,
    spawn: [f64; 3],
    saved: ChunkStore,
    center: (i32, i32),
    view: i32,
    full_radius: i32,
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
        self.spawn
    }

    pub fn settled(&self) -> bool {
        self.queue.is_empty() && self.in_flight == 0
    }

    pub fn set_view(&mut self, chunks: u8) {
        let view = i32::from(chunks).clamp(MIN_VIEW, MAX_VIEW);
        if view != self.view {
            self.view = view;
            self.full_radius = self.full_radius.min(view);
            self.stale = true;
            self.queue.clear();
        }
    }

    pub fn lod_near_chunks(&self) -> u32 {
        u32::try_from(self.full_radius)
            .unwrap_or(0)
            .max(LOD_NEAR_CHUNKS)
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
    let mut baked = Vec::new();
    for z in (near.1 - BAKED)..=(near.1 + BAKED) {
        for x in (near.0 - BAKED)..=(near.0 + BAKED) {
            baked.push((x, z));
        }
    }
    for (x, z, column) in columns_at(&terrain, &saved, &baked) {
        world.insert_column(ColumnPos { x, z }, column);
        loaded.insert((x, z));
    }
    world.compute_light();
    let session = Practice {
        terrain,
        spawn,
        saved,
        center: near,
        view: 12,
        full_radius: BAKED,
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

fn columns_at(
    terrain: &Terrain,
    saved: &ChunkStore,
    positions: &[(i32, i32)],
) -> Vec<(i32, i32, Column)> {
    let threads = generator_count().max(1);
    let per_thread = positions.len().div_ceil(threads).max(1);
    std::thread::scope(|scope| {
        let parts: Vec<_> = positions
            .chunks(per_thread)
            .map(|part| {
                scope.spawn(move || {
                    part.iter()
                        .map(|&(x, z)| (x, z, column_at(terrain, saved, x, z)))
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        parts
            .into_iter()
            .flat_map(|part| match part.join() {
                Ok(columns) => columns,
                Err(panic) => std::panic::resume_unwind(panic),
            })
            .collect()
    })
}

fn generator_count() -> usize {
    std::thread::available_parallelism()
        .map_or(1, |n| n.get())
        .saturating_sub(2)
        .clamp(1, MAX_GENERATORS)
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
    light_alone(column_at(terrain, saved, cx, cz))
}

type Delivery = (i32, i32, Column);

pub struct Grown {
    pub added: Vec<(i32, i32, Column)>,
    pub removed: Vec<(i32, i32)>,
}

fn spawn_generator(terrain: Terrain) -> (Sender<(i32, i32)>, Receiver<Delivery>) {
    let (requests, wanted) = channel::<(i32, i32)>();
    let (sender, results) = channel();
    let wanted = Arc::new(Mutex::new(wanted));
    for index in 0..generator_count() {
        let wanted = Arc::clone(&wanted);
        let sender = sender.clone();
        let spawned = std::thread::Builder::new()
            .name(format!("mako-terrain-{index}"))
            .spawn(move || {
                let none = ChunkStore::default();
                loop {
                    let next = wanted.lock().unwrap_or_else(PoisonError::into_inner).recv();
                    let Ok((cx, cz)) = next else {
                        break;
                    };
                    let column = lit_column(&terrain, &none, cx, cz);
                    if sender.send((cx, cz, column)).is_err() {
                        break;
                    }
                }
            });
        if let Err(error) = spawned {
            log::warn!("cannot start a terrain thread: {error}");
        }
    }
    (requests, results)
}

impl Practice {
    pub fn grow(&mut self, x: f64, z: f64) -> Grown {
        let cx = chunk_of(x);
        let cz = chunk_of(z);
        let mut removed = Vec::new();
        if self.stale || (cx, cz) != self.center {
            let moved = (cx - self.center.0).abs().max((cz - self.center.1).abs());
            self.full_radius = (self.full_radius - moved).max(0);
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
        if self.settled() {
            self.full_radius = self.view;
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

    fn block_in(column: &Column, lx: usize, y: i32, lz: usize) -> BlockState {
        let Some(section) = column.sections[(y >> 4) as usize].as_ref() else {
            return BlockState::AIR;
        };
        section.blocks()[Section::index(lx, (y & 15) as usize, lz)]
    }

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

    fn deliver_all(session: &mut Practice, world: &mut World, at: [f64; 3]) {
        let mut idle = 0;
        while idle < 200 {
            let added = session.grow(at[0], at[2]).added;
            if added.is_empty() && session.queue.is_empty() && session.in_flight == 0 {
                break;
            }
            if added.is_empty() {
                idle += 1;
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            for (cx, cz, column) in added {
                let mut dirty = Vec::new();
                world.insert_lit_column(ColumnPos { x: cx, z: cz }, column, &mut dirty);
            }
        }
    }

    fn assert_matches_full_relight(world: &World) {
        let mut fresh = World::new();
        for (pos, column) in world.columns() {
            fresh.insert_column(*pos, column.clone());
        }
        fresh.compute_light();
        let mut wrong = 0;
        let mut first = None;
        for (pos, _) in world.columns() {
            for lx in 0..16 {
                for lz in 0..16 {
                    let (x, z) = (pos.x * 16 + lx, pos.z * 16 + lz);
                    for y in 0..256 {
                        let got = (world.sky_light_at(x, y, z), world.block_light_at(x, y, z));
                        let want = (fresh.sky_light_at(x, y, z), fresh.block_light_at(x, y, z));
                        if got != want {
                            wrong += 1;
                            first.get_or_insert(([x, y, z], got, want));
                        }
                    }
                }
            }
        }
        assert_eq!(wrong, 0, "first wrong cell (pos, got, want): {first:?}");
    }

    #[test]
    fn delivered_columns_light_like_a_full_relight() {
        let (mut session, mut world, spawn) = open(Terrain::new(0), ChunkStore::default(), None);
        let away = [spawn[0] + 48.0, spawn[1], spawn[2] + 32.0];
        deliver_all(&mut session, &mut world, away);
        assert!(world.columns().count() > 49);
        assert_matches_full_relight(&world);
    }

    #[test]
    fn saved_columns_light_like_generated_ones() {
        let terrain = Terrain::new(7);
        let spawn = terrain.spawn_pos();
        let (cx, cz) = (chunk_of(spawn[0]) + 4, chunk_of(spawn[2]));
        let mut store = ChunkStore::default();
        let mut column = column_at(&terrain, &ChunkStore::default(), cx, cz);
        let top = (0..16)
            .rev()
            .find(|&sy| column.sections[sy].is_some())
            .unwrap_or(0);
        column.sections[top + 1]
            .get_or_insert_with(Section::empty)
            .set(8, 0, 8, BlockState::new(89, 0));
        store.insert(cx, cz, crate::saves::saved_chunk(&column));
        let (mut session, mut world, _) = open(terrain, store, None);
        deliver_all(&mut session, &mut world, spawn);
        assert!(world.column(ColumnPos { x: cx, z: cz }).is_some());
        assert_matches_full_relight(&world);
    }

    #[test]
    fn a_hole_dug_in_a_delivered_column_is_lit_by_the_sky() {
        let (mut session, mut world, spawn) = open(Terrain::new(0), ChunkStore::default(), None);
        let away = [spawn[0] + 64.0, spawn[1], spawn[2]];
        deliver_all(&mut session, &mut world, away);
        let x = floor_double(away[0]);
        let z = floor_double(away[2]);
        let top = (0..256)
            .rev()
            .find(|&y| !world.block(x, y, z).is_air())
            .unwrap_or(0);
        let mut dirty = Vec::new();
        for y in [top, top - 1] {
            world.set_block_lit(x, y, z, BlockState::AIR, &mut dirty);
        }
        assert_eq!(world.sky_light_at(x, top - 1, z), 15);
        assert_matches_full_relight(&world);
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
    fn the_far_terrain_hole_follows_the_fully_loaded_square() {
        let (mut session, mut world, spawn) = open(Terrain::new(0), ChunkStore::default(), None);
        session.set_view(5);
        assert_eq!(session.lod_near_chunks(), LOD_NEAR_CHUNKS);
        deliver_all(&mut session, &mut world, spawn);
        assert!(session.settled());
        assert_eq!(session.lod_near_chunks(), 5);
        session.grow(spawn[0] + 16.0, spawn[2]);
        assert!(!session.settled());
        assert_eq!(session.lod_near_chunks(), 4);
        session.set_view(2);
        assert_eq!(session.lod_near_chunks(), LOD_NEAR_CHUNKS);
    }

    #[test]
    fn a_settled_session_does_not_rescan_its_square_every_frame() {
        let (mut session, mut world, spawn) = open(Terrain::new(0), ChunkStore::default(), None);
        session.set_view(4);
        deliver_all(&mut session, &mut world, spawn);
        assert!(session.settled());
        assert!(!session.stale);
        session.grow(spawn[0], spawn[2]);
        assert!(session.queue.is_empty() && !session.stale);
        session.set_view(6);
        assert!(session.stale);
        session.grow(spawn[0], spawn[2]);
        assert!(!session.queue.is_empty());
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

    #[test]
    fn delivered_columns_leave_no_stale_meshes() {
        use mako_render::mesher::Mesher;
        use mako_world::SectionPos;
        let (mut session, mut world, spawn) = open(Terrain::new(0), ChunkStore::default(), None);
        session.set_view(5);
        let mut mesher = Mesher::new();
        let mut meshes = std::collections::HashMap::new();
        let mut dirty: Vec<SectionPos> = world
            .columns()
            .flat_map(|(pos, _)| {
                (0..16).map(|y| SectionPos {
                    x: pos.x,
                    y,
                    z: pos.z,
                })
            })
            .collect();
        let mut idle = 0;
        while idle < 400 {
            for pos in dirty.drain(..) {
                meshes.insert(pos, mesher.mesh_section(&world, pos));
            }
            let added = session.grow(spawn[0], spawn[2]).added;
            if added.is_empty() {
                if session.settled() {
                    break;
                }
                idle += 1;
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            for (cx, cz, column) in added {
                world.insert_lit_column(ColumnPos { x: cx, z: cz }, column, &mut dirty);
            }
        }
        assert_eq!(world.columns().count(), 121);
        let stale: Vec<_> = meshes
            .iter()
            .filter(|(pos, mesh)| mesher.mesh_section(&world, **pos) != **mesh)
            .map(|(pos, _)| *pos)
            .collect();
        assert!(stale.is_empty(), "stale sections: {stale:?}");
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
