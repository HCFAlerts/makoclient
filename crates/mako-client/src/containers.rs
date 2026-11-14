use std::time::Instant;

use mako_assets::{
    GUI_ANVIL, GUI_BREWING, GUI_CHEST, GUI_CRAFTING, GUI_DISPENSER, GUI_ENCHANTING, GUI_FURNACE,
    GUI_HOPPER, GUI_INVENTORY, GuiSheet,
};
use mako_inventory::progress::{self, AnvilCost, RowState};
use mako_inventory::{Key, Kind, Session};
use mako_protocol::play::ClientPacket;
use mako_protocol::play::serverbound::EnchantItem;
use mako_render::{Ui, rgb, rgba};
use mako_world::{Effect, Effects, Inventory, ItemStack};

use crate::chat::{self, Translations};
use crate::font::BitmapFont;
use crate::items::ItemIcons;
use crate::net::WindowUpdate;
use crate::tooltip;

const TEXT: u32 = 0x404040;
const WHITE: u32 = 0xffffff;
const SHEET_BOTTOM: f32 = 126.0;
const CHEST_BOTTOM_HEIGHT: f32 = 96.0;
const TOOLTIP_BACKGROUND: u32 = 0xf0100010;
const TOOLTIP_BORDER: u32 = 0x505000ff;
const PLAYER_ANCHOR: (f32, f32) = (51.0, 75.0);
const PLAYER_EYE_LIFT: f32 = 50.0;
const EFFECT_PANEL: (f32, f32) = (140.0, 32.0);
const EFFECT_PANEL_UV: (f32, f32) = (0.0, 166.0);
const EFFECT_ICON_SIZE: f32 = 18.0;
const EFFECT_ICON_UV: (f32, f32) = (0.0, 198.0);
const EFFECT_ICON_COLUMNS: u8 = 8;
const EFFECT_OFFSET: (f32, f32) = (-124.0, 0.0);
const EFFECT_TEXT_OFFSET: (f32, f32) = (28.0, 6.0);
const EFFECT_DURATION_COLOR: u32 = 0x7f7f7f;
const EFFECT_STEP: i32 = 33;
const EFFECT_STACK_LIMIT: usize = 5;
const EFFECT_STACK_SPAN: i32 = 132;
const EFFECT_INFINITE_TICKS: i32 = 32767;
const TICKS_PER_SECOND: i32 = 20;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlayerPreview {
    pub anchor: (f32, f32),
    pub mouse: (f32, f32),
}

pub struct ContainerUi {
    session: Session,
    title: String,
    mouse: (i32, i32),
    shift: bool,
    ctrl: bool,
    started: Instant,
    dragging: bool,
    creative: bool,
    level: i32,
}

fn sheet_for(kind: Kind) -> GuiSheet {
    match kind {
        Kind::Player => GUI_INVENTORY,
        Kind::Chest => GUI_CHEST,
        Kind::Hopper => GUI_HOPPER,
        Kind::Dispenser => GUI_DISPENSER,
        Kind::Furnace => GUI_FURNACE,
        Kind::Crafting => GUI_CRAFTING,
        Kind::Anvil => GUI_ANVIL,
        Kind::Enchanting => GUI_ENCHANTING,
        Kind::Brewing => GUI_BREWING,
    }
}

impl ContainerUi {
    pub fn new() -> Self {
        Self {
            session: Session::new(),
            title: String::new(),
            mouse: (0, 0),
            shift: false,
            ctrl: false,
            started: Instant::now(),
            dragging: false,
            creative: false,
            level: 0,
        }
    }

    pub fn is_open(&self) -> bool {
        self.session.is_open()
    }

    pub fn reset(&mut self) {
        self.session.reset();
        self.title.clear();
        self.dragging = false;
    }

    pub fn set_level(&mut self, level: i32) {
        self.level = level;
    }

    pub fn set_creative(&mut self, creative: bool) {
        self.creative = creative;
        self.session.set_creative(creative);
    }

    pub fn set_shift(&mut self, down: bool) {
        self.shift = down;
    }

    pub fn set_ctrl(&mut self, down: bool) {
        self.ctrl = down;
    }

    fn now_ms(&self) -> u64 {
        self.started.elapsed().as_millis() as u64
    }

    pub fn apply(
        &mut self,
        inv: &mut Inventory,
        updates: Vec<WindowUpdate>,
        lang: &Translations,
    ) -> Vec<ClientPacket> {
        let mut out = Vec::new();
        for update in updates {
            match update {
                WindowUpdate::Joined => self.reset(),
                WindowUpdate::SetSlot {
                    window_id,
                    slot,
                    item,
                } => self.session.server_set_slot(inv, window_id, slot, item),
                WindowUpdate::Items { window_id, items } => {
                    self.session.server_window_items(inv, window_id, items);
                }
                WindowUpdate::Open {
                    id,
                    kind,
                    title,
                    slots,
                } => {
                    if self.session.server_open(inv, id, &kind, usize::from(slots)) {
                        self.title = chat::plain(&chat::parse(&title, lang));
                    }
                }
                WindowUpdate::Close => self.session.server_close(inv),
                WindowUpdate::Property {
                    window_id,
                    property,
                    value,
                } => self.session.server_property(window_id, property, value),
                WindowUpdate::Confirm {
                    window_id,
                    action,
                    accepted,
                } => out.extend(self.session.server_confirm(window_id, action, accepted)),
            }
        }
        out
    }

    pub fn open_inventory(&mut self) -> Vec<ClientPacket> {
        self.session.open_inventory()
    }

    pub fn mouse_moved(&mut self, x: f32, y: f32) {
        self.mouse = (x.floor() as i32, y.floor() as i32);
    }

    pub fn drag(&mut self, inv: &Inventory) {
        if self.dragging {
            self.session.mouse_drag(inv, self.mouse.0, self.mouse.1);
        }
    }

    pub fn mouse_button(
        &mut self,
        inv: &mut Inventory,
        button: i32,
        pressed: bool,
    ) -> Vec<ClientPacket> {
        let (x, y) = self.mouse;
        if pressed
            && button == 0
            && let Some(row) = self.enchant_row_at(inv)
        {
            return vec![ClientPacket::EnchantItem(EnchantItem {
                window_id: self.session.window_id(),
                enchantment: row as u8,
            })];
        }
        if pressed {
            self.dragging = true;
            let now = self.now_ms();
            self.session.mouse_press(inv, x, y, button, self.shift, now)
        } else {
            self.dragging = false;
            self.session.mouse_release(inv, x, y, button, self.shift)
        }
    }

    fn enchant_row_at(&self, inv: &Inventory) -> Option<usize> {
        let window = self.session.window();
        if window.layout.kind != Kind::Enchanting {
            return None;
        }
        let (ox, oy) = (window.origin.0, window.origin.1);
        let (x, y) = (self.mouse.0 - ox, self.mouse.1 - oy);
        let lapis = window
            .stack(inv, 1)
            .map_or(0, |stack| i32::from(stack.count));
        (0..3usize).find(|&row| {
            let top = 14 + 19 * row as i32;
            (60..168).contains(&x)
                && (top..top + 19).contains(&y)
                && progress::enchant_row_state(
                    row,
                    self.session.property(row),
                    self.level,
                    self.creative,
                    lapis,
                ) == RowState::Available
        })
    }

    pub fn key(&mut self, inv: &mut Inventory, key: Key) -> Vec<ClientPacket> {
        let focus = self.session.window().slot_at(self.mouse.0, self.mouse.1);
        self.session.key_pressed(inv, key, self.ctrl, focus)
    }

    pub fn draw(
        &mut self,
        ui: &mut Ui,
        font: &BitmapFont,
        inv: &Inventory,
        icons: &ItemIcons,
        lang: &Translations,
        effects: &Effects,
    ) -> Option<PlayerPreview> {
        if !self.session.is_open() {
            return None;
        }
        let mut preview = None;
        let (w, h) = ui.size();
        self.session.set_effects_shown(!effects.is_empty());
        self.session.set_screen_size(w as i32, h as i32);
        ui.rect(0.0, 0.0, w, h, rgba(0x101010, 0.75), 0.0);
        let window = self.session.window();
        let (ox, oy) = (window.origin.0 as f32, window.origin.1 as f32);
        let (gw, gh) = (
            f32::from(window.layout.width),
            f32::from(window.layout.height),
        );
        let sheet = sheet_for(window.layout.kind);
        let (sx, sy) = (sheet.x as f32, sheet.y as f32);
        if window.layout.kind == Kind::Chest {
            let top = gh - CHEST_BOTTOM_HEIGHT;
            ui.sprite(ox, oy, gw, top, [sx, sy, gw, top], rgb(WHITE));
            ui.sprite(
                ox,
                oy + top,
                gw,
                CHEST_BOTTOM_HEIGHT,
                [sx, sy + SHEET_BOTTOM, gw, CHEST_BOTTOM_HEIGHT],
                rgb(WHITE),
            );
        } else {
            ui.sprite(ox, oy, gw, gh, [sx, sy, gw, gh], rgb(WHITE));
        }
        match window.layout.kind {
            Kind::Player => {
                let title = tooltip::strip_codes(&translate(lang, "container.crafting"));
                font.draw_flat(ui, ox + 86.0, oy + 16.0, &title, rgb(TEXT));
                if !effects.is_empty() {
                    draw_effects(ui, font, lang, sheet, effects, ox + EFFECT_OFFSET.0, oy);
                }
                ui.split_for_models();
                let anchor = (ox + PLAYER_ANCHOR.0, oy + PLAYER_ANCHOR.1);
                preview = Some(PlayerPreview {
                    anchor,
                    mouse: (
                        anchor.0 - self.mouse.0 as f32,
                        anchor.1 - PLAYER_EYE_LIFT - self.mouse.1 as f32,
                    ),
                });
            }
            _ => {
                font.draw_flat(ui, ox + 8.0, oy + 6.0, &self.title, rgb(TEXT));
                let label = translate(lang, "container.inventory");
                font.draw_flat(ui, ox + 8.0, oy + gh - 94.0, &label, rgb(TEXT));
            }
        }
        self.draw_progress(ui, font, inv, lang, (ox, oy), (gw, gh), (sx, sy));
        let hover = window.slot_at(self.mouse.0, self.mouse.1);
        for (i, spec) in window.layout.slots.iter().enumerate() {
            let (x, y) = (ox + f32::from(spec.x), oy + f32::from(spec.y));
            if let Some(stack) = window.stack(inv, i) {
                draw_stack(ui, font, icons, x, y, stack);
            }
            if hover == Some(i) {
                ui.rect(x, y, 16.0, 16.0, rgba(0xffffff, 0.5), 0.0);
            }
        }
        let (mx, my) = (self.mouse.0 as f32, self.mouse.1 as f32);
        if let Some(stack) = &self.session.cursor {
            draw_stack(ui, font, icons, mx - 8.0, my - 8.0, stack);
        } else if let Some(stack) = hover.and_then(|i| window.stack(inv, i)) {
            Self::tooltip(ui, font, lang, stack, mx, my, (w, h));
        }
        preview
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_progress(
        &self,
        ui: &mut Ui,
        font: &BitmapFont,
        inv: &Inventory,
        lang: &Translations,
        origin: (f32, f32),
        size: (f32, f32),
        sheet: (f32, f32),
    ) {
        let window = self.session.window();
        let (ox, oy) = origin;
        let (sx, sy) = sheet;
        let property = |i: usize| self.session.property(i);
        match window.layout.kind {
            Kind::Furnace => {
                let flame = progress::furnace_flame(property(0), property(1));
                if flame > 0 {
                    let f = flame as f32;
                    ui.sprite(
                        ox + 56.0,
                        oy + 36.0 + 12.0 - f,
                        14.0,
                        f + 1.0,
                        [sx + 176.0, sy + 12.0 - f, 14.0, f + 1.0],
                        rgb(WHITE),
                    );
                }
                let arrow = progress::furnace_arrow(property(2), property(3));
                if arrow > 0 {
                    let a = arrow as f32;
                    ui.sprite(
                        ox + 79.0,
                        oy + 34.0,
                        a + 1.0,
                        16.0,
                        [sx + 176.0, sy + 14.0, a + 1.0, 16.0],
                        rgb(WHITE),
                    );
                }
            }
            Kind::Brewing => {
                let arrow = progress::brewing_arrow(property(0));
                if arrow > 0 {
                    let a = arrow as f32;
                    ui.sprite(
                        ox + 97.0,
                        oy + 16.0,
                        9.0,
                        a,
                        [sx + 176.0, sy, 9.0, a],
                        rgb(WHITE),
                    );
                }
                let bubbles = progress::brewing_bubbles(property(0));
                if bubbles > 0 {
                    let b = bubbles as f32;
                    ui.sprite(
                        ox + 65.0,
                        oy + 14.0 + 29.0 - b,
                        12.0,
                        b,
                        [sx + 185.0, sy + 29.0 - b, 12.0, b],
                        rgb(WHITE),
                    );
                }
            }
            Kind::Anvil => {
                let has_output = window.stack(inv, 2).is_some();
                let text = match progress::anvil_cost(
                    property(0),
                    self.level,
                    self.creative,
                    has_output,
                ) {
                    AnvilCost::Hidden => None,
                    AnvilCost::TooExpensive => Some((
                        lang.get("container.repair.expensive")
                            .unwrap_or("Too Expensive!")
                            .to_string(),
                        0xff6060,
                    )),
                    AnvilCost::Affordable(cost) => Some((cost_text(lang, cost), 0x80ff20)),
                    AnvilCost::Unaffordable(cost) => Some((cost_text(lang, cost), 0xff6060)),
                };
                if let Some((text, color)) = text {
                    let width = font.width(&text);
                    let x = ox + size.0 - 8.0 - width;
                    ui.rect(
                        x - 2.0,
                        oy + 67.0,
                        width + 4.0,
                        12.0,
                        rgba(0x000000, 0.5),
                        0.0,
                    );
                    font.draw(ui, x, oy + 69.0, &text, rgb(color));
                }
            }
            Kind::Enchanting => {
                let lapis = window
                    .stack(inv, 1)
                    .map_or(0, |stack| i32::from(stack.count));
                let (mx, my) = (self.mouse.0 as f32 - ox, self.mouse.1 as f32 - oy);
                for row in 0..3usize {
                    let cost = property(row);
                    let state =
                        progress::enchant_row_state(row, cost, self.level, self.creative, lapis);
                    let y = 14.0 + 19.0 * row as f32;
                    let hover = (60.0..168.0).contains(&mx) && (y..y + 19.0).contains(&my);
                    let (v, icon_v, color) = match state {
                        RowState::Empty => (185.0, 0.0, 0),
                        RowState::Disabled => (185.0, 239.0, 0x407f10),
                        RowState::Available if hover => (204.0, 223.0, 0xffff80),
                        RowState::Available => (166.0, 223.0, 0x80ff20),
                    };
                    ui.sprite(
                        ox + 60.0,
                        oy + y,
                        108.0,
                        19.0,
                        [sx, sy + v, 108.0, 19.0],
                        rgb(WHITE),
                    );
                    if state != RowState::Empty {
                        let text = cost.to_string();
                        ui.sprite(
                            ox + 61.0,
                            oy + y + 1.0,
                            16.0,
                            16.0,
                            [sx + 16.0 * row as f32, sy + icon_v, 16.0, 16.0],
                            rgb(WHITE),
                        );
                        let width = font.width(&text);
                        font.draw(ui, ox + 166.0 - width, oy + y + 9.0, &text, rgb(color));
                    }
                }
            }
            _ => {}
        }
    }

    fn tooltip(
        ui: &mut Ui,
        font: &BitmapFont,
        lang: &Translations,
        stack: &ItemStack,
        x: f32,
        y: f32,
        (w, h): (f32, f32),
    ) {
        let lines = tooltip::lines(stack, lang);
        let width = lines
            .iter()
            .map(|l| font.width(&l.text))
            .fold(0.0, f32::max);
        let height = 8.0 + (lines.len().saturating_sub(1)) as f32 * 10.0 + 2.0;
        let mut left = x + 12.0;
        if left + width + 4.0 > w {
            left = x - 16.0 - width;
        }
        let top = (y - 12.0).clamp(4.0, (h - height - 4.0).max(4.0));
        ui.rect(
            left - 3.0,
            top - 4.0,
            width + 6.0,
            height + 8.0,
            rgba(TOOLTIP_BACKGROUND & 0xffffff, 0.94),
            0.0,
        );
        ui.rect(
            left - 3.0,
            top - 4.0,
            width + 6.0,
            1.0,
            rgba(TOOLTIP_BORDER & 0xffffff, 0.8),
            0.0,
        );
        ui.rect(
            left - 3.0,
            top + height + 3.0,
            width + 6.0,
            1.0,
            rgba(0x28007f, 0.8),
            0.0,
        );
        let mut at = top;
        for (i, line) in lines.iter().enumerate() {
            font.draw(ui, left, at, &line.text, line.color);
            at += if i == 0 { 12.0 } else { 10.0 };
        }
    }
}

fn cost_text(lang: &Translations, cost: i32) -> String {
    lang.get("container.repair.cost")
        .unwrap_or("Enchantment Cost: %d")
        .replace("%1$d", &cost.to_string())
        .replace("%d", &cost.to_string())
}

fn translate(lang: &Translations, key: &str) -> String {
    let json = serde_json::json!({ "translate": key }).to_string();
    chat::plain(&chat::parse(&json, lang))
}

fn draw_stack(
    ui: &mut Ui,
    font: &BitmapFont,
    icons: &ItemIcons,
    x: f32,
    y: f32,
    stack: &ItemStack,
) {
    icons.draw(ui, x, y, stack);
    icons.draw_overlay(ui, font, x, y, stack);
}

fn draw_effects(
    ui: &mut Ui,
    font: &BitmapFont,
    lang: &Translations,
    sheet: GuiSheet,
    effects: &Effects,
    x: f32,
    y: f32,
) {
    let (sx, sy) = (sheet.x as f32, sheet.y as f32);
    let step = effect_step(effects.iter().count());
    for (i, effect) in effects.iter().enumerate() {
        let top = y + (i as i32 * step) as f32;
        let (panel_u, panel_v) = EFFECT_PANEL_UV;
        let (panel_w, panel_h) = EFFECT_PANEL;
        ui.sprite(
            x,
            top,
            panel_w,
            panel_h,
            [sx + panel_u, sy + panel_v, panel_w, panel_h],
            rgb(WHITE),
        );
        if let Some(icon) = effect_icon(effect.id) {
            let (icon_u, icon_v) = EFFECT_ICON_UV;
            let u = icon_u + f32::from(icon % EFFECT_ICON_COLUMNS) * EFFECT_ICON_SIZE;
            let v = icon_v + f32::from(icon / EFFECT_ICON_COLUMNS) * EFFECT_ICON_SIZE;
            ui.sprite(
                x + 6.0,
                top + 7.0,
                EFFECT_ICON_SIZE,
                EFFECT_ICON_SIZE,
                [sx + u, sy + v, EFFECT_ICON_SIZE, EFFECT_ICON_SIZE],
                rgb(WHITE),
            );
        }
        let (text_x, text_y) = (x + EFFECT_TEXT_OFFSET.0, top + EFFECT_TEXT_OFFSET.1);
        font.draw(ui, text_x, text_y, &effect_name(lang, effect), rgb(WHITE));
        font.draw(
            ui,
            text_x,
            text_y + 10.0,
            &duration_text(effect.duration),
            rgb(EFFECT_DURATION_COLOR),
        );
    }
}

fn effect_step(count: usize) -> i32 {
    if count > EFFECT_STACK_LIMIT {
        EFFECT_STACK_SPAN / (count as i32 - 1)
    } else {
        EFFECT_STEP
    }
}

fn effect_icon(id: u8) -> Option<u8> {
    match id {
        1 => Some(0),
        2 => Some(1),
        3 => Some(2),
        4 => Some(3),
        5 => Some(4),
        8 => Some(10),
        9 => Some(11),
        10 => Some(7),
        11 => Some(14),
        12 => Some(15),
        13 => Some(16),
        14 => Some(8),
        15 => Some(13),
        16 => Some(12),
        17 => Some(9),
        18 => Some(5),
        19 => Some(6),
        20 => Some(17),
        21 => Some(7),
        22 => Some(18),
        _ => None,
    }
}

fn effect_name_key(id: u8) -> &'static str {
    match id {
        1 => "potion.moveSpeed",
        2 => "potion.moveSlowdown",
        3 => "potion.digSpeed",
        4 => "potion.digSlowDown",
        5 => "potion.damageBoost",
        6 => "potion.heal",
        7 => "potion.harm",
        8 => "potion.jump",
        9 => "potion.confusion",
        10 => "potion.regeneration",
        11 => "potion.resistance",
        12 => "potion.fireResistance",
        13 => "potion.waterBreathing",
        14 => "potion.invisibility",
        15 => "potion.blindness",
        16 => "potion.nightVision",
        17 => "potion.hunger",
        18 => "potion.weakness",
        19 => "potion.poison",
        20 => "potion.wither",
        21 => "potion.healthBoost",
        22 => "potion.absorption",
        23 => "potion.saturation",
        _ => "potion.empty",
    }
}

fn effect_name(lang: &Translations, effect: &Effect) -> String {
    let mut name = translate(lang, effect_name_key(effect.id));
    if (1..=9).contains(&effect.amplifier) {
        let level = format!("enchantment.level.{}", effect.amplifier + 1);
        name.push(' ');
        name.push_str(&translate(lang, &level));
    }
    name
}

fn duration_text(ticks: i32) -> String {
    if ticks >= EFFECT_INFINITE_TICKS {
        return "**:**".to_string();
    }
    let seconds = ticks.max(0) / TICKS_PER_SECOND;
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn effect_rows_use_fixed_step_up_to_five() {
        assert_eq!(effect_step(1), 33);
        assert_eq!(effect_step(3), 33);
        assert_eq!(effect_step(5), 33);
    }

    #[test]
    fn effect_rows_share_the_stack_span_above_five() {
        assert_eq!(effect_step(6), 26);
        assert_eq!(effect_step(7), 22);
        assert_eq!(effect_step(12), 12);
    }

    #[test]
    fn duration_counts_minutes_and_seconds() {
        assert_eq!(duration_text(0), "0:00");
        assert_eq!(duration_text(19), "0:00");
        assert_eq!(duration_text(20), "0:01");
        assert_eq!(duration_text(20 * 45), "0:45");
        assert_eq!(duration_text(20 * 90), "1:30");
        assert_eq!(duration_text(20 * 60 * 27), "27:00");
        assert_eq!(duration_text(EFFECT_INFINITE_TICKS - 1), "27:18");
    }

    #[test]
    fn infinite_duration_shows_stars() {
        assert_eq!(duration_text(EFFECT_INFINITE_TICKS), "**:**");
        assert_eq!(duration_text(i32::MAX), "**:**");
    }

    #[test]
    fn icon_grid_matches_inventory_sheet() {
        assert_eq!(effect_icon(6), None);
        assert_eq!(effect_icon(7), None);
        assert_eq!(effect_icon(23), None);
        let grid = |icon: u8| (icon % EFFECT_ICON_COLUMNS, icon / EFFECT_ICON_COLUMNS);
        assert_eq!(grid(effect_icon(1).unwrap()), (0, 0));
        assert_eq!(grid(effect_icon(9).unwrap()), (3, 1));
        assert_eq!(grid(effect_icon(22).unwrap()), (2, 2));
    }
}
