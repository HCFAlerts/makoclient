use std::collections::HashSet;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use glam::Vec3;
use mako_world::{SectionPos, World};

use crate::mesher::{Mesher, SectionMesh, SectionSnapshot, TerrainSettings, snapshot_section};
use crate::world_renderer::WorldRenderer;

const WINDOW: usize = 96;
const IN_FLIGHT_PER_WORKER: usize = 2;

enum Job {
    Mesh {
        epoch: u64,
        snap: SectionSnapshot,
        settings: TerrainSettings,
    },
    Stop,
}

fn meshing_part(settings: TerrainSettings) -> (u8, bool, bool) {
    (
        settings.smooth_lighting,
        settings.fancy,
        settings.alternate_blocks,
    )
}

struct Outcome {
    epoch: u64,
    pos: SectionPos,
    mesh: SectionMesh,
}

pub fn mesh_worker_count() -> usize {
    let cores = std::thread::available_parallelism().map_or(1, |n| n.get());
    cores.saturating_sub(1).clamp(1, 8)
}

#[derive(Default)]
pub struct MeshQueue {
    pending: HashSet<SectionPos>,
    in_flight: HashSet<SectionPos>,
    scratch: Vec<(f32, SectionPos)>,
    taken: Vec<SectionPos>,
    epoch: u64,
    settings: TerrainSettings,
    jobs: Option<Sender<Job>>,
    done: Option<Receiver<Outcome>>,
    workers: Vec<JoinHandle<()>>,
}

fn distance_squared(eye: Vec3, pos: SectionPos) -> f32 {
    let center = Vec3::new(
        pos.x as f32 * 16.0 + 8.0,
        pos.y as f32 * 16.0 + 8.0,
        pos.z as f32 * 16.0 + 8.0,
    );
    (center - eye).length_squared()
}

impl MeshQueue {
    pub fn push(&mut self, positions: &[SectionPos]) {
        self.pending.extend(positions.iter().copied());
    }

    pub fn len(&self) -> usize {
        self.pending.len() + self.in_flight.len()
    }

    pub fn is_empty(&self) -> bool {
        self.pending.is_empty() && self.in_flight.is_empty()
    }

    pub fn clear(&mut self) {
        self.pending.clear();
        self.in_flight.clear();
        self.epoch = self.epoch.wrapping_add(1);
    }

    pub fn take_nearest(&mut self, eye: Vec3, count: usize, out: &mut Vec<SectionPos>) {
        self.scratch.clear();
        self.scratch
            .extend(self.pending.iter().map(|&p| (distance_squared(eye, p), p)));
        let count = count.min(self.scratch.len());
        if count == 0 {
            return;
        }
        if count < self.scratch.len() {
            self.scratch
                .select_nth_unstable_by(count - 1, |a, b| a.0.total_cmp(&b.0));
        }
        for &(_, pos) in &self.scratch[..count] {
            self.pending.remove(&pos);
            out.push(pos);
        }
    }

    fn ensure_workers(&mut self) {
        if self.jobs.is_some() {
            return;
        }
        let n = mesh_worker_count();
        let (job_tx, job_rx) = mpsc::channel();
        let (done_tx, done_rx) = mpsc::channel();
        let job_rx = Arc::new(Mutex::new(job_rx));
        let mut workers = Vec::with_capacity(n);
        for i in 0..n {
            let job_rx = Arc::clone(&job_rx);
            let done_tx = done_tx.clone();
            match std::thread::Builder::new()
                .name(format!("mako-mesh-{i}"))
                .spawn(move || {
                    let mut mesher = Mesher::new();
                    loop {
                        let job = {
                            let lock = job_rx
                                .lock()
                                .unwrap_or_else(std::sync::PoisonError::into_inner);
                            lock.recv()
                        };
                        match job {
                            Ok(Job::Mesh {
                                epoch,
                                snap,
                                settings,
                            }) => {
                                let pos = snap.pos;
                                mesher.set_settings(settings);
                                let mesh = mesher.mesh_snapshot(&snap);
                                if done_tx.send(Outcome { epoch, pos, mesh }).is_err() {
                                    break;
                                }
                            }
                            Ok(Job::Stop) | Err(_) => break,
                        }
                    }
                }) {
                Ok(handle) => workers.push(handle),
                Err(err) => log::warn!("could not start a mesh worker: {err}"),
            }
        }
        if workers.is_empty() {
            return;
        }
        self.jobs = Some(job_tx);
        self.done = Some(done_rx);
        self.workers = workers;
    }

    fn apply_ready(
        &mut self,
        renderer: &mut WorldRenderer,
        budget: Duration,
        start: Instant,
    ) -> usize {
        let Some(done) = &self.done else {
            return 0;
        };
        let mut applied = 0;
        while start.elapsed() < budget {
            let outcome = match done.try_recv() {
                Ok(outcome) => outcome,
                Err(_) => break,
            };
            self.in_flight.remove(&outcome.pos);
            if outcome.epoch != self.epoch {
                continue;
            }
            if self.pending.contains(&outcome.pos) {
                continue;
            }
            renderer.update_section(outcome.pos, outcome.mesh);
            applied += 1;
        }
        applied
    }

    fn submit_ready(&mut self, world: &World, renderer: &mut WorldRenderer, eye: Vec3) {
        let Some(jobs) = self.jobs.clone() else {
            return;
        };
        let cap = mesh_worker_count() * IN_FLIGHT_PER_WORKER;
        if self.in_flight.len() >= cap {
            return;
        }
        let mut taken = std::mem::take(&mut self.taken);
        taken.clear();
        let want = cap.saturating_sub(self.in_flight.len()).min(WINDOW);
        self.take_nearest(eye, want, &mut taken);
        let epoch = self.epoch;
        for pos in taken.drain(..) {
            if self.in_flight.contains(&pos) {
                self.pending.insert(pos);
                continue;
            }
            let Some(snap) = snapshot_section(world, pos) else {
                renderer.update_section(pos, SectionMesh::default());
                continue;
            };
            if jobs
                .send(Job::Mesh {
                    epoch,
                    snap,
                    settings: self.settings,
                })
                .is_err()
            {
                self.pending.insert(pos);
                break;
            }
            self.in_flight.insert(pos);
        }
        self.taken = taken;
    }

    pub fn pump(
        &mut self,
        world: &World,
        renderer: &mut WorldRenderer,
        eye: Vec3,
        budget: Duration,
    ) -> usize {
        let current = renderer.terrain_settings();
        if meshing_part(current) != meshing_part(self.settings) {
            self.epoch = self.epoch.wrapping_add(1);
            let resident: Vec<SectionPos> = renderer.resident_positions().collect();
            self.pending.extend(resident);
        }
        self.settings = current;
        if self.pending.is_empty() && self.in_flight.is_empty() {
            return 0;
        }
        profiling::scope!("mesh queue");
        self.ensure_workers();
        let start = Instant::now();
        let applied = self.apply_ready(renderer, budget, start);
        self.submit_ready(world, renderer, eye);
        applied
    }
}

impl Drop for MeshQueue {
    fn drop(&mut self) {
        if let Some(jobs) = self.jobs.take() {
            for _ in &self.workers {
                let _ = jobs.send(Job::Stop);
            }
        }
        for worker in self.workers.drain(..) {
            let _ = worker.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mako_world::{BlockState, Column, ColumnPos, Section, SectionPos, World};

    fn pos(x: i32) -> SectionPos {
        SectionPos { x, y: 0, z: 0 }
    }

    #[test]
    fn nearest_sections_come_first_and_duplicates_collapse() {
        let mut queue = MeshQueue::default();
        queue.push(&[pos(9), pos(1), pos(5), pos(1), pos(-3)]);
        assert_eq!(queue.len(), 4);
        let mut out = Vec::new();
        queue.take_nearest(Vec3::new(0.0, 8.0, 8.0), 2, &mut out);
        out.sort_by_key(|p| p.x);
        assert_eq!(out, vec![pos(-3), pos(1)]);
        let mut rest = Vec::new();
        queue.take_nearest(Vec3::new(0.0, 8.0, 8.0), 10, &mut rest);
        rest.sort_by_key(|p| p.x);
        assert_eq!(rest, vec![pos(5), pos(9)]);
        assert!(queue.is_empty());
    }

    #[test]
    fn order_follows_the_given_eye() {
        let mut queue = MeshQueue::default();
        queue.push(&[pos(-50), pos(50)]);
        let mut out = Vec::new();
        queue.take_nearest(Vec3::new(800.0, 8.0, 8.0), 1, &mut out);
        assert_eq!(out, vec![pos(50)]);
    }

    #[test]
    fn worker_count_leaves_a_core_for_drawing() {
        let cores = std::thread::available_parallelism().map_or(1, |n| n.get());
        let workers = mesh_worker_count();
        assert!(workers >= 1);
        assert!(workers <= 8);
        if cores >= 2 {
            assert!(workers < cores);
        }
    }

    fn stone_world() -> World {
        let mut world = World::new();
        let mut section = Section::empty();
        section.set(0, 0, 0, BlockState::new(1, 0));
        let mut column = Column::empty();
        column.sections[0] = Some(section);
        world.insert_column(ColumnPos { x: 0, z: 0 }, column);
        world
    }

    #[test]
    fn snapshot_mesh_matches_a_direct_mesh() {
        let world = stone_world();
        let pos = SectionPos { x: 0, y: 0, z: 0 };
        let snap = snapshot_section(&world, pos).unwrap();
        let from_snap = Mesher::new().mesh_snapshot(&snap);
        let direct = Mesher::new().mesh_section(&world, pos);
        assert_eq!(from_snap, direct);
        assert!(!from_snap.is_empty());
    }

    fn noop_renderer() -> WorldRenderer {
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
        let queue = crate::queue_gate::GatedQueue::new(queue, Default::default());
        let uniforms = crate::frame_uniforms::FrameUniforms::new(&device);
        WorldRenderer::new(
            &device,
            &queue,
            &uniforms,
            &crate::checker_atlas(),
            wgpu::TextureFormat::Bgra8UnormSrgb,
            adapter.get_info().device_type,
            false,
        )
    }

    fn drain(queue: &mut MeshQueue, world: &World, renderer: &mut WorldRenderer) {
        let eye = Vec3::new(8.0, 8.0, 8.0);
        let deadline = Instant::now() + Duration::from_secs(20);
        while Instant::now() < deadline {
            queue.pump(world, renderer, eye, Duration::from_millis(20));
            if queue.is_empty() {
                return;
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        panic!("mesh queue did not drain");
    }

    #[test]
    fn changing_meshing_settings_remeshes_resident_sections() {
        let world = stone_world();
        let mut renderer = noop_renderer();
        let pos = SectionPos { x: 0, y: 0, z: 0 };
        let mut queue = MeshQueue::default();
        queue.push(&[pos]);
        drain(&mut queue, &world, &mut renderer);
        assert!(renderer.contains_section(pos));

        renderer.set_terrain_settings(TerrainSettings {
            smooth_lighting: 0,
            ..TerrainSettings::default()
        });
        queue.pump(
            &world,
            &mut renderer,
            Vec3::new(8.0, 8.0, 8.0),
            Duration::ZERO,
        );
        assert!(!queue.is_empty());
    }

    #[test]
    fn mipmap_only_change_does_not_remesh() {
        let world = stone_world();
        let mut renderer = noop_renderer();
        let pos = SectionPos { x: 0, y: 0, z: 0 };
        let mut queue = MeshQueue::default();
        queue.push(&[pos]);
        drain(&mut queue, &world, &mut renderer);

        renderer.set_terrain_settings(TerrainSettings {
            mipmap_levels: 0,
            ..TerrainSettings::default()
        });
        queue.pump(
            &world,
            &mut renderer,
            Vec3::new(8.0, 8.0, 8.0),
            Duration::ZERO,
        );
        assert!(queue.is_empty());
    }
}
