use std::sync::Arc;

use mako_assets::{GUI_ATLAS_HEIGHT, GUI_ATLAS_SIZE, GUI_FONT};
use mako_render::{Color, Ui, Weight};

use crate::unicode_font::UnicodeFont;

const CELL: u32 = 8;
const SPACE_WIDTH: u8 = 3;
const PAGE_CELL: f32 = 16.0;
const PAGE_INSET: f32 = 0.02;
const PAGE_HEIGHT: f32 = 7.99;
const NO_SHEET_GLYPH: u8 = 255;
pub const LINE: f32 = 9.0;

const SHEET_LEAD: [char; 25] = [
    'À', 'Á', 'Â', 'È', 'Ê', 'Ë', 'Í', 'Ó', 'Ô', 'Õ', 'Ú', 'ß', 'ã', 'õ', 'ğ', 'İ', 'ı', 'Œ', 'œ',
    'Ş', 'ş', 'Ŵ', 'ŵ', 'ž', 'ȇ',
];

const SHEET_HIGH: [char; 128] = [
    'Ç', 'ü', 'é', 'â', 'ä', 'à', 'å', 'ç', 'ê', 'ë', 'è', 'ï', 'î', 'ì', 'Ä', 'Å', 'É', 'æ', 'Æ',
    'ô', 'ö', 'ò', 'û', 'ù', 'ÿ', 'Ö', 'Ü', 'ø', '£', 'Ø', '×', 'ƒ', 'á', 'í', 'ó', 'ú', 'ñ', 'Ñ',
    'ª', 'º', '¿', '®', '¬', '½', '¼', '¡', '«', '»', '░', '▒', '▓', '│', '┤', '╡', '╢', '╖', '╕',
    '╣', '║', '╗', '╝', '╜', '╛', '┐', '└', '┴', '┬', '├', '─', '┼', '╞', '╟', '╚', '╔', '╩', '╦',
    '╠', '═', '╬', '╧', '╨', '╤', '╥', '╙', '╘', '╒', '╓', '╫', '╪', '┘', '┌', '█', '▄', '▌', '▐',
    '▀', 'α', 'β', 'Γ', 'π', 'Σ', 'σ', 'μ', 'τ', 'Φ', 'Θ', 'Ω', 'δ', '∞', '∅', '∈', '∩', '≡', '±',
    '≥', '≤', '⌠', '⌡', '÷', '≈', '°', '∙', '·', '√', 'ⁿ', '²', '■', '\0',
];

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Glyph {
    Space,
    Sheet(u8),
    Page(u16),
    Empty,
}

pub fn sheet_code(c: char) -> Option<u8> {
    match c {
        ' '..='~' => Some(c as u8),
        '\0' => None,
        _ => {
            if let Some(i) = SHEET_LEAD.iter().position(|&l| l == c) {
                return Some(i as u8);
            }
            SHEET_HIGH
                .iter()
                .position(|&h| h == c)
                .map(|i| (128 + i) as u8)
        }
    }
}

#[derive(Debug, Clone)]
pub struct BitmapFont {
    widths: [u8; 256],
    loaded: bool,
    unicode: Option<Arc<UnicodeFont>>,
}

fn shear(italic: bool, scale: f32) -> f32 {
    if italic { scale } else { 0.0 }
}

fn draw_cell(
    ui: &mut Ui,
    (x, y): (f32, f32),
    (w, h): (f32, f32),
    src: [f32; 4],
    color: Color,
    shear: f32,
) {
    if shear == 0.0 {
        ui.sprite(x, y, w, h, src, color);
        return;
    }
    let pos = [[shear, 0.0], [w + shear, 0.0], [w - shear, h], [-shear, h]];
    let uv = [
        [src[0], src[1]],
        [src[0] + src[2], src[1]],
        [src[0] + src[2], src[1] + src[3]],
        [src[0], src[1] + src[3]],
    ];
    ui.quad(x, y, &pos, &uv, color);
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
                unicode: None,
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
            unicode: None,
        }
    }

    pub fn with_unicode(mut self, unicode: Option<UnicodeFont>) -> Self {
        self.unicode = unicode.map(Arc::new);
        self
    }

    pub fn set_unicode_forced(&self, forced: bool) {
        if let Some(unicode) = &self.unicode {
            unicode.set_forced(forced);
        }
    }

    pub fn has_atlas(&self) -> bool {
        self.loaded
    }

    pub fn glyph(&self, c: char) -> Glyph {
        if c == ' ' {
            return Glyph::Space;
        }
        let forced = self.unicode.as_ref().is_some_and(|u| u.forced());
        if !forced && let Some(code) = sheet_code(c) {
            return Glyph::Sheet(code);
        }
        let (Some(unicode), Ok(point)) = (&self.unicode, u16::try_from(u32::from(c))) else {
            return Glyph::Sheet(b'?');
        };
        if unicode.sizes().is_blank(point) {
            Glyph::Empty
        } else {
            Glyph::Page(point)
        }
    }

    fn advance(&self, glyph: Glyph) -> f32 {
        match glyph {
            Glyph::Space => f32::from(SPACE_WIDTH) + 1.0,
            Glyph::Sheet(code) => f32::from(self.widths[usize::from(code)]) + 1.0,
            Glyph::Page(point) => self
                .unicode
                .as_ref()
                .map_or(0.0, |u| u.sizes().advance(point)),
            Glyph::Empty => 0.0,
        }
    }

    pub fn width(&self, text: &str) -> f32 {
        text.chars().map(|c| self.char_advance(c)).sum()
    }

    pub fn glyph_positions<'a>(
        &'a self,
        text: &'a str,
    ) -> impl Iterator<Item = (u8, f32)> + Clone + 'a {
        text.chars().scan(0.0f32, move |pen, c| {
            let glyph = self.glyph(c);
            let x = *pen;
            *pen += self.advance(glyph);
            let code = match glyph {
                Glyph::Space => b' ',
                Glyph::Sheet(code) => code,
                Glyph::Page(_) | Glyph::Empty => NO_SHEET_GLYPH,
            };
            Some((code, x))
        })
    }

    pub fn char_advance(&self, c: char) -> f32 {
        self.advance(self.glyph(c))
    }

    fn draw_page_glyph(
        &self,
        ui: &mut Ui,
        (x, y): (f32, f32),
        point: u16,
        color: Color,
        scale: f32,
        italic: bool,
    ) {
        let Some(unicode) = &self.unicode else {
            return;
        };
        let key = (u64::from(unicode.id()) << 32) | u64::from(point);
        let Some(origin) = ui.glyph_cell(key, || unicode.cell(point)) else {
            return;
        };
        let sizes = unicode.sizes();
        let ink = sizes.ink_width(point) as f32 - PAGE_INSET;
        let src = [
            origin[0] + sizes.start(point) as f32,
            origin[1],
            ink,
            PAGE_CELL - 0.02,
        ];
        draw_cell(
            ui,
            (x, y),
            (ink / 2.0 * scale, PAGE_HEIGHT * scale),
            src,
            color,
            shear(italic, scale),
        );
    }

    fn glyphs(
        &self,
        ui: &mut Ui,
        (x, y): (f32, f32),
        text: &str,
        color: Color,
        scale: f32,
        italic: bool,
    ) -> f32 {
        if !self.loaded {
            let size = 7.5 * scale;
            return ui.text(x, y, text, size, Weight::Regular, color);
        }
        let mut pen = x;
        for c in text.chars() {
            let glyph = self.glyph(c);
            match glyph {
                Glyph::Sheet(code) => {
                    let src = [
                        (GUI_FONT.x + u32::from(code % 16) * CELL) as f32,
                        (GUI_FONT.y + u32::from(code / 16) * CELL) as f32,
                        CELL as f32,
                        CELL as f32,
                    ];
                    let size = (CELL as f32 * scale, CELL as f32 * scale);
                    draw_cell(ui, (pen, y), size, src, color, shear(italic, scale));
                }
                Glyph::Page(point) => {
                    self.draw_page_glyph(ui, (pen, y), point, color, scale, italic)
                }
                Glyph::Space | Glyph::Empty => {}
            }
            pen += self.advance(glyph) * scale;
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
        origin: (f32, f32),
        text: &str,
        color: Color,
        scale: f32,
        with_shadow: bool,
    ) -> f32 {
        self.draw_styled(ui, origin, text, color, scale, with_shadow, false)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn draw_styled(
        &self,
        ui: &mut Ui,
        (x, y): (f32, f32),
        text: &str,
        color: Color,
        scale: f32,
        with_shadow: bool,
        italic: bool,
    ) -> f32 {
        if with_shadow {
            self.glyphs(
                ui,
                (x + scale, y + scale),
                text,
                shadow(color),
                scale,
                italic,
            );
        }
        self.glyphs(ui, (x, y), text, color, scale, italic)
    }

    pub fn draw_flat(&self, ui: &mut Ui, x: f32, y: f32, text: &str, color: Color) -> f32 {
        self.glyphs(ui, (x, y), text, color, 1.0, false)
    }

    pub fn draw_centered(&self, ui: &mut Ui, cx: f32, y: f32, text: &str, color: Color) {
        let w = self.rendered_width(ui, text);
        self.draw(ui, (cx - w / 2.0).round(), y, text, color);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mako_assets::{GLYPH_COUNT, GlyphSizes, Image};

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

    fn unicode_font(entries: &[(u16, u8)]) -> UnicodeFont {
        let mut bytes = vec![0u8; GLYPH_COUNT];
        for &(point, value) in entries {
            bytes[usize::from(point)] = value;
        }
        UnicodeFont::new(GlyphSizes::parse(&bytes).unwrap(), |_| {
            Some(Image {
                width: 256,
                height: 256,
                rgba: vec![255; 256 * 256 * 4],
            })
        })
    }

    #[test]
    fn widths_come_from_glyph_pixels() {
        let font = BitmapFont::from_atlas(&atlas_with_glyph(b'i', 1));
        assert_eq!(font.width("i"), 2.0);
        assert_eq!(font.width(" "), 4.0);
        assert_eq!(font.width("ii i"), 2.0 + 2.0 + 4.0 + 2.0);
        assert_eq!(font.width("中"), font.width("?"));
    }

    #[test]
    fn glyph_positions_follow_advances() {
        let font = BitmapFont::from_atlas(&atlas_with_glyph(b'i', 1));
        let placed: Vec<_> = font.glyph_positions("i 中").collect();
        assert_eq!(placed, vec![(b'i', 0.0), (b' ', 2.0), (b'?', 6.0)]);
    }

    #[test]
    fn bad_atlas_falls_back_to_narrow_cells() {
        let font = BitmapFont::from_atlas(&[]);
        assert_eq!(font.width("ab"), 10.0);
    }

    #[test]
    fn degree_sign_uses_the_font_sheet_glyph() {
        let font = BitmapFont::from_atlas(&atlas_with_glyph(248, 3));
        assert_eq!(font.char_advance('°'), 4.0);
        assert_eq!(font.glyph_positions("°").next(), Some((248, 0.0)));
    }

    #[test]
    fn latin_letters_use_their_sheet_cells() {
        assert_eq!(sheet_code('A'), Some(b'A'));
        assert_eq!(sheet_code('é'), Some(130));
        assert_eq!(sheet_code('ß'), Some(11));
        assert_eq!(sheet_code('À'), Some(0));
        assert_eq!(sheet_code('°'), Some(248));
        assert_eq!(sheet_code('Ж'), None);
        assert_eq!(sheet_code('♥'), None);
        assert_eq!(sheet_code('\0'), None);
    }

    #[test]
    fn sheet_cells_are_unique() {
        let mut seen = std::collections::HashSet::new();
        for c in SHEET_LEAD.iter().chain(&SHEET_HIGH).filter(|c| **c != '\0') {
            assert!(seen.insert(*c), "{c}");
        }
    }

    #[test]
    fn unicode_glyphs_use_the_glyph_size_table() {
        let font = BitmapFont::from_atlas(&atlas_with_glyph(b'i', 1))
            .with_unicode(Some(unicode_font(&[(0x0416, 0x0f), (0x4e2d, 0x1e)])));
        assert_eq!(font.glyph('Ж'), Glyph::Page(0x0416));
        assert_eq!(font.char_advance('Ж'), 9.0);
        assert_eq!(font.char_advance('中'), 8.5);
        assert_eq!(font.char_advance('i'), 2.0);
        assert_eq!(font.width("iЖ中"), 2.0 + 9.0 + 8.5);
    }

    #[test]
    fn blank_unicode_entries_take_no_room() {
        let font = BitmapFont::from_atlas(&atlas_with_glyph(b'i', 1))
            .with_unicode(Some(unicode_font(&[])));
        assert_eq!(font.glyph('Ж'), Glyph::Empty);
        assert_eq!(font.width("iЖi"), 4.0);
    }

    #[test]
    fn mixed_strings_add_sheet_and_page_advances() {
        let font = BitmapFont::from_atlas(&atlas_with_glyph(b'i', 1))
            .with_unicode(Some(unicode_font(&[(0x03a9, 0x07), (0x2665, 0x07)])));
        assert_eq!(
            font.width("i Ω ♥ é"),
            2.0 + 4.0 + 5.0 + 4.0 + 5.0 + 4.0 + 1.0
        );
    }

    #[test]
    fn forcing_unicode_moves_ascii_to_the_pages() {
        let font = BitmapFont::from_atlas(&atlas_with_glyph(b'i', 1))
            .with_unicode(Some(unicode_font(&[(0x0069, 0x03), (0x0020, 0x0f)])));
        assert_eq!(font.glyph('i'), Glyph::Sheet(b'i'));
        font.set_unicode_forced(true);
        assert_eq!(font.glyph('i'), Glyph::Page(0x0069));
        assert_eq!(font.char_advance('i'), 3.0);
        assert_eq!(font.glyph(' '), Glyph::Space);
        assert_eq!(font.char_advance(' '), 4.0);
        font.set_unicode_forced(false);
        assert_eq!(font.glyph('i'), Glyph::Sheet(b'i'));
    }

    #[test]
    fn clones_share_the_forced_flag() {
        let font = BitmapFont::from_atlas(&atlas_with_glyph(b'i', 1))
            .with_unicode(Some(unicode_font(&[(0x0069, 0x03)])));
        let copy = font.clone();
        font.set_unicode_forced(true);
        assert_eq!(copy.glyph('i'), Glyph::Page(0x0069));
    }

    #[test]
    fn without_pages_unknown_characters_stay_question_marks() {
        let font = BitmapFont::from_atlas(&atlas_with_glyph(b'i', 1));
        font.set_unicode_forced(true);
        assert_eq!(font.glyph('Ж'), Glyph::Sheet(b'?'));
        assert_eq!(font.glyph('😀'), Glyph::Sheet(b'?'));
    }

    #[test]
    fn characters_outside_the_basic_plane_are_question_marks() {
        let font = BitmapFont::from_atlas(&atlas_with_glyph(b'i', 1))
            .with_unicode(Some(unicode_font(&[(0x0041, 0x0f)])));
        assert_eq!(font.glyph('😀'), Glyph::Sheet(b'?'));
    }

    #[test]
    fn italic_shears_one_pixel_per_scale_step() {
        assert_eq!(shear(false, 2.0), 0.0);
        assert_eq!(shear(true, 1.0), 1.0);
        assert_eq!(shear(true, 3.0), 3.0);
    }
}
