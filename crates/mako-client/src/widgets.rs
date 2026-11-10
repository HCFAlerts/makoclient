use mako_assets::{GUI_BACKGROUND, GUI_WIDGETS};
use mako_render::{Ui, rgb, rgba};

use crate::font::BitmapFont;

const TEXT: u32 = 0xe0e0e0;
const DISABLED: u32 = 0xa0a0a0;
const HOVER: u32 = 0xffffa0;
pub const BUTTON_H: f32 = 20.0;
pub const FIELD_H: f32 = 20.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self {
            x: x.floor(),
            y: y.floor(),
            w,
            h,
        }
    }

    pub fn contains(&self, (px, py): (f32, f32)) -> bool {
        px >= self.x && px < self.x + self.w && py >= self.y && py < self.y + self.h
    }
}

fn widget(u: f32, v: f32, w: f32, h: f32) -> [f32; 4] {
    [GUI_WIDGETS.x as f32 + u, GUI_WIDGETS.y as f32 + v, w, h]
}

pub fn button(
    ui: &mut Ui,
    font: &BitmapFont,
    rect: Rect,
    label: &str,
    enabled: bool,
    cursor: (f32, f32),
) {
    let hover = enabled && rect.contains(cursor);
    let v = match (enabled, hover) {
        (false, _) => 46.0,
        (true, false) => 66.0,
        (true, true) => 86.0,
    };
    let half = (rect.w / 2.0).floor();
    let rest = rect.w - half;
    ui.sprite(
        rect.x,
        rect.y,
        half,
        rect.h,
        widget(0.0, v, half, 20.0),
        rgb(0xffffff),
    );
    ui.sprite(
        rect.x + half,
        rect.y,
        rest,
        rect.h,
        widget(200.0 - rest, v, rest, 20.0),
        rgb(0xffffff),
    );
    let color = match (enabled, hover) {
        (false, _) => DISABLED,
        (true, true) => HOVER,
        (true, false) => TEXT,
    };
    font.draw_centered(
        ui,
        rect.x + rect.w / 2.0,
        rect.y + (rect.h - 8.0) / 2.0,
        label,
        rgb(color),
    );
}

pub fn background(ui: &mut Ui) {
    let (w, h) = ui.size();
    let tile = 32.0;
    let src = [
        GUI_BACKGROUND.x as f32,
        GUI_BACKGROUND.y as f32,
        GUI_BACKGROUND.size as f32,
        GUI_BACKGROUND.size as f32,
    ];
    let mut y = 0.0;
    while y < h {
        let mut x = 0.0;
        while x < w {
            ui.sprite(x, y, tile, tile, src, rgb(0x404040));
            x += tile;
        }
        y += tile;
    }
}

pub fn dim(ui: &mut Ui) {
    let (w, h) = ui.size();
    ui.rect(0.0, 0.0, w, h / 2.0, rgba(0x101010, 0.75), 0.0);
    ui.rect(0.0, h / 2.0, w, h / 2.0, rgba(0x101010, 0.82), 0.0);
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Field {
    pub text: String,
    pub max: usize,
}

impl Field {
    pub fn new(text: &str, max: usize) -> Self {
        let mut field = Self {
            text: String::new(),
            max,
        };
        field.type_text(text);
        field
    }

    pub fn type_text(&mut self, text: &str) {
        for c in text.chars().filter(|c| !c.is_control()) {
            if self.text.chars().count() < self.max {
                self.text.push(c);
            }
        }
    }

    pub fn backspace(&mut self) {
        self.text.pop();
    }

    pub fn draw(&self, ui: &mut Ui, font: &BitmapFont, rect: Rect, focused: bool, blink: bool) {
        ui.rect(
            rect.x - 1.0,
            rect.y - 1.0,
            rect.w + 2.0,
            rect.h + 2.0,
            rgb(if focused { 0xffffff } else { 0xa0a0a0 }),
            0.0,
        );
        ui.rect(rect.x, rect.y, rect.w, rect.h, rgb(0), 0.0);
        let mut start = 0;
        while font.width(&self.text[start..]) > rect.w - 10.0 {
            match self.text[start..].chars().next() {
                Some(c) => start += c.len_utf8(),
                None => break,
            }
        }
        let shown = &self.text[start..];
        let ty = rect.y + (rect.h - 8.0) / 2.0;
        let tw = font.draw(ui, rect.x + 4.0, ty, shown, rgb(TEXT));
        if focused && blink {
            font.draw(ui, rect.x + 4.0 + tw, ty, "_", rgb(TEXT));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rect_hit_test_is_half_open() {
        let r = Rect::new(10.4, 10.6, 20.0, 20.0);
        assert_eq!((r.x, r.y), (10.0, 10.0));
        assert!(r.contains((10.0, 10.0)));
        assert!(!r.contains((30.0, 15.0)));
    }

    #[test]
    fn fields_limit_and_filter_input() {
        let mut f = Field::new("abc\n", 5);
        assert_eq!(f.text, "abc");
        f.type_text("defgh");
        assert_eq!(f.text, "abcde");
        f.backspace();
        assert_eq!(f.text, "abcd");
    }

    #[test]
    fn widgets_draw_without_panicking() {
        let mut ui = Ui::new();
        ui.begin(854, 480, 2.0);
        let font = BitmapFont::from_atlas(&[]);
        background(&mut ui);
        dim(&mut ui);
        button(
            &mut ui,
            &font,
            Rect::new(10.0, 10.0, 98.0, BUTTON_H),
            "Done",
            true,
            (20.0, 15.0),
        );
        Field::new("127.0.0.1", 64).draw(
            &mut ui,
            &font,
            Rect::new(10.0, 40.0, 200.0, FIELD_H),
            true,
            true,
        );
    }
}
