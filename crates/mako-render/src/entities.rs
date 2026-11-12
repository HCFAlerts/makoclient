use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3};
use mako_assets::{GUI_ATLAS_SIZE, GUI_FONT, Image};
use mako_world::SkinModel;

use crate::player_model::{
    PIXEL, PlayerPose, box_faces, entity_shade, render_feet, root_matrix, skin_boxes,
};
use crate::ui::Color;

pub const SHEET_WIDTH: u32 = 256;
pub const SHEET_HEIGHT: u32 = 128;
pub const SKIN_SIZE: u32 = 64;
const STEVE_ORIGIN: (u32, u32) = (0, 0);
const ALEX_ORIGIN: (u32, u32) = (64, 0);
const FONT_ORIGIN: (u32, u32) = (128, 0);
const GLYPH_CELL: f32 = 8.0;
pub const NAME_TAG_SCALE: f32 = 1.6 / 60.0;
const SNEAK_LABEL_SHIFT: f32 = 9.375;
const LABEL_BACKGROUND: Color = [0.0, 0.0, 0.0, 0.25];
const LABEL_FAINT_ALPHA: f32 = 32.0 / 255.0;
const HURT_TINT: f32 = 0.3;
const PLAIN_COLOR: Color = [0.03, 0.45, 1.0, 1.0];

#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
struct EntityVertex {
    pos: [f32; 3],
    uv: [f32; 2],
    color: Color,
    extra: [f32; 2],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Layer {
    Model = 0,
    SeeThrough = 1,
    DepthOnly = 2,
    Label = 3,
}

const LAYERS: usize = 4;

#[derive(Debug, Default)]
struct Batch {
    vertices: Vec<EntityVertex>,
    indices: Vec<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlayerInstance {
    pub position: Vec3,
    pub body_yaw: f32,
    pub pose: PlayerPose,
    pub model: SkinModel,
    pub textured: bool,
    pub hurt: bool,
}

#[derive(Debug, Default)]
pub struct EntityMesh {
    batches: [Batch; LAYERS],
}

fn sheet_uv(origin: (u32, u32), u: f32, v: f32) -> [f32; 2] {
    [
        (origin.0 as f32 + u) / SHEET_WIDTH as f32,
        (origin.1 as f32 + v) / SHEET_HEIGHT as f32,
    ]
}

impl EntityMesh {
    pub fn clear(&mut self) {
        for batch in &mut self.batches {
            batch.vertices.clear();
            batch.indices.clear();
        }
    }

    pub fn is_empty(&self) -> bool {
        self.batches.iter().all(|b| b.indices.is_empty())
    }

    pub fn quad_count(&self) -> usize {
        self.batches.iter().map(|b| b.indices.len() / 6).sum()
    }

    fn quad(
        &mut self,
        layer: Layer,
        corners: [Vec3; 4],
        uv: [[f32; 2]; 4],
        color: Color,
        extra: [f32; 2],
    ) {
        if !corners.iter().all(|c| c.is_finite()) {
            return;
        }
        let batch = &mut self.batches[layer as usize];
        let base = batch.vertices.len() as u32;
        for (pos, uv) in corners.iter().zip(uv) {
            batch.vertices.push(EntityVertex {
                pos: pos.to_array(),
                uv,
                color,
                extra,
            });
        }
        batch
            .indices
            .extend_from_slice(&[base, base + 3, base + 2, base, base + 2, base + 1]);
    }

    pub fn player(&mut self, player: &PlayerInstance) {
        let sneaking = player.pose.sneaking;
        let root = root_matrix(
            render_feet(player.position, sneaking),
            player.body_yaw,
            sneaking,
        );
        let skeleton = player.pose.skeleton(player.model);
        let origin = match player.model {
            SkinModel::Classic => STEVE_ORIGIN,
            SkinModel::Slim => ALEX_ORIGIN,
        };
        let extra = [
            if player.textured { 1.0 } else { 0.0 },
            if player.hurt { HURT_TINT } else { 0.0 },
        ];
        let base = if player.textured {
            [1.0; 4]
        } else {
            PLAIN_COLOR
        };
        for b in skin_boxes(player.model) {
            if b.outer && !player.textured {
                continue;
            }
            let m: Mat4 = root * skeleton.joint(b.part).matrix();
            for face in box_faces(&b) {
                let shade = entity_shade(m.transform_vector3(face.normal));
                let color = [base[0] * shade, base[1] * shade, base[2] * shade, base[3]];
                let corners = face.corners.map(|c| m.transform_point3(c * PIXEL));
                let [u0, v0, u1, v1] = face.uv;
                let uv = [
                    sheet_uv(origin, u0, v0),
                    sheet_uv(origin, u1, v0),
                    sheet_uv(origin, u1, v1),
                    sheet_uv(origin, u0, v1),
                ];
                self.quad(Layer::Model, corners, uv, color, extra);
            }
        }
    }

    pub fn label(
        &mut self,
        anchor: Vec3,
        right: Vec3,
        up: Vec3,
        width: f32,
        glyphs: impl Iterator<Item = (u8, f32)> + Clone,
        sneaking: bool,
    ) {
        self.label_colored(
            anchor,
            right,
            up,
            width,
            glyphs.map(|(code, x)| (code, x, [1.0; 4])),
            sneaking,
        );
    }

    pub fn label_colored(
        &mut self,
        anchor: Vec3,
        right: Vec3,
        up: Vec3,
        width: f32,
        glyphs: impl Iterator<Item = (u8, f32, Color)> + Clone,
        sneaking: bool,
    ) {
        let s = NAME_TAG_SCALE;
        let anchor = if sneaking {
            anchor - up * (SNEAK_LABEL_SHIFT * s)
        } else {
            anchor
        };
        let at = |x: f32, y: f32| anchor + right * (x * s) - up * (y * s);
        let rect =
            |x0: f32, y0: f32, x1: f32, y1: f32| [at(x0, y0), at(x1, y0), at(x1, y1), at(x0, y1)];
        let half = (width / 2.0).trunc();
        let background = if sneaking {
            Layer::DepthOnly
        } else {
            Layer::SeeThrough
        };
        self.quad(
            background,
            rect(-half - 1.0, -1.0, half + 1.0, 8.0),
            [[0.0; 2]; 4],
            LABEL_BACKGROUND,
            [0.0, 0.0],
        );
        let faint = if sneaking {
            Layer::Label
        } else {
            Layer::SeeThrough
        };
        self.text(faint, &rect, -half, glyphs.clone(), LABEL_FAINT_ALPHA);
        if !sneaking {
            self.text(Layer::Label, &rect, -half, glyphs, 1.0);
        }
    }

    fn text(
        &mut self,
        layer: Layer,
        rect: &impl Fn(f32, f32, f32, f32) -> [Vec3; 4],
        left: f32,
        glyphs: impl Iterator<Item = (u8, f32, Color)>,
        alpha: f32,
    ) {
        for (code, x, tint) in glyphs {
            if code == b' ' || code >= 128 {
                continue;
            }
            let x = left + x;
            let u = f32::from(code % 16) * GLYPH_CELL;
            let v = f32::from(code / 16) * GLYPH_CELL;
            let uv = [
                sheet_uv(FONT_ORIGIN, u, v),
                sheet_uv(FONT_ORIGIN, u + GLYPH_CELL, v),
                sheet_uv(FONT_ORIGIN, u + GLYPH_CELL, v + GLYPH_CELL),
                sheet_uv(FONT_ORIGIN, u, v + GLYPH_CELL),
            ];
            self.quad(
                layer,
                rect(x, 0.0, x + GLYPH_CELL, GLYPH_CELL),
                uv,
                [tint[0], tint[1], tint[2], tint[3] * alpha],
                [1.0, 0.0],
            );
        }
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct Range {
    base_vertex: i32,
    first_index: u32,
    count: u32,
}

pub struct EntityRenderer {
    pipelines: [wgpu::RenderPipeline; LAYERS],
    bind_group: wgpu::BindGroup,
    frame: wgpu::Buffer,
    sheet: wgpu::Texture,
    vertex_buffer: wgpu::Buffer,
    index_buffer: wgpu::Buffer,
    vertex_capacity: usize,
    index_capacity: usize,
    ranges: [Range; LAYERS],
}

fn buffer(
    device: &wgpu::Device,
    label: &str,
    size: usize,
    usage: wgpu::BufferUsages,
) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(label),
        size: size as u64,
        usage: usage | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

const VERTEX_SIZE: usize = std::mem::size_of::<EntityVertex>();

impl EntityRenderer {
    pub fn new(
        device: &wgpu::Device,
        color_format: wgpu::TextureFormat,
        depth_format: wgpu::TextureFormat,
    ) -> Self {
        let frame = buffer(device, "entities frame", 64, wgpu::BufferUsages::UNIFORM);
        let sheet = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("entity sheet"),
            size: wgpu::Extent3d {
                width: SHEET_WIDTH,
                height: SHEET_HEIGHT,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let view = sheet.create_view(&Default::default());
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("entity sheet"),
            mag_filter: wgpu::FilterMode::Nearest,
            min_filter: wgpu::FilterMode::Nearest,
            ..Default::default()
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("entities"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX,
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
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("entities"),
            layout: &layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: frame.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&sampler),
                },
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("entities"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let shader = device.create_shader_module(wgpu::include_wgsl!("entities.wgsl"));
        let make = |label, cull, compare, depth_write| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("vs_main"),
                    compilation_options: Default::default(),
                    buffers: &[Some(wgpu::VertexBufferLayout {
                        array_stride: VERTEX_SIZE as u64,
                        step_mode: wgpu::VertexStepMode::Vertex,
                        attributes: &wgpu::vertex_attr_array![
                            0 => Float32x3, 1 => Float32x2, 2 => Float32x4, 3 => Float32x2
                        ],
                    })],
                },
                primitive: wgpu::PrimitiveState {
                    cull_mode: cull,
                    ..Default::default()
                },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: depth_format,
                    depth_write_enabled: Some(depth_write),
                    depth_compare: Some(compare),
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
            })
        };
        let pipelines = [
            make(
                "entity models",
                Some(wgpu::Face::Back),
                wgpu::CompareFunction::LessEqual,
                true,
            ),
            make(
                "labels see-through",
                None,
                wgpu::CompareFunction::Always,
                false,
            ),
            make(
                "labels depth-tested",
                None,
                wgpu::CompareFunction::LessEqual,
                false,
            ),
            make("labels", None, wgpu::CompareFunction::LessEqual, true),
        ];
        let vertex_capacity = 4096;
        let index_capacity = 6144;
        Self {
            pipelines,
            bind_group,
            frame,
            sheet,
            vertex_buffer: buffer(
                device,
                "entity vertices",
                vertex_capacity * VERTEX_SIZE,
                wgpu::BufferUsages::VERTEX,
            ),
            index_buffer: buffer(
                device,
                "entity indices",
                index_capacity * 4,
                wgpu::BufferUsages::INDEX,
            ),
            vertex_capacity,
            index_capacity,
            ranges: [Range::default(); LAYERS],
        }
    }

    fn write_region(&self, queue: &wgpu::Queue, data: &[u8], origin: (u32, u32), layout: Region) {
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &self.sheet,
                mip_level: 0,
                origin: wgpu::Origin3d {
                    x: origin.0,
                    y: origin.1,
                    z: 0,
                },
                aspect: wgpu::TextureAspect::All,
            },
            data,
            wgpu::TexelCopyBufferLayout {
                offset: layout.offset,
                bytes_per_row: Some(layout.stride),
                rows_per_image: Some(layout.size),
            },
            wgpu::Extent3d {
                width: layout.size,
                height: layout.size,
                depth_or_array_layers: 1,
            },
        );
    }

    pub fn set_skins(&self, queue: &wgpu::Queue, steve: &Image, alex: &Image) -> bool {
        let valid = |image: &Image| {
            image.width == SKIN_SIZE
                && image.height == SKIN_SIZE
                && image.rgba.len() == (SKIN_SIZE * SKIN_SIZE * 4) as usize
        };
        if !valid(steve) || !valid(alex) {
            return false;
        }
        let layout = Region {
            offset: 0,
            stride: SKIN_SIZE * 4,
            size: SKIN_SIZE,
        };
        self.write_region(queue, &steve.rgba, STEVE_ORIGIN, layout);
        self.write_region(queue, &alex.rgba, ALEX_ORIGIN, layout);
        true
    }

    pub fn set_font(&self, queue: &wgpu::Queue, gui_rgba: &[u8]) -> bool {
        if gui_rgba.len() != (GUI_ATLAS_SIZE * GUI_ATLAS_SIZE * 4) as usize {
            return false;
        }
        let layout = Region {
            offset: u64::from((GUI_FONT.y * GUI_ATLAS_SIZE + GUI_FONT.x) * 4),
            stride: GUI_ATLAS_SIZE * 4,
            size: GUI_FONT.size,
        };
        self.write_region(queue, gui_rgba, FONT_ORIGIN, layout);
        true
    }

    pub fn prepare(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        view_proj: &Mat4,
        mesh: &EntityMesh,
    ) {
        queue.write_buffer(
            &self.frame,
            0,
            bytemuck::cast_slice(&view_proj.to_cols_array()),
        );
        let vertices: usize = mesh.batches.iter().map(|b| b.vertices.len()).sum();
        let indices: usize = mesh.batches.iter().map(|b| b.indices.len()).sum();
        if vertices > self.vertex_capacity {
            self.vertex_capacity = vertices.next_power_of_two();
            self.vertex_buffer = buffer(
                device,
                "entity vertices",
                self.vertex_capacity * VERTEX_SIZE,
                wgpu::BufferUsages::VERTEX,
            );
        }
        if indices > self.index_capacity {
            self.index_capacity = indices.next_power_of_two();
            self.index_buffer = buffer(
                device,
                "entity indices",
                self.index_capacity * 4,
                wgpu::BufferUsages::INDEX,
            );
        }
        let (mut vertex_at, mut index_at) = (0usize, 0usize);
        for (range, batch) in self.ranges.iter_mut().zip(&mesh.batches) {
            *range = Range {
                base_vertex: vertex_at as i32,
                first_index: index_at as u32,
                count: batch.indices.len() as u32,
            };
            if batch.indices.is_empty() {
                continue;
            }
            queue.write_buffer(
                &self.vertex_buffer,
                (vertex_at * VERTEX_SIZE) as u64,
                bytemuck::cast_slice(&batch.vertices),
            );
            queue.write_buffer(
                &self.index_buffer,
                (index_at * 4) as u64,
                bytemuck::cast_slice(&batch.indices),
            );
            vertex_at += batch.vertices.len();
            index_at += batch.indices.len();
        }
    }

    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
        if self.ranges.iter().all(|r| r.count == 0) {
            return;
        }
        pass.set_bind_group(0, &self.bind_group, &[]);
        pass.set_vertex_buffer(0, self.vertex_buffer.slice(..));
        pass.set_index_buffer(self.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
        for (pipeline, range) in self.pipelines.iter().zip(&self.ranges) {
            if range.count == 0 {
                continue;
            }
            pass.set_pipeline(pipeline);
            pass.draw_indexed(
                range.first_index..range.first_index + range.count,
                range.base_vertex,
                0..1,
            );
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct Region {
    offset: u64,
    stride: u32,
    size: u32,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn player(model: SkinModel, textured: bool) -> PlayerInstance {
        PlayerInstance {
            position: Vec3::new(0.5, 64.0, 0.5),
            body_yaw: 30.0,
            pose: PlayerPose::default(),
            model,
            textured,
            hurt: false,
        }
    }

    #[test]
    fn a_skinned_player_has_twelve_boxes() {
        let mut mesh = EntityMesh::default();
        mesh.player(&player(SkinModel::Classic, true));
        assert_eq!(mesh.batches[Layer::Model as usize].vertices.len(), 12 * 24);
        assert_eq!(mesh.quad_count(), 12 * 6);
        mesh.clear();
        assert!(mesh.is_empty());
        mesh.player(&player(SkinModel::Slim, false));
        assert_eq!(mesh.quad_count(), 6 * 6);
        let v = mesh.batches[0].vertices[0];
        assert_eq!(v.extra, [0.0, 0.0]);
    }

    #[test]
    fn skin_uvs_land_in_the_right_sheet_cell() {
        let mut mesh = EntityMesh::default();
        mesh.player(&player(SkinModel::Slim, true));
        let alex = mesh.batches[0]
            .vertices
            .iter()
            .all(|v| (0.25..=0.5).contains(&v.uv[0]) && (0.0..=0.5).contains(&v.uv[1]));
        assert!(alex);
        mesh.clear();
        mesh.player(&PlayerInstance {
            hurt: true,
            ..player(SkinModel::Classic, true)
        });
        assert!(mesh.batches[0].vertices.iter().all(|v| v.uv[0] <= 0.25));
        assert_eq!(mesh.batches[0].vertices[0].extra, [1.0, HURT_TINT]);
    }

    #[test]
    fn labels_use_vanilla_layers() {
        let glyphs = [(b'H', 0.0), (b' ', 6.0), (b'i', 10.0)];
        let mut mesh = EntityMesh::default();
        mesh.label(
            Vec3::ZERO,
            Vec3::X,
            Vec3::Y,
            12.0,
            glyphs.into_iter(),
            false,
        );
        assert_eq!(
            mesh.batches[Layer::SeeThrough as usize].indices.len(),
            3 * 6
        );
        assert_eq!(mesh.batches[Layer::Label as usize].indices.len(), 2 * 6);
        assert!(mesh.batches[Layer::DepthOnly as usize].indices.is_empty());
        let bg = &mesh.batches[Layer::SeeThrough as usize].vertices[0..4];
        let s = NAME_TAG_SCALE;
        assert!((bg[0].pos[0] + 7.0 * s).abs() < 1e-6);
        assert!((bg[0].pos[1] - s).abs() < 1e-6);
        assert!((bg[2].pos[1] + 8.0 * s).abs() < 1e-6);

        mesh.clear();
        mesh.label(Vec3::ZERO, Vec3::X, Vec3::Y, 12.0, glyphs.into_iter(), true);
        assert!(mesh.batches[Layer::SeeThrough as usize].indices.is_empty());
        assert_eq!(mesh.batches[Layer::DepthOnly as usize].indices.len(), 6);
        assert_eq!(mesh.batches[Layer::Label as usize].indices.len(), 2 * 6);
        let text = mesh.batches[Layer::Label as usize].vertices[0];
        assert_eq!(text.color, [1.0, 1.0, 1.0, LABEL_FAINT_ALPHA]);
        assert!((text.pos[1] + SNEAK_LABEL_SHIFT * s).abs() < 1e-6);
    }

    #[test]
    fn coloured_labels_tint_both_passes() {
        let mut mesh = EntityMesh::default();
        let glyphs = vec![(b'a', 0.0, [1.0, 0.0, 0.0, 1.0])];
        mesh.label_colored(Vec3::ZERO, Vec3::X, Vec3::Y, 8.0, glyphs.into_iter(), false);
        let faint = mesh.batches[Layer::SeeThrough as usize]
            .vertices
            .last()
            .unwrap();
        assert_eq!(faint.color, [1.0, 0.0, 0.0, LABEL_FAINT_ALPHA]);
        let solid = mesh.batches[Layer::Label as usize].vertices.last().unwrap();
        assert_eq!(solid.color, [1.0, 0.0, 0.0, 1.0]);
    }

    #[test]
    fn non_finite_positions_are_dropped() {
        let mut mesh = EntityMesh::default();
        mesh.player(&PlayerInstance {
            position: Vec3::splat(f32::NAN),
            ..player(SkinModel::Classic, true)
        });
        assert!(mesh.is_empty());
    }
}
