use std::time::Instant;

use mako_assets::{
    GUI_ANVIL, GUI_BREWING, GUI_CHEST, GUI_CRAFTING, GUI_DISPENSER, GUI_ENCHANTING, GUI_FURNACE,
    GUI_HOPPER, GUI_INVENTORY, GuiSheet,
};
use mako_inventory::{Key, Kind, Session};
use mako_protocol::play::ClientPacket;
use mako_render::{Ui, rgb, rgba};
use mako_world::{Inventory, ItemStack};

use crate::chat::{self, Translations};
use crate::font::BitmapFont;
use crate::item_icons::ItemIcons;
use crate::net::WindowUpdate;
use crate::tooltip;

const TEXT: u32 = 0x404040;
const WHITE: u32 = 0xffffff;
const SHEET_BOTTOM: f32 = 126.0;
const CHEST_BOTTOM_HEIGHT: f32 = 96.0;
const TOOLTIP_BACKGROUND: u32 = 0xf0100010;
const TOOLTIP_BORDER: u32 = 0x505000ff;

pub struct ContainerUi {
    session: Session,
    title: String,
    icons: ItemIcons,
    mouse: (i32, i32),
    shift: bool,
    ctrl: bool,
    started: Instant,
    dragging: bool,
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
    pub fn new(icons: ItemIcons) -> Self {
        Self {
            session: Session::new(),
            title: String::new(),
            icons,
            mouse: (0, 0),
            shift: false,
            ctrl: false,
            started: Instant::now(),
            dragging: false,
        }
    }

    pub fn set_icons(&mut self, icons: ItemIcons) {
        self.icons = icons;
    }

    pub fn is_open(&self) -> bool {
        self.session.is_open()
    }

    pub fn reset(&mut self) {
        self.session.reset();
        self.title.clear();
        self.dragging = false;
    }

    pub fn set_creative(&mut self, creative: bool) {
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
        if pressed {
            self.dragging = true;
            let now = self.now_ms();
            self.session.mouse_press(inv, x, y, button, self.shift, now)
        } else {
            self.dragging = false;
            self.session.mouse_release(inv, x, y, button, self.shift)
        }
    }

    pub fn key(&mut self, inv: &mut Inventory, key: Key) -> Vec<ClientPacket> {
        let focus = self.session.window().slot_at(self.mouse.0, self.mouse.1);
        self.session.key_pressed(inv, key, self.ctrl, focus)
    }

    pub fn draw_hotbar_items(&self, ui: &mut Ui, font: &BitmapFont, inv: &Inventory) {
        let (w, h) = ui.size();
        let left = (w / 2.0 - 91.0).floor() + 3.0;
        for i in 0..9 {
            if let Some(stack) = inv.slot(mako_world::inventory::HOTBAR_START + i) {
                self.icons
                    .draw_full(ui, font, left + i as f32 * 20.0, h - 19.0, stack);
            }
        }
    }

    pub fn draw(&mut self, ui: &mut Ui, font: &BitmapFont, inv: &Inventory, lang: &Translations) {
        if !self.session.is_open() {
            return;
        }
        let (w, h) = ui.size();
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
            }
            _ => {
                font.draw_flat(ui, ox + 8.0, oy + 6.0, &self.title, rgb(TEXT));
                let label = translate(lang, "container.inventory");
                font.draw_flat(ui, ox + 8.0, oy + gh - 94.0, &label, rgb(TEXT));
            }
        }
        let hover = window.slot_at(self.mouse.0, self.mouse.1);
        for (i, spec) in window.layout.slots.iter().enumerate() {
            let (x, y) = (ox + f32::from(spec.x), oy + f32::from(spec.y));
            if let Some(stack) = window.stack(inv, i) {
                self.icons.draw_full(ui, font, x, y, stack);
            }
            if hover == Some(i) {
                ui.rect(x, y, 16.0, 16.0, rgba(0xffffff, 0.5), 0.0);
            }
        }
        let (mx, my) = (self.mouse.0 as f32, self.mouse.1 as f32);
        if let Some(stack) = &self.session.cursor {
            self.icons.draw_full(ui, font, mx - 8.0, my - 8.0, stack);
        } else if let Some(stack) = hover.and_then(|i| window.stack(inv, i)) {
            Self::tooltip(ui, font, lang, stack, mx, my, (w, h));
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

fn translate(lang: &Translations, key: &str) -> String {
    let json = serde_json::json!({ "translate": key }).to_string();
    chat::plain(&chat::parse(&json, lang))
}
