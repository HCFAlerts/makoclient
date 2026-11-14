use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

use anyhow::{Context, Result};
use glam::Vec3;
use mako_render::first_person::HandPose;
use mako_render::player_model::display_matrix;
use mako_render::{
    ARMOUR_SLOTS, Camera, Cape, CapeSwing, Dimension, HandArm, INVENTORY_MODEL_SCALE,
    PlayerInstance, PlayerPose, Renderer, SkyState, mesh_sections,
};

use crate::app::{
    block_outline, collect_cracks, load_armour, load_atlas, load_gui_atlas, load_panorama_textures,
    load_skins, load_sky_textures, load_translations,
};
use crate::chat::Translations;
use crate::containers::ContainerUi;
use crate::demo::{LIGHTING_SPAWN, SPAWN, demo_world, lighting_world, section_positions};
use crate::font::BitmapFont;
use crate::game_options::GameOptions;
use crate::gear;
use crate::hud::{Hud, HudInfo, gui_scale};
use crate::hud_mods::{self, HudFrame, Keys, PotionLine, SprintState};
use crate::items::ItemIcons;
use crate::mod_menu::{ModMenu, Page as ModPage, Viewport};
use crate::mods::Mods;
use crate::net::WindowUpdate;
use crate::options_menu::{OptionsMenu, Page};
use crate::sim::Sim;
use mako_world::{
    BlockState, EQUIPMENT_SLOTS, Effect, Effects, Inventory, ItemStack, SKIN_PARTS_ALL, SLOT_HELD,
    SkinModel, World, Worn,
};

pub struct Scene<'a> {
    pub name: Option<&'a str>,
    pub cursor: Option<(f32, f32)>,
    pub skin: Option<&'a Path>,
    pub cape: Option<&'a Path>,
}

fn stack(item: u16, count: u8, damage: i16, ench: &[(i16, i16)]) -> Option<ItemStack> {
    let mut stack = ItemStack::new(item, count, damage);
    stack.enchantments = ench
        .iter()
        .map(|&(id, level)| mako_world::Enchantment { id, level })
        .collect();
    stack.tag_hash = u64::from(!ench.is_empty());
    Some(stack)
}

fn kit() -> Vec<Option<ItemStack>> {
    let mut items = vec![None; 45];
    items[36] = stack(276, 1, 120, &[(16, 5), (20, 2)]);
    items[37] = stack(261, 1, 40, &[(48, 3)]);
    items[38] = stack(322, 3, 1, &[]);
    items[39] = stack(1, 64, 0, &[]);
    items[40] = stack(5, 32, 0, &[]);
    items[41] = stack(35, 16, 14, &[]);
    items[42] = stack(262, 64, 0, &[]);
    items[43] = stack(373, 1, 8226, &[]);
    items[44] = stack(364, 12, 0, &[]);
    items[5] = stack(310, 1, 20, &[(0, 4)]);
    items[6] = stack(311, 1, 0, &[]);
    items[9] = stack(2, 64, 0, &[]);
    items[10] = stack(17, 64, 1, &[]);
    items[11] = stack(54, 8, 0, &[]);
    items[12] = stack(61, 4, 0, &[]);
    items[13] = stack(263, 16, 0, &[]);
    items[14] = stack(351, 5, 4, &[]);
    items[15] = stack(264, 7, 0, &[]);
    items
}

fn chest(player: &[Option<ItemStack>]) -> Vec<Option<ItemStack>> {
    let mut items = vec![None; 63];
    items[0] = stack(1, 64, 0, &[]);
    items[1] = stack(4, 32, 0, &[]);
    items[2] = stack(267, 1, 0, &[]);
    items[3] = stack(260, 16, 0, &[]);
    items[9] = stack(368, 16, 0, &[]);
    items[10] = stack(332, 16, 0, &[]);
    items[11] = stack(276, 1, 0, &[(16, 2)]);
    items[12] = stack(35, 64, 3, &[]);
    items[13] = stack(95, 12, 5, &[]);
    items[14] = stack(44, 8, 3, &[]);
    items[26] = stack(138, 1, 0, &[]);
    items[27..54].clone_from_slice(&player[9..36]);
    items[54..63].clone_from_slice(&player[36..45]);
    items
}

fn snapshot_effects(scene: &Scene) -> Effects {
    let mut effects = Effects::default();
    if scene.name == Some("inventory-effects") {
        for (id, amplifier, duration) in [(1, 1, 1800), (10, 0, 900), (12, 0, 32767)] {
            effects.apply(Effect {
                id,
                amplifier,
                duration,
            });
        }
    }
    effects
}

fn windows(scene: &Scene, inv: &mut Inventory, lang: &Translations) -> ContainerUi {
    let mut ui = ContainerUi::new();
    let player = kit();
    let mut updates = vec![WindowUpdate::Items {
        window_id: 0,
        items: player.clone(),
    }];
    match scene.name {
        Some("chest") => {
            updates.push(WindowUpdate::Open {
                id: 1,
                kind: "minecraft:container".into(),
                title: "{\"text\":\"Kit menu\"}".into(),
                slots: 27,
            });
            updates.push(WindowUpdate::Items {
                window_id: 1,
                items: chest(&player),
            });
        }
        Some("inventory" | "inventory-effects") => {
            ui.open_inventory();
        }
        _ => {}
    }
    ui.apply(inv, updates, lang);
    if let Some((x, y)) = scene.cursor {
        ui.mouse_moved(x, y);
    }
    ui
}

fn options_scene(scene: &Scene) -> Option<OptionsMenu> {
    let (page, in_game) = match scene.name? {
        "options" => (Page::Main, true),
        "options-title" => (Page::Main, false),
        "options-sound" => (Page::Sound, true),
        "options-video" => (Page::Video, true),
        "options-controls" => (Page::Controls, true),
        _ => return None,
    };
    let mut menu = OptionsMenu::new();
    menu.open(in_game, Some(2));
    menu.show(page);
    if let Some((x, y)) = scene.cursor {
        let mut options = GameOptions::default();
        let volumes = mako_audio::Volumes::default();
        menu.set_cursor(x, y, (0.0, 0.0), &mut options, &volumes);
    }
    Some(menu)
}

fn scene_icon() -> mako_assets::Image {
    let size = crate::favicon::SIZE;
    let mut rgba = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..size {
        for x in 0..size {
            let border = x < 2 || y < 2 || x >= size - 2 || y >= size - 2;
            let pixel = if border {
                [0xe0, 0xf7, 0xfa, 0xff]
            } else if (x + y) / 10 % 2 == 0 {
                [0x2e, 0xc4, 0xb6, 0xff]
            } else {
                [0x0d, 0x1b, 0x2a, 0xff]
            };
            rgba.extend_from_slice(&pixel);
        }
    }
    mako_assets::Image {
        width: size,
        height: size,
        rgba,
    }
}

fn scene_ping(
    motd: &str,
    online: i32,
    max: i32,
    millis: u128,
    lang: &Translations,
) -> crate::menu::Ping {
    let json = serde_json::json!({ "text": motd }).to_string();
    crate::menu::Ping::Online {
        motd: crate::chat::parse(&json, lang),
        online,
        max,
        millis,
        version: "1.8.9".into(),
        protocol: mako_protocol::PROTOCOL_VERSION,
        favicon: None,
    }
}

fn servers_scene(
    menu: &mut crate::menu::Menu,
    name: &str,
    size: (f32, f32),
    lang: &Arc<Translations>,
) {
    let entry = |name: &str, address: &str, icon: Option<String>| crate::menu::ServerEntry {
        name: name.into(),
        address: address.into(),
        icon,
    };
    let icon = crate::favicon::data_url(&scene_icon()).unwrap_or_default();
    let mut servers = vec![
        entry("Local test server", "127.0.0.1:25570", Some(icon)),
        entry("Practice", "practice.example.net", None),
    ];
    if name != "servers" {
        servers.push(entry("Duels", "duels.example.net", None));
    }
    menu.servers = servers;
    menu.set_ping(0, scene_ping("Mako practice and duels", 12, 100, 24, lang));
    menu.set_ping(1, scene_ping("Waiting for players", 3, 20, 180, lang));
    if name == "servers" {
        let address = std::net::SocketAddrV4::new(std::net::Ipv4Addr::new(192, 168, 1, 42), 25565);
        menu.set_lan_games(vec![crate::lan::Game::new("My World", address)]);
    }
    menu.page = crate::menu::Page::Servers { selected: Some(0) };
    let left = size.0 / 2.0 - 152.5;
    match name {
        "servers-drag" => {
            menu.set_cursor(left + 150.0, 50.0);
            menu.click(size, lang);
            menu.set_cursor(left + 150.0, 122.0);
            menu.drag_move(size);
        }
        "servers-hover" => menu.set_cursor(left + 18.0, 86.0),
        _ => {}
    }
}

const SKY_RENDER_DISTANCE: u32 = 6;
const PANORAMA_SCENE_SECONDS: f64 = 12.5;

fn sky_scene(name: Option<&str>) -> Option<(f64, f32, f32)> {
    match name? {
        "sky-noon" => Some((6000.0, 0.0, 1.2)),
        "sky-sunset" => Some((12300.0, std::f32::consts::FRAC_PI_2, 0.2)),
        "sky-night" => Some((18000.0, 0.0, 1.2)),
        _ => None,
    }
}

const SCENE_POTIONS: [PotionLine; 3] = [
    PotionLine {
        id: 1,
        amplifier: 1,
        ticks: 1780,
    },
    PotionLine {
        id: 5,
        amplifier: 0,
        ticks: 610,
    },
    PotionLine {
        id: 12,
        amplifier: 0,
        ticks: 5200,
    },
];

const SERVER_RULES: &[u8] = br#"{"v":1,"type":"disable","mods":[{"id":"freelook","reason":"Freelook is not allowed in ranked games."},{"id":"coordinates","reason":"Coordinates are hidden during UHC."}]}"#;

fn mods_scene(scene: &Scene) -> Option<(Mods, Option<ModMenu>)> {
    let name = scene.name?;
    let page = match name {
        "mods-hud" | "inventory-hud" | "mods-glass" => None,
        "mods-hub" | "mods-menu" | "mods-mixed" | "mods-server" | "mods-sakura" => {
            Some(ModPage::Mods)
        }
        "crosshair-editor" => Some(ModPage::Mod(
            mako_mods::BUILTIN
                .iter()
                .position(|info| info.id == mako_mods::CUSTOM_CROSSHAIR)?,
        )),
        "mods-settings" => Some(ModPage::Mod(0)),
        "mods-general" => Some(ModPage::Settings),
        "themes" | "themes-sakura" | "themes-title" => Some(ModPage::Themes),
        "hud-editor"
        | "hud-editor-resize"
        | "inventory-hud-editor"
        | "hud-editor-sakura"
        | "hub-sakura" => Some(ModPage::HudEditor),
        _ => return None,
    };
    let mut config = mako_mods::ModConfig::default();
    if matches!(
        name,
        "themes-sakura" | "themes-title" | "hud-editor-sakura" | "hub-sakura" | "mods-sakura"
    ) {
        config.menu_theme = mako_mods::MenuTheme::Sakura;
    }
    if matches!(name, "mods-mixed" | "mods-sakura") {
        config.set_favorite(mako_mods::KEYSTROKES, true);
        config.set_favorite(mako_mods::FPS, true);
    }
    for info in mako_mods::BUILTIN {
        let wanted = if name == "mods-mixed" {
            matches!(
                info.id,
                mako_mods::KEYSTROKES | mako_mods::FPS | mako_mods::COORDINATES
            )
        } else {
            info.hud.is_some()
                && (!matches!(
                    name,
                    "inventory-hud" | "inventory-hud-editor" | "hud-editor-sakura"
                ) || matches!(info.id, mako_mods::ITEM_COUNTER | mako_mods::PLAYTIME))
        };
        if wanted {
            config.set_enabled(info.id, true);
        }
    }
    if name == "mods-hud" {
        config.set_enabled(mako_mods::CUSTOM_CROSSHAIR, true);
    }
    if name == "mods-glass" {
        for id in [
            mako_mods::KEYSTROKES,
            mako_mods::FPS,
            mako_mods::CPS,
            mako_mods::COORDINATES,
            mako_mods::PING,
        ] {
            config.set_value(id, "blur", mako_mods::SettingValue::Bool(true));
        }
    }
    if name == "crosshair-editor" {
        config.set_enabled(mako_mods::CUSTOM_CROSSHAIR, true);
        config.set_crosshair_pixels(Some(mako_mods::CrosshairPixels::default()));
    }
    if name == "hud-editor-resize" {
        config.set_placement(
            mako_mods::FPS,
            Some(mako_mods::Placement {
                x: 0.5,
                y: 0.4,
                scale: 3.0,
            }),
        );
    }
    let mut mods = Mods::new(config, None);
    mods.sprint.press();
    if name == "mods-server" {
        mods.receive(mako_mods::control::CHANNEL, SERVER_RULES);
    }
    let menu = page.map(|page| {
        let mut menu = ModMenu::new();
        if name == "themes-title" {
            menu.open_themes();
        } else {
            menu.open(page);
        }
        menu
    });
    Some((mods, menu))
}

fn load_wallpaper(
    renderer: &mut Renderer,
    theme: mako_mods::MenuTheme,
    wallpaper: mako_mods::Wallpaper,
) -> Option<(f32, f32)> {
    let picture = crate::wallpaper::decode(wallpaper.picture(theme)?)?;
    renderer
        .set_theme_image(picture.size, &picture.rgba)
        .then(|| (picture.size.0 as f32 / picture.size.1 as f32, 1.0))
}

const OUTLINE_LOOK: (f32, f32) = (-20.0, 35.0);
const CRACK_SPAWN: (f64, f64, f64, f32, f32) = (17.5, 61.0, 16.0, 180.0, 12.0);
const CRACK_ROW_Z: i32 = 12;
const CRACK_FIRST_X: i32 = 15;
const CRACK_BOTTOM_Y: i32 = 61;

fn crack_blocks(world: &mut World) {
    let stone = BlockState::new(1, 0);
    let planks = BlockState::new(5, 0);
    for stage in 0..10 {
        let x = CRACK_FIRST_X + stage % 5;
        let y = CRACK_BOTTOM_Y + stage / 5;
        let state = if stage < 5 { stone } else { planks };
        world.set_block(x, y, CRACK_ROW_Z, state);
        world.breaks.set(
            stage + 1,
            [x, y, CRACK_ROW_Z],
            i8::try_from(stage).unwrap_or(0),
        );
    }
}

const SKIN_SLOT: u16 = 0;
const CAPE_SLOT: u16 = 1;

fn load_custom(renderer: &Renderer, scene: &Scene) -> Result<(Option<u16>, Option<u16>)> {
    let mut slots = (None, None);
    if let Some(path) = scene.skin {
        let bytes =
            std::fs::read(path).with_context(|| format!("cannot read {}", path.display()))?;
        let image = mako_assets::player_skin(&bytes)?;
        slots.0 = renderer
            .set_skin_slot(SKIN_SLOT, &image)
            .then_some(SKIN_SLOT);
    }
    if let Some(path) = scene.cape {
        let bytes =
            std::fs::read(path).with_context(|| format!("cannot read {}", path.display()))?;
        let image = mako_assets::player_cape(&bytes)?;
        slots.1 = renderer
            .set_skin_slot(CAPE_SLOT, &image)
            .then_some(CAPE_SLOT);
    }
    Ok(slots)
}

fn snapshot_player(
    position: Vec3,
    body_yaw: f32,
    model: SkinModel,
    (skin, cape): (Option<u16>, Option<u16>),
    textured: bool,
) -> PlayerInstance {
    PlayerInstance {
        position,
        body_yaw,
        pose: PlayerPose {
            limb_swing: 1.0,
            limb_amount: 0.4,
            ..PlayerPose::default()
        },
        model,
        textured,
        hurt: false,
        skin,
        cape: cape.map(|slot| Cape {
            slot,
            swing: CapeSwing::new([0.0, 0.0, 0.0], body_yaw, 0.0, 0.0, false),
        }),
        layers: SKIN_PARTS_ALL,
        local: false,
        armour: [None; ARMOUR_SLOTS],
    }
}

struct Fighter {
    dx: f32,
    yaw: f32,
    armour: Option<(u8, Option<u32>)>,
    held: Option<Worn>,
    using: bool,
    model: SkinModel,
}

fn hand_scene(renderer: &mut Renderer, icons: &ItemIcons, name: &str, textured: bool) {
    let pose = HandPose::default();
    let mesh = renderer.hand_entities_mut();
    mesh.clear();
    let worn = match name {
        "hand-sword" => Some(Worn::plain(276)),
        "hand-block" => Some(Worn::plain(1)),
        _ => None,
    };
    let Some(worn) = worn else {
        mesh.hand_arm(
            pose.arm(),
            &HandArm {
                model: SkinModel::Classic,
                skin: None,
                textured,
                sleeve: true,
            },
        );
        return;
    };
    if let Some(held) = icons.held(&worn) {
        mesh.hand_item(
            pose.item() * display_matrix(&held.model.first_person),
            &held,
        );
    }
}

fn armour_scene(renderer: &mut Renderer, icons: &ItemIcons, textured: bool) {
    let (x, y, z) = (SPAWN.0 as f32, SPAWN.1 as f32, SPAWN.2 as f32);
    let mut stone = Worn::plain(1);
    stone.damage = 0;
    let mut enchanted = Worn::plain(276);
    enchanted.enchanted = true;
    let fighters = [
        Fighter {
            dx: -1.9,
            yaw: 140.0,
            armour: Some((3, None)),
            held: Some(enchanted),
            using: false,
            model: SkinModel::Classic,
        },
        Fighter {
            dx: -0.95,
            yaw: 210.0,
            armour: Some((2, None)),
            held: Some(stone),
            using: false,
            model: SkinModel::Slim,
        },
        Fighter {
            dx: 0.0,
            yaw: 165.0,
            armour: Some((0, Some(0xb02e26))),
            held: Some(Worn::plain(261)),
            using: true,
            model: SkinModel::Classic,
        },
        Fighter {
            dx: 0.95,
            yaw: 195.0,
            armour: Some((4, None)),
            held: Some(Worn::plain(267)),
            using: true,
            model: SkinModel::Classic,
        },
        Fighter {
            dx: 1.9,
            yaw: 145.0,
            armour: Some((1, None)),
            held: Some(Worn::plain(322)),
            using: false,
            model: SkinModel::Slim,
        },
    ];
    let mesh = renderer.entities_mut();
    mesh.clear();
    for fighter in fighters {
        let mut equipment = [None; EQUIPMENT_SLOTS];
        equipment[SLOT_HELD] = fighter.held;
        if let Some((material, dye)) = fighter.armour {
            let first = 298 + u16::from(material) * 4;
            for (slot, place) in equipment.iter_mut().enumerate().skip(1) {
                let mut worn = Worn::plain(first + (4 - slot) as u16);
                worn.dye = dye;
                *place = Some(worn);
            }
        }
        let mut player = snapshot_player(
            Vec3::new(x + fighter.dx, y, z + 3.2),
            fighter.yaw,
            fighter.model,
            (None, None),
            textured,
        );
        player.pose.arm = gear::arm_pose(fighter.held.as_ref(), fighter.using);
        player.armour = gear::armour_from(&equipment);
        let held = fighter.held.and_then(|worn| icons.held(&worn));
        mesh.player_held(&player, held.as_ref());
    }
}

fn push_players(renderer: &mut Renderer, scene: &Scene, textured: bool) -> Result<()> {
    let custom = load_custom(renderer, scene)?;
    let custom_model = if scene.name == Some("players-slim") {
        SkinModel::Slim
    } else {
        SkinModel::Classic
    };
    let (x, y, z) = (SPAWN.0 as f32, SPAWN.1 as f32, SPAWN.2 as f32);
    let mesh = renderer.entities_mut();
    mesh.clear();
    let at = |dx: f32| Vec3::new(x + dx, y, z + 4.0);
    mesh.player(&snapshot_player(
        at(2.0),
        180.0,
        SkinModel::Classic,
        (None, None),
        textured,
    ));
    mesh.player(&snapshot_player(
        at(0.7),
        180.0,
        SkinModel::Slim,
        (None, None),
        textured,
    ));
    mesh.player(&snapshot_player(
        at(-0.7),
        150.0,
        custom_model,
        custom,
        textured,
    ));
    mesh.player(&snapshot_player(
        at(-2.0),
        20.0,
        custom_model,
        custom,
        textured,
    ));
    Ok(())
}

pub fn run(path: &Path, width: u32, height: u32, scene: &Scene) -> Result<()> {
    let atlas = load_atlas(false);
    let instance =
        wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle().with_env());
    let mut renderer = pollster::block_on(Renderer::offscreen(&instance, (width, height), &atlas))?;
    let mut font = BitmapFont::from_atlas(&[]);
    let mut hud = Hud::new(font.clone());
    if let Some((gui, icons)) = load_gui_atlas() {
        renderer.set_gui_atlas(&gui);
        font = BitmapFont::from_atlas(&gui);
        hud = Hud::new(font.clone());
        hud.items = Arc::new(icons);
    }
    let lit_scene = matches!(scene.name, Some("lighting" | "lighting-night"));
    let mut world = if lit_scene {
        lighting_world()
    } else {
        demo_world()
    };
    let breaking = scene.name == Some("break-crack");
    if breaking {
        crack_blocks(&mut world);
    }
    let lang = Arc::new(load_translations());
    let mut inventory = world.inventory.clone();
    let mut containers = windows(scene, &mut inventory, &lang);
    let effects = snapshot_effects(scene);
    let icons = hud.items.clone();
    for (pos, mesh) in mesh_sections(&world, &section_positions(&world)) {
        renderer.world_mut().update_section(pos, mesh);
    }
    let mut sim = Sim::new();
    let spawn = if lit_scene {
        LIGHTING_SPAWN
    } else if breaking {
        CRACK_SPAWN
    } else {
        SPAWN
    };
    sim.spawn(spawn.0, spawn.1, spawn.2, spawn.3, spawn.4);
    if scene.name == Some("lighting-night") {
        renderer.set_sky_state(SkyState {
            time: 18000.0,
            dimension: Dimension::Overworld,
        });
    }
    let mut camera = Camera::new(Vec3::ZERO, 0.0, 0.0);
    if scene.name == Some("outline") {
        sim.player.yaw = OUTLINE_LOOK.0;
        sim.player.pitch = OUTLINE_LOOK.1;
        let mut scratch = Vec::new();
        let player = &sim.player;
        let target = block_outline(
            &world,
            player.eye_position(),
            (player.yaw, player.pitch),
            false,
            &mut scratch,
        );
        renderer.set_outline(target);
    }
    if breaking {
        let mut cracks = Vec::new();
        collect_cracks(&world, None, &mut cracks, &mut Vec::new());
        renderer.set_cracks(&cracks);
    }
    sim.sync_camera(&mut camera);
    let sky = sky_scene(scene.name);
    if let Some((time, yaw, pitch)) = sky {
        renderer.set_sky_state(SkyState {
            time,
            dimension: Dimension::Overworld,
        });
        renderer.set_render_distance(Some(SKY_RENDER_DISTANCE));
        camera.yaw = yaw;
        camera.pitch = pitch;
    }
    let info = HudInfo {
        health: Some(20.0),
        food: Some(20),
        experience: Some((0.35, 7)),
        survival: true,
        ..HudInfo::default()
    };
    let menu = options_scene(scene);
    if menu.is_some() {
        hud.screen = crate::hud::Screen::Paused;
        hud.covered = true;
    }
    if scene.name == Some("pause") {
        hud.screen = crate::hud::Screen::Paused;
        if let Some((x, y)) = scene.cursor {
            hud.set_cursor(x, y);
        }
    }
    let mut info = info;
    if scene.name == Some("hud-vitals") {
        info.health = Some(13.0);
        info.food = Some(15);
        info.armor = 17;
        info.absorption = 7.0;
        info.poison = true;
        info.hunger = true;
        info.air = Some(170);
    }
    if let Some(name @ ("death" | "death-hardcore" | "death-quit")) = scene.name {
        hud.set_lang(lang.clone());
        hud.hardcore = name == "death-hardcore";
        hud.screen = if name == "death-quit" {
            crate::hud::Screen::ConfirmDeathQuit
        } else {
            crate::hud::Screen::Dead {
                buttons_at: Instant::now(),
            }
        };
        info.health = Some(0.0);
        info.score = 42;
        if let Some((x, y)) = scene.cursor {
            hud.set_cursor(x, y);
        }
    }
    load_sky_textures(&mut renderer);
    let textured = load_skins(&renderer);
    load_armour(&renderer);
    if matches!(scene.name, Some("players" | "players-slim")) {
        push_players(&mut renderer, scene, textured)?;
    }
    if scene.name == Some("players-armour") {
        armour_scene(&mut renderer, &icons, textured);
    }
    if let Some(name @ ("hand-empty" | "hand-sword" | "hand-block")) = scene.name {
        hand_scene(&mut renderer, &icons, name, textured);
    }
    let custom = load_custom(&renderer, scene)?;
    let mut mod_scene = mods_scene(scene);
    let scale = gui_scale(width, height);
    let view = Viewport::new(width, height, scale);
    let frame = HudFrame {
        font: &font,
        items: &icons,
        inventory: &inventory,
        lang: &lang,
        fps: 240,
        ping: Some(42),
        item_count: mod_scene
            .as_ref()
            .map(|(mods, _)| hud_mods::item_count(&mods.config, &inventory)),
        playtime: 754,
        cps: (9, 3),
        keys: Keys {
            forward: true,
            attack: true,
            ..Keys::default()
        },
        position: Some((sim.player.x, sim.player.y, sim.player.z)),
        yaw: sim.player.yaw,
        sprint: SprintState::Toggled,
        potions: &SCENE_POTIONS,
        sample: false,
    };
    if let Some((mods, Some(menu))) = &mut mod_scene {
        menu.set_wallpaper(load_wallpaper(
            &mut renderer,
            mods.config.menu_theme,
            mods.config.wallpaper,
        ));
    }
    let title_theme = if scene.name == Some("title-sakura") {
        mako_mods::MenuTheme::Sakura
    } else {
        mako_mods::MenuTheme::default()
    };
    let panorama_scene = matches!(scene.name, Some("title-panorama" | "servers-panorama"));
    let panorama_ready = panorama_scene && load_panorama_textures(&mut renderer);
    if panorama_ready {
        renderer.set_panorama(true, PANORAMA_SCENE_SECONDS);
    }
    let title_wallpaper = if matches!(scene.name, Some("title" | "title-sakura"))
        || (scene.name == Some("title-panorama") && !panorama_ready)
    {
        load_wallpaper(&mut renderer, title_theme, mako_mods::Wallpaper::Theme)
    } else {
        None
    };
    let ui = renderer.ui_mut();
    if let Some((mods, Some(menu))) = &mut mod_scene {
        ui.begin(width, height, scale);
        menu.draw(ui, view, mods, &frame);
        if let Some((x, y)) = scene.cursor {
            menu.cursor(x * scale, y * scale, view, mods, &frame);
        }
        if scene.name == Some("hud-editor-sakura") {
            let editing = HudFrame {
                sample: true,
                ..frame
            };
            let mut layout = Vec::new();
            hud_mods::layout(
                &mods.config,
                |id| mods.active(id),
                &editing,
                (ui.size(), scale),
                &mut layout,
            );
            if let Some((_, rect, _)) = layout
                .into_iter()
                .find(|(id, ..)| *id == mako_mods::ITEM_COUNTER)
            {
                menu.cursor(
                    (rect.x + rect.w / 2.0) * scale,
                    (rect.y + rect.h / 2.0) * scale,
                    view,
                    mods,
                    &frame,
                );
                menu.press(winit::event::MouseButton::Left, view, mods, &frame);
                menu.cursor(width as f32 / 2.0, height as f32 / 2.0, view, mods, &frame);
                menu.skip_animation();
            }
        }
    }
    ui.begin(width, height, scale);
    if sky.is_none()
        && !matches!(
            scene.name,
            Some("themes-title" | "title-panorama" | "servers-panorama")
        )
    {
        hud.editing_layout = mod_scene.as_ref().is_some_and(|(_, menu)| menu.is_some());
        let crosshair = mod_scene.as_ref().and_then(|(mods, _)| mods.crosshair);
        hud.draw(ui, &info, &inventory, Instant::now(), crosshair);
    }
    if let Some((mods, menu)) = &mut mod_scene {
        if menu.is_none() {
            let mut layout = Vec::new();
            hud_mods::draw_all(ui, &mods.config, |id| mods.active(id), &frame, &mut layout);
        }
        if let Some(menu) = menu {
            menu.draw(ui, view, mods, &frame);
        }
    }
    let preview = containers.draw(ui, &font, &inventory, &icons, &lang, &effects);
    if let Some(menu) = menu {
        let volumes = mako_audio::Volumes::default();
        menu.draw(ui, &font, &GameOptions::default(), &volumes);
    }
    if let Some(
        name @ ("title" | "title-sakura" | "servers" | "servers-drag" | "servers-hover"
        | "title-panorama" | "servers-panorama"),
    ) = scene.name
    {
        let mut title = crate::menu::Menu::new("MakoDev");
        title.set_wallpaper(title_wallpaper);
        title.set_panorama(panorama_ready);
        if name.starts_with("servers") {
            servers_scene(
                &mut title,
                name,
                (width as f32 / scale, height as f32 / scale),
                &lang,
            );
        }
        if let Some((x, y)) = scene.cursor {
            title.set_cursor(x, y);
        }
        title.draw(ui, &font, std::time::Instant::now(), title_theme);
        title.pump_icons(&renderer);
    }
    if let Some(preview) = preview {
        let mut own = snapshot_player(Vec3::ZERO, 0.0, SkinModel::Classic, custom, textured);
        let equipment = gear::own_equipment(&inventory);
        own.pose = PlayerPose {
            arm: gear::arm_pose(equipment[SLOT_HELD].as_ref(), false),
            ..PlayerPose::default()
        };
        own.local = true;
        own.armour = gear::armour_from(&equipment);
        let held = equipment[SLOT_HELD].and_then(|worn| icons.held(&worn));
        renderer.gui_entities_mut().inventory_player_held(
            &own,
            preview.anchor,
            preview.mouse,
            INVENTORY_MODEL_SCALE,
            held.as_ref(),
        );
    }
    if let Some((mods, Some(menu))) = &mod_scene {
        renderer.set_background_blur(menu.blur_background(mods));
    }
    if scene.name == Some("mods-glass") {
        renderer.set_region_blur(true);
    }
    let image = renderer.capture(&camera)?;
    let png = mako_assets::encode_png(&image)?;
    std::fs::write(path, png).with_context(|| format!("cannot write {}", path.display()))?;
    println!("screenshot {width}x{height} saved to {}", path.display());
    Ok(())
}
