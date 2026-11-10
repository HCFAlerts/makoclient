use std::sync::Arc;
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail};
use glam::Vec3;
use mako_assets::{BlockAtlas, MinecraftDir};
use mako_render::{Camera, Renderer, checker_atlas, mesh_sections};
use mako_world::{SectionPos, World};
use winit::application::ApplicationHandler;
use winit::dpi::PhysicalSize;
use winit::event::{DeviceEvent, DeviceId, ElementState, MouseButton, WindowEvent};
use winit::event_loop::ActiveEventLoop;
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{CursorGrabMode, Window, WindowId};

use crate::demo::{SPAWN, demo_world};
use crate::input::Input;
use crate::net::{NetSession, PlayerUpdate, Target};
use crate::sim::Sim;

const TITLE: &str = "Mako Client";
const SMOKE_FRAMES: u32 = 120;
const FLY_SPEED: f32 = 8.0;
const FAST_MULTIPLIER: f32 = 3.0;

#[derive(Debug, Clone)]
pub struct Options {
    pub smoke: bool,
    pub checker: bool,
    pub vsync: bool,
    pub connect: Option<Target>,
}

struct Gfx {
    window: Arc<Window>,
    renderer: Renderer,
}

pub struct App {
    options: Options,
    gfx: Option<Gfx>,
    world: World,
    net: Option<NetSession>,
    camera: Camera,
    sim: Sim,
    free_fly: bool,
    input: Input,
    grabbed: bool,
    last_frame: Instant,
    fps_since: Instant,
    fps_frames: u32,
    frames: u32,
    error: Option<anyhow::Error>,
}

fn load_real_atlas() -> Result<BlockAtlas> {
    Ok(MinecraftDir::locate()?.version("1.8.9")?.block_atlas()?)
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
            world: World::new(),
            net: None,
            camera: Camera::new(
                Vec3::new(-6.0, 66.0, 8.0),
                -std::f32::consts::FRAC_PI_2,
                -0.25,
            ),
            sim: Sim::new(),
            free_fly: false,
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

    fn create_gfx(&mut self, event_loop: &ActiveEventLoop) -> Result<Gfx> {
        let atlas = load_atlas(self.options.checker);
        let window = Arc::new(
            event_loop
                .create_window(
                    Window::default_attributes()
                        .with_title(TITLE)
                        .with_visible(!self.options.smoke)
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
        let mut renderer = pollster::block_on(Renderer::new(
            &instance,
            surface,
            (size.width, size.height),
            &atlas,
            self.options.vsync,
        ))?;
        if let Some(target) = &self.options.connect {
            self.net = Some(NetSession::connect(target)?);
            return Ok(Gfx { window, renderer });
        }
        self.world = demo_world();
        self.sim.spawn(SPAWN.0, SPAWN.1, SPAWN.2, SPAWN.3, SPAWN.4);
        self.sim.sync_camera(&mut self.camera);
        let world = &self.world;
        let positions: Vec<SectionPos> = world
            .columns()
            .flat_map(|(pos, column)| {
                column
                    .sections
                    .iter()
                    .enumerate()
                    .filter(|(_, section)| section.is_some())
                    .map(|(y, _)| SectionPos {
                        x: pos.x,
                        y: y as i32,
                        z: pos.z,
                    })
                    .collect::<Vec<_>>()
            })
            .collect();
        for (pos, mesh) in mesh_sections(world, &positions) {
            renderer.world_mut().update_section(pos, mesh);
        }
        Ok(Gfx { window, renderer })
    }

    fn update_network(&mut self) -> Result<()> {
        let Some(net) = &mut self.net else {
            return Ok(());
        };
        let changes = net.poll(&mut self.world)?;
        if changes.respawned {
            self.sim.deactivate();
        }
        if let Some(gamemode) = changes.gamemode {
            self.sim.set_gamemode(gamemode);
        }
        if let Some(food) = changes.food {
            self.sim.player.food_level = food;
        }
        for update in &changes.player {
            self.sim.apply(update);
        }
        if changes
            .player
            .iter()
            .any(|u| matches!(u, PlayerUpdate::Teleport(_)))
        {
            self.sim.sync_camera(&mut self.camera);
        }
        if !changes.dirty.is_empty()
            && let Some(gfx) = &mut self.gfx
        {
            profiling::scope!("remesh");
            for (pos, mesh) in mesh_sections(&self.world, &changes.dirty) {
                gfx.renderer.world_mut().update_section(pos, mesh);
            }
        }
        Ok(())
    }

    fn physics_active(&self) -> bool {
        self.sim.is_active() && !self.free_fly
    }

    fn toggle_free_fly(&mut self) {
        if self.net.is_some() || !self.sim.is_active() {
            return;
        }
        self.free_fly = !self.free_fly;
        if !self.free_fly {
            let eye = self.sim.player.eye_height();
            let feet = self.camera.position - Vec3::new(0.0, eye, 0.0);
            self.sim.place_feet_at(feet);
            self.sim.sync_camera(&mut self.camera);
        }
    }

    fn run_physics(&mut self, dt: f32) -> Result<()> {
        let input = self.input.physics();
        let net = &mut self.net;
        self.sim
            .advance(&self.world, dt, &input, |output| match net {
                Some(net) => net.send_tick(output),
                None => Ok(()),
            })?;
        self.sim.sync_camera(&mut self.camera);
        Ok(())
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

        if let Err(error) = self.update_network() {
            self.error = Some(error);
            event_loop.exit();
            return;
        }

        if self.physics_active() {
            if let Err(error) = self.run_physics(dt) {
                self.error = Some(error);
                event_loop.exit();
                return;
            }
        } else if !self.sim.is_active() || self.free_fly {
            let speed = if self.input.fast() {
                FLY_SPEED * FAST_MULTIPLIER
            } else {
                FLY_SPEED
            };
            self.camera.translate(self.input.movement(), dt, speed);
        }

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
                    } else if code == KeyCode::KeyF && pressed && !event.repeat {
                        self.toggle_free_fly();
                    } else if code == KeyCode::KeyG && pressed && !event.repeat {
                        let flying = self.sim.player.abilities.flying;
                        self.sim.player.set_flying(!flying);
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
            if self.physics_active() {
                self.sim.player.turn(delta.0, delta.1);
                self.sim.sync_angles(&mut self.camera);
            } else {
                self.camera.rotate(delta.0 as f32, delta.1 as f32);
            }
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        if self.options.smoke {
            self.redraw(event_loop);
        } else if let Some(gfx) = &self.gfx {
            gfx.window.request_redraw();
        }
    }
}
