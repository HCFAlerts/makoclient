use std::f32::consts::TAU;

use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3};
use mako_assets::Image;

use crate::daylight::{Dimension, Environment, Glow, horizon_glow, moon_phase, star_brightness};
use crate::frame_uniforms::{FrameUniforms, Slot, slot_binding};
use crate::queue_gate::GatedQueue;

const STAR_COUNT: usize = 1500;
const STAR_SEED: u64 = 0x4D41_4B4F_5354_4152;
const BODY_DISTANCE: f32 = 100.0;
const SUN_HALF: f32 = 15.0;
const MOON_HALF: f32 = 10.0;
const GLOW_SEGMENTS: usize = 16;
const GLOW_RADIUS: f32 = 120.0;
const GLOW_BULGE: f32 = 40.0;
const MOON_COLUMNS: u32 = 4;
const MOON_ROWS: u32 = 2;

const PLANE_START: usize = 0;
const PLANE_VERTICES: usize = 3;
const STAR_START: usize = PLANE_START + PLANE_VERTICES;
const STAR_VERTICES: usize = STAR_COUNT * 6;
const SUN_START: usize = STAR_START + STAR_VERTICES;
const MOON_START: usize = SUN_START + 6;
const GLOW_START: usize = MOON_START + 6;
const GLOW_VERTICES: usize = GLOW_SEGMENTS * 3;
const TOTAL_VERTICES: usize = GLOW_START + GLOW_VERTICES;

#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
struct SkyVertex {
    pos: [f32; 3],
    uv: [f32; 2],
    color: [f32; 4],
}

const VERTEX_SIZE: u64 = std::mem::size_of::<SkyVertex>() as u64;

#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
struct SkyUniform {
    view_proj: [[f32; 4]; 4],
    inverse_view_proj: [[f32; 4]; 4],
    celestial: [[f32; 4]; 4],
    sky: [f32; 4],
    fog: [f32; 4],
    void_color: [f32; 4],
    params: [f32; 4],
}

const BLANK: SkyVertex = SkyVertex {
    pos: [0.0; 3],
    uv: [0.0; 2],
    color: [0.0; 4],
};

fn quad(points: [[f32; 3]; 4], uvs: [[f32; 2]; 4], color: [f32; 4]) -> [SkyVertex; 6] {
    let v = |i: usize| SkyVertex {
        pos: points[i],
        uv: uvs[i],
        color,
    };
    [v(0), v(1), v(2), v(0), v(2), v(3)]
}

fn plane_vertices() -> [SkyVertex; PLANE_VERTICES] {
    let corner = |x: f32, y: f32| SkyVertex {
        pos: [x, y, 0.0],
        uv: [0.0; 2],
        color: [0.0; 4],
    };
    [corner(-1.0, -1.0), corner(3.0, -1.0), corner(-1.0, 3.0)]
}

struct SplitMix(u64);

impl SplitMix {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn unit(&mut self) -> f32 {
        (self.next() >> 40) as f32 / (1u64 << 24) as f32
    }
}

fn star_vertices() -> Vec<SkyVertex> {
    let mut rng = SplitMix(STAR_SEED);
    let mut out = Vec::with_capacity(STAR_VERTICES);
    for _ in 0..STAR_COUNT {
        let y = rng.unit() * 2.0 - 1.0;
        let phi = rng.unit() * TAU;
        let ring = (1.0 - y * y).max(0.0).sqrt();
        let dir = Vec3::new(ring * phi.cos(), y, ring * phi.sin());
        let helper = if dir.y.abs() < 0.9 { Vec3::Y } else { Vec3::X };
        let side = dir.cross(helper).normalize();
        let top = dir.cross(side);
        let size = 0.12 + rng.unit() * 0.14;
        let (sin, cos) = (rng.unit() * TAU).sin_cos();
        let a = (side * cos + top * sin) * size;
        let b = (top * cos - side * sin) * size;
        let center = dir * BODY_DISTANCE;
        let brightness = 0.6 + rng.unit() * 0.4;
        out.extend_from_slice(&quad(
            [
                (center - a - b).to_array(),
                (center + a - b).to_array(),
                (center + a + b).to_array(),
                (center - a + b).to_array(),
            ],
            [[0.0; 2]; 4],
            [brightness, brightness, brightness, 1.0],
        ));
    }
    out
}

fn body_quad(y: f32, half: f32, rect: [f32; 4]) -> [SkyVertex; 6] {
    let [u0, v0, u1, v1] = rect;
    let corner = |x: f32, z: f32| {
        let u = u0 + (u1 - u0) * (z + half) / (2.0 * half);
        let v = v0 + (v1 - v0) * (half - x) / (2.0 * half);
        ([x, y, z], [u, v])
    };
    let c = [
        corner(-half, -half),
        corner(half, -half),
        corner(half, half),
        corner(-half, half),
    ];
    quad(
        [c[0].0, c[1].0, c[2].0, c[3].0],
        [c[0].1, c[1].1, c[2].1, c[3].1],
        [1.0; 4],
    )
}

fn moon_rect(phase: u32) -> [f32; 4] {
    let (column, row) = (phase % MOON_COLUMNS, phase / MOON_COLUMNS % MOON_ROWS);
    [
        column as f32 / MOON_COLUMNS as f32,
        row as f32 / MOON_ROWS as f32,
        (column + 1) as f32 / MOON_COLUMNS as f32,
        (row + 1) as f32 / MOON_ROWS as f32,
    ]
}

fn glow_vertices(color: [f32; 3], alpha: f32, east: bool) -> [SkyVertex; GLOW_VERTICES] {
    let side = if east { 1.0 } else { -1.0 };
    let center = SkyVertex {
        pos: [side * BODY_DISTANCE, 0.0, 0.0],
        uv: [0.0; 2],
        color: [color[0], color[1], color[2], alpha],
    };
    let ring = |i: usize| {
        let angle = TAU * (i % GLOW_SEGMENTS) as f32 / GLOW_SEGMENTS as f32;
        let (sin, cos) = angle.sin_cos();
        SkyVertex {
            pos: [
                side * cos * GLOW_RADIUS,
                cos * GLOW_BULGE * alpha,
                -side * sin * GLOW_RADIUS,
            ],
            uv: [0.0; 2],
            color: [color[0], color[1], color[2], 0.0],
        }
    };
    let mut out = [BLANK; GLOW_VERTICES];
    for i in 0..GLOW_SEGMENTS {
        out[i * 3] = center;
        out[i * 3 + 1] = ring(i);
        out[i * 3 + 2] = ring(i + 1);
    }
    out
}

pub(crate) fn body_texture(
    device: &wgpu::Device,
    queue: &GatedQueue,
    label: &str,
    image: &Image,
) -> wgpu::TextureView {
    let extent = wgpu::Extent3d {
        width: image.width,
        height: image.height,
        depth_or_array_layers: 1,
    };
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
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
    texture.create_view(&Default::default())
}

pub(crate) fn valid_image(image: &Image, columns: u32, rows: u32) -> bool {
    image.width > 0
        && image.height > 0
        && image.width.is_multiple_of(columns)
        && image.height.is_multiple_of(rows)
        && (image.width as usize)
            .checked_mul(image.height as usize)
            .and_then(|n| n.checked_mul(4))
            == Some(image.rgba.len())
}

struct Pipelines {
    plane: wgpu::RenderPipeline,
    glow: wgpu::RenderPipeline,
    stars: wgpu::RenderPipeline,
    body: wgpu::RenderPipeline,
}

pub struct SkyRenderer {
    device: wgpu::Device,
    queue: GatedQueue,
    layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    uniform: wgpu::Buffer,
    vertices: wgpu::Buffer,
    sun_group: wgpu::BindGroup,
    moon_group: wgpu::BindGroup,
    always: Pipelines,
    behind: Pipelines,
    has_bodies: bool,
    moon_phase_uploaded: Option<u32>,
    active: bool,
    has_glow: bool,
    has_stars: bool,
}

impl SkyRenderer {
    pub fn new(
        device: &wgpu::Device,
        queue: &GatedQueue,
        uniforms: &FrameUniforms,
        color_format: wgpu::TextureFormat,
        depth_format: wgpu::TextureFormat,
    ) -> Self {
        let uniform = uniforms.buffer().clone();
        let vertices = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("sky vertices"),
            size: TOTAL_VERTICES as u64 * VERTEX_SIZE,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        queue.write_buffer(
            &vertices,
            PLANE_START as u64 * VERTEX_SIZE,
            bytemuck::cast_slice(&plane_vertices()),
        );
        queue.write_buffer(
            &vertices,
            STAR_START as u64 * VERTEX_SIZE,
            bytemuck::cast_slice(&star_vertices()),
        );
        queue.write_buffer(
            &vertices,
            SUN_START as u64 * VERTEX_SIZE,
            bytemuck::cast_slice(&body_quad(BODY_DISTANCE, SUN_HALF, [0.0, 0.0, 1.0, 1.0])),
        );
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("sky bodies"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Nearest,
            min_filter: wgpu::FilterMode::Nearest,
            ..Default::default()
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("sky"),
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
        let blank = Image {
            width: 1,
            height: 1,
            rgba: vec![0; 4],
        };
        let sun_group = Self::group(
            device,
            &layout,
            &uniform,
            &sampler,
            &body_texture(device, queue, "sun", &blank),
        );
        let moon_group = Self::group(
            device,
            &layout,
            &uniform,
            &sampler,
            &body_texture(device, queue, "moon", &blank),
        );
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("sky"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let shader = device.create_shader_module(wgpu::include_wgsl!("sky.wgsl"));
        let make = |label, vertex, fragment, blend, compare| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some(vertex),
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
                    depth_write_enabled: Some(false),
                    depth_compare: Some(compare),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some(fragment),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: color_format,
                        blend,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let additive = wgpu::BlendState {
            color: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::SrcAlpha,
                dst_factor: wgpu::BlendFactor::One,
                operation: wgpu::BlendOperation::Add,
            },
            alpha: wgpu::BlendComponent::OVER,
        };
        let pipelines = |compare| Pipelines {
            plane: make("sky plane", "vs_plane", "fs_plane", None, compare),
            glow: make(
                "sky glow",
                "vs_flat",
                "fs_color",
                Some(wgpu::BlendState::ALPHA_BLENDING),
                compare,
            ),
            stars: make(
                "stars",
                "vs_celestial",
                "fs_star",
                Some(wgpu::BlendState::ALPHA_BLENDING),
                compare,
            ),
            body: make(
                "sun and moon",
                "vs_celestial",
                "fs_body",
                Some(additive),
                compare,
            ),
        };
        Self {
            device: device.clone(),
            queue: queue.clone(),
            always: pipelines(wgpu::CompareFunction::Always),
            behind: pipelines(wgpu::CompareFunction::LessEqual),
            layout,
            sampler,
            uniform,
            vertices,
            sun_group,
            moon_group,
            has_bodies: false,
            moon_phase_uploaded: None,
            active: false,
            has_glow: false,
            has_stars: false,
        }
    }

    fn group(
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        uniform: &wgpu::Buffer,
        sampler: &wgpu::Sampler,
        view: &wgpu::TextureView,
    ) -> wgpu::BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("sky"),
            layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: slot_binding(
                        uniform,
                        Slot::Sky,
                        std::mem::size_of::<SkyUniform>() as u64,
                    ),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(sampler),
                },
            ],
        })
    }

    pub fn set_textures(&mut self, sun: &Image, moon: &Image) -> bool {
        if !valid_image(sun, 1, 1) || !valid_image(moon, MOON_COLUMNS, MOON_ROWS) {
            return false;
        }
        let sun_view = body_texture(&self.device, &self.queue, "sun", sun);
        let moon_view = body_texture(&self.device, &self.queue, "moon phases", moon);
        self.sun_group = Self::group(
            &self.device,
            &self.layout,
            &self.uniform,
            &self.sampler,
            &sun_view,
        );
        self.moon_group = Self::group(
            &self.device,
            &self.layout,
            &self.uniform,
            &self.sampler,
            &moon_view,
        );
        self.has_bodies = true;
        self.moon_phase_uploaded = None;
        true
    }

    pub fn prepare(
        &mut self,
        uniforms: &mut FrameUniforms,
        sky_view_proj: &Mat4,
        env: &Environment,
        time: f64,
    ) {
        self.active = env.dimension == Dimension::Overworld;
        if !self.active {
            return;
        }
        let stars = star_brightness(env.angle);
        let uniform = SkyUniform {
            view_proj: sky_view_proj.to_cols_array_2d(),
            inverse_view_proj: sky_view_proj.inverse().to_cols_array_2d(),
            celestial: Mat4::from_rotation_z(TAU * env.angle).to_cols_array_2d(),
            sky: [env.sky[0], env.sky[1], env.sky[2], 1.0],
            fog: [env.fog[0], env.fog[1], env.fog[2], 1.0],
            void_color: [
                env.sky[0] * 0.2 + 0.04,
                env.sky[1] * 0.2 + 0.04,
                env.sky[2] * 0.6 + 0.1,
                1.0,
            ],
            params: [stars, env.far, env.body_alpha(), 0.0],
        };
        uniforms.set(Slot::Sky, bytemuck::bytes_of(&uniform));
        self.has_stars = stars > 0.0;
        let glow = horizon_glow(env.angle).map(|glow| Glow {
            alpha: glow.alpha * env.body_alpha(),
            ..glow
        });
        self.has_glow = glow.is_some_and(|glow| glow.alpha > 0.0);
        if let Some(glow) = glow.filter(|glow| glow.alpha > 0.0) {
            self.queue.write_buffer(
                &self.vertices,
                GLOW_START as u64 * VERTEX_SIZE,
                bytemuck::cast_slice(&glow_vertices(glow.color, glow.alpha, glow.east)),
            );
        }
        let phase = moon_phase(time);
        if self.has_bodies && self.moon_phase_uploaded != Some(phase) {
            self.moon_phase_uploaded = Some(phase);
            self.queue.write_buffer(
                &self.vertices,
                MOON_START as u64 * VERTEX_SIZE,
                bytemuck::cast_slice(&body_quad(-BODY_DISTANCE, MOON_HALF, moon_rect(phase))),
            );
        }
    }

    fn range(start: usize, count: usize) -> std::ops::Range<u32> {
        start as u32..(start + count) as u32
    }

    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
        self.draw_with(&self.always, pass);
    }

    pub fn draw_behind(&self, pass: &mut wgpu::RenderPass<'_>) {
        self.draw_with(&self.behind, pass);
    }

    fn draw_with(&self, pipelines: &Pipelines, pass: &mut wgpu::RenderPass<'_>) {
        if !self.active {
            return;
        }
        pass.set_vertex_buffer(0, self.vertices.slice(..));
        pass.set_bind_group(0, &self.sun_group, &[]);
        pass.set_pipeline(&pipelines.plane);
        pass.draw(Self::range(PLANE_START, PLANE_VERTICES), 0..1);
        if self.has_glow {
            pass.set_pipeline(&pipelines.glow);
            pass.draw(Self::range(GLOW_START, GLOW_VERTICES), 0..1);
        }
        if self.has_stars {
            pass.set_pipeline(&pipelines.stars);
            pass.draw(Self::range(STAR_START, STAR_VERTICES), 0..1);
        }
        if self.has_bodies {
            pass.set_pipeline(&pipelines.body);
            pass.draw(Self::range(SUN_START, 6), 0..1);
            pass.set_bind_group(0, &self.moon_group, &[]);
            pass.draw(Self::range(MOON_START, 6), 0..1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::camera::Camera;

    #[test]
    fn the_plane_triangle_covers_the_whole_screen() {
        let c: Vec<[f32; 2]> = plane_vertices()
            .iter()
            .map(|v| [v.pos[0], v.pos[1]])
            .collect();
        let [a, b, d] = [c[0], c[1], c[2]];
        let det = (b[1] - d[1]) * (a[0] - d[0]) + (d[0] - b[0]) * (a[1] - d[1]);
        for (x, y) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
            let l1 = ((b[1] - d[1]) * (x - d[0]) + (d[0] - b[0]) * (y - d[1])) / det;
            let l2 = ((d[1] - a[1]) * (x - d[0]) + (a[0] - d[0]) * (y - d[1])) / det;
            assert!(l1 >= 0.0 && l2 >= 0.0 && 1.0 - l1 - l2 >= 0.0);
        }
    }

    #[test]
    fn every_pixel_unprojects_to_a_finite_ray_for_any_camera() {
        let bob = Mat4::from_translation(Vec3::new(0.02, -0.03, 0.0));
        let mut yaw = -3.0_f32;
        while yaw < 3.0 {
            let mut pitch = -1.5_f32;
            while pitch < 1.5 {
                let camera = Camera::new(Vec3::ZERO, yaw, pitch);
                let view_proj = camera.sky_view_proj_with(16.0 / 9.0, 0.1, 4000.0, bob);
                let inverse = view_proj.inverse();
                for (x, y) in [
                    (0.0, 0.0),
                    (-1.0, -1.0),
                    (1.0, 1.0),
                    (1.0, -1.0),
                    (-1.0, 1.0),
                ] {
                    let near = inverse.project_point3(Vec3::new(x, y, 0.0));
                    let far = inverse.project_point3(Vec3::new(x, y, 1.0));
                    assert!(near.is_finite() && far.is_finite());
                    assert!((far - near).length() > 1.0);
                }
                let near = inverse.project_point3(Vec3::new(0.0, 0.0, 0.0));
                let far = inverse.project_point3(Vec3::new(0.0, 0.0, 1.0));
                let ray = (far - near).normalize();
                let forward = bob.inverse().transform_vector3(camera.forward());
                assert!((ray - forward).length() < 1e-3);
                pitch += 0.37;
            }
            yaw += 0.41;
        }
    }

    #[test]
    fn stars_are_deterministic_and_on_the_sphere() {
        let a = star_vertices();
        let b = star_vertices();
        assert_eq!(a.len(), STAR_VERTICES);
        assert_eq!(
            bytemuck::cast_slice::<_, u8>(&a),
            bytemuck::cast_slice::<_, u8>(&b)
        );
        for star in a.chunks(6) {
            let center: Vec3 = star.iter().map(|v| Vec3::from(v.pos)).sum::<Vec3>() / 6.0;
            assert!((center.length() - BODY_DISTANCE).abs() < 1.0);
        }
    }

    #[test]
    fn stars_cover_both_halves_of_the_sky() {
        let stars = star_vertices();
        let up = stars.iter().filter(|v| v.pos[1] > 0.0).count();
        assert!(up > stars.len() / 3 && up < stars.len() * 2 / 3);
    }

    #[test]
    fn moon_phases_use_the_four_by_two_grid() {
        assert_eq!(moon_rect(0), [0.0, 0.0, 0.25, 0.5]);
        assert_eq!(moon_rect(5), [0.25, 0.5, 0.5, 1.0]);
        assert_eq!(moon_rect(7), [0.75, 0.5, 1.0, 1.0]);
    }

    #[test]
    fn body_quads_span_the_full_texture_rect() {
        let quad = body_quad(100.0, 15.0, [0.0, 0.0, 1.0, 1.0]);
        let us: Vec<f32> = quad.iter().map(|v| v.uv[0]).collect();
        let vs: Vec<f32> = quad.iter().map(|v| v.uv[1]).collect();
        assert!(us.contains(&0.0) && us.contains(&1.0));
        assert!(vs.contains(&0.0) && vs.contains(&1.0));
    }

    #[test]
    fn the_glow_centre_faces_the_sun_side() {
        let east = glow_vertices([1.0; 3], 0.5, true);
        assert_eq!(east[0].pos, [BODY_DISTANCE, 0.0, 0.0]);
        let west = glow_vertices([1.0; 3], 0.5, false);
        assert_eq!(west[0].pos, [-BODY_DISTANCE, 0.0, 0.0]);
        assert_eq!(east[0].color[3], 0.5);
        assert_eq!(east[1].color[3], 0.0);
    }

    #[test]
    fn the_glow_is_a_flat_fan_that_rises_toward_the_sun() {
        for east in [true, false] {
            let side = if east { 1.0 } else { -1.0 };
            let fan = glow_vertices([1.0; 3], 1.0, east);
            let sun_side = fan
                .iter()
                .skip(1)
                .step_by(3)
                .find(|v| (v.pos[0] * side - GLOW_RADIUS).abs() < 1e-3)
                .unwrap();
            assert!((sun_side.pos[1] - GLOW_BULGE).abs() < 1e-3);
            assert!(sun_side.pos[2].abs() < 1e-3);
            let behind = fan
                .iter()
                .skip(1)
                .step_by(3)
                .find(|v| (v.pos[0] * side + GLOW_RADIUS).abs() < 1e-3)
                .unwrap();
            assert!((behind.pos[1] + GLOW_BULGE).abs() < 1e-3);
            for v in fan.iter().skip(1).step_by(3) {
                let horizontal = (v.pos[0] * v.pos[0] + v.pos[2] * v.pos[2]).sqrt();
                assert!((horizontal - GLOW_RADIUS).abs() < 1e-3);
            }
        }
    }

    #[test]
    fn a_fainter_glow_rises_less() {
        let high = glow_vertices([1.0; 3], 1.0, true);
        let low = glow_vertices([1.0; 3], 0.25, true);
        let top = |fan: &[SkyVertex]| fan.iter().map(|v| v.pos[1]).fold(f32::MIN, f32::max);
        assert!((top(&high) - GLOW_BULGE).abs() < 1e-3);
        assert!((top(&low) - GLOW_BULGE * 0.25).abs() < 1e-3);
    }

    #[test]
    fn texture_sizes_are_checked() {
        let image = |w: u32, h: u32, len: usize| Image {
            width: w,
            height: h,
            rgba: vec![0; len],
        };
        assert!(valid_image(&image(32, 32, 4096), 1, 1));
        assert!(valid_image(&image(128, 64, 128 * 64 * 4), 4, 2));
        assert!(!valid_image(&image(130, 64, 130 * 64 * 4), 4, 2));
        assert!(!valid_image(&image(32, 32, 10), 1, 1));
        assert!(!valid_image(&image(0, 0, 0), 1, 1));
    }
}
