// Pause menu for the windowed 1.21.11 client: Esc opens it, with Back to Game,
// Options and Save and Quit. The Options page edits the shared options.txt
// values that matter in game (field of view, mouse sensitivity, mouse
// inversion, fullscreen); the caller saves the file when the page closes.
//
// Layout follows the vanilla pause and options screens: 200 x 20 buttons in a
// centred column, two 150-wide columns on the options page.

use mako_render::{Ui, Weight, rgb, rgba};

use crate::game_options::{GameOptions, Slider};
use crate::widgets::Rect;

const TITLE_SIZE: f32 = 8.0;
const LABEL_SIZE: f32 = 8.0;
const BUTTON_W: f32 = 200.0;
const HALF_W: f32 = 150.0;
const BUTTON_H: f32 = 20.0;
const KNOB_W: f32 = 8.0;

const WHITE: u32 = 0xffffff;
const TEXT: u32 = 0xe0e0e0;
const HOVER: u32 = 0xffffa0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Page {
    #[default]
    Closed,
    Main,
    Options,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Widget {
    Resume,
    Options,
    Quit,
    Fov,
    Sensitivity,
    Invert,
    Fullscreen,
    Done,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PauseAction {
    None,
    Resume,
    Quit,
    /// An option changed; apply it now. `save` is set when the page closed.
    Options {
        save: bool,
    },
}

#[derive(Debug, Default)]
pub struct Pause {
    page: Page,
    dragging: Option<Slider>,
    singleplayer: bool,
}

impl Pause {
    pub fn new(singleplayer: bool) -> Self {
        Self {
            singleplayer,
            ..Self::default()
        }
    }

    pub fn is_open(&self) -> bool {
        self.page != Page::Closed
    }

    pub fn open(&mut self) {
        self.page = Page::Main;
        self.dragging = None;
    }

    pub fn close(&mut self) {
        self.page = Page::Closed;
        self.dragging = None;
    }

    /// Esc on an open menu: the options page goes back, the main page resumes.
    pub fn escape(&mut self) -> PauseAction {
        match self.page {
            Page::Closed => PauseAction::None,
            Page::Main => {
                self.close();
                PauseAction::Resume
            }
            Page::Options => {
                self.page = Page::Main;
                self.dragging = None;
                PauseAction::Options { save: true }
            }
        }
    }

    fn widgets(&self, (w, h): (f32, f32)) -> Vec<(Widget, Rect)> {
        let centre = (w / 2.0).floor();
        match self.page {
            Page::Closed => Vec::new(),
            Page::Main => {
                let top = (h / 4.0).floor() + 8.0;
                let full = |row: f32| {
                    Rect::new(
                        centre - BUTTON_W / 2.0,
                        top + row * 24.0,
                        BUTTON_W,
                        BUTTON_H,
                    )
                };
                vec![
                    (Widget::Resume, full(0.0)),
                    (Widget::Options, full(1.0)),
                    (Widget::Quit, full(2.0)),
                ]
            }
            Page::Options => {
                let top = (h / 6.0).floor() + 12.0;
                let left = |row: f32| Rect::new(centre - 155.0, top + row * 24.0, HALF_W, BUTTON_H);
                let right = |row: f32| Rect::new(centre + 5.0, top + row * 24.0, HALF_W, BUTTON_H);
                vec![
                    (Widget::Fov, left(0.0)),
                    (Widget::Sensitivity, right(0.0)),
                    (Widget::Invert, left(1.0)),
                    (Widget::Fullscreen, right(1.0)),
                    (
                        Widget::Done,
                        Rect::new(
                            centre - BUTTON_W / 2.0,
                            top + 6.0 * 24.0,
                            BUTTON_W,
                            BUTTON_H,
                        ),
                    ),
                ]
            }
        }
    }

    fn slider(widget: Widget) -> Option<Slider> {
        match widget {
            Widget::Fov => Some(Slider::Fov),
            Widget::Sensitivity => Some(Slider::Sensitivity),
            _ => None,
        }
    }

    fn set_slider(slider: Slider, rect: Rect, x: f32, options: &mut GameOptions) -> bool {
        let t = ((x - rect.x - KNOB_W / 2.0) / (rect.w - KNOB_W)).clamp(0.0, 1.0);
        let before = options.get(slider);
        options.set(slider, slider.denormalize(t));
        options.get(slider) != before
    }

    /// Left click at `cursor` (GUI units) on a window of `size` (GUI units).
    pub fn press(
        &mut self,
        cursor: (f32, f32),
        size: (f32, f32),
        options: &mut GameOptions,
    ) -> PauseAction {
        let Some((widget, rect)) = self
            .widgets(size)
            .into_iter()
            .find(|(_, rect)| rect.contains(cursor))
        else {
            return PauseAction::None;
        };
        if let Some(slider) = Self::slider(widget) {
            self.dragging = Some(slider);
            Self::set_slider(slider, rect, cursor.0, options);
            return PauseAction::Options { save: false };
        }
        match widget {
            Widget::Resume => {
                self.close();
                PauseAction::Resume
            }
            Widget::Options => {
                self.page = Page::Options;
                PauseAction::None
            }
            Widget::Quit => PauseAction::Quit,
            Widget::Invert => {
                options.invert_mouse = !options.invert_mouse;
                PauseAction::Options { save: false }
            }
            Widget::Fullscreen => {
                options.fullscreen = !options.fullscreen;
                PauseAction::Options { save: false }
            }
            Widget::Done => {
                self.page = Page::Main;
                PauseAction::Options { save: true }
            }
            Widget::Fov | Widget::Sensitivity => PauseAction::None,
        }
    }

    pub fn drag(
        &mut self,
        cursor: (f32, f32),
        size: (f32, f32),
        options: &mut GameOptions,
    ) -> PauseAction {
        let Some(slider) = self.dragging else {
            return PauseAction::None;
        };
        let Some((_, rect)) = self
            .widgets(size)
            .into_iter()
            .find(|(widget, _)| Self::slider(*widget) == Some(slider))
        else {
            return PauseAction::None;
        };
        if Self::set_slider(slider, rect, cursor.0, options) {
            PauseAction::Options { save: false }
        } else {
            PauseAction::None
        }
    }

    pub fn release(&mut self) {
        self.dragging = None;
    }

    pub fn draw(&self, ui: &mut Ui, cursor: (f32, f32), options: &GameOptions) {
        if !self.is_open() {
            return;
        }
        let (w, h) = ui.size();
        ui.gradient_rect(
            (0.0, 0.0, w, h),
            (rgba(0x101010, 0.75), rgba(0x101010, 0.82)),
            0.0,
        );
        let (title, title_y) = match self.page {
            Page::Options => ("Options", (h / 6.0).floor() - 12.0),
            _ => ("Game Menu", (h / 4.0).floor() - 16.0),
        };
        let title_w = ui.text_width(title, TITLE_SIZE, Weight::SemiBold);
        ui.text(
            (w / 2.0 - title_w / 2.0).floor(),
            title_y,
            title,
            TITLE_SIZE,
            Weight::SemiBold,
            rgb(WHITE),
        );
        for (widget, rect) in self.widgets((w, h)) {
            let hover = rect.contains(cursor)
                || self
                    .dragging
                    .is_some_and(|s| Self::slider(widget) == Some(s));
            let label = match widget {
                Widget::Resume => "Back to Game".to_string(),
                Widget::Options => "Options...".to_string(),
                Widget::Quit if self.singleplayer => "Save and Quit to Title".to_string(),
                Widget::Quit => "Disconnect".to_string(),
                Widget::Fov => options.label(Slider::Fov),
                Widget::Sensitivity => options.label(Slider::Sensitivity),
                Widget::Invert => format!("Invert Mouse: {}", on_off(options.invert_mouse)),
                Widget::Fullscreen => format!("Fullscreen: {}", on_off(options.fullscreen)),
                Widget::Done => "Done".to_string(),
            };
            match Self::slider(widget) {
                Some(slider) => {
                    draw_frame(ui, rect, false);
                    let t = slider.normalize(options.get(slider));
                    let knob = Rect::new(rect.x + t * (rect.w - KNOB_W), rect.y, KNOB_W, rect.h);
                    draw_frame(ui, knob, hover);
                }
                None => draw_frame(ui, rect, hover),
            }
            draw_label(ui, rect, &label, hover);
        }
    }
}

fn on_off(value: bool) -> &'static str {
    if value { "ON" } else { "OFF" }
}

fn draw_frame(ui: &mut Ui, rect: Rect, hover: bool) {
    ui.stroke(
        rect.x - 1.0,
        rect.y - 1.0,
        rect.w + 2.0,
        rect.h + 2.0,
        rgba(0, 0.5),
        0.0,
        1.0,
    );
    let fill = if hover {
        rgba(0x4a4a4a, 0.9)
    } else {
        rgba(0x3a3a3a, 0.8)
    };
    ui.rect(rect.x, rect.y, rect.w, rect.h, fill, 0.0);
}

fn draw_label(ui: &mut Ui, rect: Rect, label: &str, hover: bool) {
    let width = ui.text_width(label, LABEL_SIZE, Weight::Regular);
    let x = rect.x + ((rect.w - width) / 2.0).floor();
    let y = rect.y + ((rect.h - ui.line_height(LABEL_SIZE)) / 2.0).floor();
    let color = if hover { HOVER } else { TEXT };
    ui.text(x, y, label, LABEL_SIZE, Weight::Regular, rgb(color));
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: (f32, f32) = (427.0, 240.0);

    fn centre(pause: &Pause, widget: Widget) -> (f32, f32) {
        let (_, rect) = pause
            .widgets(SIZE)
            .into_iter()
            .find(|(w, _)| *w == widget)
            .unwrap();
        (rect.x + rect.w / 2.0, rect.y + rect.h / 2.0)
    }

    #[test]
    fn escape_opens_nothing_when_closed_and_resumes_from_the_main_page() {
        let mut pause = Pause::default();
        assert_eq!(pause.escape(), PauseAction::None);
        pause.open();
        assert!(pause.is_open());
        assert_eq!(pause.escape(), PauseAction::Resume);
        assert!(!pause.is_open());
    }

    #[test]
    fn buttons_resume_open_options_and_quit() {
        let mut options = GameOptions::default();
        let mut pause = Pause::default();
        pause.open();
        let at = centre(&pause, Widget::Options);
        assert_eq!(pause.press(at, SIZE, &mut options), PauseAction::None);
        let at = centre(&pause, Widget::Done);
        assert_eq!(
            pause.press(at, SIZE, &mut options),
            PauseAction::Options { save: true }
        );
        let at = centre(&pause, Widget::Quit);
        assert_eq!(pause.press(at, SIZE, &mut options), PauseAction::Quit);
        let at = centre(&pause, Widget::Resume);
        assert_eq!(pause.press(at, SIZE, &mut options), PauseAction::Resume);
        assert!(!pause.is_open());
    }

    #[test]
    fn escape_on_the_options_page_goes_back_and_saves() {
        let mut pause = Pause::default();
        pause.open();
        pause.page = Page::Options;
        assert_eq!(pause.escape(), PauseAction::Options { save: true });
        assert!(pause.is_open());
    }

    #[test]
    fn sliders_follow_the_mouse_while_dragging() {
        let mut options = GameOptions::default();
        let mut pause = Pause::default();
        pause.open();
        pause.page = Page::Options;
        let (_, rect) = pause
            .widgets(SIZE)
            .into_iter()
            .find(|(w, _)| *w == Widget::Fov)
            .unwrap();
        let y = rect.y + 5.0;
        pause.press((rect.x + rect.w - 1.0, y), SIZE, &mut options);
        assert_eq!(options.fov, 110.0);
        pause.drag((rect.x, y), SIZE, &mut options);
        assert_eq!(options.fov, 30.0);
        pause.release();
        pause.drag((rect.x + rect.w, y), SIZE, &mut options);
        assert_eq!(options.fov, 30.0, "no drag after release");
    }

    #[test]
    fn toggles_flip_invert_and_fullscreen() {
        let mut options = GameOptions::default();
        let mut pause = Pause::default();
        pause.open();
        pause.page = Page::Options;
        let invert = options.invert_mouse;
        let at = centre(&pause, Widget::Invert);
        pause.press(at, SIZE, &mut options);
        assert_eq!(options.invert_mouse, !invert);
        let full = options.fullscreen;
        let at = centre(&pause, Widget::Fullscreen);
        pause.press(at, SIZE, &mut options);
        assert_eq!(options.fullscreen, !full);
    }
}
