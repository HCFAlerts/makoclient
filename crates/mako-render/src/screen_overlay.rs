use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3, Vec4};
use mako_assets::Image;

use crate::queue_gate::GatedQueue;
use crate::sky::{body_texture, valid_image};

pub const FIRE_ALPHA: f32 = 0.9;
const FIRE_CENTER: Vec3 = Vec3::new(0.3265, -0.2997, -0.4916);
const FIRE_YAW_DEGREES: f32 = 10.0;
const FIRE_HALF: f32 = 0.5;
const QUAD_VERTICES: usize = 6;
const FIRE_VERTICES: usize = 2 * QUAD_VERTICES;
const MAX_VERTICES: usize = FIRE_VERTICES + 2 * QUAD_VERTICES;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FireView {
    pub frame: u64,
    pub drop: f32,
    pub alpha: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct OverlayView {
    pub fire: Option<FireView>,
    pub pumpkin: bool,
    pub vignette: f32,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
struct Vertex {
    clip: [f32; 4],
    uv: [f32; 2],
    alpha: f32,
    pad: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Layer {
    Fire,
    Pumpkin,
    Vignette,
}

fn quad(corners: [Vec4; 4], uv: [[f32; 2]; 4], alpha: f32) -> [Vertex; QUAD_VERTICES] {
    [0, 1, 2, 0, 2, 3].map(|i: usize| Vertex {
        clip: corners[i].to_array(),
        uv: uv[i],
        alpha,
        pad: 0.0,
    })
}

fn fire_quads(projection: &Mat4, view: FireView, frames: u64) -> [[Vertex; QUAD_VERTICES]; 2] {
    let frame = (view.frame % frames.max(1)) as f32;
    let (top, bottom) = (
        frame / frames.max(1) as f32,
        (frame + 1.0) / frames.max(1) as f32,
    );
    [-1.0f32, 1.0].map(|side| {
        let center = Vec3::new(
            side * FIRE_CENTER.x,
            FIRE_CENTER.y - view.drop,
            FIRE_CENTER.z,
        );
        let (sin, cos) = (side * FIRE_YAW_DEGREES).to_radians().sin_cos();
        let across = Vec3::new(cos, 0.0, sin) * FIRE_HALF;
        let up = Vec3::Y * FIRE_HALF;
        let corner = |v: Vec3| *projection * (center + v).extend(1.0);
        quad(
            [
                corner(-across - up),
                corner(across - up),
                corner(across + up),
                corner(up - across),
            ],
            [[1.0, bottom], [0.0, bottom], [0.0, top], [1.0, top]],
            view.alpha,
        )
    })
}

fn full_screen(alpha: f32) -> [Vertex; QUAD_VERTICES] {
    let corner = |x: f32, y: f32| Vec4::new(x, y, 0.0, 1.0);
    quad(
        [
            corner(-1.0, -1.0),
            corner(1.0, -1.0),
            corner(1.0, 1.0),
            corner(-1.0, 1.0),
        ],
        [[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]],
        alpha,
    )
}

pub struct ScreenOverlay {
    layout: wgpu::BindGroupLayout,
    nearest: wgpu::Sampler,
    linear: wgpu::Sampler,
    blend: wgpu::RenderPipeline,
    darken: wgpu::RenderPipeline,
    vertices: wgpu::Buffer,
    fire: Option<(wgpu::BindGroup, u64)>,
    pumpkin: Option<wgpu::BindGroup>,
    vignette: Option<wgpu::BindGroup>,
    view: OverlayView,
}

impl ScreenOverlay {
    pub fn new(
        device: &wgpu::Device,
        color_format: wgpu::TextureFormat,
        depth_format: wgpu::TextureFormat,
    ) -> Self {
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("screen overlay"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("screen overlay"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let shader = device.create_shader_module(wgpu::include_wgsl!("screen_overlay.wgsl"));
        let pipeline = |entry: &str, blend: wgpu::BlendState| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("screen overlay"),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("vs_main"),
                    compilation_options: Default::default(),
                    buffers: &[Some(wgpu::VertexBufferLayout {
                        array_stride: std::mem::size_of::<Vertex>() as u64,
                        step_mode: wgpu::VertexStepMode::Vertex,
                        attributes: &wgpu::vertex_attr_array![
                            0 => Float32x4,
                            1 => Float32x2,
                            2 => Float32,
                        ],
                    })],
                },
                primitive: Default::default(),
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: depth_format,
                    depth_write_enabled: Some(false),
                    depth_compare: Some(wgpu::CompareFunction::Always),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some(entry),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: color_format,
                        blend: Some(blend),
                        write_mask: wgpu::ColorWrites::COLOR,
                    })],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let darken = wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::Zero,
            dst_factor: wgpu::BlendFactor::OneMinusSrc,
            operation: wgpu::BlendOperation::Add,
        };
        let sampler = |filter: wgpu::FilterMode| {
            device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("screen overlay"),
                mag_filter: filter,
                min_filter: filter,
                ..Default::default()
            })
        };
        Self {
            blend: pipeline("fs_main", wgpu::BlendState::ALPHA_BLENDING),
            darken: pipeline(
                "fs_vignette",
                wgpu::BlendState {
                    color: darken,
                    alpha: darken,
                },
            ),
            nearest: sampler(wgpu::FilterMode::Nearest),
            linear: sampler(wgpu::FilterMode::Linear),
            vertices: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("screen overlay"),
                size: (MAX_VERTICES * std::mem::size_of::<Vertex>()) as u64,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            layout,
            fire: None,
            pumpkin: None,
            vignette: None,
            view: OverlayView::default(),
        }
    }

    fn group(
        &self,
        device: &wgpu::Device,
        queue: &GatedQueue,
        image: &Image,
        sampler: &wgpu::Sampler,
    ) -> wgpu::BindGroup {
        let texture = body_texture(device, queue, "screen overlay", image);
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("screen overlay"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&texture),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(sampler),
                },
            ],
        })
    }

    pub fn set_textures(
        &mut self,
        device: &wgpu::Device,
        queue: &GatedQueue,
        fire: &Image,
        pumpkin: &Image,
        vignette: &Image,
    ) {
        self.fire =
            (valid_image(fire, 1, 1) && fire.height.is_multiple_of(fire.width)).then(|| {
                (
                    self.group(device, queue, fire, &self.nearest),
                    u64::from(fire.height / fire.width),
                )
            });
        self.pumpkin =
            valid_image(pumpkin, 1, 1).then(|| self.group(device, queue, pumpkin, &self.linear));
        self.vignette =
            valid_image(vignette, 1, 1).then(|| self.group(device, queue, vignette, &self.linear));
    }

    pub fn set_view(&mut self, view: OverlayView) {
        self.view = view;
    }

    fn shows(&self, layer: Layer) -> bool {
        match layer {
            Layer::Fire => self.fire.is_some() && self.view.fire.is_some(),
            Layer::Pumpkin => self.pumpkin.is_some() && self.view.pumpkin,
            Layer::Vignette => self.vignette.is_some() && self.view.vignette > 0.0,
        }
    }

    pub fn is_active(&self) -> bool {
        [Layer::Fire, Layer::Pumpkin, Layer::Vignette]
            .into_iter()
            .any(|layer| self.shows(layer))
    }

    pub fn prepare(&self, queue: &GatedQueue, projection: &Mat4) {
        if !self.is_active() {
            return;
        }
        let mut vertices = [Vertex::zeroed(); MAX_VERTICES];
        if let (Some((_, frames)), Some(view)) = (&self.fire, self.view.fire) {
            let quads = fire_quads(projection, view, *frames);
            vertices[..QUAD_VERTICES].copy_from_slice(&quads[0]);
            vertices[QUAD_VERTICES..FIRE_VERTICES].copy_from_slice(&quads[1]);
        }
        let vignette = FIRE_VERTICES + QUAD_VERTICES;
        vertices[FIRE_VERTICES..vignette].copy_from_slice(&full_screen(1.0));
        vertices[vignette..].copy_from_slice(&full_screen(self.view.vignette));
        queue.write_buffer(&self.vertices, 0, bytemuck::cast_slice(&vertices));
    }

    fn layer(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        pipeline: &wgpu::RenderPipeline,
        group: &wgpu::BindGroup,
        vertices: std::ops::Range<usize>,
    ) {
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, group, &[]);
        pass.set_vertex_buffer(0, self.vertices.slice(..));
        pass.draw(vertices.start as u32..vertices.end as u32, 0..1);
    }

    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
        if let Some((group, _)) = self.fire.as_ref().filter(|_| self.shows(Layer::Fire)) {
            self.layer(pass, &self.blend, group, 0..FIRE_VERTICES);
        }
        let pumpkin = FIRE_VERTICES..FIRE_VERTICES + QUAD_VERTICES;
        if let Some(group) = self
            .vignette
            .as_ref()
            .filter(|_| self.shows(Layer::Vignette))
        {
            self.layer(pass, &self.darken, group, pumpkin.end..MAX_VERTICES);
        }
        if let Some(group) = self.pumpkin.as_ref().filter(|_| self.shows(Layer::Pumpkin)) {
            self.layer(pass, &self.blend, group, pumpkin);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::first_person::hand_projection_fov;

    #[test]
    fn the_overlay_shader_validates() {
        use wgpu::naga::valid::{Capabilities, ValidationFlags, Validator};
        let module =
            wgpu::naga::front::wgsl::parse_str(include_str!("screen_overlay.wgsl")).unwrap();
        Validator::new(ValidationFlags::all(), Capabilities::all())
            .validate(&module)
            .unwrap();
    }

    #[test]
    fn fire_texel_edges_land_where_the_real_client_draws_them() {
        let projection = hand_projection_fov(1280.0 / 720.0, 70.0);
        let view = FireView {
            frame: 0,
            drop: 0.0,
            alpha: FIRE_ALPHA,
        };
        let quads = fire_quads(&projection, view, 32);
        let right = &quads[1];
        let (left_edge, right_edge) = (right[0].clip, right[1].clip);
        let screen_x = |texel: f32| {
            let t = texel / 16.0;
            let x = left_edge[0] + (right_edge[0] - left_edge[0]) * t;
            let w = left_edge[3] + (right_edge[3] - left_edge[3]) * t;
            640.0 + 640.0 * x / w
        };
        let measured = [717.0, 779.0, 844.0, 911.0, 981.0, 1055.0, 1132.0];
        for (i, want) in measured.into_iter().enumerate() {
            let got = screen_x(4.0 + i as f32);
            assert!((got - want).abs() < 1.0, "texel {i}: {got} {want}");
        }
        for (l, r) in quads[0].iter().zip(&quads[1]) {
            assert!((l.clip[1] - r.clip[1]).abs() < 0.2);
        }
    }

    #[test]
    fn fire_frames_wrap_and_low_fire_only_moves_down() {
        let projection = Mat4::IDENTITY;
        let at = |frame, drop| {
            fire_quads(
                &projection,
                FireView {
                    frame,
                    drop,
                    alpha: 0.5,
                },
                32,
            )
        };
        assert_eq!(at(33, 0.0), at(1, 0.0));
        let (normal, low) = (at(0, 0.0), at(0, 0.25));
        for (a, b) in normal.iter().flatten().zip(low.iter().flatten()) {
            assert_eq!((a.clip[0], a.uv, a.alpha), (b.clip[0], b.uv, 0.5));
            assert!((a.clip[1] - b.clip[1] - 0.25).abs() < 1e-6);
        }
    }
}
