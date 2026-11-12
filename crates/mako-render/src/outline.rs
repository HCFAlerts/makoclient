use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3};

pub const OUTLINE_GROW: f32 = 0.002;
const LINE_WIDTH: f32 = 2.0;
const COLOR: [f32; 4] = [0.0, 0.0, 0.0, 0.4];
const EDGE_VERTICES: u32 = 12 * 6;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct OutlineUniform {
    view_proj: [[f32; 4]; 4],
    min: [f32; 4],
    max: [f32; 4],
    viewport: [f32; 4],
    color: [f32; 4],
}

pub struct OutlineRenderer {
    pipeline: wgpu::RenderPipeline,
    bind_group: wgpu::BindGroup,
    uniform: wgpu::Buffer,
    visible: bool,
}

impl OutlineRenderer {
    pub fn new(
        device: &wgpu::Device,
        color_format: wgpu::TextureFormat,
        depth_format: wgpu::TextureFormat,
    ) -> Self {
        let uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("outline"),
            size: std::mem::size_of::<OutlineUniform>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("outline"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("outline"),
            layout: &layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: uniform.as_entire_binding(),
            }],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("outline"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let shader = device.create_shader_module(wgpu::include_wgsl!("outline.wgsl"));
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("outline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: Default::default(),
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
        Self {
            pipeline,
            bind_group,
            uniform,
            visible: false,
        }
    }

    pub fn prepare(
        &mut self,
        queue: &wgpu::Queue,
        view_proj: &Mat4,
        viewport: (u32, u32),
        target: Option<(Vec3, Vec3)>,
    ) {
        self.visible = false;
        let Some((min, max)) =
            target.filter(|(min, max)| min.is_finite() && max.is_finite() && min.cmple(*max).all())
        else {
            return;
        };
        let grow = Vec3::splat(OUTLINE_GROW);
        let uniform = OutlineUniform {
            view_proj: view_proj.to_cols_array_2d(),
            min: (min - grow).extend(0.0).to_array(),
            max: (max + grow).extend(0.0).to_array(),
            viewport: [
                viewport.0.max(1) as f32,
                viewport.1.max(1) as f32,
                LINE_WIDTH,
                0.0,
            ],
            color: COLOR,
        };
        queue.write_buffer(&self.uniform, 0, bytemuck::bytes_of(&uniform));
        self.visible = true;
    }

    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
        if !self.visible {
            return;
        }
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.bind_group, &[]);
        pass.draw(0..EDGE_VERTICES, 0..1);
    }
}
