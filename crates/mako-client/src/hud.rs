use std::collections::VecDeque;
use std::sync::Arc;
use std::time::{Duration, Instant};

use mako_assets::{GUI_ICONS, GUI_WIDGETS};
use mako_render::{Color, Ui, rgb, rgba};
use mako_world::Inventory;
use mako_world::inventory::HOTBAR_START;

use crate::chat::Span;
use crate::font::{BitmapFont, LINE};
use crate::items::ItemIcons;
use crate::widgets::{self, BUTTON_H, Rect};

const WHITE: u32 = 0xffffff;
const XP_GREEN: u32 = 0x80ff20;

const CHAT_KEEP: usize = 100;
const CHAT_VISIBLE: usize = 10;
const CHAT_OPEN_VISIBLE: usize = 20;
const CHAT_SHOW: Duration = Duration::from_secs(10);
const CHAT_WIDTH: f32 = 320.0;
pub const MAX_CHAT_CHARS: usize = 100;

const BUTTON_W: f32 = 200.0;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Screen {
    Playing,
    Paused,
    Chat(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuAction {
    Resume,
    Options,
    Quit,
}

struct Button {
    label: &'static str,
    action: Option<MenuAction>,
    row: f32,
}

const BUTTONS: [Button; 3] = [
    Button {
        label: "Back to Game",
        action: Some(MenuAction::Resume),
        row: 24.0,
    },
    Button {
        label: "Options...",
        action: Some(MenuAction::Options),
        row: 96.0,
    },
    Button {
        label: "Disconnect",
        action: Some(MenuAction::Quit),
        row: 120.0,
    },
];

#[derive(Debug, Clone, Default)]
pub struct HudInfo {
    pub fps: u32,
    pub position: Option<(f64, f64, f64)>,
    pub yaw: f32,
    pub pitch: f32,
    pub chunks: usize,
    pub entities: usize,
    pub health: Option<f32>,
    pub food: Option<i32>,
    pub experience: Option<(f32, i32)>,
    pub survival: bool,
    pub server: Option<String>,
    pub flying: bool,
}

struct ChatLine {
    spans: Vec<Span>,
    at: Instant,
}

pub struct Hud {
    pub screen: Screen,
    pub debug: bool,
    font: BitmapFont,
    chat: VecDeque<ChatLine>,
    cursor: (f32, f32),
    pub items: Arc<ItemIcons>,
}

fn icon(u: f32, v: f32, w: f32, h: f32) -> [f32; 4] {
    [GUI_ICONS.x as f32 + u, GUI_ICONS.y as f32 + v, w, h]
}

fn widget(u: f32, v: f32, w: f32, h: f32) -> [f32; 4] {
    [GUI_WIDGETS.x as f32 + u, GUI_WIDGETS.y as f32 + v, w, h]
}

fn with_alpha(color: Color, alpha: f32) -> Color {
    [color[0], color[1], color[2], color[3] * alpha]
}

pub fn gui_scale(width: u32, height: u32) -> f32 {
    let mut scale = 1;
    while scale < 4 && width / (scale + 1) >= 320 && height / (scale + 1) >= 240 {
        scale += 1;
    }
    scale as f32
}

impl Hud {
    pub fn new(font: BitmapFont) -> Self {
        Self {
            screen: Screen::Playing,
            debug: false,
            font,
            chat: VecDeque::new(),
            cursor: (-1.0, -1.0),
            items: Arc::default(),
        }
    }

    pub fn set_cursor(&mut self, x: f32, y: f32) {
        self.cursor = (x, y);
    }

    pub fn push_chat(&mut self, spans: Vec<Span>, now: Instant) {
        if spans.is_empty() {
            return;
        }
        self.chat.push_back(ChatLine { spans, at: now });
        while self.chat.len() > CHAT_KEEP {
            self.chat.pop_front();
        }
    }

    pub fn type_text(&mut self, text: &str) {
        if let Screen::Chat(line) = &mut self.screen {
            for c in text.chars().filter(|c| !c.is_control()) {
                if line.chars().count() < MAX_CHAT_CHARS {
                    line.push(c);
                }
            }
        }
    }

    pub fn backspace(&mut self) {
        if let Screen::Chat(line) = &mut self.screen {
            line.pop();
        }
    }

    fn button_rect(size: (f32, f32), button: &Button) -> Rect {
        Rect::new(
            size.0 / 2.0 - BUTTON_W / 2.0,
            size.1 / 4.0 + button.row - 16.0,
            BUTTON_W,
            BUTTON_H,
        )
    }

    pub fn button_hovered(&self, size: (f32, f32)) -> bool {
        self.screen == Screen::Paused
            && BUTTONS
                .iter()
                .any(|b| Self::button_rect(size, b).contains(self.cursor))
    }

    pub fn click(&self, size: (f32, f32)) -> Option<MenuAction> {
        if self.screen != Screen::Paused {
            return None;
        }
        BUTTONS
            .iter()
            .find(|b| Self::button_rect(size, b).contains(self.cursor))
            .and_then(|b| b.action)
    }

    pub fn draw(&self, ui: &mut Ui, info: &HudInfo, inventory: &Inventory, now: Instant) {
        let size = ui.size();
        if self.screen != Screen::Paused && !self.debug {
            Self::crosshair(ui, size);
        }
        self.hotbar(ui, size, inventory);
        if info.survival {
            self.vitals(ui, size, info);
        }
        if self.debug {
            self.debug_screen(ui, size, info);
        }
        self.draw_chat(ui, size, now);
        if self.screen == Screen::Paused {
            self.pause_menu(ui, size);
        }
    }

    fn crosshair(ui: &mut Ui, (w, h): (f32, f32)) {
        let x = (w / 2.0 - 7.0).floor();
        let y = (h / 2.0 - 7.0).floor();
        ui.sprite(x, y, 16.0, 16.0, icon(0.0, 0.0, 16.0, 16.0), rgb(WHITE));
    }

    fn hotbar(&self, ui: &mut Ui, (w, h): (f32, f32), inventory: &Inventory) {
        let slot = inventory.selected();
        let x = (w / 2.0 - 91.0).floor();
        ui.sprite(
            x,
            h - 22.0,
            182.0,
            22.0,
            widget(0.0, 0.0, 182.0, 22.0),
            rgb(WHITE),
        );
        let sx = x - 1.0 + f32::from(slot.min(8)) * 20.0;
        ui.sprite(
            sx,
            h - 23.0,
            24.0,
            24.0,
            widget(0.0, 22.0, 24.0, 24.0),
            rgb(WHITE),
        );
        let top = h - 19.0;
        for i in 0..9 {
            if let Some(stack) = inventory.slot(HOTBAR_START + i) {
                let ix = x + 3.0 + i as f32 * 20.0;
                self.items.draw(ui, ix, top, stack);
            }
        }
        for i in 0..9 {
            if let Some(stack) = inventory.slot(HOTBAR_START + i) {
                let ix = x + 3.0 + i as f32 * 20.0;
                self.items.draw_overlay(ui, &self.font, ix, top, stack);
            }
        }
    }

    fn vitals(&self, ui: &mut Ui, (w, h): (f32, f32), info: &HudInfo) {
        let left = (w / 2.0 - 91.0).floor();
        let right = (w / 2.0 + 91.0).floor();
        let top = h - 39.0;
        if let Some(health) = info.health {
            let points = health.max(0.0).ceil() as i32;
            for i in 0..10 {
                let x = left + i as f32 * 8.0;
                ui.sprite(x, top, 9.0, 9.0, icon(16.0, 0.0, 9.0, 9.0), rgb(WHITE));
                if i * 2 + 1 < points {
                    ui.sprite(x, top, 9.0, 9.0, icon(52.0, 0.0, 9.0, 9.0), rgb(WHITE));
                } else if i * 2 + 1 == points {
                    ui.sprite(x, top, 9.0, 9.0, icon(61.0, 0.0, 9.0, 9.0), rgb(WHITE));
                }
            }
        }
        if let Some(food) = info.food {
            for i in 0..10 {
                let x = right - i as f32 * 8.0 - 9.0;
                ui.sprite(x, top, 9.0, 9.0, icon(16.0, 27.0, 9.0, 9.0), rgb(WHITE));
                if i * 2 + 1 < food {
                    ui.sprite(x, top, 9.0, 9.0, icon(52.0, 27.0, 9.0, 9.0), rgb(WHITE));
                } else if i * 2 + 1 == food {
                    ui.sprite(x, top, 9.0, 9.0, icon(61.0, 27.0, 9.0, 9.0), rgb(WHITE));
                }
            }
        }
        if let Some((bar, level)) = info.experience {
            let y = h - 29.0;
            ui.sprite(left, y, 182.0, 5.0, icon(0.0, 64.0, 182.0, 5.0), rgb(WHITE));
            let filled = (bar.clamp(0.0, 1.0) * 183.0).floor().min(182.0);
            ui.sprite(
                left,
                y,
                filled,
                5.0,
                icon(0.0, 69.0, filled, 5.0),
                rgb(WHITE),
            );
            if level > 0 {
                let text = level.to_string();
                let tx = (w / 2.0 - self.font.width(&text) / 2.0).floor();
                let ty = h - 35.0;
                for (dx, dy) in [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
                    self.font.draw_flat(ui, tx + dx, ty + dy, &text, rgb(0));
                }
                self.font.draw_flat(ui, tx, ty, &text, rgb(XP_GREEN));
            }
        }
    }

    fn debug_screen(&self, ui: &mut Ui, (w, _): (f32, f32), info: &HudInfo) {
        let mut left = vec![
            format!("Mako Client 1.8.9 ({} fps)", info.fps),
            format!("C: {} chunks, E: {} entities", info.chunks, info.entities),
        ];
        if let Some((x, y, z)) = info.position {
            left.push(String::new());
            left.push(format!("XYZ: {x:.3} / {y:.5} / {z:.3}"));
            left.push(format!(
                "Block: {} {} {}",
                x.floor() as i64,
                y.floor() as i64,
                z.floor() as i64
            ));
            let yaw = info.yaw.rem_euclid(360.0);
            let facing = match ((yaw + 45.0) / 90.0) as i32 % 4 {
                0 => "south (Towards positive Z)",
                1 => "west (Towards negative X)",
                2 => "north (Towards negative Z)",
                _ => "east (Towards positive X)",
            };
            left.push(format!(
                "Facing: {facing} ({:.1} / {:.1})",
                wrap_degrees(info.yaw),
                info.pitch
            ));
        }
        if info.flying {
            left.push("Flying".to_string());
        }
        let mut right = Vec::new();
        if let Some(server) = &info.server {
            right.push(format!("Server: {server}"));
        }
        let background = rgba(0x505050, 0.56);
        for (i, line) in left.iter().enumerate() {
            if line.is_empty() {
                continue;
            }
            let y = 2.0 + i as f32 * LINE;
            ui.rect(
                1.0,
                y - 1.0,
                self.font.width(line) + 1.0,
                LINE,
                background,
                0.0,
            );
            self.font.draw_flat(ui, 2.0, y, line, rgb(0xe0e0e0));
        }
        for (i, line) in right.iter().enumerate() {
            let y = 2.0 + i as f32 * LINE;
            let lw = self.font.width(line);
            ui.rect(w - lw - 3.0, y - 1.0, lw + 1.0, LINE, background, 0.0);
            self.font
                .draw_flat(ui, w - lw - 2.0, y, line, rgb(0xe0e0e0));
        }
    }

    fn draw_chat(&self, ui: &mut Ui, (w, h): (f32, f32), now: Instant) {
        let open = matches!(self.screen, Screen::Chat(_));
        let limit = if open {
            CHAT_OPEN_VISIBLE
        } else {
            CHAT_VISIBLE
        };
        let bottom = h - 48.0;
        let lines = self.chat.iter().rev().take(limit).filter_map(|line| {
            if open {
                return Some((line, 1.0f32));
            }
            let age = now.saturating_duration_since(line.at);
            if age >= CHAT_SHOW {
                return None;
            }
            let t = (CHAT_SHOW - age).as_secs_f32().clamp(0.0, 1.0);
            Some((line, t * t))
        });
        for (i, (line, alpha)) in lines.enumerate() {
            let y = bottom - (i + 1) as f32 * LINE;
            ui.rect(2.0, y, CHAT_WIDTH + 4.0, LINE, rgba(0, 0.5 * alpha), 0.0);
            let mut pen = 4.0;
            for span in &line.spans {
                pen += self
                    .font
                    .draw(ui, pen, y + 1.0, &span.text, with_alpha(span.color, alpha));
                if pen > CHAT_WIDTH {
                    break;
                }
            }
        }
        if let Screen::Chat(text) = &self.screen {
            ui.rect(2.0, h - 14.0, w - 4.0, 12.0, rgba(0, 0.5), 0.0);
            let shown = self.fit_tail(text, w - 12.0);
            let tw = self.font.draw(ui, 4.0, h - 12.0, shown, rgb(0xe0e0e0));
            if (now.elapsed().as_millis() / 300).is_multiple_of(2) {
                self.font.draw(ui, 4.0 + tw, h - 12.0, "_", rgb(0xe0e0e0));
            }
        }
    }

    fn fit_tail<'a>(&self, text: &'a str, max: f32) -> &'a str {
        let mut start = 0;
        while self.font.width(&text[start..]) > max {
            match text[start..].chars().next() {
                Some(c) => start += c.len_utf8(),
                None => break,
            }
        }
        &text[start..]
    }

    fn pause_menu(&self, ui: &mut Ui, size: (f32, f32)) {
        widgets::dim(ui);
        self.font
            .draw_centered(ui, size.0 / 2.0, 40.0, "Game menu", rgb(WHITE));
        for button in &BUTTONS {
            let rect = Self::button_rect(size, button);
            widgets::button(
                ui,
                &self.font,
                rect,
                button.label,
                button.action.is_some(),
                self.cursor,
            );
        }
    }
}

fn wrap_degrees(value: f32) -> f32 {
    let v = value.rem_euclid(360.0);
    if v >= 180.0 { v - 360.0 } else { v }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hud() -> Hud {
        Hud::new(BitmapFont::from_atlas(&[]))
    }

    #[test]
    fn auto_gui_scale_matches_window_size() {
        assert_eq!(gui_scale(854, 480), 2.0);
        assert_eq!(gui_scale(1280, 720), 3.0);
        assert_eq!(gui_scale(1920, 1080), 4.0);
        assert_eq!(gui_scale(400, 300), 1.0);
        assert_eq!(gui_scale(3840, 2160), 4.0);
    }

    #[test]
    fn only_enabled_buttons_click_and_only_when_paused() {
        let mut hud = hud();
        let size = (427.0, 240.0);
        let resume = Hud::button_rect(size, &BUTTONS[0]);
        hud.set_cursor(resume.x + 5.0, resume.y + 5.0);
        assert_eq!(hud.click(size), None);
        hud.screen = Screen::Paused;
        assert_eq!(hud.click(size), Some(MenuAction::Resume));
        let options = Hud::button_rect(size, &BUTTONS[1]);
        hud.set_cursor(options.x + 5.0, options.y + 5.0);
        assert_eq!(hud.click(size), Some(MenuAction::Options));
        assert!(hud.button_hovered(size));
        hud.set_cursor(0.0, 0.0);
        assert!(!hud.button_hovered(size));
        hud.screen = Screen::Playing;
        hud.set_cursor(options.x + 5.0, options.y + 5.0);
        assert!(!hud.button_hovered(size));
        hud.screen = Screen::Paused;
        let quit = Hud::button_rect(size, &BUTTONS[2]);
        hud.set_cursor(quit.x + 1.0, quit.y + 1.0);
        assert_eq!(hud.click(size), Some(MenuAction::Quit));
    }

    #[test]
    fn chat_typing_is_limited_and_filtered() {
        let mut hud = hud();
        hud.type_text("ignored");
        hud.screen = Screen::Chat(String::new());
        hud.type_text("hi\u{7}\n");
        hud.backspace();
        assert_eq!(hud.screen, Screen::Chat("h".into()));
        hud.type_text(&"x".repeat(500));
        let Screen::Chat(text) = &hud.screen else {
            panic!()
        };
        assert_eq!(text.chars().count(), MAX_CHAT_CHARS);
        assert!(hud.font.width(hud.fit_tail(text, 50.0)) <= 50.0);
    }

    #[test]
    fn chat_history_is_capped() {
        let mut hud = hud();
        let now = Instant::now();
        for i in 0..250 {
            hud.push_chat(
                vec![Span {
                    text: i.to_string(),
                    color: rgb(WHITE),
                }],
                now,
            );
        }
        hud.push_chat(Vec::new(), now);
        assert_eq!(hud.chat.len(), CHAT_KEEP);
        assert_eq!(hud.chat.back().unwrap().spans[0].text, "249");
    }

    #[test]
    fn degrees_wrap_like_the_debug_screen() {
        assert_eq!(wrap_degrees(190.0), -170.0);
        assert_eq!(wrap_degrees(-190.0), 170.0);
        assert_eq!(wrap_degrees(45.0), 45.0);
    }

    #[test]
    fn draws_every_screen_without_panicking() {
        let mut ui = Ui::new();
        let mut hud = hud();
        let info = HudInfo {
            fps: 144,
            position: Some((1.0, 64.0, -2.0)),
            health: Some(13.5),
            food: Some(17),
            experience: Some((0.4, 12)),
            survival: true,
            server: Some("127.0.0.1:25570".into()),
            ..HudInfo::default()
        };
        let mut inventory = Inventory::default();
        inventory.select(3);
        inventory.set_slot(HOTBAR_START, Some(mako_world::ItemStack::new(1, 64, 0)));
        inventory.set_slot(
            HOTBAR_START + 1,
            Some(mako_world::ItemStack::new(276, 1, 700)),
        );
        let now = Instant::now();
        hud.push_chat(
            vec![Span {
                text: "hello".into(),
                color: rgb(WHITE),
            }],
            now,
        );
        for debug in [false, true] {
            hud.debug = debug;
            for screen in [
                Screen::Playing,
                Screen::Paused,
                Screen::Chat("/help".into()),
            ] {
                hud.screen = screen;
                ui.begin(1280, 720, gui_scale(1280, 720));
                hud.draw(&mut ui, &info, &inventory, now);
            }
        }
    }
}
