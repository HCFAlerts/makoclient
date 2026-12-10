use std::cmp::Ordering;

use mako_assets::{Image, VersionJar, decode_png};
use mako_protocol::v774::slot::Slot;
use mako_render::{Renderer, Ui, Weight, rgb, rgba};
use mako_world_v774::{InventoryState, ItemRegistry, PLAYER_MENU_SLOTS, RegistryLookups};

use crate::v774_player::LocalPlayer;
use crate::vitals::{Tick as VitalsTick, Vitals};

const WHITE: u32 = 0xffffff;
const GAME_MODE_SURVIVAL: i8 = 0;
const GAME_MODE_ADVENTURE: i8 = 2;
const GAME_MODE_SPECTATOR: i8 = 3;

const HOTBAR_WIDTH: f32 = 182.0;
const HOTBAR_HEIGHT: f32 = 22.0;
const HOTBAR_HALF: f32 = HOTBAR_WIDTH / 2.0;
const SELECTION_WIDTH: f32 = 24.0;
const SELECTION_HEIGHT: f32 = 23.0;
const SLOT_STEP: f32 = 20.0;
const BAR_TOP_FROM_BOTTOM: f32 = 39.0;
const ARMOR_ROW_GAP: f32 = 10.0;
const ICON_SIZE: f32 = 9.0;
const ICON_STEP: f32 = 8.0;
const BAR_SLOTS: u32 = 10;
const CROSSHAIR_SIZE: f32 = 15.0;
const XP_WIDTH: f32 = 182.0;
const XP_HEIGHT: f32 = 5.0;
const XP_TOP_FROM_BOTTOM: f32 = 29.0;
const XP_LEVEL_GREEN: u32 = 0x80ff20;

pub const MENU_RESULT: usize = 0;
pub const MENU_GRID_FIRST: usize = 1;
pub const MENU_GRID_END: usize = 5;
pub const MENU_MAIN_FIRST: usize = 9;
pub const MENU_HOTBAR_FIRST: usize = 36;
pub const MENU_HOTBAR_END: usize = 45;
pub const INV_PANEL_WIDTH: f32 = 176.0;
pub const INV_PANEL_HEIGHT: f32 = 166.0;
const INV_CELL: f32 = 18.0;
const INV_ICON: f32 = 16.0;
const INV_CELLS_X: f32 = 7.0;
const INV_GRID_X: f32 = 97.0;
const INV_GRID_Y: f32 = 17.0;
const INV_RESULT_X: f32 = 153.0;
const INV_RESULT_Y: f32 = 27.0;
const INV_ARROW_X: f32 = 135.0;
const INV_ARROW_Y: f32 = 28.0;
const INV_MAIN_Y: f32 = 84.0;
const INV_HOTBAR_Y: f32 = 142.0;
const COUNT_SIZE: f32 = 10.0;
const COUNT_RIGHT: f32 = 17.0;
const COUNT_CENTER_Y: f32 = 12.5;
const COUNT_SHADOW: u32 = 0x3f3f3f;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SlotIcon {
    pub rgb: u32,
    pub count: i32,
    pub slot: Option<u16>,
}

/// Looks up the icon atlas slot of an item by its full name.
pub type IconResolver<'a> = &'a mut dyn FnMut(&str) -> Option<u16>;

impl SlotIcon {
    pub const EMPTY: Self = Self {
        rgb: 0,
        count: 0,
        slot: None,
    };

    pub fn is_empty(&self) -> bool {
        self.count <= 0
    }
}

fn color_of(bytes: &[u8]) -> u32 {
    let mut hash: u32 = 0x811c_9dc5;
    for byte in bytes {
        hash = (hash ^ u32::from(*byte)).wrapping_mul(0x0100_0193);
    }
    let channel = |shift: u32| 0x40 + ((hash >> shift) & 0x7f);
    (channel(0) << 16) | (channel(8) << 8) | channel(16)
}

pub fn item_icon(
    item_id: i32,
    count: i32,
    lookups: &RegistryLookups,
    items: &ItemRegistry,
    resolve: IconResolver,
) -> SlotIcon {
    let name = lookups
        .item_name(item_id)
        .or_else(|| u16::try_from(item_id).ok().and_then(|id| items.name(id)));
    let (rgb, slot) = match name {
        Some(name) => (color_of(name.as_bytes()), resolve(name)),
        None => (color_of(&item_id.to_le_bytes()), None),
    };
    SlotIcon { rgb, count, slot }
}

pub fn slot_icon(
    slot: &Slot,
    lookups: &RegistryLookups,
    items: &ItemRegistry,
    resolve: IconResolver,
) -> SlotIcon {
    if slot.is_empty() {
        return SlotIcon::EMPTY;
    }
    item_icon(slot.item_id, slot.count, lookups, items, resolve)
}

pub fn menu_icons(
    inventory: &InventoryState,
    lookups: &RegistryLookups,
    items: &ItemRegistry,
    resolve: IconResolver,
) -> [SlotIcon; PLAYER_MENU_SLOTS] {
    let mut icons = [SlotIcon::EMPTY; PLAYER_MENU_SLOTS];
    for (icon, slot) in icons.iter_mut().zip(&inventory.player_slots) {
        *icon = slot_icon(slot, lookups, items, resolve);
    }
    icons
}

pub fn inventory_origin(width: f32, height: f32) -> (f32, f32) {
    (
        ((width - INV_PANEL_WIDTH) / 2.0).floor(),
        ((height - INV_PANEL_HEIGHT) / 2.0).floor(),
    )
}

pub fn inventory_slot_rect(origin: (f32, f32), menu: usize) -> Option<(f32, f32)> {
    match menu {
        MENU_RESULT => Some((origin.0 + INV_RESULT_X, origin.1 + INV_RESULT_Y)),
        MENU_GRID_FIRST..MENU_GRID_END => {
            let cell = menu - MENU_GRID_FIRST;
            Some((
                origin.0 + INV_GRID_X + (cell % 2) as f32 * INV_CELL,
                origin.1 + INV_GRID_Y + (cell / 2) as f32 * INV_CELL,
            ))
        }
        MENU_MAIN_FIRST..MENU_HOTBAR_FIRST => {
            let cell = menu - MENU_MAIN_FIRST;
            Some((
                origin.0 + INV_CELLS_X + (cell % 9) as f32 * INV_CELL,
                origin.1 + INV_MAIN_Y + (cell / 9) as f32 * INV_CELL,
            ))
        }
        MENU_HOTBAR_FIRST..MENU_HOTBAR_END => Some((
            origin.0 + INV_CELLS_X + (menu - MENU_HOTBAR_FIRST) as f32 * INV_CELL,
            origin.1 + INV_HOTBAR_Y,
        )),
        _ => None,
    }
}

pub fn inventory_slot_at(point: (f32, f32), width: f32, height: f32) -> Option<i16> {
    let origin = inventory_origin(width, height);
    (MENU_RESULT..MENU_GRID_END)
        .find(|&menu| {
            inventory_slot_rect(origin, menu).is_some_and(|(x, y)| cell_contains(x, y, point))
        })
        .map(|menu| menu as i16)
        .or_else(|| storage_slot_at(point, width, height))
}

pub fn cell_contains(x: f32, y: f32, point: (f32, f32)) -> bool {
    (x..x + INV_CELL).contains(&point.0) && (y..y + INV_CELL).contains(&point.1)
}

/// The main grid and hotbar slot under `point`, as a player menu index.
pub fn storage_slot_at(point: (f32, f32), width: f32, height: f32) -> Option<i16> {
    let origin = inventory_origin(width, height);
    let lx = point.0 - origin.0 - INV_CELLS_X;
    let ly = point.1 - origin.1;
    if lx < 0.0 || lx >= INV_CELL * 9.0 {
        return None;
    }
    let col = (lx / INV_CELL) as usize;
    if (INV_MAIN_Y..INV_MAIN_Y + 3.0 * INV_CELL).contains(&ly) {
        let row = ((ly - INV_MAIN_Y) / INV_CELL) as usize;
        return Some((MENU_MAIN_FIRST + row * 9 + col) as i16);
    }
    if (INV_HOTBAR_Y..INV_HOTBAR_Y + INV_CELL).contains(&ly) {
        return Some((MENU_HOTBAR_FIRST + col) as i16);
    }
    None
}

pub fn draw_stack(ui: &mut Ui, x: f32, y: f32, icon: SlotIcon) {
    if icon.is_empty() {
        return;
    }
    match icon.slot {
        Some(slot) => ui.icon(x, y, INV_ICON, INV_ICON, slot, rgb(WHITE)),
        None => ui.rect(x, y, INV_ICON, INV_ICON, rgb(icon.rgb), 0.0),
    }
    if icon.count > 1 {
        let text = icon.count.to_string();
        let advance = ui.text_width(&text, COUNT_SIZE, Weight::Regular);
        let top = y + COUNT_CENTER_Y - ui.cap_middle(0.0, COUNT_SIZE, Weight::Regular);
        let left = x + COUNT_RIGHT - advance;
        for (offset, color) in [(1.0, COUNT_SHADOW), (0.0, WHITE)] {
            ui.text(
                left + offset,
                top + offset,
                &text,
                COUNT_SIZE,
                Weight::Regular,
                rgb(color),
            );
        }
    }
}

pub fn draw_panel(ui: &mut Ui, origin: (f32, f32)) {
    ui.rect(
        origin.0,
        origin.1,
        INV_PANEL_WIDTH,
        INV_PANEL_HEIGHT,
        rgba(0x0c0c0c, 0.86),
        2.0,
    );
    ui.stroke(
        origin.0,
        origin.1,
        INV_PANEL_WIDTH,
        INV_PANEL_HEIGHT,
        rgba(0xffffff, 0.14),
        2.0,
        1.0,
    );
}

pub fn draw_cell(ui: &mut Ui, x: f32, y: f32, icon: SlotIcon, hovered: bool) {
    ui.rect(x, y, INV_CELL, INV_CELL, rgba(0x1e1e1e, 0.92), 0.0);
    ui.stroke(x, y, INV_CELL, INV_CELL, rgba(0x3a3a3a, 0.9), 0.0, 1.0);
    draw_stack(ui, x + 1.0, y + 1.0, icon);
    if hovered {
        ui.rect(x, y, INV_CELL, INV_CELL, rgba(0xffffff, 0.35), 0.0);
    }
}

/// The crafting arrow: a bar with a stepped head, 16 wide and 15 high.
pub fn draw_arrow(ui: &mut Ui, x: f32, y: f32) {
    let color = rgba(0x8b8b8b, 0.9);
    ui.rect(x, y + 5.0, 10.0, 5.0, color, 0.0);
    ui.rect(x + 10.0, y + 1.0, 2.0, 13.0, color, 0.0);
    ui.rect(x + 12.0, y + 3.0, 2.0, 9.0, color, 0.0);
    ui.rect(x + 14.0, y + 5.0, 2.0, 5.0, color, 0.0);
}

pub fn draw_carried(ui: &mut Ui, mouse: (f32, f32), cursor: SlotIcon) {
    if !cursor.is_empty() {
        draw_stack(
            ui,
            mouse.0 - INV_ICON / 2.0,
            mouse.1 - INV_ICON / 2.0,
            cursor,
        );
    }
}

pub fn draw_inventory(
    ui: &mut Ui,
    icons: &[SlotIcon; PLAYER_MENU_SLOTS],
    cursor: SlotIcon,
    mouse: (f32, f32),
) {
    let (width, height) = ui.size();
    let origin = inventory_origin(width, height);
    draw_panel(ui, origin);
    draw_arrow(ui, origin.0 + INV_ARROW_X, origin.1 + INV_ARROW_Y);
    let hovered = inventory_slot_at(mouse, width, height);
    for (menu, icon) in icons.iter().enumerate().take(MENU_HOTBAR_END) {
        let Some((x, y)) = inventory_slot_rect(origin, menu) else {
            continue;
        };
        draw_cell(ui, x, y, *icon, hovered == Some(menu as i16));
    }
    draw_carried(ui, mouse, cursor);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Sprite {
    path: &'static str,
    x: u32,
    y: u32,
    w: u32,
    h: u32,
}

impl Sprite {
    const fn new(path: &'static str, x: u32, y: u32, w: u32, h: u32) -> Self {
        Self { path, x, y, w, h }
    }

    fn src(&self) -> [f32; 4] {
        [self.x as f32, self.y as f32, self.w as f32, self.h as f32]
    }
}

const HOTBAR: Sprite = Sprite::new(
    "assets/minecraft/textures/gui/sprites/hud/hotbar.png",
    0,
    0,
    182,
    22,
);
const HOTBAR_SELECTION: Sprite = Sprite::new(
    "assets/minecraft/textures/gui/sprites/hud/hotbar_selection.png",
    184,
    0,
    24,
    23,
);
const CROSSHAIR: Sprite = Sprite::new(
    "assets/minecraft/textures/gui/sprites/hud/crosshair.png",
    210,
    0,
    15,
    15,
);

const HEART_ROW: u32 = 26;
const HEART_CONTAINER: Sprite = Sprite::new(
    "assets/minecraft/textures/gui/sprites/hud/heart/container.png",
    0,
    HEART_ROW,
    9,
    9,
);
const HEART_CONTAINER_BLINKING: Sprite = Sprite::new(
    "assets/minecraft/textures/gui/sprites/hud/heart/container_blinking.png",
    10,
    HEART_ROW,
    9,
    9,
);
const HEART_CONTAINER_HARDCORE: Sprite = Sprite::new(
    "assets/minecraft/textures/gui/sprites/hud/heart/container_hardcore.png",
    20,
    HEART_ROW,
    9,
    9,
);
const HEART_CONTAINER_HARDCORE_BLINKING: Sprite = Sprite::new(
    "assets/minecraft/textures/gui/sprites/hud/heart/container_hardcore_blinking.png",
    30,
    HEART_ROW,
    9,
    9,
);
const HEART_FULL: Sprite = Sprite::new(
    "assets/minecraft/textures/gui/sprites/hud/heart/full.png",
    40,
    HEART_ROW,
    9,
    9,
);
const HEART_HALF: Sprite = Sprite::new(
    "assets/minecraft/textures/gui/sprites/hud/heart/half.png",
    50,
    HEART_ROW,
    9,
    9,
);
const HEART_FULL_BLINKING: Sprite = Sprite::new(
    "assets/minecraft/textures/gui/sprites/hud/heart/full_blinking.png",
    60,
    HEART_ROW,
    9,
    9,
);
const HEART_HALF_BLINKING: Sprite = Sprite::new(
    "assets/minecraft/textures/gui/sprites/hud/heart/half_blinking.png",
    70,
    HEART_ROW,
    9,
    9,
);
const HEART_HARDCORE_FULL: Sprite = Sprite::new(
    "assets/minecraft/textures/gui/sprites/hud/heart/hardcore_full.png",
    80,
    HEART_ROW,
    9,
    9,
);
const HEART_HARDCORE_HALF: Sprite = Sprite::new(
    "assets/minecraft/textures/gui/sprites/hud/heart/hardcore_half.png",
    90,
    HEART_ROW,
    9,
    9,
);
const HEART_HARDCORE_FULL_BLINKING: Sprite = Sprite::new(
    "assets/minecraft/textures/gui/sprites/hud/heart/hardcore_full_blinking.png",
    100,
    HEART_ROW,
    9,
    9,
);
const HEART_HARDCORE_HALF_BLINKING: Sprite = Sprite::new(
    "assets/minecraft/textures/gui/sprites/hud/heart/hardcore_half_blinking.png",
    110,
    HEART_ROW,
    9,
    9,
);

const FOOD_ROW: u32 = 38;
const FOOD_EMPTY: Sprite = Sprite::new(
    "assets/minecraft/textures/gui/sprites/hud/food_empty.png",
    0,
    FOOD_ROW,
    9,
    9,
);
const FOOD_FULL: Sprite = Sprite::new(
    "assets/minecraft/textures/gui/sprites/hud/food_full.png",
    10,
    FOOD_ROW,
    9,
    9,
);
const FOOD_HALF: Sprite = Sprite::new(
    "assets/minecraft/textures/gui/sprites/hud/food_half.png",
    20,
    FOOD_ROW,
    9,
    9,
);

const ARMOR_ROW: u32 = 50;
const ARMOR_EMPTY: Sprite = Sprite::new(
    "assets/minecraft/textures/gui/sprites/hud/armor_empty.png",
    0,
    ARMOR_ROW,
    9,
    9,
);
const ARMOR_HALF: Sprite = Sprite::new(
    "assets/minecraft/textures/gui/sprites/hud/armor_half.png",
    10,
    ARMOR_ROW,
    9,
    9,
);
const ARMOR_FULL: Sprite = Sprite::new(
    "assets/minecraft/textures/gui/sprites/hud/armor_full.png",
    20,
    ARMOR_ROW,
    9,
    9,
);

const XP_BACKGROUND: Sprite = Sprite::new(
    "assets/minecraft/textures/gui/sprites/hud/experience_bar_background.png",
    0,
    64,
    182,
    5,
);
const XP_PROGRESS: Sprite = Sprite::new(
    "assets/minecraft/textures/gui/sprites/hud/experience_bar_progress.png",
    0,
    70,
    182,
    5,
);

const SPRITES: &[Sprite] = &[
    HOTBAR,
    HOTBAR_SELECTION,
    CROSSHAIR,
    HEART_CONTAINER,
    HEART_CONTAINER_BLINKING,
    HEART_CONTAINER_HARDCORE,
    HEART_CONTAINER_HARDCORE_BLINKING,
    HEART_FULL,
    HEART_HALF,
    HEART_FULL_BLINKING,
    HEART_HALF_BLINKING,
    HEART_HARDCORE_FULL,
    HEART_HARDCORE_HALF,
    HEART_HARDCORE_FULL_BLINKING,
    HEART_HARDCORE_HALF_BLINKING,
    FOOD_EMPTY,
    FOOD_FULL,
    FOOD_HALF,
    ARMOR_EMPTY,
    ARMOR_HALF,
    ARMOR_FULL,
    XP_BACKGROUND,
    XP_PROGRESS,
];

pub struct SpriteSheet {
    images: Vec<Option<Image>>,
}

impl SpriteSheet {
    pub fn load(jar: &mut VersionJar) -> Self {
        let images = SPRITES
            .iter()
            .map(
                |sprite| match jar.read(sprite.path).and_then(|bytes| decode_png(&bytes)) {
                    Ok(image) if image.width == sprite.w && image.height == sprite.h => Some(image),
                    Ok(image) => {
                        log::warn!(
                            "HUD sprite {} is {}x{}, expected {}x{}; skipping",
                            sprite.path,
                            image.width,
                            image.height,
                            sprite.w,
                            sprite.h
                        );
                        None
                    }
                    Err(error) => {
                        log::warn!("cannot read the HUD sprite {}: {error}", sprite.path);
                        None
                    }
                },
            )
            .collect();
        Self { images }
    }

    pub fn upload(&self, renderer: &Renderer) {
        for (sprite, image) in SPRITES.iter().zip(&self.images) {
            let Some(image) = image else {
                continue;
            };
            if !renderer.set_gui_region(sprite.x, sprite.y, image) {
                log::warn!("cannot upload the HUD sprite {}", sprite.path);
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fill {
    Empty,
    Half,
    Full,
}

pub fn fill(points: i32, slot: u32) -> Fill {
    match (slot as i32 * 2 + 1).cmp(&points) {
        Ordering::Less => Fill::Full,
        Ordering::Equal => Fill::Half,
        Ordering::Greater => Fill::Empty,
    }
}

pub fn health_points(health: f32) -> i32 {
    health.max(0.0).ceil() as i32
}

pub fn bars_visible(game_mode: i8) -> bool {
    matches!(game_mode, GAME_MODE_SURVIVAL | GAME_MODE_ADVENTURE)
}

pub fn hotbar_visible(game_mode: i8) -> bool {
    game_mode != GAME_MODE_SPECTATOR
}

pub fn hotbar_left(width: f32) -> f32 {
    (width / 2.0 - HOTBAR_HALF).floor()
}

pub fn hotbar_top(height: f32) -> f32 {
    height - HOTBAR_HEIGHT
}

pub fn selection_rect(width: f32, height: f32, slot: i16) -> (f32, f32) {
    let slot = slot.clamp(0, 8) as f32;
    (
        hotbar_left(width) - 1.0 + slot * SLOT_STEP,
        hotbar_top(height) - 1.0,
    )
}

pub fn crosshair_pos(width: f32, height: f32) -> (f32, f32) {
    (
        ((width - CROSSHAIR_SIZE) / 2.0).floor(),
        ((height - CROSSHAIR_SIZE) / 2.0).floor(),
    )
}

pub fn heart_pos(width: f32, height: f32, slot: u32) -> (f32, f32) {
    (
        hotbar_left(width) + slot as f32 * ICON_STEP,
        height - BAR_TOP_FROM_BOTTOM,
    )
}

pub fn armor_pos(width: f32, height: f32, slot: u32) -> (f32, f32) {
    let (x, y) = heart_pos(width, height, slot);
    (x, y - ARMOR_ROW_GAP)
}

pub fn food_pos(width: f32, height: f32, slot: u32) -> (f32, f32) {
    (
        (width / 2.0 + HOTBAR_HALF).floor() - slot as f32 * ICON_STEP - ICON_SIZE,
        height - BAR_TOP_FROM_BOTTOM,
    )
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HudInput {
    pub health: f32,
    pub food: i32,
    pub saturation: f32,
    pub armor: i32,
    pub xp_progress: f32,
    pub xp_level: i32,
    pub game_mode: i8,
    pub hardcore: bool,
    pub selected_slot: i16,
    pub grabbed: bool,
    pub freecam: bool,
    pub hotbar: [SlotIcon; 9],
}

impl HudInput {
    pub fn from_player(player: &LocalPlayer, grabbed: bool, freecam: bool) -> Self {
        let vitals = player.vitals();
        Self {
            health: vitals.health,
            food: vitals.food,
            saturation: vitals.saturation,
            // The minecraft:armor attribute is not resolved client-side yet.
            armor: 0,
            xp_progress: player.xp_progress(),
            xp_level: player.xp_level(),
            game_mode: player.game_mode(),
            hardcore: player.hardcore(),
            selected_slot: player.selected_slot(),
            grabbed,
            freecam,
            hotbar: [SlotIcon::EMPTY; 9],
        }
    }
}

struct HeartSprites {
    container: Sprite,
    container_blinking: Sprite,
    full: Sprite,
    half: Sprite,
    full_blinking: Sprite,
    half_blinking: Sprite,
}

const NORMAL_HEARTS: HeartSprites = HeartSprites {
    container: HEART_CONTAINER,
    container_blinking: HEART_CONTAINER_BLINKING,
    full: HEART_FULL,
    half: HEART_HALF,
    full_blinking: HEART_FULL_BLINKING,
    half_blinking: HEART_HALF_BLINKING,
};

const HARDCORE_HEARTS: HeartSprites = HeartSprites {
    container: HEART_CONTAINER_HARDCORE,
    container_blinking: HEART_CONTAINER_HARDCORE_BLINKING,
    full: HEART_HARDCORE_FULL,
    half: HEART_HARDCORE_HALF,
    full_blinking: HEART_HARDCORE_FULL_BLINKING,
    half_blinking: HEART_HARDCORE_HALF_BLINKING,
};

#[derive(Default)]
pub struct Hud {
    vitals: Vitals,
}

impl Hud {
    pub fn advance(&mut self, dt: f32, input: &HudInput) {
        if !bars_visible(input.game_mode) {
            return;
        }
        self.vitals.advance(
            dt,
            VitalsTick {
                health: Some(health_points(input.health)),
                food: Some(input.food),
                saturation: input.saturation,
            },
        );
    }

    pub fn draw(&self, ui: &mut Ui, input: &HudInput) {
        if input.freecam {
            return;
        }
        let (width, height) = ui.size();
        if input.grabbed {
            let (x, y) = crosshair_pos(width, height);
            ui.sprite(
                x,
                y,
                CROSSHAIR_SIZE,
                CROSSHAIR_SIZE,
                CROSSHAIR.src(),
                rgb(WHITE),
            );
        }
        if !hotbar_visible(input.game_mode) {
            return;
        }
        self.hotbar(ui, width, height, input);
        if bars_visible(input.game_mode) {
            self.experience(ui, width, height, input);
            self.hearts(ui, width, height, input);
            self.armor(ui, width, height, input.armor);
            self.food(ui, width, height, input.food);
        }
    }

    fn experience(&self, ui: &mut Ui, width: f32, height: f32, input: &HudInput) {
        if input.xp_level <= 0 && input.xp_progress <= 0.0 {
            return;
        }
        let x = hotbar_left(width);
        let y = height - XP_TOP_FROM_BOTTOM;
        ui.sprite(x, y, XP_WIDTH, XP_HEIGHT, XP_BACKGROUND.src(), rgb(WHITE));
        let fill = (input.xp_progress.clamp(0.0, 1.0) * XP_WIDTH).ceil();
        if fill > 0.0 {
            let mut src = XP_PROGRESS.src();
            src[2] = fill;
            ui.sprite(x, y, fill, XP_HEIGHT, src, rgb(WHITE));
        }
        if input.xp_level > 0 {
            let text = input.xp_level.to_string();
            let advance = ui.text_width(&text, COUNT_SIZE, Weight::Regular);
            let tx = (width - advance) / 2.0;
            let ty = y - COUNT_SIZE - 2.0;
            ui.text(
                tx + 1.0,
                ty + 1.0,
                &text,
                COUNT_SIZE,
                Weight::Regular,
                rgb(0x3f3f3f),
            );
            ui.text(
                tx,
                ty,
                &text,
                COUNT_SIZE,
                Weight::Regular,
                rgb(XP_LEVEL_GREEN),
            );
        }
    }

    fn hotbar(&self, ui: &mut Ui, width: f32, height: f32, input: &HudInput) {
        let x = hotbar_left(width);
        let y = hotbar_top(height);
        ui.sprite(x, y, HOTBAR_WIDTH, HOTBAR_HEIGHT, HOTBAR.src(), rgb(WHITE));
        for (index, icon) in input.hotbar.iter().enumerate() {
            draw_stack(ui, x + 3.0 + index as f32 * SLOT_STEP, y + 3.0, *icon);
        }
        let (sx, sy) = selection_rect(width, height, input.selected_slot);
        ui.sprite(
            sx,
            sy,
            SELECTION_WIDTH,
            SELECTION_HEIGHT,
            HOTBAR_SELECTION.src(),
            rgb(WHITE),
        );
    }

    fn hearts(&self, ui: &mut Ui, width: f32, height: f32, input: &HudInput) {
        let sprites = if input.hardcore {
            &HARDCORE_HEARTS
        } else {
            &NORMAL_HEARTS
        };
        let blink = self.vitals.blinking();
        let old = self.vitals.old_health();
        let points = health_points(input.health);
        for slot in (0..BAR_SLOTS).rev() {
            let (x, y) = heart_pos(width, height, slot);
            let y = y + self.vitals.heart_offset(slot);
            let container = if blink {
                sprites.container_blinking
            } else {
                sprites.container
            };
            ui.sprite(x, y, ICON_SIZE, ICON_SIZE, container.src(), rgb(WHITE));
            if blink {
                match fill(old, slot) {
                    Fill::Full => ui.sprite(
                        x,
                        y,
                        ICON_SIZE,
                        ICON_SIZE,
                        sprites.full_blinking.src(),
                        rgb(WHITE),
                    ),
                    Fill::Half => ui.sprite(
                        x,
                        y,
                        ICON_SIZE,
                        ICON_SIZE,
                        sprites.half_blinking.src(),
                        rgb(WHITE),
                    ),
                    Fill::Empty => {}
                }
            }
            match fill(points, slot) {
                Fill::Full => ui.sprite(x, y, ICON_SIZE, ICON_SIZE, sprites.full.src(), rgb(WHITE)),
                Fill::Half => ui.sprite(x, y, ICON_SIZE, ICON_SIZE, sprites.half.src(), rgb(WHITE)),
                Fill::Empty => {}
            }
        }
    }

    fn armor(&self, ui: &mut Ui, width: f32, height: f32, points: i32) {
        if points <= 0 {
            return;
        }
        for slot in 0..BAR_SLOTS {
            let (x, y) = armor_pos(width, height, slot);
            let sprite = match fill(points, slot) {
                Fill::Full => ARMOR_FULL,
                Fill::Half => ARMOR_HALF,
                Fill::Empty => ARMOR_EMPTY,
            };
            ui.sprite(x, y, ICON_SIZE, ICON_SIZE, sprite.src(), rgb(WHITE));
        }
    }

    fn food(&self, ui: &mut Ui, width: f32, height: f32, food: i32) {
        for slot in 0..BAR_SLOTS {
            let (x, y) = food_pos(width, height, slot);
            let y = y + self.vitals.food_offset(slot);
            ui.sprite(x, y, ICON_SIZE, ICON_SIZE, FOOD_EMPTY.src(), rgb(WHITE));
            match fill(food, slot) {
                Fill::Full => ui.sprite(x, y, ICON_SIZE, ICON_SIZE, FOOD_FULL.src(), rgb(WHITE)),
                Fill::Half => ui.sprite(x, y, ICON_SIZE, ICON_SIZE, FOOD_HALF.src(), rgb(WHITE)),
                Fill::Empty => {}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use mako_protocol::v774::play::clientbound::SetHealth;

    use super::*;

    const WIDTH: f32 = 427.0;
    const HEIGHT: f32 = 240.0;

    fn input() -> HudInput {
        HudInput {
            health: 20.0,
            food: 20,
            saturation: 5.0,
            armor: 0,
            xp_progress: 0.0,
            xp_level: 0,
            game_mode: GAME_MODE_SURVIVAL,
            hardcore: false,
            selected_slot: 0,
            grabbed: true,
            freecam: false,
            hotbar: [SlotIcon::EMPTY; 9],
        }
    }

    fn quads(input: &HudInput, width: u32, height: u32, scale: f32) -> usize {
        let mut hud = Hud::default();
        hud.advance(0.1, input);
        let mut ui = Ui::new();
        ui.begin(width, height, scale);
        hud.draw(&mut ui, input);
        ui.vertex_count() / 4
    }

    #[test]
    fn the_hotbar_sits_bottom_center_in_gui_pixels() {
        assert_eq!(hotbar_left(WIDTH), 122.0);
        assert_eq!(hotbar_top(HEIGHT), 218.0);
        assert_eq!(hotbar_left(320.0), 69.0);
        assert_eq!(hotbar_top(480.0), 458.0);
        assert_eq!(selection_rect(WIDTH, HEIGHT, 0), (121.0, 217.0));
        assert_eq!(selection_rect(WIDTH, HEIGHT, 4), (201.0, 217.0));
        assert_eq!(selection_rect(WIDTH, HEIGHT, 8), (281.0, 217.0));
        assert_eq!(selection_rect(WIDTH, HEIGHT, -1), (121.0, 217.0));
        assert_eq!(selection_rect(WIDTH, HEIGHT, 9), (281.0, 217.0));
    }

    #[test]
    fn bars_line_up_with_the_hotbar_edges() {
        let left = hotbar_left(WIDTH);
        let right = (WIDTH / 2.0 + HOTBAR_HALF).floor();
        assert_eq!(right, 304.0);
        assert_eq!(heart_pos(WIDTH, HEIGHT, 0), (122.0, 201.0));
        assert_eq!(heart_pos(WIDTH, HEIGHT, 9), (194.0, 201.0));
        assert_eq!(armor_pos(WIDTH, HEIGHT, 0), (122.0, 191.0));
        assert_eq!(food_pos(WIDTH, HEIGHT, 0), (295.0, 201.0));
        assert_eq!(food_pos(WIDTH, HEIGHT, 9), (223.0, 201.0));
        assert_eq!(food_pos(WIDTH, HEIGHT, 0).0 + ICON_SIZE, right);
        assert_eq!(heart_pos(WIDTH, HEIGHT, 0).0, left);
    }

    #[test]
    fn the_experience_bar_draws_only_with_experience() {
        let without = input();
        let base = quads(&without, WIDTH as u32, HEIGHT as u32, 1.0);
        let mut with = input();
        with.xp_progress = 0.5;
        with.xp_level = 3;
        let gained = quads(&with, WIDTH as u32, HEIGHT as u32, 1.0);
        assert_eq!(
            gained - base,
            4,
            "background, progress fill and the shadowed level digit"
        );
        let mut empty_level = input();
        empty_level.xp_level = 7;
        assert_eq!(
            quads(&empty_level, WIDTH as u32, HEIGHT as u32, 1.0) - base,
            1 + 2,
            "the empty background plus the shadowed green level digits"
        );
        with.game_mode = 1;
        let mut creative_without = input();
        creative_without.game_mode = 1;
        assert_eq!(
            quads(&with, WIDTH as u32, HEIGHT as u32, 1.0)
                - quads(&creative_without, WIDTH as u32, HEIGHT as u32, 1.0),
            0,
            "creative hides the bar"
        );
    }

    #[test]
    fn the_crosshair_is_centered() {
        assert_eq!(crosshair_pos(WIDTH, HEIGHT), (206.0, 112.0));
        assert_eq!(crosshair_pos(320.0, 240.0), (152.0, 112.0));
        assert_eq!(crosshair_pos(854.0, 480.0), (419.0, 232.0));
    }

    #[test]
    fn fill_maps_points_to_full_half_and_empty_icons() {
        assert_eq!(fill(20, 0), Fill::Full);
        assert_eq!(fill(20, 9), Fill::Full);
        assert_eq!(fill(19, 9), Fill::Half);
        assert_eq!(fill(19, 8), Fill::Full);
        assert_eq!(fill(1, 0), Fill::Half);
        assert_eq!(fill(1, 1), Fill::Empty);
        assert_eq!(fill(0, 0), Fill::Empty);
        assert_eq!(fill(-3, 0), Fill::Empty);
        for slot in 0..BAR_SLOTS {
            assert_eq!(fill(20, slot), Fill::Full);
            assert_eq!(fill(0, slot), Fill::Empty);
        }
        let hearts = |points: i32| (0..BAR_SLOTS).map(move |slot| fill(points, slot));
        assert_eq!(
            hearts(14).filter(|&f| f == Fill::Full).count(),
            7,
            "14 health is seven full hearts"
        );
        assert_eq!(hearts(14).filter(|&f| f == Fill::Half).count(), 0);
        assert_eq!(hearts(15).filter(|&f| f == Fill::Half).count(), 1);
    }

    #[test]
    fn creative_and_spectator_hide_the_vital_bars() {
        assert!(bars_visible(GAME_MODE_SURVIVAL));
        assert!(bars_visible(GAME_MODE_ADVENTURE));
        assert!(!bars_visible(1));
        assert!(!bars_visible(GAME_MODE_SPECTATOR));
        assert!(hotbar_visible(1));
        assert!(!hotbar_visible(GAME_MODE_SPECTATOR));
    }

    #[test]
    fn survival_draws_the_crosshair_hotbar_and_both_bars() {
        let count = quads(&input(), 1280, 720, 3.0);
        assert_eq!(
            count,
            1 + 2 + 2 * BAR_SLOTS as usize + 2 * BAR_SLOTS as usize
        );
        let mut ungrabbed = input();
        ungrabbed.grabbed = false;
        assert_eq!(quads(&ungrabbed, 1280, 720, 3.0), count - 1);
    }

    #[test]
    fn creative_draws_only_the_crosshair_and_hotbar() {
        let mut creative = input();
        creative.game_mode = 1;
        assert_eq!(quads(&creative, 1280, 720, 3.0), 3);
    }

    #[test]
    fn spectator_and_freecam_hide_the_hud() {
        let mut spectator = input();
        spectator.game_mode = GAME_MODE_SPECTATOR;
        assert_eq!(quads(&spectator, 1280, 720, 3.0), 1);
        let mut freecam = input();
        freecam.freecam = true;
        assert_eq!(quads(&freecam, 1280, 720, 3.0), 0);
    }

    #[test]
    fn half_empty_bars_draw_only_the_filled_icons() {
        let mut hurt = input();
        hurt.health = 14.0;
        hurt.food = 7;
        let count = quads(&hurt, 1280, 720, 3.0);
        let heart_fills = 7;
        let food_fills = 3 + 1;
        let hearts = BAR_SLOTS as usize + heart_fills;
        let food = BAR_SLOTS as usize + food_fills;
        assert_eq!(count, 1 + 2 + hearts + food);
        let mut armored = input();
        armored.armor = 11;
        assert_eq!(quads(&armored, 1280, 720, 3.0) - count_of_baseline(), 10);
    }

    fn count_of_baseline() -> usize {
        quads(&input(), 1280, 720, 3.0)
    }

    #[test]
    fn damage_makes_hearts_blink_with_the_old_health() {
        let mut hud = Hud::default();
        let mut hurt = input();
        hud.advance(0.05, &hurt);
        hurt.health = 14.0;
        hud.advance(0.05, &hurt);
        assert_eq!(hud.vitals.old_health(), 20);
        assert!(!hud.vitals.blinking());
        for _ in 0..3 {
            hud.advance(0.05, &hurt);
        }
        assert!(hud.vitals.blinking());
        let mut ui = Ui::new();
        ui.begin(1280, 720, 3.0);
        hud.draw(&mut ui, &hurt);
        let quads = ui.vertex_count() / 4;
        let heart_quads = BAR_SLOTS as usize + 10 + 7;
        let food_quads = 2 * BAR_SLOTS as usize;
        assert_eq!(quads, 1 + 2 + heart_quads + food_quads);
        for _ in 0..20 {
            hud.advance(0.05, &hurt);
        }
        assert!(!hud.vitals.blinking());
    }

    #[test]
    fn an_empty_stomach_shakes_the_food_icons() {
        let mut hud = Hud::default();
        let mut hungry = input();
        hungry.food = 2;
        hungry.saturation = 0.0;
        let mut shakes = Vec::new();
        for _ in 0..12 {
            hud.advance(0.05, &hungry);
            shakes.push((0..10).any(|slot| hud.vitals.food_offset(slot) != 0.0));
        }
        assert!(shakes.iter().any(|&shaking| shaking));
        let mut fed = input();
        fed.saturation = 1.0;
        let mut calm = Hud::default();
        for _ in 0..12 {
            calm.advance(0.05, &fed);
            assert!((0..10).all(|slot| calm.vitals.food_offset(slot) == 0.0));
        }
    }

    #[test]
    fn creative_freezes_the_vitals_clock() {
        let mut hud = Hud::default();
        let mut creative = input();
        creative.game_mode = 1;
        hud.advance(0.05, &creative);
        hud.advance(0.05, &creative);
        creative.health = 10.0;
        hud.advance(0.05, &creative);
        assert!(!hud.vitals.blinking());
    }

    #[test]
    fn hud_input_reads_the_tracked_player_state() {
        use crate::v774_player::Outgoing;
        let mut player = LocalPlayer::new();
        player.join(5, 0, false);
        player.apply_health(&SetHealth {
            health: 16.5,
            food: 13,
            saturation: 3.0,
        });
        let mut out: Vec<Outgoing> = Vec::new();
        player.select_slot(4, &mut out);
        let input = HudInput::from_player(&player, true, false);
        assert_eq!(input.health, 16.5);
        assert_eq!(input.food, 13);
        assert_eq!(input.saturation, 3.0);
        assert_eq!(input.game_mode, GAME_MODE_SURVIVAL);
        assert_eq!(input.selected_slot, 4);
        assert!(input.grabbed);
        assert!(!input.freecam);
        player.apply_held_slot(7);
        assert_eq!(
            HudInput::from_player(&player, false, false).selected_slot,
            7
        );
        player.join(5, 1, true);
        let creative = HudInput::from_player(&player, true, false);
        assert_eq!(creative.game_mode, 1);
        assert!(creative.hardcore);
        assert_eq!(creative.health, 0.0);
    }

    #[test]
    fn item_colors_are_stable_distinct_and_visible() {
        assert_eq!(color_of(b"minecraft:stone"), color_of(b"minecraft:stone"));
        assert_ne!(color_of(b"minecraft:stone"), color_of(b"minecraft:dirt"));
        assert_ne!(
            color_of(b"minecraft:stone"),
            color_of(b"minecraft:snowball")
        );
        for name in [
            b"minecraft:stone".as_slice(),
            b"minecraft:dirt",
            b"minecraft:grass_block",
            b"minecraft:snowball",
        ] {
            let color = color_of(name);
            for shift in [0_u32, 8, 16] {
                let channel = (color >> shift) & 0xff;
                assert!(
                    (0x40..=0xbf).contains(&channel),
                    "channel {channel:#x} of {color:#x} stays mid-range"
                );
            }
        }
    }

    #[test]
    fn icons_resolve_names_from_the_network_then_the_items_report() {
        let report = br#"{"minecraft:stone": {}, "minecraft:dirt": {}, "minecraft:snowball": {}}"#;
        let items = ItemRegistry::from_items_report(report.as_slice()).unwrap();
        let mut inventory = InventoryState::default();
        inventory.player_slots[MENU_HOTBAR_FIRST] = Slot {
            count: 5,
            item_id: 1,
            added: Vec::new(),
            removed: Vec::new(),
        };
        inventory.player_slots[MENU_HOTBAR_FIRST + 1] = Slot {
            count: 2,
            item_id: 99,
            added: Vec::new(),
            removed: Vec::new(),
        };
        let empty = RegistryLookups::empty();
        let icons = menu_icons(&inventory, &empty, &items, &mut |_| None);
        assert_eq!(
            icons[MENU_HOTBAR_FIRST].rgb,
            color_of(b"minecraft:snowball"),
            "ids index the alphabetically ordered items report"
        );
        assert_eq!(icons[MENU_HOTBAR_FIRST].count, 5);
        assert_eq!(
            icons[MENU_HOTBAR_FIRST + 1].rgb,
            color_of(&99_i32.to_le_bytes()),
            "unknown ids fall back to a numeric hash"
        );
        assert!(icons[MENU_MAIN_FIRST].is_empty());
        let slot = slot_icon(
            &inventory.player_slots[MENU_HOTBAR_FIRST],
            &empty,
            &items,
            &mut |_| None,
        );
        assert_eq!(slot, icons[MENU_HOTBAR_FIRST]);
        assert_eq!(
            slot_icon(&Slot::empty(), &empty, &items, &mut |_| None),
            SlotIcon::EMPTY
        );
    }

    #[test]
    fn resolved_icons_carry_their_atlas_slot_and_unknown_ids_stay_squares() {
        let report = br#"{"minecraft:stone": {}, "minecraft:dirt": {}}"#;
        let items = ItemRegistry::from_items_report(report.as_slice()).unwrap();
        let empty = RegistryLookups::empty();
        let mut asked = Vec::new();
        let mut resolve = |name: &str| {
            asked.push(name.to_string());
            Some(7)
        };
        let known = item_icon(0, 3, &empty, &items, &mut resolve);
        assert_eq!(known.slot, Some(7));
        assert_eq!(known.count, 3);
        let unknown = item_icon(50, 1, &empty, &items, &mut resolve);
        assert_eq!(unknown.slot, None);
        assert_eq!(unknown.rgb, color_of(&50_i32.to_le_bytes()));
        assert_eq!(asked, vec!["minecraft:dirt".to_string()]);
    }

    #[test]
    fn filled_hotbar_slots_draw_icons_and_counts() {
        let base = quads(&input(), 1280, 720, 3.0);
        let mut filled = input();
        filled.hotbar[0] = SlotIcon {
            rgb: 0x808080,
            count: 1,
            slot: None,
        };
        assert_eq!(
            quads(&filled, 1280, 720, 3.0) - base,
            1,
            "a single-item stack draws only the icon"
        );
        filled.hotbar[1] = SlotIcon {
            rgb: 0x804020,
            count: 37,
            slot: None,
        };
        let delta = quads(&filled, 1280, 720, 3.0) - base;
        assert!(
            delta >= 3,
            "a 37-count stack adds the icon and two shadowed digit glyphs, got {delta}"
        );
    }

    #[test]
    fn inventory_slot_rectangles_match_the_vanilla_layout() {
        let origin = inventory_origin(427.0, 240.0);
        assert_eq!(origin, (125.0, 37.0));
        assert_eq!(inventory_slot_rect(origin, 9), Some((132.0, 121.0)));
        assert_eq!(inventory_slot_rect(origin, 17), Some((276.0, 121.0)));
        assert_eq!(inventory_slot_rect(origin, 35), Some((276.0, 157.0)));
        assert_eq!(inventory_slot_rect(origin, 36), Some((132.0, 179.0)));
        assert_eq!(inventory_slot_rect(origin, 44), Some((276.0, 179.0)));
        assert_eq!(inventory_slot_rect(origin, 0), Some((278.0, 64.0)));
        assert_eq!(inventory_slot_rect(origin, 1), Some((222.0, 54.0)));
        assert_eq!(inventory_slot_rect(origin, 2), Some((240.0, 54.0)));
        assert_eq!(inventory_slot_rect(origin, 3), Some((222.0, 72.0)));
        assert_eq!(inventory_slot_rect(origin, 4), Some((240.0, 72.0)));
        assert_eq!(inventory_slot_rect(origin, 5), None);
        assert_eq!(inventory_slot_rect(origin, 8), None);
        assert_eq!(inventory_slot_rect(origin, 45), None);
    }

    #[test]
    fn the_crafting_grid_and_result_are_hit_in_the_player_inventory() {
        let origin = inventory_origin(WIDTH, HEIGHT);
        for menu in MENU_RESULT..MENU_GRID_END {
            let Some((x, y)) = inventory_slot_rect(origin, menu) else {
                panic!("menu {menu} has no rectangle");
            };
            assert_eq!(
                inventory_slot_at((x + 1.0, y + 1.0), WIDTH, HEIGHT),
                Some(menu as i16)
            );
            assert_eq!(
                inventory_slot_at((x + INV_CELL - 1.0, y + INV_CELL - 1.0), WIDTH, HEIGHT),
                Some(menu as i16)
            );
        }
        let arrow = (origin.0 + INV_ARROW_X + 6.0, origin.1 + INV_ARROW_Y + 7.0);
        assert_eq!(inventory_slot_at(arrow, WIDTH, HEIGHT), None);
    }

    #[test]
    fn inventory_hit_testing_inverts_the_layout() {
        let origin = inventory_origin(WIDTH, HEIGHT);
        for menu in MENU_MAIN_FIRST..MENU_HOTBAR_END {
            let Some((x, y)) = inventory_slot_rect(origin, menu) else {
                panic!("menu {menu} has no rectangle");
            };
            assert_eq!(
                inventory_slot_at((x + 1.0, y + 1.0), WIDTH, HEIGHT),
                Some(menu as i16)
            );
            assert_eq!(
                inventory_slot_at((x + INV_CELL - 1.0, y + INV_CELL - 1.0), WIDTH, HEIGHT),
                Some(menu as i16)
            );
        }
        assert_eq!(
            inventory_slot_at((origin.0 + INV_CELLS_X, origin.1 + 139.0), WIDTH, HEIGHT),
            None,
            "the gap between the main grid and the hotbar hits nothing"
        );
        assert_eq!(
            inventory_slot_at(
                (origin.0 + INV_CELLS_X, origin.1 + INV_MAIN_Y - 1.0),
                WIDTH,
                HEIGHT
            ),
            None
        );
        assert_eq!(
            inventory_slot_at((origin.0 - 1.0, origin.1 + INV_MAIN_Y), WIDTH, HEIGHT),
            None
        );
        assert_eq!(
            inventory_slot_at(
                (
                    origin.0 + INV_CELLS_X + INV_CELL * 9.0,
                    origin.1 + INV_MAIN_Y
                ),
                WIDTH,
                HEIGHT
            ),
            None
        );
    }

    #[test]
    fn the_inventory_overlay_draws_cells_items_counts_and_the_cursor_stack() {
        let mut icons = [SlotIcon::EMPTY; PLAYER_MENU_SLOTS];
        icons[MENU_HOTBAR_FIRST] = SlotIcon {
            rgb: 0x808080,
            count: 64,
            slot: None,
        };
        icons[MENU_MAIN_FIRST + 11] = SlotIcon {
            rgb: 0x4080c0,
            count: 1,
            slot: None,
        };
        let cursor = SlotIcon {
            rgb: 0x909090,
            count: 3,
            slot: None,
        };
        let mut ui = Ui::new();
        ui.begin(1280, 720, 3.0);
        let (width, height) = ui.size();
        let origin = inventory_origin(width, height);
        let Some((hx, hy)) = inventory_slot_rect(origin, MENU_MAIN_FIRST) else {
            panic!("menu slot 9 has no rectangle");
        };
        draw_inventory(&mut ui, &icons, cursor, (hx + 4.0, hy + 4.0));
        let quads = ui.vertex_count() / 4;
        let cells = (MENU_GRID_END + MENU_HOTBAR_END - MENU_MAIN_FIRST) * 2;
        let arrow = 4;
        let panel = 2;
        let hover = 1;
        let counted = 1 + 4;
        let single = 1;
        let carried = 1 + 2;
        assert_eq!(
            quads,
            panel + cells + arrow + hover + counted + single + carried
        );
        let mut empty_cursor = Ui::new();
        empty_cursor.begin(1280, 720, 3.0);
        draw_inventory(&mut empty_cursor, &icons, SlotIcon::EMPTY, (0.0, 0.0));
        assert_eq!(
            empty_cursor.vertex_count() / 4,
            panel + cells + arrow + counted + single,
            "an empty cursor and a miss hover draw nothing extra"
        );
    }
}
