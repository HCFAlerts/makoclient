use mako_assets::{BlockAtlas, Image};

use crate::boxes::{BoxRenderer, Boxes};
use crate::camera::Camera;
use crate::entities::{EntityMesh, EntityRenderer};
use crate::ui::{Ui, UiRenderer};
use crate::world_renderer::WorldRenderer;

const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
const SKY: wgpu::Color = wgpu::Color {
    r: 0x78 as f64 / 255.0,
    g: 0xA7 as f64 / 255.0,
    b: 0xFF as f64 / 255.0,
    a: 1.0,
};

#[derive(Debug, thiserror::Error)]
pub enum RenderError {
    #[error("no suitable graphics adapter: {0}")]
    Adapter(#[from] wgpu::RequestAdapterError),
    #[error("cannot open graphics device: {0}")]
    Device(#[from] wgpu::RequestDeviceError),
    #[error("the surface is not supported by the adapter")]
    UnsupportedSurface,
    #[error("invalid block atlas image")]
    InvalidAtlas,
}

pub struct Renderer {
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    world: WorldRenderer,
    ui: Ui,
    ui_renderer: UiRenderer,
    boxes: Boxes,
    box_renderer: BoxRenderer,
    entities: EntityMesh,
    entity_renderer: EntityRenderer,
    depth_view: wgpu::TextureView,
    suspended: bool,
    adapter_info: wgpu::AdapterInfo,
    capture_requested: bool,
    captured: Option<(u32, u32, Vec<u8>)>,
}

impl Renderer {
    pub async fn new(
        instance: &wgpu::Instance,
        surface: wgpu::Surface<'static>,
        size: (u32, u32),
        atlas: &BlockAtlas,
        vsync: bool,
    ) -> Result<Self, RenderError> {
        let image = &atlas.image;
        let expected = (image.width as usize)
            .checked_mul(image.height as usize)
            .and_then(|n| n.checked_mul(4));
        if image.width == 0 || image.height == 0 || expected != Some(image.rgba.len()) {
            return Err(RenderError::InvalidAtlas);
        }

        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                compatible_surface: Some(&surface),
                ..Default::default()
            })
            .await?;
        let adapter_info = adapter.get_info();
        let (device, queue) = adapter.request_device(&Default::default()).await?;

        let mut config = surface
            .get_default_config(&adapter, size.0.max(1), size.1.max(1))
            .ok_or(RenderError::UnsupportedSurface)?;
        let capabilities = surface.get_capabilities(&adapter);
        if let Some(format) = capabilities.formats.iter().find(|f| !f.is_srgb()) {
            config.format = *format;
        }
        config.present_mode = if vsync {
            wgpu::PresentMode::AutoVsync
        } else {
            wgpu::PresentMode::AutoNoVsync
        };
        config.usage |= wgpu::TextureUsages::COPY_SRC;
        surface.configure(&device, &config);

        let world = WorldRenderer::new(&device, &queue, atlas, config.format, DEPTH_FORMAT);
        let ui_renderer = UiRenderer::new(&device, config.format);
        let box_renderer = BoxRenderer::new(&device, config.format, DEPTH_FORMAT);
        let entity_renderer = EntityRenderer::new(&device, config.format, DEPTH_FORMAT);
        let depth_view = create_depth_view(&device, config.width, config.height);
        log::info!("renderer ready, format {:?}", config.format);

        Ok(Self {
            surface,
            device,
            queue,
            config,
            world,
            ui: Ui::new(),
            ui_renderer,
            boxes: Boxes::default(),
            box_renderer,
            entities: EntityMesh::default(),
            entity_renderer,
            depth_view,
            suspended: size.0 == 0 || size.1 == 0,
            capture_requested: false,
            captured: None,
            adapter_info,
        })
    }

    pub fn adapter_info(&self) -> &wgpu::AdapterInfo {
        &self.adapter_info
    }

    pub fn world(&self) -> &WorldRenderer {
        &self.world
    }

    pub fn world_mut(&mut self) -> &mut WorldRenderer {
        &mut self.world
    }

    pub fn size(&self) -> (u32, u32) {
        (self.config.width, self.config.height)
    }

    pub fn ui_mut(&mut self) -> &mut Ui {
        &mut self.ui
    }

    pub fn set_gui_atlas(&self, rgba: &[u8]) -> bool {
        self.entity_renderer.set_font(&self.queue, rgba);
        self.ui_renderer.set_gui(&self.queue, rgba)
    }

    pub fn set_player_skins(&self, steve: &Image, alex: &Image) -> bool {
        self.entity_renderer.set_skins(&self.queue, steve, alex)
    }

    pub fn entities_mut(&mut self) -> &mut EntityMesh {
        &mut self.entities
    }

    pub fn boxes_mut(&mut self) -> &mut Boxes {
        &mut self.boxes
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        if width == 0 || height == 0 {
            self.suspended = true;
            return;
        }
        self.suspended = false;
        if width == self.config.width && height == self.config.height {
            return;
        }
        self.config.width = width;
        self.config.height = height;
        self.reconfigure();
    }

    pub fn request_capture(&mut self) {
        self.capture_requested = true;
    }

    pub fn take_capture(&mut self) -> Option<(u32, u32, Vec<u8>)> {
        self.captured.take()
    }

    fn finish_capture(&mut self, buffer: &wgpu::Buffer, padded: u32, bytes: u32) {
        let slice = buffer.slice(..);
        slice.map_async(wgpu::MapMode::Read, |_| {});
        if self
            .device
            .poll(wgpu::PollType::wait_indefinitely())
            .is_err()
        {
            return;
        }
        let (width, height) = (self.config.width, self.config.height);
        let Ok(data) = slice.get_mapped_range() else {
            return;
        };
        let mut rgba = Vec::with_capacity((width * height * 4) as usize);
        for row in 0..height {
            let start = (row * padded) as usize;
            let line = &data[start..start + (width * bytes) as usize];
            match self.config.format {
                wgpu::TextureFormat::Rgba16Float => {
                    for px in line.as_chunks::<8>().0 {
                        for c in 0..4 {
                            let value = half_to_f32(u16::from_le_bytes([px[c * 2], px[c * 2 + 1]]));
                            rgba.push((value.clamp(0.0, 1.0) * 255.0 + 0.5) as u8);
                        }
                    }
                }
                wgpu::TextureFormat::Bgra8Unorm => {
                    for px in line.as_chunks::<4>().0 {
                        rgba.extend([px[2], px[1], px[0], px[3]]);
                    }
                }
                _ => rgba.extend_from_slice(line),
            }
        }
        drop(data);
        buffer.unmap();
        self.captured = Some((width, height, rgba));
    }

    fn reconfigure(&mut self) {
        self.surface.configure(&self.device, &self.config);
        self.depth_view = create_depth_view(&self.device, self.config.width, self.config.height);
    }

    pub fn render(&mut self, camera: &Camera) -> bool {
        profiling::scope!("render");
        if self.suspended {
            return false;
        }
        let (frame, suboptimal) = match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(frame) => (frame, false),
            wgpu::CurrentSurfaceTexture::Suboptimal(frame) => (frame, true),
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                self.reconfigure();
                return false;
            }
            _ => return false,
        };

        let aspect = self.config.width as f32 / self.config.height as f32;
        let view_proj = camera.view_proj(aspect);
        self.world.prepare(&view_proj, camera.position);
        self.box_renderer
            .prepare(&self.device, &self.queue, &view_proj, &self.boxes);
        self.entity_renderer
            .prepare(&self.device, &self.queue, &view_proj, &self.entities);
        self.ui_renderer
            .prepare(&self.device, &self.queue, &mut self.ui);

        let view = frame.texture.create_view(&Default::default());
        let mut encoder = self.device.create_command_encoder(&Default::default());
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("world"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(SKY),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &self.depth_view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Discard,
                    }),
                    stencil_ops: None,
                }),
                ..Default::default()
            });
            self.world.draw(&mut pass);
            self.box_renderer.draw(&mut pass);
            self.entity_renderer.draw(&mut pass);
        }
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("ui"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            self.ui_renderer.draw(&mut pass);
        }
        let readback = std::mem::take(&mut self.capture_requested).then(|| {
            let (width, height) = (self.config.width, self.config.height);
            let bytes = self.config.format.block_copy_size(None).unwrap_or(4);
            let padded = (width * bytes).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
            let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("capture"),
                size: u64::from(padded) * u64::from(height),
                usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                mapped_at_creation: false,
            });
            encoder.copy_texture_to_buffer(
                frame.texture.as_image_copy(),
                wgpu::TexelCopyBufferInfo {
                    buffer: &buffer,
                    layout: wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(padded),
                        rows_per_image: None,
                    },
                },
                wgpu::Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
            );
            (buffer, padded, bytes)
        });
        self.queue.submit(Some(encoder.finish()));
        if let Some((buffer, padded, bytes)) = readback {
            self.finish_capture(&buffer, padded, bytes);
        }
        self.queue.present(frame);
        if suboptimal {
            self.reconfigure();
        }
        true
    }
}

fn half_to_f32(bits: u16) -> f32 {
    let sign = if bits & 0x8000 != 0 { -1.0 } else { 1.0 };
    let exponent = i32::from((bits >> 10) & 0x1f);
    let fraction = f32::from(bits & 0x3ff);
    match exponent {
        0 => sign * fraction * 2f32.powi(-24),
        31 => sign * f32::INFINITY,
        _ => sign * (1.0 + fraction / 1024.0) * 2f32.powi(exponent - 15),
    }
}

fn create_depth_view(device: &wgpu::Device, width: u32, height: u32) -> wgpu::TextureView {
    device
        .create_texture(&wgpu::TextureDescriptor {
            label: Some("depth"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: DEPTH_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        })
        .create_view(&Default::default())
}
