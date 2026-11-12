use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

use anyhow::{Context, Result};
use glam::Vec3;
use mako_render::{
    Camera, Cape, CapeSwing, Dimension, INVENTORY_MODEL_SCALE, PlayerInstance, PlayerPose,
    Renderer, SkyState, mesh_sections,
};

use crate::app::{
    block_outline, collect_cracks, load_atlas, load_gui_atlas, load_skins, load_sky_textures,
    load_translations,
};
use crate::chat::Translations;
use crate::containers::ContainerUi;
use crate::demo::{SPAWN, demo_world, section_positions};
use crate::font::BitmapFont;
use crate::game_options::GameOptions;
use crate::hud::{Hud, HudInfo, gui_scale};
use crate::net::WindowUpdate;
use crate::options_menu::{OptionsMenu, Page};
use crate::sim::Sim;
use mako_world::{
    BlockState, Effect, Effects, Inventory, ItemStack, SKIN_PARTS_ALL, SkinModel, World,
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

const SKY_RENDER_DISTANCE: u32 = 6;

fn sky_scene(name: Option<&str>) -> Option<(f64, f32, f32)> {
    match name? {
        "sky-noon" => Some((6000.0, 0.0, 1.2)),
        "sky-sunset" => Some((12300.0, std::f32::consts::FRAC_PI_2, 0.2)),
        "sky-night" => Some((18000.0, 0.0, 1.2)),
        _ => None,
    }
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
    let mut world = demo_world();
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
    let spawn = if breaking { CRACK_SPAWN } else { SPAWN };
    sim.spawn(spawn.0, spawn.1, spawn.2, spawn.3, spawn.4);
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
    if matches!(scene.name, Some("players" | "players-slim")) {
        push_players(&mut renderer, scene, textured)?;
    }
    let custom = load_custom(&renderer, scene)?;
    let ui = renderer.ui_mut();
    ui.begin(width, height, gui_scale(width, height));
    if sky.is_none() {
        hud.draw(ui, &info, &inventory, Instant::now());
    }
    let preview = containers.draw(ui, &font, &inventory, &icons, &lang, &effects);
    if let Some(menu) = menu {
        let volumes = mako_audio::Volumes::default();
        menu.draw(ui, &font, &GameOptions::default(), &volumes);
    }
    if let Some(preview) = preview {
        let mut own = snapshot_player(Vec3::ZERO, 0.0, SkinModel::Classic, custom, textured);
        own.pose = PlayerPose::default();
        own.local = true;
        renderer.gui_entities_mut().inventory_player(
            &own,
            preview.anchor,
            preview.mouse,
            INVENTORY_MODEL_SCALE,
        );
    }
    let image = renderer.capture(&camera)?;
    let png = mako_assets::encode_png(&image)?;
    std::fs::write(path, png).with_context(|| format!("cannot write {}", path.display()))?;
    println!("screenshot {width}x{height} saved to {}", path.display());
    Ok(())
}
