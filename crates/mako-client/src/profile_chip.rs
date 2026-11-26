use mako_render::{Ui, rgb, rgba};
use mako_world::SkinModel;

use crate::font::BitmapFont;
use crate::heads;
use crate::widgets::Rect;

pub const HEIGHT: f32 = 20.0;
const HEAD: f32 = 16.0;
const MARGIN: f32 = 4.0;
const GAP: f32 = 5.0;
const PAD: f32 = 3.0;
const GLYPH_GUESS: f32 = 6.0;
const NAME: u32 = 0xffffff;
const NAME_HOVER: u32 = 0xffffa0;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Profile {
    pub name: String,
    pub face: Option<u16>,
    pub model: SkinModel,
}

impl Default for Profile {
    fn default() -> Self {
        Self {
            name: String::new(),
            face: None,
            model: SkinModel::Classic,
        }
    }
}

impl Profile {
    pub fn set(&mut self, name: &str, face: Option<u16>, model: SkinModel) {
        if self.name != name {
            self.name = name.to_string();
        }
        self.face = face;
        self.model = model;
    }
}

pub fn rect(width: f32, y: f32, name: &str) -> Rect {
    let w = PAD * 2.0 + HEAD + GAP + name.chars().count() as f32 * GLYPH_GUESS;
    Rect::new((width - MARGIN - w).max(0.0), y, w, HEIGHT)
}

pub fn draw(ui: &mut Ui, font: &BitmapFont, rect: Rect, profile: &Profile, cursor: (f32, f32)) {
    let hover = rect.contains(cursor);
    let text_w = font.width(&profile.name);
    let right = rect.x + rect.w;
    let text_x = (right - PAD - text_w).floor();
    let head_x = text_x - GAP - HEAD;
    let head_y = rect.y + (HEIGHT - HEAD) / 2.0;
    ui.rect(
        head_x - 1.0,
        head_y - 1.0,
        HEAD + 2.0,
        HEAD + 2.0,
        rgba(0, if hover { 0.85 } else { 0.55 }),
        0.0,
    );
    heads::draw_sized(ui, head_x, head_y, HEAD, profile.model, profile.face);
    let color = if hover { NAME_HOVER } else { NAME };
    let text_y = rect.y + (HEIGHT - 8.0) / 2.0;
    font.draw(ui, text_x, text_y, &profile.name, rgb(color));
    if hover {
        ui.rect(
            text_x,
            text_y + 9.0,
            text_w,
            1.0,
            rgba(NAME_HOVER, 0.9),
            0.0,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_chip_sits_in_the_top_right_corner() {
        let chip = rect(427.0, 4.0, "Mako");
        assert_eq!(chip.y, 4.0);
        assert_eq!(chip.x + chip.w, 423.0);
        assert!(chip.contains((chip.x + 1.0, 5.0)));
        assert!(!chip.contains((chip.x - 1.0, 5.0)));
    }

    #[test]
    fn a_narrow_screen_keeps_the_chip_on_screen() {
        assert_eq!(rect(20.0, 4.0, "Mako_Dev_Long_Name").x, 0.0);
    }
}
