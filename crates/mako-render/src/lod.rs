use std::sync::Arc;
use std::time::{Duration, Instant};

use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3};
use wgpu::util::DeviceExt;

use crate::daylight::FogUniform;
use crate::frustum::Frustum;
use crate::lod_cache::{LodCache, LodWorkers};
use crate::lod_layout::{LodConfig, plan, ring_center_tile};
use crate::lod_mesh::{LodVertex, SurfaceSource, TileMesh, VERTEX_SIZE, full_layout, skirt_drop};
use crate::queue_gate::GatedQueue;

const UPLOADS_PER_FRAME: usize = 24;
const MAX_DRAWN_TILES: usize = 4096;
const WORKER_THREADS: usize = 2;

#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
struct LodUniform {
    view_proj: [[f32; 4]; 4],
    light: [f32; 4],
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
struct TileData {
    origin: [f32; 4],
    params: [f32; 4],
}

struct GpuTile {
    vertices: wgpu::Buffer,
    indices: Option<(wgpu::Buffer, u32)>,
    bytes: u64,
    vertex_count: u64,
    min_y: f32,
    max_y: f32,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct LodStats {
    pub resident_tiles: usize,
    pub drawn_tiles: u32,
    pub drawn_triangles: u64,
    pub gpu_bytes: u64,
    pub vertices: u64,
    pub built_tiles: u64,
    pub build_time: Duration,
}

struct Visible {
    index: usize,
    distance: f32,
}

pub struct LodRenderer {
    pipeline: wgpu::RenderPipeline,
    uniform: wgpu::Buffer,
    fog: wgpu::Buffer,
    tile_data: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
    shared_indices: wgpu::Buffer,
    shared_count: u32,
    cache: LodCache<GpuTile>,
    workers: Option<LodWorkers>,
    source: Option<Arc<dyn SurfaceSource>>,
    config: Option<LodConfig>,
    anchor: Option<(i32, i32)>,
    visible: Vec<Visible>,
    scratch: Vec<TileData>,
    stats: LodStats,
}

impl LodRenderer {
    pub fn new(
        device: &wgpu::Device,
        color_format: wgpu::TextureFormat,
        depth_format: wgpu::TextureFormat,
    ) -> Self {
        let uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("lod uniform"),
            size: std::mem::size_of::<LodUniform>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let fog = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("lod fog"),
            contents: bytemuck::bytes_of(&FogUniform::disabled()),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        let tile_data = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("lod tiles"),
            size: (MAX_DRAWN_TILES * std::mem::size_of::<TileData>()) as u64,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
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
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: VERTEX_SIZE,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &wgpu::vertex_attr_array![0 => Uint8x4, 1 => Unorm8x4],
                })],
            },
            primitive: Default::default(),
            depth_stencil: Some(wgpu::DepthStencilState {
                format: depth_format,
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
                    format: color_format,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        let full = full_layout();
        let shared_indices = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("lod shared indices"),
            contents: bytemuck::cast_slice(&full.indices),
            usage: wgpu::BufferUsages::INDEX,
        });
        Self {
            pipeline,
            uniform,
            fog,
            tile_data,
            bind_group,
            shared_indices,
            shared_count: full.indices.len() as u32,
            cache: LodCache::default(),
            workers: None,
            source: None,
            config: None,
            anchor: None,
            visible: Vec::new(),
            scratch: Vec::new(),
            stats: LodStats::default(),
        }
    }

    pub fn set_source(&mut self, source: Option<Arc<dyn SurfaceSource>>) {
        self.source = source;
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
        self.anchor = None;
        self.stats = LodStats::default();
        if let (Some(source), Some(_)) = (&self.source, &self.config) {
            self.workers = Some(LodWorkers::spawn(source.clone(), WORKER_THREADS));
        }
    }

    pub fn active_chunks(&self) -> Option<u32> {
        match (&self.source, &self.config) {
            (Some(_), Some(config)) => Some(config.chunks),
            _ => None,
        }
    }

    pub fn stats(&self) -> LodStats {
        self.stats
    }

    pub fn set_fog(&self, queue: &GatedQueue, fog: &FogUniform) {
        queue.write_buffer(&self.fog, 0, bytemuck::bytes_of(fog));
    }

    fn upload(&self, device: &wgpu::Device, mesh: TileMesh) -> GpuTile {
        let vertices = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("lod tile"),
            contents: bytemuck::cast_slice::<LodVertex, u8>(&mesh.vertices),
            usage: wgpu::BufferUsages::VERTEX,
        });
        let mut bytes = mesh.vertices.len() as u64 * VERTEX_SIZE;
        let indices = mesh.indices.map(|indices| {
            bytes += indices.len() as u64 * 2;
            let buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("lod tile indices"),
                contents: bytemuck::cast_slice(&indices),
                usage: wgpu::BufferUsages::INDEX,
            });
            (buffer, indices.len() as u32)
        });
        GpuTile {
            vertices,
            indices,
            bytes,
            vertex_count: mesh.vertices.len() as u64,
            min_y: mesh.min_y,
            max_y: mesh.max_y,
        }
    }

    pub fn update(&mut self, device: &wgpu::Device, camera: Vec3) {
        let (Some(config), Some(workers)) = (self.config, &self.workers) else {
            return;
        };
        let cam_x = camera.x.floor() as i32;
        let cam_z = camera.z.floor() as i32;
        let anchor = ring_center_tile(0, cam_x, cam_z);
        if self.anchor != Some(anchor) {
            self.anchor = Some(anchor);
            let missing = self.cache.retarget(plan(&config, cam_x, cam_z));
            workers.replace_queue(missing);
        }
        let mut changed = false;
        for (key, mesh) in workers.take(UPLOADS_PER_FRAME) {
            if self.cache.wants(&key) {
                let tile = self.upload(device, mesh);
                changed |= self.cache.insert(key, tile);
            }
        }
        changed |= self.cache.commit();
        if changed {
            let (mut gpu_bytes, mut vertices) = (0, 0);
            for tile in self.cache.tiles() {
                gpu_bytes += tile.bytes;
                vertices += tile.vertex_count;
            }
            self.stats.resident_tiles = self.cache.resident();
            self.stats.gpu_bytes = gpu_bytes;
            self.stats.vertices = vertices;
        }
    }

    pub fn settle(&mut self, device: &wgpu::Device, camera: Vec3, timeout: Duration) -> bool {
        let started = Instant::now();
        loop {
            self.update(device, camera);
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
        self.visible.clear();
        self.scratch.clear();
        let frustum = Frustum::from_view_proj(cull);
        let cam = camera.as_dvec3();
        for (index, (key, tile)) in self.cache.drawn().iter().enumerate() {
            if self.visible.len() >= MAX_DRAWN_TILES {
                break;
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
            self.visible.push(Visible {
                index,
                distance: ((min + max) * 0.5).length_squared(),
            });
        }
        self.visible
            .sort_unstable_by(|a, b| a.distance.total_cmp(&b.distance));
        let mut triangles = 0u64;
        for visible in &self.visible {
            let (key, tile) = &self.cache.drawn()[visible.index];
            let (ox, oz) = key.origin();
            self.scratch.push(TileData {
                origin: [
                    (f64::from(ox) - cam.x) as f32,
                    -camera.y,
                    (f64::from(oz) - cam.z) as f32,
                    0.0,
                ],
                params: [key.cell() as f32, skirt_drop(key.ring), 0.0, 0.0],
            });
            let index_count = tile
                .indices
                .as_ref()
                .map_or(self.shared_count, |(_, count)| *count);
            triangles += u64::from(index_count / 3);
        }
        let uniform = LodUniform {
            view_proj: view_proj.to_cols_array_2d(),
            light,
        };
        queue.write_buffer(&self.uniform, 0, bytemuck::bytes_of(&uniform));
        if !self.scratch.is_empty() {
            queue.write_buffer(&self.tile_data, 0, bytemuck::cast_slice(&self.scratch));
        }
        let (built_tiles, build_time) = self
            .workers
            .as_ref()
            .map_or((0, Duration::ZERO), |w| (w.built(), w.build_time()));
        self.stats = LodStats {
            drawn_tiles: self.visible.len() as u32,
            drawn_triangles: triangles,
            built_tiles,
            build_time,
            ..self.stats
        };
    }

    pub fn has_tiles(&self) -> bool {
        !self.scratch.is_empty()
    }

    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
        if self.scratch.is_empty() {
            return;
        }
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.bind_group, &[]);
        for (slot, visible) in self.visible.iter().enumerate() {
            let (_, tile) = &self.cache.drawn()[visible.index];
            pass.set_vertex_buffer(0, tile.vertices.slice(..));
            let slot = slot as u32;
            match &tile.indices {
                Some((buffer, count)) => {
                    pass.set_index_buffer(buffer.slice(..), wgpu::IndexFormat::Uint16);
                    pass.draw_indexed(0..*count, 0, slot..slot + 1);
                }
                None => {
                    pass.set_index_buffer(self.shared_indices.slice(..), wgpu::IndexFormat::Uint16);
                    pass.draw_indexed(0..self.shared_count, 0, slot..slot + 1);
                }
            }
        }
    }
}
