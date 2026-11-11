use std::collections::VecDeque;
use std::sync::Arc;
use std::time::{Duration, Instant};

use mako_render::{Ui, rgba};

use crate::chat::{Click, Span, Styled};
use crate::font::{BitmapFont, LINE};
use crate::text::{draw_spans, spans_width, with_alpha, wrap_spans, wrap_styled};

pub const CHAT_KEEP: usize = 100;
pub const CHAT_VISIBLE: usize = 10;
pub const CHAT_OPEN_VISIBLE: usize = 20;
pub const CHAT_WIDTH: f32 = 320.0;
const CHAT_SHOW: Duration = Duration::from_secs(10);
const BOTTOM_MARGIN: f32 = 28.0;
const TEXT_LEFT: f32 = 2.0;
const WHEEL_LINES: i32 = 7;
const HOVER_MIN_WIDTH: f32 = 200.0;
const TOOLTIP_BACKGROUND: u32 = 0x100010;
const TOOLTIP_BORDER_TOP: u32 = 0x5000ff;
const TOOLTIP_BORDER_BOTTOM: u32 = 0x28007f;

struct ChatLine {
    pieces: Vec<Styled>,
    at: Instant,
}

#[derive(Default)]
pub struct ChatView {
    lines: VecDeque<ChatLine>,
    scroll: usize,
}

fn bottom_of(height: f32) -> f32 {
    height - BOTTOM_MARGIN
}

impl ChatView {
    #[cfg(test)]
    pub fn len(&self) -> usize {
        self.lines.len()
    }

    #[cfg(test)]
    pub fn scroll_position(&self) -> usize {
        self.scroll
    }

    pub fn push(&mut self, font: &BitmapFont, pieces: &[Styled], now: Instant) {
        if pieces.is_empty() {
            return;
        }
        let wrapped = wrap_styled(font, pieces, CHAT_WIDTH, font.char_advance(' '));
        let added = wrapped.len();
        for pieces in wrapped {
            self.lines.push_back(ChatLine { pieces, at: now });
        }
        if self.scroll > 0 {
            self.scroll += added;
        }
        while self.lines.len() > CHAT_KEEP {
            self.lines.pop_front();
        }
        self.clamp_scroll();
    }

    fn clamp_scroll(&mut self) {
        let most = self.lines.len().saturating_sub(CHAT_OPEN_VISIBLE);
        self.scroll = self.scroll.min(most);
    }

    pub fn scroll_by(&mut self, delta: i32) {
        let target = self.scroll as i64 + i64::from(delta);
        self.scroll = target.max(0) as usize;
        self.clamp_scroll();
    }

    pub fn wheel(&mut self, notches: i32, shift: bool) {
        let step = notches.clamp(-1, 1);
        self.scroll_by(if shift { step } else { step * WHEEL_LINES });
    }

    pub fn page(&mut self, up: bool) {
        let step = (CHAT_OPEN_VISIBLE - 1) as i32;
        self.scroll_by(if up { step } else { -step });
    }

    pub fn reset_scroll(&mut self) {
        self.scroll = 0;
    }

    fn fade(line: &ChatLine, open: bool, now: Instant) -> Option<f32> {
        if open {
            return Some(1.0);
        }
        let age = now.saturating_duration_since(line.at);
        if age >= CHAT_SHOW {
            return None;
        }
        let t = (CHAT_SHOW - age).as_secs_f32().clamp(0.0, 1.0);
        Some(t * t)
    }

    pub fn draw(&self, ui: &mut Ui, font: &BitmapFont, open: bool, now: Instant) {
        let (_, h) = ui.size();
        let limit = if open {
            CHAT_OPEN_VISIBLE
        } else {
            CHAT_VISIBLE
        };
        let scroll = if open { self.scroll } else { 0 };
        let bottom = bottom_of(h);
        let rows = self.lines.iter().rev().skip(scroll).take(limit);
        for (i, line) in rows.enumerate() {
            let Some(alpha) = Self::fade(line, open, now) else {
                continue;
            };
            let y = bottom - (i + 1) as f32 * LINE;
            ui.rect(2.0, y, CHAT_WIDTH + 4.0, LINE, rgba(0, 0.5 * alpha), 0.0);
            let mut pen = TEXT_LEFT;
            for piece in &line.pieces {
                pen += font.draw(
                    ui,
                    pen,
                    y + 1.0,
                    &piece.span.text,
                    with_alpha(piece.span.color, alpha),
                );
            }
        }
    }

    pub fn piece_at(&self, font: &BitmapFont, (x, y): (f32, f32), height: f32) -> Option<&Styled> {
        let bottom = bottom_of(height);
        if y >= bottom || x < TEXT_LEFT {
            return None;
        }
        let row = (((bottom - y) / LINE).ceil() - 1.0).max(0.0) as usize;
        if row >= CHAT_OPEN_VISIBLE {
            return None;
        }
        let line = self.lines.iter().rev().nth(self.scroll + row)?;
        let mut pen = TEXT_LEFT;
        for piece in &line.pieces {
            pen += font.width(&piece.span.text);
            if x < pen {
                return Some(piece);
            }
        }
        None
    }

    pub fn click_at(
        &self,
        font: &BitmapFont,
        cursor: (f32, f32),
        height: f32,
    ) -> Option<Arc<Click>> {
        self.piece_at(font, cursor, height)
            .and_then(|piece| piece.click.clone())
    }

    pub fn draw_hover(&self, ui: &mut Ui, font: &BitmapFont, cursor: (f32, f32), open: bool) {
        if !open {
            return;
        }
        let (_, h) = ui.size();
        let Some(piece) = self.piece_at(font, cursor, h) else {
            return;
        };
        let Some(hover) = &piece.hover else {
            return;
        };
        draw_tooltip(ui, font, hover, cursor);
    }
}

pub fn draw_tooltip(ui: &mut Ui, font: &BitmapFont, text: &[Span], cursor: (f32, f32)) {
    let (screen_w, screen_h) = ui.size();
    let lines = wrap_spans(font, text, (screen_w / 2.0).max(HOVER_MIN_WIDTH));
    let width = lines
        .iter()
        .map(|l| spans_width(font, l))
        .fold(0.0, f32::max);
    let height = lines.len() as f32 * LINE - 1.0;
    let mut x = cursor.0 + 12.0;
    let mut y = cursor.1 - 12.0;
    if x + width > screen_w {
        x -= 28.0 + width;
    }
    if y + height + 6.0 > screen_h {
        y = screen_h - height - 6.0;
    }
    x = x.max(4.0);
    y = y.max(4.0);
    ui.rect(
        x - 3.0,
        y - 4.0,
        width + 6.0,
        height + 8.0,
        rgba(TOOLTIP_BACKGROUND, 240.0 / 255.0),
        0.0,
    );
    ui.rect(
        x - 3.0,
        y - 4.0,
        width + 6.0,
        1.0,
        rgba(TOOLTIP_BORDER_TOP, 80.0 / 255.0),
        0.0,
    );
    ui.rect(
        x - 3.0,
        y + height + 3.0,
        width + 6.0,
        1.0,
        rgba(TOOLTIP_BORDER_BOTTOM, 80.0 / 255.0),
        0.0,
    );
    let rows = (height + 6.0) as i32;
    for row in 0..rows {
        let t = row as f32 / rows.max(1) as f32;
        let mix = |a: u32, b: u32, shift: u32| {
            let (a, b) = (((a >> shift) & 0xff) as f32, ((b >> shift) & 0xff) as f32);
            (a + (b - a) * t) as u32
        };
        let color = (mix(TOOLTIP_BORDER_TOP, TOOLTIP_BORDER_BOTTOM, 16) << 16)
            | (mix(TOOLTIP_BORDER_TOP, TOOLTIP_BORDER_BOTTOM, 8) << 8)
            | mix(TOOLTIP_BORDER_TOP, TOOLTIP_BORDER_BOTTOM, 0);
        let ry = y - 3.0 + row as f32;
        ui.rect(x - 3.0, ry, 1.0, 1.0, rgba(color, 80.0 / 255.0), 0.0);
        ui.rect(
            x + width + 2.0,
            ry,
            1.0,
            1.0,
            rgba(color, 80.0 / 255.0),
            0.0,
        );
    }
    for (i, line) in lines.iter().enumerate() {
        draw_spans(font, ui, (x, y + i as f32 * LINE), line, 1.0, true);
    }
}

#[cfg(test)]
mod tests {
    use mako_render::rgb;

    use super::*;
    use crate::chat;

    fn font() -> BitmapFont {
        BitmapFont::from_atlas(&[])
    }

    fn message(text: &str) -> Vec<Styled> {
        chat::parse_styled(
            &format!("{{\"text\":\"{text}\"}}"),
            &chat::Translations::default(),
        )
    }

    fn filled(count: usize) -> ChatView {
        let mut view = ChatView::default();
        let now = Instant::now();
        for i in 0..count {
            view.push(&font(), &message(&format!("m{i}")), now);
        }
        view
    }

    #[test]
    fn long_messages_wrap_to_the_chat_width() {
        let mut view = ChatView::default();
        view.push(&font(), &message(&"word ".repeat(40)), Instant::now());
        assert!(view.len() > 1);
        assert!(view.lines.iter().all(|l| {
            l.pieces
                .iter()
                .map(|p| font().width(&p.span.text))
                .sum::<f32>()
                <= CHAT_WIDTH
        }));
    }

    #[test]
    fn history_keeps_one_hundred_display_lines() {
        let view = filled(250);
        assert_eq!(view.len(), CHAT_KEEP);
        assert_eq!(
            view.lines.back().map(|l| l.pieces[0].span.text.as_str()),
            Some("m249")
        );
    }

    #[test]
    fn scrolling_is_clamped_and_follows_new_lines() {
        let mut view = filled(50);
        view.wheel(1, false);
        assert_eq!(view.scroll_position(), 7);
        view.wheel(1, true);
        assert_eq!(view.scroll_position(), 8);
        view.wheel(-5, false);
        assert_eq!(view.scroll_position(), 1);
        view.page(true);
        assert_eq!(view.scroll_position(), 20);
        view.scroll_by(10_000);
        assert_eq!(view.scroll_position(), 50 - CHAT_OPEN_VISIBLE);
        view.scroll_by(i32::MIN);
        assert_eq!(view.scroll_position(), 0);
        view.scroll_by(3);
        view.push(&font(), &message("new"), Instant::now());
        assert_eq!(view.scroll_position(), 4);
        view.reset_scroll();
        view.push(&font(), &message("newer"), Instant::now());
        assert_eq!(view.scroll_position(), 0);
        let mut short = filled(5);
        short.scroll_by(3);
        assert_eq!(short.scroll_position(), 0);
    }

    #[test]
    fn clicks_find_the_piece_under_the_cursor() {
        let mut view = ChatView::default();
        let pieces = chat::parse_styled(
            r#"[{"text":"ab"},{"text":"cd","clickEvent":{"action":"run_command","value":"/go"},"hoverEvent":{"action":"show_text","value":"tip"}}]"#,
            &chat::Translations::default(),
        );
        view.push(&font(), &pieces, Instant::now());
        let height = 240.0;
        let row_y = bottom_of(height) - 4.0;
        let f = font();
        let two = f.width("ab");
        assert!(
            view.piece_at(&f, (TEXT_LEFT + 1.0, row_y), height)
                .unwrap()
                .click
                .is_none()
        );
        let hit = view.click_at(&f, (TEXT_LEFT + two + 1.0, row_y), height);
        assert_eq!(hit.as_deref(), Some(&Click::RunCommand("/go".into())));
        assert!(
            view.click_at(&f, (TEXT_LEFT + 200.0, row_y), height)
                .is_none()
        );
        assert!(
            view.click_at(&f, (TEXT_LEFT + two + 1.0, row_y - 20.0), height)
                .is_none()
        );
        assert!(view.click_at(&f, (1.0, row_y), height).is_none());
        assert!(
            view.click_at(&f, (10.0, bottom_of(height) + 1.0), height)
                .is_none()
        );
        assert!(
            view.piece_at(&f, (TEXT_LEFT + two + 1.0, row_y), height)
                .unwrap()
                .hover
                .is_some()
        );
    }

    #[test]
    fn closed_chat_hides_old_lines_and_open_chat_shows_them() {
        let mut view = ChatView::default();
        let old = Instant::now();
        view.push(&font(), &message("old"), old);
        let later = old + Duration::from_secs(30);
        assert!(ChatView::fade(&view.lines[0], false, later).is_none());
        assert_eq!(ChatView::fade(&view.lines[0], true, later), Some(1.0));
        let mut ui = Ui::new();
        ui.begin(854, 480, 2.0);
        view.draw(&mut ui, &font(), false, later);
        view.draw(&mut ui, &font(), true, later);
        view.draw_hover(&mut ui, &font(), (10.0, 10.0), true);
    }

    #[test]
    fn tooltip_stays_on_screen() {
        let mut ui = Ui::new();
        ui.begin(400, 300, 1.0);
        let text = chat::legacy("§aLine one\nSecond line", rgb(0xffffff));
        draw_tooltip(&mut ui, &font(), &text, (390.0, 295.0));
        draw_tooltip(&mut ui, &font(), &text, (-50.0, -50.0));
    }
}
