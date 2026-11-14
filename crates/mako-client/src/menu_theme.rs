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
    pub accent_text: Color,
    pub highlight: Color,
    pub hover_text: Color,
    pub brand: crate::brand::Colors,
}

fn blend(a: Color, b: Color, amount: f32) -> Color {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * amount)
}

impl Palette {
    pub fn new(theme: MenuTheme) -> Self {
        let (surface, tint, accent, opacity, highlight, hover_text) = match theme {
            MenuTheme::Default => (0x181818, 0x878787, 0x0772fe, 0.72, 0xffffff, 0xffffa0),
            MenuTheme::Sakura => (0x2c1424, 0xae497b, 0xffb6d4, 0.62, 0xffb6d4, 0xffe0ee),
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
            card: translucent(0.10, 0.5),
            card_hover: translucent(0.21, 0.7),
            well: {
                let [r, g, b, _] = blend(surface, rgb(0), 0.35);
                [r, g, b, 0.62]
            },
            control: translucent(0.22, 0.7),
            control_hover: translucent(0.36, 0.9),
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
            highlight: rgb(highlight),
            hover_text: rgb(hover_text),
            brand: match theme {
                MenuTheme::Default => crate::brand::Colors::default(),
                MenuTheme::Sakura => crate::brand::Colors {
                    body: rgb(0xfff3f8),
                    shade: rgb(0xf0609f),
                    word: rgb(0xffb6d4),
                },
            },
        }
    }

    pub fn panel(self, ui: &mut Ui, rect: Rect, radius: f32) {
        ui.rect(rect.x, rect.y, rect.w, rect.h, self.panel, radius);
        ui.stroke(rect.x, rect.y, rect.w, rect.h, self.border, radius, 0.7);
    }

    pub fn backdrop(self, ui: &mut Ui) {
        let (w, h) = ui.size();
        let [r, g, b, _] = self.panel;
        ui.rect(0.0, 0.0, w, h, [r, g, b, 1.0], 0.0);
    }
}
