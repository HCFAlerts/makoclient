use std::sync::Arc;
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail};
use glam::Vec3;
use mako_assets::{BlockAtlas, MinecraftDir};
use mako_render::{Camera, Renderer, build_mesh, checker_atlas, demo_world};
use winit::application::ApplicationHandler;
use winit::dpi::PhysicalSize;
use winit::event::{DeviceEvent, DeviceId, ElementState, MouseButton, WindowEvent};
use winit::event_loop::ActiveEventLoop;
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{CursorGrabMode, Window, WindowId};

use crate::input::Input;

const TITLE: &str = "Mako Client";
const SMOKE_FRAMES: u32 = 120;
const FLY_SPEED: f32 = 8.0;
const FAST_MULTIPLIER: f32 = 3.0;

#[derive(Debug, Clone, Copy)]
pub struct Options {
    pub smoke: bool,
    pub checker: bool,
    pub vsync: bool,
}

struct Gfx {
    window: Arc<Window>,
    renderer: Renderer,
}

pub struct App {
    options: Options,
    gfx: Option<Gfx>,
    camera: Camera,
    input: Input,
    grabbed: bool,
    last_frame: Instant,
    fps_since: Instant,
    fps_frames: u32,
    frames: u32,
    error: Option<anyhow::Error>,
}

fn load_real_atlas() -> Result<BlockAtlas> {
    let atlas = MinecraftDir::locate()?.version("1.8.9")?.block_atlas()?;
    build_mesh(&demo_world(), &atlas.tiles)?;
    Ok(atlas)
}

fn load_atlas(checker: bool) -> BlockAtlas {
    if checker {
        return checker_atlas();
    }
    match load_real_atlas() {
        Ok(atlas) => atlas,
        Err(error) => {
            log::warn!("cannot load Minecraft 1.8.9 textures, using checker atlas: {error}");
            checker_atlas()
        }
    }
}

impl App {
    pub fn new(options: Options) -> Self {
        let now = Instant::now();
        Self {
            options,
            gfx: None,
            camera: Camera::new(Vec3::new(4.5, 3.6, 13.0), 0.0, -0.2),
            input: Input::default(),
            grabbed: false,
            last_frame: now,
            fps_since: now,
            fps_frames: 0,
            frames: 0,
            error: None,
        }
    }

    pub fn finish(self) -> Result<()> {
        if let Some(error) = self.error {
            return Err(error);
        }
        if self.options.smoke {
            if self.frames < SMOKE_FRAMES {
                bail!("smoke test ended after {} frames", self.frames);
            }
            println!("smoke ok: {} frames", self.frames);
        }
        Ok(())
    }

    fn create_gfx(&self, event_loop: &ActiveEventLoop) -> Result<Gfx> {
        let atlas = load_atlas(self.options.checker);
        let window = Arc::new(
            event_loop
                .create_window(
                    Window::default_attributes()
                        .with_title(TITLE)
                        .with_inner_size(PhysicalSize::new(1280, 720)),
                )
                .context("cannot create window")?,
        );
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_with_display_handle(
            Box::new(window.clone()),
        ));
        let surface = instance
            .create_surface(window.clone())
            .context("cannot create surface")?;
        let size = window.inner_size();
        let renderer = pollster::block_on(Renderer::new(
            &instance,
            surface,
            (size.width, size.height),
            &atlas,
            self.options.vsync,
        ))?;
        Ok(Gfx { window, renderer })
    }

    fn set_grab(&mut self, grab: bool) {
        let Some(gfx) = &self.gfx else { return };
        if grab {
            let result = gfx
                .window
                .set_cursor_grab(CursorGrabMode::Locked)
                .or_else(|_| gfx.window.set_cursor_grab(CursorGrabMode::Confined));
            match result {
                Ok(()) => {
                    gfx.window.set_cursor_visible(false);
                    self.grabbed = true;
                }
                Err(error) => log::warn!("cannot grab cursor: {error}"),
            }
        } else {
            if let Err(error) = gfx.window.set_cursor_grab(CursorGrabMode::None) {
                log::warn!("cannot release cursor: {error}");
            }
            gfx.window.set_cursor_visible(true);
            self.grabbed = false;
            self.input.clear();
        }
    }

    fn redraw(&mut self, event_loop: &ActiveEventLoop) {
        profiling::finish_frame!();
        profiling::scope!("frame");
        let now = Instant::now();
        let dt = now.duration_since(self.last_frame).as_secs_f32().min(0.1);
        self.last_frame = now;

        let speed = if self.input.fast() {
            FLY_SPEED * FAST_MULTIPLIER
        } else {
            FLY_SPEED
        };
        self.camera.translate(self.input.movement(), dt, speed);

        let Some(gfx) = &mut self.gfx else { return };
        if !gfx.renderer.render(&self.camera) {
            return;
        }
        self.frames += 1;
        self.fps_frames += 1;
        let elapsed = now.duration_since(self.fps_since);
        if elapsed >= Duration::from_secs(1) {
            let fps = self.fps_frames as f32 / elapsed.as_secs_f32();
            gfx.window
                .set_title(&format!("{TITLE} - {} FPS", fps.round() as u32));
            self.fps_since = now;
            self.fps_frames = 0;
        }
        if self.options.smoke && self.frames >= SMOKE_FRAMES {
            event_loop.exit();
        }
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.gfx.is_some() {
            return;
        }
        match self.create_gfx(event_loop) {
            Ok(gfx) => {
                self.gfx = Some(gfx);
                self.last_frame = Instant::now();
                self.fps_since = self.last_frame;
            }
            Err(error) => {
                self.error = Some(error);
                event_loop.exit();
            }
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(size) => {
                if let Some(gfx) = &mut self.gfx {
                    gfx.renderer.resize(size.width, size.height);
                }
            }
            WindowEvent::Focused(false) => self.set_grab(false),
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button: MouseButton::Left,
                ..
            } if !self.grabbed => self.set_grab(true),
            WindowEvent::KeyboardInput { event, .. } => {
                if let PhysicalKey::Code(code) = event.physical_key {
                    let pressed = event.state == ElementState::Pressed;
                    if code == KeyCode::Escape && pressed {
                        self.set_grab(false);
                    } else {
                        self.input.set(code, pressed);
                    }
                }
            }
            WindowEvent::RedrawRequested => self.redraw(event_loop),
            _ => {}
        }
    }

    fn device_event(&mut self, _: &ActiveEventLoop, _: DeviceId, event: DeviceEvent) {
        if let DeviceEvent::MouseMotion { delta } = event
            && self.grabbed
        {
            self.camera.rotate(delta.0 as f32, delta.1 as f32);
        }
    }

    fn about_to_wait(&mut self, _: &ActiveEventLoop) {
        if let Some(gfx) = &self.gfx {
            gfx.window.request_redraw();
        }
    }
}
