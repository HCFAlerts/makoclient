use std::collections::HashMap;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail};
use glam::Vec3;
use mako_assets::{BlockAtlas, MinecraftDir};
use mako_audio::{MusicContext, Volumes};
use mako_inventory::Key;
use mako_physics::{
    Aabb, ClickAction, ClickEnv, ClickInput, Clicker, Target as AttackTarget, entity_box, pick,
};
use mako_render::sections_affected_by;
use mako_render::{
    Boxes, Camera, EntityMesh, MeshQueue, PlayerInstance, PlayerPose, Renderer, checker_atlas,
    mesh_sections, name_tag_anchor, rgba,
};
use mako_world::{Entities, EntityKind, SectionPos, SkinModel, World};
use winit::application::ApplicationHandler;
use winit::dpi::PhysicalSize;
use winit::event::{
    DeviceEvent, DeviceId, ElementState, MouseButton, MouseScrollDelta, WindowEvent,
};
use winit::event_loop::ActiveEventLoop;
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{CursorGrabMode, Window, WindowId};

use crate::animation::Animator;
use crate::chat::{self, Translations};
use crate::containers::ContainerUi;
use crate::demo::{SPAWN, demo_world, section_positions};
use crate::font::BitmapFont;
use crate::hud::{Hud, HudInfo, MenuAction, Screen, gui_scale};
use crate::input::Input;
use crate::items::ItemIcons;
use crate::menu::{Menu, MenuEvent, Page, config_dir};
use crate::net::{NetSession, PlayerUpdate, Target};
use crate::options::{OptionsEvent, SoundOptions};
use crate::settings::Settings;
use crate::sim::{Phase, Sim};
use crate::sound::Sounds;

const TITLE: &str = "Mako Client";
const SMOKE_FRAMES: u32 = 120;
const FLY_SPEED: f32 = 8.0;
const FAST_MULTIPLIER: f32 = 3.0;
const ENTITY_SMOOTHING: f32 = 18.0;
const ENTITY_SNAP_DISTANCE: f32 = 8.0;
const PLAYER_WIDTH: f32 = 0.6;
const PLAYER_HEIGHT: f32 = 1.8;
const PLAYER_BORDER: f32 = 0.1;
const NAME_TAG_RANGE: f32 = 64.0;
const SNEAKING_NAME_TAG_RANGE: f32 = 32.0;

#[derive(Debug, Clone)]
pub struct Options {
    pub smoke: bool,
    pub checker: bool,
    pub vsync: bool,
    pub connect: Option<Target>,
    pub name: String,
}

struct Gfx {
    window: Arc<Window>,
    renderer: Renderer,
}

const MESH_BUDGET: std::time::Duration = std::time::Duration::from_millis(2);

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
    clicker: Clicker,
    clicks: u32,
    attack_held: bool,
    use_clicks: u32,
    use_held: bool,
    blockers: Vec<Aabb>,
    click_actions: Vec<ClickAction>,
    pick_boxes: Vec<Aabb>,
    broken: Vec<SectionPos>,
    mesh_queue: MeshQueue,
    #[cfg(feature = "frame-log")]
    frame_log: Option<crate::framelog::FrameLog>,
    hud: Hud,
    font: BitmapFont,
    containers: ContainerUi,
    container_shown: bool,
    item_icons: Arc<ItemIcons>,
    menu: Menu,
    in_game: bool,
    connecting: Option<Receiver<Result<NetSession>>>,
    server: Option<String>,
    lang: Arc<Translations>,
    entity_view: HashMap<i32, Vec3>,
    animator: Animator,
    skins_loaded: bool,
    health: Option<f32>,
    experience: Option<(f32, i32)>,
    gamemode: u8,
    fps: u32,
    last_frame: Instant,
    fps_since: Instant,
    fps_frames: u32,
    frames: u32,
    error: Option<anyhow::Error>,
    settings: Settings,
    sounds: Sounds,
    sound_options: SoundOptions,
    music_context: Option<MusicContext>,
}

fn settings_path() -> Option<std::path::PathBuf> {
    config_dir().map(|dir| dir.join("settings.json"))
}

fn load_real_atlas() -> Result<BlockAtlas> {
    Ok(MinecraftDir::locate()?.version("1.8.9")?.block_atlas()?)
}

pub fn load_translations() -> Translations {
    let read = || -> Result<Vec<u8>> {
        Ok(MinecraftDir::locate()?
            .version("1.8.9")?
            .read("assets/minecraft/lang/en_US.lang")?)
    };
    match read() {
        Ok(bytes) => Translations::parse(&String::from_utf8_lossy(&bytes)),
        Err(error) => {
            log::warn!("cannot load 1.8.9 translations, chat shows raw keys: {error}");
            Translations::default()
        }
    }
}

pub fn load_gui_atlas() -> Option<(Vec<u8>, ItemIcons)> {
    let load = || -> Result<(Vec<u8>, ItemIcons)> {
        let mut jar = MinecraftDir::locate()?.version("1.8.9")?;
        let atlas = jar.gui_atlas()?;
        let models = jar.item_models(&atlas.icons);
        log::info!(
            "loaded {} item icons and {} item models",
            atlas.icons.len(),
            models.len()
        );
        let icons = ItemIcons::new(models, &atlas);
        Ok((atlas.image.rgba, icons))
    };
    match load() {
        Ok(loaded) => Some(loaded),
        Err(error) => {
            log::warn!("cannot load 1.8.9 GUI textures, HUD sprites are hidden: {error}");
            None
        }
    }
}

fn load_skins(renderer: &Renderer) -> bool {
    let load = || -> Result<_> { Ok(MinecraftDir::locate()?.version("1.8.9")?.default_skins()?) };
    match load() {
        Ok((steve, alex)) => renderer.set_player_skins(&steve, &alex),
        Err(error) => {
            log::warn!("cannot load 1.8.9 player skins, players are drawn untextured: {error}");
            false
        }
    }
}

pub fn load_atlas(checker: bool) -> BlockAtlas {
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
        let settings = Settings::load(settings_path().as_deref());
        let volumes = Arc::new(Volumes::default());
        settings.apply_sound(&volumes);
        let sounds = Sounds::new(volumes, !options.smoke);
        Self {
            options: options.clone(),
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
            clicker: Clicker::default(),
            clicks: 0,
            attack_held: false,
            use_clicks: 0,
            use_held: false,
            blockers: Vec::new(),
            click_actions: Vec::new(),
            pick_boxes: Vec::new(),
            broken: Vec::new(),
            mesh_queue: MeshQueue::default(),
            #[cfg(feature = "frame-log")]
            frame_log: crate::framelog::FrameLog::from_env(),
            hud: Hud::new(BitmapFont::from_atlas(&[])),
            font: BitmapFont::from_atlas(&[]),
            containers: ContainerUi::new(),
            container_shown: false,
            item_icons: Arc::default(),
            menu: Menu::new(&options.name),
            in_game: false,
            connecting: None,
            server: None,
            lang: Arc::new(Translations::default()),
            entity_view: HashMap::new(),
            animator: Animator::default(),
            skins_loaded: false,
            health: None,
            experience: None,
            gamemode: 0,
            fps: 0,
            last_frame: now,
            fps_since: now,
            fps_frames: 0,
            frames: 0,
            error: None,
            settings,
            sounds,
            sound_options: SoundOptions::default(),
            music_context: None,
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
        self.lang = Arc::new(load_translations());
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
        let renderer = pollster::block_on(Renderer::new(
            &instance,
            surface,
            (size.width, size.height),
            &atlas,
            self.options.vsync,
            refresh_millihertz(&window),
        ))?;
        let info = renderer.adapter_info();
        log::info!(
            "graphics adapter: {} ({:?}, {:?}, driver {} {})",
            info.name,
            info.backend,
            info.device_type,
            info.driver,
            info.driver_info
        );
        if let Some((gui, icons)) = load_gui_atlas() {
            renderer.set_gui_atlas(&gui);
            self.font = BitmapFont::from_atlas(&gui);
            self.item_icons = Arc::new(icons);
            self.hud = self.new_hud();
        }
        self.skins_loaded = load_skins(&renderer);
        if let Some(target) = self.options.connect.clone() {
            self.menu.page = Page::Connecting {
                target: format!("{}:{}", target.host, target.port),
            };
            self.start_connect(target);
        }
        Ok(Gfx { window, renderer })
    }

    fn start_connect(&mut self, target: Target) {
        let (sender, receiver) = channel();
        self.server = Some(format!("{}:{}", target.host, target.port));
        std::thread::spawn(move || {
            let _ = sender.send(NetSession::connect(&target));
        });
        self.connecting = Some(receiver);
    }

    fn poll_connect(&mut self) {
        let Some(receiver) = &self.connecting else {
            return;
        };
        match receiver.try_recv() {
            Ok(Ok(net)) => {
                self.connecting = None;
                self.net = Some(net);
                self.enter_game();
            }
            Ok(Err(error)) => {
                self.connecting = None;
                self.menu.page = Page::Disconnected {
                    reason: format!("{error:#}"),
                };
            }
            Err(TryRecvError::Empty) => {}
            Err(TryRecvError::Disconnected) => {
                self.connecting = None;
                self.menu.page = Page::Disconnected {
                    reason: "Connection attempt failed".into(),
                };
            }
        }
    }

    fn new_hud(&self) -> Hud {
        let mut hud = Hud::new(self.font.clone());
        hud.items = self.item_icons.clone();
        hud
    }

    fn enter_game(&mut self) {
        self.in_game = true;
        self.hud = self.new_hud();
        self.health = None;
        self.experience = None;
        self.gamemode = 0;
        self.containers.reset();
        self.container_shown = false;
        self.open_screen(Screen::Playing);
    }

    fn enter_demo(&mut self) {
        self.reset_world();
        self.server = None;
        self.world = demo_world();
        self.sim.spawn(SPAWN.0, SPAWN.1, SPAWN.2, SPAWN.3, SPAWN.4);
        self.sim.sync_camera(&mut self.camera);
        if let Some(gfx) = &mut self.gfx {
            let positions = section_positions(&self.world);
            for (pos, mesh) in mesh_sections(&self.world, &positions) {
                gfx.renderer.world_mut().update_section(pos, mesh);
            }
        }
        self.enter_game();
    }

    fn reset_world(&mut self) {
        self.net = None;
        self.containers.reset();
        self.container_shown = false;
        self.world = World::new();
        self.mesh_queue.clear();
        self.sim = Sim::new();
        self.clicker = Clicker::default();
        self.free_fly = false;
        self.entity_view.clear();
        self.animator.clear();
        self.sounds.reset();
        if let Some(gfx) = &mut self.gfx {
            gfx.renderer.world_mut().clear();
            gfx.renderer.boxes_mut().clear();
            gfx.renderer.entities_mut().clear();
        }
    }

    fn leave_game(&mut self, page: Page) {
        let was_online = self.net.is_some();
        self.reset_world();
        self.in_game = false;
        self.hud.screen = Screen::Playing;
        self.set_grab(false);
        match page {
            Page::Servers { .. } if was_online => self.menu.open_servers(&self.lang),
            Page::Servers { .. } => self.menu.page = Page::Title,
            other => self.menu.page = other,
        }
    }

    fn menu_event(&mut self, event: MenuEvent, event_loop: &ActiveEventLoop) {
        match event {
            MenuEvent::Connect(target) => self.start_connect(target),
            MenuEvent::Demo => self.enter_demo(),
            MenuEvent::Quit => event_loop.exit(),
            MenuEvent::CancelConnect => self.connecting = None,
            MenuEvent::Options => self.sound_options.open(),
        }
    }

    fn update_network(&mut self) -> Result<()> {
        let Some(net) = &mut self.net else {
            return Ok(());
        };
        let mut changes = net.poll(&mut self.world)?;
        let replies = self.containers.apply(
            &mut self.world.inventory,
            std::mem::take(&mut changes.windows),
            &self.lang,
        );
        if let Err(error) = net.send_packets(replies) {
            log::warn!("{error:#}");
        }
        self.animator.track(&self.world.entities);
        for &(id, event) in &changes.entity_events {
            self.animator.event(id, event);
        }
        if changes.respawned {
            self.sim.deactivate();
        }
        if changes.finished_use {
            self.clicker.finish_use();
        }
        if let Some(gamemode) = changes.gamemode {
            self.gamemode = gamemode & 7;
            self.containers.set_creative(self.gamemode == 1);
            self.sim.set_gamemode(gamemode);
        }
        if let Some(experience) = changes.experience {
            self.experience = Some(experience);
        }
        if let Some(food) = changes.food {
            self.sim.player.food_level = food;
        }
        if let Some(health) = changes.health {
            self.health = Some(health);
        }
        let now = Instant::now();
        let own = self.own_position();
        for sound in &changes.sounds {
            self.sounds.net(sound, own);
        }
        for json in &changes.chat {
            self.hud.push_chat(chat::parse(json, &self.lang), now);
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
        self.mesh_queue.push(&changes.dirty);
        self.sync_container_grab();
        Ok(())
    }

    fn sync_container_grab(&mut self) {
        let open = self.containers.is_open();
        if open == self.container_shown {
            return;
        }
        self.container_shown = open;
        if open {
            self.set_grab(false);
        } else if self.hud.screen == Screen::Playing && self.in_game {
            self.set_grab(true);
        }
    }

    fn send_window_packets(&mut self, packets: Vec<mako_protocol::play::ClientPacket>) {
        if let Some(net) = &mut self.net
            && let Err(error) = net.send_packets(packets)
        {
            log::warn!("{error:#}");
        }
        self.sync_container_grab();
    }

    fn container_event(&mut self, event: &WindowEvent) -> bool {
        match event {
            WindowEvent::CursorMoved { position, .. } => {
                if let Some(gfx) = &self.gfx {
                    let (width, height) = gfx.renderer.size();
                    let scale = f64::from(gui_scale(width, height));
                    self.containers
                        .mouse_moved((position.x / scale) as f32, (position.y / scale) as f32);
                    self.containers.drag(&self.world.inventory);
                }
                false
            }
            WindowEvent::MouseInput { state, button, .. } => {
                let code = match button {
                    MouseButton::Left => 0,
                    MouseButton::Right => 1,
                    MouseButton::Middle => 2,
                    _ => return true,
                };
                let packets = self.containers.mouse_button(
                    &mut self.world.inventory,
                    code,
                    *state == ElementState::Pressed,
                );
                self.send_window_packets(packets);
                true
            }
            WindowEvent::MouseWheel { .. } => true,
            WindowEvent::KeyboardInput { event, .. } => {
                let PhysicalKey::Code(code) = event.physical_key else {
                    return true;
                };
                let pressed = event.state == ElementState::Pressed;
                match code {
                    KeyCode::ShiftLeft | KeyCode::ShiftRight => self.containers.set_shift(pressed),
                    KeyCode::ControlLeft | KeyCode::ControlRight => {
                        self.containers.set_ctrl(pressed);
                    }
                    _ => {}
                }
                if !pressed || event.repeat {
                    return true;
                }
                let key = match code {
                    KeyCode::Escape => Key::Escape,
                    KeyCode::KeyE => Key::Inventory,
                    KeyCode::KeyQ => Key::Drop,
                    KeyCode::Digit1 => Key::Hotbar(0),
                    KeyCode::Digit2 => Key::Hotbar(1),
                    KeyCode::Digit3 => Key::Hotbar(2),
                    KeyCode::Digit4 => Key::Hotbar(3),
                    KeyCode::Digit5 => Key::Hotbar(4),
                    KeyCode::Digit6 => Key::Hotbar(5),
                    KeyCode::Digit7 => Key::Hotbar(6),
                    KeyCode::Digit8 => Key::Hotbar(7),
                    KeyCode::Digit9 => Key::Hotbar(8),
                    _ => Key::Other,
                };
                let packets = self.containers.key(&mut self.world.inventory, key);
                self.send_window_packets(packets);
                true
            }
            _ => false,
        }
    }

    fn open_container(&mut self) {
        let packets = self.containers.open_inventory();
        self.send_window_packets(packets);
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
        let clicker = &mut self.clicker;
        let clicks = &mut self.clicks;
        let use_clicks = &mut self.use_clicks;
        let blockers = &mut self.blockers;
        let use_held = self.use_held;
        let actions = &mut self.click_actions;
        let pick_boxes = &mut self.pick_boxes;
        let broken = &mut self.broken;
        let held = self.attack_held;
        let creative = self.gamemode == 1;
        let spectator = self.gamemode == 3;
        let sounds = &mut self.sounds;
        let online = net.is_some();
        self.sim
            .advance(&mut self.world, dt, &input, |phase| match phase {
                Phase::Before(player, world, tick_input) => {
                    sounds.begin_tick(player);
                    let pending = std::mem::take(clicks);
                    let pending_use = std::mem::take(use_clicks);
                    if let Some(slot) = clicker.sync_slot(world.inventory.selected())
                        && let Some(net) = net
                    {
                        net.send_held_slot(slot)?;
                    }
                    if spectator {
                        return Ok(());
                    }
                    let picked = pick(
                        world,
                        player.eye_position(),
                        player.head_yaw,
                        player.pitch,
                        creative,
                        attack_targets(&world.entities),
                        pick_boxes,
                    );
                    blockers.clear();
                    blockers.extend(attack_targets(&world.entities).map(|target| target.bb));
                    let env = ClickEnv {
                        creative,
                        on_ground: player.on_ground,
                        eye: player.eye_position(),
                        food: player.food_level,
                        player_box: player.bb,
                        blockers,
                    };
                    actions.clear();
                    let click_input = ClickInput {
                        clicks: pending,
                        held,
                        use_clicks: pending_use,
                        use_held,
                    };
                    clicker.tick(world, &picked, click_input, &env, actions);
                    tick_input.using_item = clicker.is_using();
                    let own = [player.x, player.y, player.z];
                    for sound in clicker.drain_sounds() {
                        sounds.clicker(sound, own, online);
                    }
                    for action in actions.drain(..) {
                        match action {
                            ClickAction::Swing => {
                                if let Some(net) = net {
                                    net.send_swing()?;
                                }
                            }
                            ClickAction::Attack { id, player: other } => {
                                if let Some(net) = net {
                                    net.send_attack(id)?;
                                }
                                player.attack(other);
                            }
                            ClickAction::Dig {
                                status,
                                block,
                                face,
                            } => {
                                if let Some(net) = net {
                                    net.send_dig(status, block, face)?;
                                }
                            }
                            ClickAction::Changed { block: [x, y, z] } => {
                                sections_affected_by(x, y, z, broken);
                            }
                            ClickAction::InteractAt { id, hit } => {
                                if let Some(net) = net {
                                    net.send_interact(id, Some(hit))?;
                                }
                            }
                            ClickAction::Interact { id } => {
                                if let Some(net) = net {
                                    net.send_interact(id, None)?;
                                }
                            }
                            ClickAction::UseOnBlock {
                                block,
                                face,
                                cursor,
                                stack,
                            } => {
                                if let Some(net) = net {
                                    net.send_use_on_block(block, face, cursor, stack)?;
                                }
                            }
                            ClickAction::UseItem { stack } => {
                                if let Some(net) = net {
                                    net.send_use_item(stack)?;
                                }
                            }
                            ClickAction::ReleaseUse => {
                                if let Some(net) = net {
                                    net.send_release_use()?;
                                }
                            }
                        }
                    }
                    Ok(())
                }
                Phase::After(output, player, world) => {
                    sounds.end_tick(player, world);
                    match net {
                        Some(net) => net.send_tick(output),
                        None => Ok(()),
                    }
                }
            })?;
        if !self.broken.is_empty() {
            self.broken.sort_unstable_by_key(|p| (p.x, p.z, p.y));
            self.broken.dedup();
            if let Some(gfx) = &mut self.gfx {
                for (pos, mesh) in mesh_sections(&self.world, &self.broken) {
                    gfx.renderer.world_mut().update_section(pos, mesh);
                }
            }
            self.broken.clear();
        }
        self.sim.sync_camera(&mut self.camera);
        Ok(())
    }

    fn own_position(&self) -> [f64; 3] {
        if self.sim.is_active() {
            [self.sim.player.x, self.sim.player.y, self.sim.player.z]
        } else {
            self.camera.position.to_array().map(f64::from)
        }
    }

    fn update_audio(&mut self) {
        let yaw = (std::f32::consts::PI - self.camera.yaw).to_degrees();
        self.sounds.set_listener(self.camera.position, yaw);
        let context = if !self.in_game {
            Some(MusicContext::Menu)
        } else if self.gamemode == 1 {
            Some(MusicContext::Creative)
        } else {
            Some(MusicContext::Game)
        };
        if context != self.music_context {
            self.music_context = context;
            self.sounds.set_music(context);
        }
    }

    fn save_settings(&mut self) {
        self.settings.capture_sound(self.sounds.volumes());
        if let Err(error) = self.settings.save(settings_path().as_deref()) {
            log::warn!("cannot save settings: {error}");
        }
    }

    fn options_event(&mut self, event: &WindowEvent) -> bool {
        let Some(gfx) = &mut self.gfx else {
            return false;
        };
        let (width, height) = gfx.renderer.size();
        let scale = gui_scale(width, height);
        let size = gfx.renderer.ui_mut().size();
        let outcome = match event {
            WindowEvent::CursorMoved { position, .. } => {
                let (x, y) = (position.x as f32 / scale, position.y as f32 / scale);
                self.hud.set_cursor(x, y);
                self.menu.set_cursor(x, y);
                self.sound_options
                    .set_cursor(x, y, size, self.sounds.volumes());
                OptionsEvent::None
            }
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button: MouseButton::Left,
                ..
            } => {
                let outcome = self.sound_options.press(size, self.sounds.volumes());
                if outcome != OptionsEvent::None {
                    self.sounds.ui_click();
                }
                outcome
            }
            WindowEvent::MouseInput {
                state: ElementState::Released,
                button: MouseButton::Left,
                ..
            } => self.sound_options.release(),
            WindowEvent::KeyboardInput { event, .. } => {
                if event.state == ElementState::Pressed
                    && event.physical_key == PhysicalKey::Code(KeyCode::Escape)
                {
                    self.sound_options.close()
                } else {
                    OptionsEvent::None
                }
            }
            _ => return false,
        };
        if outcome != OptionsEvent::None {
            self.save_settings();
        }
        true
    }

    fn open_screen(&mut self, screen: Screen) {
        let playing = screen == Screen::Playing;
        self.hud.screen = screen;
        self.set_grab(playing);
    }

    fn menu_action(&mut self, action: MenuAction, event_loop: &ActiveEventLoop) {
        match action {
            MenuAction::Resume => self.open_screen(Screen::Playing),
            MenuAction::Options => self.sound_options.open(),
            MenuAction::Quit => {
                let _ = event_loop;
                self.leave_game(Page::Servers { selected: None });
            }
        }
    }

    fn send_chat(&mut self, text: &str) {
        if let Some(net) = &mut self.net
            && let Err(error) = net.send_chat(text)
        {
            log::warn!("{error:#}");
        }
    }

    fn push_entities(&mut self, boxes: &mut Boxes, dt: f32) {
        boxes.clear();
        let k = 1.0 - (-dt * ENTITY_SMOOTHING).exp();
        let entities = &self.world.entities;
        self.entity_view.retain(|id, _| entities.get(*id).is_some());
        for (id, entity) in entities.iter() {
            if matches!(entity.kind, EntityKind::Player { .. }) {
                continue;
            }
            let (x, y, z) = entity.pos.to_blocks();
            let target = Vec3::new(x as f32, y as f32, z as f32);
            let view = self.entity_view.entry(*id).or_insert(target);
            if view.distance(target) > ENTITY_SNAP_DISTANCE {
                *view = target;
            } else {
                *view += (target - *view) * k;
            }
            let (width, height, color) = match entity.kind {
                EntityKind::Player { .. } | EntityKind::Mob { .. } => {
                    (0.6, 1.8, rgba(0xe5484d, 1.0))
                }
                EntityKind::Object { .. } => (0.5, 0.5, rgba(0x8a97a8, 1.0)),
            };
            let half = width / 2.0;
            boxes.push(
                *view - Vec3::new(half, 0.0, half),
                *view + Vec3::new(half, height, half),
                color,
            );
        }
    }

    fn push_players(&self, mesh: &mut EntityMesh) {
        mesh.clear();
        let t = self.animator.partial();
        let viewer = if self.sim.is_active() {
            let p = &self.sim.player;
            Vec3::new(p.x as f32, p.y as f32, p.z as f32)
        } else {
            self.camera.position
        };
        let forward = self.camera.forward();
        let right = forward.cross(Vec3::Y).normalize_or_zero();
        let up = right.cross(forward).normalize_or_zero();
        for (id, entity) in self.world.entities.iter() {
            let EntityKind::Player { uuid } = entity.kind else {
                continue;
            };
            if entity.is_invisible() {
                continue;
            }
            let Some(motion) = self.animator.get(*id) else {
                continue;
            };
            let sample = motion.sample(t);
            let sneaking = entity.is_sneaking();
            let info = self.world.players.get(uuid);
            mesh.player(&PlayerInstance {
                position: sample.position,
                body_yaw: sample.body_yaw,
                pose: PlayerPose {
                    head_yaw: sample.head_yaw,
                    head_pitch: sample.pitch,
                    limb_swing: sample.limb_swing,
                    limb_amount: sample.limb_amount,
                    age: sample.age,
                    swing: sample.swing,
                    sneaking,
                },
                model: info.map_or(SkinModel::default_for(uuid), |i| i.skin_model()),
                textured: self.skins_loaded,
                hurt: sample.hurt,
            });
            let Some(info) = info else {
                continue;
            };
            let range = if sneaking {
                SNEAKING_NAME_TAG_RANGE
            } else {
                NAME_TAG_RANGE
            };
            if sample.position.distance_squared(viewer) < range * range {
                mesh.label(
                    name_tag_anchor(sample.position, sneaking),
                    right,
                    up,
                    self.font.width(&info.name),
                    self.font.glyph_positions(&info.name),
                    sneaking,
                );
            }
        }
    }

    fn select_slot(&mut self, slot: u8) {
        self.world.inventory.select(slot);
    }

    fn hud_info(&self) -> HudInfo {
        let player = &self.sim.player;
        let active = self.sim.is_active();
        HudInfo {
            fps: self.fps,
            position: active.then_some((player.x, player.y, player.z)),
            yaw: player.yaw,
            pitch: player.pitch,
            chunks: self.world.columns().count(),
            entities: self.world.entities.len(),
            health: self.net.as_ref().and(self.health),
            experience: self.net.as_ref().and(self.experience),
            survival: self.net.is_some() && (self.gamemode == 0 || self.gamemode == 2),
            food: self.net.as_ref().map(|_| player.food_level),
            server: self.net.as_ref().and(self.server.clone()),
            flying: player.abilities.flying,
        }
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
            self.clicks = 0;
            self.attack_held = false;
            self.use_clicks = 0;
            self.use_held = false;
            self.input.clear();
        }
    }

    fn redraw(&mut self, event_loop: &ActiveEventLoop) {
        profiling::finish_frame!();
        profiling::scope!("frame");
        let now = Instant::now();
        let dt = now.duration_since(self.last_frame).as_secs_f32().min(0.1);
        self.last_frame = now;

        if self.in_game {
            if let Err(error) = self.update_network() {
                let reason = format!("{error:#}");
                let reason = reason
                    .strip_prefix("disconnected: ")
                    .unwrap_or(&reason)
                    .to_string();
                let reason = chat::plain(&chat::parse(&reason, &self.lang));
                log::info!("disconnected: {reason}");
                self.leave_game(Page::Disconnected { reason });
            }
        } else {
            self.menu.poll();
            self.poll_connect();
        }

        if self.in_game && self.physics_active() {
            if let Err(error) = self.run_physics(dt) {
                self.leave_game(Page::Disconnected {
                    reason: format!("{error:#}"),
                });
            }
        } else if self.in_game && (!self.sim.is_active() || self.free_fly) {
            let speed = if self.input.fast() {
                FLY_SPEED * FAST_MULTIPLIER
            } else {
                FLY_SPEED
            };
            self.camera.translate(self.input.movement(), dt, speed);
        }

        self.update_audio();
        let info = self.hud_info();
        let (mut boxes, mut figures) = match &mut self.gfx {
            Some(gfx) => (
                std::mem::take(gfx.renderer.boxes_mut()),
                std::mem::take(gfx.renderer.entities_mut()),
            ),
            None => return,
        };
        self.animator.advance(dt, &self.world.entities);
        self.push_entities(&mut boxes, dt);
        self.push_players(&mut figures);
        let Some(gfx) = &mut self.gfx else { return };
        *gfx.renderer.boxes_mut() = boxes;
        *gfx.renderer.entities_mut() = figures;
        let (width, height) = gfx.renderer.size();
        let ui = gfx.renderer.ui_mut();
        ui.begin(width, height, gui_scale(width, height));
        #[cfg(feature = "frame-log")]
        let draw_hud = self.frame_log.is_none();
        #[cfg(not(feature = "frame-log"))]
        let draw_hud = true;
        if self.in_game {
            if draw_hud {
                self.hud.draw(ui, &info, &self.world.inventory, now);
                self.containers.draw(
                    ui,
                    &self.font,
                    &self.world.inventory,
                    &self.item_icons,
                    &self.lang,
                );
            }
        } else {
            self.menu.draw(ui, &self.font, now);
        }
        self.sound_options
            .draw(ui, &self.font, self.sounds.volumes(), self.in_game);
        self.mesh_queue.pump(
            &self.world,
            gfx.renderer.world_mut(),
            self.camera.position,
            MESH_BUDGET,
        );
        if !gfx.renderer.render(&self.camera) {
            return;
        }
        self.frames += 1;
        self.fps_frames += 1;
        #[cfg(feature = "frame-log")]
        if let Some(log) = &mut self.frame_log {
            let chunks = self.net.as_ref().map_or(0, |n| n.stats().chunks_loaded);
            if log.frame(now, chunks, self.mesh_queue.is_empty()) {
                event_loop.exit();
            }
        }
        let elapsed = now.duration_since(self.fps_since);
        if elapsed >= Duration::from_secs(1) {
            let fps = self.fps_frames as f32 / elapsed.as_secs_f32();
            self.fps = fps.round() as u32;
            gfx.window.set_title(&format!("{TITLE} - {} FPS", self.fps));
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
        if self.sound_options.is_open() && self.options_event(&event) {
            return;
        }
        if self.in_game && self.containers.is_open() && self.container_event(&event) {
            return;
        }
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(size) => {
                if let Some(gfx) = &mut self.gfx {
                    gfx.renderer.resize(size.width, size.height);
                }
            }
            WindowEvent::Focused(false) => {
                if self.in_game && self.hud.screen == Screen::Playing {
                    self.open_screen(Screen::Paused);
                } else {
                    self.set_grab(false);
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                if let Some(gfx) = &self.gfx {
                    let (width, height) = gfx.renderer.size();
                    let scale = f64::from(gui_scale(width, height));
                    let (x, y) = ((position.x / scale) as f32, (position.y / scale) as f32);
                    self.hud.set_cursor(x, y);
                    self.menu.set_cursor(x, y);
                }
            }
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button: MouseButton::Left,
                ..
            } if !self.in_game => {
                if let Some(gfx) = &mut self.gfx {
                    let size = gfx.renderer.ui_mut().size();
                    if self.menu.button_hovered(size) {
                        self.sounds.ui_click();
                    }
                    if let Some(event) = self.menu.click(size, &self.lang) {
                        self.menu_event(event, event_loop);
                    }
                }
            }
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button: MouseButton::Left,
                ..
            } => match &self.hud.screen {
                Screen::Paused => {
                    if let Some(gfx) = &mut self.gfx {
                        let size = gfx.renderer.ui_mut().size();
                        if self.hud.button_hovered(size) {
                            self.sounds.ui_click();
                        }
                        if let Some(action) = self.hud.click(size) {
                            self.menu_action(action, event_loop);
                        }
                    }
                }
                Screen::Playing if !self.grabbed => self.set_grab(true),
                Screen::Playing => {
                    self.clicks += 1;
                    self.attack_held = true;
                }
                _ => {}
            },
            WindowEvent::MouseInput {
                state: ElementState::Released,
                button: MouseButton::Left,
                ..
            } => self.attack_held = false,
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button: MouseButton::Right,
                ..
            } if self.in_game && self.grabbed && self.hud.screen == Screen::Playing => {
                self.use_clicks += 1;
                self.use_held = true;
            }
            WindowEvent::MouseInput {
                state: ElementState::Released,
                button: MouseButton::Right,
                ..
            } => self.use_held = false,
            WindowEvent::KeyboardInput { event, .. } if !self.in_game => {
                let PhysicalKey::Code(code) = event.physical_key else {
                    return;
                };
                if event.state == ElementState::Pressed
                    && let Some(menu_event) = self.menu.key(code, event.text.as_deref(), &self.lang)
                {
                    self.menu_event(menu_event, event_loop);
                }
            }
            WindowEvent::KeyboardInput { event, .. } => {
                let PhysicalKey::Code(code) = event.physical_key else {
                    return;
                };
                let pressed = event.state == ElementState::Pressed;
                match self.hud.screen.clone() {
                    Screen::Chat(text) => {
                        if !pressed {
                            return;
                        }
                        match code {
                            KeyCode::Escape => self.open_screen(Screen::Playing),
                            KeyCode::Enter | KeyCode::NumpadEnter => {
                                self.send_chat(&text);
                                self.open_screen(Screen::Playing);
                            }
                            KeyCode::Backspace => self.hud.backspace(),
                            _ => {
                                if let Some(typed) = &event.text {
                                    self.hud.type_text(typed);
                                }
                            }
                        }
                    }
                    Screen::Paused => {
                        if pressed && code == KeyCode::Escape && !event.repeat {
                            self.open_screen(Screen::Playing);
                        }
                    }
                    Screen::Playing => {
                        if !pressed || event.repeat {
                            self.input.set(code, pressed);
                            return;
                        }
                        match code {
                            KeyCode::Escape => self.open_screen(Screen::Paused),
                            KeyCode::KeyT | KeyCode::Enter if self.net.is_some() => {
                                self.open_screen(Screen::Chat(String::new()));
                            }
                            KeyCode::Slash if self.net.is_some() => {
                                self.open_screen(Screen::Chat("/".to_string()));
                            }
                            KeyCode::KeyE if self.net.is_some() => self.open_container(),
                            KeyCode::F3 => self.hud.debug = !self.hud.debug,
                            KeyCode::Digit1 => self.select_slot(0),
                            KeyCode::Digit2 => self.select_slot(1),
                            KeyCode::Digit3 => self.select_slot(2),
                            KeyCode::Digit4 => self.select_slot(3),
                            KeyCode::Digit5 => self.select_slot(4),
                            KeyCode::Digit6 => self.select_slot(5),
                            KeyCode::Digit7 => self.select_slot(6),
                            KeyCode::Digit8 => self.select_slot(7),
                            KeyCode::Digit9 => self.select_slot(8),
                            KeyCode::KeyF => self.toggle_free_fly(),
                            KeyCode::KeyG => {
                                let flying = self.sim.player.abilities.flying;
                                self.sim.player.set_flying(!flying);
                            }
                            _ => self.input.set(code, pressed),
                        }
                    }
                }
            }
            WindowEvent::MouseWheel { delta, .. }
                if self.in_game && self.hud.screen == Screen::Playing =>
            {
                let lines = match delta {
                    MouseScrollDelta::LineDelta(_, y) => y,
                    MouseScrollDelta::PixelDelta(p) => (p.y / 40.0) as f32,
                };
                if lines.abs() >= 0.5 {
                    let step: i32 = if lines > 0.0 { -1 } else { 1 };
                    let slot =
                        (i32::from(self.world.inventory.selected()) + step).rem_euclid(9) as u8;
                    self.select_slot(slot);
                }
            }
            WindowEvent::RedrawRequested => self.redraw(event_loop),
            _ => {}
        }
    }

    fn device_event(&mut self, _: &ActiveEventLoop, _: DeviceId, event: DeviceEvent) {
        if let DeviceEvent::MouseMotion { delta } = event
            && self.grabbed
            && self.in_game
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

fn refresh_millihertz(window: &Window) -> Option<u32> {
    window
        .current_monitor()
        .or_else(|| window.available_monitors().next())
        .and_then(|monitor| monitor.refresh_rate_millihertz())
}

fn attack_targets(entities: &Entities) -> impl Iterator<Item = AttackTarget> + '_ {
    entities.iter().filter_map(|(id, entity)| {
        let (width, height, border, player) = match entity.kind {
            EntityKind::Player { .. } => (PLAYER_WIDTH, PLAYER_HEIGHT, PLAYER_BORDER, true),
            kind => {
                let size = kind.target_size()?;
                (size.width, size.height, size.border, false)
            }
        };
        let (x, y, z) = entity.pos.to_blocks();
        Some(AttackTarget {
            id: *id,
            origin: [x, y, z],
            bb: entity_box(x, y, z, width, height),
            border,
            player,
        })
    })
}
