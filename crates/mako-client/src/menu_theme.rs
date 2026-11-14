use mako_mods::MenuTheme;
use mako_render::{Color, Ui, rgb};

use crate::widgets::Rect;

#[derive(Clone, Copy)]
pub struct Palette {
    pub panel: Color,
    pub border: Color,
    pub card: Color,
    pub card_hover: Color,
    pub well: Color,
    pub control: Color,
    pub control_hover: Color,
    pub selected: Color,
    pub accent: Color,
    pub accent_soft: Color,
    pub divider: Color,
    pub muted: Color,
    pub on_accent: Color,
    pub accent_text: Color,
}

fn blend(a: Color, b: Color, amount: f32) -> Color {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * amount)
}

impl Palette {
    pub fn new(theme: MenuTheme) -> Self {
        let (surface, tint, accent, opacity) = match theme {
            MenuTheme::Graphite => (0x181818, 0x878787, 0x0772fe, 1.0),
            MenuTheme::Sakura => (0x2c1424, 0xae497b, 0xffb6d4, 0.76),
            MenuTheme::Ocean => (0x101e2f, 0x387dba, 0x9bd4ff, 0.94),
            MenuTheme::Matcha => (0x17251b, 0x578b58, 0xb9e5ae, 0.94),
            MenuTheme::Lavender => (0x251b35, 0x805cb6, 0xdbc5ff, 0.9),
            MenuTheme::Ember => (0x2d1b15, 0xa15c39, 0xffc39b, 0.94),
        };
        let surface = rgb(surface);
        let tint = rgb(tint);
        let accent = rgb(accent);
        let luminance = 0.2126 * accent[0] + 0.7152 * accent[1] + 0.0722 * accent[2];
        let translucent = |amount, alpha| {
            let [r, g, b, _] = blend(surface, tint, amount);
            [r, g, b, alpha]
        };
        Self {
            panel: [surface[0], surface[1], surface[2], opacity],
            border: translucent(0.5, 0.9),
            card: translucent(0.10, 0.84),
            card_hover: translucent(0.21, 0.95),
            well: blend(surface, rgb(0), 0.35),
            control: translucent(0.22, 0.9),
            control_hover: translucent(0.36, 1.0),
            selected: blend(surface, tint, 0.54),
            accent,
            accent_soft: [accent[0], accent[1], accent[2], 0.14],
            divider: translucent(0.5, 0.32),
            muted: blend(rgb(0xbcbcbc), accent, 0.22),
            accent_text: if luminance > 0.5 {
                accent
            } else {
                blend(accent, rgb(0xffffff), 0.32)
            },
            on_accent: if luminance > 0.5 {
                blend(surface, rgb(0), 0.35)
            } else {
                rgb(0xffffff)
            },
        }
    }

    pub fn panel(self, ui: &mut Ui, rect: Rect, radius: f32) {
        ui.rect(rect.x, rect.y, rect.w, rect.h, self.panel, radius);
        ui.stroke(rect.x, rect.y, rect.w, rect.h, self.border, radius, 0.7);
    }

    pub fn button(self, ui: &mut Ui, rect: Rect, hovered: bool, enabled: bool, label: &str) {
        let (fill, text) = match (enabled, hovered) {
            (true, true) => (self.selected, rgb(0xffffff)),
            (true, false) => (self.control, rgb(0xffffff)),
            (false, _) => (self.card, self.muted),
        };
        ui.rect(rect.x, rect.y, rect.w, rect.h, fill, 3.0);
        let size = 7.0;
        let weight = mako_render::Weight::SemiBold;
        let width = ui.text_width(label, size, weight);
        let height = ui.line_height(size);
        ui.text(
            rect.x + (rect.w - width) * 0.5,
            rect.y + (rect.h - height) * 0.5,
            label,
            size,
            weight,
            text,
        );
    }

    pub fn backdrop(self, ui: &mut Ui, in_game: bool) {
        let (w, h) = ui.size();
        let alpha = if in_game { 0.55 } else { 1.0 };
        let [r, g, b, _] = self.panel;
        ui.rect(0.0, 0.0, w, h, [r, g, b, alpha], 0.0);
    }

    pub fn slider(
        self,
        ui: &mut Ui,
        rect: Rect,
        label: &str,
        value: f32,
        enabled: bool,
        hovered: bool,
    ) {
        self.button(ui, rect, hovered, enabled, label);
        let width = (rect.w - 10.0) * value.clamp(0.0, 1.0);
        let y = rect.y + rect.h - 4.0;
        ui.rect(rect.x + 5.0, y, rect.w - 10.0, 1.0, self.well, 0.5);
        ui.rect(rect.x + 5.0, y, width, 1.0, self.accent, 0.5);
    }
}
