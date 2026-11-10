use std::collections::VecDeque;
use std::time::{Duration, Instant};

use mako_render::{Color, Ui, Weight, rgb, rgba};

use crate::chat::Span;

const BG: u32 = 0x07090d;
const PANEL: u32 = 0x0f1217;
const PANEL_2: u32 = 0x151a21;
const BORDER: u32 = 0x1e2530;
const TEXT: u32 = 0xeef4fa;
const MUTED: u32 = 0x8a97a8;
const ACCENT: u32 = 0x0772fe;
const ACCENT_HOVER: u32 = 0x2b88ff;
const DANGER: u32 = 0xe5484d;
const FOOD: u32 = 0xe8a33d;

const CHAT_KEEP: usize = 100;
const CHAT_VISIBLE: usize = 10;
const CHAT_OPEN_VISIBLE: usize = 20;
const CHAT_FADE: Duration = Duration::from_secs(10);
const CHAT_WIDTH: f32 = 420.0;
const CHAT_SIZE: f32 = 14.0;
pub const MAX_CHAT_CHARS: usize = 100;

const BUTTON_W: f32 = 260.0;
const BUTTON_H: f32 = 40.0;
const BUTTON_GAP: f32 = 10.0;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Screen {
    Playing,
    Paused,
    Chat(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuAction {
    Resume,
    Quit,
}

const BUTTONS: [(&str, MenuAction); 2] = [
    ("Back to game", MenuAction::Resume),
    ("Quit game", MenuAction::Quit),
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
    pub server: Option<String>,
    pub flying: bool,
}

struct ChatLine {
    spans: Vec<Span>,
    at: Instant,
}

pub struct Hud {
    pub screen: Screen,
    chat: VecDeque<ChatLine>,
    cursor: (f32, f32),
}

struct Rect {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
}

impl Rect {
    fn contains(&self, (px, py): (f32, f32)) -> bool {
        px >= self.x && px <= self.x + self.w && py >= self.y && py <= self.y + self.h
    }
}

fn faded(color: Color, alpha: f32) -> Color {
    [color[0], color[1], color[2], color[3] * alpha]
}

impl Hud {
    pub fn new() -> Self {
        Self {
            screen: Screen::Playing,
            chat: VecDeque::new(),
            cursor: (-1.0, -1.0),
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

    fn buttons(size: (f32, f32)) -> impl Iterator<Item = (Rect, &'static str, MenuAction)> {
        let total = BUTTONS.len() as f32 * (BUTTON_H + BUTTON_GAP) - BUTTON_GAP;
        let x = (size.0 - BUTTON_W) / 2.0;
        let top = size.1 / 2.0 - total / 2.0 + 24.0;
        BUTTONS.iter().enumerate().map(move |(i, (label, action))| {
            (
                Rect {
                    x,
                    y: top + i as f32 * (BUTTON_H + BUTTON_GAP),
                    w: BUTTON_W,
                    h: BUTTON_H,
                },
                *label,
                *action,
            )
        })
    }

    pub fn click(&self, size: (f32, f32)) -> Option<MenuAction> {
        if self.screen != Screen::Paused {
            return None;
        }
        Self::buttons(size)
            .find(|(rect, _, _)| rect.contains(self.cursor))
            .map(|(_, _, action)| action)
    }

    pub fn draw(&self, ui: &mut Ui, info: &HudInfo, now: Instant) {
        let size = ui.size();
        if self.screen != Screen::Paused {
            Self::crosshair(ui, size);
        }
        Self::debug(ui, info);
        Self::vitals(ui, size, info);
        self.draw_chat(ui, size, now);
        if self.screen == Screen::Paused {
            self.pause_menu(ui, size);
        }
    }

    fn crosshair(ui: &mut Ui, (w, h): (f32, f32)) {
        let (cx, cy) = ((w / 2.0).round(), (h / 2.0).round());
        let color = rgba(0xffffff, 0.85);
        ui.rect(cx - 8.0, cy - 1.0, 16.0, 2.0, color, 0.0);
        ui.rect(cx - 1.0, cy - 8.0, 2.0, 16.0, color, 0.0);
    }

    fn debug(ui: &mut Ui, info: &HudInfo) {
        let mut lines = vec![format!("{} FPS", info.fps)];
        if let Some((x, y, z)) = info.position {
            lines.push(format!("XYZ {x:.3} / {y:.3} / {z:.3}"));
            lines.push(format!("Yaw {:.1}  Pitch {:.1}", info.yaw, info.pitch));
        }
        lines.push(format!(
            "Chunks {}  Entities {}",
            info.chunks, info.entities
        ));
        if let Some(server) = &info.server {
            lines.push(server.clone());
        }
        if info.flying {
            lines.push("Flying".to_string());
        }
        let size = 13.0;
        let line = ui.line_height(size);
        let mut width: f32 = ui.text_width("mako client", 15.0, Weight::SemiBold);
        for l in &lines {
            width = width.max(ui.text_width(l, size, Weight::Regular));
        }
        let height = 10.0 + ui.line_height(15.0) + lines.len() as f32 * line + 8.0;
        ui.rect(8.0, 8.0, width + 24.0, height, rgba(PANEL, 0.78), 8.0);
        let mut x = 20.0;
        x += ui.text(x, 14.0, "mako", 15.0, Weight::SemiBold, rgb(TEXT));
        ui.text(x + 4.0, 14.0, "client", 15.0, Weight::SemiBold, rgb(ACCENT));
        let mut y = 14.0 + ui.line_height(15.0);
        for l in &lines {
            ui.text(20.0, y, l, size, Weight::Regular, rgb(MUTED));
            y += line;
        }
    }

    fn vitals(ui: &mut Ui, (w, h): (f32, f32), info: &HudInfo) {
        let bar_w = 180.0;
        let bar_h = 8.0;
        let gap = 12.0;
        let x = (w - (bar_w * 2.0 + gap)) / 2.0;
        let y = h - 28.0;
        let mut bar = |x: f32, value: f32, color: u32| {
            ui.rect(
                x - 2.0,
                y - 2.0,
                bar_w + 4.0,
                bar_h + 4.0,
                rgba(BG, 0.7),
                6.0,
            );
            let fill = (value / 20.0).clamp(0.0, 1.0) * bar_w;
            ui.rect(x, y, fill, bar_h, rgb(color), 4.0);
        };
        if let Some(health) = info.health {
            bar(x, health, DANGER);
        }
        if let Some(food) = info.food {
            bar(x + bar_w + gap, food as f32, FOOD);
        }
    }

    fn draw_chat(&self, ui: &mut Ui, (_, h): (f32, f32), now: Instant) {
        let open = matches!(self.screen, Screen::Chat(_));
        let line = ui.line_height(CHAT_SIZE);
        let bottom = h - 56.0;
        let x = 12.0;
        let limit = if open {
            CHAT_OPEN_VISIBLE
        } else {
            CHAT_VISIBLE
        };
        let shown: Vec<(&ChatLine, f32)> = self
            .chat
            .iter()
            .rev()
            .take(limit)
            .filter_map(|l| {
                if open {
                    return Some((l, 1.0));
                }
                let age = now.saturating_duration_since(l.at);
                if age >= CHAT_FADE {
                    return None;
                }
                let left = (CHAT_FADE - age).as_secs_f32();
                Some((l, left.min(1.0)))
            })
            .collect();
        if !shown.is_empty() {
            let height = shown.len() as f32 * line + 8.0;
            let alpha = shown.iter().map(|(_, a)| *a).fold(0.0, f32::max);
            ui.rect(
                x - 4.0,
                bottom - height,
                CHAT_WIDTH,
                height,
                rgba(BG, 0.55 * alpha),
                6.0,
            );
        }
        let mut y = bottom - 4.0 - line;
        for (entry, alpha) in shown {
            let mut pen = x + 4.0;
            for span in &entry.spans {
                pen += ui.text(
                    pen,
                    y,
                    &span.text,
                    CHAT_SIZE,
                    Weight::Regular,
                    faded(span.color, alpha),
                );
                if pen > x + CHAT_WIDTH - 8.0 {
                    break;
                }
            }
            y -= line;
        }
        if let Screen::Chat(text) = &self.screen {
            let input_y = bottom + 6.0;
            ui.rect(
                x - 4.0,
                input_y,
                CHAT_WIDTH,
                line + 8.0,
                rgba(PANEL_2, 0.95),
                6.0,
            );
            ui.rect(
                x - 4.0,
                input_y + line + 7.0,
                CHAT_WIDTH,
                1.0,
                rgb(ACCENT),
                0.0,
            );
            let width = ui.text(
                x + 4.0,
                input_y + 4.0,
                text,
                CHAT_SIZE,
                Weight::Regular,
                rgb(TEXT),
            );
            let blink = (now.elapsed().as_millis() / 500).is_multiple_of(2);
            if blink || text.is_empty() {
                ui.rect(
                    x + 5.0 + width,
                    input_y + 7.0,
                    1.5,
                    line - 6.0,
                    rgb(TEXT),
                    0.0,
                );
            }
            if text.is_empty() {
                ui.text(
                    x + 10.0,
                    input_y + 4.0,
                    "Type a message or /command",
                    CHAT_SIZE,
                    Weight::Regular,
                    rgb(MUTED),
                );
            }
        }
    }

    fn pause_menu(&self, ui: &mut Ui, size: (f32, f32)) {
        ui.rect(0.0, 0.0, size.0, size.1, rgba(BG, 0.62), 0.0);
        let panel_w = BUTTON_W + 48.0;
        let panel_h = 96.0 + BUTTONS.len() as f32 * (BUTTON_H + BUTTON_GAP) + 14.0;
        let px = (size.0 - panel_w) / 2.0;
        let py = size.1 / 2.0 - panel_h / 2.0 - 4.0;
        ui.rect(
            px - 1.0,
            py - 1.0,
            panel_w + 2.0,
            panel_h + 2.0,
            rgb(BORDER),
            9.0,
        );
        ui.rect(px, py, panel_w, panel_h, rgb(PANEL), 8.0);
        let title = "Game paused";
        let tw = ui.text_width(title, 20.0, Weight::SemiBold);
        ui.text(
            (size.0 - tw) / 2.0,
            py + 20.0,
            title,
            20.0,
            Weight::SemiBold,
            rgb(TEXT),
        );
        let hint = "Esc to go back";
        let hw = ui.text_width(hint, 12.0, Weight::Regular);
        ui.text(
            (size.0 - hw) / 2.0,
            py + 50.0,
            hint,
            12.0,
            Weight::Regular,
            rgb(MUTED),
        );
        for (rect, label, action) in Self::buttons(size) {
            let hover = rect.contains(self.cursor);
            let (fill, text) = match action {
                MenuAction::Resume => (if hover { ACCENT_HOVER } else { ACCENT }, TEXT),
                MenuAction::Quit => (if hover { BORDER } else { PANEL_2 }, DANGER),
            };
            ui.rect(rect.x, rect.y, rect.w, rect.h, rgb(fill), 6.0);
            let lw = ui.text_width(label, 15.0, Weight::SemiBold);
            let ly = rect.y + (rect.h - ui.line_height(15.0)) / 2.0;
            ui.text(
                rect.x + (rect.w - lw) / 2.0,
                ly,
                label,
                15.0,
                Weight::SemiBold,
                rgb(text),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buttons_are_clickable_only_when_paused() {
        let mut hud = Hud::new();
        let size = (1280.0, 720.0);
        let (rect, _, action) = Hud::buttons(size).next().unwrap();
        hud.set_cursor(rect.x + 5.0, rect.y + 5.0);
        assert_eq!(hud.click(size), None);
        hud.screen = Screen::Paused;
        assert_eq!(hud.click(size), Some(action));
        hud.set_cursor(0.0, 0.0);
        assert_eq!(hud.click(size), None);
        let quit = Hud::buttons(size).last().unwrap().0;
        hud.set_cursor(quit.x + 1.0, quit.y + 1.0);
        assert_eq!(hud.click(size), Some(MenuAction::Quit));
    }

    #[test]
    fn chat_typing_is_limited_and_filtered() {
        let mut hud = Hud::new();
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
    }

    #[test]
    fn chat_history_is_capped() {
        let mut hud = Hud::new();
        let now = Instant::now();
        for i in 0..250 {
            hud.push_chat(
                vec![Span {
                    text: i.to_string(),
                    color: rgb(TEXT),
                }],
                now,
            );
        }
        hud.push_chat(Vec::new(), now);
        assert_eq!(hud.chat.len(), CHAT_KEEP);
        assert_eq!(hud.chat.back().unwrap().spans[0].text, "249");
    }

    #[test]
    fn draws_every_screen_without_panicking() {
        let mut ui = Ui::new();
        let mut hud = Hud::new();
        let info = HudInfo {
            fps: 144,
            position: Some((1.0, 64.0, -2.0)),
            health: Some(13.5),
            food: Some(20),
            server: Some("127.0.0.1:25570".into()),
            ..HudInfo::default()
        };
        let now = Instant::now();
        hud.push_chat(
            vec![Span {
                text: "hello".into(),
                color: rgb(TEXT),
            }],
            now,
        );
        for screen in [
            Screen::Playing,
            Screen::Paused,
            Screen::Chat("/help".into()),
        ] {
            hud.screen = screen;
            ui.begin(1280, 720, 1.0);
            hud.draw(&mut ui, &info, now);
        }
    }
}
