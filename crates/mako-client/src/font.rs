use mako_assets::{GUI_ATLAS_HEIGHT, GUI_ATLAS_SIZE, GUI_FONT};
use mako_render::{Color, Ui, Weight};

const CELL: u32 = 8;
const SPACE_WIDTH: u8 = 3;
const DEGREE_GLYPH: u8 = 248;
const HEART_GLYPH: u8 = 3;
pub const LINE: f32 = 9.0;

#[derive(Debug, Clone)]
pub struct BitmapFont {
    widths: [u8; 256],
    loaded: bool,
}

fn shadow(color: Color) -> Color {
    [color[0] * 0.25, color[1] * 0.25, color[2] * 0.25, color[3]]
}

impl BitmapFont {
    pub fn from_atlas(rgba: &[u8]) -> Self {
        let mut widths = [4; 256];
        widths[b' ' as usize] = SPACE_WIDTH;
        if rgba.len() != (GUI_ATLAS_SIZE * GUI_ATLAS_HEIGHT * 4) as usize {
            return Self {
                widths,
                loaded: false,
            };
        }
        for (code, width) in widths.iter_mut().enumerate() {
            let (cx, cy) = (code as u32 % 16, code as u32 / 16);
            let mut right = 0;
            for x in 0..CELL {
                let column_used = (0..CELL).any(|y| {
                    let px = GUI_FONT.x + cx * CELL + x;
                    let py = GUI_FONT.y + cy * CELL + y;
                    rgba[((py * GUI_ATLAS_SIZE + px) * 4 + 3) as usize] > 0
                });
                if column_used {
                    right = x + 1;
                }
            }
            *width = right as u8;
        }
        widths[b' ' as usize] = SPACE_WIDTH;
        Self {
            widths,
            loaded: true,
        }
    }

    pub fn has_atlas(&self) -> bool {
        self.loaded
    }

    fn code(c: char) -> u8 {
        match c {
            ' '..='~' => c as u8,
            '°' => DEGREE_GLYPH,
            '♥' => HEART_GLYPH,
            _ => b'?',
        }
    }

    fn advance(&self, code: u8) -> f32 {
        f32::from(self.widths[code as usize]) + 1.0
    }

    pub fn width(&self, text: &str) -> f32 {
        text.chars().map(|c| self.advance(Self::code(c))).sum()
    }

    pub fn glyph_positions<'a>(
        &'a self,
        text: &'a str,
    ) -> impl Iterator<Item = (u8, f32)> + Clone + 'a {
        text.chars().scan(0.0f32, move |pen, c| {
            let code = Self::code(c);
            let x = *pen;
            *pen += self.advance(code);
            Some((code, x))
        })
    }

    pub fn char_advance(&self, c: char) -> f32 {
        self.advance(Self::code(c))
    }

    fn glyphs(&self, ui: &mut Ui, x: f32, y: f32, text: &str, color: Color, scale: f32) -> f32 {
        if !self.loaded {
            let size = 7.5 * scale;
            return ui.text(x, y, text, size, Weight::Regular, color);
        }
        let mut pen = x;
        for c in text.chars() {
            let code = Self::code(c);
            if code != b' ' {
                let src = [
                    (GUI_FONT.x + u32::from(code % 16) * CELL) as f32,
                    (GUI_FONT.y + u32::from(code / 16) * CELL) as f32,
                    CELL as f32,
                    CELL as f32,
                ];
                ui.sprite(pen, y, CELL as f32 * scale, CELL as f32 * scale, src, color);
            }
            pen += self.advance(code) * scale;
        }
        pen - x
    }

    pub fn draw(&self, ui: &mut Ui, x: f32, y: f32, text: &str, color: Color) -> f32 {
        self.draw_scaled(ui, (x, y), text, color, 1.0, true)
    }

    pub fn rendered_width(&self, ui: &mut Ui, text: &str) -> f32 {
        if self.loaded {
            self.width(text)
        } else {
            ui.text_width(text, 7.5, Weight::Regular)
        }
    }

    pub fn draw_scaled(
        &self,
        ui: &mut Ui,
        (x, y): (f32, f32),
        text: &str,
        color: Color,
        scale: f32,
        with_shadow: bool,
    ) -> f32 {
        if with_shadow {
            self.glyphs(ui, x + scale, y + scale, text, shadow(color), scale);
        }
        self.glyphs(ui, x, y, text, color, scale)
    }

    pub fn draw_flat(&self, ui: &mut Ui, x: f32, y: f32, text: &str, color: Color) -> f32 {
        self.glyphs(ui, x, y, text, color, 1.0)
    }

    pub fn draw_centered(&self, ui: &mut Ui, cx: f32, y: f32, text: &str, color: Color) {
        let w = self.rendered_width(ui, text);
        self.draw(ui, (cx - w / 2.0).round(), y, text, color);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn atlas_with_glyph(code: u8, columns: u32) -> Vec<u8> {
        let mut rgba = vec![0u8; (GUI_ATLAS_SIZE * GUI_ATLAS_HEIGHT * 4) as usize];
        let (cx, cy) = (u32::from(code % 16), u32::from(code / 16));
        for x in 0..columns {
            let px = GUI_FONT.x + cx * CELL + x;
            let py = GUI_FONT.y + cy * CELL + 3;
            rgba[((py * GUI_ATLAS_SIZE + px) * 4 + 3) as usize] = 255;
        }
        rgba
    }

    #[test]
    fn widths_come_from_glyph_pixels() {
        let font = BitmapFont::from_atlas(&atlas_with_glyph(b'i', 1));
        assert_eq!(font.width("i"), 2.0);
        assert_eq!(font.width(" "), 4.0);
        assert_eq!(font.width("ii i"), 2.0 + 2.0 + 4.0 + 2.0);
        assert_eq!(font.width("é"), font.width("?"));
    }

    #[test]
    fn glyph_positions_follow_advances() {
        let font = BitmapFont::from_atlas(&atlas_with_glyph(b'i', 1));
        let placed: Vec<_> = font.glyph_positions("i é").collect();
        assert_eq!(placed, vec![(b'i', 0.0), (b' ', 2.0), (b'?', 6.0)]);
    }

    #[test]
    fn bad_atlas_falls_back_to_narrow_cells() {
        let font = BitmapFont::from_atlas(&[]);
        assert_eq!(font.width("ab"), 10.0);
    }

    #[test]
    fn degree_sign_uses_the_font_sheet_glyph() {
        let font = BitmapFont::from_atlas(&atlas_with_glyph(DEGREE_GLYPH, 3));
        assert_eq!(font.char_advance('°'), 4.0);
        assert_eq!(font.glyph_positions("°").next(), Some((DEGREE_GLYPH, 0.0)));
    }
}
