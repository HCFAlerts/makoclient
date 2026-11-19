use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3};
use wgpu::util::DeviceExt;

use crate::arena::FreeList;
use crate::daylight::FogUniform;
use crate::frustum::Frustum;
use crate::lod_cache::{LodCache, LodWorkers};
use crate::lod_layout::Rect;
use crate::lod_layout::{LodConfig, RING_HALF_TILES, TileKey, plan, ring_center_tile, ring_count};
use crate::lod_mesh::{
    LodPalette, LodVertex, MAX_TILE_VERTICES, SurfaceSource, TileMesh, VERTEX_SIZE, full_layout,
    skirt_drop,
};
use crate::queue_gate::GatedQueue;

const UPLOADS_PER_FRAME: usize = 24;
const VIEW_MARGIN: f32 = 0.15;
const RERANK_TURN: f32 = 0.26;
const UNKNOWN_LOW: f32 = -64.0;
const UNKNOWN_HIGH: f32 = 320.0;
const WORKER_THREADS: usize = 2;
const PLANS_RESIDENT: u32 = 2;
const TILE_DATA_SIZE: u64 = std::mem::size_of::<TileData>() as u64;
const INDIRECT_SIZE: u64 = std::mem::size_of::<DrawIndexedIndirect>() as u64;

#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
struct LodUniform {
    view_proj: [[f32; 4]; 4],
    light: [f32; 4],
    camera_block: [i32; 4],
    camera_frac: [f32; 4],
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
struct TileData {
    origin: [i32; 2],
    cell: f32,
    skirt: f32,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Pod, Zeroable)]
struct DrawIndexedIndirect {
    index_count: u32,
    instance_count: u32,
    first_index: u32,
    base_vertex: i32,
    first_instance: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LodCapacity {
    pub slots: u32,
    pub vertex_bytes: u64,
    pub index_bytes: u64,
    pub tile_bytes: u64,
    pub cut_indices: u32,
}

impl LodCapacity {
    pub fn for_chunks(chunks: u32) -> Self {
        let distance = LodConfig {
            chunks,
            near_chunks: 0,
        }
        .distance();
        let per_ring = (2 * RING_HALF_TILES * 2 * RING_HALF_TILES) as u32;
        let slots = PLANS_RESIDENT * per_ring * u32::from(ring_count(distance));
        let full = full_layout().indices.len() as u32;
        let cut_indices = slots * (full / 2);
        Self {
            slots,
            vertex_bytes: u64::from(slots) * MAX_TILE_VERTICES as u64 * VERTEX_SIZE,
            index_bytes: u64::from(full + cut_indices) * 2,
            tile_bytes: u64::from(slots) * TILE_DATA_SIZE,
            cut_indices,
        }
    }

    pub fn total_bytes(&self) -> u64 {
        self.vertex_bytes + self.index_bytes + self.tile_bytes
    }
}

#[derive(Debug)]
struct Pools {
    slots: Vec<u32>,
    indices: FreeList,
}

#[derive(Debug)]
struct Allocation {
    pools: Arc<Mutex<Pools>>,
    slot: u32,
    indices: Option<(u32, u32)>,
}

impl Drop for Allocation {
    fn drop(&mut self) {
        if let Ok(mut pools) = self.pools.lock() {
            pools.slots.push(self.slot);
            if let Some((offset, len)) = self.indices {
                pools.indices.free(offset, len);
            }
        }
    }
}

struct GpuTile {
    alloc: Allocation,
    first_index: u32,
    index_count: u32,
    vertex_count: u64,
    min_y: f32,
    max_y: f32,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct LodStats {
    pub resident_tiles: usize,
    pub drawn_tiles: u32,
    pub drawn_triangles: u64,
    pub draw_calls: u32,
    pub gpu_bytes: u64,
    pub vertices: u64,
    pub built_tiles: u64,
    pub build_time: Duration,
    pub retargets: u64,
    pub coverage: f32,
    pub settled: bool,
}

struct LodGpu {
    pipeline: wgpu::RenderPipeline,
    uniform: wgpu::Buffer,
    fog: wgpu::Buffer,
    tile_data: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
    vertices: wgpu::Buffer,
    ids: wgpu::Buffer,
    indices: wgpu::Buffer,
    indirect: Option<wgpu::Buffer>,
    capacity: LodCapacity,
    pools: Arc<Mutex<Pools>>,
}

impl LodGpu {
    fn new(
        device: &wgpu::Device,
        queue: &GatedQueue,
        formats: (wgpu::TextureFormat, wgpu::TextureFormat),
        capacity: LodCapacity,
        multi_draw: bool,
        fog_uniform: &FogUniform,
    ) -> Self {
        let uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("lod uniform"),
            size: std::mem::size_of::<LodUniform>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let fog = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("lod fog"),
            contents: bytemuck::bytes_of(fog_uniform),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        let tile_data = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("lod tiles"),
            size: capacity.tile_bytes.max(TILE_DATA_SIZE),
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let vertices = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("lod vertices"),
            size: capacity.vertex_bytes.max(VERTEX_SIZE),
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let ids = crate::world_renderer::instance_ids(device, capacity.slots.max(1));
        let indices = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("lod indices"),
            size: capacity.index_bytes,
            usage: wgpu::BufferUsages::INDEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        queue.write_buffer(&indices, 0, bytemuck::cast_slice(&full_layout().indices));
        let indirect = multi_draw.then(|| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("lod draws"),
                size: u64::from(capacity.slots.max(1)) * INDIRECT_SIZE,
                usage: wgpu::BufferUsages::INDIRECT | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        });
        let entry = |binding, visibility, ty| wgpu::BindGroupLayoutEntry {
            binding,
            visibility,
            ty,
            count: None,
        };
        let buffer = |ty| wgpu::BindingType::Buffer {
            ty,
            has_dynamic_offset: false,
            min_binding_size: None,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("lod"),
            entries: &[
                entry(
                    0,
                    wgpu::ShaderStages::VERTEX_FRAGMENT,
                    buffer(wgpu::BufferBindingType::Uniform),
                ),
                entry(
                    1,
                    wgpu::ShaderStages::FRAGMENT,
                    buffer(wgpu::BufferBindingType::Uniform),
                ),
                entry(
                    2,
                    wgpu::ShaderStages::VERTEX,
                    buffer(wgpu::BufferBindingType::Storage { read_only: true }),
                ),
            ],
        });
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("lod"),
            layout: &layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: uniform.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: fog.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: tile_data.as_entire_binding(),
                },
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("lod"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let shader = device.create_shader_module(wgpu::include_wgsl!("lod.wgsl"));
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("lod"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                compilation_options: Default::default(),
                buffers: &[
                    Some(wgpu::VertexBufferLayout {
                        array_stride: VERTEX_SIZE,
                        step_mode: wgpu::VertexStepMode::Vertex,
                        attributes: &wgpu::vertex_attr_array![0 => Uint8x4, 1 => Unorm8x4],
                    }),
                    Some(crate::world_renderer::TILE_ID_LAYOUT),
                ],
            },
            primitive: Default::default(),
            depth_stencil: Some(wgpu::DepthStencilState {
                format: formats.1,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::Greater),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: formats.0,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        let pools = Pools {
            slots: (0..capacity.slots).rev().collect(),
            indices: FreeList::new(capacity.cut_indices),
        };
        Self {
            pipeline,
            uniform,
            fog,
            tile_data,
            bind_group,
            vertices,
            ids,
            indices,
            indirect,
            capacity,
            pools: Arc::new(Mutex::new(pools)),
        }
    }

    fn upload(&self, queue: &GatedQueue, key: &TileKey, mesh: TileMesh) -> Option<GpuTile> {
        if mesh.vertices.len() > MAX_TILE_VERTICES {
            return None;
        }
        let full = full_layout().indices.len() as u32;
        let cut = mesh.indices.as_deref().filter(|list| !list.is_empty());
        let (slot, indices) = {
            let mut pools = self.pools.lock().ok()?;
            let slot = pools.slots.pop()?;
            let indices = match cut {
                Some(list) => match pools.indices.alloc(list.len() as u32) {
                    Some(offset) => Some((offset, list.len() as u32)),
                    None => {
                        pools.slots.push(slot);
                        return None;
                    }
                },
                None => None,
            };
            (slot, indices)
        };
        let alloc = Allocation {
            pools: self.pools.clone(),
            slot,
            indices,
        };
        queue.write_buffer(
            &self.vertices,
            u64::from(slot) * MAX_TILE_VERTICES as u64 * VERTEX_SIZE,
            bytemuck::cast_slice::<LodVertex, u8>(&mesh.vertices),
        );
        let (first_index, index_count) = match (indices, cut) {
            (Some((offset, len)), Some(list)) => {
                queue.write_buffer(
                    &self.indices,
                    u64::from(full + offset) * 2,
                    bytemuck::cast_slice(list),
                );
                (full + offset, len)
            }
            _ if mesh.indices.is_some() => (0, 0),
            _ => (0, full),
        };
        let (ox, oz) = key.origin();
        let data = TileData {
            origin: [ox, oz],
            cell: key.cell() as f32,
            skirt: skirt_drop(key.ring),
        };
        queue.write_buffer(
            &self.tile_data,
            u64::from(slot) * TILE_DATA_SIZE,
            bytemuck::bytes_of(&data),
        );
        Some(GpuTile {
            alloc,
            first_index,
            index_count,
            vertex_count: mesh.vertices.len() as u64,
            min_y: mesh.min_y,
            max_y: mesh.max_y,
        })
    }
}

pub struct LodRenderer {
    formats: (wgpu::TextureFormat, wgpu::TextureFormat),
    multi_draw: bool,
    gpu: Option<LodGpu>,
    fog: FogUniform,
    cache: LodCache<GpuTile>,
    workers: Option<LodWorkers>,
    source: Option<Arc<dyn SurfaceSource>>,
    palette: Option<Arc<LodPalette>>,
    config: Option<LodConfig>,
    anchor: Option<(i32, i32)>,
    ranked_toward: Option<f32>,
    draws: Vec<DrawIndexedIndirect>,
    uploaded: Vec<DrawIndexedIndirect>,
    starved: bool,
    stats: LodStats,
}

impl LodRenderer {
    pub fn new(
        color_format: wgpu::TextureFormat,
        depth_format: wgpu::TextureFormat,
        multi_draw: bool,
    ) -> Self {
        Self {
            formats: (color_format, depth_format),
            multi_draw,
            gpu: None,
            fog: FogUniform::disabled(),
            cache: LodCache::default(),
            workers: None,
            source: None,
            palette: None,
            config: None,
            anchor: None,
            ranked_toward: None,
            draws: Vec::new(),
            uploaded: Vec::new(),
            starved: false,
            stats: LodStats::default(),
        }
    }

    pub fn set_source(&mut self, source: Option<Arc<dyn SurfaceSource>>) {
        self.source = source;
        self.restart();
    }

    pub fn set_palette(&mut self, palette: Option<Arc<LodPalette>>) {
        self.palette = palette;
        self.restart();
    }

    pub fn set_config(&mut self, config: Option<LodConfig>) {
        if self.config == config {
            return;
        }
        let same_distance = self
            .config
            .zip(config)
            .is_some_and(|(a, b)| a.chunks == b.chunks);
        self.config = config;
        if same_distance {
            self.anchor = None;
        } else {
            self.restart();
        }
    }

    fn restart(&mut self) {
        self.workers = None;
        self.cache.clear();
        self.gpu = None;
        self.anchor = None;
        self.ranked_toward = None;
        self.draws.clear();
        self.uploaded.clear();
        self.starved = false;
        self.stats = LodStats::default();
        if let (Some(source), Some(_)) = (&self.source, &self.config) {
            self.workers = Some(LodWorkers::spawn(
                source.clone(),
                self.palette.clone(),
                WORKER_THREADS,
            ));
        }
    }

    pub fn active_chunks(&self) -> Option<u32> {
        match (&self.source, &self.config) {
            (Some(_), Some(config)) => Some(config.chunks),
            _ => None,
        }
    }

    pub fn has_gpu_resources(&self) -> bool {
        self.gpu.is_some()
    }

    pub fn stats(&self) -> LodStats {
        self.stats
    }

    pub fn set_fog(&mut self, queue: &GatedQueue, fog: &FogUniform) {
        self.fog = *fog;
        if let Some(gpu) = &self.gpu {
            queue.write_buffer(&gpu.fog, 0, bytemuck::bytes_of(fog));
        }
    }

    pub fn update(
        &mut self,
        device: &wgpu::Device,
        queue: &GatedQueue,
        camera: Vec3,
        forward: Vec3,
        half_fov: f32,
    ) {
        let (Some(config), Some(workers)) = (self.config, &self.workers) else {
            return;
        };
        let toward = forward.z.atan2(forward.x);
        let gpu = self.gpu.get_or_insert_with(|| {
            LodGpu::new(
                device,
                queue,
                self.formats,
                LodCapacity::for_chunks(config.chunks),
                self.multi_draw,
                &self.fog,
            )
        });
        let cam_x = camera.x.floor() as i32;
        let cam_z = camera.z.floor() as i32;
        let anchor = ring_center_tile(0, cam_x, cam_z);
        let turned = self
            .ranked_toward
            .is_some_and(|last| angle_between(last, toward) > RERANK_TURN);
        if self.anchor != Some(anchor) {
            self.anchor = Some(anchor);
            self.stats.retargets += 1;
            let mut missing = self.cache.retarget(plan(&config, cam_x, cam_z));
            rank_visible_first(&mut missing, camera, toward, half_fov);
            self.ranked_toward = Some(toward);
            workers.replace_queue(missing);
        } else if turned && !self.cache.is_complete() {
            let mut missing: Vec<TileKey> = self
                .cache
                .target()
                .iter()
                .filter(|key| self.cache.is_ready(key).is_none())
                .copied()
                .collect();
            rank_visible_first(&mut missing, camera, toward, half_fov);
            self.ranked_toward = Some(toward);
            workers.replace_queue(missing);
        }
        let mut changed = false;
        for (key, mesh) in workers.take(UPLOADS_PER_FRAME) {
            if !self.cache.wants(&key) {
                continue;
            }
            match gpu.upload(queue, &key, mesh) {
                Some(tile) => changed |= self.cache.insert(key, tile),
                None => {
                    if !self.starved {
                        log::warn!("far terrain buffers are full; tile {key:?} waits");
                        self.starved = true;
                    }
                    self.anchor = None;
                }
            }
        }
        changed |= self.cache.commit();
        if changed {
            self.stats.resident_tiles = self.cache.resident();
            self.stats.gpu_bytes = gpu.capacity.total_bytes();
            self.stats.vertices = self.cache.tiles().map(|tile| tile.vertex_count).sum();
        }
    }

    pub fn settle(
        &mut self,
        device: &wgpu::Device,
        queue: &GatedQueue,
        camera: Vec3,
        timeout: Duration,
    ) -> bool {
        let started = Instant::now();
        loop {
            self.update(device, queue, camera, Vec3::NEG_Z, std::f32::consts::PI);
            if self.cache.is_complete() && self.anchor.is_some() {
                return true;
            }
            if started.elapsed() > timeout {
                return false;
            }
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    pub fn prepare(
        &mut self,
        queue: &GatedQueue,
        camera: Vec3,
        view_proj: &Mat4,
        cull: &Mat4,
        light: [f32; 4],
    ) {
        self.draws.clear();
        let Some(gpu) = &self.gpu else {
            return;
        };
        let frustum = Frustum::from_view_proj(cull);
        let cam = camera.as_dvec3();
        let mut triangles = 0u64;
        for (key, tile) in self.cache.drawn() {
            if tile.index_count == 0 {
                continue;
            }
            let (ox, oz) = key.origin();
            let rel_x = (f64::from(ox) - cam.x) as f32;
            let rel_z = (f64::from(oz) - cam.z) as f32;
            let size = key.size() as f32;
            let min = Vec3::new(rel_x, tile.min_y - camera.y, rel_z);
            let max = Vec3::new(rel_x + size, tile.max_y - camera.y, rel_z + size);
            if !frustum.intersects_aabb(min, max) {
                continue;
            }
            let slot = tile.alloc.slot;
            self.draws.push(DrawIndexedIndirect {
                index_count: tile.index_count,
                instance_count: 1,
                first_index: tile.first_index,
                base_vertex: (slot as usize * MAX_TILE_VERTICES) as i32,
                first_instance: slot,
            });
            triangles += u64::from(tile.index_count / 3);
        }
        let (block_x, block_z) = (camera.x.floor(), camera.z.floor());
        let uniform = LodUniform {
            view_proj: view_proj.to_cols_array_2d(),
            light,
            camera_block: [block_x as i32, 0, block_z as i32, 0],
            camera_frac: [camera.x - block_x, camera.y, camera.z - block_z, 0.0],
        };
        queue.write_buffer(&gpu.uniform, 0, bytemuck::bytes_of(&uniform));
        if let Some(indirect) = &gpu.indirect
            && !self.draws.is_empty()
            && self.draws != self.uploaded
        {
            queue.write_buffer(indirect, 0, bytemuck::cast_slice(&self.draws));
            self.uploaded.clear();
            self.uploaded.extend_from_slice(&self.draws);
        }
        let (built_tiles, build_time) = self
            .workers
            .as_ref()
            .map_or((0, Duration::ZERO), |w| (w.built(), w.build_time()));
        self.stats = LodStats {
            drawn_tiles: self.draws.len() as u32,
            drawn_triangles: triangles,
            draw_calls: match (&gpu.indirect, self.draws.len()) {
                (_, 0) => 0,
                (Some(_), _) => 1,
                (None, count) => count as u32,
            },
            built_tiles,
            build_time,
            coverage: self.coverage(&frustum, camera),
            settled: self.cache.is_complete() && self.anchor.is_some(),
            ..self.stats
        };
    }

    fn coverage(&self, frustum: &Frustum, camera: Vec3) -> f32 {
        if self.cache.is_complete() {
            return 1.0;
        }
        let cam = camera.as_dvec3();
        let (mut covered, mut total) = (0.0f64, 0.0f64);
        for key in self.cache.target() {
            let (ox, oz) = key.origin();
            let size = f64::from(key.size());
            let rel_x = f64::from(ox) - cam.x;
            let rel_z = f64::from(oz) - cam.z;
            let ready = self.cache.is_ready(key);
            let (low, high) = ready.map_or((UNKNOWN_LOW, UNKNOWN_HIGH), |t| (t.min_y, t.max_y));
            let min = Vec3::new(rel_x as f32, low - camera.y, rel_z as f32);
            let max = Vec3::new(
                (rel_x + size) as f32,
                high - camera.y,
                (rel_z + size) as f32,
            );
            if !frustum.intersects_aabb(min, max) {
                continue;
            }
            let distance = (rel_x + size / 2.0).hypot(rel_z + size / 2.0).max(size);
            let weight = (size / distance).powi(2);
            total += weight;
            if ready.is_some() {
                covered += weight;
            }
        }
        if total > 0.0 {
            (covered / total) as f32
        } else {
            1.0
        }
    }

    pub fn has_tiles(&self) -> bool {
        !self.draws.is_empty()
    }

    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
        let Some(gpu) = &self.gpu else {
            return;
        };
        if self.draws.is_empty() {
            return;
        }
        pass.set_pipeline(&gpu.pipeline);
        pass.set_bind_group(0, &gpu.bind_group, &[]);
        pass.set_vertex_buffer(0, gpu.vertices.slice(..));
        pass.set_vertex_buffer(1, gpu.ids.slice(..));
        pass.set_index_buffer(gpu.indices.slice(..), wgpu::IndexFormat::Uint16);
        match &gpu.indirect {
            Some(indirect) => {
                pass.multi_draw_indexed_indirect(indirect, 0, self.draws.len() as u32)
            }
            None => {
                for draw in &self.draws {
                    pass.draw_indexed(
                        draw.first_index..draw.first_index + draw.index_count,
                        draw.base_vertex,
                        draw.first_instance..draw.first_instance + 1,
                    );
                }
            }
        }
    }
}

fn wrap(angle: f32) -> f32 {
    use std::f32::consts::{PI, TAU};
    (angle + PI).rem_euclid(TAU) - PI
}

fn angle_between(a: f32, b: f32) -> f32 {
    wrap(a - b).abs()
}

fn in_view(rect: &Rect, camera: Vec3, toward: f32, half_fov: f32) -> bool {
    let (cx, cz) = (f64::from(camera.x), f64::from(camera.z));
    let inside = |low: i32, high: i32, at: f64| f64::from(low) <= at && at <= f64::from(high);
    if inside(rect.min_x, rect.max_x, cx) && inside(rect.min_z, rect.max_z, cz) {
        return true;
    }
    let angle = |x: i32, z: i32| ((f64::from(z) - cz).atan2(f64::from(x) - cx)) as f32;
    let centre = angle(
        rect.min_x / 2 + rect.max_x / 2,
        rect.min_z / 2 + rect.max_z / 2,
    );
    let (mut low, mut high) = (0.0f32, 0.0f32);
    for (x, z) in [
        (rect.min_x, rect.min_z),
        (rect.max_x, rect.min_z),
        (rect.min_x, rect.max_z),
        (rect.max_x, rect.max_z),
    ] {
        let offset = wrap(angle(x, z) - centre);
        low = low.min(offset);
        high = high.max(offset);
    }
    let reach = half_fov + VIEW_MARGIN;
    let look = wrap(toward - centre);
    look >= low - reach && look <= high + reach
}

fn rank_visible_first(keys: &mut [TileKey], camera: Vec3, toward: f32, half_fov: f32) {
    keys.sort_by_cached_key(|key| !in_view(&key.rect(), camera, toward, half_fov));
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;
    use crate::lod_layout::{lod_cull_projection, lod_projection};
    use crate::lod_mesh::SurfaceSample;

    struct Hills;

    impl SurfaceSource for Hills {
        fn sample(&self, x: i32, z: i32) -> SurfaceSample {
            SurfaceSample {
                height: 60 + (x / 16 + z / 16).rem_euclid(9),
                block: 2,
                data: 0,
                biome: 1,
                water_level: None,
                canopy: None,
            }
        }
    }

    fn device() -> (wgpu::Device, GatedQueue) {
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
        (device, GatedQueue::new(queue, Default::default()))
    }

    fn renderer(multi_draw: bool) -> LodRenderer {
        LodRenderer::new(
            wgpu::TextureFormat::Bgra8UnormSrgb,
            wgpu::TextureFormat::Depth32Float,
            multi_draw,
        )
    }

    fn config(chunks: u32) -> Option<LodConfig> {
        Some(LodConfig {
            chunks,
            near_chunks: 3,
        })
    }

    fn look(lod: &mut LodRenderer, queue: &GatedQueue, camera: Vec3, reach: f32) {
        let aspect = 16.0 / 9.0;
        let fov = 70f32.to_radians();
        let view = Mat4::look_to_rh(Vec3::ZERO, Vec3::new(0.0, -0.2, -1.0), Vec3::Y);
        lod.prepare(
            queue,
            camera,
            &(lod_projection(fov, aspect) * view),
            &(lod_cull_projection(fov, aspect, reach) * view),
            [1.0, 0.0, 0.0, 0.0],
        );
    }

    #[test]
    fn far_terrain_off_creates_no_gpu_resources() {
        let (device, queue) = device();
        let mut lod = renderer(true);
        lod.set_source(Some(Arc::new(Hills)));
        lod.update(&device, &queue, Vec3::ZERO, Vec3::NEG_Z, 1.0);
        look(&mut lod, &queue, Vec3::ZERO, 1000.0);
        lod.set_fog(&queue, &FogUniform::disabled());
        assert!(!lod.has_gpu_resources());
        assert!(!lod.has_tiles());
        assert_eq!(lod.stats(), LodStats::default());
        lod.set_config(config(64));
        lod.update(&device, &queue, Vec3::ZERO, Vec3::NEG_Z, 1.0);
        assert!(lod.has_gpu_resources());
        lod.set_config(None);
        assert!(!lod.has_gpu_resources());
        lod.set_config(config(64));
        lod.set_source(None);
        assert!(!lod.has_gpu_resources());
    }

    #[test]
    fn rings_are_planned_again_only_when_the_camera_crosses_a_ring_zero_cell() {
        let (device, queue) = device();
        let mut lod = renderer(true);
        lod.set_source(Some(Arc::new(Hills)));
        lod.set_config(config(256));
        lod.update(
            &device,
            &queue,
            Vec3::new(100.5, 70.0, 100.5),
            Vec3::NEG_Z,
            1.0,
        );
        assert_eq!(lod.stats().retargets, 1);
        for step in 0..50 {
            let t = step as f32 / 50.0;
            lod.update(
                &device,
                &queue,
                Vec3::new(96.0 + 23.9 * t, 70.0 + 100.0 * t, 119.9 - 23.0 * t),
                Vec3::NEG_Z,
                1.0,
            );
        }
        assert_eq!(lod.stats().retargets, 1);
        lod.update(
            &device,
            &queue,
            Vec3::new(120.0, 70.0, 100.0),
            Vec3::NEG_Z,
            1.0,
        );
        assert_eq!(lod.stats().retargets, 2);
    }

    #[test]
    fn one_draw_covers_every_visible_tile_at_any_distance() {
        let (device, queue) = device();
        for chunks in [64, 1024] {
            let camera = Vec3::new(8.5, 90.0, -3.5);
            let mut lod = renderer(true);
            lod.set_source(Some(Arc::new(Hills)));
            lod.set_config(config(chunks));
            assert!(lod.settle(&device, &queue, camera, Duration::from_secs(300)));
            look(&mut lod, &queue, camera, chunks as f32 * 16.0 * 1.5);
            let stats = lod.stats();
            assert!(stats.drawn_tiles > 4, "{stats:?}");
            assert!(stats.drawn_tiles < stats.resident_tiles as u32, "{stats:?}");
            assert_eq!(stats.draw_calls, 1);
            assert!(lod.has_tiles());
            let slots: HashSet<u32> = lod.draws.iter().map(|d| d.first_instance).collect();
            assert_eq!(slots.len(), lod.draws.len());
            let capacity = LodCapacity::for_chunks(chunks);
            assert!(slots.iter().all(|slot| *slot < capacity.slots));
            assert_eq!(stats.gpu_bytes, capacity.total_bytes());
        }
    }

    #[test]
    fn tiles_in_the_view_cone_are_queued_first() {
        use std::f32::consts::PI;
        let rect = |x, z| Rect {
            min_x: x,
            min_z: z,
            max_x: x + 24,
            max_z: z + 24,
        };
        assert!(in_view(&rect(100, -12), Vec3::ZERO, 0.0, 0.6));
        assert!(!in_view(&rect(-200, -12), Vec3::ZERO, 0.0, 0.6));
        assert!(in_view(&rect(-12, -12), Vec3::ZERO, 0.0, 0.6));
        assert!(!in_view(&rect(0, 500), Vec3::ZERO, 0.0, 0.6));
        assert!(in_view(&rect(-300, -13), Vec3::ZERO, PI, 0.6));
        assert!(in_view(&rect(-300, -13), Vec3::ZERO, -PI + 0.01, 0.6));
        let cfg = config(1024).unwrap();
        let mut keys = plan(&cfg, 0, 0);
        rank_visible_first(&mut keys, Vec3::ZERO, PI / 2.0, 0.8);
        let seen: Vec<bool> = keys
            .iter()
            .map(|key| in_view(&key.rect(), Vec3::ZERO, PI / 2.0, 0.8))
            .collect();
        let first_hidden = seen.iter().position(|v| !v).unwrap();
        assert!(first_hidden > 0);
        assert!(seen[first_hidden..].iter().all(|v| !v));
        assert!(
            keys[..first_hidden]
                .windows(2)
                .all(|w| w[0].ring <= w[1].ring)
        );
    }

    #[test]
    fn coverage_grows_to_one_when_the_far_terrain_settles() {
        let (device, queue) = device();
        let camera = Vec3::new(0.5, 80.0, 0.5);
        let mut lod = renderer(true);
        lod.set_source(Some(Arc::new(Hills)));
        lod.set_config(config(256));
        lod.update(&device, &queue, camera, Vec3::NEG_Z, 1.0);
        look(&mut lod, &queue, camera, 256.0 * 16.0 * 1.5);
        assert!(lod.stats().coverage < 1.0);
        assert!(!lod.stats().settled);
        assert!(lod.settle(&device, &queue, camera, Duration::from_secs(300)));
        look(&mut lod, &queue, camera, 256.0 * 16.0 * 1.5);
        assert_eq!(lod.stats().coverage, 1.0);
        assert!(lod.stats().settled);
    }

    #[test]
    fn without_multi_draw_each_tile_is_one_draw_without_rebinding() {
        let (device, queue) = device();
        let camera = Vec3::new(0.5, 80.0, 0.5);
        let mut lod = renderer(false);
        lod.set_source(Some(Arc::new(Hills)));
        lod.set_config(config(128));
        assert!(lod.settle(&device, &queue, camera, Duration::from_secs(300)));
        look(&mut lod, &queue, camera, 128.0 * 16.0 * 1.5);
        let stats = lod.stats();
        assert!(stats.drawn_tiles > 0);
        assert_eq!(stats.draw_calls, stats.drawn_tiles);
    }

    #[test]
    fn the_1024_chunk_buffers_stay_small() {
        let capacity = LodCapacity::for_chunks(1024);
        assert_eq!(capacity.slots, 720);
        assert_eq!(
            capacity.vertex_bytes,
            720 * MAX_TILE_VERTICES as u64 * VERTEX_SIZE
        );
        assert!(capacity.total_bytes() < 12 << 20, "{capacity:?}");
        assert!(LodCapacity::for_chunks(10_000).total_bytes() < 16 << 20);
        assert_eq!(VERTEX_SIZE, 8);
    }
}
