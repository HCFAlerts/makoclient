use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3};
use wgpu::util::DeviceExt;

use crate::daylight::FogUniform;
use crate::ui::Color;

const EDGE: f32 = 0.03;
const FACE_SHADE: [f32; 6] = [0.6, 1.0, 0.8, 0.8, 0.7, 0.7];

#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
struct BoxVertex {
    pos: [f32; 3],
    color: Color,
}

#[derive(Debug, Default)]
pub struct Boxes {
    vertices: Vec<BoxVertex>,
    indices: Vec<u32>,
}

impl Boxes {
    pub fn clear(&mut self) {
        self.vertices.clear();
        self.indices.clear();
    }

    pub fn is_empty(&self) -> bool {
        self.indices.is_empty()
    }

    pub fn push(&mut self, min: Vec3, max: Vec3, color: Color) {
        if !(min.cmplt(max).all() && min.is_finite() && max.is_finite()) {
            return;
        }
        self.cuboid(min, max, color, true);
        let edge = [color[0] * 0.35, color[1] * 0.35, color[2] * 0.35, 1.0];
        let e = Vec3::splat(EDGE);
        for (a, b) in edges(min, max) {
            self.cuboid(a.min(b) - e, a.max(b) + e, edge, false);
        }
    }

    fn cuboid(&mut self, min: Vec3, max: Vec3, color: Color, shaded: bool) {
        let c = |x: bool, y: bool, z: bool| {
            Vec3::new(
                if x { max.x } else { min.x },
                if y { max.y } else { min.y },
                if z { max.z } else { min.z },
            )
        };
        let faces = [
            [
                c(false, false, false),
                c(true, false, false),
                c(true, false, true),
                c(false, false, true),
            ],
            [
                c(false, true, false),
                c(false, true, true),
                c(true, true, true),
                c(true, true, false),
            ],
            [
                c(false, false, false),
                c(false, true, false),
                c(true, true, false),
                c(true, false, false),
            ],
            [
                c(false, false, true),
                c(true, false, true),
                c(true, true, true),
                c(false, true, true),
            ],
            [
                c(false, false, false),
                c(false, false, true),
                c(false, true, true),
                c(false, true, false),
            ],
            [
                c(true, false, false),
                c(true, true, false),
                c(true, true, true),
                c(true, false, true),
            ],
        ];
        for (face, shade) in faces.iter().zip(FACE_SHADE) {
            let s = if shaded { shade } else { 1.0 };
            let col = [color[0] * s, color[1] * s, color[2] * s, color[3]];
            let base = self.vertices.len() as u32;
            for p in face {
                self.vertices.push(BoxVertex {
                    pos: p.to_array(),
                    color: col,
                });
            }
            self.indices
                .extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
        }
    }
}

fn edges(min: Vec3, max: Vec3) -> [(Vec3, Vec3); 12] {
    let p = |x: bool, y: bool, z: bool| {
        Vec3::new(
            if x { max.x } else { min.x },
            if y { max.y } else { min.y },
            if z { max.z } else { min.z },
        )
    };
    [
        (p(false, false, false), p(true, false, false)),
        (p(false, false, true), p(true, false, true)),
        (p(false, true, false), p(true, true, false)),
        (p(false, true, true), p(true, true, true)),
        (p(false, false, false), p(false, true, false)),
        (p(true, false, false), p(true, true, false)),
        (p(false, false, true), p(false, true, true)),
        (p(true, false, true), p(true, true, true)),
        (p(false, false, false), p(false, false, true)),
        (p(true, false, false), p(true, false, true)),
        (p(false, true, false), p(false, true, true)),
        (p(true, true, false), p(true, true, true)),
    ]
}

pub struct BoxRenderer {
    pipeline: wgpu::RenderPipeline,
    bind_group: wgpu::BindGroup,
    frame: wgpu::Buffer,
    fog: wgpu::Buffer,
    vertex_buffer: wgpu::Buffer,
    index_buffer: wgpu::Buffer,
    vertex_capacity: usize,
    index_capacity: usize,
    index_count: u32,
}

impl BoxRenderer {
    pub fn new(
        device: &wgpu::Device,
        color_format: wgpu::TextureFormat,
        depth_format: wgpu::TextureFormat,
    ) -> Self {
        let frame = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("boxes frame"),
            size: 64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let fog = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("boxes fog"),
            contents: bytemuck::bytes_of(&FogUniform::disabled()),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        let uniform_entry = |binding, visibility| wgpu::BindGroupLayoutEntry {
            binding,
            visibility,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("boxes"),
            entries: &[
                uniform_entry(0, wgpu::ShaderStages::VERTEX),
                uniform_entry(1, wgpu::ShaderStages::VERTEX_FRAGMENT),
            ],
        });
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("boxes"),
            layout: &layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: frame.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: fog.as_entire_binding(),
                },
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("boxes"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let shader = device.create_shader_module(wgpu::include_wgsl!("boxes.wgsl"));
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("boxes"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<BoxVertex>() as u64,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x4],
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
        let index_capacity = 6144;
        Self {
            pipeline,
            bind_group,
            frame,
            fog,
            vertex_buffer: buffer(
                device,
                "box vertices",
                vertex_capacity * std::mem::size_of::<BoxVertex>(),
                wgpu::BufferUsages::VERTEX,
            ),
            index_buffer: buffer(
                device,
                "box indices",
                index_capacity * 4,
                wgpu::BufferUsages::INDEX,
            ),
            vertex_capacity,
            index_capacity,
            index_count: 0,
        }
    }

    pub fn set_fog(&self, queue: &wgpu::Queue, fog: &FogUniform) {
        queue.write_buffer(&self.fog, 0, bytemuck::bytes_of(fog));
    }

    pub fn prepare(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        view_proj: &Mat4,
        boxes: &Boxes,
    ) {
        if boxes.vertices.len() > self.vertex_capacity {
            self.vertex_capacity = boxes.vertices.len().next_power_of_two();
            self.vertex_buffer = buffer(
                device,
                "box vertices",
                self.vertex_capacity * std::mem::size_of::<BoxVertex>(),
                wgpu::BufferUsages::VERTEX,
            );
        }
        if boxes.indices.len() > self.index_capacity {
            self.index_capacity = boxes.indices.len().next_power_of_two();
            self.index_buffer = buffer(
                device,
                "box indices",
                self.index_capacity * 4,
                wgpu::BufferUsages::INDEX,
            );
        }
        if !boxes.is_empty() {
            queue.write_buffer(
                &self.frame,
                0,
                bytemuck::cast_slice(&view_proj.to_cols_array()),
            );
            queue.write_buffer(
                &self.vertex_buffer,
                0,
                bytemuck::cast_slice(&boxes.vertices),
            );
            queue.write_buffer(&self.index_buffer, 0, bytemuck::cast_slice(&boxes.indices));
        }
        self.index_count = boxes.indices.len() as u32;
    }

    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
        if self.index_count == 0 {
            return;
        }
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.bind_group, &[]);
        pass.set_vertex_buffer(0, self.vertex_buffer.slice(..));
        pass.set_index_buffer(self.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
        pass.draw_indexed(0..self.index_count, 0, 0..1);
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_box_has_faces_and_outline() {
        let mut boxes = Boxes::default();
        boxes.push(Vec3::ZERO, Vec3::new(0.6, 1.8, 0.6), [0.0, 0.4, 1.0, 1.0]);
        assert_eq!(boxes.vertices.len(), 13 * 24);
        assert_eq!(boxes.indices.len(), 13 * 36);
        boxes.push(Vec3::ONE, Vec3::ZERO, [1.0; 4]);
        boxes.push(Vec3::ZERO, Vec3::splat(f32::NAN), [1.0; 4]);
        assert_eq!(boxes.vertices.len(), 13 * 24);
        boxes.clear();
        assert!(boxes.is_empty());
    }
}
