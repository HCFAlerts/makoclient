use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3};
use mako_assets::Image;

use crate::daylight::{Dimension, Environment, FOG_START_FRACTION, brightness};

pub const CLOUD_CELL: f32 = 12.0;
pub const CLOUD_HEIGHT: f32 = 128.0;
pub const CLOUD_THICKNESS: f32 = 4.0;
pub const CLOUD_ALPHA: f32 = 0.8;
const CLOUD_SPEED: f64 = 0.03;
const MIN_CLOUD_CHUNKS: u32 = 4;
const MAX_CLOUD_RADIUS: i32 = 48;
const MAX_CLOUD_TEXTURE: u32 = 4096;
const TOP_SHADE: f32 = 1.0;
const SIDE_SHADE_Z: f32 = 0.9;
const SIDE_SHADE_X: f32 = 0.8;
const BOTTOM_SHADE: f32 = 0.7;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CloudMode {
    Off,
    Fast,
    #[default]
    Fancy,
}

impl CloudMode {
    pub fn from_u8(mode: u8) -> Self {
        match mode {
            1 => Self::Fast,
            2 => Self::Fancy,
            _ => Self::Off,
        }
    }
}

// Clouds drift west (-X), so the field origin slides toward negative X over time.
pub fn cloud_scroll(time: f64) -> f32 {
    (time * CLOUD_SPEED) as f32
}

pub fn cloud_tint(angle: f32) -> [f32; 3] {
    let f = brightness(angle);
    [f * 0.94 + 0.06, f * 0.94 + 0.06, f * 0.91 + 0.09]
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
struct CloudVertex {
    pos: [f32; 3],
    uv: [f32; 2],
    color: [f32; 4],
}

const VERTEX_SIZE: u64 = std::mem::size_of::<CloudVertex>() as u64;

#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
struct CloudUniform {
    view_proj: [[f32; 4]; 4],
    tint: [f32; 4],
    scroll: [f32; 4],
    fog: [f32; 4],
    eye: [f32; 4],
}

fn quad(points: [[f32; 3]; 4], uvs: [[f32; 2]; 4], shade: f32) -> [CloudVertex; 6] {
    let color = [shade, shade, shade, CLOUD_ALPHA];
    let v = |i: usize| CloudVertex {
        pos: points[i],
        uv: uvs[i],
        color,
    };
    [v(0), v(1), v(2), v(0), v(2), v(3)]
}

fn cloudy(image: &Image, x: i32, z: i32) -> bool {
    let w = image.width as i32;
    let h = image.height as i32;
    let i = ((z.rem_euclid(h) * w + x.rem_euclid(w)) * 4 + 3) as usize;
    image.rgba.get(i).is_some_and(|&a| a > 0)
}

pub fn valid_cloud_image(image: &Image) -> bool {
    image.width > 0
        && image.height > 0
        && image.width <= MAX_CLOUD_TEXTURE
        && image.height <= MAX_CLOUD_TEXTURE
        && (image.width as usize)
            .checked_mul(image.height as usize)
            .and_then(|n| n.checked_mul(4))
            == Some(image.rgba.len())
}

fn cloud_vertices(
    image: &Image,
    mode: CloudMode,
    center: (i32, i32),
    radius: i32,
) -> Vec<CloudVertex> {
    let span_x = image.width as f32 * CLOUD_CELL;
    let span_z = image.height as f32 * CLOUD_CELL;
    let uv = |x: f32, z: f32| [x / span_x, z / span_z];
    let top_y = if mode == CloudMode::Fancy {
        CLOUD_HEIGHT + CLOUD_THICKNESS
    } else {
        CLOUD_HEIGHT
    };
    let mut out = Vec::new();
    for cz in (center.1 - radius)..=(center.1 + radius) {
        for cx in (center.0 - radius)..=(center.0 + radius) {
            if !cloudy(image, cx, cz) {
                continue;
            }
            let x0 = cx as f32 * CLOUD_CELL;
            let z0 = cz as f32 * CLOUD_CELL;
            let x1 = x0 + CLOUD_CELL;
            let z1 = z0 + CLOUD_CELL;
            let face = |y: f32, shade: f32| {
                quad(
                    [[x0, y, z0], [x1, y, z0], [x1, y, z1], [x0, y, z1]],
                    [uv(x0, z0), uv(x1, z0), uv(x1, z1), uv(x0, z1)],
                    shade,
                )
            };
            out.extend_from_slice(&face(top_y, TOP_SHADE));
            if mode != CloudMode::Fancy {
                continue;
            }
            out.extend_from_slice(&face(CLOUD_HEIGHT, BOTTOM_SHADE));
            let mid = uv(x0 + CLOUD_CELL * 0.5, z0 + CLOUD_CELL * 0.5);
            let side = |points: [[f32; 3]; 4], shade: f32| quad(points, [mid; 4], shade);
            let y0 = CLOUD_HEIGHT;
            let y1 = top_y;
            if !cloudy(image, cx + 1, cz) {
                out.extend_from_slice(&side(
                    [[x1, y0, z0], [x1, y1, z0], [x1, y1, z1], [x1, y0, z1]],
                    SIDE_SHADE_X,
                ));
            }
            if !cloudy(image, cx - 1, cz) {
                out.extend_from_slice(&side(
                    [[x0, y0, z1], [x0, y1, z1], [x0, y1, z0], [x0, y0, z0]],
                    SIDE_SHADE_X,
                ));
            }
            if !cloudy(image, cx, cz + 1) {
                out.extend_from_slice(&side(
                    [[x1, y0, z1], [x1, y1, z1], [x0, y1, z1], [x0, y0, z1]],
                    SIDE_SHADE_Z,
                ));
            }
            if !cloudy(image, cx, cz - 1) {
                out.extend_from_slice(&side(
                    [[x0, y0, z0], [x0, y1, z0], [x1, y1, z0], [x1, y0, z0]],
                    SIDE_SHADE_Z,
                ));
            }
        }
    }
    out
}

fn cloud_radius(chunks: Option<u32>) -> i32 {
    let far = chunks.unwrap_or(32).max(1) as f32 * 16.0;
    ((far / CLOUD_CELL).ceil() as i32 + 1).min(MAX_CLOUD_RADIUS)
}

pub struct CloudRenderer {
    device: wgpu::Device,
    queue: wgpu::Queue,
    layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    uniform: wgpu::Buffer,
    pipeline: wgpu::RenderPipeline,
    bind_group: Option<wgpu::BindGroup>,
    vertex_buffer: wgpu::Buffer,
    vertex_capacity: usize,
    vertex_count: u32,
    image: Option<Image>,
    mode: CloudMode,
    center: Option<(i32, i32)>,
    radius: i32,
    active: bool,
}

impl CloudRenderer {
    pub fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        color_format: wgpu::TextureFormat,
        depth_format: wgpu::TextureFormat,
    ) -> Self {
        let uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("cloud uniform"),
            size: std::mem::size_of::<CloudUniform>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("clouds"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("clouds"),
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
            label: Some("clouds"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let shader = device.create_shader_module(wgpu::include_wgsl!("clouds.wgsl"));
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("clouds"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: VERTEX_SIZE,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &wgpu::vertex_attr_array![
                        0 => Float32x3, 1 => Float32x2, 2 => Float32x4
                    ],
                })],
            },
            primitive: Default::default(),
            depth_stencil: Some(wgpu::DepthStencilState {
                format: depth_format,
                depth_write_enabled: Some(true),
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
        let vertex_capacity = 4096;
        Self {
            device: device.clone(),
            queue: queue.clone(),
            layout,
            sampler,
            uniform,
            pipeline,
            bind_group: None,
            vertex_buffer: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("cloud vertices"),
                size: vertex_capacity as u64 * VERTEX_SIZE,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            vertex_capacity,
            vertex_count: 0,
            image: None,
            mode: CloudMode::default(),
            center: None,
            radius: 0,
            active: false,
        }
    }

    pub fn set_mode(&mut self, mode: CloudMode) {
        if self.mode != mode {
            self.mode = mode;
            self.center = None;
        }
    }

    pub fn set_texture(&mut self, image: &Image) -> bool {
        if !valid_cloud_image(image) {
            return false;
        }
        let extent = wgpu::Extent3d {
            width: image.width,
            height: image.height,
            depth_or_array_layers: 1,
        };
        let texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("clouds"),
            size: extent,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        self.queue.write_texture(
            texture.as_image_copy(),
            &image.rgba,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(image.width * 4),
                rows_per_image: Some(image.height),
            },
            extent,
        );
        let view = texture.create_view(&Default::default());
        self.bind_group = Some(self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("clouds"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: self.uniform.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
            ],
        }));
        self.image = Some(image.clone());
        self.center = None;
        true
    }

    pub fn prepare(
        &mut self,
        view_proj: &Mat4,
        env: &Environment,
        eye: Vec3,
        time: f64,
        chunks: Option<u32>,
    ) {
        let chunks = chunks.unwrap_or(32);
        self.active = self.mode != CloudMode::Off
            && self.image.is_some()
            && env.dimension == Dimension::Overworld
            && chunks >= MIN_CLOUD_CHUNKS;
        if !self.active {
            self.vertex_count = 0;
            return;
        }
        let scroll = cloud_scroll(time);
        let radius = cloud_radius(Some(chunks));
        let center = (
            ((eye.x + scroll) / CLOUD_CELL).floor() as i32,
            (eye.z / CLOUD_CELL).floor() as i32,
        );
        if self.center != Some(center) || self.radius != radius {
            let Some(image) = self.image.clone() else {
                self.vertex_count = 0;
                return;
            };
            let vertices = cloud_vertices(&image, self.mode, center, radius);
            if vertices.len() > self.vertex_capacity {
                self.vertex_capacity = vertices.len().next_power_of_two();
                self.vertex_buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("cloud vertices"),
                    size: self.vertex_capacity as u64 * VERTEX_SIZE,
                    usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                });
            }
            self.queue
                .write_buffer(&self.vertex_buffer, 0, bytemuck::cast_slice(&vertices));
            self.vertex_count = vertices.len() as u32;
            self.center = Some(center);
            self.radius = radius;
        }
        let tint = cloud_tint(env.angle);
        let far = env.far;
        let uniform = CloudUniform {
            view_proj: view_proj.to_cols_array_2d(),
            tint: [tint[0], tint[1], tint[2], CLOUD_ALPHA],
            scroll: [-scroll, 0.0, 0.0, 0.0],
            fog: [env.fog[0], env.fog[1], env.fog[2], far * FOG_START_FRACTION],
            eye: [eye.x, eye.y, eye.z, far],
        };
        self.queue
            .write_buffer(&self.uniform, 0, bytemuck::bytes_of(&uniform));
    }

    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
        let Some(group) = &self.bind_group else {
            return;
        };
        if !self.active || self.vertex_count == 0 {
            return;
        }
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, group, &[]);
        pass.set_vertex_buffer(0, self.vertex_buffer.slice(..));
        pass.draw(0..self.vertex_count, 0..1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn image(cells: &[[u8; 2]]) -> Image {
        let mut rgba = vec![0; 2 * 2 * 4];
        for (z, row) in cells.iter().enumerate() {
            for (x, &a) in row.iter().enumerate() {
                let i = (z * 2 + x) * 4;
                rgba[i..i + 4].copy_from_slice(&[255, 255, 255, a]);
            }
        }
        Image {
            width: 2,
            height: 2,
            rgba,
        }
    }

    #[test]
    fn mode_maps_the_option_values() {
        assert_eq!(CloudMode::from_u8(0), CloudMode::Off);
        assert_eq!(CloudMode::from_u8(1), CloudMode::Fast);
        assert_eq!(CloudMode::from_u8(2), CloudMode::Fancy);
        assert_eq!(CloudMode::from_u8(9), CloudMode::Off);
    }

    #[test]
    fn scroll_moves_west_at_three_hundredths_per_tick() {
        assert_eq!(cloud_scroll(0.0), 0.0);
        assert!((cloud_scroll(100.0) - 3.0).abs() < 1e-6);
        assert!(cloud_scroll(200.0) > cloud_scroll(100.0));
    }

    #[test]
    fn tint_is_white_at_noon_and_dark_at_night() {
        let noon = cloud_tint(crate::daylight::celestial_angle(6000.0));
        assert!((noon[0] - 1.0).abs() < 1e-6 && (noon[2] - 1.0).abs() < 1e-6);
        let night = cloud_tint(crate::daylight::celestial_angle(18000.0));
        assert!((night[0] - 0.06).abs() < 1e-6 && (night[2] - 0.09).abs() < 1e-6);
    }

    #[test]
    fn fast_is_one_quad_per_cloudy_cell() {
        let img = image(&[[255, 0], [0, 255]]);
        let v = cloud_vertices(&img, CloudMode::Fast, (0, 0), 0);
        assert_eq!(v.len(), 6);
        assert!(v.iter().all(|v| v.pos[1] == CLOUD_HEIGHT));
        assert!(cloud_vertices(&img, CloudMode::Fast, (0, 0), 1).len() > v.len());
    }

    #[test]
    fn fancy_adds_bottom_and_sides_only_where_open() {
        let lone = image(&[[255, 0], [0, 0]]);
        assert_eq!(cloud_vertices(&lone, CloudMode::Fast, (0, 0), 0).len(), 6);
        assert_eq!(
            cloud_vertices(&lone, CloudMode::Fancy, (0, 0), 0).len(),
            6 * 6
        );
        let solid = image(&[[255, 255], [255, 255]]);
        let v = cloud_vertices(&solid, CloudMode::Fancy, (0, 0), 0);
        assert_eq!(v.len(), 2 * 6);
    }

    #[test]
    fn shades_match_the_vanilla_faces() {
        let img = image(&[[255, 0], [0, 0]]);
        let v = cloud_vertices(&img, CloudMode::Fancy, (0, 0), 0);
        let shades: Vec<f32> = v.iter().map(|v| v.color[0]).collect();
        assert!(shades.contains(&TOP_SHADE));
        assert!(shades.contains(&BOTTOM_SHADE));
        assert!(shades.contains(&SIDE_SHADE_X));
        assert!(shades.contains(&SIDE_SHADE_Z));
        assert!(v.iter().all(|v| v.color[3] == CLOUD_ALPHA));
    }

    #[test]
    fn cells_wrap_around_the_texture() {
        let img = image(&[[255, 0], [0, 0]]);
        assert!(cloudy(&img, 0, 0));
        assert!(cloudy(&img, 2, 0));
        assert!(cloudy(&img, -2, 0));
        assert!(!cloudy(&img, 1, 0));
        assert!(!cloudy(&img, -1, 0));
    }

    #[test]
    fn radius_follows_render_distance_and_is_capped() {
        assert_eq!(cloud_radius(Some(4)), 7);
        assert!(cloud_radius(Some(32)) <= MAX_CLOUD_RADIUS);
        assert!(cloud_radius(None) <= MAX_CLOUD_RADIUS);
    }

    #[test]
    fn texture_sizes_are_checked() {
        let good = Image {
            width: 2,
            height: 2,
            rgba: vec![0; 16],
        };
        assert!(valid_cloud_image(&good));
        assert!(!valid_cloud_image(&Image {
            width: 2,
            height: 2,
            rgba: vec![0; 10],
        }));
        assert!(!valid_cloud_image(&Image {
            width: 0,
            height: 0,
            rgba: vec![],
        }));
    }
}
