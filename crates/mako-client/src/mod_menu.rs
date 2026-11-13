use std::f32::consts::{PI, TAU};

use mako_mods::{BUILTIN, Category, ModInfo, Placement, SettingKind, SettingValue};
use mako_render::{Color, Ui, Weight, rgb, rgba};
use winit::event::MouseButton;
use winit::keyboard::KeyCode;

use crate::hud_mods::{self, HudFrame};
use crate::mods::Mods;
use crate::widgets::Rect;

const MENU_HEIGHT: f32 = 360.0;
const BG: u32 = 0x07090d;
const PANEL: u32 = 0x0f1217;
const PANEL_2: u32 = 0x151a21;
const CARD_HOVER: u32 = 0x1a2029;
const WELL: u32 = 0x0b0e12;
const NEUTRAL: u32 = 0x232a35;
const NEUTRAL_HOVER: u32 = 0x2b3340;
const TEXT: u32 = 0xeef4fa;
const MUTED: u32 = 0x8a97a8;
const ACCENT: u32 = 0x0772fe;
const ACCENT_HOVER: u32 = 0x2b88ff;
const LIGHT_BLUE: u32 = 0x6fb2ff;
const DANGER: u32 = 0xe5484d;
const MAX_SEARCH_CHARS: usize = 32;
const CARD_MIN_W: f32 = 128.0;
const CARD_H: f32 = 108.0;
const GAP: f32 = 8.0;
const HANDLE: f32 = 4.0;
const SNAP: f32 = 3.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Hub,
    Mods,
    Settings,
    Mod(usize),
    HudEditor,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Filter {
    All,
    New,
    Category(Category),
    Server,
}

const FILTERS: [(Filter, &str); 6] = [
    (Filter::All, "All"),
    (Filter::New, "New"),
    (Filter::Category(Category::PvpHud), "PvP HUD"),
    (Filter::Category(Category::Visual), "Visual"),
    (Filter::Category(Category::Performance), "Performance"),
    (Filter::Server, "Server"),
];

#[derive(Debug, Clone, Copy, PartialEq)]
enum Hit {
    Backdrop,
    Close,
    TabMods,
    TabSettings,
    EditHud,
    Filter(usize),
    Search,
    Toggle(usize),
    Gear(usize),
    Card(usize),
    HubMods,
    HubCosmetics,
    HubSettings,
    Back,
    Setting(usize, usize, i8),
    ResetMod(usize),
    Options,
    ResetLayout,
    EditorDone,
}

impl Hit {
    fn focusable(self) -> bool {
        matches!(
            self,
            Self::Toggle(_)
                | Self::Gear(_)
                | Self::HubMods
                | Self::EditHud
                | Self::HubSettings
                | Self::Back
                | Self::Setting(..)
                | Self::ResetMod(_)
                | Self::Options
                | Self::ResetLayout
                | Self::EditorDone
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
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Guide {
    Vertical(f32),
    Horizontal(f32),
}

fn scale_bounds(base: f32) -> (f32, f32) {
    (
        (Placement::MIN_SCALE * base).ceil() / base,
        (Placement::MAX_SCALE * base).floor() / base,
    )
}

fn snap_axis(start: f32, size: f32, targets: &[f32]) -> (f32, Option<f32>) {
    let mut best: Option<(f32, f32, f32)> = None;
    for offset in [0.0, size / 2.0, size] {
        for &target in targets {
            let distance = (start + offset - target).abs();
            if distance <= SNAP && best.is_none_or(|(d, ..)| distance < d) {
                best = Some((distance, target - offset, target));
            }
        }
    }
    match best {
        Some((_, snapped, target)) => (snapped, Some(target)),
        None => (start, None),
    }
}

pub struct ModMenu {
    open: bool,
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
    drag: Option<Drag>,
    guides: Vec<Guide>,
    elements: Vec<(&'static str, Rect, f32)>,
}

fn matches(info: &ModInfo, filter: Filter, search: &str, mods: &Mods) -> bool {
    let wanted = match filter {
        Filter::All => true,
        Filter::New => info.new,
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

fn panel(ui: &mut Ui, rect: Rect, fill: Color, radius: f32) {
    ui.rect(
        rect.x - 1.0,
        rect.y - 1.0,
        rect.w + 2.0,
        rect.h + 2.0,
        rgba(0xffffff, 0.07),
        radius + 1.0,
    );
    ui.rect(rect.x, rect.y, rect.w, rect.h, fill, radius);
}

fn outline(ui: &mut Ui, rect: Rect, color: Color, radius: f32) {
    ui.rect(
        rect.x - 1.5,
        rect.y - 1.5,
        rect.w + 3.0,
        rect.h + 3.0,
        color,
        radius + 1.5,
    );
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

fn gear_icon(ui: &mut Ui, center: (f32, f32), r: f32, color: Color) {
    for i in 0..8 {
        let a = i as f32 * TAU / 8.0;
        ui.line(
            (center.0 + a.cos() * r * 0.5, center.1 + a.sin() * r * 0.5),
            (center.0 + a.cos() * r, center.1 + a.sin() * r),
            r * 0.42,
            color,
        );
    }
    ring(ui, center, r * 0.5, r * 0.36, 0.0, TAU, color);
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

fn grid_icon(ui: &mut Ui, (cx, cy): (f32, f32), r: f32, color: Color) {
    let s = r * 0.85;
    for (dx, dy) in [(-1.0, -1.0), (0.15, -1.0), (-1.0, 0.15), (0.15, 0.15)] {
        ui.rect(cx + dx * r, cy + dy * r, s, s, color, 1.2);
    }
}

fn sparkle_icon(ui: &mut Ui, (cx, cy): (f32, f32), r: f32, color: Color) {
    let points = [
        (cx, cy - r),
        (cx + r * 0.7, cy),
        (cx, cy + r),
        (cx - r * 0.7, cy),
    ];
    for i in 0..4 {
        ui.line(points[i], points[(i + 1) % 4], 1.2, color);
    }
    ui.rect(cx - 1.0, cy - 1.0, 2.0, 2.0, color, 1.0);
}

fn eye_icon(ui: &mut Ui, (cx, cy): (f32, f32), r: f32, color: Color) {
    let span = 0.9f32;
    ring(
        ui,
        (cx, cy + r * 0.95),
        r * 1.35,
        1.3,
        -PI / 2.0 - span,
        -PI / 2.0 + span,
        color,
    );
    ring(
        ui,
        (cx, cy - r * 0.95),
        r * 1.35,
        1.3,
        PI / 2.0 - span,
        PI / 2.0 + span,
        color,
    );
    ui.rect(
        cx - r * 0.38,
        cy - r * 0.38,
        r * 0.76,
        r * 0.76,
        color,
        r * 0.38,
    );
}

fn wordmark(ui: &mut Ui, x: f32, y: f32, size: f32) -> f32 {
    let spacing = size * 0.12;
    let mut pen = x;
    for (word, color, weight) in [
        ("MAKO", TEXT, Weight::SemiBold),
        ("CLIENT", LIGHT_BLUE, Weight::Regular),
    ] {
        for c in word.chars() {
            let mut buf = [0u8; 4];
            let s = c.encode_utf8(&mut buf);
            pen += ui.text(pen, y, s, size, weight, rgb(color)) + spacing;
        }
        pen += size * 0.35;
    }
    pen - x
}

fn wordmark_width(ui: &mut Ui, size: f32) -> f32 {
    let spacing = size * 0.12;
    let mut width = 0.0;
    for (word, weight) in [("MAKO", Weight::SemiBold), ("CLIENT", Weight::Regular)] {
        for c in word.chars() {
            let mut buf = [0u8; 4];
            width += ui.text_width(c.encode_utf8(&mut buf), size, weight) + spacing;
        }
        width += size * 0.35;
    }
    width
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
        (SettingKind::Range { .. }, Some(SettingValue::Number(v))) => format!("{v:.1}"),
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
            page: Page::Hub,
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
            drag: None,
            guides: Vec::new(),
            elements: Vec::new(),
        }
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    pub fn editing_hud(&self) -> bool {
        self.open && self.page == Page::HudEditor
    }

    pub fn open(&mut self) {
        self.open = true;
        self.show(Page::Hub);
    }

    pub fn show(&mut self, page: Page) {
        self.page = page;
        self.focus = None;
        self.drag = None;
        self.guides.clear();
        self.hits.clear();
        self.hovered = None;
    }

    pub fn close(&mut self) {
        self.open = false;
        self.drag = None;
        self.guides.clear();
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
        let Some(drag) = self.drag else {
            return;
        };
        let screen = view.gui_size();
        self.editor_layout(view, mods, frame);
        let Some(&(_, rect, scale)) = self.elements.iter().find(|(id, ..)| *id == drag.id) else {
            return;
        };
        let (gx, gy) = self.gui_point(view);
        let placement = match drag.kind {
            DragKind::Move { grab } => {
                let top_left = self.snap_move(drag.id, (gx - grab.0, gy - grab.1), rect, screen);
                hud_mods::placement_at(top_left, rect, screen, scale)
            }
            DragKind::Resize {
                corner,
                anchor,
                unit,
            } => {
                self.guides.clear();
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
                hud_mods::placement_at((x, y), Rect::new(x, y, w, h), screen, next)
            }
        };
        mods.config.set_placement(drag.id, Some(placement));
    }

    fn snap_move(
        &mut self,
        id: &str,
        (x, y): (f32, f32),
        rect: Rect,
        (sw, sh): (f32, f32),
    ) -> (f32, f32) {
        self.guides.clear();
        let mut xs = vec![hud_mods::MARGIN, (sw / 2.0).floor(), sw - hud_mods::MARGIN];
        let mut ys = vec![hud_mods::MARGIN, (sh / 2.0).floor(), sh - hud_mods::MARGIN];
        for (_, other, _) in self.elements.iter().filter(|(other, ..)| *other != id) {
            xs.extend([other.x, other.x + other.w / 2.0, other.x + other.w]);
            ys.extend([other.y, other.y + other.h / 2.0, other.y + other.h]);
        }
        let (x, vertical) = snap_axis(x, rect.w, &xs);
        let (y, horizontal) = snap_axis(y, rect.h, &ys);
        self.guides.extend(vertical.map(Guide::Vertical));
        self.guides.extend(horizontal.map(Guide::Horizontal));
        (x, y)
    }

    fn handle_at(&self, point: (f32, f32)) -> Option<(&'static str, Rect, Corner)> {
        self.elements.iter().rev().find_map(|&(id, rect, _)| {
            Corner::ALL
                .into_iter()
                .find(|corner| corner.handle(rect).contains(point))
                .map(|corner| (id, rect, corner))
        })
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

    pub fn press(
        &mut self,
        button: MouseButton,
        view: Viewport,
        mods: &mut Mods,
        frame: &HudFrame,
    ) -> Outcome {
        let hit = self.hit_at(self.menu_point(view));
        if self.page == Page::HudEditor && hit.is_none() {
            let point = self.gui_point(view);
            let handle = self.handle_at(point);
            if button == MouseButton::Left
                && let Some((id, rect, corner)) = handle
                && let Some(&(.., scale)) = self.elements.iter().find(|(e, ..)| *e == id)
            {
                self.drag = Some(Drag {
                    id,
                    kind: DragKind::Resize {
                        corner,
                        anchor: corner.opposite(rect),
                        unit: (rect.w / scale, rect.h / scale),
                    },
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
        if button == MouseButton::Left && self.drag.take().is_some() {
            self.guides.clear();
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
                let Some((id, rect, scale)) = self.element_at(view, mods, frame) else {
                    return;
                };
                let base = view.gui();
                let pixels = (scale * base).round() + notches.signum() as f32;
                let (min, max) = scale_bounds(base);
                let next = (pixels / base).clamp(min, max);
                if (next - scale).abs() < f32::EPSILON {
                    return;
                }
                let resized =
                    Rect::new(rect.x, rect.y, rect.w / scale * next, rect.h / scale * next);
                let placement =
                    hud_mods::placement_at((rect.x, rect.y), resized, view.gui_size(), next);
                mods.config.set_placement(id, Some(placement));
                mods.save();
            }
            _ => {}
        }
    }

    fn back(&mut self) -> Outcome {
        match self.page {
            Page::Hub => {
                self.close();
                return Outcome {
                    closed: true,
                    ..Outcome::default()
                };
            }
            Page::Mod(_) => self.show(Page::Mods),
            Page::Mods if !self.search.is_empty() => {
                self.search.clear();
                self.first_row = 0;
            }
            Page::Mods | Page::Settings | Page::HudEditor => self.show(Page::Hub),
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
            Hit::Backdrop | Hit::Search | Hit::Card(_) => outcome.click = false,
            Hit::Close => {
                self.close();
                outcome.closed = true;
            }
            Hit::HubMods | Hit::TabMods => self.show(Page::Mods),
            Hit::HubSettings | Hit::TabSettings => self.show(Page::Settings),
            Hit::HubCosmetics => outcome.click = false,
            Hit::EditHud => self.show(Page::HudEditor),
            Hit::EditorDone => self.show(Page::Hub),
            Hit::Back => self.show(Page::Mods),
            Hit::Filter(i) => {
                self.filter = i;
                self.first_row = 0;
            }
            Hit::Toggle(i) => {
                outcome.click = mods.toggle(BUILTIN[i].id);
            }
            Hit::Gear(i) => self.show(Page::Mod(i)),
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
                mods.config.reset(BUILTIN[i].id);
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
            outline(ui, rect, rgb(ACCENT_HOVER), 4.0);
        }
        let fill = match (primary, hovered) {
            (true, false) => ACCENT,
            (true, true) => ACCENT_HOVER,
            (false, false) => NEUTRAL,
            (false, true) => NEUTRAL_HOVER,
        };
        ui.rect(rect.x, rect.y, rect.w, rect.h, rgb(fill), 4.0);
        centered_text(ui, rect, label, 5.5, Weight::SemiBold, rgb(TEXT));
        self.push(rect, hit);
    }

    pub fn draw(&mut self, ui: &mut Ui, view: Viewport, mods: &Mods, frame: &HudFrame) {
        if !self.open {
            return;
        }
        let base = ui.scale();
        let menu = view.menu_scale();
        self.hovered = if self.drag.is_some() {
            None
        } else {
            self.hit_at(self.menu_point(view))
        };
        let previous_focus = self.focus_hit();
        self.hits.clear();
        if self.page == Page::HudEditor {
            ui.set_scale(view.gui());
            self.draw_editor(ui, view, mods, frame);
        }
        ui.set_scale(menu);
        let size = ui.size();
        match self.page {
            Page::Hub => self.draw_hub(ui, size),
            Page::HudEditor => self.draw_editor_bar(ui, size),
            Page::Mods | Page::Settings | Page::Mod(_) => self.draw_panel(ui, size, mods, frame),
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

    fn draw_hub(&mut self, ui: &mut Ui, (w, h): (f32, f32)) {
        ui.rect(0.0, 0.0, w, h, rgba(BG, 0.55), 0.0);
        self.push(Rect::new(0.0, 0.0, w, h), Hit::Backdrop);
        let (cx, cy) = (w / 2.0, h / 2.0);
        let size = 18.0;
        let mark = wordmark_width(ui, size);
        wordmark(ui, cx - mark / 2.0, cy - 78.0, size);

        let mods = Rect::new(cx - 90.0, cy - 30.0, 180.0, 34.0);
        let hovered = self.is_hovered(Hit::HubMods);
        if self.is_focused(Hit::HubMods) {
            outline(ui, mods, rgb(ACCENT_HOVER), 6.0);
        }
        ui.rect(
            mods.x,
            mods.y,
            mods.w,
            mods.h,
            rgb(if hovered { ACCENT_HOVER } else { ACCENT }),
            6.0,
        );
        let label_w = ui.text_width("Mods", 9.0, Weight::SemiBold);
        let start = cx - (label_w + 14.0) / 2.0;
        grid_icon(ui, (start + 4.0, mods.y + mods.h / 2.0), 4.0, rgb(TEXT));
        ui.text(
            start + 14.0,
            mods.y + (mods.h - ui.line_height(9.0)) / 2.0,
            "Mods",
            9.0,
            Weight::SemiBold,
            rgb(TEXT),
        );
        self.push(mods, Hit::HubMods);

        let quick = [
            (Hit::EditHud, "HUD editor", true),
            (Hit::HubCosmetics, "Cosmetics", false),
            (Hit::HubSettings, "Settings", true),
        ];
        for (i, (hit, label, enabled)) in quick.into_iter().enumerate() {
            let rect = Rect::new(cx - 90.0 + i as f32 * 62.0, cy + 12.0, 56.0, 46.0);
            let hovered = enabled && self.is_hovered(hit);
            if self.is_focused(hit) {
                outline(ui, rect, rgb(ACCENT_HOVER), 6.0);
            }
            panel(
                ui,
                rect,
                rgba(if hovered { CARD_HOVER } else { PANEL }, 0.94),
                6.0,
            );
            let color = if enabled { rgb(TEXT) } else { rgba(MUTED, 0.6) };
            let icon = (rect.x + rect.w / 2.0, rect.y + 17.0);
            match hit {
                Hit::EditHud => layout_icon(ui, icon, 6.0, color),
                Hit::HubCosmetics => sparkle_icon(ui, icon, 6.5, color),
                _ => gear_icon(ui, icon, 6.5, color),
            }
            let text = if enabled { label } else { "Soon" };
            centered_text(
                ui,
                Rect::new(rect.x, rect.y + 28.0, rect.w, 14.0),
                text,
                5.0,
                Weight::Regular,
                if enabled {
                    rgb(MUTED)
                } else {
                    rgba(MUTED, 0.6)
                },
            );
            self.push(rect, hit);
        }
        centered_text(
            ui,
            Rect::new(0.0, cy + 70.0, w, 10.0),
            "Right Shift closes this menu",
            5.0,
            Weight::Regular,
            rgba(MUTED, 0.8),
        );
    }

    fn draw_panel(&mut self, ui: &mut Ui, (w, h): (f32, f32), mods: &Mods, frame: &HudFrame) {
        ui.rect(0.0, 0.0, w, h, rgba(BG, 0.6), 0.0);
        self.push(Rect::new(0.0, 0.0, w, h), Hit::Backdrop);
        let pw = (w - 40.0).clamp(200.0, 620.0);
        let ph = (h - 40.0).clamp(160.0, 320.0);
        let p = Rect::new(((w - pw) / 2.0).round(), ((h - ph) / 2.0).round(), pw, ph);
        panel(ui, p, rgba(PANEL, 0.97), 8.0);
        self.push(p, Hit::Card(usize::MAX));

        let top = p.y + 12.0;
        let brand = wordmark(ui, p.x + 16.0, top + 2.0, 7.0);
        let mut x = p.x + 16.0 + brand + 14.0;
        for (hit, label, active) in [
            (
                Hit::TabMods,
                "Mods",
                matches!(self.page, Page::Mods | Page::Mod(_)),
            ),
            (Hit::TabSettings, "Settings", self.page == Page::Settings),
        ] {
            let width = ui.text_width(label, 7.0, Weight::SemiBold);
            let rect = Rect::new(x - 4.0, top, width + 8.0, 16.0);
            let color = if active || self.is_hovered(hit) {
                rgb(TEXT)
            } else {
                rgb(MUTED)
            };
            if active {
                for (dx, dy) in [(-0.6, 0.0), (0.6, 0.0), (0.0, -0.6), (0.0, 0.6)] {
                    ui.text(
                        x + dx,
                        top + 1.0 + dy,
                        label,
                        7.0,
                        Weight::SemiBold,
                        rgba(ACCENT_HOVER, 0.3),
                    );
                }
            }
            ui.text(x, top + 1.0, label, 7.0, Weight::SemiBold, color);
            self.push(rect, hit);
            x += width + 18.0;
        }

        let close = Rect::new(p.x + p.w - 32.0, top - 2.0, 20.0, 20.0);
        if self.is_hovered(Hit::Close) {
            ui.rect(close.x, close.y, close.w, close.h, rgba(DANGER, 0.18), 4.0);
        }
        let color = if self.is_hovered(Hit::Close) {
            rgb(DANGER)
        } else {
            rgb(MUTED)
        };
        close_icon(ui, (close.x + 10.0, close.y + 10.0), 3.5, color);
        self.push(close, Hit::Close);

        let body = Rect::new(p.x + 16.0, p.y + 44.0, p.w - 32.0, p.h - 56.0);
        match self.page {
            Page::Mods => self.draw_mods(ui, body, mods, frame),
            Page::Settings => self.draw_settings(ui, body, mods),
            Page::Mod(i) => self.draw_mod(ui, body, i, mods, frame),
            _ => {}
        }
        let label = "Edit HUD";
        let width = ui.text_width(label, 5.5, Weight::SemiBold) + 22.0;
        let edit = Rect::new(close.x - width - 8.0, top - 1.0, width, 18.0);
        let hovered = self.is_hovered(Hit::EditHud);
        if self.is_focused(Hit::EditHud) {
            outline(ui, edit, rgb(ACCENT_HOVER), 4.0);
        }
        ui.rect(
            edit.x,
            edit.y,
            edit.w,
            edit.h,
            rgb(if hovered { NEUTRAL_HOVER } else { NEUTRAL }),
            4.0,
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

    fn draw_mods(&mut self, ui: &mut Ui, body: Rect, mods: &Mods, frame: &HudFrame) {
        let mut x = body.x;
        for (i, (_, label)) in FILTERS.iter().enumerate() {
            let active = self.filter == i;
            let weight = if active {
                Weight::SemiBold
            } else {
                Weight::Regular
            };
            let width = ui.text_width(label, 6.0, weight);
            let rect = Rect::new(x - 3.0, body.y, width + 6.0, 18.0);
            let color = if active {
                rgb(TEXT)
            } else if self.is_hovered(Hit::Filter(i)) {
                rgb(0xc4ccd6)
            } else {
                rgb(MUTED)
            };
            ui.text(x, body.y + 3.0, label, 6.0, weight, color);
            self.push(rect, Hit::Filter(i));
            x += width + 14.0;
        }

        let search = Rect::new(body.x + body.w - 150.0, body.y - 1.0, 150.0, 20.0);
        ui.rect(search.x, search.y, search.w, search.h, rgb(PANEL_2), 5.0);
        search_icon(ui, (search.x + 10.0, search.y + 9.0), 3.0, rgb(MUTED));
        let ty = search.y + (search.h - ui.line_height(5.5)) / 2.0;
        if self.search.is_empty() {
            ui.text(
                search.x + 20.0,
                ty,
                "Search mods",
                5.5,
                Weight::Regular,
                rgb(MUTED),
            );
        } else {
            let shown = fit(ui, &self.search, 5.5, Weight::Regular, search.w - 28.0);
            let tw = ui.text(search.x + 20.0, ty, &shown, 5.5, Weight::Regular, rgb(TEXT));
            ui.rect(
                search.x + 21.0 + tw,
                search.y + 5.0,
                0.8,
                10.0,
                rgb(ACCENT_HOVER),
                0.0,
            );
        }
        self.push(search, Hit::Search);

        let grid = Rect::new(body.x, body.y + 30.0, body.w, body.h - 30.0);
        self.visible.clear();
        let filter = FILTERS[self.filter.min(FILTERS.len() - 1)].0;
        for (i, info) in BUILTIN.iter().enumerate() {
            if matches(info, filter, &self.search, mods) {
                self.visible.push(i);
            }
        }
        self.columns = (((grid.w + GAP) / (CARD_MIN_W + GAP)).floor() as usize).max(1);
        self.rows = (((grid.h + GAP) / (CARD_H + GAP)).floor() as usize).max(1);
        let total_rows = self.visible.len().div_ceil(self.columns);
        self.first_row = self.first_row.min(total_rows.saturating_sub(self.rows));
        let card_w = ((grid.w - GAP * (self.columns as f32 - 1.0)) / self.columns as f32).floor();
        if self.visible.is_empty() {
            let text = match filter {
                Filter::Server => "No mod is limited by this server.",
                Filter::Category(Category::Performance) => "Performance mods are coming soon.",
                _ => "No mods match your search.",
            };
            centered_text(ui, grid, text, 6.0, Weight::Regular, rgb(MUTED));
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
                grid.y + row as f32 * (CARD_H + GAP),
                card_w,
                CARD_H,
            );
            if let Some(reason) = self.draw_card(ui, card, index, mods, frame) {
                tooltip = Some(reason);
            }
        }
        if total_rows > self.rows {
            let track = Rect::new(grid.x + grid.w + 5.0, grid.y, 2.0, grid.h - GAP);
            ui.rect(
                track.x,
                track.y,
                track.w,
                track.h,
                rgba(0xffffff, 0.05),
                1.0,
            );
            let span = track.h * self.rows as f32 / total_rows as f32;
            let offset = track.h * self.first_row as f32 / total_rows as f32;
            ui.rect(
                track.x,
                track.y + offset,
                track.w,
                span,
                rgba(0xffffff, 0.25),
                1.0,
            );
        }
        if let Some(reason) = tooltip {
            self.tooltip(ui, &reason);
        }
    }

    fn draw_card(
        &mut self,
        ui: &mut Ui,
        card: Rect,
        index: usize,
        mods: &Mods,
        frame: &HudFrame,
    ) -> Option<String> {
        let info = &BUILTIN[index];
        let locked = mods.reason(info.id);
        let enabled = mods.config.enabled(info.id);
        let card_hovered = self.hovered.is_some_and(
            |h| matches!(h, Hit::Card(i) | Hit::Toggle(i) | Hit::Gear(i) if i == index),
        );
        panel(
            ui,
            card,
            rgb(if card_hovered { CARD_HOVER } else { PANEL_2 }),
            8.0,
        );
        self.push(card, Hit::Card(index));

        let well = Rect::new(card.x + 6.0, card.y + 6.0, card.w - 12.0, 46.0);
        ui.rect(well.x, well.y, well.w, well.h, rgb(WELL), 6.0);
        preview(ui, well, info, mods, frame);
        if locked.is_some() {
            ui.rect(well.x, well.y, well.w, well.h, rgba(WELL, 0.55), 6.0);
            lock_icon(ui, (well.x + well.w - 9.0, well.y + 9.0), 3.0, rgb(MUTED));
        }
        if info.new {
            ui.text(
                well.x + 6.0,
                well.y + 3.0,
                "NEW",
                4.5,
                Weight::SemiBold,
                rgb(LIGHT_BLUE),
            );
        }

        let name = fit(ui, info.name, 7.0, Weight::SemiBold, card.w - 20.0);
        ui.text(
            card.x + 10.0,
            card.y + 55.0,
            &name,
            7.0,
            Weight::SemiBold,
            rgb(TEXT),
        );
        let sub = match locked {
            Some(reason) => fit(ui, reason, 5.0, Weight::Regular, card.w - 20.0),
            None => info.category.name().to_string(),
        };
        let sub_color = if locked.is_some() {
            rgb(DANGER)
        } else {
            rgb(MUTED)
        };
        ui.text(
            card.x + 10.0,
            card.y + 66.5,
            &sub,
            5.0,
            Weight::Regular,
            sub_color,
        );

        let state = Rect::new(card.x + 6.0, card.y + card.h - 26.0, card.w - 40.0, 20.0);
        let hovered = self.is_hovered(Hit::Toggle(index));
        if self.is_focused(Hit::Toggle(index)) {
            outline(ui, state, rgb(ACCENT_HOVER), 4.0);
        }
        let (fill, label, text) = match (locked, enabled) {
            (Some(_), _) => (rgb(PANEL), "Disabled by server", rgb(MUTED)),
            (None, true) => (
                rgb(if hovered { ACCENT_HOVER } else { ACCENT }),
                "Enabled",
                rgb(TEXT),
            ),
            (None, false) => (
                rgb(if hovered { NEUTRAL_HOVER } else { NEUTRAL }),
                "Disabled",
                rgb(0xc4ccd6),
            ),
        };
        ui.rect(state.x, state.y, state.w, state.h, fill, 4.0);
        if locked.is_some() {
            let tw = ui.text_width(label, 5.0, Weight::SemiBold);
            let start = state.x + (state.w - tw - 10.0) / 2.0;
            lock_icon(ui, (start + 3.0, state.y + 10.0), 2.4, text);
            ui.text(
                start + 10.0,
                state.y + (state.h - ui.line_height(5.0)) / 2.0,
                label,
                5.0,
                Weight::SemiBold,
                text,
            );
        } else {
            centered_text(ui, state, label, 6.0, Weight::SemiBold, text);
        }
        self.push(state, Hit::Toggle(index));

        let gear = Rect::new(card.x + card.w - 30.0, card.y + card.h - 26.0, 24.0, 20.0);
        let hovered = self.is_hovered(Hit::Gear(index));
        if self.is_focused(Hit::Gear(index)) {
            outline(ui, gear, rgb(ACCENT_HOVER), 4.0);
        }
        ui.rect(
            gear.x,
            gear.y,
            gear.w,
            gear.h,
            rgb(if hovered { NEUTRAL_HOVER } else { PANEL }),
            4.0,
        );
        gear_icon(
            ui,
            (gear.x + gear.w / 2.0, gear.y + gear.h / 2.0),
            4.2,
            rgb(if hovered { TEXT } else { 0xc4ccd6 }),
        );
        self.push(gear, Hit::Gear(index));

        locked
            .filter(|_| card_hovered)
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
        panel(ui, Rect::new(x, y, width, height), rgb(0x0b0e12), 5.0);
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
        ui.rect(rect.x, rect.y, rect.w, rect.h, rgb(PANEL_2), 6.0);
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
            rgb(MUTED),
        );
    }

    fn draw_settings(&mut self, ui: &mut Ui, body: Rect, mods: &Mods) {
        ui.text(
            body.x,
            body.y + 1.0,
            "Settings",
            8.0,
            Weight::SemiBold,
            rgb(TEXT),
        );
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
            ("Mod menu key", "Right Shift opens this menu in game.", None),
        ];
        let mut y = body.y + 22.0;
        for (title, detail, action) in rows {
            let rect = Rect::new(body.x, y, body.w, 28.0);
            self.row(ui, rect, title, detail);
            if let Some((hit, label)) = action {
                let button = Rect::new(rect.x + rect.w - 74.0, rect.y + 5.0, 66.0, 18.0);
                self.button(ui, button, hit, label, false);
            }
            y += 33.0;
        }
    }

    fn draw_mod(&mut self, ui: &mut Ui, body: Rect, index: usize, mods: &Mods, frame: &HudFrame) {
        let info = &BUILTIN[index];
        let back = Rect::new(body.x - 4.0, body.y - 1.0, 44.0, 20.0);
        let hovered = self.is_hovered(Hit::Back);
        if self.is_focused(Hit::Back) {
            outline(ui, back, rgb(ACCENT_HOVER), 4.0);
        }
        if hovered {
            ui.rect(back.x, back.y, back.w, back.h, rgb(NEUTRAL), 4.0);
        }
        chevron_left(ui, (back.x + 9.0, back.y + 10.0), 3.0, rgb(TEXT));
        ui.text(
            back.x + 16.0,
            back.y + 4.0,
            "Mods",
            6.0,
            Weight::Regular,
            rgb(MUTED),
        );
        self.push(back, Hit::Back);
        ui.text(
            body.x + 52.0,
            body.y,
            info.name,
            8.0,
            Weight::SemiBold,
            rgb(TEXT),
        );

        let locked = mods.reason(info.id);
        let enabled = mods.config.enabled(info.id);
        let state = Rect::new(body.x + body.w - 110.0, body.y - 1.0, 110.0, 20.0);
        let hovered = self.is_hovered(Hit::Toggle(index));
        if self.is_focused(Hit::Toggle(index)) {
            outline(ui, state, rgb(ACCENT_HOVER), 4.0);
        }
        let (fill, label) = match (locked, enabled) {
            (Some(_), _) => (PANEL_2, "Disabled by server"),
            (None, true) => (if hovered { ACCENT_HOVER } else { ACCENT }, "Enabled"),
            (None, false) => (if hovered { NEUTRAL_HOVER } else { NEUTRAL }, "Disabled"),
        };
        ui.rect(state.x, state.y, state.w, state.h, rgb(fill), 4.0);
        centered_text(ui, state, label, 6.0, Weight::SemiBold, rgb(TEXT));
        self.push(state, Hit::Toggle(index));

        let mut y = body.y + 26.0;
        ui.text(
            body.x,
            y,
            info.description,
            5.5,
            Weight::Regular,
            rgb(MUTED),
        );
        y += 14.0;
        if let Some(reason) = locked {
            let rect = Rect::new(body.x, y, body.w * 0.56, 22.0);
            ui.rect(rect.x, rect.y, rect.w, rect.h, rgba(DANGER, 0.12), 6.0);
            lock_icon(ui, (rect.x + 10.0, rect.y + 11.0), 3.0, rgb(DANGER));
            let text = fit(ui, reason, 5.5, Weight::Regular, rect.w - 26.0);
            ui.text(
                rect.x + 20.0,
                rect.y + 6.0,
                &text,
                5.5,
                Weight::Regular,
                rgb(TEXT),
            );
            y += 28.0;
        }

        let column = (body.w * 0.56).floor();
        for slot in 0..info.settings.len() {
            let def = &info.settings[slot];
            let rect = Rect::new(body.x, y, column, 24.0);
            ui.rect(rect.x, rect.y, rect.w, rect.h, rgb(PANEL_2), 6.0);
            ui.text(
                rect.x + 10.0,
                rect.y + 7.0,
                def.label,
                6.0,
                Weight::Regular,
                rgb(TEXT),
            );
            let value = setting_text(info, slot, mods);
            let control = Rect::new(rect.x + rect.w - 86.0, rect.y + 4.0, 80.0, 16.0);
            match def.kind {
                SettingKind::Toggle { .. } => {
                    let on = mods.config.flag(info.id, def.key);
                    self.button(ui, control, Hit::Setting(index, slot, 1), &value, on);
                }
                SettingKind::Choice { .. } | SettingKind::Range { .. } => {
                    let left = Rect::new(control.x, control.y, 18.0, control.h);
                    let right = Rect::new(control.x + control.w - 18.0, control.y, 18.0, control.h);
                    ui.rect(
                        control.x,
                        control.y,
                        control.w,
                        control.h,
                        rgb(NEUTRAL),
                        4.0,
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
                            outline(ui, part, rgb(ACCENT_HOVER), 4.0);
                        }
                        if self.is_hovered(hit) {
                            ui.rect(part.x, part.y, part.w, part.h, rgb(NEUTRAL_HOVER), 4.0);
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
            y += 28.0;
        }
        let actions = Rect::new(body.x, y + 2.0, column, 18.0);
        let reset = Rect::new(actions.x, actions.y, 92.0, 18.0);
        self.button(ui, reset, Hit::ResetMod(index), "Reset settings", false);
        if info.hud.is_some() {
            let edit = Rect::new(reset.x + reset.w + 8.0, actions.y, 92.0, 18.0);
            self.button(ui, edit, Hit::EditHud, "Edit position", false);
        }

        let well = Rect::new(
            body.x + column + 12.0,
            body.y + 40.0,
            body.w - column - 12.0,
            120.0,
        );
        ui.rect(well.x, well.y, well.w, well.h, rgb(WELL), 8.0);
        preview(ui, well, info, mods, frame);
        ui.text(
            well.x + 8.0,
            well.y + 5.0,
            "Preview",
            5.0,
            Weight::Regular,
            rgb(MUTED),
        );
    }

    fn draw_editor(&mut self, ui: &mut Ui, view: Viewport, mods: &Mods, frame: &HudFrame) {
        let (w, h) = ui.size();
        ui.rect(0.0, 0.0, w, h, rgba(BG, 0.28), 0.0);
        ui.rect(
            (w / 2.0).floor(),
            0.0,
            1.0 / view.gui(),
            h,
            rgba(0xffffff, 0.08),
            0.0,
        );
        ui.rect(
            0.0,
            (h / 2.0).floor(),
            w,
            1.0 / view.gui(),
            rgba(0xffffff, 0.08),
            0.0,
        );
        let editing = HudFrame {
            sample: true,
            ..*frame
        };
        self.editor_layout(view, mods, frame);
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
        let thin = 1.0 / view.gui();
        for &(id, rect, scale) in &self.elements {
            let active = hovered == Some(id);
            let fill = if active {
                rgba(ACCENT, 0.18)
            } else {
                rgba(0xffffff, 0.06)
            };
            ui.rect(
                rect.x - 1.0,
                rect.y - 1.0,
                rect.w + 2.0,
                rect.h + 2.0,
                fill,
                2.0,
            );
            hud_mods::draw_scaled(ui, id, &mods.config, &editing, rect, scale);
            let edge = if active {
                rgb(ACCENT_HOVER)
            } else {
                rgba(0xffffff, 0.35)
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
                let color = if active {
                    rgb(ACCENT_HOVER)
                } else {
                    rgba(0xffffff, 0.55)
                };
                ui.rect(handle.x, handle.y, handle.w, handle.h, color, 0.5);
            }
            if active && let Some(info) = mako_mods::find(id) {
                let label = format!("{}  {}%", info.name, (scale * 100.0).round());
                let width = ui.text_width(&label, 5.0, Weight::SemiBold) + 8.0;
                let above = if rect.y > 12.0 {
                    rect.y - 11.0
                } else {
                    rect.y + rect.h + 2.0
                };
                ui.rect(rect.x - 1.0, above, width, 9.0, rgb(ACCENT), 2.0);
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
        for guide in &self.guides {
            match *guide {
                Guide::Vertical(x) => ui.rect(x, 0.0, thin, h, rgb(ACCENT_HOVER), 0.0),
                Guide::Horizontal(y) => ui.rect(0.0, y, w, thin, rgb(ACCENT_HOVER), 0.0),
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

    fn draw_editor_bar(&mut self, ui: &mut Ui, (w, _): (f32, f32)) {
        let text = "Drag to move. Drag a corner or scroll to resize. Right click to reset.";
        let tw = ui.text_width(text, 5.5, Weight::Regular);
        let bar = Rect::new(((w - tw - 90.0) / 2.0).round(), 10.0, tw + 90.0, 26.0);
        panel(ui, bar, rgba(PANEL, 0.95), 6.0);
        layout_icon(ui, (bar.x + 13.0, bar.y + 13.0), 4.0, rgb(LIGHT_BLUE));
        ui.text(
            bar.x + 24.0,
            bar.y + (bar.h - ui.line_height(5.5)) / 2.0,
            text,
            5.5,
            Weight::Regular,
            rgb(TEXT),
        );
        let done = Rect::new(bar.x + bar.w - 56.0, bar.y + 4.0, 50.0, 18.0);
        self.button(ui, done, Hit::EditorDone, "Done", true);
    }
}

fn preview(ui: &mut Ui, well: Rect, info: &ModInfo, mods: &Mods, frame: &HudFrame) {
    let center = (well.x + well.w / 2.0, well.y + well.h / 2.0);
    if info.id == mako_mods::FREELOOK {
        eye_icon(ui, center, (well.h * 0.2).min(14.0), rgb(LIGHT_BLUE));
        return;
    }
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
    fn hub_opens_the_mod_grid_and_cards_toggle() {
        let fixture = Fixture::new();
        let mut mods = Mods::new(ModConfig::default(), None);
        let mut menu = ModMenu::new();
        menu.open();
        draw(&mut menu, &mods, &fixture);
        assert!(click(&mut menu, &mut mods, &fixture, Hit::HubMods).click);
        assert_eq!(menu.page, Page::Mods);
        assert_eq!(menu.visible.len(), BUILTIN.len());
        let fps = BUILTIN
            .iter()
            .position(|m| m.id == mako_mods::FPS)
            .unwrap_or(0);
        click(&mut menu, &mut mods, &fixture, Hit::Toggle(fps));
        assert!(mods.active(mako_mods::FPS));
        click(&mut menu, &mut mods, &fixture, Hit::Gear(fps));
        assert_eq!(menu.page, Page::Mod(fps));
        click(&mut menu, &mut mods, &fixture, Hit::Setting(fps, 0, 1));
        assert!(!mods.config.flag(mako_mods::FPS, "background"));
        click(&mut menu, &mut mods, &fixture, Hit::Back);
        let outcome = click(&mut menu, &mut mods, &fixture, Hit::Close);
        assert!(outcome.closed && !menu.is_open());
    }

    #[test]
    fn search_and_filters_narrow_the_grid() {
        let fixture = Fixture::new();
        let mut mods = Mods::new(ModConfig::default(), None);
        let mut menu = ModMenu::new();
        menu.open();
        menu.show(Page::Mods);
        for c in ["f", "r", "e", "e"] {
            menu.key(KeyCode::KeyA, Some(c), false, &mut mods);
        }
        draw(&mut menu, &mods, &fixture);
        assert_eq!(menu.visible.len(), 1);
        menu.key(KeyCode::Escape, None, false, &mut mods);
        assert!(menu.search.is_empty() && menu.page == Page::Mods);
        draw(&mut menu, &mods, &fixture);
        click(&mut menu, &mut mods, &fixture, Hit::Filter(3));
        assert!(
            menu.visible
                .iter()
                .all(|&i| BUILTIN[i].category == Category::Visual)
        );
        click(&mut menu, &mut mods, &fixture, Hit::Filter(4));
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
        menu.open();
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
        click(&mut menu, &mut mods, &fixture, Hit::Filter(5));
        assert_eq!(menu.visible, vec![freelook]);
    }

    #[test]
    fn keyboard_moves_focus_and_toggles() {
        let fixture = Fixture::new();
        let mut mods = Mods::new(ModConfig::default(), None);
        let mut menu = ModMenu::new();
        menu.open();
        draw(&mut menu, &mods, &fixture);
        menu.key(KeyCode::ArrowRight, None, false, &mut mods);
        menu.key(KeyCode::Enter, None, false, &mut mods);
        assert_eq!(menu.page, Page::Mods);
        draw(&mut menu, &mods, &fixture);
        menu.key(KeyCode::ArrowRight, None, false, &mut mods);
        draw(&mut menu, &mods, &fixture);
        menu.key(KeyCode::Enter, None, false, &mut mods);
        assert!(mods.config.enabled(BUILTIN[0].id));
        draw(&mut menu, &mods, &fixture);
        menu.key(KeyCode::Enter, None, true, &mut mods);
        assert_eq!(menu.page, Page::Mod(0));
        menu.key(KeyCode::Escape, None, false, &mut mods);
        menu.key(KeyCode::Escape, None, false, &mut mods);
        assert_eq!(menu.page, Page::Hub);
        let outcome = menu.key(KeyCode::ShiftRight, None, false, &mut mods);
        assert!(outcome.closed);
    }

    #[test]
    fn hud_editor_drags_scales_and_resets() {
        let fixture = Fixture::new();
        let mut mods = Mods::new(ModConfig::default(), None);
        mods.toggle(mako_mods::FPS);
        let mut menu = ModMenu::new();
        menu.open();
        menu.show(Page::HudEditor);
        draw(&mut menu, &mods, &fixture);
        let frame = fixture.frame();
        let (_, rect, _) = menu.elements[0];
        let g = VIEW.gui();
        let start = ((rect.x + 2.0) * g, (rect.y + 2.0) * g);
        menu.cursor(start.0, start.1, VIEW, &mut mods, &frame);
        menu.press(MouseButton::Left, VIEW, &mut mods, &frame);
        menu.cursor(start.0 + 300.0, start.1 + 150.0, VIEW, &mut mods, &frame);
        menu.release(MouseButton::Left, &mut mods);
        let moved = mods.config.placement(mako_mods::FPS).unwrap_or(Placement {
            x: 0.0,
            y: 0.0,
            scale: 1.0,
        });
        assert!(moved.x > 0.2 && moved.y > 0.2, "{moved:?}");
        menu.wheel(1, VIEW, &mut mods, &frame);
        let bigger = mods.config.placement(mako_mods::FPS).map(|p| p.scale);
        assert!(bigger.is_some_and(|s| s > 1.0), "{bigger:?}");
        menu.press(MouseButton::Right, VIEW, &mut mods, &frame);
        assert_eq!(
            mods.config.placement(mako_mods::FPS).map(|p| p.x),
            Some(0.0)
        );
        draw(&mut menu, &mods, &fixture);
        click(&mut menu, &mut mods, &fixture, Hit::EditorDone);
        assert_eq!(menu.page, Page::Hub);
    }

    fn editor_with_fps(fixture: &Fixture) -> (ModMenu, Mods) {
        let mut mods = Mods::new(ModConfig::default(), None);
        mods.toggle(mako_mods::FPS);
        let mut menu = ModMenu::new();
        menu.open();
        menu.show(Page::HudEditor);
        draw(&mut menu, &mods, fixture);
        (menu, mods)
    }

    #[test]
    fn corner_handles_resize_past_double_size_and_keep_the_far_corner() {
        let fixture = Fixture::new();
        let (mut menu, mut mods) = editor_with_fps(&fixture);
        let frame = fixture.frame();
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

    #[test]
    fn moving_snaps_to_the_screen_centre_and_shows_a_guide() {
        let fixture = Fixture::new();
        let (mut menu, mut mods) = editor_with_fps(&fixture);
        let frame = fixture.frame();
        let g = VIEW.gui();
        let (sw, sh) = VIEW.gui_size();
        let (_, rect, _) = menu.elements[0];
        let grab = (rect.x + 1.0, rect.y + 1.0);
        menu.cursor(grab.0 * g, grab.1 * g, VIEW, &mut mods, &frame);
        menu.press(MouseButton::Left, VIEW, &mut mods, &frame);
        let centre = (sw / 2.0).floor();
        let near = centre - rect.w / 2.0 + 2.0 + 1.0;
        menu.cursor(near * g, (sh / 3.0) * g, VIEW, &mut mods, &frame);
        assert!(
            menu.guides.contains(&Guide::Vertical(centre)),
            "{:?}",
            menu.guides
        );
        draw(&mut menu, &mods, &fixture);
        let (_, moved, _) = menu.elements[0];
        assert!(
            (moved.x + moved.w / 2.0 - centre).abs() <= 0.5,
            "{moved:?} {centre}"
        );
        menu.release(MouseButton::Left, &mut mods);
        assert!(menu.guides.is_empty());
    }
}
