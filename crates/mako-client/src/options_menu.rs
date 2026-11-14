use mako_audio::Volumes;
use mako_mods::MenuTheme;
use mako_render::{Ui, rgb};
use winit::event::MouseButton;
use winit::keyboard::KeyCode;

use crate::font::BitmapFont;
use crate::game_options::{GameOptions, Slider};
use crate::keybinds::{Action, Bind, Category, sorted_actions};
use crate::menu_theme::Palette;
use crate::options::{OptionsEvent, SoundOptions};
use crate::widgets::{self, BUTTON_H, List, Rect};

const WHITE: u32 = 0xffffff;
const TEXT: u32 = 0xe0e0e0;
const HOVER: u32 = 0xffffa0;
const RED: u32 = 0xff5555;
const YELLOW: u32 = 0xffff55;
const VIDEO_ROW: f32 = 25.0;
const KEY_ROW: f32 = 20.0;
const RESERVED_HINT: &str = "RSHIFT is reserved for Mako";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Main,
    Sound,
    Video,
    Controls,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Id {
    Done,
    Sound,
    Video,
    Controls,
    ResourcePacks,
    GuiScale,
    Particles,
    Vsync,
    Fullscreen,
    Graphics,
    Clouds,
    Invert,
    ResetKeys,
    Bind(Action),
    ResetBind(Action),
    Slider(Slider),
    Fixed,
    FixedSlider(u8),
}

#[derive(Debug, Clone)]
struct Widget {
    rect: Rect,
    id: Id,
    label: String,
    enabled: bool,
    in_list: bool,
}

#[derive(Debug, Clone, Copy)]
enum VideoItem {
    Slider(Slider),
    GuiScale,
    Particles,
    Vsync,
    Fullscreen,
    Graphics,
    Clouds,
    Fixed(&'static str),
    FixedSlider(&'static str, u8),
}

const VIDEO: [VideoItem; 16] = [
    VideoItem::Graphics,
    VideoItem::Slider(Slider::RenderDistance),
    VideoItem::Fixed("Smooth Lighting: Maximum"),
    VideoItem::Slider(Slider::MaxFps),
    VideoItem::Fixed("3D Anaglyph: OFF"),
    VideoItem::Fixed("View Bobbing: ON"),
    VideoItem::GuiScale,
    VideoItem::Slider(Slider::Gamma),
    VideoItem::Clouds,
    VideoItem::Particles,
    VideoItem::Fullscreen,
    VideoItem::Vsync,
    VideoItem::FixedSlider("Mipmap Levels: 4", 100),
    VideoItem::Fixed("Alternate Blocks: ON"),
    VideoItem::Fixed("Use VBOs: ON"),
    VideoItem::Fixed("Entity Shadows: ON"),
];

type Cell = (Id, &'static str);

const MAIN_ROWS: [(f32, Cell, Cell); 5] = [
    (
        48.0,
        (Id::Fixed, "Skin Customization..."),
        (Id::Fixed, "Super Secret Settings..."),
    ),
    (
        72.0,
        (Id::Sound, "Music & Sounds..."),
        (Id::Fixed, "Broadcast Settings..."),
    ),
    (
        96.0,
        (Id::Video, "Video Settings..."),
        (Id::Controls, "Controls..."),
    ),
    (
        120.0,
        (Id::Fixed, "Language..."),
        (Id::Fixed, "Chat Settings..."),
    ),
    (
        144.0,
        (Id::ResourcePacks, "Resource Packs..."),
        (Id::Fixed, "Snooper Settings..."),
    ),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Entry {
    Header(Category),
    Key(Action),
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Outcome {
    pub click: bool,
    pub sound: bool,
    pub save: bool,
    pub closed: bool,
    pub resume: bool,
    pub packs: bool,
}

pub struct OptionsMenu {
    page: Option<Page>,
    sound: SoundOptions,
    cursor: (f32, f32),
    dragging: Option<Slider>,
    scroll: f32,
    waiting: Option<Action>,
    reserved_hint: bool,
    in_game: bool,
    difficulty: Option<u8>,
    entries: Vec<Entry>,
    pub theme: MenuTheme,
}

impl Default for OptionsMenu {
    fn default() -> Self {
        Self::new()
    }
}

fn difficulty_name(difficulty: u8) -> &'static str {
    match difficulty & 3 {
        0 => "Peaceful",
        1 => "Easy",
        2 => "Normal",
        _ => "Hard",
    }
}

fn key_entries() -> Vec<Entry> {
    let mut entries = Vec::new();
    let mut last = None;
    for action in sorted_actions() {
        if last != Some(action.category()) {
            last = Some(action.category());
            entries.push(Entry::Header(action.category()));
        }
        entries.push(Entry::Key(action));
    }
    entries
}

impl OptionsMenu {
    pub fn new() -> Self {
        Self {
            page: None,
            sound: SoundOptions::default(),
            cursor: (-1.0, -1.0),
            dragging: None,
            scroll: 0.0,
            waiting: None,
            reserved_hint: false,
            in_game: false,
            difficulty: None,
            entries: key_entries(),
            theme: MenuTheme::default(),
        }
    }

    pub fn is_open(&self) -> bool {
        self.page.is_some()
    }

    pub fn waiting_for_key(&self) -> bool {
        self.page.is_some() && self.waiting.is_some()
    }

    pub fn open(&mut self, in_game: bool, difficulty: Option<u8>) {
        self.in_game = in_game;
        self.difficulty = difficulty;
        self.show(Page::Main);
    }

    pub fn show(&mut self, page: Page) {
        self.page = Some(page);
        self.dragging = None;
        self.scroll = 0.0;
        self.waiting = None;
        self.reserved_hint = false;
        if page == Page::Sound {
            self.sound.open();
        }
    }

    fn close_all(&mut self) -> Outcome {
        self.sound.close();
        self.page = None;
        self.dragging = None;
        self.waiting = None;
        Outcome {
            save: true,
            closed: true,
            resume: true,
            ..Outcome::default()
        }
    }

    fn video_list((w, h): (f32, f32)) -> List {
        List {
            top: 32.0,
            bottom: h - 32.0,
            slot: VIDEO_ROW,
            rows: VIDEO.len().div_ceil(2),
            bar_x: (w / 2.0).floor() + 156.0,
        }
    }

    fn controls_list(&self, (w, h): (f32, f32)) -> List {
        List {
            top: 63.0,
            bottom: h - 32.0,
            slot: KEY_ROW,
            rows: self.entries.len(),
            bar_x: (w / 2.0).floor() + 139.0,
        }
    }

    fn list(&self, size: (f32, f32)) -> Option<List> {
        match self.page {
            Some(Page::Video) => Some(Self::video_list(size)),
            Some(Page::Controls) => Some(self.controls_list(size)),
            _ => None,
        }
    }

    fn widgets(&self, size: (f32, f32), options: &GameOptions) -> Vec<Widget> {
        let (w, h) = size;
        let cx = (w / 2.0).floor();
        let mut out = Vec::new();
        let mut add = |x: f32, y: f32, width: f32, id: Id, label: String, enabled: bool| {
            out.push(Widget {
                rect: Rect::new(x, y, width, BUTTON_H),
                id,
                label,
                enabled,
                in_list: false,
            });
        };
        match self.page {
            Some(Page::Main) => {
                let top = (h / 6.0).floor();
                add(
                    cx - 155.0,
                    top - 12.0,
                    150.0,
                    Id::Slider(Slider::Fov),
                    options.label(Slider::Fov),
                    true,
                );
                if self.in_game
                    && let Some(difficulty) = self.difficulty
                {
                    add(
                        cx + 5.0,
                        top - 12.0,
                        150.0,
                        Id::Fixed,
                        format!("Difficulty: {}", difficulty_name(difficulty)),
                        false,
                    );
                }
                for (row, left, right) in MAIN_ROWS {
                    let y = top + row - 6.0;
                    add(
                        cx - 155.0,
                        y,
                        150.0,
                        left.0,
                        left.1.into(),
                        left.0 != Id::Fixed,
                    );
                    add(
                        cx + 5.0,
                        y,
                        150.0,
                        right.0,
                        right.1.into(),
                        right.0 != Id::Fixed,
                    );
                }
                add(
                    cx - 100.0,
                    top + 168.0,
                    200.0,
                    Id::Done,
                    "Done".into(),
                    true,
                );
            }
            Some(Page::Video) => {
                let list = Self::video_list(size);
                for (i, item) in VIDEO.iter().enumerate() {
                    let x = cx - 155.0 + (i % 2) as f32 * 160.0;
                    let y = list.row_y(i / 2, self.scroll);
                    let (id, label, enabled) = match *item {
                        VideoItem::Slider(kind) => (Id::Slider(kind), options.label(kind), true),
                        VideoItem::GuiScale => (Id::GuiScale, options.gui_scale_label(), true),
                        VideoItem::Particles => (Id::Particles, options.particles_label(), true),
                        VideoItem::Vsync => (Id::Vsync, options.vsync_label(), true),
                        VideoItem::Fullscreen => (Id::Fullscreen, options.fullscreen_label(), true),
                        VideoItem::Graphics => (Id::Graphics, options.graphics_label(), true),
                        VideoItem::Clouds => (Id::Clouds, options.clouds_label(), true),
                        VideoItem::Fixed(text) => (Id::Fixed, text.to_string(), false),
                        VideoItem::FixedSlider(text, percent) => {
                            (Id::FixedSlider(percent), text.to_string(), false)
                        }
                    };
                    add(x, y, 150.0, id, label, enabled);
                }
                for widget in &mut out {
                    widget.in_list = true;
                }
                out.push(Widget {
                    rect: Rect::new(cx - 100.0, h - 27.0, 200.0, BUTTON_H),
                    id: Id::Done,
                    label: "Done".into(),
                    enabled: true,
                    in_list: false,
                });
            }
            Some(Page::Controls) => {
                let list = self.controls_list(size);
                let x = cx - 124.0;
                for (row, entry) in self.entries.iter().enumerate() {
                    let Entry::Key(action) = *entry else {
                        continue;
                    };
                    let y = list.row_y(row, self.scroll);
                    add(
                        x + 105.0,
                        y,
                        75.0,
                        Id::Bind(action),
                        options.keys.get(action).name(),
                        true,
                    );
                    add(
                        x + 190.0,
                        y,
                        50.0,
                        Id::ResetBind(action),
                        "Reset".into(),
                        !options.keys.is_default(action),
                    );
                }
                for widget in &mut out {
                    widget.in_list = true;
                }
                let mut add = |x: f32, y: f32, id: Id, label: String, enabled: bool| {
                    out.push(Widget {
                        rect: Rect::new(x, y, 150.0, BUTTON_H),
                        id,
                        label,
                        enabled,
                        in_list: false,
                    });
                };
                add(cx - 155.0, 18.0, Id::Invert, options.invert_label(), true);
                add(
                    cx + 5.0,
                    18.0,
                    Id::Slider(Slider::Sensitivity),
                    options.label(Slider::Sensitivity),
                    true,
                );
                add(
                    cx - 155.0,
                    42.0,
                    Id::Fixed,
                    "Touchscreen Mode: OFF".into(),
                    false,
                );
                add(cx - 155.0, h - 29.0, Id::Done, "Done".into(), true);
                add(
                    cx + 5.0,
                    h - 29.0,
                    Id::ResetKeys,
                    "Reset Keys".into(),
                    !options.keys.all_default(),
                );
            }
            _ => {}
        }
        out
    }

    fn hit(&self, size: (f32, f32), options: &GameOptions) -> Option<Widget> {
        let list = self.list(size);
        self.widgets(size, options).into_iter().find(|w| {
            w.enabled
                && w.rect.contains(self.cursor)
                && (!w.in_list || list.is_some_and(|l| l.holds(self.cursor.1)))
        })
    }

    fn drag_to(&self, size: (f32, f32), options: &mut GameOptions) {
        let Some(kind) = self.dragging else {
            return;
        };
        let Some(widget) = self
            .widgets(size, options)
            .into_iter()
            .find(|w| w.id == Id::Slider(kind))
        else {
            return;
        };
        let t = widgets::slider_value(widget.rect, self.cursor.0);
        options.set(kind, kind.denormalize(t));
    }

    pub fn set_cursor(
        &mut self,
        x: f32,
        y: f32,
        size: (f32, f32),
        options: &mut GameOptions,
        volumes: &Volumes,
    ) -> Outcome {
        self.cursor = (x, y);
        if self.page == Some(Page::Sound) {
            return Outcome {
                sound: self.sound.set_cursor(x, y, size, volumes),
                ..Outcome::default()
            };
        }
        self.drag_to(size, options);
        Outcome::default()
    }

    pub fn press(
        &mut self,
        button: MouseButton,
        size: (f32, f32),
        options: &mut GameOptions,
        volumes: &Volumes,
    ) -> Outcome {
        match self.page {
            None => return Outcome::default(),
            Some(Page::Sound) => {
                if button != MouseButton::Left {
                    return Outcome::default();
                }
                return match self.sound.press(size, volumes) {
                    OptionsEvent::None => Outcome::default(),
                    OptionsEvent::Changed => Outcome {
                        click: true,
                        sound: true,
                        ..Outcome::default()
                    },
                    OptionsEvent::Closed => {
                        self.show(Page::Main);
                        Outcome {
                            click: true,
                            sound: true,
                            ..Outcome::default()
                        }
                    }
                };
            }
            Some(Page::Controls) if self.waiting.is_some() => {
                let (Some(action), Some(bind)) = (self.waiting, Bind::mouse(button)) else {
                    return Outcome::default();
                };
                let _ = options.keys.set(action, bind);
                self.waiting = None;
                return Outcome {
                    save: true,
                    ..Outcome::default()
                };
            }
            Some(_) => {}
        }
        if button != MouseButton::Left {
            return Outcome::default();
        }
        let Some(widget) = self.hit(size, options) else {
            return Outcome::default();
        };
        let mut outcome = Outcome {
            click: true,
            ..Outcome::default()
        };
        match widget.id {
            Id::Slider(kind) => {
                self.dragging = Some(kind);
                self.drag_to(size, options);
            }
            Id::Done if self.page == Some(Page::Main) => {
                self.page = None;
                outcome.save = true;
                outcome.closed = true;
            }
            Id::Done => {
                self.show(Page::Main);
                outcome.save = true;
            }
            Id::Sound => self.show(Page::Sound),
            Id::Video => self.show(Page::Video),
            Id::Controls => self.show(Page::Controls),
            Id::ResourcePacks => outcome.packs = true,
            Id::GuiScale => options.cycle_gui_scale(),
            Id::Particles => options.cycle_particles(),
            Id::Vsync => options.vsync = !options.vsync,
            Id::Fullscreen => options.fullscreen = !options.fullscreen,
            Id::Graphics => options.fancy_graphics = !options.fancy_graphics,
            Id::Clouds => options.clouds = !options.clouds,
            Id::Invert => options.invert_mouse = !options.invert_mouse,
            Id::ResetKeys => {
                options.keys.reset_all();
                outcome.save = true;
            }
            Id::Bind(action) => {
                self.waiting = Some(action);
                self.reserved_hint = false;
            }
            Id::ResetBind(action) => {
                let _ = options.keys.set(action, action.default_bind());
                outcome.save = true;
            }
            Id::Fixed | Id::FixedSlider(_) => outcome.click = false,
        }
        outcome
    }

    pub fn release(&mut self) -> Outcome {
        self.dragging = None;
        if self.page == Some(Page::Sound) && self.sound.release() == OptionsEvent::Changed {
            return Outcome {
                sound: true,
                ..Outcome::default()
            };
        }
        Outcome::default()
    }

    pub fn wheel(&mut self, notches: i32, size: (f32, f32)) {
        if let Some(list) = self.list(size) {
            self.scroll = list.wheel(self.scroll, notches);
        }
    }

    pub fn key(&mut self, code: KeyCode, options: &mut GameOptions) -> Outcome {
        if self.page.is_none() {
            return Outcome::default();
        }
        if let Some(action) = self.waiting {
            let bind = match code {
                KeyCode::Escape => Bind::None,
                KeyCode::ShiftRight => {
                    self.reserved_hint = true;
                    return Outcome::default();
                }
                other => match Bind::key(other) {
                    Some(bind) => bind,
                    None => return Outcome::default(),
                },
            };
            if options.keys.set(action, bind).is_err() {
                self.reserved_hint = true;
                return Outcome::default();
            }
            self.waiting = None;
            self.reserved_hint = false;
            return Outcome {
                save: true,
                ..Outcome::default()
            };
        }
        if code == KeyCode::Escape {
            return self.close_all();
        }
        Outcome::default()
    }

    pub fn draw(&self, ui: &mut Ui, font: &BitmapFont, options: &GameOptions, volumes: &Volumes) {
        let Some(page) = self.page else {
            return;
        };
        let size = ui.size();
        let cx = (size.0 / 2.0).floor();
        let palette = Palette::new(self.theme);
        if page == Page::Sound {
            self.sound.draw(ui, font, volumes, self.in_game, palette);
            return;
        }
        let items = self.widgets(size, options);
        let list = self.list(size);
        palette.backdrop(ui, self.in_game);
        if let Some(list) = list {
            ui.rect(
                0.0,
                list.top,
                size.0,
                list.bottom - list.top,
                palette.card,
                0.0,
            );
        }
        if let Some(list) = list {
            if page == Page::Controls {
                self.draw_key_labels(ui, font, list, cx);
            }
            for widget in items.iter().filter(|w| w.in_list) {
                if widget.rect.y + widget.rect.h < list.top - 4.0 || widget.rect.y > list.bottom {
                    continue;
                }
                self.draw_widget(ui, font, widget, options, palette);
            }
            list.draw_front(ui, self.scroll, palette);
        }
        let (title, title_y) = match page {
            Page::Main => ("Options", 15.0),
            Page::Video => ("Video Settings", 5.0),
            _ => ("Controls", 8.0),
        };
        font.draw_centered(ui, cx, title_y, title, rgb(WHITE));
        for widget in items.iter().filter(|w| !w.in_list) {
            self.draw_widget(ui, font, widget, options, palette);
        }
        if page == Page::Controls && self.reserved_hint {
            font.draw_centered(ui, cx + 80.0, 48.0, RESERVED_HINT, rgb(RED));
        }
    }

    fn draw_key_labels(&self, ui: &mut Ui, font: &BitmapFont, list: List, cx: f32) {
        let label_w = self
            .entries
            .iter()
            .filter_map(|e| match e {
                Entry::Key(action) => Some(font.width(&action.label())),
                Entry::Header(_) => None,
            })
            .fold(0.0, f32::max);
        let x = cx - 124.0;
        for (row, entry) in self.entries.iter().enumerate() {
            let y = list.row_y(row, self.scroll);
            if y + KEY_ROW < list.top - 4.0 || y > list.bottom {
                continue;
            }
            match entry {
                Entry::Header(category) => {
                    let text = category.label();
                    let w = font.width(text);
                    font.draw_flat(
                        ui,
                        cx - (w / 2.0).floor(),
                        y + KEY_ROW - 4.0 - 9.0 - 1.0,
                        text,
                        rgb(WHITE),
                    );
                }
                Entry::Key(action) => {
                    font.draw_flat(ui, x + 90.0 - label_w, y + 4.0, &action.label(), rgb(WHITE));
                }
            }
        }
    }

    fn draw_widget(
        &self,
        ui: &mut Ui,
        font: &BitmapFont,
        widget: &Widget,
        options: &GameOptions,
        palette: Palette,
    ) {
        match widget.id {
            Id::Slider(kind) => palette.slider(
                ui,
                widget.rect,
                &widget.label,
                kind.normalize(options.get(kind)),
                widget.enabled,
                widget.rect.contains(self.cursor),
            ),
            Id::FixedSlider(percent) => palette.slider(
                ui,
                widget.rect,
                &widget.label,
                f32::from(percent) / 100.0,
                false,
                widget.rect.contains(self.cursor),
            ),
            Id::Bind(action) => {
                palette.button(ui, widget.rect, widget.rect.contains(self.cursor), true, "");
                let name = &widget.label;
                let ty = widget.rect.y + (widget.rect.h - 8.0) / 2.0;
                let cx = widget.rect.x + (widget.rect.w / 2.0).floor();
                if self.waiting == Some(action) {
                    let total = font.width("> ") + font.width(name) + font.width(" <");
                    let mut x = (cx - total / 2.0).round();
                    x += font.draw(ui, x, ty, "> ", rgb(WHITE));
                    x += font.draw(ui, x, ty, name, rgb(YELLOW));
                    font.draw(ui, x, ty, " <", rgb(WHITE));
                } else {
                    let color = if options.keys.conflicts(action) {
                        RED
                    } else if widget.rect.contains(self.cursor) {
                        HOVER
                    } else {
                        TEXT
                    };
                    font.draw_centered(ui, cx, ty, name, rgb(color));
                }
            }
            _ => palette.button(
                ui,
                widget.rect,
                widget.rect.contains(self.cursor),
                widget.enabled,
                &widget.label,
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: (f32, f32) = (427.0, 240.0);

    fn find(menu: &OptionsMenu, options: &GameOptions, id: Id) -> Rect {
        menu.widgets(SIZE, options)
            .into_iter()
            .find(|w| w.id == id)
            .map(|w| w.rect)
            .unwrap()
    }

    fn click(menu: &mut OptionsMenu, options: &mut GameOptions, id: Id) -> Outcome {
        let rect = find(menu, options, id);
        let volumes = Volumes::default();
        menu.set_cursor(rect.x + 2.0, rect.y + 2.0, SIZE, options, &volumes);
        menu.press(MouseButton::Left, SIZE, options, &volumes)
    }

    fn label(menu: &OptionsMenu, options: &GameOptions, text: &str) -> Widget {
        menu.widgets(SIZE, options)
            .into_iter()
            .find(|w| w.label == text)
            .unwrap()
    }

    #[test]
    fn main_page_matches_the_vanilla_layout() {
        let mut menu = OptionsMenu::new();
        let options = GameOptions::default();
        menu.open(false, Some(2));
        let fov = find(&menu, &options, Id::Slider(Slider::Fov));
        assert_eq!((fov.x, fov.y, fov.w), (58.0, 28.0, 150.0));
        let sound = label(&menu, &options, "Music & Sounds...");
        assert_eq!((sound.rect.x, sound.rect.y), (58.0, 106.0));
        assert!(sound.enabled);
        let controls = label(&menu, &options, "Controls...");
        assert_eq!((controls.rect.x, controls.rect.y), (218.0, 130.0));
        assert!(label(&menu, &options, "Resource Packs...").enabled);
        let done = find(&menu, &options, Id::Done);
        assert_eq!((done.x, done.y, done.w), (113.0, 208.0, 200.0));
        for disabled in [
            "Skin Customization...",
            "Language...",
            "Chat Settings...",
            "Snooper Settings...",
        ] {
            assert!(!label(&menu, &options, disabled).enabled, "{disabled}");
        }
        assert!(
            menu.widgets(SIZE, &options)
                .iter()
                .all(|w| !w.label.starts_with("Difficulty"))
        );
        menu.open(true, Some(2));
        assert!(!label(&menu, &options, "Difficulty: Normal").enabled);
    }

    #[test]
    fn pages_open_and_done_returns_to_the_main_page() {
        let mut menu = OptionsMenu::new();
        let mut options = GameOptions::default();
        menu.open(true, None);
        let packs = click(&mut menu, &mut options, Id::ResourcePacks);
        assert!(packs.click && packs.packs);
        assert_eq!(menu.page, Some(Page::Main));
        for (id, page) in [
            (Id::Video, Page::Video),
            (Id::Controls, Page::Controls),
            (Id::Sound, Page::Sound),
        ] {
            assert!(click(&mut menu, &mut options, id).click);
            assert_eq!(menu.page, Some(page));
            if page == Page::Sound {
                let (_, done) = crate::options::layout(SIZE);
                let volumes = Volumes::default();
                menu.set_cursor(done.x + 1.0, done.y + 1.0, SIZE, &mut options, &volumes);
                menu.press(MouseButton::Left, SIZE, &mut options, &volumes);
            } else {
                assert!(click(&mut menu, &mut options, Id::Done).save);
            }
            assert_eq!(menu.page, Some(Page::Main));
        }
        let outcome = click(&mut menu, &mut options, Id::Done);
        assert!(outcome.closed && outcome.save && !outcome.resume);
        assert!(!menu.is_open());
    }

    #[test]
    fn escape_closes_every_page_and_resumes() {
        let mut menu = OptionsMenu::new();
        let mut options = GameOptions::default();
        menu.open(true, None);
        click(&mut menu, &mut options, Id::Video);
        let outcome = menu.key(KeyCode::Escape, &mut options);
        assert!(outcome.closed && outcome.resume && outcome.save);
        assert!(!menu.is_open());
        assert_eq!(menu.key(KeyCode::Escape, &mut options), Outcome::default());
    }

    #[test]
    fn sliders_and_toggles_change_the_options() {
        let mut menu = OptionsMenu::new();
        let mut options = GameOptions::default();
        let volumes = Volumes::default();
        menu.open(false, None);
        let fov = find(&menu, &options, Id::Slider(Slider::Fov));
        menu.set_cursor(fov.x, fov.y + 5.0, SIZE, &mut options, &volumes);
        menu.press(MouseButton::Left, SIZE, &mut options, &volumes);
        assert_eq!(options.fov, 30.0);
        menu.set_cursor(fov.x + fov.w, fov.y + 50.0, SIZE, &mut options, &volumes);
        assert_eq!(options.fov, 110.0);
        menu.release();
        menu.set_cursor(fov.x, fov.y + 5.0, SIZE, &mut options, &volumes);
        assert_eq!(options.fov, 110.0);

        click(&mut menu, &mut options, Id::Video);
        click(&mut menu, &mut options, Id::Vsync);
        assert!(!options.vsync);
        click(&mut menu, &mut options, Id::Fullscreen);
        assert!(options.fullscreen);
        click(&mut menu, &mut options, Id::GuiScale);
        assert_eq!(options.gui_scale, 1);
        click(&mut menu, &mut options, Id::Graphics);
        assert!(!options.fancy_graphics);
        click(&mut menu, &mut options, Id::Clouds);
        assert!(!options.clouds);
        let fps = find(&menu, &options, Id::Slider(Slider::MaxFps));
        menu.set_cursor(
            fps.x + fps.w - 1.0,
            fps.y + 5.0,
            SIZE,
            &mut options,
            &volumes,
        );
        menu.press(MouseButton::Left, SIZE, &mut options, &volumes);
        assert_eq!(options.fps_limit(), None);
        menu.release();
        assert!(!click(&mut menu, &mut options, Id::Fixed).click);
    }

    #[test]
    fn video_list_scrolls_and_hidden_rows_do_not_click() {
        let mut menu = OptionsMenu::new();
        let mut options = GameOptions::default();
        menu.open(false, None);
        click(&mut menu, &mut options, Id::Video);
        let list = OptionsMenu::video_list(SIZE);
        assert_eq!(list.max_scroll(), 28.0);
        let before = find(&menu, &options, Id::Vsync);
        menu.wheel(-1, SIZE);
        assert_eq!(menu.scroll, 12.0);
        menu.wheel(-5, SIZE);
        assert_eq!(menu.scroll, 28.0);
        let after = find(&menu, &options, Id::Vsync);
        assert_eq!(before.y - after.y, 28.0);
        let hidden = find(&menu, &options, Id::Slider(Slider::RenderDistance));
        assert!(hidden.y + hidden.h < list.top);
        let volumes = Volumes::default();
        menu.set_cursor(hidden.x + 2.0, hidden.y + 2.0, SIZE, &mut options, &volumes);
        assert_eq!(
            menu.press(MouseButton::Left, SIZE, &mut options, &volumes),
            Outcome::default()
        );
        assert_eq!(options.render_distance, 12);
        menu.wheel(10, SIZE);
        assert_eq!(menu.scroll, 0.0);
        let below = label(&menu, &options, "Entity Shadows: ON");
        assert!(below.rect.y > list.bottom);
    }

    #[test]
    fn binding_keys_and_mouse_buttons() {
        let mut menu = OptionsMenu::new();
        let mut options = GameOptions::default();
        let volumes = Volumes::default();
        menu.open(true, None);
        click(&mut menu, &mut options, Id::Controls);
        assert!(!find_widget(&menu, &options, Id::ResetKeys).enabled);
        click(&mut menu, &mut options, Id::Bind(Action::Attack));
        assert_eq!(menu.waiting, Some(Action::Attack));
        assert_eq!(
            menu.key(KeyCode::KeyW, &mut options),
            Outcome {
                save: true,
                ..Outcome::default()
            }
        );
        assert_eq!(options.keys.get(Action::Attack), Bind::Key(KeyCode::KeyW));
        assert!(options.keys.conflicts(Action::Forward));
        assert!(find_widget(&menu, &options, Id::ResetBind(Action::Attack)).enabled);
        assert!(find_widget(&menu, &options, Id::ResetKeys).enabled);

        click(&mut menu, &mut options, Id::Bind(Action::Use));
        menu.press(MouseButton::Middle, SIZE, &mut options, &volumes);
        assert_eq!(options.keys.get(Action::Use), Bind::Mouse(2));
        assert!(options.keys.conflicts(Action::PickBlock));

        click(&mut menu, &mut options, Id::Bind(Action::Drop));
        menu.key(KeyCode::Escape, &mut options);
        assert_eq!(options.keys.get(Action::Drop), Bind::None);
        assert!(menu.is_open());

        click(&mut menu, &mut options, Id::ResetBind(Action::Attack));
        assert!(options.keys.is_default(Action::Attack));
        click(&mut menu, &mut options, Id::ResetKeys);
        assert!(options.keys.all_default());
    }

    #[test]
    fn right_shift_is_refused_and_keeps_waiting() {
        let mut menu = OptionsMenu::new();
        let mut options = GameOptions::default();
        menu.open(false, None);
        click(&mut menu, &mut options, Id::Controls);
        click(&mut menu, &mut options, Id::Bind(Action::Drop));
        assert_eq!(
            menu.key(KeyCode::ShiftRight, &mut options),
            Outcome::default()
        );
        assert!(menu.reserved_hint);
        assert_eq!(menu.waiting, Some(Action::Drop));
        assert_eq!(options.keys.get(Action::Drop), Bind::Key(KeyCode::KeyQ));
        menu.key(KeyCode::KeyJ, &mut options);
        assert_eq!(options.keys.get(Action::Drop), Bind::Key(KeyCode::KeyJ));
        assert!(!menu.reserved_hint);
    }

    #[test]
    fn controls_list_starts_with_gameplay_and_scrolls_to_the_end() {
        let mut menu = OptionsMenu::new();
        let mut options = GameOptions::default();
        menu.open(false, None);
        click(&mut menu, &mut options, Id::Controls);
        assert_eq!(menu.entries[0], Entry::Header(Category::Gameplay));
        assert_eq!(menu.entries[1], Entry::Key(Action::Attack));
        assert_eq!(menu.entries.len(), 39);
        let attack = find(&menu, &options, Id::Bind(Action::Attack));
        assert_eq!((attack.x, attack.y, attack.w), (194.0, 87.0, 75.0));
        let list = menu.controls_list(SIZE);
        menu.wheel(-100, SIZE);
        assert_eq!(menu.scroll, list.max_scroll());
        let last = find(&menu, &options, Id::Bind(Action::StreamStartStop));
        assert!(last.y + last.h <= list.bottom);
    }

    fn find_widget(menu: &OptionsMenu, options: &GameOptions, id: Id) -> Widget {
        menu.widgets(SIZE, options)
            .into_iter()
            .find(|w| w.id == id)
            .unwrap()
    }

    #[test]
    fn every_page_draws() {
        let mut ui = Ui::new();
        let font = BitmapFont::from_atlas(&[]);
        let mut menu = OptionsMenu::new();
        let mut options = GameOptions::default();
        let volumes = Volumes::default();
        options
            .keys
            .set(Action::Drop, Bind::Key(KeyCode::KeyW))
            .unwrap();
        ui.begin(854, 480, 2.0);
        menu.draw(&mut ui, &font, &options, &volumes);
        for in_game in [false, true] {
            menu.open(in_game, Some(1));
            for page in [Page::Main, Page::Sound, Page::Video, Page::Controls] {
                menu.show(page);
                menu.waiting = Some(Action::Jump);
                menu.reserved_hint = true;
                ui.begin(854, 480, 2.0);
                menu.draw(&mut ui, &font, &options, &volumes);
            }
        }
    }
}
