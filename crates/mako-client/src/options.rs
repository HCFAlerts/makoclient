use mako_assets::GUI_WIDGETS;
use mako_audio::{Category, Volumes};
use mako_render::{Ui, rgb};

use crate::font::BitmapFont;
use crate::widgets::{self, BUTTON_H, Rect};

const SLIDER_W: f32 = 150.0;
const WIDE_W: f32 = 310.0;
const KNOB_W: f32 = 4.0;
const ROW: f32 = 24.0;
const WHITE: u32 = 0xffffff;
const HOVER: u32 = 0xffffa0;
const STEP: f32 = 0.01;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OptionsEvent {
    None,
    Changed,
    Closed,
}

#[derive(Debug, Default)]
pub struct SoundOptions {
    open: bool,
    dragging: Option<Category>,
    cursor: (f32, f32),
}

fn widget(u: f32, v: f32, w: f32, h: f32) -> [f32; 4] {
    [GUI_WIDGETS.x as f32 + u, GUI_WIDGETS.y as f32 + v, w, h]
}

pub fn layout(size: (f32, f32)) -> ([(Category, Rect); 9], Rect) {
    let left = size.0 / 2.0 - WIDE_W / 2.0;
    let top = size.1 / 6.0 - 12.0;
    let mut sliders = [(Category::Master, Rect::new(left, top, WIDE_W, BUTTON_H)); 9];
    for (i, category) in Category::ALL.iter().skip(1).enumerate() {
        let x = left + (i % 2) as f32 * (SLIDER_W + 10.0);
        let y = top + ROW * (1 + i / 2) as f32;
        sliders[i + 1] = (*category, Rect::new(x, y, SLIDER_W, BUTTON_H));
    }
    let done = Rect::new(size.0 / 2.0 - 100.0, size.1 / 6.0 + 168.0, 200.0, BUTTON_H);
    (sliders, done)
}

pub fn value_at(rect: Rect, x: f32) -> f32 {
    let raw = ((x - (rect.x + KNOB_W / 2.0)) / (rect.w - KNOB_W)).clamp(0.0, 1.0);
    (raw / STEP).round() * STEP
}

fn label(category: Category, volume: f32) -> String {
    if volume <= 0.0 {
        format!("{}: OFF", category.label())
    } else {
        format!("{}: {}%", category.label(), (volume * 100.0).round() as i32)
    }
}

impl SoundOptions {
    pub fn is_open(&self) -> bool {
        self.open
    }

    pub fn open(&mut self) {
        self.open = true;
        self.dragging = None;
    }

    pub fn set_cursor(&mut self, x: f32, y: f32, size: (f32, f32), volumes: &Volumes) -> bool {
        self.cursor = (x, y);
        let Some(category) = self.dragging else {
            return false;
        };
        let (sliders, _) = layout(size);
        let Some((_, rect)) = sliders.iter().find(|(c, _)| *c == category) else {
            return false;
        };
        Self::set(volumes, category, value_at(*rect, x))
    }

    fn set(volumes: &Volumes, category: Category, value: f32) -> bool {
        let changed = (volumes.get(category) - value).abs() > f32::EPSILON;
        volumes.set(category, value);
        changed
    }

    pub fn press(&mut self, size: (f32, f32), volumes: &Volumes) -> OptionsEvent {
        if !self.open {
            return OptionsEvent::None;
        }
        let (sliders, done) = layout(size);
        if done.contains(self.cursor) {
            self.open = false;
            self.dragging = None;
            return OptionsEvent::Closed;
        }
        if let Some((category, rect)) = sliders.iter().find(|(_, r)| r.contains(self.cursor)) {
            self.dragging = Some(*category);
            Self::set(volumes, *category, value_at(*rect, self.cursor.0));
            return OptionsEvent::Changed;
        }
        OptionsEvent::None
    }

    pub fn release(&mut self) -> OptionsEvent {
        if self.dragging.take().is_some() {
            OptionsEvent::Changed
        } else {
            OptionsEvent::None
        }
    }

    pub fn close(&mut self) -> OptionsEvent {
        self.dragging = None;
        if std::mem::take(&mut self.open) {
            OptionsEvent::Closed
        } else {
            OptionsEvent::None
        }
    }

    pub fn draw(&self, ui: &mut Ui, font: &BitmapFont, volumes: &Volumes, in_game: bool) {
        if !self.open {
            return;
        }
        let size = ui.size();
        if in_game {
            widgets::dim(ui);
        } else {
            widgets::background(ui);
        }
        font.draw_centered(ui, size.0 / 2.0, 15.0, "Music & Sounds", rgb(WHITE));
        let (sliders, done) = layout(size);
        for (category, rect) in sliders {
            let volume = volumes.get(category);
            let hover = self.dragging == Some(category) || rect.contains(self.cursor);
            Self::slider(ui, font, rect, &label(category, volume), volume, hover);
        }
        widgets::button(ui, font, done, "Done", true, self.cursor);
    }

    fn slider(ui: &mut Ui, font: &BitmapFont, rect: Rect, text: &str, value: f32, hover: bool) {
        let half = (rect.w / 2.0).floor();
        let rest = rect.w - half;
        ui.sprite(
            rect.x,
            rect.y,
            half,
            rect.h,
            widget(0.0, 46.0, half, 20.0),
            rgb(WHITE),
        );
        ui.sprite(
            rect.x + half,
            rect.y,
            rest,
            rect.h,
            widget(200.0 - rest, 46.0, rest, 20.0),
            rgb(WHITE),
        );
        let knob = rect.x + value.clamp(0.0, 1.0) * (rect.w - KNOB_W);
        let v = if hover { 86.0 } else { 66.0 };
        ui.sprite(
            knob,
            rect.y,
            KNOB_W,
            rect.h,
            widget(0.0, v, KNOB_W, 20.0),
            rgb(WHITE),
        );
        ui.sprite(
            knob + KNOB_W / 2.0,
            rect.y,
            KNOB_W,
            rect.h,
            widget(196.0, v, KNOB_W, 20.0),
            rgb(WHITE),
        );
        let color = if hover { HOVER } else { WHITE };
        font.draw_centered(
            ui,
            rect.x + rect.w / 2.0,
            rect.y + (rect.h - 8.0) / 2.0,
            text,
            rgb(color),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: (f32, f32) = (427.0, 240.0);

    fn centre(rect: Rect) -> (f32, f32) {
        (rect.x + rect.w / 2.0, rect.y + rect.h / 2.0)
    }

    fn sliders_rect(category: Category) -> Rect {
        layout(SIZE)
            .0
            .iter()
            .find(|(c, _)| *c == category)
            .map(|(_, r)| *r)
            .unwrap_or(Rect::new(0.0, 0.0, 0.0, 0.0))
    }

    #[test]
    fn layout_fits_the_smallest_gui_without_overlap() {
        let (sliders, done) = layout((320.0, 240.0));
        let mut rects: Vec<Rect> = sliders.iter().map(|(_, r)| *r).collect();
        rects.push(done);
        for (i, a) in rects.iter().enumerate() {
            assert!(a.x >= 0.0 && a.x + a.w <= 320.0 && a.y + a.h <= 240.0);
            for b in &rects[i + 1..] {
                let apart =
                    a.x + a.w <= b.x || b.x + b.w <= a.x || a.y + a.h <= b.y || b.y + b.h <= a.y;
                assert!(apart, "{a:?} overlaps {b:?}");
            }
        }
        let categories: Vec<Category> = sliders.iter().map(|(c, _)| *c).collect();
        assert_eq!(categories, Category::ALL);
    }

    #[test]
    fn slider_values_snap_and_clamp() {
        let rect = Rect::new(100.0, 10.0, 150.0, 20.0);
        assert_eq!(value_at(rect, 0.0), 0.0);
        assert_eq!(value_at(rect, 1000.0), 1.0);
        assert!((value_at(rect, rect.x + rect.w / 2.0) - 0.5).abs() < 0.011);
        let v = value_at(rect, 140.0);
        assert!(((v / STEP).round() * STEP - v).abs() < 1e-6);
    }

    #[test]
    fn dragging_a_slider_changes_only_its_category_and_reports_it() {
        let volumes = Volumes::default();
        let mut options = SoundOptions::default();
        options.open();
        let rect = sliders_rect(Category::Music);
        let (x, y) = centre(rect);
        options.set_cursor(x, y, SIZE, &volumes);
        assert_eq!(options.press(SIZE, &volumes), OptionsEvent::Changed);
        assert!((volumes.get(Category::Music) - 0.5).abs() < 0.03);
        assert_eq!(volumes.get(Category::Block), 1.0);
        assert!(options.set_cursor(rect.x + rect.w, y + 50.0, SIZE, &volumes));
        assert_eq!(volumes.get(Category::Music), 1.0);
        assert!(options.set_cursor(rect.x - 30.0, y, SIZE, &volumes));
        assert_eq!(volumes.get(Category::Music), 0.0);
        assert_eq!(options.release(), OptionsEvent::Changed);
        assert!(!options.set_cursor(rect.x + 20.0, y, SIZE, &volumes));
        assert_eq!(options.release(), OptionsEvent::None);
    }

    #[test]
    fn done_and_escape_close_the_screen() {
        let volumes = Volumes::default();
        let mut options = SoundOptions::default();
        assert_eq!(options.press(SIZE, &volumes), OptionsEvent::None);
        options.open();
        let (x, y) = centre(layout(SIZE).1);
        options.set_cursor(x, y, SIZE, &volumes);
        assert_eq!(options.press(SIZE, &volumes), OptionsEvent::Closed);
        assert!(!options.is_open());
        options.open();
        assert_eq!(options.close(), OptionsEvent::Closed);
        assert_eq!(options.close(), OptionsEvent::None);
    }

    #[test]
    fn labels_show_percent_or_off() {
        assert_eq!(label(Category::Master, 1.0), "Master Volume: 100%");
        assert_eq!(label(Category::Music, 0.0), "Music: OFF");
        assert_eq!(label(Category::Block, 0.255), "Blocks: 26%");
    }

    #[test]
    fn drawing_does_not_panic() {
        let mut ui = Ui::new();
        ui.begin(854, 480, 2.0);
        let font = BitmapFont::from_atlas(&[]);
        let mut options = SoundOptions::default();
        options.draw(&mut ui, &font, &Volumes::default(), false);
        options.open();
        options.draw(&mut ui, &font, &Volumes::default(), true);
        options.draw(&mut ui, &font, &Volumes::default(), false);
    }
}
