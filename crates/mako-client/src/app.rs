use std::collections::HashMap;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail};
use glam::Vec3;
use mako_assets::{BlockAtlas, MinecraftDir};
use mako_audio::{MusicContext, Volumes};
use mako_inventory::{Key, items::armor_points};
use mako_physics::{
    Aabb, ClickAction, ClickEnv, ClickInput, Clicker, Pick, Target as AttackTarget, entity_box,
    eye_medium, outline_box, pick,
};
use mako_protocol::client::ClientSettingsConfig;
use mako_render::crack::Crack;
use mako_render::first_person::HandUse;
use mako_render::player_model::display_matrix;
use mako_render::sections_affected_by;
use mako_render::{
    Boxes, Camera, Cape, CapeSwing, DayClock, Dimension, EntityMesh, Frustum, HandArm,
    INVENTORY_MODEL_SCALE, MeshQueue, PlayerInstance, PlayerPose, Renderer, Shadows, SkyState,
    TerrainSettings, backend_candidates, checker_atlas, mesh_sections, name_tag_anchor, rgba,
};
use mako_world::blocks::{RenderKind, block_def};
use mako_world::inventory::{ARMOR_SLOTS, ARMOR_START};
use mako_world::{
    EQUIPMENT_SLOTS, Entities, Entity, EntityKind, Medium, SKIN_PART_CAPE, SLOT_HELD, SectionPos,
    World, Worn, item_data::ITEM_BOW, mob_size,
};
use winit::application::ApplicationHandler;
use winit::dpi::PhysicalSize;
use winit::event::{
    DeviceEvent, DeviceId, ElementState, MouseButton, MouseScrollDelta, WindowEvent,
};
use winit::event_loop::{ActiveEventLoop, ControlFlow};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{CursorGrabMode, Fullscreen, Window, WindowId};

use crate::animation::{Animator, Sample};
use crate::chat::{self, Click, Translations};
use crate::chat_view::ChatSettings;
use crate::containers::{ContainerUi, PlayerPreview};
use crate::demo::{SPAWN, demo_world, section_positions};
use crate::font::BitmapFont;
use crate::game_options::{Clouds, GameOptions};
use crate::gear;
use crate::hand::{self, Carried, HandState};
use crate::heads;
use crate::hud::{Hud, HudInfo, MenuAction, Screen, scale_for};
use crate::hud_mods::{self, HudFrame, SprintState};
use crate::input::Input;
use crate::items::ItemIcons;
use crate::keybinds::{Action, Bind};
use crate::limiter::FrameLimiter;
use crate::links;
use crate::menu::{Menu, MenuEvent, Page, config_dir};
use crate::mod_menu::{ModMenu, Viewport};
use crate::mods::{Mods, Potions, mods_path};
use crate::net::{NetSession, PlayerUpdate, Target, parse_uuid};
use crate::options_menu::OptionsMenu;
use crate::screenshot;
use crate::server_ui::{invisible_to_viewer, name_tag_visible};
use crate::settings::Settings;
use crate::sim::{Phase, Sim, camera_pitch, camera_yaw};
use crate::skins::{Look, Skins, cache_dir};
use crate::sound::Sounds;
use crate::text::{colored_glyphs, spans_width};
use crate::view::{Perspective, SelfModel, blocks_camera, render_camera};
use crate::widgets::Rect;

const TITLE: &str = "Mako Client";
const JOIN_STAGE_TIMEOUT: Duration = Duration::from_secs(25);
const SMOKE_FRAMES: u32 = 120;
const MAX_HEALTH: f32 = 20.0;
const MAX_AIR: i16 = 300;
const EFFECT_REGENERATION: u8 = 10;
const EFFECT_HUNGER: u8 = 17;
const EFFECT_POISON: u8 = 19;
const EFFECT_WITHER: u8 = 20;
const FLY_SPEED: f32 = 8.0;
const FAST_MULTIPLIER: f32 = 3.0;
const ENTITY_SMOOTHING: f32 = 18.0;
const ENTITY_SNAP_DISTANCE: f32 = 8.0;
const PLAYER_WIDTH: f32 = 0.6;
const PLAYER_HEIGHT: f32 = 1.8;
const PLAYER_BORDER: f32 = 0.1;
const NAME_TAG_RANGE: f32 = 64.0;
const SNEAKING_NAME_TAG_RANGE: f32 = 32.0;
const BELOW_NAME_RANGE: f32 = 10.0;
const BELOW_NAME_LIFT: f32 = 9.0 * 1.15 * mako_render::entities::NAME_TAG_SCALE;
const DEFAULT_CAPTURE_FRAMES: u32 = 300;

#[derive(Debug, Clone)]
pub struct Capture {
    pub path: std::path::PathBuf,
    pub after_frames: u32,
    pub hold_tab: bool,
    pub open_chat: bool,
    pub perspective: Perspective,
}

impl Capture {
    pub fn new(path: std::path::PathBuf) -> Self {
        Self {
            path,
            after_frames: DEFAULT_CAPTURE_FRAMES,
            hold_tab: false,
            open_chat: false,
            perspective: Perspective::First,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Options {
    pub smoke: bool,
    pub checker: bool,
    pub vsync: bool,
    pub connect: Option<Target>,
    pub name: String,
    pub capture: Option<Capture>,
    pub session: Option<mako_auth::GameSession>,
}

struct Gfx {
    window: Arc<Window>,
    renderer: Renderer,
}

const MESH_BUDGET: std::time::Duration = std::time::Duration::from_millis(2);
const DRAW_IN_ABOUT_TO_WAIT: bool = cfg!(windows);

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
    hand: HandState,
    clicks: u32,
    attack_held: bool,
    use_clicks: u32,
    use_held: bool,
    blockers: Vec<Aabb>,
    click_actions: Vec<ClickAction>,
    pick_boxes: Vec<Aabb>,
    outline_boxes: Vec<Aabb>,
    cracks: Vec<Crack>,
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
    session_started_at: Instant,
    connecting: Option<(Instant, Receiver<Result<NetSession>>)>,
    waiting_for_spawn: Option<Instant>,
    server: Option<String>,
    lang: Arc<Translations>,
    entity_view: HashMap<i32, Vec3>,
    animator: Animator,
    skins_loaded: bool,
    skins: Skins,
    health: Option<f32>,
    saturation: f32,
    air: i16,
    absorption: f32,
    score: i32,
    experience: Option<(f32, i32)>,
    gamemode: u8,
    shift: bool,
    perspective: Perspective,
    self_model: SelfModel,
    player_name: String,
    game_frames: u32,
    capture_requested: bool,
    wallpaper: crate::wallpaper::Loader,
    fps: u32,
    last_frame: Instant,
    fps_since: Instant,
    fps_frames: u32,
    frames: u32,
    error: Option<anyhow::Error>,
    settings: Settings,
    sounds: Sounds,
    options_menu: OptionsMenu,
    game_options: GameOptions,
    limiter: FrameLimiter,
    difficulty: Option<u8>,
    server_reduced_debug: bool,
    music_context: Option<MusicContext>,
    day: DayClock,
    dimension: Dimension,
    mods: Mods,
    mod_menu: ModMenu,
    potions: Potions,
    hud_layout: Vec<(&'static str, Rect, f32)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LookTrigger {
    Key(KeyCode),
    Mouse(MouseButton),
}

fn camera_trigger(choice: usize) -> LookTrigger {
    match choice {
        0 => LookTrigger::Key(KeyCode::AltLeft),
        1 => LookTrigger::Key(KeyCode::KeyC),
        2 => LookTrigger::Key(KeyCode::KeyV),
        3 => LookTrigger::Mouse(MouseButton::Back),
        _ => LookTrigger::Mouse(MouseButton::Forward),
    }
}

fn settings_path() -> Option<std::path::PathBuf> {
    config_dir().map(|dir| dir.join("settings.json"))
}

fn options_path() -> Option<std::path::PathBuf> {
    config_dir().map(|dir| dir.join("options.txt"))
}

fn wheel_lines(delta: MouseScrollDelta) -> f32 {
    match delta {
        MouseScrollDelta::LineDelta(_, y) => y,
        MouseScrollDelta::PixelDelta(p) => (p.y / 40.0) as f32,
    }
}

fn wheel_notches(delta: MouseScrollDelta) -> i32 {
    let lines = wheel_lines(delta);
    if lines >= 0.5 {
        1
    } else if lines <= -0.5 {
        -1
    } else {
        0
    }
}

fn load_real_atlas() -> Result<BlockAtlas> {
    Ok(MinecraftDir::locate()?.version("1.8.9")?.block_atlas()?)
}

pub fn load_sky_textures(renderer: &mut Renderer) -> bool {
    let load = || -> Result<_> { Ok(MinecraftDir::locate()?.version("1.8.9")?.sky_textures()?) };
    match load() {
        Ok((sun, moon)) => renderer.set_sky_textures(&sun, &moon),
        Err(error) => {
            log::warn!("cannot load 1.8.9 sun and moon textures, they are not drawn: {error}");
            false
        }
    }
}

pub fn load_cloud_texture(renderer: &mut Renderer) -> bool {
    let load = || -> Result<_> { Ok(MinecraftDir::locate()?.version("1.8.9")?.cloud_texture()?) };
    match load() {
        Ok(image) => renderer.set_cloud_texture(&image),
        Err(error) => {
            log::warn!("cannot load the 1.8.9 cloud texture, clouds are not drawn: {error}");
            false
        }
    }
}

pub fn load_shadow_texture(renderer: &mut Renderer) -> bool {
    let load = || -> Result<_> { Ok(MinecraftDir::locate()?.version("1.8.9")?.shadow_texture()?) };
    match load() {
        Ok(image) => renderer.set_shadow_texture(&image),
        Err(error) => {
            log::warn!("cannot load the 1.8.9 shadow texture, shadows are not drawn: {error}");
            false
        }
    }
}

pub fn apply_video_options(renderer: &mut Renderer, options: &GameOptions) {
    renderer.set_terrain_settings(TerrainSettings {
        smooth_lighting: options.smooth_lighting as u8,
        fancy: options.fancy_graphics,
        mipmap_levels: options.mipmap_levels,
        alternate_blocks: options.alternate_blocks,
    });
    let clouds = match options.clouds {
        Clouds::Off => 0,
        Clouds::Fast => 1,
        Clouds::Fancy => u8::from(options.fancy_graphics) + 1,
    };
    renderer.set_clouds(clouds);
    renderer.set_entity_shadows(options.entity_shadows && options.fancy_graphics);
    renderer.set_view_bobbing(options.view_bobbing);
}

pub fn load_gui_atlas() -> Option<(Vec<u8>, ItemIcons)> {
    let load = || -> Result<(Vec<u8>, ItemIcons)> {
        let mut jar = MinecraftDir::locate()?.version("1.8.9")?;
        let atlas = jar.gui_atlas()?;
        let models = jar.item_models(&atlas.icons, &atlas.image.rgba, atlas.image.width);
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

fn paste_heads(gui: &mut [u8]) {
    let load = || -> Result<_> { Ok(MinecraftDir::locate()?.version("1.8.9")?.default_skins()?) };
    match load() {
        Ok((steve, alex)) => {
            if !heads::paste(gui, &steve, &alex) {
                log::warn!("cannot place player heads in the GUI atlas");
            }
        }
        Err(error) => log::warn!("cannot load default skins for the player list: {error}"),
    }
}

fn screenshots_dir() -> Result<std::path::PathBuf> {
    Ok(MinecraftDir::locate()?.root().join("screenshots"))
}

pub fn load_skins(renderer: &Renderer) -> bool {
    let load = || -> Result<_> { Ok(MinecraftDir::locate()?.version("1.8.9")?.default_skins()?) };
    match load() {
        Ok((steve, alex)) => renderer.set_player_skins(&steve, &alex),
        Err(error) => {
            log::warn!("cannot load 1.8.9 player skins, players are drawn untextured: {error}");
            false
        }
    }
}

pub fn load_armour(renderer: &Renderer) {
    let load = || -> Result<_> { Ok(MinecraftDir::locate()?.version("1.8.9")?.armour_textures()) };
    match load() {
        Ok(textures) => renderer.set_armour_textures(&textures),
        Err(error) => log::warn!("cannot load 1.8.9 armour textures, armour is hidden: {error}"),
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
        let game_options = GameOptions::load(options_path().as_deref());
        let mut camera = Camera::new(
            Vec3::new(-6.0, 66.0, 8.0),
            -std::f32::consts::FRAC_PI_2,
            -0.25,
        );
        camera.fov_y = game_options.fov_radians();
        let uuid = options.session.as_ref().map(|s| s.uuid.as_str());
        let mods = Mods::load(mods_path(uuid, &options.name));
        Self {
            options: options.clone(),
            gfx: None,
            world: World::new(),
            net: None,
            camera,
            sim: Sim::new(),
            free_fly: false,
            input: Input::default(),
            grabbed: false,
            clicker: Clicker::default(),
            hand: HandState::default(),
            clicks: 0,
            attack_held: false,
            use_clicks: 0,
            use_held: false,
            blockers: Vec::new(),
            click_actions: Vec::new(),
            pick_boxes: Vec::new(),
            outline_boxes: Vec::new(),
            cracks: Vec::new(),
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
            session_started_at: now,
            connecting: None,
            waiting_for_spawn: None,
            server: None,
            lang: Arc::new(Translations::default()),
            entity_view: HashMap::new(),
            animator: Animator::default(),
            skins_loaded: false,
            skins: Skins::new(cache_dir()),
            health: None,
            saturation: 5.0,
            air: MAX_AIR,
            absorption: 0.0,
            score: 0,
            experience: None,
            gamemode: 0,
            shift: false,
            perspective: Perspective::First,
            self_model: SelfModel::default(),
            player_name: options.name.clone(),
            game_frames: 0,
            capture_requested: false,
            wallpaper: crate::wallpaper::Loader::default(),
            fps: 0,
            last_frame: now,
            fps_since: now,
            fps_frames: 0,
            frames: 0,
            error: None,
            settings,
            sounds,
            options_menu: OptionsMenu::new(),
            game_options,
            limiter: FrameLimiter::default(),
            difficulty: None,
            server_reduced_debug: false,
            music_context: None,
            day: DayClock::default(),
            dimension: Dimension::default(),
            mods,
            mod_menu: ModMenu::new(),
            potions: Potions::default(),
            hud_layout: Vec::new(),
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
        self.lang = Arc::new(crate::language::load_translations(&self.game_options.lang));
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
        let size = window.inner_size();
        let mut failure = None;
        let mut opened = None;
        for backends in backend_candidates() {
            let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
                backends,
                ..wgpu::InstanceDescriptor::new_with_display_handle(Box::new(window.clone()))
            });
            let surface = match instance.create_surface(window.clone()) {
                Ok(surface) => surface,
                Err(error) => {
                    log::warn!("cannot create a {backends:?} surface: {error}");
                    failure = Some(anyhow::Error::new(error));
                    continue;
                }
            };
            match pollster::block_on(Renderer::new(
                &instance,
                surface,
                (size.width, size.height),
                &atlas,
                self.options.vsync && self.game_options.vsync,
                refresh_millihertz(&window),
            )) {
                Ok(renderer) => {
                    opened = Some(renderer);
                    break;
                }
                Err(error) => {
                    log::warn!("cannot start the {backends:?} renderer: {error}");
                    failure = Some(error.into());
                }
            }
        }
        let mut renderer = match (opened, failure) {
            (Some(renderer), _) => renderer,
            (None, Some(error)) => return Err(error),
            (None, None) => bail!("no graphics backend is available"),
        };
        let info = renderer.adapter_info();
        log::info!(
            "graphics adapter: {} ({:?}, {:?}, driver {} {})",
            info.name,
            info.backend,
            info.device_type,
            info.driver,
            info.driver_info
        );
        if let Some((mut gui, icons)) = load_gui_atlas() {
            paste_heads(&mut gui);
            renderer.set_gui_atlas(&gui);
            self.font = BitmapFont::from_atlas(&gui);
            self.item_icons = Arc::new(icons);
            self.hud = self.new_hud();
        }
        self.skins_loaded = load_skins(&renderer);
        load_sky_textures(&mut renderer);
        load_cloud_texture(&mut renderer);
        load_shadow_texture(&mut renderer);
        load_armour(&renderer);
        self.options_menu.set_languages(
            crate::language::available_languages()
                .into_iter()
                .map(|info| {
                    let display = info.display();
                    (info.code, display)
                })
                .collect(),
        );
        if let Some(target) = self.options.connect.clone() {
            self.menu.page = Page::Connecting {
                target: format!("{}:{}", target.host, target.port),
            };
            self.start_connect(target);
        }
        let mut gfx = Gfx { window, renderer };
        self.apply_options_to(&mut gfx);
        Ok(gfx)
    }

    fn apply_options_to(&self, gfx: &mut Gfx) {
        let options = &self.game_options;
        gfx.renderer.set_vsync(self.options.vsync && options.vsync);
        gfx.renderer
            .set_render_distance(Some(u32::from(options.render_distance)));
        gfx.renderer.set_brightness(options.gamma);
        apply_video_options(&mut gfx.renderer, options);
        if !self.options.smoke && gfx.window.fullscreen().is_some() != options.fullscreen {
            gfx.window
                .set_fullscreen(options.fullscreen.then_some(Fullscreen::Borderless(None)));
        }
    }

    fn apply_options(&mut self) {
        self.camera.fov_y = self.game_options.fov_radians();
        if let Some(mut gfx) = self.gfx.take() {
            self.apply_options_to(&mut gfx);
            self.gfx = Some(gfx);
        }
    }

    fn save_options(&mut self) {
        if let Err(error) = self.game_options.save(options_path().as_deref()) {
            log::warn!("cannot save options: {error}");
        }
        self.send_client_settings();
    }

    fn send_client_settings(&mut self) {
        let settings = self.client_settings();
        if let Some(net) = &mut self.net
            && let Err(error) = net.set_client_settings(settings)
        {
            log::warn!("{error:#}");
        }
    }

    fn client_settings(&self) -> ClientSettingsConfig {
        let options = &self.game_options;
        ClientSettingsConfig {
            locale: options.locale().to_string(),
            view_distance: i8::try_from(options.render_distance).unwrap_or(i8::MAX),
            chat_mode: options.chat_mode(),
            chat_colors: options.chat_colors,
            skin_parts: options.skin_parts_byte(),
        }
    }

    fn gui_scale(&self, width: u32, height: u32) -> f32 {
        scale_for(width, height, self.game_options.gui_scale)
    }

    fn start_connect(&mut self, mut target: Target) {
        target.view_distance = Some(self.game_options.render_distance);
        target.client_settings = Some(self.client_settings());
        let target = target.with_session(self.options.session.clone());
        let (sender, receiver) = channel();
        self.server = Some(format!("{}:{}", target.host, target.port));
        self.player_name = target.name.clone();
        log::info!("connecting to {}:{}", target.host, target.port);
        std::thread::spawn(move || {
            let _ = sender.send(NetSession::connect(&target));
        });
        self.connecting = Some((Instant::now(), receiver));
    }

    fn poll_connect(&mut self) {
        let Some((started, receiver)) = &self.connecting else {
            return;
        };
        match receiver.try_recv() {
            Ok(Ok(net)) => {
                self.connecting = None;
                self.net = Some(net);
                self.waiting_for_spawn = Some(Instant::now());
                self.enter_game();
                self.menu.page = Page::LoadingTerrain {
                    target: self.server.clone().unwrap_or_default(),
                };
            }
            Ok(Err(error)) => {
                self.connecting = None;
                let reason = match error.downcast_ref::<mako_protocol::Error>() {
                    Some(mako_protocol::Error::LoginDisconnected(reason)) => {
                        chat::plain(&chat::parse(reason, &self.lang))
                    }
                    Some(mako_protocol::Error::EncryptionRequired) => {
                        "This server requires a Minecraft account. Sign in to Microsoft in the launcher, then start the client again.".into()
                    }
                    _ => format!("{error:#}"),
                };
                log::info!("connection failed: {reason}");
                self.menu.page = Page::Disconnected { reason };
            }
            Err(TryRecvError::Empty) if started.elapsed() >= JOIN_STAGE_TIMEOUT => {
                self.connecting = None;
                log::info!("connection attempt timed out");
                self.menu.page = Page::Disconnected {
                    reason: "The server took too long to answer. Check the address and try again."
                        .into(),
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
        hud.set_lang(self.lang.clone());
        hud.set_chat_settings(ChatSettings::from_options(&self.game_options));
        hud
    }

    fn enter_game(&mut self) {
        self.in_game = true;
        self.session_started_at = Instant::now();
        self.hud = self.new_hud();
        self.hud.server_ui.set_local_name(&self.player_name);
        self.perspective = Perspective::First;
        self.game_frames = 0;
        self.capture_requested = false;
        if let Some(capture) = &self.options.capture {
            self.hud.server_ui.set_tab_down(capture.hold_tab);
            self.perspective = capture.perspective;
        }
        self.health = None;
        self.saturation = 5.0;
        self.air = MAX_AIR;
        self.absorption = 0.0;
        self.score = 0;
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
        self.mesh_queue.push(&section_positions(&self.world));
        self.enter_game();
        log::info!("entered the demo world");
    }

    fn reset_world(&mut self) {
        self.net = None;
        self.waiting_for_spawn = None;
        self.difficulty = None;
        self.server_reduced_debug = false;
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
        self.self_model.clear();
        self.day = DayClock::default();
        self.dimension = Dimension::default();
        self.mods.leave_server();
        self.potions.clear();
        if let Some(gfx) = &mut self.gfx {
            gfx.renderer.world_mut().clear();
            gfx.renderer.boxes_mut().clear();
            gfx.renderer.entities_mut().clear();
            gfx.renderer.shadows_mut().clear();
        }
    }

    fn leave_game(&mut self, page: Page) {
        let was_online = self.net.is_some();
        self.mod_menu.finish_edit(&self.mods);
        self.reset_world();
        self.in_game = false;
        self.mod_menu.close();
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
            MenuEvent::CancelConnect => {
                self.connecting = None;
                if self.waiting_for_spawn.is_some() {
                    self.leave_game(Page::Servers { selected: None });
                }
            }
            MenuEvent::Options => self.options_menu.open(false, None),
            MenuEvent::Themes => self.mod_menu.open_themes(),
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
        for (channel, data) in std::mem::take(&mut changes.plugin) {
            let replies = self.mods.receive(&channel, &data);
            if !replies.is_empty()
                && let Err(error) = net.send_packets(replies)
            {
                log::warn!("{error:#}");
            }
        }
        self.animator.track(&self.world.entities);
        for &(id, event) in &changes.entity_events {
            self.animator.event(id, event);
        }
        if let Some(dimension) = changes.dimension
            && let Some(gfx) = self.gfx.as_mut()
        {
            gfx.renderer
                .set_ambient_light(if dimension == -1 { 0.1 } else { 0.0 });
        }
        if changes.respawned {
            self.mods.zoom.cancel();
            self.sim.deactivate();
            self.health = Some(MAX_HEALTH);
            self.air = MAX_AIR;
            self.absorption = 0.0;
            self.score = 0;
            if matches!(self.hud.screen, Screen::Dead { .. }) {
                self.open_screen(Screen::Playing);
            }
        }
        if let Some(time_of_day) = changes.time_of_day {
            self.day.set(time_of_day);
        }
        if let Some(dimension) = changes.dimension {
            self.dimension = Dimension::from_id(dimension);
        }
        if let Some(hardcore) = changes.hardcore {
            self.hud.hardcore = hardcore;
        }
        if let Some(score) = changes.score {
            self.score = score;
        }
        if changes.finished_use {
            self.clicker.finish_use();
        }
        if let Some(difficulty) = changes.difficulty {
            self.difficulty = Some(difficulty);
        }
        if let Some(reduced_debug) = changes.reduced_debug {
            self.server_reduced_debug = reduced_debug;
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
        if let Some(saturation) = changes.saturation {
            self.saturation = saturation;
        }
        if let Some(air) = changes.air {
            self.air = air;
        }
        if let Some(absorption) = changes.absorption {
            self.absorption = absorption;
        }
        let now = Instant::now();
        for &(id, amplifier, ticks) in &changes.effects {
            self.potions.applied(id, amplifier, ticks, now);
        }
        let own = self.own_position();
        for sound in &changes.sounds {
            self.sounds.net(sound, own);
        }
        for (json, position) in &changes.chat {
            self.hud
                .push_chat_styled(&chat::parse_styled(json, &self.lang), *position, now);
        }
        for event in changes.ui {
            self.hud.server_ui.handle(event, &self.lang);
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
            if self.waiting_for_spawn.take().is_some() && self.game_focused() {
                self.set_grab(true);
            }
        }
        self.mesh_queue.push(&changes.dirty);
        self.sync_container_grab();
        if self.hud.screen == Screen::Playing && !self.containers.is_open() && self.is_dead() {
            self.open_screen(Screen::dead(now));
        }
        Ok(())
    }

    fn is_dead(&self) -> bool {
        self.net.is_some() && self.health.is_some_and(|health| health <= 0.0)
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
                    let scale = f64::from(self.gui_scale(width, height));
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
                let action = Bind::key(code).and_then(|b| self.game_options.keys.action_for(b));
                let key = match (code, action) {
                    (KeyCode::Escape, _) => Key::Escape,
                    (_, Some(Action::Inventory)) => Key::Inventory,
                    (_, Some(Action::Drop)) => Key::Drop,
                    (_, Some(Action::Hotbar(slot))) => Key::Hotbar(slot),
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
        self.mods.zoom.cancel();
        self.free_fly = !self.free_fly;
        if !self.free_fly {
            let eye = self.sim.player.eye_height();
            let feet = self.camera.position - Vec3::new(0.0, eye, 0.0);
            self.sim.place_feet_at(feet);
            self.sim.sync_camera(&mut self.camera);
        }
    }

    fn game_focused(&self) -> bool {
        self.hud.screen == Screen::Playing
            && self.waiting_for_spawn.is_none()
            && !self.mod_menu.is_open()
            && !self.options_menu.is_open()
            && !self.containers.is_open()
    }

    fn run_physics(&mut self, dt: f32) -> Result<()> {
        let mut input = self.input.physics();
        input.sprint = self.game_focused() && self.mods.sprint.key_down(input.sprint);
        let net = &mut self.net;
        let clicker = &mut self.clicker;
        let clicks = &mut self.clicks;
        let use_clicks = &mut self.use_clicks;
        let blockers = &mut self.blockers;
        let use_held = self.use_held;
        let actions = &mut self.click_actions;
        let pick_boxes = &mut self.pick_boxes;
        let self_model = &mut self.self_model;
        let broken = &mut self.broken;
        let held = self.attack_held;
        let creative = self.gamemode == 1;
        let spectator = self.gamemode == 3;
        let sounds = &mut self.sounds;
        let online = net.is_some();
        self.sim
            .advance(&mut self.world, dt, &input, |phase| match phase {
                Phase::Before(player, world, tick_input) => {
                    world.effects.tick();
                    world.breaks.tick();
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
                                self_model.swing();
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

    fn outline_target(&mut self) -> Option<(Vec3, Vec3)> {
        if !self.in_game || !self.physics_active() || self.gamemode >= 2 || self.hud.hidden {
            return None;
        }
        let player = &self.sim.player;
        let (x, y, z) = player.interpolated_position(self.sim.alpha());
        let eye = [x, y + f64::from(player.eye_height()), z];
        block_outline(
            &self.world,
            eye,
            (player.yaw, player.pitch),
            self.gamemode == 1,
            &mut self.outline_boxes,
        )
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
        let Some(gfx) = &self.gfx else {
            return false;
        };
        let (width, height) = gfx.renderer.size();
        let scale = self.gui_scale(width, height);
        let size = (width as f32 / scale, height as f32 / scale);
        let before = self.game_options.clone();
        let volumes = self.sounds.volumes();
        let menu = &mut self.options_menu;
        let options = &mut self.game_options;
        let outcome = match event {
            WindowEvent::CursorMoved { position, .. } => {
                let (x, y) = (position.x as f32 / scale, position.y as f32 / scale);
                self.hud.set_cursor(x, y);
                self.menu.set_cursor(x, y);
                menu.set_cursor(x, y, size, options, volumes)
            }
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button,
                ..
            } => menu.press(*button, size, options, volumes),
            WindowEvent::MouseInput {
                state: ElementState::Released,
                button: MouseButton::Left,
                ..
            } => menu.release(),
            WindowEvent::MouseInput { .. } => return true,
            WindowEvent::MouseWheel { delta, .. } => {
                menu.wheel(wheel_notches(*delta), size);
                return true;
            }
            WindowEvent::KeyboardInput { event, .. } => {
                let PhysicalKey::Code(code) = event.physical_key else {
                    return true;
                };
                if event.state != ElementState::Pressed || event.repeat {
                    return true;
                }
                menu.key(code, options)
            }
            _ => return false,
        };
        if outcome.click {
            self.sounds.ui_click();
        }
        if outcome.sound {
            self.save_settings();
        }
        if self.game_options != before {
            self.apply_options();
            self.hud
                .set_chat_settings(ChatSettings::from_options(&self.game_options));
            self.send_client_settings();
        }
        if outcome.language {
            self.reload_language();
        }
        if outcome.save {
            self.save_options();
        }
        if outcome.closed && outcome.resume && self.in_game {
            self.open_screen(Screen::Playing);
        }
        true
    }

    fn reload_language(&mut self) {
        self.lang = Arc::new(crate::language::load_translations(&self.game_options.lang));
        self.hud.set_lang(self.lang.clone());
    }

    fn global_key(&mut self, event: &WindowEvent) -> bool {
        let WindowEvent::KeyboardInput { event: key, .. } = event else {
            return false;
        };
        let PhysicalKey::Code(code) = key.physical_key else {
            return false;
        };
        if key.state != ElementState::Pressed || key.repeat || self.options_menu.waiting_for_key() {
            return false;
        }
        match Bind::key(code).and_then(|b| self.game_options.keys.action_for(b)) {
            Some(Action::Screenshot) if self.in_game => self.request_screenshot(),
            Some(Action::Fullscreen) => {
                self.game_options.fullscreen = !self.game_options.fullscreen;
                self.apply_options();
                self.save_options();
            }
            _ => return false,
        }
        true
    }

    fn bind_event(&mut self, bind: Bind, pressed: bool, repeat: bool) -> bool {
        let Some(action) = self.game_options.keys.action_for(bind) else {
            return false;
        };
        let first = pressed && !repeat;
        match action {
            Action::Attack => {
                if first {
                    self.clicks += 1;
                    self.mods.left_clicks.click(Instant::now());
                }
                self.attack_held = pressed;
            }
            Action::Use => {
                if first {
                    self.use_clicks += 1;
                    self.mods.right_clicks.click(Instant::now());
                }
                self.use_held = pressed;
            }
            Action::Sprint if self.mods.sprint.is_enabled() => {
                if first {
                    self.mods.sprint.press();
                }
                self.input.set(Action::Sprint, pressed);
            }
            Action::PlayerList => self.hud.server_ui.set_tab_down(pressed),
            Action::Chat if first && self.net.is_some() => {
                self.open_screen(Screen::Chat(String::new()));
            }
            Action::Command if first && self.net.is_some() => {
                self.open_screen(Screen::Chat("/".to_string()));
            }
            Action::Inventory if first => self.open_container(),
            Action::TogglePerspective if first => self.perspective = self.perspective.next(),
            Action::Hotbar(slot) if first => self.select_slot(slot),
            other => {
                self.input.set(other, pressed);
            }
        }
        true
    }

    fn focus_lost(&mut self) {
        if self.in_game
            && self.waiting_for_spawn.is_none()
            && self.hud.screen == Screen::Playing
            && !self.mod_menu.is_open()
            && !self.options_menu.is_open()
        {
            self.open_screen(Screen::Paused);
        } else {
            self.set_grab(false);
        }
    }

    fn open_screen(&mut self, screen: Screen) {
        let screen = if screen == Screen::Playing && self.is_dead() {
            Screen::dead(Instant::now())
        } else {
            screen
        };
        let playing = screen == Screen::Playing && self.waiting_for_spawn.is_none();
        if !matches!(screen, Screen::Chat(_)) {
            self.hud.reset_chat_scroll();
        }
        if !playing {
            self.hud.server_ui.set_tab_down(false);
        }
        self.hud.screen = screen;
        self.set_grab(playing);
    }

    fn menu_action(&mut self, action: MenuAction, event_loop: &ActiveEventLoop) {
        match action {
            MenuAction::Resume | MenuAction::CancelLink => self.open_screen(Screen::Playing),
            MenuAction::Options => self.options_menu.open(true, self.difficulty),
            MenuAction::OpenLink => {
                if let Screen::ConfirmLink(url) = self.hud.screen.clone()
                    && let Err(error) = links::open(&url)
                {
                    log::warn!("cannot open {url}: {error}");
                }
                self.open_screen(Screen::Playing);
            }
            MenuAction::Quit => {
                let _ = event_loop;
                self.leave_game(Page::Servers { selected: None });
            }
            MenuAction::Respawn => {
                if let Some(net) = &mut self.net
                    && let Err(error) = net.send_respawn()
                {
                    log::warn!("{error:#}");
                }
                self.open_screen(Screen::Playing);
            }
            MenuAction::ConfirmDeathQuit => self.open_screen(Screen::ConfirmDeathQuit),
            MenuAction::QuitToTitle => self.leave_game(Page::Title),
        }
    }

    fn chat_clicked(&mut self, click: &Click) {
        match click {
            Click::OpenUrl(url) if links::is_allowed(url) => {
                if self.hud.chat_links_prompt() {
                    self.open_screen(Screen::ConfirmLink(url.clone()));
                } else if let Err(error) = links::open(url) {
                    log::warn!("cannot open {url}: {error}");
                }
            }
            Click::OpenUrl(url) => log::warn!("refusing to open {url}"),
            Click::RunCommand(command) => self.send_chat(command),
            Click::SuggestCommand(text) => {
                self.hud.screen =
                    Screen::Chat(text.chars().take(crate::hud::MAX_CHAT_CHARS).collect());
            }
        }
    }

    fn view_perspective(&self) -> Perspective {
        let third = self.mods.config.flag(mako_mods::FREELOOK, "third_person");
        if self.perspective == Perspective::First && third && self.mods.freelook.is_active() {
            Perspective::Back
        } else {
            self.perspective
        }
    }

    fn render_camera(&mut self, dt: f32) -> Camera {
        let mut first = self.camera;
        first.fov_y = self.mods.zoom.apply_fov(first.fov_y, dt);
        if let Some((yaw, pitch)) = self.mods.freelook.angles() {
            first.yaw = camera_yaw(yaw);
            first.pitch = camera_pitch(pitch);
        }
        render_camera(&first, self.view_perspective(), |x, y, z| {
            blocks_camera(self.world.block(x, y, z).id())
        })
    }

    fn open_mod_menu(&mut self) {
        self.mod_menu.open(crate::mod_menu::Page::HudEditor);
        self.hud.server_ui.set_tab_down(false);
        self.set_grab(false);
    }

    fn freelook_key(&mut self, trigger: LookTrigger, pressed: bool, repeat: bool) -> bool {
        if !self.mods.active(mako_mods::FREELOOK)
            || trigger != camera_trigger(self.mods.config.choice(mako_mods::FREELOOK, "key"))
        {
            return false;
        }
        if repeat {
            return true;
        }
        let toggle = self.mods.config.choice(mako_mods::FREELOOK, "mode") == 1;
        if pressed {
            if toggle && self.mods.freelook.is_active() {
                self.mods.freelook.end();
            } else if self.physics_active() && self.grabbed {
                let player = &self.sim.player;
                self.mods.freelook.begin(player.yaw, player.pitch);
            }
        } else if !toggle {
            self.mods.freelook.end();
        }
        true
    }

    fn playing_bind(
        &mut self,
        trigger: LookTrigger,
        pressed: bool,
        repeat: bool,
        synthetic: bool,
    ) -> bool {
        let zoom_key = !synthetic
            && self.mods.active(mako_mods::ZOOM)
            && trigger == camera_trigger(self.mods.config.choice(mako_mods::ZOOM, "key"));
        if zoom_key && !pressed {
            self.mods.zoom.set_held(false);
        }
        if self.freelook_key(trigger, pressed, repeat) {
            return true;
        }
        let bind = match trigger {
            LookTrigger::Key(code) => Bind::key(code),
            LookTrigger::Mouse(button) => Bind::mouse(button),
        };
        if bind.is_some_and(|bind| self.bind_event(bind, pressed, repeat)) {
            return true;
        }
        if zoom_key && self.grabbed && self.game_focused() && self.physics_active() {
            if pressed && !repeat {
                self.mods.zoom.set_held(true);
            }
            return true;
        }
        false
    }

    fn sprint_state(&self) -> SprintState {
        let player = &self.sim.player;
        if self.mods.sprint.is_latched() {
            SprintState::Toggled
        } else if player.sprinting {
            SprintState::Sprinting
        } else if player.sneaking {
            SprintState::Sneaking
        } else {
            SprintState::Idle
        }
    }

    fn mod_menu_event(&mut self, event: &WindowEvent) -> bool {
        let Some(gfx) = &self.gfx else {
            return false;
        };
        let (width, height) = gfx.renderer.size();
        let view = Viewport::new(width, height, self.gui_scale(width, height));
        let info = self.hud_info();
        let ping = self.hud_ping();
        let keys = self.input.hud_keys(self.attack_held, self.use_held);
        let sprint = self.sprint_state();
        let frame = HudFrame {
            font: &self.font,
            items: &self.item_icons,
            inventory: &self.world.inventory,
            lang: &self.lang,
            fps: info.fps,
            ping,
            item_count: self.hud_item_count(),
            playtime: self.session_started_at.elapsed().as_secs(),
            cps: (0, 0),
            keys,
            position: info.position,
            yaw: info.yaw,
            sprint,
            potions: self.potions.lines(),
            sample: false,
        };
        let outcome = match event {
            WindowEvent::CursorMoved { position, .. } => {
                let (x, y) = (position.x as f32, position.y as f32);
                self.mod_menu.cursor(x, y, view, &mut self.mods, &frame);
                return true;
            }
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button,
                ..
            } => self.mod_menu.press(*button, view, &mut self.mods, &frame),
            WindowEvent::MouseInput {
                state: ElementState::Released,
                button,
                ..
            } => {
                self.mod_menu.release(*button, &mut self.mods);
                return true;
            }
            WindowEvent::MouseWheel { delta, .. } => {
                self.mod_menu.wheel(
                    wheel_notches(*delta),
                    self.shift,
                    view,
                    &mut self.mods,
                    &frame,
                );
                return true;
            }
            WindowEvent::KeyboardInput { event, .. } => {
                let PhysicalKey::Code(code) = event.physical_key else {
                    return true;
                };
                if event.state != ElementState::Pressed
                    || (event.repeat && code == KeyCode::ShiftRight)
                {
                    return true;
                }
                self.mod_menu
                    .key(code, event.text.as_deref(), self.shift, &mut self.mods)
            }
            _ => return false,
        };
        if outcome.click {
            self.sounds.ui_click();
        }
        if outcome.options {
            self.options_menu.open(true, self.difficulty);
        } else if outcome.closed && self.in_game && self.game_focused() {
            self.set_grab(true);
        }
        true
    }

    fn boss_in_view(&self, camera: &Camera) -> impl Fn(&Entity) -> bool + use<> {
        let aspect = self.gfx.as_ref().map_or(16.0 / 9.0, |gfx| {
            let (w, h) = gfx.renderer.size();
            w as f32 / h.max(1) as f32
        });
        let frustum = Frustum::from_view_proj(&camera.view_proj(aspect));
        move |entity: &Entity| {
            let EntityKind::Mob { kind } = entity.kind else {
                return false;
            };
            let Some(size) = mob_size(kind) else {
                return true;
            };
            let (x, y, z) = entity.pos.to_blocks();
            let half = size.width / 2.0;
            let base = Vec3::new(x as f32, y as f32, z as f32);
            frustum.intersects_aabb(
                base - Vec3::new(half, 0.0, half),
                base + Vec3::new(half, size.height, half),
            )
        }
    }

    fn send_chat(&mut self, text: &str) {
        if let Some(net) = &mut self.net
            && let Err(error) = net.send_chat(text)
        {
            log::warn!("{error:#}");
        }
    }

    fn send_typed_chat(&mut self, text: &str) {
        if self.hud.can_send_chat(text) {
            self.send_chat(text);
            return;
        }
        let message = self
            .lang
            .get("chat.cannotSend")
            .unwrap_or("You cannot send chat messages");
        let line = format!("\u{a7}c{message}");
        self.hud.push_chat(
            chat::legacy(&line, mako_render::rgb(0xffffff)),
            1,
            Instant::now(),
        );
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

    fn push_players(&self, mesh: &mut EntityMesh, camera: &Camera) {
        mesh.clear();
        let t = self.animator.partial();
        let viewer = if self.sim.is_active() {
            let p = &self.sim.player;
            Vec3::new(p.x as f32, p.y as f32, p.z as f32)
        } else {
            camera.position
        };
        let forward = camera.forward();
        let right = forward.cross(Vec3::Y).normalize_or_zero();
        let up = right.cross(forward).normalize_or_zero();
        let board = &self.world.scoreboard;
        let local = self.hud.server_ui.local_name();
        let tags = &self.hud.server_ui.tags;
        for (id, entity) in self.world.entities.iter() {
            let EntityKind::Player { uuid } = entity.kind else {
                continue;
            };
            let info = self.world.players.get(uuid);
            let hidden_model = match info {
                Some(info) => invisible_to_viewer(board, local, &info.name, entity.is_invisible()),
                None => entity.is_invisible(),
            };
            let Some(motion) = self.animator.get(*id) else {
                continue;
            };
            let sample = motion.sample(t);
            let sneaking = entity.is_sneaking();
            if !hidden_model {
                let look = self
                    .skins
                    .look(uuid, info.and_then(|i| i.textures.as_ref()));
                let cape = look
                    .cape
                    .filter(|_| info.is_some() && entity.skin_parts & SKIN_PART_CAPE != 0)
                    .map(|slot| Cape {
                        slot,
                        swing: CapeSwing::new(
                            sample.chase,
                            sample.body_yaw,
                            sample.walked,
                            sample.bob,
                            sneaking,
                        ),
                    });
                let held_item = entity.equipment[SLOT_HELD];
                let held = held_item.and_then(|worn| self.item_icons.held(&worn));
                mesh.player_held(
                    &PlayerInstance {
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
                            arm: gear::arm_pose(held_item.as_ref(), entity.is_using_item()),
                        },
                        model: look.model,
                        textured: self.skins_loaded,
                        hurt: sample.hurt,
                        skin: look.skin,
                        cape,
                        layers: entity.skin_parts,
                        local: false,
                        armour: gear::armour_from(&entity.equipment),
                    },
                    held.as_ref(),
                );
            }
            let Some(info) = info else {
                continue;
            };
            if self.hud.hidden || !name_tag_visible(board, local, &info.name, hidden_model) {
                continue;
            }
            let range = if sneaking {
                SNEAKING_NAME_TAG_RANGE
            } else {
                NAME_TAG_RANGE
            };
            let distance = sample.position.distance_squared(viewer);
            let Some(tag) = tags.get(uuid) else {
                continue;
            };
            if distance >= range * range {
                continue;
            }
            let anchor = name_tag_anchor(sample.position, sneaking);
            let below = tag
                .below
                .as_ref()
                .filter(|_| !sneaking && distance < BELOW_NAME_RANGE * BELOW_NAME_RANGE);
            let name_anchor = if below.is_some() {
                anchor + up * BELOW_NAME_LIFT
            } else {
                anchor
            };
            mesh.label_colored(
                name_anchor,
                right,
                up,
                spans_width(&self.font, &tag.name),
                colored_glyphs(&self.font, &tag.name),
                sneaking,
            );
            if let Some(below) = below {
                mesh.label_colored(
                    anchor,
                    right,
                    up,
                    spans_width(&self.font, below),
                    colored_glyphs(&self.font, below),
                    false,
                );
            }
        }
        if self.view_perspective().is_third()
            && self.sim.is_active()
            && let Some(sample) = self.self_model.sample()
        {
            let equipment = gear::own_equipment(&self.world.inventory);
            let held = equipment[SLOT_HELD].and_then(|worn| self.item_icons.held(&worn));
            mesh.player_held(&self.own_instance(&sample, &equipment), held.as_ref());
        }
    }

    fn push_shadows(&self, shadows: &mut Shadows) {
        shadows.clear();
        let options = &self.game_options;
        if !self.in_game || !(options.entity_shadows && options.fancy_graphics) {
            return;
        }
        let t = self.animator.partial();
        let own_id = self.net.as_ref().map(NetSession::entity_id);
        let board = &self.world.scoreboard;
        let local = self.hud.server_ui.local_name();
        for (id, entity) in self.world.entities.iter() {
            if Some(*id) == own_id {
                continue;
            }
            let hidden = match entity.kind {
                EntityKind::Player { uuid } => match self.world.players.get(uuid) {
                    Some(info) => {
                        invisible_to_viewer(board, local, &info.name, entity.is_invisible())
                    }
                    None => entity.is_invisible(),
                },
                EntityKind::Mob { .. } => entity.is_invisible(),
                EntityKind::Object { .. } => continue,
            };
            if hidden {
                continue;
            }
            let position = self
                .animator
                .get(*id)
                .map(|motion| motion.sample(t).position)
                .unwrap_or_else(|| {
                    let (x, y, z) = entity.pos.to_blocks();
                    Vec3::new(x as f32, y as f32, z as f32)
                });
            if let Some(ground_y) = shadow_ground(&self.world, position) {
                shadows.push(position, ground_y, mako_render::shadows::SHADOW_RADIUS);
            }
        }
        if self.view_perspective().is_third() && self.sim.is_active() {
            let player = &self.sim.player;
            let position = Vec3::new(player.x as f32, player.y as f32, player.z as f32);
            if let Some(ground_y) = shadow_ground(&self.world, position) {
                shadows.push(position, ground_y, mako_render::shadows::SHADOW_RADIUS);
            }
        }
    }

    fn own_look(&self) -> Look {
        let session = self.options.session.as_ref();
        let own = self.net.as_ref().and_then(NetSession::uuid);
        let Some(uuid) = own.or_else(|| session.and_then(|s| parse_uuid(&s.uuid))) else {
            return self.skins.look(0, None);
        };
        let listed = self
            .world
            .players
            .get(uuid)
            .and_then(|info| info.textures.as_ref())
            .filter(|t| t.skin_url.is_some() || t.cape_url.is_some());
        if listed.is_some() {
            return self.skins.look(uuid, listed);
        }
        let profile = session
            .filter(|s| parse_uuid(&s.uuid) == Some(uuid))
            .and_then(|s| self.skins.own_profile(&s.uuid));
        self.skins.look(uuid, profile.as_ref())
    }

    fn own_instance(
        &self,
        sample: &Sample,
        equipment: &[Option<Worn>; EQUIPMENT_SLOTS],
    ) -> PlayerInstance {
        let player = &self.sim.player;
        let look = self.own_look();
        PlayerInstance {
            position: self.sim.eye_position() - Vec3::Y * player.eye_height(),
            body_yaw: sample.body_yaw,
            pose: PlayerPose {
                head_yaw: sample.head_yaw,
                head_pitch: player.pitch,
                limb_swing: sample.limb_swing,
                limb_amount: sample.limb_amount,
                age: sample.age,
                swing: sample.swing,
                sneaking: player.sneaking,
                arm: gear::arm_pose(equipment[SLOT_HELD].as_ref(), self.clicker.is_using()),
            },
            model: look.model,
            textured: self.skins_loaded,
            hurt: false,
            skin: look.skin,
            cape: look.cape.map(|slot| Cape {
                slot,
                swing: CapeSwing::new(
                    sample.chase,
                    sample.body_yaw,
                    sample.walked,
                    sample.bob,
                    player.sneaking,
                ),
            }),
            layers: self.game_options.skin_parts_byte(),
            local: true,
            armour: gear::armour_from(equipment),
        }
    }

    fn push_hand(&mut self, mesh: &mut EntityMesh, dt: f32) {
        mesh.clear();
        if !self.in_game || !self.sim.is_active() {
            self.hand.reset();
            return;
        }
        let slot = self.world.inventory.selected();
        let carried = self.world.inventory.held().map(|stack| Carried {
            slot,
            worn: Worn::from_stack(stack),
        });
        self.hand.advance(dt, carried);
        if self.perspective.is_third() || self.hud.hidden || self.free_fly {
            return;
        }
        let Some(sample) = self.self_model.sample() else {
            return;
        };
        let ticks = self.clicker.use_ticks();
        let pose = hand::pose(&self.hand, sample.swing, sample.walked, sample.bob, ticks);
        let Some(worn) = self.hand.shown().copied() else {
            let look = self.own_look();
            mesh.hand_arm(
                pose.arm(),
                &HandArm {
                    model: look.model,
                    skin: look.skin,
                    textured: self.skins_loaded,
                    sleeve: true,
                },
            );
            return;
        };
        let held = match pose.using {
            HandUse::Bow { drawn } if worn.item == ITEM_BOW => {
                self.item_icons.held_named(hand::bow_model(drawn), &worn)
            }
            _ => self.item_icons.held(&worn),
        };
        if let Some(held) = held {
            let matrix = pose.item() * display_matrix(&held.model.first_person);
            mesh.hand_item(matrix, &held);
        }
    }

    fn push_inventory_player(&self, mesh: &mut EntityMesh, preview: Option<PlayerPreview>) {
        mesh.clear();
        let Some(preview) = preview else { return };
        if !self.sim.is_active() {
            return;
        }
        if let Some(sample) = self.self_model.sample_at(1.0) {
            let equipment = gear::own_equipment(&self.world.inventory);
            let held = equipment[SLOT_HELD].and_then(|worn| self.item_icons.held(&worn));
            mesh.inventory_player_held(
                &self.own_instance(&sample, &equipment),
                preview.anchor,
                preview.mouse,
                INVENTORY_MODEL_SCALE,
                held.as_ref(),
            );
        }
    }

    fn select_slot(&mut self, slot: u8) {
        self.world.inventory.select(slot);
    }

    fn hud_ping(&self) -> Option<i32> {
        if !self.mods.active(mako_mods::PING) {
            return None;
        }
        let uuid = self.net.as_ref()?.uuid()?;
        self.world.players.get(uuid).map(|player| player.ping)
    }

    fn hud_item_count(&self) -> Option<u16> {
        self.mods
            .active(mako_mods::ITEM_COUNTER)
            .then(|| hud_mods::item_count(&self.mods.config, &self.world.inventory))
    }

    fn scroll_playing(&mut self, delta: MouseScrollDelta) {
        if self.mods.zoom.scroll(wheel_lines(delta)) {
            return;
        }
        let step = -wheel_notches(delta);
        if step != 0 {
            let slot = (i32::from(self.world.inventory.selected()) + step).rem_euclid(9) as u8;
            self.select_slot(slot);
        }
    }

    fn reduced_debug(&self) -> bool {
        self.game_options.reduced_debug_info || self.server_reduced_debug
    }

    fn hud_info(&self) -> HudInfo {
        let player = &self.sim.player;
        let active = self.sim.is_active();
        HudInfo {
            fps: self.fps,
            position: active.then_some((player.x, player.y, player.z)),
            reduced_debug: self.reduced_debug(),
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
            score: self.score,
            saturation: self.saturation,
            absorption: self.absorption,
            armor: (ARMOR_START..ARMOR_START + ARMOR_SLOTS)
                .filter_map(|slot| self.world.inventory.slot(slot))
                .map(|stack| armor_points(stack.item))
                .sum(),
            air: (self.net.is_some()
                && active
                && eye_medium(&self.world, player.eye_position()) == Medium::Water)
                .then_some(self.air),
            poison: self.world.effects.get(EFFECT_POISON).is_some(),
            wither: self.world.effects.get(EFFECT_WITHER).is_some(),
            regeneration: self.world.effects.get(EFFECT_REGENERATION).is_some(),
            hunger: self.world.effects.get(EFFECT_HUNGER).is_some(),
        }
    }

    fn set_grab(&mut self, grab: bool) {
        if !grab {
            self.mods.zoom.cancel();
        }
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
            self.mods.freelook.end();
            self.clicks = 0;
            self.attack_held = false;
            self.use_clicks = 0;
            self.use_held = false;
            self.input.clear();
        }
    }

    fn request_screenshot(&mut self) {
        if let Some(gfx) = &mut self.gfx {
            gfx.renderer.request_screenshot();
        }
    }

    fn finish_screenshot(&mut self, event_loop: &ActiveEventLoop) {
        if self.in_game {
            self.game_frames += 1;
            if let Some(capture) = &self.options.capture {
                if capture.open_chat && self.game_frames == 2 {
                    self.mods.zoom.cancel();
                    self.hud.screen = Screen::Chat(String::new());
                }
                if !self.capture_requested && self.game_frames >= capture.after_frames {
                    self.capture_requested = true;
                    self.request_screenshot();
                    return;
                }
            }
        }
        let Some(shot) = self.gfx.as_mut().and_then(|g| g.renderer.take_screenshot()) else {
            return;
        };
        if let Some(capture) = self
            .options
            .capture
            .clone()
            .filter(|_| self.capture_requested)
        {
            if let Err(error) = screenshot::write_png(&capture.path, &shot) {
                self.error = Some(error);
            } else {
                println!("captured {}", capture.path.display());
            }
            event_loop.exit();
            return;
        }
        let saved = screenshots_dir()
            .and_then(|dir| screenshot::save(&dir, &shot, std::time::SystemTime::now()));
        let now = Instant::now();
        match saved {
            Ok(path) => {
                let name = path
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default();
                let pattern = self
                    .lang
                    .get("screenshot.success")
                    .unwrap_or("Saved screenshot as %s");
                let text = pattern.replacen("%s", &name, 1);
                let spans = chat::legacy(&text, mako_render::rgb(0xffffff));
                self.hud.push_chat(spans, 1, now);
                log::info!("saved screenshot {}", path.display());
            }
            Err(error) => {
                let text = format!("\u{a7}cFailed to save screenshot: {error:#}");
                self.hud
                    .push_chat(chat::legacy(&text, mako_render::rgb(0xffffff)), 1, now);
            }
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
            if self
                .waiting_for_spawn
                .is_some_and(|started| started.elapsed() >= JOIN_STAGE_TIMEOUT)
            {
                log::info!("server did not send a spawn position");
                self.leave_game(Page::Disconnected {
                    reason: "The server logged you in but did not send a spawn position.".into(),
                });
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

        if self.in_game {
            self.day.advance(dt);
        }
        if let Some(gfx) = &mut self.gfx {
            gfx.renderer.set_sky_state(SkyState {
                time: self.day.time(),
                dimension: self.dimension,
            });
            let wanted = self
                .mods
                .config
                .wallpaper
                .picture(self.mods.config.menu_theme);
            match self.wallpaper.poll(wanted) {
                Some(crate::wallpaper::Change::Show(picture)) => {
                    let shown = gfx.renderer.set_theme_image(picture.size, &picture.rgba);
                    let aspect = picture.size.0 as f32 / picture.size.1 as f32;
                    self.wallpaper.set_visible(shown.then_some(aspect), now);
                }
                Some(crate::wallpaper::Change::Clear) => {
                    gfx.renderer.set_theme_image((1, 1), &[0, 0, 0, 0]);
                    self.wallpaper.set_visible(None, now);
                }
                None => {}
            }
            let view = self.wallpaper.view(now);
            self.mod_menu.set_wallpaper(view);
            self.menu.set_wallpaper(view);
        }
        self.update_audio();
        let info = self.hud_info();
        let ping = self.hud_ping();
        let item_count = self.hud_item_count();
        self.hud.advance(dt, &info);
        let render_camera = self.render_camera(dt);
        let cps = (
            self.mods.left_clicks.rate(now),
            self.mods.right_clicks.rate(now),
        );
        let keys = self.input.hud_keys(self.attack_held, self.use_held);
        let sprint = self.sprint_state();
        self.potions.update(&self.world.effects, now);
        let (mut boxes, mut figures, mut hand, mut shadows) = match &mut self.gfx {
            Some(gfx) => (
                std::mem::take(gfx.renderer.boxes_mut()),
                std::mem::take(gfx.renderer.entities_mut()),
                std::mem::take(gfx.renderer.hand_entities_mut()),
                std::mem::take(gfx.renderer.shadows_mut()),
            ),
            None => return,
        };
        self.animator.advance(dt, &self.world.entities);
        if self.sim.is_active() {
            self.self_model.update(dt, &self.sim.player);
        } else {
            self.self_model.clear();
        }
        if self.in_game {
            let visible = self.boss_in_view(&render_camera);
            let gui_width = self.gfx.as_ref().map_or(427.0, |gfx| {
                let (w, h) = gfx.renderer.size();
                w as f32 / self.gui_scale(w, h)
            });
            self.hud
                .server_ui
                .sync(&self.world, &self.font, &self.lang, dt, gui_width, visible);
        }
        self.push_entities(&mut boxes, dt);
        self.push_players(&mut figures, &render_camera);
        self.push_hand(&mut hand, dt);
        self.push_shadows(&mut shadows);
        let (walked, bob) = if self.in_game && !self.view_perspective().is_third() && !self.free_fly
        {
            self.self_model
                .sample()
                .map(|sample| (sample.walked, sample.bob))
                .unwrap_or((0.0, 0.0))
        } else {
            (0.0, 0.0)
        };
        let outline = self.outline_target();
        let own_crack = if self.in_game {
            self.clicker.crack()
        } else {
            None
        };
        collect_cracks(
            &self.world,
            own_crack,
            &mut self.cracks,
            &mut self.outline_boxes,
        );
        let Some(gfx) = &mut self.gfx else { return };
        gfx.renderer.set_outline(outline);
        gfx.renderer.set_cracks(&self.cracks);
        *gfx.renderer.boxes_mut() = boxes;
        *gfx.renderer.entities_mut() = figures;
        *gfx.renderer.hand_entities_mut() = hand;
        *gfx.renderer.shadows_mut() = shadows;
        gfx.renderer.set_view_bob(walked, bob);
        let (width, height) = gfx.renderer.size();
        let ui = gfx.renderer.ui_mut();
        ui.begin(
            width,
            height,
            scale_for(width, height, self.game_options.gui_scale),
        );
        #[cfg(feature = "frame-log")]
        let draw_hud = self.frame_log.is_none();
        #[cfg(not(feature = "frame-log"))]
        let draw_hud = true;
        let mut preview = None;
        let frame = HudFrame {
            font: &self.font,
            items: &self.item_icons,
            inventory: &self.world.inventory,
            lang: &self.lang,
            fps: info.fps,
            ping,
            item_count,
            playtime: now
                .saturating_duration_since(self.session_started_at)
                .as_secs(),
            cps,
            keys,
            position: info.position,
            yaw: info.yaw,
            sprint,
            potions: self.potions.lines(),
            sample: false,
        };
        if self.in_game && self.waiting_for_spawn.is_none() {
            if draw_hud {
                self.hud.covered = self.options_menu.is_open();
                self.hud.editing_layout = self.mod_menu.is_open();
                self.hud
                    .draw(ui, &info, &self.world.inventory, now, self.mods.crosshair);
                if !self.hud.hidden && !self.hud.debug && !self.mod_menu.is_open() {
                    hud_mods::draw_all(
                        ui,
                        &self.mods.config,
                        |id| self.mods.active(id),
                        &frame,
                        &mut self.hud_layout,
                    );
                }
                preview = self.containers.draw(
                    ui,
                    &self.font,
                    &self.world.inventory,
                    &self.item_icons,
                    &self.lang,
                    &self.world.effects,
                );
            }
        } else {
            self.menu
                .draw(ui, &self.font, now, self.mods.config.menu_theme);
        }
        self.options_menu
            .draw(ui, &self.font, &self.game_options, self.sounds.volumes());
        let view = Viewport::new(
            width,
            height,
            scale_for(width, height, self.game_options.gui_scale),
        );
        self.mod_menu.draw(ui, view, &self.mods, &frame);
        let blur = self.mods.config.hud_editor.blur
            && (self.mod_menu.is_open()
                || self.options_menu.is_open()
                || self.hud.screen == Screen::Paused);
        gfx.renderer
            .set_background_blur(self.in_game && self.waiting_for_spawn.is_none() && blur);
        let glass = self.in_game
            && self.waiting_for_spawn.is_none()
            && hud_mods::hud_ids()
                .any(|id| self.mods.active(id) && self.mods.config.flag(id, "blur"));
        gfx.renderer.set_region_blur(glass);
        let mut gui_models = std::mem::take(gfx.renderer.gui_entities_mut());
        self.push_inventory_player(&mut gui_models, preview);
        let Some(gfx) = &mut self.gfx else { return };
        *gfx.renderer.gui_entities_mut() = gui_models;
        self.skins.pump(&gfx.renderer);
        self.mesh_queue.pump(
            &self.world,
            gfx.renderer.world_mut(),
            self.camera.position,
            MESH_BUDGET,
        );
        if !gfx.renderer.render(&render_camera) {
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
        self.finish_screenshot(event_loop);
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
        if matches!(
            event,
            WindowEvent::Focused(false) | WindowEvent::CloseRequested
        ) {
            self.mod_menu.finish_edit(&self.mods);
        }
        if self.global_key(&event) {
            return;
        }
        if self.options_menu.is_open() && self.options_event(&event) {
            return;
        }
        if self.mod_menu.is_open() && self.mod_menu_event(&event) {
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
            WindowEvent::ModifiersChanged(modifiers) => self.shift = modifiers.state().shift_key(),
            WindowEvent::Focused(false) => self.focus_lost(),
            WindowEvent::CursorMoved { position, .. } => {
                if let Some(gfx) = &self.gfx {
                    let (width, height) = gfx.renderer.size();
                    let scale = f64::from(self.gui_scale(width, height));
                    let (x, y) = ((position.x / scale) as f32, (position.y / scale) as f32);
                    self.hud.set_cursor(x, y);
                    self.menu.set_cursor(x, y);
                }
            }
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button: MouseButton::Left,
                ..
            } if !self.in_game || self.waiting_for_spawn.is_some() => {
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
                Screen::Paused
                | Screen::ConfirmLink(_)
                | Screen::Dead { .. }
                | Screen::ConfirmDeathQuit => {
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
                Screen::Chat(_) => {
                    if let Some(gfx) = &mut self.gfx {
                        let height = gfx.renderer.ui_mut().size().1;
                        if let Some(click) = self.hud.chat_click(height) {
                            self.chat_clicked(&click);
                        }
                    }
                }
                Screen::Playing if !self.grabbed => self.set_grab(true),
                Screen::Playing => {
                    if let Some(bind) = Bind::mouse(MouseButton::Left) {
                        self.bind_event(bind, true, false);
                    }
                }
            },
            WindowEvent::MouseInput { state, button, .. } if self.in_game => {
                let pressed = state == ElementState::Pressed;
                if pressed && (!self.grabbed || self.hud.screen != Screen::Playing) {
                    return;
                }
                self.playing_bind(LookTrigger::Mouse(button), pressed, false, false);
            }
            WindowEvent::KeyboardInput { event, .. }
                if !self.in_game || self.waiting_for_spawn.is_some() =>
            {
                let PhysicalKey::Code(code) = event.physical_key else {
                    return;
                };
                if event.state == ElementState::Pressed
                    && let Some(menu_event) = self.menu.key(code, event.text.as_deref(), &self.lang)
                {
                    self.menu_event(menu_event, event_loop);
                }
            }
            WindowEvent::KeyboardInput {
                event,
                is_synthetic,
                ..
            } => {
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
                                self.send_typed_chat(&text);
                                self.open_screen(Screen::Playing);
                            }
                            KeyCode::Backspace => self.hud.backspace(),
                            KeyCode::PageUp => self.hud.page_chat(true),
                            KeyCode::PageDown => self.hud.page_chat(false),
                            _ => {
                                if let Some(typed) = &event.text {
                                    self.hud.type_text(typed);
                                }
                            }
                        }
                    }
                    Screen::Paused | Screen::ConfirmLink(_) | Screen::ConfirmDeathQuit => {
                        if pressed && code == KeyCode::Escape && !event.repeat {
                            self.open_screen(Screen::Playing);
                        }
                    }
                    Screen::Dead { .. } => {}
                    Screen::Playing => {
                        let first = pressed && !event.repeat;
                        match code {
                            KeyCode::Escape if first => {
                                self.open_screen(Screen::Paused);
                                return;
                            }
                            KeyCode::F1 if first => {
                                self.hud.hidden = !self.hud.hidden;
                                return;
                            }
                            KeyCode::F3 if first => {
                                self.hud.debug = !self.hud.debug;
                                return;
                            }
                            KeyCode::ShiftRight if first => {
                                self.open_mod_menu();
                                return;
                            }
                            _ => {}
                        }
                        if self.playing_bind(
                            LookTrigger::Key(code),
                            pressed,
                            event.repeat,
                            is_synthetic,
                        ) || !first
                        {
                            return;
                        }
                        match code {
                            KeyCode::Enter if self.net.is_some() => {
                                self.open_screen(Screen::Chat(String::new()));
                            }
                            KeyCode::KeyF => self.toggle_free_fly(),
                            KeyCode::KeyG => {
                                let flying = self.sim.player.abilities.flying;
                                self.sim.player.set_flying(!flying);
                            }
                            _ => {}
                        }
                    }
                }
            }
            WindowEvent::MouseWheel { delta, .. }
                if self.in_game && matches!(self.hud.screen, Screen::Chat(_)) =>
            {
                let notches = wheel_notches(delta);
                if notches != 0 {
                    self.hud.scroll_chat(notches, self.shift);
                }
            }
            WindowEvent::MouseWheel { delta, .. }
                if self.in_game && self.hud.screen == Screen::Playing =>
            {
                self.scroll_playing(delta);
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
                let (dx, dy) = self.game_options.mouse_delta(delta);
                self.sim.player.sensitivity = self.game_options.sensitivity;
                if !self
                    .mods
                    .freelook
                    .turn(dx, dy, self.game_options.sensitivity)
                {
                    self.sim.player.turn(dx, dy);
                    self.sim.sync_angles(&mut self.camera);
                }
            } else {
                self.camera.rotate(delta.0 as f32, delta.1 as f32);
            }
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        if self.options.smoke {
            self.redraw(event_loop);
            return;
        }
        let Some(gfx) = &self.gfx else {
            return;
        };
        #[cfg(feature = "frame-log")]
        let limit = self
            .frame_log
            .is_none()
            .then(|| self.game_options.fps_limit())
            .flatten();
        #[cfg(not(feature = "frame-log"))]
        let limit = self.game_options.fps_limit();
        match self.limiter.wait_until(Instant::now(), limit) {
            Some(wake) => event_loop.set_control_flow(ControlFlow::WaitUntil(wake)),
            None => {
                event_loop.set_control_flow(ControlFlow::Poll);
                if DRAW_IN_ABOUT_TO_WAIT {
                    self.redraw(event_loop);
                } else {
                    gfx.window.request_redraw();
                }
            }
        }
    }
}

fn refresh_millihertz(window: &Window) -> Option<u32> {
    window
        .current_monitor()
        .or_else(|| window.available_monitors().next())
        .and_then(|monitor| monitor.refresh_rate_millihertz())
}

pub fn collect_cracks(
    world: &World,
    own: Option<([i32; 3], u8)>,
    out: &mut Vec<Crack>,
    scratch: &mut Vec<Aabb>,
) {
    out.clear();
    for (block, stage) in own.into_iter().chain(world.breaks.iter()) {
        if let Some(b) = outline_box(world, block, scratch) {
            out.push(Crack {
                block,
                min: Vec3::new(b.min_x as f32, b.min_y as f32, b.min_z as f32),
                max: Vec3::new(b.max_x as f32, b.max_y as f32, b.max_z as f32),
                stage,
            });
        }
    }
}

pub fn block_outline(
    world: &World,
    eye: [f64; 3],
    (yaw, pitch): (f32, f32),
    creative: bool,
    scratch: &mut Vec<Aabb>,
) -> Option<(Vec3, Vec3)> {
    if eye_medium(world, eye) == Medium::Water {
        return None;
    }
    let picked = pick(
        world,
        eye,
        yaw,
        pitch,
        creative,
        attack_targets(&world.entities),
        scratch,
    );
    let Pick::Block { block, .. } = picked else {
        return None;
    };
    let b = outline_box(world, block, scratch)?;
    Some((
        Vec3::new(b.min_x as f32, b.min_y as f32, b.min_z as f32),
        Vec3::new(b.max_x as f32, b.max_y as f32, b.max_z as f32),
    ))
}

fn shadow_ground(world: &World, position: Vec3) -> Option<f32> {
    let x = position.x.floor() as i32;
    let z = position.z.floor() as i32;
    let y = position.y.floor() as i32;
    for dy in 0..=2 {
        let block_y = y - dy;
        let def = block_def(world.block(x, block_y, z).id());
        if def.kind == RenderKind::Solid && def.occludes {
            return Some((block_y + 1) as f32);
        }
    }
    None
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

#[cfg(test)]
mod tests {
    use super::*;
    use mako_mods::{ModConfig, SettingValue};

    fn zoom_app() -> App {
        let mut app = App::new(Options {
            smoke: true,
            checker: false,
            vsync: false,
            connect: None,
            name: "ZoomTest".to_string(),
            capture: None,
            session: None,
        });
        app.game_options = GameOptions::default();
        app.mods = Mods::new(ModConfig::default(), None);
        app.mods.toggle(mako_mods::ZOOM);
        app.in_game = true;
        app.grabbed = true;
        app.sim.spawn(SPAWN.0, SPAWN.1, SPAWN.2, SPAWN.3, SPAWN.4);
        app.sim.sync_camera(&mut app.camera);
        app
    }

    #[test]
    fn zoom_only_adjusts_the_render_camera_and_routes_its_own_scroll() {
        let mut app = zoom_app();
        let c = LookTrigger::Key(KeyCode::KeyC);
        let before = app.camera;
        let angles = (app.sim.player.yaw, app.sim.player.pitch);
        assert!(!app.playing_bind(c, true, false, true));
        assert_eq!(app.render_camera(0.05).fov_y, before.fov_y);
        assert!(app.playing_bind(c, true, false, false));

        let default_zoom = app.render_camera(0.5);
        assert!(default_zoom.fov_y < before.fov_y);
        assert_eq!(default_zoom.position, before.position);
        assert_eq!(default_zoom.yaw, before.yaw);
        assert_eq!(default_zoom.pitch, before.pitch);
        assert_eq!(app.camera.fov_y, before.fov_y);
        assert_eq!((app.sim.player.yaw, app.sim.player.pitch), angles);
        app.scroll_playing(MouseScrollDelta::LineDelta(0.0, 1.0));
        assert_eq!(app.world.inventory.selected(), 0);
        assert!(app.render_camera(0.5).fov_y < default_zoom.fov_y);

        assert!(app.playing_bind(c, false, false, false));
        app.scroll_playing(MouseScrollDelta::LineDelta(0.0, 1.0));
        assert_eq!(app.world.inventory.selected(), 8);
        assert_eq!(app.render_camera(0.5).fov_y, before.fov_y);

        assert!(app.playing_bind(c, true, false, false));
        assert!(app.render_camera(0.5).fov_y < before.fov_y);
        app.open_screen(Screen::Paused);
        assert_eq!(app.render_camera(0.0).fov_y, before.fov_y);
        app.open_screen(Screen::Playing);
        assert!(app.playing_bind(c, true, true, false));
        assert_eq!(app.render_camera(0.5).fov_y, before.fov_y);
    }

    #[test]
    fn zoom_uses_saved_fov_and_allows_hotbar_scroll_when_configured() {
        let mut app = zoom_app();
        for (key, value) in [
            ("fov_percent", SettingValue::Number(20.0)),
            ("scroll", SettingValue::Bool(false)),
            ("smooth", SettingValue::Bool(false)),
        ] {
            assert!(app.mods.config.set_value(mako_mods::ZOOM, key, value));
        }
        app.mods.changed();

        let c = LookTrigger::Key(KeyCode::KeyC);
        let normal = app.render_camera(0.0).fov_y;
        assert!(app.playing_bind(c, true, false, false));
        assert_eq!(app.render_camera(0.0).fov_y, normal * 0.2);
        app.scroll_playing(MouseScrollDelta::LineDelta(0.0, 1.0));
        assert_eq!(app.world.inventory.selected(), 8);
        assert_eq!(app.render_camera(0.0).fov_y, normal * 0.2);
        assert!(app.playing_bind(c, false, false, false));
        assert_eq!(app.render_camera(0.0).fov_y, normal);
    }

    #[test]
    fn losing_focus_pauses_only_when_no_menu_is_open() {
        let mut app = zoom_app();
        app.mod_menu.open(crate::mod_menu::Page::HudEditor);
        app.focus_lost();
        assert_eq!(app.hud.screen, Screen::Playing);
        app.mod_menu.close();
        app.options_menu.open(true, None);
        app.focus_lost();
        assert_eq!(app.hud.screen, Screen::Playing);
        app.options_menu = OptionsMenu::new();
        app.focus_lost();
        assert_eq!(app.hud.screen, Screen::Paused);
    }

    #[test]
    fn zoom_rebinds_without_stealing_gameplay_or_freelook_keys() {
        let mut app = zoom_app();
        let normal = app.camera.fov_y;
        let c = LookTrigger::Key(KeyCode::KeyC);
        let mouse = LookTrigger::Mouse(MouseButton::Back);
        assert!(
            app.mods
                .config
                .set_value(mako_mods::ZOOM, "key", SettingValue::Choice(3))
        );
        assert!(!app.playing_bind(c, true, false, false));
        assert!(app.playing_bind(mouse, true, false, false));
        assert!(app.render_camera(0.5).fov_y < normal);
        assert!(app.playing_bind(mouse, false, false, false));
        assert_eq!(app.render_camera(0.5).fov_y, normal);

        assert_eq!(
            app.game_options.keys.set(Action::Attack, Bind::Mouse(3)),
            Ok(())
        );
        assert!(app.playing_bind(mouse, true, false, false));
        assert!(app.attack_held);
        assert_eq!(app.render_camera(0.5).fov_y, normal);
        assert!(app.playing_bind(mouse, false, false, false));
        assert!(!app.attack_held);

        assert_eq!(
            app.game_options.keys.set(Action::Attack, Bind::Mouse(0)),
            Ok(())
        );
        assert!(app.playing_bind(mouse, true, false, false));
        assert!(app.render_camera(0.5).fov_y < normal);
        app.mods.toggle(mako_mods::FREELOOK);
        assert!(
            app.mods
                .config
                .set_value(mako_mods::FREELOOK, "key", SettingValue::Choice(3))
        );
        assert!(app.playing_bind(mouse, false, false, false));
        assert_eq!(app.render_camera(0.5).fov_y, normal);
        assert!(app.playing_bind(mouse, true, false, false));
        assert!(app.mods.freelook.is_active());
        assert_eq!(app.render_camera(0.5).fov_y, normal);
    }

    #[test]
    fn shadow_ground_sits_on_the_highest_solid_block_below_the_feet() {
        let mut world = World::new();
        world.insert_column(
            mako_world::ColumnPos { x: 0, z: 0 },
            mako_world::Column::empty(),
        );
        world.set_block(0, 64, 0, mako_world::BlockState::new(1, 0));
        assert_eq!(shadow_ground(&world, Vec3::new(0.5, 65.0, 0.5)), Some(65.0));
        assert_eq!(shadow_ground(&world, Vec3::new(0.5, 66.5, 0.5)), Some(65.0));
        assert_eq!(shadow_ground(&world, Vec3::new(0.5, 68.0, 0.5)), None);
        assert_eq!(shadow_ground(&world, Vec3::new(5.5, 65.0, 5.5)), None);
    }

    #[test]
    fn reduced_debug_hides_coordinates_when_either_flag_is_set() {
        let mut app = zoom_app();
        assert!(!app.reduced_debug());
        assert!(!app.hud_info().reduced_debug);
        app.game_options.reduced_debug_info = true;
        assert!(app.reduced_debug());
        assert!(app.hud_info().reduced_debug);
        app.game_options.reduced_debug_info = false;
        app.server_reduced_debug = true;
        assert!(app.reduced_debug());
        assert!(app.hud_info().reduced_debug);
    }

    #[test]
    fn client_settings_carry_the_vanilla_fields() {
        let mut app = zoom_app();
        app.game_options.lang = "cs_CZ".into();
        app.game_options.render_distance = 9;
        app.game_options.chat_visibility = crate::game_options::ChatVisibility::CommandsOnly;
        app.game_options.chat_colors = false;
        app.game_options
            .set_skin_part(crate::game_options::SkinPart::Hat, false);
        let settings = app.client_settings();
        assert_eq!(settings.locale, "cs_CZ");
        assert_eq!(settings.view_distance, 9);
        assert_eq!(settings.chat_mode, 1);
        assert!(!settings.chat_colors);
        assert_eq!(settings.skin_parts, 0x7f & !0x40);
    }
}
