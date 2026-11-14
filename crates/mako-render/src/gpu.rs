use std::time::Instant;

use glam::{Mat4, Vec3};
use mako_assets::{BlockAtlas, Image};

use crate::boxes::{BoxRenderer, Boxes};
use crate::camera::Camera;
use crate::clouds::{CloudRenderer, CloudSettings, Weather};
use crate::crack::{Crack, CrackRenderer};
use crate::daylight::{
    Dimension, Environment, SkyState, WeatherView, celestial_angle, weathered_sun_brightness,
};
use crate::entities::{EntityMesh, EntityRenderer};
use crate::first_person::hand_projection;
use crate::outline::OutlineRenderer;
use crate::pacing::{InFlight, MAX_FRAMES_IN_FLIGHT, PresentPacer};
use crate::particles::{ParticleBatch, ParticleRenderer};
use crate::sky::SkyRenderer;
use crate::tile_mesh::TileVertex;
use crate::tiles::TileRenderer;
use crate::ui::{Ui, UiRenderer};
use crate::weather::{Bolt, RainColumn, WeatherRenderer};
use crate::world_renderer::WorldRenderer;

const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
const GUI_DEPTH_RANGE: f32 = 1000.0;
const OFFSCREEN_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
const SKY_NEAR: f32 = 0.1;
const SKY_FAR: f32 = 4000.0;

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
    #[error("cannot read the rendered image back")]
    Readback,
}

struct Pacing {
    pacer: PresentPacer,
    in_flight: InFlight<wgpu::SubmissionIndex>,
    unpresented: wgpu::TextureView,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Screenshot {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

pub struct Renderer {
    surface: Option<wgpu::Surface<'static>>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    world: WorldRenderer,
    ui: Ui,
    ui_renderer: UiRenderer,
    boxes: Boxes,
    box_renderer: BoxRenderer,
    entities: EntityMesh,
    gui_entities: EntityMesh,
    hand_entities: EntityMesh,
    entity_renderer: EntityRenderer,
    outline: OutlineRenderer,
    outline_target: Option<(Vec3, Vec3)>,
    sky: SkyRenderer,
    sky_state: SkyState,
    weather: WeatherView,
    weather_renderer: WeatherRenderer,
    clouds: CloudRenderer,
    cloud_settings: CloudSettings,
    cloud_ticks: f64,
    cloud_weather: Weather,
    particles: ParticleRenderer,
    particle_batch: ParticleBatch,
    cracks: Option<CrackRenderer>,
    crack_list: Vec<Crack>,
    tiles: TileRenderer,
    started: Instant,
    depth_view: wgpu::TextureView,
    suspended: bool,
    adapter_info: wgpu::AdapterInfo,
    pacing: Option<Pacing>,
    capture_requested: bool,
    screenshot: Option<Screenshot>,
    present_modes: Vec<wgpu::PresentMode>,
    refresh_millihertz: Option<u32>,
    vsync: bool,
}

pub fn backend_candidates() -> Vec<wgpu::Backends> {
    preferred_backends(wgpu::Backends::from_env(), cfg!(windows))
}

fn preferred_backends(from_env: Option<wgpu::Backends>, windows: bool) -> Vec<wgpu::Backends> {
    match from_env {
        Some(backends) => vec![backends],
        None if windows => vec![wgpu::Backends::DX12, wgpu::Backends::all()],
        None => vec![wgpu::Backends::all()],
    }
}

fn choose_present_mode(available: &[wgpu::PresentMode], vsync: bool) -> wgpu::PresentMode {
    let wanted: &[wgpu::PresentMode] = if vsync {
        &[wgpu::PresentMode::FifoRelaxed, wgpu::PresentMode::Fifo]
    } else {
        &[
            wgpu::PresentMode::Immediate,
            wgpu::PresentMode::Mailbox,
            wgpu::PresentMode::Fifo,
        ]
    };
    wanted
        .iter()
        .copied()
        .find(|mode| available.contains(mode))
        .unwrap_or(wgpu::PresentMode::Fifo)
}

fn create_pacing(
    device: &wgpu::Device,
    config: &wgpu::SurfaceConfiguration,
    vsync: bool,
    refresh_millihertz: Option<u32>,
) -> Option<Pacing> {
    (!vsync && config.present_mode == wgpu::PresentMode::Mailbox).then(|| {
        let pacer = PresentPacer::new(refresh_millihertz);
        log::info!(
            "no tearing mode: presenting at most every {:?}, the frames in between are drawn but not shown",
            pacer.interval()
        );
        Pacing {
            pacer,
            in_flight: InFlight::new(MAX_FRAMES_IN_FLIGHT),
            unpresented: create_unpresented_view(device, config),
        }
    })
}

fn multi_draw_supported(adapter: &wgpu::Adapter) -> bool {
    adapter
        .get_downlevel_capabilities()
        .flags
        .contains(wgpu::DownlevelFlags::INDIRECT_EXECUTION)
        && adapter
            .features()
            .contains(wgpu::Features::INDIRECT_FIRST_INSTANCE)
}

async fn open_device(adapter: &wgpu::Adapter) -> Result<(wgpu::Device, wgpu::Queue), RenderError> {
    let optional = wgpu::Features::INDIRECT_FIRST_INSTANCE & adapter.features();
    Ok(adapter
        .request_device(&wgpu::DeviceDescriptor {
            label: Some("mako"),
            required_features: optional,
            ..Default::default()
        })
        .await?)
}

fn check_atlas(atlas: &BlockAtlas) -> Result<(), RenderError> {
    let image = &atlas.image;
    let expected = (image.width as usize)
        .checked_mul(image.height as usize)
        .and_then(|n| n.checked_mul(4));
    if image.width == 0 || image.height == 0 || expected != Some(image.rgba.len()) {
        return Err(RenderError::InvalidAtlas);
    }
    Ok(())
}

struct Gpu {
    device: wgpu::Device,
    queue: wgpu::Queue,
    adapter_info: wgpu::AdapterInfo,
    multi_draw: bool,
}

impl Renderer {
    pub async fn new(
        instance: &wgpu::Instance,
        surface: wgpu::Surface<'static>,
        size: (u32, u32),
        atlas: &BlockAtlas,
        vsync: bool,
        refresh_millihertz: Option<u32>,
    ) -> Result<Self, RenderError> {
        check_atlas(atlas)?;
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                compatible_surface: Some(&surface),
                ..Default::default()
            })
            .await?;
        let adapter_info = adapter.get_info();
        let (device, queue) = open_device(&adapter).await?;

        let mut config = surface
            .get_default_config(&adapter, size.0.max(1), size.1.max(1))
            .ok_or(RenderError::UnsupportedSurface)?;
        let capabilities = surface.get_capabilities(&adapter);
        if let Some(format) = capabilities.formats.iter().find(|f| !f.is_srgb()) {
            config.format = *format;
        }
        config.present_mode = choose_present_mode(&capabilities.present_modes, vsync);
        log::info!(
            "present mode {:?} (the surface offers {:?})",
            config.present_mode,
            capabilities.present_modes
        );
        if capabilities.usages.contains(wgpu::TextureUsages::COPY_SRC) {
            config.usage |= wgpu::TextureUsages::COPY_SRC;
        }
        surface.configure(&device, &config);
        let pacing = create_pacing(&device, &config, vsync, refresh_millihertz);
        let gpu = Gpu {
            device,
            queue,
            adapter_info,
            multi_draw: multi_draw_supported(&adapter),
        };
        let mut renderer = Self::build(Some(surface), gpu, config, atlas, size, pacing);
        renderer.present_modes = capabilities.present_modes;
        renderer.refresh_millihertz = refresh_millihertz;
        renderer.vsync = vsync;
        Ok(renderer)
    }

    pub async fn offscreen(
        instance: &wgpu::Instance,
        size: (u32, u32),
        atlas: &BlockAtlas,
    ) -> Result<Self, RenderError> {
        check_atlas(atlas)?;
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                compatible_surface: None,
                ..Default::default()
            })
            .await?;
        let adapter_info = adapter.get_info();
        let (device, queue) = open_device(&adapter).await?;
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            format: OFFSCREEN_FORMAT,
            width: size.0.max(1),
            height: size.1.max(1),
            present_mode: wgpu::PresentMode::Fifo,
            desired_maximum_frame_latency: 2,
            alpha_mode: wgpu::CompositeAlphaMode::Auto,
            color_space: wgpu::SurfaceColorSpace::Auto,
            view_formats: Vec::new(),
        };
        let gpu = Gpu {
            device,
            queue,
            adapter_info,
            multi_draw: multi_draw_supported(&adapter),
        };
        Ok(Self::build(None, gpu, config, atlas, size, None))
    }

    fn build(
        surface: Option<wgpu::Surface<'static>>,
        gpu: Gpu,
        config: wgpu::SurfaceConfiguration,
        atlas: &BlockAtlas,
        size: (u32, u32),
        pacing: Option<Pacing>,
    ) -> Self {
        let Gpu {
            device,
            queue,
            adapter_info,
            multi_draw,
        } = gpu;
        let world = WorldRenderer::new(
            &device,
            &queue,
            atlas,
            config.format,
            DEPTH_FORMAT,
            adapter_info.device_type,
            multi_draw,
        );
        let ui_renderer = UiRenderer::new(&device, config.format);
        let box_renderer = BoxRenderer::new(&device, config.format, DEPTH_FORMAT);
        let entity_renderer = EntityRenderer::new(&device, config.format, DEPTH_FORMAT);
        let outline = OutlineRenderer::new(&device, config.format, DEPTH_FORMAT);
        let sky = SkyRenderer::new(&device, &queue, config.format, DEPTH_FORMAT);
        let weather_renderer = WeatherRenderer::new(&device, &queue, config.format, DEPTH_FORMAT);
        let clouds = CloudRenderer::new(&device, &queue, config.format, DEPTH_FORMAT);
        let mut particles = ParticleRenderer::new(&device, config.format, DEPTH_FORMAT);
        particles.set_atlas(&device, world.atlas_view());
        let cracks = CrackRenderer::new(&device, &queue, atlas, config.format, DEPTH_FORMAT);
        let tiles = TileRenderer::new(&device, config.format, DEPTH_FORMAT);
        let depth_view = create_depth_view(&device, config.width, config.height);
        log::info!("renderer ready, format {:?}", config.format);
        Self {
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
            gui_entities: EntityMesh::default(),
            hand_entities: EntityMesh::default(),
            entity_renderer,
            outline,
            outline_target: None,
            sky,
            sky_state: SkyState::default(),
            weather: WeatherView::default(),
            weather_renderer,
            clouds,
            cloud_settings: CloudSettings::default(),
            cloud_ticks: 0.0,
            cloud_weather: Weather::default(),
            particles,
            particle_batch: ParticleBatch::default(),
            cracks,
            crack_list: Vec::new(),
            tiles,
            started: Instant::now(),
            depth_view,
            suspended: size.0 == 0 || size.1 == 0,
            adapter_info,
            pacing,
            capture_requested: false,
            screenshot: None,
            present_modes: Vec::new(),
            refresh_millihertz: None,
            vsync: true,
        }
    }

    pub fn vsync(&self) -> bool {
        self.vsync
    }

    pub fn set_vsync(&mut self, vsync: bool) {
        if self.surface.is_none() || self.vsync == vsync {
            return;
        }
        self.vsync = vsync;
        self.config.present_mode = choose_present_mode(&self.present_modes, vsync);
        log::info!("present mode {:?}", self.config.present_mode);
        self.pacing = create_pacing(&self.device, &self.config, vsync, self.refresh_millihertz);
        self.reconfigure();
    }

    pub fn set_render_distance(&mut self, chunks: Option<u32>) {
        self.world.set_render_distance(chunks);
    }

    pub fn set_brightness(&mut self, gamma: f32) {
        self.world.set_gamma(gamma);
    }

    pub fn set_ambient_light(&mut self, ambient: f32) {
        self.world.set_ambient_light(ambient);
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

    pub fn set_occlusion_culling(&mut self, enabled: bool) {
        self.world.set_occlusion_culling(enabled);
    }

    pub fn size(&self) -> (u32, u32) {
        (self.config.width, self.config.height)
    }

    pub fn ui_mut(&mut self) -> &mut Ui {
        &mut self.ui
    }

    pub fn set_block_atlas(&mut self, atlas: &BlockAtlas) -> Result<(), RenderError> {
        check_atlas(atlas)?;
        let limit = self.device.limits().max_texture_dimension_2d;
        if atlas.image.width > limit || atlas.image.height > limit {
            return Err(RenderError::InvalidAtlas);
        }
        self.world.set_atlas(atlas);
        self.cracks = CrackRenderer::new(
            &self.device,
            &self.queue,
            atlas,
            self.config.format,
            DEPTH_FORMAT,
        );
        Ok(())
    }

    pub fn set_gui_region(&self, x: u32, y: u32, image: &Image) -> bool {
        self.ui_renderer.set_gui_region(&self.queue, x, y, image)
    }

    pub fn set_gui_atlas(&self, rgba: &[u8]) -> bool {
        self.entity_renderer.set_font(&self.queue, rgba);
        self.ui_renderer.set_gui(&self.queue, rgba)
    }

    pub fn set_sky_state(&mut self, state: SkyState) {
        self.sky_state = state;
        self.world.set_sun_brightness(weathered_sun_brightness(
            celestial_angle(state.time),
            self.weather,
        ));
    }

    pub fn set_weather(&mut self, weather: WeatherView) {
        self.weather = weather.clamped();
    }

    pub fn set_weather_textures(&mut self, rain: &Image, snow: &Image) -> bool {
        self.weather_renderer.set_textures(rain, snow)
    }

    pub fn set_rain_columns(&mut self, columns: &[RainColumn], radius: i32) {
        self.weather_renderer.set_columns(columns, radius);
    }

    pub fn set_bolts(&mut self, bolts: &[Bolt]) {
        self.weather_renderer.set_bolts(bolts);
    }

    pub fn set_sky_textures(&mut self, sun: &Image, moon_phases: &Image) -> bool {
        self.sky.set_textures(sun, moon_phases)
    }

    pub fn set_cloud_texture(&mut self, image: &Image) -> bool {
        self.clouds.set_mask(image)
    }

    pub fn set_cloud_settings(&mut self, settings: CloudSettings) {
        self.cloud_settings = settings;
    }

    pub fn set_cloud_ticks(&mut self, ticks: f64) {
        self.cloud_ticks = ticks;
    }

    pub fn set_cloud_weather(&mut self, rain: f32, thunder: f32) {
        self.cloud_weather = Weather { rain, thunder };
    }

    pub fn set_armour_textures(&self, textures: &[Option<Image>]) {
        self.entity_renderer.set_armour(&self.queue, textures);
    }

    pub fn set_mob_textures(&self, textures: &[Option<Image>]) {
        self.entity_renderer.set_mob_textures(&self.queue, textures);
    }

    pub fn set_glint_texture(&self, image: &Image) -> bool {
        self.entity_renderer.set_glint(&self.queue, image)
    }

    pub fn set_player_skins(&self, steve: &Image, alex: &Image) -> bool {
        self.entity_renderer.set_skins(&self.queue, steve, alex)
    }

    pub fn set_skin_slot(&self, slot: u16, image: &Image) -> bool {
        self.entity_renderer.set_slot(&self.queue, slot, image)
    }

    pub fn entities_mut(&mut self) -> &mut EntityMesh {
        &mut self.entities
    }

    pub fn gui_entities_mut(&mut self) -> &mut EntityMesh {
        &mut self.gui_entities
    }

    pub fn hand_entities_mut(&mut self) -> &mut EntityMesh {
        &mut self.hand_entities
    }

    pub fn set_particle_sheet(&mut self, image: &Image) -> bool {
        self.particles.set_sheet(&self.device, &self.queue, image)
    }

    pub fn particle_batch_mut(&mut self) -> &mut ParticleBatch {
        &mut self.particle_batch
    }

    pub fn set_block_animations(&mut self, animator: mako_assets::Animator) {
        self.world.set_animations(animator);
    }

    pub fn tick_block_animations(&mut self) {
        self.world.tick_animations();
    }

    pub fn set_outline(&mut self, target: Option<(Vec3, Vec3)>) {
        self.outline_target = target;
    }

    pub fn set_cracks(&mut self, cracks: &[Crack]) {
        self.crack_list.clear();
        self.crack_list.extend_from_slice(cracks);
    }

    pub fn set_tile_sheet(&self, image: &Image) -> bool {
        self.tiles.set_sheet(&self.queue, image)
    }

    pub fn set_tiles_static(&mut self, opaque: &[TileVertex], beams: &[TileVertex]) {
        self.tiles
            .upload_static(&self.device, &self.queue, opaque, beams);
    }

    pub fn set_tiles_dynamic(&mut self, vertices: &[TileVertex]) {
        self.tiles
            .upload_dynamic(&self.device, &self.queue, vertices);
    }

    pub fn boxes_mut(&mut self) -> &mut Boxes {
        &mut self.boxes
    }

    pub fn request_screenshot(&mut self) {
        self.capture_requested = true;
    }

    pub fn take_screenshot(&mut self) -> Option<Screenshot> {
        self.screenshot.take()
    }

    fn read_frame(&self, frame: &wgpu::Texture) -> Option<Screenshot> {
        if !self.config.usage.contains(wgpu::TextureUsages::COPY_SRC) {
            log::warn!("the surface cannot be copied, no screenshot");
            return None;
        }
        let (width, height) = (self.config.width, self.config.height);
        let Some(pixel_bytes) = capture_pixel_bytes(self.config.format) else {
            log::warn!(
                "surface format {:?} is not supported for screenshots",
                self.config.format
            );
            return None;
        };
        let row = width * pixel_bytes as u32;
        let padded =
            row.div_ceil(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT) * wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
        let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("screenshot"),
            size: u64::from(padded) * u64::from(height),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = self.device.create_command_encoder(&Default::default());
        encoder.copy_texture_to_buffer(
            frame.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(padded),
                    rows_per_image: Some(height),
                },
            },
            wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
        );
        self.queue.submit(Some(encoder.finish()));
        let (sender, receiver) = std::sync::mpsc::channel();
        buffer
            .slice(..)
            .map_async(wgpu::MapMode::Read, move |result| {
                let _ = sender.send(result);
            });
        if let Err(error) = self.device.poll(wgpu::PollType::wait_indefinitely()) {
            log::warn!("cannot wait for the screenshot copy: {error}");
            return None;
        }
        if !matches!(receiver.recv(), Ok(Ok(()))) {
            log::warn!("cannot map the screenshot buffer");
            return None;
        }
        let Ok(mapped) = buffer.slice(..).get_mapped_range() else {
            log::warn!("cannot read the screenshot buffer");
            return None;
        };
        let mut rgba = Vec::with_capacity((row * height) as usize);
        for line in mapped.chunks(padded as usize).take(height as usize) {
            for pixel in line[..row as usize].chunks_exact(pixel_bytes) {
                rgba.extend_from_slice(&capture_pixel(self.config.format, pixel));
            }
        }
        drop(mapped);
        buffer.unmap();
        Some(Screenshot {
            width,
            height,
            rgba,
        })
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

    fn reconfigure(&mut self) {
        if let Some(surface) = &self.surface {
            surface.configure(&self.device, &self.config);
        }
        self.depth_view = create_depth_view(&self.device, self.config.width, self.config.height);
        if let Some(pacing) = &mut self.pacing {
            pacing.unpresented = create_unpresented_view(&self.device, &self.config);
        }
    }

    fn draw_frame(&mut self, camera: &Camera, view: &wgpu::TextureView) -> wgpu::CommandEncoder {
        let aspect = self.config.width as f32 / self.config.height as f32;
        let view_proj = camera.view_proj(aspect);
        let environment =
            Environment::with_weather(self.sky_state, self.world.render_distance(), self.weather);
        let sun = weathered_sun_brightness(environment.angle, environment.weather);
        self.world.set_sun_brightness(sun);
        let fog = environment.fog_uniform(camera.position);
        self.world.set_fog(&fog);
        self.box_renderer.set_fog(&self.queue, &fog);
        self.entity_renderer.set_fog(&self.queue, &fog);
        self.tiles.set_fog(&self.queue, &fog);
        let [sun, gamma, ambient, _] = self.world.light_params();
        self.tiles.prepare(
            &self.queue,
            &view_proj,
            [sun, gamma, ambient, self.started.elapsed().as_secs_f32()],
        );
        self.sky.prepare(
            &camera.sky_view_proj(aspect, SKY_NEAR, SKY_FAR),
            &environment,
            self.sky_state.time,
        );
        self.clouds.prepare(
            &view_proj,
            camera.position,
            &environment,
            self.cloud_ticks,
            self.cloud_settings,
            self.cloud_weather,
        );
        self.world.prepare(&view_proj, camera.position);
        self.weather_renderer.prepare(
            &view_proj,
            camera.position,
            environment.weather,
            sun,
            self.sky_state.dimension == Dimension::Overworld,
        );
        self.box_renderer
            .prepare(&self.device, &self.queue, &view_proj, &self.boxes);
        self.entity_renderer
            .prepare(&self.device, &self.queue, &view_proj, &self.entities);
        self.particles.prepare(
            &self.queue,
            camera,
            &view_proj,
            self.world.light_params(),
            &fog,
            &self.particle_batch,
        );
        if let Some(cracks) = &mut self.cracks {
            cracks.prepare(&self.queue, &view_proj, &self.crack_list);
        }
        self.outline.prepare(
            &self.queue,
            &view_proj,
            (self.config.width, self.config.height),
            self.outline_target,
        );
        let (gui_width, gui_height) = self.ui.size();
        let gui_projection = Mat4::orthographic_rh(
            0.0,
            gui_width,
            gui_height,
            0.0,
            -GUI_DEPTH_RANGE,
            GUI_DEPTH_RANGE,
        );
        self.entity_renderer.prepare_gui(
            &self.device,
            &self.queue,
            &gui_projection,
            &self.gui_entities,
        );
        self.entity_renderer.prepare_hand(
            &self.device,
            &self.queue,
            &hand_projection(aspect),
            &self.hand_entities,
        );
        self.ui_renderer
            .prepare(&self.device, &self.queue, &mut self.ui);

        let mut encoder = self.device.create_command_encoder(&Default::default());
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("world"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: f64::from(environment.fog[0]),
                            g: f64::from(environment.fog[1]),
                            b: f64::from(environment.fog[2]),
                            a: 1.0,
                        }),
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
            self.sky.draw(&mut pass);
            self.world.draw_solid(&mut pass);
            self.box_renderer.draw(&mut pass);
            self.entity_renderer.draw(&mut pass);
            self.tiles.draw_opaque(&mut pass);
            if let Some(cracks) = &self.cracks {
                cracks.draw(&mut pass);
            }
            self.outline.draw(&mut pass);
            self.world.draw_translucent(&mut pass);
            self.weather_renderer.draw(&mut pass);
            self.clouds.draw(&mut pass);
            self.particles.draw(&mut pass);
            self.tiles.draw_beams(&mut pass);
        }
        if self.entity_renderer.has_hand() {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("hand"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,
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
            self.entity_renderer.draw_hand(&mut pass);
        }
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("ui"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            if self.entity_renderer.has_gui() {
                self.ui_renderer.draw_before_models(&mut pass);
            } else {
                self.ui_renderer.draw(&mut pass);
            }
        }
        if self.entity_renderer.has_gui() {
            {
                let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("gui models"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Load,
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
                self.entity_renderer.draw_gui(&mut pass);
            }
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("ui over models"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            self.ui_renderer.draw_after_models(&mut pass);
        }
        encoder
    }

    pub fn render(&mut self, camera: &Camera) -> bool {
        profiling::scope!("render");
        if self.suspended {
            return false;
        }
        let Some(surface) = &self.surface else {
            return false;
        };
        let now = Instant::now();
        let skip_present = self
            .pacing
            .as_ref()
            .is_some_and(|pacing| !pacing.pacer.due(now));
        let (frame, suboptimal) = if skip_present {
            (None, false)
        } else {
            match surface.get_current_texture() {
                wgpu::CurrentSurfaceTexture::Success(frame) => (Some(frame), false),
                wgpu::CurrentSurfaceTexture::Suboptimal(frame) => (Some(frame), true),
                wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                    self.reconfigure();
                    return false;
                }
                _ => return false,
            }
        };
        let view = match (&frame, &self.pacing) {
            (Some(frame), _) => frame.texture.create_view(&Default::default()),
            (None, Some(pacing)) => pacing.unpresented.clone(),
            (None, None) => return false,
        };
        let encoder = self.draw_frame(camera, &view);
        let submission = self.queue.submit(Some(encoder.finish()));
        if let Some(frame) = frame {
            if std::mem::take(&mut self.capture_requested) {
                self.screenshot = self.read_frame(&frame.texture);
            }
            self.queue.present(frame);
            if let Some(pacing) = &mut self.pacing {
                pacing.pacer.presented(now);
            }
        }
        if let Some(pacing) = &mut self.pacing
            && let Some(oldest) = pacing.in_flight.push(submission)
        {
            let _ = self.device.poll(wgpu::PollType::Wait {
                submission_index: Some(oldest),
                timeout: None,
            });
        }
        if suboptimal {
            self.reconfigure();
        }
        true
    }

    pub fn capture(&mut self, camera: &Camera) -> Result<Image, RenderError> {
        let (width, height) = (self.config.width, self.config.height);
        let extent = wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        };
        let texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("capture"),
            size: extent,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: self.config.format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = texture.create_view(&Default::default());
        let mut encoder = self.draw_frame(camera, &view);
        let row = width * 4;
        let padded =
            row.div_ceil(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT) * wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
        let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("capture readback"),
            size: u64::from(padded) * u64::from(height),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        encoder.copy_texture_to_buffer(
            texture.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(padded),
                    rows_per_image: Some(height),
                },
            },
            extent,
        );
        self.queue.submit(Some(encoder.finish()));
        let slice = buffer.slice(..);
        let (sender, receiver) = std::sync::mpsc::channel();
        slice.map_async(wgpu::MapMode::Read, move |result| {
            let _ = sender.send(result);
        });
        self.device
            .poll(wgpu::PollType::wait_indefinitely())
            .map_err(|_| RenderError::Readback)?;
        receiver
            .recv()
            .map_err(|_| RenderError::Readback)?
            .map_err(|_| RenderError::Readback)?;
        let mapped = slice
            .get_mapped_range()
            .map_err(|_| RenderError::Readback)?;
        let swap = matches!(
            self.config.format,
            wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Bgra8UnormSrgb
        );
        let mut rgba = Vec::with_capacity((row * height) as usize);
        for line in mapped.chunks(padded as usize).take(height as usize) {
            for &[c0, g, c2, _] in line[..row as usize].as_chunks::<4>().0 {
                let (r, b) = if swap { (c2, c0) } else { (c0, c2) };
                rgba.extend_from_slice(&[r, g, b, 255]);
            }
        }
        drop(mapped);
        buffer.unmap();
        Ok(Image {
            width,
            height,
            rgba,
        })
    }
}

fn create_unpresented_view(
    device: &wgpu::Device,
    config: &wgpu::SurfaceConfiguration,
) -> wgpu::TextureView {
    device
        .create_texture(&wgpu::TextureDescriptor {
            label: Some("unpresented frames"),
            size: wgpu::Extent3d {
                width: config.width,
                height: config.height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: config.format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        })
        .create_view(&Default::default())
}

fn capture_pixel_bytes(format: wgpu::TextureFormat) -> Option<usize> {
    match format {
        wgpu::TextureFormat::Rgba8Unorm
        | wgpu::TextureFormat::Rgba8UnormSrgb
        | wgpu::TextureFormat::Bgra8Unorm
        | wgpu::TextureFormat::Bgra8UnormSrgb => Some(4),
        wgpu::TextureFormat::Rgba16Float => Some(8),
        _ => None,
    }
}

fn half_to_f32(bits: u16) -> f32 {
    let sign = if bits >> 15 == 1 { -1.0 } else { 1.0 };
    let exponent = i32::from((bits >> 10) & 0x1f);
    let fraction = f32::from(bits & 0x3ff);
    let magnitude = match exponent {
        0 => fraction * 2f32.powi(-24),
        31 if fraction == 0.0 => f32::INFINITY,
        31 => f32::NAN,
        _ => (1.0 + fraction / 1024.0) * 2f32.powi(exponent - 15),
    };
    sign * magnitude
}

fn capture_pixel(format: wgpu::TextureFormat, bytes: &[u8]) -> [u8; 4] {
    match format {
        wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Bgra8UnormSrgb => {
            [bytes[2], bytes[1], bytes[0], 255]
        }
        wgpu::TextureFormat::Rgba16Float => {
            let channel = |i: usize| {
                let value = half_to_f32(u16::from_le_bytes([bytes[i * 2], bytes[i * 2 + 1]]));
                (value.clamp(0.0, 1.0) * 255.0).round() as u8
            };
            [channel(0), channel(1), channel(2), 255]
        }
        _ => [bytes[0], bytes[1], bytes[2], 255],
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

#[cfg(test)]
mod tests {
    use super::*;
    use wgpu::PresentMode::{Fifo, FifoRelaxed, Immediate, Mailbox};

    #[test]
    fn no_vsync_prefers_immediate_then_mailbox_then_fifo() {
        assert_eq!(
            choose_present_mode(&[Immediate, Mailbox, Fifo, FifoRelaxed], false),
            Immediate
        );
        assert_eq!(choose_present_mode(&[Mailbox, Fifo], false), Mailbox);
        assert_eq!(choose_present_mode(&[Fifo], false), Fifo);
    }

    #[test]
    fn vsync_prefers_fifo_relaxed_then_fifo() {
        assert_eq!(
            choose_present_mode(&[Immediate, Mailbox, Fifo, FifoRelaxed], true),
            FifoRelaxed
        );
        assert_eq!(choose_present_mode(&[Mailbox, Fifo], true), Fifo);
    }

    #[test]
    fn windows_tries_dx12_first_and_the_environment_wins() {
        use wgpu::Backends;
        assert_eq!(
            preferred_backends(None, true),
            [Backends::DX12, Backends::all()]
        );
        assert_eq!(preferred_backends(None, false), [Backends::all()]);
        assert_eq!(
            preferred_backends(Some(Backends::VULKAN), true),
            [Backends::VULKAN]
        );
    }

    #[test]
    fn an_empty_list_falls_back_to_fifo() {
        assert_eq!(choose_present_mode(&[], false), Fifo);
        assert_eq!(choose_present_mode(&[], true), Fifo);
    }

    #[test]
    fn half_floats_decode() {
        assert_eq!(half_to_f32(0x0000), 0.0);
        assert_eq!(half_to_f32(0x3c00), 1.0);
        assert_eq!(half_to_f32(0x3800), 0.5);
        assert_eq!(half_to_f32(0xbc00), -1.0);
        assert!(half_to_f32(0x7c00).is_infinite());
        assert!(half_to_f32(0x7e00).is_nan());
        assert!((half_to_f32(0x0001) - 5.96e-8).abs() < 1e-9);
    }

    #[test]
    fn pixels_convert_per_format() {
        let bgra = wgpu::TextureFormat::Bgra8Unorm;
        assert_eq!(capture_pixel(bgra, &[1, 2, 3, 4]), [3, 2, 1, 255]);
        let rgba = wgpu::TextureFormat::Rgba8Unorm;
        assert_eq!(capture_pixel(rgba, &[1, 2, 3, 4]), [1, 2, 3, 255]);
        let float = wgpu::TextureFormat::Rgba16Float;
        let bytes = [0x00, 0x3c, 0x00, 0x38, 0x00, 0x00, 0x00, 0x3c];
        assert_eq!(capture_pixel(float, &bytes), [255, 128, 0, 255]);
        let overflow = [0x00, 0x7c, 0x00, 0xbc, 0x00, 0x7e, 0, 0];
        assert_eq!(capture_pixel(float, &overflow), [255, 0, 0, 255]);
        assert_eq!(capture_pixel_bytes(float), Some(8));
        assert_eq!(capture_pixel_bytes(wgpu::TextureFormat::R8Unorm), None);
    }
}
