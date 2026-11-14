use bytemuck::{Pod, Zeroable};
use glam::{Mat3, Mat4, Vec3};
use mako_assets::{BlockAtlas, Image};
use mako_world::BlockState;
use mako_world::blocks::render_tables;

use crate::daylight::FogUniform;
use crate::queue_gate::GatedQueue;
use crate::world_renderer::MAX_TILES;

pub const MAX_PARTICLES: usize = 4096;
const INSTANCE_SIZE: u64 = std::mem::size_of::<ParticleInstance>() as u64;

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub struct ParticleInstance {
    pub position: [f32; 3],
    pub half_size: f32,
    pub uv: [f32; 4],
    pub color: [u8; 4],
    pub light: [u8; 4],
}

impl ParticleInstance {
    pub fn lit(sky: u8, block: u8) -> [u8; 4] {
        [sky.min(15) * 17, block.min(15) * 17, 0, 0]
    }

    pub const FULL_BRIGHT: [u8; 4] = [255, 255, 255, 0];
}

#[derive(Debug, Default)]
pub struct ParticleBatch {
    pub sheet: Vec<ParticleInstance>,
    pub blocks: Vec<ParticleInstance>,
}

impl ParticleBatch {
    pub fn clear(&mut self) {
        self.sheet.clear();
        self.blocks.clear();
    }

    pub fn len(&self) -> usize {
        self.sheet.len() + self.blocks.len()
    }

    pub fn is_empty(&self) -> bool {
        self.sheet.is_empty() && self.blocks.is_empty()
    }
}

pub struct BlockTiles {
    rects: Vec<[f32; 4]>,
}

impl BlockTiles {
    pub fn new(atlas: &BlockAtlas) -> Self {
        let tables = render_tables();
        let mut rects = vec![[0.0; 4]; tables.texture_names().len().min(MAX_TILES)];
        for (i, name) in tables.texture_names().iter().enumerate().take(rects.len()) {
            if let Some(r) = atlas.tiles.get(name) {
                rects[i] = [r.u0, r.v0, r.u1, r.v1];
            }
        }
        Self { rects }
    }

    pub fn rect(&self, state: BlockState) -> Option<[f32; 4]> {
        let tex = render_tables().state(state).tex;
        let id = usize::from(if tex[2] != 0 { tex[2] } else { tex[0] });
        self.rects.get(id).copied().filter(|r| r[2] > r[0])
    }

    pub fn named(&self, name: &str) -> Option<[f32; 4]> {
        let id = usize::from(render_tables().texture_id(name)?);
        self.rects.get(id).copied().filter(|r| r[2] > r[0])
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct FrameUniform {
    view_proj: [[f32; 4]; 4],
    right: [f32; 4],
    up: [f32; 4],
    light: [f32; 4],
    fog: FogUniform,
    extra: [f32; 4],
}

pub struct ParticleRenderer {
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    uniform: wgpu::Buffer,
    instances: wgpu::Buffer,
    sheet_group: Option<wgpu::BindGroup>,
    atlas_group: Option<wgpu::BindGroup>,
    counts: [u32; 2],
}

impl ParticleRenderer {
    pub fn new(
        device: &wgpu::Device,
        color_format: wgpu::TextureFormat,
        depth_format: wgpu::TextureFormat,
    ) -> Self {
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("particles"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("particles"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let shader = device.create_shader_module(wgpu::include_wgsl!("particles.wgsl"));
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("particles"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: INSTANCE_SIZE,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &wgpu::vertex_attr_array![
                        0 => Float32x3,
                        1 => Float32,
                        2 => Float32x4,
                        3 => Unorm8x4,
                        4 => Unorm8x4,
                    ],
                })],
            },
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleStrip,
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: depth_format,
                depth_write_enabled: Some(false),
                depth_compare: Some(wgpu::CompareFunction::LessEqual),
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
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("particles"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Nearest,
            min_filter: wgpu::FilterMode::Nearest,
            ..Default::default()
        });
        let uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("particle frame"),
            size: std::mem::size_of::<FrameUniform>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let instances = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("particle instances"),
            size: 2 * MAX_PARTICLES as u64 * INSTANCE_SIZE,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Self {
            pipeline,
            layout,
            sampler,
            uniform,
            instances,
            sheet_group: None,
            atlas_group: None,
            counts: [0; 2],
        }
    }

    fn group(&self, device: &wgpu::Device, view: &wgpu::TextureView) -> wgpu::BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("particles"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: self.uniform.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
            ],
        })
    }

    pub fn set_atlas(&mut self, device: &wgpu::Device, atlas_view: &wgpu::TextureView) {
        self.atlas_group = Some(self.group(device, atlas_view));
    }

    pub fn set_sheet(&mut self, device: &wgpu::Device, queue: &GatedQueue, image: &Image) -> bool {
        let expected = image.width as usize * image.height as usize * 4;
        if image.width == 0 || image.height == 0 || image.rgba.len() != expected {
            return false;
        }
        let extent = wgpu::Extent3d {
            width: image.width,
            height: image.height,
            depth_or_array_layers: 1,
        };
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("particle sheet"),
            size: extent,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        queue.write_texture(
            texture.as_image_copy(),
            &image.rgba,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(image.width * 4),
                rows_per_image: Some(image.height),
            },
            extent,
        );
        self.sheet_group = Some(self.group(device, &texture.create_view(&Default::default())));
        true
    }

    pub fn prepare(
        &mut self,
        queue: &GatedQueue,
        camera: &crate::Camera,
        view_proj: &Mat4,
        [light, extra]: [[f32; 4]; 2],
        fog: &FogUniform,
        batch: &ParticleBatch,
    ) {
        profiling::scope!("particles prepare");
        let sheet = &batch.sheet[..batch.sheet.len().min(MAX_PARTICLES)];
        let blocks = &batch.blocks[..batch.blocks.len().min(MAX_PARTICLES)];
        self.counts = [sheet.len() as u32, blocks.len() as u32];
        if sheet.is_empty() && blocks.is_empty() {
            return;
        }
        let rotation = Mat3::from_rotation_y(camera.yaw) * Mat3::from_rotation_x(camera.pitch);
        let right: Vec3 = rotation * Vec3::X;
        let up: Vec3 = rotation * Vec3::Y;
        let uniform = FrameUniform {
            view_proj: view_proj.to_cols_array_2d(),
            right: right.extend(0.0).to_array(),
            up: up.extend(0.0).to_array(),
            light,
            fog: *fog,
            extra,
        };
        queue.write_buffer(&self.uniform, 0, bytemuck::bytes_of(&uniform));
        if !sheet.is_empty() {
            queue.write_buffer(&self.instances, 0, bytemuck::cast_slice(sheet));
        }
        if !blocks.is_empty() {
            queue.write_buffer(
                &self.instances,
                MAX_PARTICLES as u64 * INSTANCE_SIZE,
                bytemuck::cast_slice(blocks),
            );
        }
    }

    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
        let ranges = [
            (&self.sheet_group, 0u64, self.counts[0]),
            (
                &self.atlas_group,
                MAX_PARTICLES as u64 * INSTANCE_SIZE,
                self.counts[1],
            ),
        ];
        let mut bound = false;
        for (group, offset, count) in ranges {
            let Some(group) = group else { continue };
            if count == 0 {
                continue;
            }
            if !bound {
                pass.set_pipeline(&self.pipeline);
                bound = true;
            }
            pass.set_bind_group(0, group, &[]);
            pass.set_vertex_buffer(
                0,
                self.instances
                    .slice(offset..offset + u64::from(count) * INSTANCE_SIZE),
            );
            pass.draw(0..4, 0..count);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn instance_is_forty_bytes() {
        assert_eq!(std::mem::size_of::<ParticleInstance>(), 40);
    }

    #[test]
    fn light_bytes_cover_the_full_range() {
        assert_eq!(ParticleInstance::lit(15, 0), [255, 0, 0, 0]);
        assert_eq!(ParticleInstance::lit(99, 3), [255, 51, 0, 0]);
    }
}
