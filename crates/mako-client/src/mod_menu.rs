use std::f32::consts::{PI, TAU};

use mako_mods::{
    BUILTIN, CROSSHAIR_GRID, CUSTOM_CROSSHAIR, Category, CrosshairPixels, MenuTheme, ModInfo,
    Placement, SettingKind, SettingValue,
};
use mako_render::{Color, Ui, Weight, rgb, rgba};
use winit::event::MouseButton;
use winit::keyboard::KeyCode;

use crate::crosshair::Crosshair;
use crate::hud_mods::{self, HudFrame};
use crate::menu_theme::Palette;
use crate::mods::Mods;
use crate::widgets::Rect;

const MENU_HEIGHT: f32 = 360.0;
const TEXT: u32 = 0xffffff;
const MAX_SEARCH_CHARS: usize = 32;
const CARD_H: f32 = 34.0;
const GAP: f32 = 6.0;
const HANDLE: f32 = 4.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Mods,
    Settings,
    Themes,
    Mod(usize),
    HudEditor,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Filter {
    All,
    Category(Category),
    Server,
}

const FILTERS: [(Filter, &str); 4] = [
    (Filter::All, "All"),
    (Filter::Category(Category::PvpHud), "HUD"),
    (Filter::Category(Category::Visual), "Visual"),
    (Filter::Server, "Server"),
];

#[derive(Debug, Clone, Copy, PartialEq)]
enum Hit {
    Backdrop,
    Close,
    TabMods,
    TabSettings,
    TabThemes,
    Theme(MenuTheme),
    EditHud,
    Filter(usize),
    Search,
    Toggle(usize),
    Gear(usize),
    Card(usize),
    Back,
    Setting(usize, usize, i8),
    ResetMod(usize),
    Options,
    ResetLayout,
    EditorMods,
    EditorDone,
    EditorBlur,
    EditorGuides,
    EditorSnap,
    ClearCrosshair,
    ResetCrosshair,
}

impl Hit {
    fn focusable(self) -> bool {
        matches!(
            self,
            Self::Toggle(_)
                | Self::Gear(_)
                | Self::EditHud
                | Self::TabThemes
                | Self::Back
                | Self::Setting(..)
                | Self::ResetMod(_)
                | Self::Options
                | Self::ResetLayout
                | Self::EditorMods
                | Self::EditorDone
                | Self::EditorBlur
                | Self::EditorGuides
                | Self::Theme(_)
                | Self::EditorSnap
                | Self::ClearCrosshair
                | Self::ResetCrosshair
        )
    }
}

type SettingsRow<'a> = (&'a str, &'a str, Option<(Hit, &'a str)>);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Viewport {
    pub width: u32,
    pub height: u32,
    pub gui_scale: u32,
}

impl Viewport {
    pub fn new(width: u32, height: u32, gui_scale: f32) -> Self {
        Self {
            width,
            height,
            gui_scale: gui_scale.max(1.0) as u32,
        }
    }

    pub fn menu_scale(self) -> f32 {
        (self.height as f32 / MENU_HEIGHT).max(1.0)
    }

    fn gui(self) -> f32 {
        self.gui_scale.max(1) as f32
    }

    fn gui_size(self) -> (f32, f32) {
        (
            self.width as f32 / self.gui(),
            self.height as f32 / self.gui(),
        )
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Outcome {
    pub click: bool,
    pub closed: bool,
    pub options: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Corner {
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

impl Corner {
    const ALL: [Self; 4] = [
        Self::TopLeft,
        Self::TopRight,
        Self::BottomLeft,
        Self::BottomRight,
    ];

    fn left(self) -> bool {
        matches!(self, Self::TopLeft | Self::BottomLeft)
    }

    fn top(self) -> bool {
        matches!(self, Self::TopLeft | Self::TopRight)
    }

    fn point(self, rect: Rect) -> (f32, f32) {
        let x = if self.left() {
            rect.x - 1.0
        } else {
            rect.x + rect.w + 1.0
        };
        let y = if self.top() {
            rect.y - 1.0
        } else {
            rect.y + rect.h + 1.0
        };
        (x, y)
    }

    fn handle(self, rect: Rect) -> Rect {
        let (x, y) = self.point(rect);
        Rect::new(x - HANDLE / 2.0, y - HANDLE / 2.0, HANDLE, HANDLE)
    }

    fn opposite(self, rect: Rect) -> (f32, f32) {
        let x = if self.left() { rect.x + rect.w } else { rect.x };
        let y = if self.top() { rect.y + rect.h } else { rect.y };
        (x, y)
    }
}

#[derive(Debug, Clone, Copy)]
enum DragKind {
    Move {
        grab: (f32, f32),
    },
    Resize {
        corner: Corner,
        anchor: (f32, f32),
        unit: (f32, f32),
    },
}

#[derive(Debug, Clone, Copy)]
struct Drag {
    id: &'static str,
    kind: DragKind,
    guides: (Option<f32>, Option<f32>),
}

fn scale_bounds(base: f32) -> (f32, f32) {
    (
        (Placement::MIN_SCALE * base).ceil() / base,
        (Placement::MAX_SCALE * base).floor() / base,
    )
}

struct Stroke {
    button: MouseButton,
    previous: Option<(usize, usize)>,
}

fn snap_axis(origin: f32, extent: f32, screen: f32, radius: f32) -> Option<(f32, f32)> {
    let margin = hud_mods::MARGIN;
    if extent + 2.0 * margin >= screen {
        return None;
    }
    let room = screen - extent - 2.0 * margin;
    [(0.5, screen * 0.5), (0.0, margin), (1.0, screen - margin)]
        .into_iter()
        .map(|(anchor, guide)| (anchor, guide, (origin - (margin + anchor * room)).abs()))
        .filter(|&(_, _, distance)| distance <= radius)
        .min_by(|a, b| a.2.total_cmp(&b.2))
        .map(|(anchor, guide, _)| (anchor, guide))
}

pub struct ModMenu {
    open: bool,
    themes_only: bool,
    page: Page,
    filter: usize,
    search: String,
    first_row: usize,
    columns: usize,
    rows: usize,
    visible: Vec<usize>,
    cursor: (f32, f32),
    focus: Option<usize>,
    hits: Vec<(Rect, Hit)>,
    hovered: Option<Hit>,
    palette: Palette,
    drag: Option<Drag>,
    paint_grid: Option<Rect>,
    stroke: Option<Stroke>,
    elements: Vec<(&'static str, Rect, f32)>,
}

fn matches(info: &ModInfo, filter: Filter, search: &str, mods: &Mods) -> bool {
    let wanted = match filter {
        Filter::All => true,
        Filter::Category(category) => info.category == category,
        Filter::Server => mods.reason(info.id).is_some(),
    };
    if !wanted {
        return false;
    }
    let needle = search.trim().to_lowercase();
    needle.is_empty()
        || info.name.to_lowercase().contains(&needle)
        || info.description.to_lowercase().contains(&needle)
        || info.category.name().to_lowercase().contains(&needle)
}

fn fit(ui: &mut Ui, text: &str, size: f32, weight: Weight, max: f32) -> String {
    if ui.text_width(text, size, weight) <= max {
        return text.to_string();
    }
    let mut chars: Vec<char> = text.chars().collect();
    while !chars.is_empty() {
        chars.pop();
        let candidate: String = chars.iter().collect::<String>().trim_end().to_string() + "...";
        if ui.text_width(&candidate, size, weight) <= max {
            return candidate;
        }
    }
    String::new()
}

fn wrap(ui: &mut Ui, text: &str, size: f32, max: f32) -> Vec<String> {
    let mut lines = Vec::new();
    let mut line = String::new();
    for word in text.split_whitespace() {
        let candidate = if line.is_empty() {
            word.to_string()
        } else {
            format!("{line} {word}")
        };
        if !line.is_empty() && ui.text_width(&candidate, size, Weight::Regular) > max {
            lines.push(std::mem::take(&mut line));
            line = word.to_string();
        } else {
            line = candidate;
        }
    }
    if !line.is_empty() {
        lines.push(line);
    }
    lines
}

fn centered_text(ui: &mut Ui, rect: Rect, text: &str, size: f32, weight: Weight, color: Color) {
    let width = ui.text_width(text, size, weight);
    let line = ui.line_height(size);
    ui.text(
        rect.x + (rect.w - width) / 2.0,
        rect.y + (rect.h - line) / 2.0,
        text,
        size,
        weight,
        color,
    );
}

fn outline(ui: &mut Ui, rect: Rect, color: Color, radius: f32) {
    ui.stroke(
        rect.x - 1.5,
        rect.y - 1.5,
        rect.w + 3.0,
        rect.h + 3.0,
        color,
        radius + 1.5,
        1.0,
    );
}

fn switch(ui: &mut Ui, rect: Rect, on: bool, hovered: bool, palette: Palette) {
    let radius = rect.h / 2.0;
    let knob = rect.h - 4.0;
    let (track, dot, x) = if on {
        (palette.accent, palette.well, rect.x + rect.w - knob - 2.0)
    } else if hovered {
        (palette.control_hover, rgb(TEXT), rect.x + 2.0)
    } else {
        (palette.control, palette.muted, rect.x + 2.0)
    };
    ui.rect(rect.x, rect.y, rect.w, rect.h, track, radius);
    if !on {
        ui.stroke(rect.x, rect.y, rect.w, rect.h, palette.divider, radius, 0.6);
    } else if hovered {
        ui.rect(rect.x, rect.y, rect.w, rect.h, rgba(TEXT, 0.18), radius);
    }
    ui.rect(x, rect.y + 2.0, knob, knob, dot, knob / 2.0);
}

fn ring(ui: &mut Ui, (cx, cy): (f32, f32), r: f32, width: f32, from: f32, to: f32, color: Color) {
    const SEGMENTS: usize = 24;
    let step = (to - from) / SEGMENTS as f32;
    for i in 0..SEGMENTS {
        let a = from + step * i as f32;
        let b = a + step;
        ui.line(
            (cx + r * a.cos(), cy + r * a.sin()),
            (cx + r * b.cos(), cy + r * b.sin()),
            width,
            color,
        );
    }
}

fn sliders_icon(ui: &mut Ui, (cx, cy): (f32, f32), r: f32, color: Color) {
    for (dy, knob) in [(-r * 0.55, r * 0.35), (r * 0.55, -r * 0.35)] {
        let y = cy + dy;
        ui.line((cx - r, y), (cx + r, y), 1.0, color);
        ui.rect(cx + knob - 1.6, y - 1.6, 3.2, 3.2, color, 1.6);
    }
}

fn search_icon(ui: &mut Ui, (cx, cy): (f32, f32), r: f32, color: Color) {
    ring(ui, (cx, cy), r, 1.1, 0.0, TAU, color);
    let d = r * 0.72;
    ui.line((cx + d, cy + d), (cx + r * 1.6, cy + r * 1.6), 1.2, color);
}

fn close_icon(ui: &mut Ui, (cx, cy): (f32, f32), r: f32, color: Color) {
    ui.line((cx - r, cy - r), (cx + r, cy + r), 1.3, color);
    ui.line((cx - r, cy + r), (cx + r, cy - r), 1.3, color);
}

fn chevron_left(ui: &mut Ui, (cx, cy): (f32, f32), r: f32, color: Color) {
    ui.line((cx + r * 0.5, cy - r), (cx - r * 0.5, cy), 1.3, color);
    ui.line((cx - r * 0.5, cy), (cx + r * 0.5, cy + r), 1.3, color);
}

fn chevron_right(ui: &mut Ui, (cx, cy): (f32, f32), r: f32, color: Color) {
    ui.line((cx - r * 0.5, cy - r), (cx + r * 0.5, cy), 1.3, color);
    ui.line((cx + r * 0.5, cy), (cx - r * 0.5, cy + r), 1.3, color);
}

fn lock_icon(ui: &mut Ui, (cx, cy): (f32, f32), r: f32, color: Color) {
    ui.rect(cx - r, cy - r * 0.15, r * 2.0, r * 1.3, color, r * 0.25);
    ring(ui, (cx, cy - r * 0.15), r * 0.6, 1.1, PI, TAU, color);
    ui.line(
        (cx - r * 0.6, cy - r * 0.15),
        (cx - r * 0.6, cy + 0.2),
        1.1,
        color,
    );
    ui.line(
        (cx + r * 0.6, cy - r * 0.15),
        (cx + r * 0.6, cy + 0.2),
        1.1,
        color,
    );
}

fn layout_icon(ui: &mut Ui, (cx, cy): (f32, f32), r: f32, color: Color) {
    let k = r * 0.45;
    for (sx, sy) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
        let corner = (cx + sx * r, cy + sy * r);
        ui.line(corner, (corner.0 - sx * k, corner.1), 1.3, color);
        ui.line(corner, (corner.0, corner.1 - sy * k), 1.3, color);
    }
    ui.rect(cx - r * 0.45, cy - r * 0.3, r * 0.9, r * 0.6, color, 1.0);
}

fn setting_text(info: &ModInfo, slot: usize, mods: &Mods) -> String {
    let def = &info.settings[slot];
    match (def.kind, mods.config.value(info.id, def.key)) {
        (SettingKind::Toggle { .. }, Some(SettingValue::Bool(on))) => {
            if on { "On" } else { "Off" }.to_string()
        }
        (SettingKind::Choice { options, .. }, Some(SettingValue::Choice(i))) => {
            options.get(i).copied().unwrap_or("").to_string()
        }
        (SettingKind::Range { .. }, Some(SettingValue::Number(v))) => {
            if info.id == mako_mods::ZOOM && def.key == "fov_percent" {
                format!("{v:.0}%")
            } else {
                format!("{v:.1}")
            }
        }
        _ => String::new(),
    }
}

impl Default for ModMenu {
    fn default() -> Self {
        Self::new()
    }
}

impl ModMenu {
    pub fn new() -> Self {
        Self {
            open: false,
            themes_only: false,
            page: Page::Mods,
            filter: 0,
            search: String::new(),
            first_row: 0,
            columns: 4,
            rows: 2,
            visible: Vec::new(),
            cursor: (-1.0, -1.0),
            focus: None,
            hits: Vec::new(),
            hovered: None,
            palette: Palette::new(MenuTheme::default()),
            drag: None,
            paint_grid: None,
            stroke: None,
            elements: Vec::new(),
        }
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    pub fn blur_background(&self, mods: &Mods) -> bool {
        self.open && mods.config.hud_editor.blur
    }

    pub fn open(&mut self, page: Page) {
        self.open = true;
        self.themes_only = false;
        self.search.clear();
        self.first_row = 0;
        self.filter = 0;
        self.show(page);
    }

    pub fn open_themes(&mut self) {
        self.open(Page::Themes);
        self.themes_only = true;
    }

    pub fn show(&mut self, page: Page) {
        self.page = page;
        self.focus = None;
        self.drag = None;
        self.paint_grid = None;
        self.stroke = None;
        self.hits.clear();
        self.hovered = None;
    }

    pub fn close(&mut self) {
        self.open = false;
        self.drag = None;
        self.paint_grid = None;
        self.stroke = None;
        self.hits.clear();
    }

    fn hit_at(&self, point: (f32, f32)) -> Option<Hit> {
        self.hits
            .iter()
            .rev()
            .find(|(rect, _)| rect.contains(point))
            .map(|&(_, hit)| hit)
    }

    fn menu_point(&self, view: Viewport) -> (f32, f32) {
        let s = view.menu_scale();
        (self.cursor.0 / s, self.cursor.1 / s)
    }

    fn gui_point(&self, view: Viewport) -> (f32, f32) {
        let s = view.gui();
        (self.cursor.0 / s, self.cursor.1 / s)
    }

    pub fn cursor(&mut self, x: f32, y: f32, view: Viewport, mods: &mut Mods, frame: &HudFrame) {
        self.cursor = (x, y);
        self.paint(view, mods);
        let Some(drag) = self.drag else {
            return;
        };
        let screen = view.gui_size();
        self.editor_layout(view, mods, frame);
        let Some(&(_, rect, scale)) = self.elements.iter().find(|(id, ..)| *id == drag.id) else {
            return;
        };
        let (gx, gy) = self.gui_point(view);
        let grab = match drag.kind {
            DragKind::Move { grab } => grab,
            DragKind::Resize {
                corner,
                anchor,
                unit,
            } => {
                let base = view.gui();
                let (min, max) = scale_bounds(base);
                let wanted = ((gx - anchor.0).abs() / unit.0).max((gy - anchor.1).abs() / unit.1);
                let next = hud_mods::snapped_scale(wanted.clamp(min, max), base).clamp(min, max);
                let (w, h) = (unit.0 * next, unit.1 * next);
                let x = if corner.left() {
                    anchor.0 - w
                } else {
                    anchor.0
                };
                let y = if corner.top() { anchor.1 - h } else { anchor.1 };
                let placement = hud_mods::placement_at((x, y), Rect::new(x, y, w, h), screen, next);
                mods.config.set_placement(drag.id, Some(placement));
                return;
            }
        };
        let top_left = (gx - grab.0, gy - grab.1);
        let mut placement = hud_mods::placement_at(top_left, rect, screen, scale);
        let mut guides = (None, None);
        let settings = mods.config.hud_editor;
        if settings.snap || settings.guides {
            let radius = 8.0 / view.gui();
            if let Some((anchor, line)) = snap_axis(top_left.0, rect.w, screen.0, radius) {
                if settings.snap {
                    placement.x = anchor;
                }
                guides.0 = Some(line);
            }
            if let Some((anchor, line)) = snap_axis(top_left.1, rect.h, screen.1, radius) {
                if settings.snap {
                    placement.y = anchor;
                }
                guides.1 = Some(line);
            }
        }
        self.drag = Some(Drag { guides, ..drag });
        mods.config.set_placement(drag.id, Some(placement));
    }

    fn paint_cell(&self, view: Viewport) -> Option<(usize, usize)> {
        let grid = self.paint_grid?;
        let point = self.menu_point(view);
        if !grid.contains(point) {
            return None;
        }
        let cell = grid.w / CROSSHAIR_GRID as f32;
        Some((
            ((point.0 - grid.x) / cell) as usize,
            ((point.1 - grid.y) / cell) as usize,
        ))
    }

    fn paint(&mut self, view: Viewport, mods: &mut Mods) {
        let cell = self.paint_cell(view);
        let Some(stroke) = &mut self.stroke else {
            return;
        };
        let previous = std::mem::replace(&mut stroke.previous, cell);
        let Some((x, y)) = cell else { return };
        let (from_x, from_y) = previous.unwrap_or((x, y));
        let (dx, dy) = (x as i32 - from_x as i32, y as i32 - from_y as i32);
        let steps = dx.abs().max(dy.abs()).max(1);
        let mut pixels = Crosshair::from_config(&mods.config).pixels();
        for step in 0..=steps {
            let px = (from_x as f32 + dx as f32 * step as f32 / steps as f32).round();
            let py = (from_y as f32 + dy as f32 * step as f32 / steps as f32).round();
            pixels.set(px as usize, py as usize, stroke.button == MouseButton::Left);
        }
        if mods.config.crosshair_pixels() != Some(pixels) {
            mods.config.set_crosshair_pixels(Some(pixels));
            mods.sync();
        }
    }

    fn editor_layout(&mut self, view: Viewport, mods: &Mods, frame: &HudFrame) {
        let editing = HudFrame {
            sample: true,
            ..*frame
        };
        hud_mods::layout(
            &mods.config,
            |id| mods.active(id),
            &editing,
            (view.gui_size(), view.gui()),
            &mut self.elements,
        );
    }

    fn element_at(
        &mut self,
        view: Viewport,
        mods: &Mods,
        frame: &HudFrame,
    ) -> Option<(&'static str, Rect, f32)> {
        self.editor_layout(view, mods, frame);
        let point = self.gui_point(view);
        self.elements
            .iter()
            .rev()
            .find(|(_, rect, _)| rect.contains(point))
            .copied()
    }

    fn handle_at(&self, point: (f32, f32)) -> Option<(&'static str, Rect, Corner)> {
        self.elements.iter().rev().find_map(|&(id, rect, _)| {
            Corner::ALL
                .into_iter()
                .find(|corner| corner.handle(rect).contains(point))
                .map(|corner| (id, rect, corner))
        })
    }

    pub fn press(
        &mut self,
        button: MouseButton,
        view: Viewport,
        mods: &mut Mods,
        frame: &HudFrame,
    ) -> Outcome {
        self.finish_edit(mods);
        if self.paint_cell(view).is_some()
            && matches!(button, MouseButton::Left | MouseButton::Right)
        {
            self.stroke = Some(Stroke {
                button,
                previous: None,
            });
            self.paint(view, mods);
            return Outcome::default();
        }
        let hit = self.hit_at(self.menu_point(view));
        if self.page == Page::HudEditor && hit.is_none() {
            let point = self.gui_point(view);
            if button == MouseButton::Left
                && let Some((id, rect, corner)) = self.handle_at(point)
                && let Some(&(.., scale)) = self.elements.iter().find(|(e, ..)| *e == id)
            {
                self.drag = Some(Drag {
                    id,
                    kind: DragKind::Resize {
                        corner,
                        anchor: corner.opposite(rect),
                        unit: (rect.w / scale, rect.h / scale),
                    },
                    guides: (None, None),
                });
                return Outcome::default();
            }
            let Some((id, rect, _)) = self.element_at(view, mods, frame) else {
                return Outcome::default();
            };
            match button {
                MouseButton::Left => {
                    self.drag = Some(Drag {
                        id,
                        kind: DragKind::Move {
                            grab: (point.0 - rect.x, point.1 - rect.y),
                        },
                        guides: (None, None),
                    });
                }
                MouseButton::Right => {
                    mods.config.set_placement(id, None);
                    mods.save();
                    return Outcome {
                        click: true,
                        ..Outcome::default()
                    };
                }
                _ => {}
            }
            return Outcome::default();
        }
        if button != MouseButton::Left {
            return Outcome::default();
        }
        self.focus = None;
        match hit {
            Some(hit) => self.activate(hit, 1, mods),
            None => Outcome::default(),
        }
    }

    pub fn release(&mut self, button: MouseButton, mods: &mut Mods) {
        if self
            .stroke
            .as_ref()
            .is_some_and(|stroke| stroke.button == button)
        {
            self.finish_edit(mods);
        }
        if button == MouseButton::Left && self.drag.take().is_some() {
            mods.save();
        }
    }

    pub fn finish_edit(&mut self, mods: &Mods) {
        let moved = self.drag.take().is_some();
        let painted = self.stroke.take().is_some();
        if moved || painted {
            mods.save();
        }
    }

    pub fn wheel(&mut self, notches: i32, view: Viewport, mods: &mut Mods, frame: &HudFrame) {
        match self.page {
            Page::Mods => {
                let total_rows = self.visible.len().div_ceil(self.columns.max(1));
                let max = total_rows.saturating_sub(self.rows);
                self.first_row = if notches > 0 {
                    self.first_row.saturating_sub(1)
                } else if notches < 0 {
                    (self.first_row + 1).min(max)
                } else {
                    self.first_row
                };
            }
            Page::HudEditor => {
                let Some((id, _, scale)) = self.element_at(view, mods, frame) else {
                    return;
                };
                let base = view.gui();
                let pixels = (scale * base).round() + notches.signum() as f32;
                let (min, max) = scale_bounds(base);
                let next = (pixels / base).clamp(min, max);
                if (next - scale).abs() < f32::EPSILON {
                    return;
                }
                if let Some(placement) = mods.config.placement(id) {
                    mods.config.set_placement(
                        id,
                        Some(Placement {
                            scale: next,
                            ..placement
                        }),
                    );
                }
                mods.save();
            }
            Page::Settings | Page::Themes | Page::Mod(_) => {}
        }
    }

    fn back(&mut self) -> Outcome {
        if self.themes_only {
            self.close();
            return Outcome {
                closed: true,
                ..Outcome::default()
            };
        }
        match self.page {
            Page::Mods if !self.search.is_empty() => {
                self.search.clear();
                self.first_row = 0;
            }
            Page::HudEditor | Page::Mods => {
                self.close();
                return Outcome {
                    closed: true,
                    ..Outcome::default()
                };
            }
            Page::Mod(_) | Page::Settings | Page::Themes => self.show(Page::Mods),
        }
        Outcome::default()
    }

    pub fn key(
        &mut self,
        code: KeyCode,
        text: Option<&str>,
        shift: bool,
        mods: &mut Mods,
    ) -> Outcome {
        self.finish_edit(mods);
        let focusable: Vec<Hit> = self
            .hits
            .iter()
            .map(|&(_, h)| h)
            .filter(|h| h.focusable())
            .collect();
        let step = |focus: Option<usize>, delta: isize| -> Option<usize> {
            if focusable.is_empty() {
                return None;
            }
            let len = focusable.len() as isize;
            let current = focus.map_or(if delta > 0 { -1 } else { 0 }, |f| f as isize);
            Some((current + delta).rem_euclid(len) as usize)
        };
        let wide = if self.page == Page::Mods {
            2 * self.columns.max(1) as isize
        } else {
            1
        };
        match code {
            KeyCode::ShiftRight => {
                self.close();
                return Outcome {
                    closed: true,
                    ..Outcome::default()
                };
            }
            KeyCode::Escape => return self.back(),
            KeyCode::ArrowRight | KeyCode::Tab => self.focus = step(self.focus, 1),
            KeyCode::ArrowLeft => self.focus = step(self.focus, -1),
            KeyCode::ArrowDown => self.focus = step(self.focus, wide),
            KeyCode::ArrowUp => self.focus = step(self.focus, -wide),
            KeyCode::Enter | KeyCode::NumpadEnter => {
                let Some(hit) = self.focus.and_then(|f| focusable.get(f).copied()) else {
                    return Outcome::default();
                };
                let hit = match hit {
                    Hit::Toggle(i) if shift => Hit::Gear(i),
                    other => other,
                };
                let keep = self.focus;
                let page = self.page;
                let outcome = self.activate(hit, 1, mods);
                if self.page == page {
                    self.focus = keep;
                }
                return outcome;
            }
            KeyCode::Backspace if self.page == Page::Mods => {
                self.search.pop();
                self.first_row = 0;
                self.focus = None;
            }
            KeyCode::Backspace if matches!(self.page, Page::Mod(_)) => return self.back(),
            _ => {
                if self.page == Page::Mods
                    && let Some(text) = text
                {
                    for c in text.chars().filter(|c| !c.is_control()) {
                        if self.search.chars().count() < MAX_SEARCH_CHARS {
                            self.search.push(c);
                        }
                    }
                    self.first_row = 0;
                    self.focus = None;
                }
            }
        }
        if let Some(Hit::Toggle(i) | Hit::Gear(i)) =
            self.focus.and_then(|f| focusable.get(f).copied())
            && let Some(position) = self.visible.iter().position(|&v| v == i)
        {
            let row = position / self.columns.max(1);
            if row < self.first_row {
                self.first_row = row;
            } else if row >= self.first_row + self.rows {
                self.first_row = row + 1 - self.rows;
            }
        }
        Outcome::default()
    }

    fn activate(&mut self, hit: Hit, delta: i8, mods: &mut Mods) -> Outcome {
        let mut outcome = Outcome {
            click: true,
            ..Outcome::default()
        };
        match hit {
            Hit::Backdrop | Hit::Search | Hit::Card(usize::MAX) => outcome.click = false,
            Hit::Close | Hit::EditorDone => {
                self.close();
                outcome.closed = true;
            }
            Hit::TabMods | Hit::EditorMods => self.show(Page::Mods),
            Hit::EditorBlur | Hit::EditorGuides | Hit::EditorSnap => {
                let settings = &mut mods.config.hud_editor;
                let option = match hit {
                    Hit::EditorBlur => &mut settings.blur,
                    Hit::EditorGuides => &mut settings.guides,
                    _ => &mut settings.snap,
                };
                *option = !*option;
                mods.save();
            }
            Hit::TabSettings => self.show(Page::Settings),
            Hit::TabThemes => self.show(Page::Themes),
            Hit::Theme(theme) => {
                mods.config.menu_theme = theme;
                mods.save();
            }
            Hit::EditHud => self.show(Page::HudEditor),
            Hit::Back => self.show(Page::Mods),
            Hit::Filter(i) => {
                self.filter = i;
                self.first_row = 0;
            }
            Hit::Toggle(i) => {
                outcome.click = mods.toggle(BUILTIN[i].id);
            }
            Hit::Card(i) | Hit::Gear(i) => self.show(Page::Mod(i)),
            Hit::Setting(i, slot, direction) => {
                let info = &BUILTIN[i];
                let def = &info.settings[slot];
                let value = match (def.kind, mods.config.value(info.id, def.key)) {
                    (SettingKind::Toggle { .. }, Some(SettingValue::Bool(on))) => {
                        SettingValue::Bool(!on)
                    }
                    (SettingKind::Choice { options, .. }, Some(SettingValue::Choice(c))) => {
                        let len = options.len() as isize;
                        let next = (c as isize + isize::from(direction * delta)).rem_euclid(len);
                        SettingValue::Choice(next as usize)
                    }
                    (SettingKind::Range { step, .. }, Some(SettingValue::Number(v))) => {
                        SettingValue::Number(v + step * f32::from(direction * delta))
                    }
                    _ => return Outcome::default(),
                };
                mods.config.set_value(info.id, def.key, value);
                mods.changed();
            }
            Hit::ResetMod(i) => {
                let id = BUILTIN[i].id;
                mods.config.reset(id);
                if id == mako_mods::ZOOM {
                    mods.zoom.reset();
                }
                mods.changed();
            }
            Hit::Options => {
                self.close();
                outcome.closed = true;
                outcome.options = true;
            }
            Hit::ResetLayout => {
                for id in hud_mods::hud_ids() {
                    mods.config.set_placement(id, None);
                }
                mods.changed();
            }
            Hit::ClearCrosshair => {
                mods.config
                    .set_crosshair_pixels(Some(CrosshairPixels::EMPTY));
                mods.changed();
            }
            Hit::ResetCrosshair => {
                mods.config.reset(CUSTOM_CROSSHAIR);
                mods.config
                    .set_crosshair_pixels(Some(CrosshairPixels::default()));
                mods.changed();
            }
        }
        outcome
    }

    fn push(&mut self, rect: Rect, hit: Hit) {
        self.hits.push((rect, hit));
    }

    fn is_hovered(&self, hit: Hit) -> bool {
        self.hovered == Some(hit)
    }

    fn is_focused(&self, hit: Hit) -> bool {
        let Some(focus) = self.focus else {
            return false;
        };
        self.hits
            .iter()
            .map(|&(_, h)| h)
            .filter(|h| h.focusable())
            .nth(focus)
            == Some(hit)
    }

    fn button(&mut self, ui: &mut Ui, rect: Rect, hit: Hit, label: &str, primary: bool) {
        let hovered = self.is_hovered(hit);
        if self.is_focused(hit) {
            outline(ui, rect, self.palette.accent, 5.0);
        }
        let fill = match (primary, hovered) {
            (true, _) => self.palette.accent_soft,
            (false, false) => self.palette.control,
            (false, true) => self.palette.control_hover,
        };
        ui.rect(rect.x, rect.y, rect.w, rect.h, fill, 5.0);
        let mut color = rgb(TEXT);
        if primary {
            let mut edge = self.palette.accent;
            edge[3] = if hovered { 0.9 } else { 0.55 };
            ui.stroke(rect.x, rect.y, rect.w, rect.h, edge, 5.0, 0.7);
            color = self.palette.accent;
        }
        centered_text(ui, rect, label, 5.5, Weight::SemiBold, color);
        self.push(rect, hit);
    }

    fn toggle(&mut self, ui: &mut Ui, rect: Rect, hit: Hit, on: bool) {
        if self.is_focused(hit) {
            outline(ui, rect, self.palette.accent, rect.h / 2.0);
        }
        switch(ui, rect, on, self.is_hovered(hit), self.palette);
        self.push(rect, hit);
    }

    pub fn draw(&mut self, ui: &mut Ui, view: Viewport, mods: &Mods, frame: &HudFrame) {
        if !self.open {
            return;
        }
        self.palette = Palette::new(mods.config.menu_theme);
        let base = ui.scale();
        let menu = view.menu_scale();
        self.hovered = if self.drag.is_some() {
            None
        } else {
            self.hit_at(self.menu_point(view))
        };
        let previous_focus = self.focus_hit();
        self.hits.clear();
        self.paint_grid = None;
        if self.page == Page::HudEditor {
            ui.set_scale(view.gui());
            self.draw_editor(ui, view, mods, frame);
        }
        ui.set_scale(menu);
        let size = ui.size();
        match self.page {
            Page::HudEditor => self.draw_editor_bar(ui, size, mods),
            Page::Mods | Page::Settings | Page::Themes | Page::Mod(_) => {
                self.draw_panel(ui, size, mods, frame)
            }
        }
        self.restore_focus(previous_focus);
        ui.set_scale(base);
    }

    fn focus_hit(&self) -> Option<Hit> {
        let focus = self.focus?;
        self.hits
            .iter()
            .map(|&(_, h)| h)
            .filter(|h| h.focusable())
            .nth(focus)
    }

    fn restore_focus(&mut self, previous: Option<Hit>) {
        let Some(previous) = previous else {
            return;
        };
        let position = self
            .hits
            .iter()
            .map(|&(_, h)| h)
            .filter(|h| h.focusable())
            .position(|h| h == previous);
        if position.is_some() {
            self.focus = position;
        }
    }

    fn draw_panel(&mut self, ui: &mut Ui, (w, h): (f32, f32), mods: &Mods, frame: &HudFrame) {
        self.push(Rect::new(0.0, 0.0, w, h), Hit::Backdrop);
        let pw = (w - 40.0).clamp(200.0, 620.0);
        let max_height = if matches!(self.page, Page::Themes | Page::Settings) {
            240.0
        } else {
            320.0
        };
        let ph = (h - 40.0).clamp(160.0, max_height);
        let p = Rect::new(((w - pw) / 2.0).round(), ((h - ph) / 2.0).round(), pw, ph);
        self.palette.panel(ui, p, 8.0);
        self.push(p, Hit::Card(usize::MAX));

        let top = p.y + 12.0;
        let mut x = p.x + 16.0;
        for (hit, label, active) in [
            (
                Hit::TabMods,
                "Mods",
                matches!(self.page, Page::Mods | Page::Mod(_)),
            ),
            (Hit::TabSettings, "Settings", self.page == Page::Settings),
            (Hit::TabThemes, "Themes", self.page == Page::Themes),
        ] {
            if self.themes_only && hit != Hit::TabThemes {
                continue;
            }
            let width = ui.text_width(label, 7.0, Weight::SemiBold);
            let rect = Rect::new(x, top, width + 16.0, 18.0);
            let hovered = self.is_hovered(hit);
            if active {
                ui.rect(rect.x, rect.y, rect.w, rect.h, self.palette.control, 5.0);
            } else if hovered {
                ui.rect(rect.x, rect.y, rect.w, rect.h, self.palette.card, 5.0);
            }
            if self.is_focused(hit) {
                outline(ui, rect, self.palette.accent, 5.0);
            }
            let color = if active || hovered {
                rgb(TEXT)
            } else {
                self.palette.muted
            };
            centered_text(ui, rect, label, 7.0, Weight::SemiBold, color);
            self.push(rect, hit);
            x += rect.w + 4.0;
        }
        ui.rect(p.x, p.y + 38.0, p.w, 0.6, self.palette.divider, 0.0);

        let close = Rect::new(p.x + p.w - 32.0, top - 1.0, 20.0, 20.0);
        if self.is_hovered(Hit::Close) {
            ui.rect(
                close.x,
                close.y,
                close.w,
                close.h,
                self.palette.control,
                5.0,
            );
        }
        let color = if self.is_hovered(Hit::Close) {
            self.palette.accent
        } else {
            self.palette.muted
        };
        close_icon(ui, (close.x + 10.0, close.y + 10.0), 3.0, color);
        self.push(close, Hit::Close);

        let body = Rect::new(p.x + 16.0, p.y + 48.0, p.w - 32.0, p.h - 60.0);
        match self.page {
            Page::Mods => self.draw_mods(ui, body, mods),
            Page::Settings => self.draw_settings(ui, body, mods),
            Page::Themes => self.draw_themes(ui, body, mods.config.menu_theme),
            Page::Mod(i) => self.draw_mod(ui, body, i, mods, frame),
            Page::HudEditor => {}
        }
        if self.themes_only {
            return;
        }
        let label = "Edit HUD";
        let width = ui.text_width(label, 5.5, Weight::SemiBold) + 22.0;
        let edit = Rect::new(close.x - width - 6.0, top, width, 18.0);
        let hovered = self.is_hovered(Hit::EditHud);
        if self.is_focused(Hit::EditHud) {
            outline(ui, edit, self.palette.accent, 5.0);
        }
        if hovered {
            ui.rect(edit.x, edit.y, edit.w, edit.h, self.palette.control, 5.0);
        }
        ui.stroke(
            edit.x,
            edit.y,
            edit.w,
            edit.h,
            self.palette.divider,
            5.0,
            0.7,
        );
        layout_icon(ui, (edit.x + 9.0, edit.y + 9.0), 3.2, rgb(TEXT));
        ui.text(
            edit.x + 16.0,
            edit.y + (edit.h - ui.line_height(5.5)) / 2.0,
            label,
            5.5,
            Weight::SemiBold,
            rgb(TEXT),
        );
        self.push(edit, Hit::EditHud);
    }

    fn draw_mods(&mut self, ui: &mut Ui, body: Rect, mods: &Mods) {
        let mut x = body.x;
        for (i, (_, label)) in FILTERS.iter().enumerate() {
            let active = self.filter == i;
            let hit = Hit::Filter(i);
            let width = ui.text_width(label, 5.5, Weight::SemiBold);
            let rect = Rect::new(x, body.y, width + 14.0, 16.0);
            let color = if active {
                ui.rect(
                    rect.x,
                    rect.y,
                    rect.w,
                    rect.h,
                    self.palette.accent_soft,
                    8.0,
                );
                self.palette.accent
            } else if self.is_hovered(hit) {
                ui.rect(rect.x, rect.y, rect.w, rect.h, self.palette.card, 8.0);
                rgb(TEXT)
            } else {
                self.palette.muted
            };
            if self.is_focused(hit) {
                outline(ui, rect, self.palette.accent, 8.0);
            }
            centered_text(ui, rect, label, 5.5, Weight::SemiBold, color);
            self.push(rect, hit);
            x += rect.w + 4.0;
        }

        let search = Rect::new(body.x + body.w - 150.0, body.y - 1.0, 150.0, 18.0);
        ui.rect(
            search.x,
            search.y,
            search.w,
            search.h,
            self.palette.well,
            6.0,
        );
        let edge = if self.search.is_empty() && !self.is_hovered(Hit::Search) {
            self.palette.divider
        } else {
            self.palette.accent
        };
        ui.stroke(search.x, search.y, search.w, search.h, edge, 6.0, 0.6);
        search_icon(
            ui,
            (search.x + 10.0, search.y + 9.0),
            2.6,
            self.palette.muted,
        );
        let ty = search.y + (search.h - ui.line_height(5.5)) / 2.0;
        if self.search.is_empty() {
            ui.text(
                search.x + 20.0,
                ty,
                "Search mods",
                5.5,
                Weight::Regular,
                self.palette.muted,
            );
        } else {
            let shown = fit(ui, &self.search, 5.5, Weight::Regular, search.w - 28.0);
            let tw = ui.text(search.x + 20.0, ty, &shown, 5.5, Weight::Regular, rgb(TEXT));
            ui.rect(
                search.x + 21.0 + tw,
                search.y + 4.5,
                0.8,
                9.0,
                self.palette.accent,
                0.0,
            );
        }
        self.push(search, Hit::Search);

        let grid = Rect::new(body.x, body.y + 26.0, body.w, body.h - 26.0);
        self.visible.clear();
        let filter = FILTERS[self.filter.min(FILTERS.len() - 1)].0;
        for (i, info) in BUILTIN.iter().enumerate() {
            if matches(info, filter, &self.search, mods) {
                self.visible.push(i);
            }
        }
        self.columns = if grid.w >= 330.0 { 2 } else { 1 };
        self.rows = (((grid.h + GAP) / (CARD_H + GAP)).floor() as usize).max(1);
        let total_rows = self.visible.len().div_ceil(self.columns);
        self.first_row = self.first_row.min(total_rows.saturating_sub(self.rows));
        let card_w = ((grid.w - GAP * (self.columns as f32 - 1.0)) / self.columns as f32).floor();
        let card_h = ((grid.h + GAP) / self.rows as f32 - GAP)
            .floor()
            .min(CARD_H + 8.0);
        if self.visible.is_empty() {
            let text = match filter {
                Filter::Server => "No mod is limited by this server.",
                _ => "No mods match your search.",
            };
            centered_text(ui, grid, text, 6.0, Weight::Regular, self.palette.muted);
            return;
        }
        let first = self.first_row * self.columns;
        let shown = (self.rows * self.columns).min(self.visible.len() - first);
        let mut tooltip = None;
        for slot in 0..shown {
            let index = self.visible[first + slot];
            let (col, row) = (slot % self.columns, slot / self.columns);
            let card = Rect::new(
                grid.x + col as f32 * (card_w + GAP),
                grid.y + row as f32 * (card_h + GAP),
                card_w,
                card_h,
            );
            if let Some(reason) = self.draw_card(ui, card, index, mods) {
                tooltip = Some(reason);
            }
        }
        if total_rows > self.rows {
            let track = Rect::new(grid.x + grid.w + 5.0, grid.y, 2.0, grid.h);
            ui.rect(track.x, track.y, track.w, track.h, self.palette.card, 1.0);
            let span = track.h * self.rows as f32 / total_rows as f32;
            let offset = track.h * self.first_row as f32 / total_rows as f32;
            ui.rect(
                track.x,
                track.y + offset,
                track.w,
                span,
                self.palette.accent,
                1.0,
            );
        }
        if let Some(reason) = tooltip {
            self.tooltip(ui, &reason);
        }
    }

    fn draw_card(&mut self, ui: &mut Ui, card: Rect, index: usize, mods: &Mods) -> Option<String> {
        let info = &BUILTIN[index];
        let locked = mods.reason(info.id);
        let hovered = self.hovered.is_some_and(
            |h| matches!(h, Hit::Card(i) | Hit::Toggle(i) | Hit::Gear(i) if i == index),
        );
        let enabled = locked.is_none() && mods.config.enabled(info.id);
        ui.rect(
            card.x,
            card.y,
            card.w,
            card.h,
            if hovered {
                self.palette.card_hover
            } else {
                self.palette.card
            },
            6.0,
        );
        let mut edge = if enabled {
            self.palette.accent
        } else {
            self.palette.divider
        };
        if enabled {
            edge[3] = 0.3;
        }
        ui.stroke(card.x, card.y, card.w, card.h, edge, 6.0, 0.6);
        self.push(card, Hit::Card(index));
        let room = card.w - 74.0;
        let name = fit(ui, info.name, 7.0, Weight::SemiBold, room);
        ui.text(
            card.x + 10.0,
            card.y + (card.h - 23.0) / 2.0,
            &name,
            7.0,
            Weight::SemiBold,
            rgb(TEXT),
        );
        let detail = fit(ui, info.description, 5.0, Weight::Regular, room);
        ui.text(
            card.x + 10.0,
            card.y + (card.h - 23.0) / 2.0 + 13.5,
            &detail,
            5.0,
            Weight::Regular,
            self.palette.muted,
        );
        let state = Rect::new(
            card.x + card.w - 34.0,
            card.y + (card.h - 13.0) / 2.0,
            24.0,
            13.0,
        );
        if locked.is_some() {
            if self.is_focused(Hit::Toggle(index)) {
                outline(ui, state, self.palette.accent, 6.5);
            }
            lock_icon(
                ui,
                (state.x + state.w / 2.0, state.y + state.h / 2.0),
                3.2,
                self.palette.muted,
            );
            self.push(state, Hit::Toggle(index));
        } else {
            self.toggle(ui, state, Hit::Toggle(index), enabled);
        }
        let gear = Rect::new(state.x - 24.0, card.y + (card.h - 18.0) / 2.0, 18.0, 18.0);
        if self.is_focused(Hit::Gear(index)) {
            outline(ui, gear, self.palette.accent, 5.0);
        }
        let color = if self.is_hovered(Hit::Gear(index)) {
            ui.rect(gear.x, gear.y, gear.w, gear.h, self.palette.control, 5.0);
            rgb(TEXT)
        } else {
            self.palette.muted
        };
        sliders_icon(
            ui,
            (gear.x + gear.w / 2.0, gear.y + gear.h / 2.0),
            4.0,
            color,
        );
        self.push(gear, Hit::Gear(index));

        locked
            .filter(|_| hovered)
            .map(|reason| format!("{}: {reason}", info.name))
    }

    fn tooltip(&mut self, ui: &mut Ui, text: &str) {
        let (w, h) = ui.size();
        let lines = wrap(ui, text, 5.5, 150.0);
        let width = lines
            .iter()
            .map(|l| ui.text_width(l, 5.5, Weight::Regular))
            .fold(0.0, f32::max)
            + 12.0;
        let line = ui.line_height(5.5);
        let height = lines.len() as f32 * line + 8.0;
        let s = ui.scale();
        let (cx, cy) = (self.cursor.0 / s, self.cursor.1 / s);
        let x = (cx + 8.0).min(w - width - 4.0);
        let y = (cy + 10.0).min(h - height - 4.0);
        self.palette.panel(ui, Rect::new(x, y, width, height), 5.0);
        for (i, l) in lines.iter().enumerate() {
            ui.text(
                x + 6.0,
                y + 4.0 + i as f32 * line,
                l,
                5.5,
                Weight::Regular,
                rgb(TEXT),
            );
        }
    }

    fn row(&mut self, ui: &mut Ui, rect: Rect, title: &str, detail: &str) {
        ui.rect(rect.x, rect.y, rect.w, rect.h, self.palette.card, 6.0);
        ui.stroke(
            rect.x,
            rect.y,
            rect.w,
            rect.h,
            self.palette.divider,
            6.0,
            0.6,
        );
        ui.text(
            rect.x + 10.0,
            rect.y + 4.0,
            title,
            6.5,
            Weight::SemiBold,
            rgb(TEXT),
        );
        let detail = fit(ui, detail, 5.0, Weight::Regular, rect.w - 120.0);
        ui.text(
            rect.x + 10.0,
            rect.y + 15.0,
            &detail,
            5.0,
            Weight::Regular,
            self.palette.muted,
        );
    }

    fn draw_settings(&mut self, ui: &mut Ui, body: Rect, mods: &Mods) {
        let limited = BUILTIN
            .iter()
            .filter(|m| mods.reason(m.id).is_some())
            .count();
        let server = match limited {
            0 => "This server does not limit any mod.".to_string(),
            1 => "This server turned off 1 mod.".to_string(),
            n => format!("This server turned off {n} mods."),
        };
        let rows: [SettingsRow; 5] = [
            (
                "HUD layout",
                "Move and resize your HUD mods.",
                Some((Hit::EditHud, "Edit")),
            ),
            (
                "Minecraft options",
                "Video, controls, sound and more.",
                Some((Hit::Options, "Open")),
            ),
            (
                "Reset HUD layout",
                "Put every HUD mod back in its first place.",
                Some((Hit::ResetLayout, "Reset")),
            ),
            ("Server rules", &server, None),
            ("HUD editor key", "Right Shift opens the HUD editor.", None),
        ];
        let mut y = body.y;
        for (title, detail, action) in rows {
            let rect = Rect::new(body.x, y, body.w, 28.0);
            self.row(ui, rect, title, detail);
            if let Some((hit, label)) = action {
                let button = Rect::new(rect.x + rect.w - 74.0, rect.y + 5.0, 66.0, 18.0);
                self.button(ui, button, hit, label, false);
            }
            y += 28.0 + GAP;
        }
    }

    fn draw_themes(&mut self, ui: &mut Ui, body: Rect, current: MenuTheme) {
        let columns = if body.w >= 310.0 { 3 } else { 2 };
        let width = (body.w - GAP * (columns - 1) as f32) / columns as f32;
        let rows = MenuTheme::ALL.len().div_ceil(columns);
        let height = ((body.h + GAP) / rows as f32 - GAP).clamp(25.0, 84.0);
        for (index, theme) in MenuTheme::ALL.into_iter().enumerate() {
            let x = body.x + (index % columns) as f32 * (width + GAP);
            let y = body.y + (index / columns) as f32 * (height + GAP);
            let card = Rect::new(x, y, width, height);
            let hit = Hit::Theme(theme);
            let preview = Palette::new(theme);
            preview.panel(ui, card, 6.0);
            if self.is_hovered(hit) {
                ui.rect(x, y, width, height, rgba(TEXT, 0.07), 6.0);
            }
            if current == theme || self.is_focused(hit) {
                ui.stroke(x, y, width, height, preview.accent, 6.0, 1.0);
            }
            let label_y = y + height - 14.0;
            if height >= 39.0 {
                ui.rect(
                    x + 8.0,
                    y + 7.0,
                    width - 16.0,
                    height - 26.0,
                    preview.card,
                    3.0,
                );
                ui.rect(
                    x + 13.0,
                    y + 12.0,
                    (width - 26.0) * 0.58,
                    2.0,
                    preview.muted,
                    1.0,
                );
                ui.rect(
                    x + 13.0,
                    y + 17.0,
                    (width - 26.0) * 0.32,
                    2.0,
                    preview.accent,
                    1.0,
                );
            }
            ui.text(
                x + 8.0,
                label_y,
                theme.name(),
                6.5,
                Weight::SemiBold,
                rgb(TEXT),
            );
            if current == theme {
                let (cx, cy) = (x + width - 11.0, label_y + 4.0);
                ui.line((cx - 3.0, cy), (cx - 1.0, cy + 2.0), 0.9, preview.accent);
                ui.line(
                    (cx - 1.0, cy + 2.0),
                    (cx + 3.0, cy - 2.0),
                    0.9,
                    preview.accent,
                );
            }
            self.push(card, hit);
        }
    }

    fn draw_mod(&mut self, ui: &mut Ui, body: Rect, index: usize, mods: &Mods, frame: &HudFrame) {
        let info = &BUILTIN[index];
        let back = Rect::new(body.x, body.y, 18.0, 18.0);
        if self.is_focused(Hit::Back) {
            outline(ui, back, self.palette.accent, 5.0);
        }
        let fill = if self.is_hovered(Hit::Back) {
            self.palette.control_hover
        } else {
            self.palette.control
        };
        ui.rect(back.x, back.y, back.w, back.h, fill, 5.0);
        chevron_left(ui, (back.x + 8.5, back.y + 9.0), 3.0, rgb(TEXT));
        self.push(back, Hit::Back);
        ui.text(
            body.x + 26.0,
            body.y - 1.0,
            info.name,
            8.0,
            Weight::SemiBold,
            rgb(TEXT),
        );
        let locked = mods.reason(info.id);
        let enabled = locked.is_none() && mods.config.enabled(info.id);
        let detail = fit(ui, info.description, 5.0, Weight::Regular, body.w - 150.0);
        ui.text(
            body.x + 26.0,
            body.y + 11.0,
            &detail,
            5.0,
            Weight::Regular,
            self.palette.muted,
        );

        let state = Rect::new(body.x + body.w - 24.0, body.y + 2.5, 24.0, 13.0);
        let (label, color) = match (locked, enabled) {
            (Some(_), _) => ("Disabled by server", self.palette.muted),
            (None, true) => ("Enabled", self.palette.accent),
            (None, false) => ("Disabled", self.palette.muted),
        };
        let width = ui.text_width(label, 5.5, Weight::SemiBold);
        ui.text(
            state.x - width - 7.0,
            state.y + (state.h - ui.line_height(5.5)) / 2.0,
            label,
            5.5,
            Weight::SemiBold,
            color,
        );
        if locked.is_some() {
            if self.is_focused(Hit::Toggle(index)) {
                outline(ui, state, self.palette.accent, 6.5);
            }
            lock_icon(
                ui,
                (state.x + state.w / 2.0, state.y + state.h / 2.0),
                3.2,
                self.palette.muted,
            );
            self.push(state, Hit::Toggle(index));
        } else {
            self.toggle(ui, state, Hit::Toggle(index), enabled);
        }

        let mut y = body.y + 28.0;
        if let Some(reason) = locked {
            let rect = Rect::new(body.x, y, body.w * 0.56, 20.0);
            ui.rect(
                rect.x,
                rect.y,
                rect.w,
                rect.h,
                self.palette.accent_soft,
                6.0,
            );
            lock_icon(ui, (rect.x + 10.0, rect.y + 10.0), 3.0, self.palette.accent);
            let text = fit(ui, reason, 5.5, Weight::Regular, rect.w - 26.0);
            ui.text(
                rect.x + 20.0,
                rect.y + (rect.h - ui.line_height(5.5)) / 2.0,
                &text,
                5.5,
                Weight::Regular,
                rgb(TEXT),
            );
            y += 20.0 + GAP;
        }

        let column = (body.w * 0.56).floor();
        if info.id == CUSTOM_CROSSHAIR {
            self.draw_crosshair(ui, Rect::new(body.x, y, body.w, body.y + body.h - y), mods);
            return;
        }
        let row_step = 22.0 + GAP;
        let top = y;
        for (slot, def) in info.settings.iter().enumerate() {
            let rect = Rect::new(body.x, y, column, 22.0);
            let inset = (rect.h - 16.0) / 2.0;
            ui.rect(rect.x, rect.y, rect.w, rect.h, self.palette.card, 6.0);
            ui.stroke(
                rect.x,
                rect.y,
                rect.w,
                rect.h,
                self.palette.divider,
                6.0,
                0.6,
            );
            ui.text(
                rect.x + 10.0,
                rect.y + (rect.h - ui.line_height(6.0)) / 2.0,
                def.label,
                6.0,
                Weight::Regular,
                rgb(TEXT),
            );
            let value = setting_text(info, slot, mods);
            let control = Rect::new(rect.x + rect.w - 84.0, rect.y + inset, 80.0, 16.0);
            match def.kind {
                SettingKind::Toggle { .. } => {
                    let on = mods.config.flag(info.id, def.key);
                    let state = Rect::new(
                        control.x + control.w - 28.0,
                        rect.y + (rect.h - 13.0) / 2.0,
                        24.0,
                        13.0,
                    );
                    self.toggle(ui, state, Hit::Setting(index, slot, 1), on);
                }
                SettingKind::Choice { .. } | SettingKind::Range { .. } => {
                    let left = Rect::new(control.x, control.y, 18.0, control.h);
                    let right = Rect::new(control.x + control.w - 18.0, control.y, 18.0, control.h);
                    ui.rect(
                        control.x,
                        control.y,
                        control.w,
                        control.h,
                        self.palette.well,
                        5.0,
                    );
                    for (part, hit, draw) in [
                        (
                            left,
                            Hit::Setting(index, slot, -1),
                            chevron_left as fn(&mut Ui, (f32, f32), f32, Color),
                        ),
                        (right, Hit::Setting(index, slot, 1), chevron_right),
                    ] {
                        if self.is_focused(hit) {
                            outline(ui, part, self.palette.accent, 5.0);
                        }
                        if self.is_hovered(hit) {
                            ui.rect(
                                part.x,
                                part.y,
                                part.w,
                                part.h,
                                self.palette.control_hover,
                                5.0,
                            );
                        }
                        draw(
                            ui,
                            (part.x + part.w / 2.0, part.y + part.h / 2.0),
                            2.6,
                            rgb(TEXT),
                        );
                        self.push(part, hit);
                    }
                    centered_text(ui, control, &value, 5.5, Weight::SemiBold, rgb(TEXT));
                }
            }
            y += row_step;
        }
        let actions = Rect::new(body.x, y, column, 18.0);
        let reset = Rect::new(actions.x, actions.y, 92.0, 18.0);
        self.button(ui, reset, Hit::ResetMod(index), "Reset settings", false);
        if info.hud.is_some() {
            let edit = Rect::new(reset.x + reset.w + 8.0, actions.y, 92.0, 18.0);
            self.button(ui, edit, Hit::EditHud, "Edit position", false);
        }

        let well = Rect::new(
            body.x + column + 12.0,
            top,
            body.w - column - 12.0,
            (body.y + body.h - top).max(80.0),
        );
        ui.rect(well.x, well.y, well.w, well.h, self.palette.well, 8.0);
        ui.stroke(
            well.x,
            well.y,
            well.w,
            well.h,
            self.palette.divider,
            8.0,
            0.6,
        );
        if info.id == mako_mods::ZOOM {
            zoom_controls(ui, well, mods, self.palette);
            return;
        }
        preview(ui, well, info, mods, frame);
        ui.text(
            well.x + 8.0,
            well.y + 5.0,
            "Preview",
            5.0,
            Weight::Regular,
            self.palette.muted,
        );
    }

    fn draw_crosshair(&mut self, ui: &mut Ui, body: Rect, mods: &Mods) {
        let crosshair = Crosshair::from_config(&mods.config);
        let pixels = crosshair.pixels();
        let (pad, side) = (8.0, 112.0);
        let room = (body.h - 2.0 * pad).min(body.w - side - 12.0 - 2.0 * pad);
        let cell = (room / CROSSHAIR_GRID as f32).floor().clamp(2.0, 13.0);
        let extent = CROSSHAIR_GRID as f32 * cell;
        let frame = Rect::new(
            (body.x + (body.w - extent - 2.0 * pad - 12.0 - side) / 2.0).round(),
            body.y,
            extent + 2.0 * pad,
            extent + 2.0 * pad,
        );
        ui.rect(frame.x, frame.y, frame.w, frame.h, self.palette.well, 8.0);
        ui.stroke(
            frame.x,
            frame.y,
            frame.w,
            frame.h,
            self.palette.divider,
            8.0,
            0.6,
        );
        let grid = Rect::new(frame.x + pad, frame.y + pad, extent, extent);
        self.paint_grid = Some(grid);
        let line = (1.0 / ui.scale()).min(0.5);
        for i in 0..=CROSSHAIR_GRID {
            let edge = i as f32 * cell;
            ui.rect(
                grid.x + edge,
                grid.y,
                line,
                extent,
                self.palette.divider,
                0.0,
            );
            ui.rect(
                grid.x,
                grid.y + edge,
                extent,
                line,
                self.palette.divider,
                0.0,
            );
        }
        let center = CROSSHAIR_GRID as f32 / 2.0 * cell;
        ui.rect(
            grid.x + center - 1.0,
            grid.y + center - 1.0,
            2.0,
            2.0,
            self.palette.accent,
            1.0,
        );
        crate::crosshair::draw_pixels(ui, pixels, (grid.x, grid.y), cell);

        let x = frame.x + frame.w + 12.0;
        let preview = Rect::new(x, frame.y, side, 64.0);
        ui.rect(
            preview.x,
            preview.y,
            preview.w,
            preview.h,
            self.palette.well,
            8.0,
        );
        ui.stroke(
            preview.x,
            preview.y,
            preview.w,
            preview.h,
            self.palette.divider,
            8.0,
            0.6,
        );
        ui.text(
            preview.x + 8.0,
            preview.y + 5.0,
            "Preview",
            5.0,
            Weight::Regular,
            self.palette.muted,
        );
        crosshair.draw(
            ui,
            (
                preview.x + preview.w / 2.0,
                preview.y + preview.h / 2.0 + 4.0,
            ),
        );
        let mut y = preview.y + preview.h + 10.0;
        for text in ["Left click paints.", "Right click erases."] {
            ui.text(x, y, text, 5.5, Weight::Regular, self.palette.muted);
            y += 9.0;
        }
        let mut y = (y + 7.0).max(frame.y + frame.h - 36.0 - GAP);
        for (hit, label) in [
            (Hit::ClearCrosshair, "Clear"),
            (Hit::ResetCrosshair, "Reset"),
        ] {
            self.button(ui, Rect::new(x, y, side, 18.0), hit, label, false);
            y += 18.0 + GAP;
        }
    }

    fn draw_editor(&mut self, ui: &mut Ui, view: Viewport, mods: &Mods, frame: &HudFrame) {
        let (w, h) = ui.size();
        let thin = 1.0 / view.gui();
        let editing = HudFrame {
            sample: true,
            ..*frame
        };
        self.editor_layout(view, mods, frame);
        if mods.config.hud_editor.guides
            && let Some(drag) = self.drag
            && let Some(&(_, rect, _)) = self.elements.iter().find(|(id, ..)| *id == drag.id)
        {
            alignment_guides(ui, rect, drag.guides, thin, self.palette.accent);
        }
        let point = self.gui_point(view);
        let hovered = self.drag.map(|d| d.id).or_else(|| {
            self.handle_at(point).map(|(id, ..)| id).or_else(|| {
                self.elements
                    .iter()
                    .rev()
                    .find(|(_, rect, _)| rect.contains(point))
                    .map(|(id, ..)| *id)
            })
        });
        for &(id, rect, scale) in &self.elements {
            let active = hovered == Some(id);
            hud_mods::draw_scaled(ui, id, &mods.config, &editing, rect, scale);
            let edge = if active {
                self.palette.accent
            } else {
                self.palette.border
            };
            let (x0, y0, x1, y1) = (
                rect.x - 1.0,
                rect.y - 1.0,
                rect.x + rect.w + 1.0,
                rect.y + rect.h + 1.0,
            );
            ui.rect(x0, y0, x1 - x0, thin, edge, 0.0);
            ui.rect(x0, y1 - thin, x1 - x0, thin, edge, 0.0);
            ui.rect(x0, y0, thin, y1 - y0, edge, 0.0);
            ui.rect(x1 - thin, y0, thin, y1 - y0, edge, 0.0);
            for corner in Corner::ALL {
                let handle = corner.handle(rect);
                ui.rect(handle.x, handle.y, handle.w, handle.h, edge, 0.5);
            }
            if active && let Some(info) = mako_mods::find(id) {
                let label = format!("{}  {}%", info.name, (scale * 100.0).round());
                let width = ui.text_width(&label, 5.0, Weight::SemiBold) + 8.0;
                let above = if rect.y > 12.0 {
                    rect.y - 11.0
                } else {
                    rect.y + rect.h + 2.0
                };
                ui.rect(rect.x - 1.0, above, width, 9.0, self.palette.selected, 2.0);
                ui.text(
                    rect.x + 3.0,
                    above + 0.75,
                    &label,
                    5.0,
                    Weight::SemiBold,
                    rgb(TEXT),
                );
            }
        }
        if self.elements.is_empty() {
            centered_text(
                ui,
                Rect::new(0.0, h / 2.0 + 10.0, w, 12.0),
                "Turn on a HUD mod in the mod menu to place it here.",
                6.0,
                Weight::Regular,
                rgb(TEXT),
            );
        }
    }

    fn draw_editor_bar(&mut self, ui: &mut Ui, (w, _): (f32, f32), mods: &Mods) {
        let settings = mods.config.hud_editor;
        let width = (w - 12.0).clamp(210.0, 286.0);
        let slot = (width - 10.0) / 5.0;
        let bar = Rect::new(((w - width) / 2.0).round(), 10.0, width, 38.0);
        self.palette.panel(ui, bar, 5.0);
        self.push(bar, Hit::Backdrop);
        for (index, (hit, label, on)) in [
            (Hit::EditorMods, "Mods", false),
            (
                Hit::EditorBlur,
                if settings.blur { "Blur On" } else { "Blur Off" },
                settings.blur,
            ),
            (
                Hit::EditorGuides,
                if settings.guides {
                    "Guides On"
                } else {
                    "Guides Off"
                },
                settings.guides,
            ),
            (
                Hit::EditorSnap,
                if settings.snap { "Snap On" } else { "Snap Off" },
                settings.snap,
            ),
            (Hit::EditorDone, "Done", true),
        ]
        .into_iter()
        .enumerate()
        {
            let button = Rect::new(
                bar.x + 7.0 + index as f32 * slot,
                bar.y + 4.0,
                slot - 4.0,
                18.0,
            );
            self.button(ui, button, hit, label, on);
        }
        centered_text(
            ui,
            Rect::new(bar.x, bar.y + 24.0, bar.w, 11.0),
            "Drag to move. Drag a corner or scroll to resize. Right click to reset.",
            5.5,
            Weight::Regular,
            self.palette.muted,
        );
    }
}

fn alignment_guides(
    ui: &mut Ui,
    rect: Rect,
    (x, y): (Option<f32>, Option<f32>),
    pixel: f32,
    mut color: Color,
) {
    let (w, h) = ui.size();
    let gap = 4.0 * pixel;
    let tick = 6.0 * pixel;
    let bounds = 9.0 * pixel;
    color[3] = 0.9;
    if let Some(x) = x {
        let (start, end) = (rect.y - gap, rect.y + rect.h + gap);
        if start > bounds {
            ui.line((x, bounds), (x, start), pixel, color);
        }
        if end < h - bounds {
            ui.line((x, end), (x, h - bounds), pixel, color);
        }
        for y in [bounds, h - bounds] {
            ui.line((x - tick, y), (x + tick, y), pixel, color);
        }
    }
    if let Some(y) = y {
        let (start, end) = (rect.x - gap, rect.x + rect.w + gap);
        if start > bounds {
            ui.line((bounds, y), (start, y), pixel, color);
        }
        if end < w - bounds {
            ui.line((end, y), (w - bounds, y), pixel, color);
        }
        for x in [bounds, w - bounds] {
            ui.line((x, y - tick), (x, y + tick), pixel, color);
        }
    }
}

fn zoom_controls(ui: &mut Ui, well: Rect, mods: &Mods, palette: Palette) {
    let id = mako_mods::ZOOM;
    let key = mods.config.choice(id, "key");
    let key_name = mako_mods::FREELOOK_KEYS.get(key).copied().unwrap_or("C");
    let (x, width) = (well.x + 12.0, well.w - 24.0);
    search_icon(ui, (x + 8.0, well.y + 19.0), 7.0, rgb(TEXT));
    ui.text(
        x + 22.0,
        well.y + 13.0,
        "Zoom controls",
        6.5,
        Weight::SemiBold,
        rgb(TEXT),
    );
    let scroll = if mods.config.flag(id, "scroll") {
        "Scroll up to zoom in or down to zoom out."
    } else {
        "Scrolling selects hotbar slots."
    };
    let hold = format!("Hold {key_name} to zoom.");
    let conflict =
        mods.active(mako_mods::FREELOOK) && mods.config.choice(mako_mods::FREELOOK, "key") == key;
    let lines = [
        (
            if conflict {
                "This key is used by Freelook."
            } else {
                &hold
            },
            if conflict { palette.accent } else { rgb(TEXT) },
        ),
        (scroll, palette.muted),
        ("Gameplay bindings take priority.", palette.muted),
    ];
    let mut y = well.y + 38.0;
    for (text, color) in lines {
        for line in wrap(ui, text, 5.5, width) {
            ui.text(x, y, &line, 5.5, Weight::Regular, color);
            y += 9.0;
        }
        y += 5.0;
    }
}

fn preview(ui: &mut Ui, well: Rect, info: &ModInfo, mods: &Mods, frame: &HudFrame) {
    let center = (well.x + well.w / 2.0, well.y + well.h / 2.0);
    let sample = HudFrame {
        sample: true,
        ..*frame
    };
    let Some((w, h)) = hud_mods::element_size(info.id, &mods.config, &sample) else {
        return;
    };
    let base = ui.scale();
    let raw = ((well.w - 12.0) / w).min((well.h - 10.0) / h).min(2.5);
    let fit = ((base * raw).floor().max(1.0)) / base;
    let (dw, dh) = (w * fit, h * fit);
    let x = (center.0 - dw / 2.0) * base;
    let y = (center.1 - dh / 2.0) * base;
    ui.set_scale(base * fit);
    hud_mods::paint(
        ui,
        info.id,
        &mods.config,
        &sample,
        (x.round() / (base * fit), y.round() / (base * fit)),
        (w, h),
    );
    ui.set_scale(base);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chat::Translations;
    use crate::font::BitmapFont;
    use crate::hud_mods::{Keys, SprintState};
    use crate::items::ItemIcons;
    use mako_mods::ModConfig;
    use mako_world::Inventory;

    struct Fixture {
        font: BitmapFont,
        items: ItemIcons,
        inventory: Inventory,
        lang: Translations,
    }

    impl Fixture {
        fn new() -> Self {
            Self {
                font: BitmapFont::from_atlas(&[]),
                items: ItemIcons::default(),
                inventory: Inventory::default(),
                lang: Translations::default(),
            }
        }

        fn frame(&self) -> HudFrame<'_> {
            HudFrame {
                font: &self.font,
                items: &self.items,
                inventory: &self.inventory,
                lang: &self.lang,
                fps: 120,
                ping: None,
                item_count: None,
                playtime: 0,
                cps: (0, 0),
                keys: Keys::default(),
                position: Some((1.0, 2.0, 3.0)),
                yaw: 0.0,
                sprint: SprintState::Idle,
                potions: &[],
                sample: false,
            }
        }
    }

    const VIEW: Viewport = Viewport {
        width: 1280,
        height: 720,
        gui_scale: 3,
    };

    fn draw(menu: &mut ModMenu, mods: &Mods, fixture: &Fixture) {
        let mut ui = Ui::new();
        ui.begin(VIEW.width, VIEW.height, 3.0);
        menu.draw(&mut ui, VIEW, mods, &fixture.frame());
        assert_eq!(ui.scale(), 3.0);
    }

    fn center_of(menu: &ModMenu, hit: Hit) -> (f32, f32) {
        let rect = menu
            .hits
            .iter()
            .find(|(_, h)| *h == hit)
            .map(|(r, _)| *r)
            .unwrap_or_else(|| panic!("{hit:?} is not on screen"));
        let s = VIEW.menu_scale();
        ((rect.x + rect.w / 2.0) * s, (rect.y + rect.h / 2.0) * s)
    }

    fn click(menu: &mut ModMenu, mods: &mut Mods, fixture: &Fixture, hit: Hit) -> Outcome {
        let (x, y) = center_of(menu, hit);
        menu.cursor(x, y, VIEW, mods, &fixture.frame());
        let outcome = menu.press(MouseButton::Left, VIEW, mods, &fixture.frame());
        menu.release(MouseButton::Left, mods);
        draw(menu, mods, fixture);
        outcome
    }

    #[test]
    fn menu_opens_the_mod_grid_and_rows_toggle() {
        let fixture = Fixture::new();
        let mut mods = Mods::new(ModConfig::default(), None);
        let mut menu = ModMenu::new();
        menu.open(Page::Mods);
        draw(&mut menu, &mods, &fixture);
        assert_eq!(menu.page, Page::Mods);
        assert_eq!(menu.visible.len(), BUILTIN.len());
        let fps = BUILTIN
            .iter()
            .position(|m| m.id == mako_mods::FPS)
            .unwrap_or(0);
        click(&mut menu, &mut mods, &fixture, Hit::Toggle(fps));
        assert!(mods.active(mako_mods::FPS));
        click(&mut menu, &mut mods, &fixture, Hit::Card(fps));
        assert_eq!(menu.page, Page::Mod(fps));
        click(&mut menu, &mut mods, &fixture, Hit::Setting(fps, 0, 1));
        assert!(!mods.config.flag(mako_mods::FPS, "background"));
        click(&mut menu, &mut mods, &fixture, Hit::Back);
        let outcome = click(&mut menu, &mut mods, &fixture, Hit::Close);
        assert!(outcome.closed && !menu.is_open());
    }

    #[test]
    fn crosshair_paints_continuous_strokes_erases_and_resets() {
        let fixture = Fixture::new();
        let frame = fixture.frame();
        let mut mods = Mods::new(ModConfig::default(), None);
        let mut menu = ModMenu::new();
        let index = BUILTIN
            .iter()
            .position(|info| info.id == CUSTOM_CROSSHAIR)
            .unwrap();
        menu.open(Page::Mods);
        menu.show(Page::Mod(index));
        draw(&mut menu, &mods, &fixture);
        click(&mut menu, &mut mods, &fixture, Hit::ClearCrosshair);
        let grid = menu.paint_grid.unwrap();
        let cell = grid.w / CROSSHAIR_GRID as f32;
        let point = |x: usize, y: usize| {
            (
                (grid.x + (x as f32 + 0.5) * cell) * VIEW.menu_scale(),
                (grid.y + (y as f32 + 0.5) * cell) * VIEW.menu_scale(),
            )
        };
        let (x, y) = point(3, 5);
        menu.cursor(x, y, VIEW, &mut mods, &frame);
        menu.press(MouseButton::Left, VIEW, &mut mods, &frame);
        let (x, y) = point(9, 5);
        menu.cursor(x, y, VIEW, &mut mods, &frame);
        menu.release(MouseButton::Left, &mut mods);
        let pixels = mods.config.crosshair_pixels().unwrap();
        assert!((3..=9).all(|x| pixels.is_set(x, 5)));
        assert!(!pixels.is_set(2, 5));

        menu.press(MouseButton::Right, VIEW, &mut mods, &frame);
        menu.release(MouseButton::Right, &mut mods);
        assert!(!mods.config.crosshair_pixels().unwrap().is_set(9, 5));
        click(&mut menu, &mut mods, &fixture, Hit::ResetCrosshair);
        assert_eq!(
            mods.config.crosshair_pixels(),
            Some(CrosshairPixels::default())
        );
    }

    #[test]
    fn search_and_filters_narrow_the_grid() {
        let fixture = Fixture::new();
        let mut mods = Mods::new(ModConfig::default(), None);
        let mut menu = ModMenu::new();
        menu.open(Page::Mods);
        menu.show(Page::Mods);
        for c in ["f", "r", "e", "e"] {
            menu.key(KeyCode::KeyA, Some(c), false, &mut mods);
        }
        draw(&mut menu, &mods, &fixture);
        assert_eq!(menu.visible.len(), 1);
        menu.key(KeyCode::Escape, None, false, &mut mods);
        assert!(menu.search.is_empty() && menu.page == Page::Mods);
        draw(&mut menu, &mods, &fixture);
        click(&mut menu, &mut mods, &fixture, Hit::Filter(2));
        assert!(
            menu.visible
                .iter()
                .all(|&i| BUILTIN[i].category == Category::Visual)
        );
        click(&mut menu, &mut mods, &fixture, Hit::Filter(3));
        assert!(menu.visible.is_empty());
    }

    #[test]
    fn server_locked_mods_stay_visible_and_cannot_be_enabled() {
        let fixture = Fixture::new();
        let mut mods = Mods::new(ModConfig::default(), None);
        mods.receive(
            mako_mods::control::CHANNEL,
            br#"{"v":1,"type":"disable","mods":[{"id":"freelook","reason":"Not on this server."}]}"#,
        );
        let mut menu = ModMenu::new();
        menu.open(Page::Mods);
        menu.show(Page::Mods);
        draw(&mut menu, &mods, &fixture);
        let freelook = BUILTIN
            .iter()
            .position(|m| m.id == mako_mods::FREELOOK)
            .unwrap_or(0);
        assert!(menu.visible.contains(&freelook));
        let outcome = click(&mut menu, &mut mods, &fixture, Hit::Toggle(freelook));
        assert!(!outcome.click);
        assert!(!mods.config.enabled(mako_mods::FREELOOK));
        click(&mut menu, &mut mods, &fixture, Hit::Filter(3));
        assert_eq!(menu.visible, vec![freelook]);
    }

    #[test]
    fn keyboard_moves_focus_and_toggles() {
        let fixture = Fixture::new();
        let mut mods = Mods::new(ModConfig::default(), None);
        let mut menu = ModMenu::new();
        menu.open(Page::Mods);
        draw(&mut menu, &mods, &fixture);
        menu.key(KeyCode::ArrowRight, None, false, &mut mods);
        menu.key(KeyCode::ArrowRight, None, false, &mut mods);
        draw(&mut menu, &mods, &fixture);
        menu.key(KeyCode::Enter, None, false, &mut mods);
        assert!(mods.config.enabled(BUILTIN[0].id));
        draw(&mut menu, &mods, &fixture);
        menu.key(KeyCode::Enter, None, true, &mut mods);
        assert_eq!(menu.page, Page::Mod(0));
        menu.key(KeyCode::Escape, None, false, &mut mods);
        assert_eq!(menu.page, Page::Mods);
        let outcome = menu.key(KeyCode::Escape, None, false, &mut mods);
        assert!(outcome.closed);
    }

    #[test]
    fn zoom_menu_updates_and_resets_the_camera_settings() {
        let fixture = Fixture::new();
        let mut mods = Mods::new(ModConfig::default(), None);
        let mut menu = ModMenu::new();
        let index = BUILTIN
            .iter()
            .position(|info| info.id == mako_mods::ZOOM)
            .unwrap();
        let info = &BUILTIN[index];
        let (fov, _) = info.setting("fov_percent").unwrap();
        let (smooth, _) = info.setting("smooth").unwrap();
        menu.open(Page::Mods);
        menu.show(Page::Mod(index));
        draw(&mut menu, &mods, &fixture);
        assert!(click(&mut menu, &mut mods, &fixture, Hit::Toggle(index)).click);
        assert!(click(&mut menu, &mut mods, &fixture, Hit::Setting(index, fov, -1)).click);
        assert_eq!(setting_text(info, fov, &mods), "30%");
        assert!(
            click(
                &mut menu,
                &mut mods,
                &fixture,
                Hit::Setting(index, smooth, 1)
            )
            .click
        );
        mods.zoom.set_held(true);
        assert_eq!(mods.zoom.apply_fov(1.0, 0.0), 0.3);

        assert!(click(&mut menu, &mut mods, &fixture, Hit::ResetMod(index)).click);
        assert!(mods.active(mako_mods::ZOOM));
        assert_eq!(mods.zoom.apply_fov(1.0, 0.0), 1.0);
        assert_eq!(setting_text(info, fov, &mods), "35%");
    }

    #[test]
    fn hud_editor_drags_scales_and_resets() {
        let fixture = Fixture::new();
        let mut mods = Mods::new(ModConfig::default(), None);
        mods.toggle(mako_mods::ITEM_COUNTER);
        let mut menu = ModMenu::new();
        menu.open(Page::HudEditor);
        draw(&mut menu, &mods, &fixture);
        let frame = fixture.frame();
        let (_, rect, _) = menu.elements[0];
        let g = VIEW.gui();
        let start = ((rect.x + 2.0) * g, (rect.y + 2.0) * g);
        menu.cursor(start.0, start.1, VIEW, &mut mods, &frame);
        menu.press(MouseButton::Left, VIEW, &mut mods, &frame);
        menu.cursor(start.0 - 300.0, start.1 + 150.0, VIEW, &mut mods, &frame);
        menu.release(MouseButton::Left, &mut mods);
        let moved = mods
            .config
            .placement(mako_mods::ITEM_COUNTER)
            .unwrap_or(Placement {
                x: 0.0,
                y: 0.0,
                scale: 1.0,
            });
        assert!(moved.x < 0.9 && moved.y > 0.2, "{moved:?}");
        menu.wheel(1, VIEW, &mut mods, &frame);
        let bigger = mods
            .config
            .placement(mako_mods::ITEM_COUNTER)
            .map(|p| p.scale);
        assert!(bigger.is_some_and(|s| s > 1.0), "{bigger:?}");
        menu.press(MouseButton::Right, VIEW, &mut mods, &frame);
        assert_eq!(
            mods.config.placement(mako_mods::ITEM_COUNTER).map(|p| p.x),
            Some(1.0)
        );
        draw(&mut menu, &mods, &fixture);
        click(&mut menu, &mut mods, &fixture, Hit::EditorMods);
        assert_eq!(menu.page, Page::Mods);
        click(&mut menu, &mut mods, &fixture, Hit::EditHud);
        assert!(click(&mut menu, &mut mods, &fixture, Hit::EditorDone).closed);
    }

    #[test]
    fn hud_editor_snaps_to_center_until_turned_off() {
        let fixture = Fixture::new();
        let frame = fixture.frame();
        let mut mods = Mods::new(ModConfig::default(), None);
        mods.toggle(mako_mods::ITEM_COUNTER);
        let mut menu = ModMenu::new();
        menu.open(Page::HudEditor);
        draw(&mut menu, &mods, &fixture);
        let (_, rect, _) = menu.elements[0];
        let gui = VIEW.gui();
        let center = (VIEW.width as f32 / 2.0, VIEW.height as f32 / 2.0);
        menu.cursor(
            (rect.x + rect.w / 2.0) * gui,
            (rect.y + rect.h / 2.0) * gui,
            VIEW,
            &mut mods,
            &frame,
        );
        menu.press(MouseButton::Left, VIEW, &mut mods, &frame);
        menu.cursor(center.0 + 5.0, center.1 - 5.0, VIEW, &mut mods, &frame);
        assert_eq!(
            menu.drag.unwrap().guides,
            (Some(center.0 / gui), Some(center.1 / gui))
        );
        menu.release(MouseButton::Left, &mut mods);
        menu.wheel(1, VIEW, &mut mods, &frame);
        let id = mako_mods::ITEM_COUNTER;
        let placement = mods.config.placement(id).unwrap();
        assert_eq!((placement.x, placement.y), (0.5, 0.5));
        assert!(placement.scale > 1.0);
        let resized = hud_mods::element_rect(placement, (39.0, 16.0), (501.0, 303.0));
        assert!((resized.x + resized.w / 2.0 - 250.5).abs() < 0.001);
        assert!((resized.y + resized.h / 2.0 - 151.5).abs() < 0.001);

        click(&mut menu, &mut mods, &fixture, Hit::EditorSnap);
        menu.cursor(center.0, center.1, VIEW, &mut mods, &frame);
        menu.press(MouseButton::Left, VIEW, &mut mods, &frame);
        menu.cursor(center.0 + 5.0, center.1 - 5.0, VIEW, &mut mods, &frame);
        menu.release(MouseButton::Left, &mut mods);
        let placement = mods.config.placement(id).unwrap();
        assert!(placement.x > 0.5 && placement.y < 0.5);
    }

    #[test]
    fn themes_apply_from_the_title_picker() {
        let fixture = Fixture::new();
        let mut mods = Mods::new(ModConfig::default(), None);
        let mut menu = ModMenu::new();
        menu.open_themes();
        draw(&mut menu, &mods, &fixture);
        click(
            &mut menu,
            &mut mods,
            &fixture,
            Hit::Theme(MenuTheme::Sakura),
        );
        assert_eq!(mods.config.menu_theme, MenuTheme::Sakura);
        assert!(menu.key(KeyCode::Escape, None, false, &mut mods).closed);
    }

    #[test]
    fn corner_handles_resize_past_double_size_and_keep_the_far_corner() {
        let fixture = Fixture::new();
        let frame = fixture.frame();
        let mut mods = Mods::new(ModConfig::default(), None);
        mods.toggle(mako_mods::FPS);
        let mut menu = ModMenu::new();
        menu.open(Page::HudEditor);
        draw(&mut menu, &mods, &fixture);
        let g = VIEW.gui();
        let (_, rect, scale) = menu.elements[0];
        assert_eq!(scale, 1.0);
        let (hx, hy) = Corner::BottomRight.point(rect);
        menu.cursor(hx * g, hy * g, VIEW, &mut mods, &frame);
        menu.press(MouseButton::Left, VIEW, &mut mods, &frame);
        menu.cursor(
            (rect.x + rect.w * 2.6) * g,
            (rect.y + rect.h * 2.6) * g,
            VIEW,
            &mut mods,
            &frame,
        );
        menu.release(MouseButton::Left, &mut mods);
        draw(&mut menu, &mods, &fixture);
        let (_, bigger, scale) = menu.elements[0];
        assert!(scale > 2.0 && scale <= Placement::MAX_SCALE, "{scale}");
        assert_eq!((bigger.x, bigger.y), (rect.x, rect.y));
        let saved = mods.config.placement(mako_mods::FPS).map(|p| p.scale);
        assert!(saved.is_some_and(|s| (s - scale).abs() < 1e-4), "{saved:?}");

        let (hx, hy) = Corner::BottomRight.point(bigger);
        menu.cursor(hx * g, hy * g, VIEW, &mut mods, &frame);
        menu.press(MouseButton::Left, VIEW, &mut mods, &frame);
        menu.cursor(rect.x * g, rect.y * g, VIEW, &mut mods, &frame);
        menu.release(MouseButton::Left, &mut mods);
        draw(&mut menu, &mods, &fixture);
        let (_, _, smallest) = menu.elements[0];
        assert_eq!(smallest, scale_bounds(g).0);
    }
}
