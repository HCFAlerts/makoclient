use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

use anyhow::{Context, Result};
use glam::Vec3;
use mako_physics::{ClickEnv, ClickInput, Clicker, Pick, Player};
use mako_render::first_person::HandPose;
use mako_render::player_model::display_matrix;
use mako_render::{
    ARMOUR_SLOTS, Camera, Cape, CapeSwing, CloudSettings, Dimension, HandArm,
    INVENTORY_MODEL_SCALE, PlayerInstance, PlayerPose, Renderer, SkyState, WeatherState,
    mesh_sections,
};

use crate::app::{
    block_outline, collect_cracks, load_armour, load_atlas, load_cloud_texture, load_gui_atlas,
    load_skins, load_sky_textures, load_translations, load_weather_textures,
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
use crate::menu::{Menu, Page as MenuPage};
use crate::mod_menu::{ModMenu, Page as ModPage, Viewport};
use crate::mods::Mods;
use crate::net::WindowUpdate;
use crate::options_menu::{OptionsMenu, Page};
use crate::particles::{ParticleEvent, Particles};
use crate::sim::Sim;
use crate::weather::{FANCY_RADIUS, collect_columns};
use crate::widgets::Field;
use mako_world::{
    BlockState, Column, ColumnPos, EQUIPMENT_SLOTS, Effect, Effects, Entity, EntityKind, FixedPos,
    Inventory, ItemStack, SKIN_PARTS_ALL, SLOT_HELD, SkinModel, World, Worn,
    inventory::HOTBAR_START,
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
        Some(
            name @ ("furnace-progress" | "brewing-progress" | "anvil-cost" | "enchant-levels"),
        ) => {
            let (kind, title, slots, properties): (&str, &str, u8, &[i16]) = match name {
                "furnace-progress" => ("minecraft:furnace", "Furnace", 3, &[900, 1600, 120, 200]),
                "brewing-progress" => ("minecraft:brewing_stand", "Brewing Stand", 4, &[150]),
                "anvil-cost" => ("minecraft:anvil", "Repair & Name", 3, &[7]),
                _ => ("minecraft:enchanting_table", "Enchant", 2, &[8, 20, 30]),
            };
            updates.push(WindowUpdate::Open {
                id: 1,
                kind: kind.into(),
                title: format!("{{\"text\":\"{title}\"}}"),
                slots,
            });
            let mut items = vec![None; usize::from(slots)];
            match name {
                "furnace-progress" => {
                    items[0] = stack(4, 8, 0, &[]);
                    items[1] = stack(263, 3, 0, &[]);
                }
                "enchant-levels" => {
                    items[0] = stack(276, 1, 0, &[]);
                    items[1] = stack(351, 3, 4, &[]);
                }
                "anvil-cost" => {
                    items[0] = stack(276, 1, 0, &[]);
                    items[1] = stack(276, 1, 0, &[]);
                    items[2] = stack(276, 1, 0, &[(16, 2)]);
                }
                _ => {}
            }
            items.extend_from_slice(&player[9..45]);
            updates.push(WindowUpdate::Items {
                window_id: 1,
                items,
            });
            for (property, &value) in properties.iter().enumerate() {
                updates.push(WindowUpdate::Property {
                    window_id: 1,
                    property: property as i16,
                    value,
                });
            }
            ui.set_level(12);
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
const CLOUD_RENDER_DISTANCE: u32 = 16;
const CLOUD_TICKS: f64 = 4000.0;

struct CloudScene {
    time: f64,
    yaw: f32,
    pitch: f32,
    lift: f32,
    fancy: bool,
}

fn cloud_scene(name: Option<&str>) -> Option<CloudScene> {
    let scene = |time, yaw, pitch, lift, fancy| CloudScene {
        time,
        yaw,
        pitch,
        lift,
        fancy,
    };
    match name? {
        "clouds-fast" => Some(scene(6000.0, 0.0, 0.45, 0.0, false)),
        "clouds-fancy" => Some(scene(6000.0, 0.0, 0.45, 0.0, true)),
        "clouds-sunset" => Some(scene(12300.0, std::f32::consts::FRAC_PI_2, 0.3, 0.0, true)),
        "clouds-night" => Some(scene(18000.0, 0.0, 0.45, 0.0, true)),
        "clouds-above" => Some(scene(6000.0, 0.0, -0.45, 125.0, true)),
        _ => None,
    }
}

struct WeatherScene {
    biome: u8,
    rain: f32,
    thunder: f32,
    strike: bool,
}

fn weather_scene(name: Option<&str>) -> Option<WeatherScene> {
    let (biome, rain, thunder, strike) = match name? {
        "weather-rain" => (1, 1.0, 0.0, false),
        "weather-snow" => (12, 1.0, 0.0, false),
        "weather-thunder" => (1, 1.0, 1.0, true),
        _ => return None,
    };
    Some(WeatherScene {
        biome,
        rain,
        thunder,
        strike,
    })
}

fn set_biome(world: &mut World, biome: u8) {
    let positions: Vec<ColumnPos> = world.columns().map(|(pos, _)| *pos).collect();
    for pos in positions {
        if let Some(mut column) = world.remove_column(pos) {
            column.biomes = Some(Box::new([biome; 256]));
            world.insert_column(pos, column);
        }
    }
}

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
const CRACK_SPAWN: (f64, f64, f64, f32, f32) = (17.5, 61.0, 16.0, 180.0, 12.0);
const CRACK_ROW_Z: i32 = 12;
const CRACK_FIRST_X: i32 = 15;
const CRACK_BOTTOM_Y: i32 = 61;
const INTERACTION_SPAWN: (f64, f64, f64, f32, f32) = (0.5, 61.0, 0.5, 0.0, 14.0);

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

fn interaction_world() -> Result<World> {
    let mut world = World::new();
    let bricks = BlockState::new(98, 0);
    for x in -1..=0 {
        for z in -1..=0 {
            world.insert_column(ColumnPos { x, z }, Column::empty());
        }
    }
    for x in -16..16 {
        for z in -16..16 {
            let state = if (-6..=6).contains(&x) && (-1..=9).contains(&z) {
                bricks
            } else {
                BlockState::new(2, 0)
            };
            world.set_block(x, 60, z, state);
        }
    }
    for (x, y, z) in [(0, 61, 5), (-4, 61, 7), (3, 61, 5)] {
        world.set_block(x, y, z, bricks);
    }
    let (x, y, z, yaw, pitch) = INTERACTION_SPAWN;
    let player = Player::new(x, y, z, yaw, pitch);
    let env = ClickEnv {
        creative: true,
        on_ground: true,
        eye: player.eye_position(),
        food: 20,
        player_box: player.bb,
        blockers: &[],
        sneaking: false,
        yaw,
        pitch,
        adventure: false,
    };
    let input = ClickInput {
        use_clicks: 1,
        ..ClickInput::default()
    };
    let mut clicker = Clicker::default();
    let mut actions = Vec::new();
    for (item, block @ [x, y, z], face, offset) in [
        (44, [-3, 60, 4], 1, [0.5, 1.0, 0.5]),
        (44, [-3, 61, 4], 1, [0.5, 0.5, 0.5]),
        (17, [-4, 61, 7], 2, [0.5, 0.5, 0.0]),
        (17, [-4, 60, 5], 1, [0.5, 1.0, 0.5]),
        (96, [0, 61, 5], 2, [0.5, 0.25, 0.0]),
        (17, [3, 61, 5], 4, [0.0, 0.5, 0.5]),
        (61, [4, 60, 5], 1, [0.5, 1.0, 0.5]),
        (0, [0, 61, 4], 2, [0.5, 0.1, 0.0]),
    ] {
        let held = (item != 0).then(|| ItemStack::new(item, 1, 0));
        world.inventory.set_slot(HOTBAR_START, held);
        let pick = Pick::Block {
            block,
            face,
            pos: [
                f64::from(x) + offset[0],
                f64::from(y) + offset[1],
                f64::from(z) + offset[2],
            ],
        };
        clicker.tick(&mut world, &pick, input, &env, &mut actions);
        anyhow::ensure!(
            actions
                .iter()
                .any(|action| matches!(action, mako_physics::ClickAction::Changed { .. })),
            "interaction scene: item {item} did not change the world at {block:?}"
        );
        actions.clear();
    }
    world.compute_light();
    Ok(world)
}

fn interaction_particles(
    renderer: &mut Renderer,
    world: &mut World,
    eye: [f64; 3],
    textured: bool,
) {
    let mut particles = Particles::new();
    let mut events = Vec::new();
    for (id, x, model, kind) in [(1, -1, SkinModel::Classic, 4), (2, 2, SkinModel::Slim, 5)] {
        let pos = FixedPos {
            x: x * 32,
            y: 61 * 32,
            z: 5 * 32 + 8,
        };
        let entity = Entity::new(EntityKind::Player { uuid: id as u128 }, pos, -128, 0);
        world.entities.spawn(id, entity);
        events.push(ParticleEvent::Animation { entity: id, kind });
        let (x, y, z) = pos.to_blocks();
        let mut player = snapshot_player(
            Vec3::new(x as f32, y as f32, z as f32),
            180.0,
            model,
            (None, None),
            textured,
        );
        player.pose = PlayerPose::default();
        player.hurt = true;
        renderer.entities_mut().player(&player);
    }
    particles.apply(&events, eye, world);
    for _ in 0..2 {
        particles.tick(world);
    }
    particles.system.fill(renderer.particle_batch_mut(), 0.5);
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

fn menu_scene(name: &str) -> Option<Menu> {
    if !matches!(
        name,
        "sp-title" | "sp-worlds" | "sp-create" | "sp-eula" | "sp-delete" | "sp-preparing"
    ) {
        return None;
    }
    let root = std::env::temp_dir().join(format!("mako-scene-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let local = mako_local::Local::official(&root);
    let samples = [
        (
            "Survival Island",
            mako_local::GameMode::Survival,
            false,
            1_763_000_000_000,
        ),
        (
            "Redstone Lab",
            mako_local::GameMode::Creative,
            true,
            1_762_000_000_000,
        ),
        (
            "Hardcore Run",
            mako_local::GameMode::Hardcore,
            false,
            1_761_000_000_000,
        ),
    ];
    let mut first = None;
    for (title, mode, cheats, played) in samples {
        let new = mako_local::NewWorld {
            name: title.into(),
            mode,
            allow_cheats: cheats,
            ..mako_local::NewWorld::default()
        };
        if let Ok(info) = local.worlds().create(&new, played) {
            let _ = local.worlds().mark_played(&info.id, played);
            first.get_or_insert(info.id);
        }
    }
    let mut menu = Menu::with_local("Player", Some(local));
    menu.open_worlds();
    match name {
        "sp-title" => menu.page = MenuPage::Title,
        "sp-worlds" => menu.page = MenuPage::Worlds { selected: Some(0) },
        "sp-create" => {
            menu.page = MenuPage::Create {
                name: Field::new("New World", 64),
                seed: Field::new("", 64),
                mode: 2,
                kind: 1,
                structures: true,
                cheats: true,
                focus: 0,
            }
        }
        "sp-eula" => {
            menu.page = MenuPage::Eula {
                world: first.unwrap_or_default(),
            }
        }
        "sp-delete" => {
            menu.page = MenuPage::ConfirmDelete {
                id: first.unwrap_or_default(),
                name: "Survival Island".into(),
            }
        }
        _ => {
            menu.page = MenuPage::Preparing {
                status: "Downloading Java: 42% (18 of 43 MB)".into(),
            }
        }
    }
    Some(menu)
}

fn particle_scene(
    renderer: &mut Renderer,
    atlas: &mako_assets::BlockAtlas,
    world: &World,
    camera: &Camera,
) {
    use mako_particles::spawn as ids;
    let mut particles = crate::particles::Particles::new();
    particles.set_tiles(mako_render::BlockTiles::new(atlas));
    let forward = camera.forward();
    let right = forward.cross(Vec3::Y).normalize_or_zero();
    let origin = camera.position + forward * 3.5;
    let at = |x: f32, y: f32| {
        let p = origin + right * x + Vec3::Y * y;
        [f64::from(p.x), f64::from(p.y), f64::from(p.z)]
    };
    let system = &mut particles.system;
    let kinds = [
        ids::FLAME,
        ids::SMOKE,
        ids::HEART,
        ids::SPELL,
        ids::CRIT,
        ids::PORTAL,
        ids::REDSTONE,
        ids::CLOUD,
    ];
    for (i, id) in kinds.into_iter().enumerate() {
        for _ in 0..24 {
            let x = -2.1 + i as f32 * 0.6;
            if let Some(p) = mako_particles::make(id, at(x, -0.2), [0.0; 3], None, &mut system.rng)
            {
                system.push(p);
            }
        }
    }
    let [bx, by, bz] = at(0.0, -1.0).map(|v| v.floor() as i32);
    let stone = particles.texture(mako_world::BlockState::new(1, 0));
    mako_particles::break_block(&mut particles.system, [bx, by, bz], stone);
    mako_particles::explosion(
        &mut particles.system,
        at(-1.5, 0.8).map(|v| v as f32),
        4.0,
        &[],
    );
    for _ in 0..4 {
        particles.system.tick(world);
    }
    particles.system.fill(renderer.particle_batch_mut(), 0.5);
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
    if let Some(mut menu) = scene.name.and_then(menu_scene) {
        if let Some((x, y)) = scene.cursor {
            menu.set_cursor(x, y);
        }
        let scale = gui_scale(width, height);
        let ui = renderer.ui_mut();
        ui.begin(width, height, scale);
        menu.draw(ui, &font, Instant::now());
        let image = renderer.capture(&Camera::new(Vec3::ZERO, 0.0, 0.0))?;
        let png = mako_assets::encode_png(&image)?;
        std::fs::write(path, png).with_context(|| format!("cannot write {}", path.display()))?;
        println!("screenshot {width}x{height} saved to {}", path.display());
        return Ok(());
    }
    let lit_scene = matches!(scene.name, Some("lighting" | "lighting-night"));
    let interaction = scene.name == Some("interaction-189");
    let mut world = if lit_scene {
        lighting_world()
    } else if interaction {
        interaction_world()?
    } else {
        demo_world()
    };
    let weather = weather_scene(scene.name);
    if let Some(weather) = &weather {
        set_biome(&mut world, weather.biome);
    }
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
    } else if interaction {
        INTERACTION_SPAWN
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
    }
    if scene.name == Some("outline") || interaction {
        let mut scratch = Vec::new();
        let player = &sim.player;
        let target = block_outline(
            &world,
            player.eye_position(),
            (player.yaw, player.pitch),
            false,
            &mut scratch,
        );
        anyhow::ensure!(
            !interaction || target.is_some(),
            "interaction scene: open trapdoor outline is missing"
        );
        renderer.set_outline(target);
    }
    if breaking {
        let mut cracks = Vec::new();
        collect_cracks(&world, None, &mut cracks, &mut Vec::new());
        renderer.set_cracks(&cracks);
    }
    sim.sync_camera(&mut camera);
    if let Some(ticks) = scene
        .name
        .and_then(|n| n.strip_prefix("animated-"))
        .and_then(|n| n.parse::<u32>().ok())
    {
        crate::app::load_particle_assets(&mut renderer, &atlas);
        camera.yaw -= 0.9;
        camera.pitch = -0.45;
        for _ in 0..ticks {
            renderer.tick_block_animations();
        }
    }
    if scene.name == Some("particles") {
        crate::app::load_particle_assets(&mut renderer, &atlas);
        particle_scene(&mut renderer, &atlas, &world, &camera);
    }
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
    if let Some(weather) = &weather {
        let mut state = WeatherState::default();
        state.set_rain_strength(weather.rain);
        state.set_thunder_strength(weather.thunder);
        if weather.strike {
            state.strike([SPAWN.0 as f32 - 7.0, 61.0, SPAWN.2 as f32 + 18.0]);
        }
        renderer.set_render_distance(Some(SKY_RENDER_DISTANCE));
        camera.pitch = 0.18;
        let mut columns = Vec::new();
        collect_columns(
            &world,
            camera.position.to_array(),
            FANCY_RADIUS,
            &mut columns,
        );
        renderer.set_rain_columns(&columns, FANCY_RADIUS);
        renderer.set_bolts(state.bolts());
        renderer.set_weather(state.view());
    }
    if let Some(cloud) = cloud_scene(scene.name) {
        renderer.set_sky_state(SkyState {
            time: cloud.time,
            dimension: Dimension::Overworld,
        });
        renderer.set_render_distance(Some(CLOUD_RENDER_DISTANCE));
        renderer.set_cloud_ticks(CLOUD_TICKS);
        renderer.set_cloud_settings(CloudSettings {
            enabled: true,
            fancy: cloud.fancy,
        });
        load_cloud_texture(&mut renderer);
        camera.yaw = cloud.yaw;
        camera.pitch = cloud.pitch;
        camera.position.y += cloud.lift;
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
    load_weather_textures(&mut renderer);
    let textured = load_skins(&renderer);
    load_armour(&renderer);
    if interaction {
        crate::app::load_particle_assets(&mut renderer, &atlas);
        interaction_particles(
            &mut renderer,
            &mut world,
            sim.player.eye_position(),
            textured,
        );
        hand_scene(&mut renderer, &icons, "hand-sword", textured);
    }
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
    if sky.is_none() && weather.is_none() {
        hud.draw(ui, &info, &inventory, Instant::now());
    }
    if let Some((mods, menu)) = &mut mod_scene {
        if !menu.as_ref().is_some_and(ModMenu::editing_hud) {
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
    let image = renderer.capture(&camera)?;
    let png = mako_assets::encode_png(&image)?;
    std::fs::write(path, png).with_context(|| format!("cannot write {}", path.display()))?;
    println!("screenshot {width}x{height} saved to {}", path.display());
    Ok(())
}
