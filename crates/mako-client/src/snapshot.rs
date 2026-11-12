use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

use anyhow::{Context, Result};
use glam::Vec3;
use mako_render::{
    Camera, Cape, CapeSwing, INVENTORY_MODEL_SCALE, PlayerInstance, PlayerPose, Renderer,
    mesh_sections,
};

use crate::app::{block_outline, load_atlas, load_gui_atlas, load_skins, load_translations};
use crate::chat::Translations;
use crate::containers::ContainerUi;
use crate::demo::{SPAWN, demo_world, section_positions};
use crate::font::BitmapFont;
use crate::game_options::GameOptions;
use crate::hud::{Hud, HudInfo, gui_scale};
use crate::hud_mods::{self, HudFrame, Keys, PotionLine, SprintState};
use crate::mod_menu::{ModMenu, Page as ModPage, Viewport};
use crate::mods::Mods;
use crate::net::WindowUpdate;
use crate::options_menu::{OptionsMenu, Page};
use crate::sim::Sim;
use mako_world::{Inventory, ItemStack, SKIN_PARTS_ALL, SkinModel};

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
        Some("inventory") => {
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
        "mods-hud" => None,
        "mods-hub" => Some(ModPage::Hub),
        "mods-menu" | "mods-server" => Some(ModPage::Mods),
        "mods-settings" => Some(ModPage::Mod(0)),
        "mods-general" => Some(ModPage::Settings),
        "hud-editor" => Some(ModPage::HudEditor),
        _ => return None,
    };
    let mut config = mako_mods::ModConfig::default();
    for info in mako_mods::BUILTIN {
        if info.hud.is_some() {
            config.set_enabled(info.id, true);
        }
    }
    let mut mods = Mods::new(config, None);
    mods.sprint.press();
    if name == "mods-server" {
        mods.receive(mako_mods::control::CHANNEL, SERVER_RULES);
    }
    let menu = page.map(|page| {
        let mut menu = ModMenu::new();
        menu.open();
        menu.show(page);
        menu
    });
    Some((mods, menu))
}

const OUTLINE_LOOK: (f32, f32) = (-20.0, 35.0);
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
    let world = demo_world();
    let lang = Arc::new(load_translations());
    let mut inventory = world.inventory.clone();
    let mut containers = windows(scene, &mut inventory, &lang);
    let icons = hud.items.clone();
    for (pos, mesh) in mesh_sections(&world, &section_positions(&world)) {
        renderer.world_mut().update_section(pos, mesh);
    }
    let mut sim = Sim::new();
    sim.spawn(SPAWN.0, SPAWN.1, SPAWN.2, SPAWN.3, SPAWN.4);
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
    sim.sync_camera(&mut camera);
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
    let textured = load_skins(&renderer);
    if matches!(scene.name, Some("players" | "players-slim")) {
        push_players(&mut renderer, scene, textured)?;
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
    let ui = renderer.ui_mut();
    if let Some((mods, Some(menu))) = &mut mod_scene {
        ui.begin(width, height, scale);
        menu.draw(ui, view, mods, &frame);
        if let Some((x, y)) = scene.cursor {
            menu.cursor(x * scale, y * scale, view, mods, &frame);
        }
    }
    ui.begin(width, height, scale);
    hud.draw(ui, &info, &inventory, Instant::now());
    if let Some((mods, menu)) = &mut mod_scene {
        if !menu.as_ref().is_some_and(ModMenu::editing_hud) {
            let mut layout = Vec::new();
            hud_mods::draw_all(ui, &mods.config, |id| mods.active(id), &frame, &mut layout);
        }
        if let Some(menu) = menu {
            menu.draw(ui, view, mods, &frame);
        }
    }
    let preview = containers.draw(ui, &font, &inventory, &icons, &lang);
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
