use mako_local::LanMode;
use mako_render::{Ui, rgb};

use crate::font::BitmapFont;
use crate::widgets::{self, BUTTON_H, Rect};

#[derive(Default)]
pub struct LanScreen {
    mode: usize,
    cheats: bool,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Mode,
    Cheats,
    Start,
    Cancel,
}

impl LanScreen {
    pub fn settings(&self) -> (LanMode, bool) {
        (LanMode::ALL[self.mode], self.cheats)
    }

    pub fn toggle(&mut self, action: Action) {
        match action {
            Action::Mode => self.mode = (self.mode + 1) % LanMode::ALL.len(),
            Action::Cheats => self.cheats = !self.cheats,
            Action::Start | Action::Cancel => {}
        }
    }

    pub fn click(&self, size: (f32, f32), cursor: (f32, f32)) -> Option<Action> {
        buttons(size)
            .into_iter()
            .find_map(|(rect, action)| rect.contains(cursor).then_some(action))
    }

    pub fn draw(&self, ui: &mut Ui, font: &BitmapFont, cursor: (f32, f32)) {
        let size = ui.size();
        let cx = (size.0 / 2.0).floor();
        widgets::dim(ui);
        font.draw_centered(ui, cx, 50.0, "LAN World", rgb(0xffffff));
        font.draw_centered(ui, cx, 82.0, "Settings for Other Players", rgb(0xffffff));
        let (mode, cheats) = self.settings();
        for (rect, action) in buttons(size) {
            let label = match action {
                Action::Mode => format!("Game Mode: {}", mode.name()),
                Action::Cheats => format!("Allow Cheats: {}", if cheats { "ON" } else { "OFF" }),
                Action::Start => "Start LAN World".into(),
                Action::Cancel => "Cancel".into(),
            };
            widgets::button(ui, font, rect, &label, true, cursor);
        }
        if let Some(error) = &self.error {
            font.draw_centered(ui, cx, size.1 - 57.0, error, rgb(0xff5555));
        }
    }
}

fn buttons((w, h): (f32, f32)) -> [(Rect, Action); 4] {
    let cx = (w / 2.0).floor();
    [
        (Rect::new(cx - 155.0, 100.0, 150.0, BUTTON_H), Action::Mode),
        (Rect::new(cx + 5.0, 100.0, 150.0, BUTTON_H), Action::Cheats),
        (
            Rect::new(cx - 155.0, h - 28.0, 150.0, BUTTON_H),
            Action::Start,
        ),
        (
            Rect::new(cx + 5.0, h - 28.0, 150.0, BUTTON_H),
            Action::Cancel,
        ),
    ]
}
