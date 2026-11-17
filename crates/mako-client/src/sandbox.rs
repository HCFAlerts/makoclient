use std::cmp::Reverse;
use std::collections::VecDeque;
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::time::{Duration, Instant};

use mako_integrated_server::{BlockPos, BlockSink, ChunkColumn, ChunkStore, Terrain};
use mako_physics::floor_double;
use mako_render::MeshQueue;
use mako_world::light::light_alone;
use mako_world::{BlockState, Column, ColumnPos, Section, World};
use rustc_hash::FxHashSet;

use crate::saves::column_from_saved;

const MIN_VIEW: i32 = 2;
const MAX_VIEW: i32 = 64;
const BAKED: i32 = 3;
const WORLD_LIMIT: i32 = 32;
const LOD_NEAR_CHUNKS: u32 = 3;
const MAX_WORKERS: usize = 16;
const INTAKE_BUDGET: Duration = Duration::from_millis(2);

type Delivery = (i32, i32, Column);

#[derive(Default)]
struct Board {
    jobs: Vec<(i32, i32)>,
    stopped: bool,
}

#[derive(Default)]
struct Shared {
    board: Mutex<Board>,
    wake: Condvar,
    done: Mutex<VecDeque<Delivery>>,
}

impl Shared {
    fn next_job(&self) -> Option<(i32, i32)> {
        let mut board = self.board.lock().unwrap_or_else(PoisonError::into_inner);
        loop {
            if board.stopped {
                return None;
            }
            if let Some(job) = board.jobs.pop() {
                return Some(job);
            }
            board = self
                .wake
                .wait(board)
                .unwrap_or_else(PoisonError::into_inner);
        }
    }
}

pub struct Practice {
    spawn: [f64; 3],
    origin: (i32, i32),
    center: (i32, i32),
    view: i32,
    full_radius: i32,
    stale: bool,
    loaded: FxHashSet<(i32, i32)>,
    outstanding: usize,
    wanted: Vec<(i32, i32)>,
    arrived: VecDeque<Delivery>,
    shared: Arc<Shared>,
}

impl Practice {
    pub fn spawn(&self) -> [f64; 3] {
        self.spawn
    }

    pub fn settled(&self) -> bool {
        self.outstanding == 0 && self.arrived.is_empty()
    }

    pub fn set_view(&mut self, chunks: u8) {
        let view = i32::from(chunks).clamp(MIN_VIEW, MAX_VIEW);
        if view != self.view {
            self.view = view;
            self.full_radius = self.full_radius.min(view);
            self.stale = true;
        }
    }

    pub fn lod_near_chunks(&self) -> u32 {
        let inside = (self.center.0 - self.origin.0).abs() < WORLD_LIMIT - self.view
            && (self.center.1 - self.origin.1).abs() < WORLD_LIMIT - self.view;
        if inside {
            u32::try_from(self.full_radius)
                .unwrap_or(0)
                .max(LOD_NEAR_CHUNKS)
        } else {
            0
        }
    }

    pub fn square_ready(
        &self,
        world: &World,
        meshing: &MeshQueue,
        (x, z): (f64, f64),
        radius: i32,
    ) -> bool {
        if radius > self.view {
            return false;
        }
        let center = ColumnPos {
            x: chunk_of(x),
            z: chunk_of(z),
        };
        let loaded = (-radius..=radius).all(|dz| {
            (-radius..=radius).all(|dx| {
                let pos = ColumnPos {
                    x: center.x + dx,
                    z: center.z + dz,
                };
                !in_world(self.origin, pos.x, pos.z) || world.column(pos).is_some()
            })
        });
        loaded && !meshing.has_work_near(center, radius)
    }
}

impl Drop for Practice {
    fn drop(&mut self) {
        self.shared
            .board
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .stopped = true;
        self.shared.wake.notify_all();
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
    let mut baked = Vec::new();
    for z in (near.1 - BAKED)..=(near.1 + BAKED) {
        for x in (near.0 - BAKED)..=(near.0 + BAKED) {
            if in_world(origin, x, z) {
                baked.push((x, z));
            }
        }
    }
    let mut dirty = Vec::new();
    for (x, z, column) in lit_columns(&terrain, &saved, &baked) {
        world.insert_lit_column(ColumnPos { x, z }, column, &mut dirty);
        dirty.clear();
        loaded.insert((x, z));
    }
    let shared = Arc::new(Shared::default());
    spawn_workers(terrain, Arc::new(saved), &shared);
    let session = Practice {
        spawn,
        origin,
        center: near,
        view: 12,
        full_radius: BAKED,
        stale: true,
        loaded,
        outstanding: 0,
        wanted: Vec::new(),
        arrived: VecDeque::new(),
        shared,
    };
    (session, world, start)
}

fn within_limit(origin: (i32, i32), at: &[f64; 3]) -> bool {
    (chunk_of(at[0]) - origin.0).abs() < WORLD_LIMIT
        && (chunk_of(at[2]) - origin.1).abs() < WORLD_LIMIT
}

fn in_world(origin: (i32, i32), x: i32, z: i32) -> bool {
    (x - origin.0).abs() <= WORLD_LIMIT && (z - origin.1).abs() <= WORLD_LIMIT
}

fn lit_columns(terrain: &Terrain, saved: &ChunkStore, positions: &[(i32, i32)]) -> Vec<Delivery> {
    let per_thread = positions.len().div_ceil(worker_count()).max(1);
    std::thread::scope(|scope| {
        let parts: Vec<_> = positions
            .chunks(per_thread)
            .map(|part| {
                scope.spawn(move || {
                    part.iter()
                        .map(|&(x, z)| (x, z, lit_column(terrain, saved, x, z)))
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

fn worker_count() -> usize {
    mako_sysmem::background::budget().min(MAX_WORKERS)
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

fn spawn_workers(terrain: Terrain, saved: Arc<ChunkStore>, shared: &Arc<Shared>) {
    for index in 0..worker_count() {
        let saved = Arc::clone(&saved);
        let shared = Arc::clone(shared);
        let spawned = std::thread::Builder::new()
            .name(format!("mako-terrain-{index}"))
            .spawn(move || {
                mako_sysmem::background::lower_current_thread();
                while let Some((cx, cz)) = shared.next_job() {
                    let slot = mako_sysmem::background::slot();
                    let column = lit_column(&terrain, &saved, cx, cz);
                    drop(slot);
                    shared
                        .done
                        .lock()
                        .unwrap_or_else(PoisonError::into_inner)
                        .push_back((cx, cz, column));
                }
            });
        if let Err(error) = spawned {
            log::warn!("cannot start a terrain thread: {error}");
        }
    }
}

impl Practice {
    pub fn grow(&mut self, x: f64, z: f64) {
        let cx = chunk_of(x);
        let cz = chunk_of(z);
        if self.stale || (cx, cz) != self.center {
            let moved = (cx - self.center.0).abs().max((cz - self.center.1).abs());
            self.full_radius = (self.full_radius - moved).max(0);
            self.center = (cx, cz);
            self.stale = false;
            self.refill();
        }
        let before = self.arrived.len();
        self.arrived.append(
            &mut self
                .shared
                .done
                .lock()
                .unwrap_or_else(PoisonError::into_inner),
        );
        self.outstanding = self.outstanding.saturating_sub(self.arrived.len() - before);
        if self.settled() {
            self.full_radius = self.view;
        }
    }

    pub fn deliver(&mut self, mut insert: impl FnMut(Delivery)) {
        let started = Instant::now();
        while started.elapsed() < INTAKE_BUDGET {
            let Some(delivery) = self.next_arrival() else {
                break;
            };
            insert(delivery);
        }
    }

    fn next_arrival(&mut self) -> Option<Delivery> {
        self.arrived.pop_front()
    }

    fn refill(&mut self) {
        self.withdraw();
        self.plan();
        self.publish();
    }

    fn withdraw(&mut self) {
        self.wanted.clear();
        std::mem::swap(
            &mut self
                .shared
                .board
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .jobs,
            &mut self.wanted,
        );
        self.outstanding = self.outstanding.saturating_sub(self.wanted.len());
        for job in self.wanted.drain(..) {
            self.loaded.remove(&job);
        }
    }

    fn plan(&mut self) {
        let (cx, cz) = self.center;
        for dz in -self.view..=self.view {
            for dx in -self.view..=self.view {
                let (x, z) = (cx + dx, cz + dz);
                if in_world(self.origin, x, z) && self.loaded.insert((x, z)) {
                    self.wanted.push((x, z));
                }
            }
        }
        self.outstanding += self.wanted.len();
        self.wanted.sort_unstable_by_key(|&(x, z)| {
            let (dx, dz) = ((x - cx).abs(), (z - cz).abs());
            Reverse((dx.max(dz), dx + dz, x, z))
        });
    }

    fn publish(&mut self) {
        if self.wanted.is_empty() {
            return;
        }
        std::mem::swap(
            &mut self
                .shared
                .board
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .jobs,
            &mut self.wanted,
        );
        self.shared.wake.notify_all();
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
        session.grow(spawn[0], spawn[2]);
        let mut moved = Vec::new();
        for _ in 0..600 {
            session.grow(spawn[0] + 80.0, spawn[2]);
            moved.extend(arrivals(&mut session));
            if moved.len() >= 2 {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert!(moved.len() >= 2);
    }

    fn arrivals(session: &mut Practice) -> Vec<Delivery> {
        std::iter::from_fn(|| session.next_arrival()).collect()
    }

    #[test]
    fn delivery_stops_when_the_frame_budget_is_spent() {
        let (mut session, _world, spawn) = open(Terrain::new(0), ChunkStore::default(), None);
        session.set_view(5);
        let deadline = Instant::now() + Duration::from_secs(300);
        while session.arrived.len() < 2 && Instant::now() < deadline {
            session.grow(spawn[0], spawn[2]);
            std::thread::sleep(Duration::from_millis(5));
        }
        let mut taken = 0;
        session.deliver(|_| {
            taken += 1;
            std::thread::sleep(INTAKE_BUDGET);
        });
        assert_eq!(taken, 1);
        assert!(!session.arrived.is_empty());
        assert!(!session.settled());
    }

    fn deliver_all(session: &mut Practice, world: &mut World, at: [f64; 3]) {
        let deadline = Instant::now() + Duration::from_secs(300);
        while Instant::now() < deadline {
            session.grow(at[0], at[2]);
            let added = arrivals(session);
            if added.is_empty() && session.settled() {
                return;
            }
            if added.is_empty() {
                std::thread::sleep(Duration::from_millis(5));
            }
            for (cx, cz, column) in added {
                let mut dirty = Vec::new();
                world.insert_lit_column(ColumnPos { x: cx, z: cz }, column, &mut dirty);
            }
        }
        panic!("the session did not settle");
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
        session.plan();
        let side = (WORLD_LIMIT * 2 + 1) as usize;
        let baked = (BAKED * 2 + 1) as usize;
        assert_eq!(session.wanted.len(), side * side - baked * baked);
        let (cx, cz) = session.center;
        let rings: Vec<i32> = session
            .wanted
            .iter()
            .rev()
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
        assert!(session.settled() && !session.stale);
        session.set_view(6);
        assert!(session.stale);
        session.grow(spawn[0], spawn[2]);
        assert!(!session.settled());
    }

    #[test]
    fn a_small_view_queues_only_the_square_around_the_player() {
        let (mut session, _world, _spawn) = open(Terrain::new(0), ChunkStore::default(), None);
        session.set_view(8);
        session.plan();
        let side = 8 * 2 + 1;
        let baked = (BAKED * 2 + 1) as usize;
        assert_eq!(session.wanted.len(), side * side - baked * baked);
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
        let deadline = Instant::now() + Duration::from_secs(300);
        while Instant::now() < deadline {
            for pos in dirty.drain(..) {
                meshes.insert(pos, mesher.mesh_section(&world, pos));
            }
            session.grow(spawn[0], spawn[2]);
            let added = arrivals(&mut session);
            if added.is_empty() {
                if session.settled() {
                    break;
                }
                std::thread::sleep(Duration::from_millis(5));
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

    fn noop_renderer() -> mako_render::WorldRenderer {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
            backends: wgpu::Backends::NOOP,
            backend_options: wgpu::BackendOptions {
                noop: wgpu::NoopBackendOptions {
                    enable: true,
                    ..Default::default()
                },
                ..Default::default()
            },
            ..wgpu::InstanceDescriptor::new_without_display_handle()
        });
        let adapter = pollster::block_on(instance.request_adapter(&Default::default())).unwrap();
        let (device, queue) =
            pollster::block_on(adapter.request_device(&Default::default())).unwrap();
        let queue = mako_render::queue_gate::GatedQueue::new(queue, Default::default());
        let uniforms = mako_render::frame_uniforms::FrameUniforms::new(&device);
        mako_render::WorldRenderer::new(
            &device,
            &queue,
            &uniforms,
            &mako_render::checker_atlas(),
            wgpu::TextureFormat::Bgra8UnormSrgb,
            adapter.get_info().device_type,
            false,
        )
    }

    fn fake_render(data: &mut [u64]) -> u64 {
        let mut acc = 0u64;
        for _ in 0..1200 {
            for v in data.iter_mut() {
                *v = v.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
                acc ^= *v;
            }
        }
        acc
    }

    #[test]
    #[ignore = "measurement, run with --release --ignored --nocapture"]
    fn load_phase_frame_times() {
        let view: u8 = std::env::var("MAKO_LOAD_VIEW")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(12);
        let mut data = vec![1u64; 4096];
        let calibrate = Instant::now();
        let mut sink = 0;
        for _ in 0..50 {
            sink ^= fake_render(&mut data);
        }
        let idle = calibrate.elapsed() / 50;
        let mut renderer = noop_renderer();
        let mut queue = MeshQueue::default();
        let started = Instant::now();
        let (mut session, mut world, spawn) = open(Terrain::new(0), ChunkStore::default(), None);
        let mut initial = Vec::new();
        for (pos, _) in world.columns() {
            for y in 0..16 {
                initial.push(mako_world::SectionPos {
                    x: pos.x,
                    y,
                    z: pos.z,
                });
            }
        }
        queue.push(&initial);
        session.set_view(view);
        let eye = glam::Vec3::new(spawn[0] as f32, spawn[1] as f32 + 1.62, spawn[2] as f32);
        let mut frames = Vec::new();
        let mut intake = Vec::new();
        let mut pumps = Vec::new();
        let mut ready = [None, None];
        let mut relit = Vec::new();
        while started.elapsed() < Duration::from_secs(60) {
            let frame = Instant::now();
            session.grow(spawn[0], spawn[2]);
            session.deliver(|(cx, cz, column)| {
                world.insert_lit_column(ColumnPos { x: cx, z: cz }, column, &mut relit);
                queue.push(&relit);
                relit.clear();
            });
            intake.push(frame.elapsed());
            sink ^= fake_render(&mut data);
            let pump = Instant::now();
            queue.pump(&world, &mut renderer, eye, Duration::from_millis(2));
            pumps.push(pump.elapsed());
            for (slot, radius) in ready.iter_mut().zip([8, 12]) {
                if slot.is_none()
                    && session.square_ready(&world, &queue, (spawn[0], spawn[2]), radius)
                {
                    *slot = Some(started.elapsed());
                }
            }
            frames.push(frame.elapsed());
            if ready[1].is_some() {
                break;
            }
        }
        let stats = |samples: &mut Vec<Duration>| {
            samples.sort_unstable();
            let at = |q: f64| samples[((samples.len() - 1) as f64 * q).round() as usize];
            format!(
                "median {:.2} p99 {:.2} worst {:.2} ms",
                at(0.5).as_secs_f64() * 1e3,
                at(0.99).as_secs_f64() * 1e3,
                at(1.0).as_secs_f64() * 1e3
            )
        };
        println!(
            "view {view}: idle render {:.2} ms, r8 {:?} r12 {:?}, {} frames",
            idle.as_secs_f64() * 1e3,
            ready[0],
            ready[1],
            frames.len()
        );
        println!("  frame  {}", stats(&mut frames));
        println!("  intake {}", stats(&mut intake));
        println!("  pump   {}", stats(&mut pumps));
        assert_ne!(sink, 1);
    }
}
