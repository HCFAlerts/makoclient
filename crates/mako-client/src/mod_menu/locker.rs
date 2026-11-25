use std::f32::consts::PI;

use mako_render::{Ui, Weight, rgb, rgba};

use super::{
    DANGER, Glyph, Hit, LABEL, ModMenu, PAD, STORE_BUTTON_H, TEXT, alpha, centered_text,
    cosmetics_icon, fit, outline, ring, wrap,
};
use crate::cosmetics::{self, CapeChoice};
use crate::mod_preview::LockerPreview;
use crate::mods::Mods;
use crate::store::Offer;
use crate::widgets::Rect;

pub(super) const TABS: [(&str, Glyph); 1] = [("Capes", Glyph::Locker)];
pub(super) const START_YAW: f32 = 155.0;
pub(super) const SPIN_DEGREES: f32 = 18.0;
pub(super) const DRAG_DEGREES: f32 = 0.8;

const TILE_W: f32 = 78.0;
const TILE_H: f32 = 84.0;
const TILE_GAP: f32 = 8.0;
const DISC: f32 = 52.0;
const STAGE_GAP: f32 = 16.0;
const GLOW_STEPS: usize = 14;
const HATCH_STEP: f32 = 12.0;
const BUTTON_W: f32 = 76.0;

pub(super) fn count(tab: usize) -> usize {
    match tab {
        0 => CapeChoice::ALL.len(),
        _ => 0,
    }
}

fn items(tab: usize) -> &'static [CapeChoice] {
    match tab {
        0 => &CapeChoice::ALL,
        _ => &[],
    }
}

pub(super) fn cape_art(
    ui: &mut Ui,
    pixels: &[(u8, u8, u32)],
    center: (f32, f32),
    height: f32,
    opacity: f32,
) {
    let scale = ui.scale().max(1.0);
    let unit = ((height * scale / crate::store::CAPE_H as f32).floor() / scale).max(1.0 / scale);
    let left = center.0 - unit * crate::store::CAPE_W as f32 / 2.0;
    let top = center.1 - unit * crate::store::CAPE_H as f32 / 2.0;
    let snap = |v: f32| (v * scale).round() / scale;
    for &(px, py, color) in pixels {
        ui.rect(
            snap(left + f32::from(px) * unit),
            snap(top + f32::from(py) * unit),
            unit,
            unit,
            rgba(color, opacity),
            0.0,
        );
    }
}

fn state_label(choice: CapeChoice) -> &'static str {
    if choice == cosmetics::effective() {
        "Equipped"
    } else if !cosmetics::unlocked(choice) {
        "Locked"
    } else if choice == CapeChoice::None {
        "Default"
    } else {
        "Owned"
    }
}

impl ModMenu {
    pub(super) fn draw_locker(&mut self, ui: &mut Ui, body: Rect, mods: &Mods, gui_scale: f32) {
        let accent = self.palette.accent;
        let muted = self.palette.muted;
        let area = Rect::new(
            body.x - PAD,
            body.y - 13.0,
            body.w + 2.0 * PAD,
            body.h + PAD + 13.0,
        );
        let stage_w = (body.w * 0.43).clamp(140.0, 240.0).floor();
        let stage = Rect::new(body.x, body.y, stage_w, body.h);
        let center_x = stage.x + stage.w / 2.0;
        let feet_y = stage.y + stage.h * 0.88;

        self.set_clip(
            ui,
            Some(Rect::new(area.x, area.y, area.w - 1.0, area.h - 2.0)),
        );
        for step in 0..12 {
            let r = area.w * 0.62 * (1.0 - step as f32 / 12.0);
            let color = alpha(accent, 0.014);
            ui.rect(
                center_x - r,
                stage.y + stage.h * 0.5 - r,
                2.0 * r,
                2.0 * r,
                color,
                r,
            );
        }
        let hatch = rgba(TEXT, 0.022);
        let slant = area.h * 0.55;
        let mut at = 0.0;
        while at < area.w + slant {
            let top = (area.x + at, area.y);
            let bottom = (area.x + at - slant, area.y + area.h);
            ui.line(top, bottom, 0.5, hatch);
            at += HATCH_STEP;
        }
        self.set_clip(ui, None);

        ui.rect(
            stage.x,
            stage.y,
            stage.w,
            stage.h,
            rgba(0x04060a, 0.62),
            9.0,
        );
        self.set_clip(ui, Some(stage));
        let glow_center = (center_x, stage.y + stage.h * 0.52);
        for step in 0..GLOW_STEPS {
            let t = step as f32 / (GLOW_STEPS - 1) as f32;
            let r = stage.w * 0.78 * (1.0 - t * 0.82);
            ui.rect(
                glow_center.0 - r,
                glow_center.1 - r,
                2.0 * r,
                2.0 * r,
                alpha(accent, 0.03),
                r,
            );
        }
        let streak = rgba(TEXT, 0.03);
        let tilt = stage.h * 0.5;
        let mut at = 0.0;
        while at < stage.w + tilt {
            ui.line(
                (stage.x + at, stage.y),
                (stage.x + at - tilt, stage.y + stage.h),
                0.5,
                streak,
            );
            at += HATCH_STEP;
        }
        for (width, height, strength) in [(0.78, 12.0, 0.10), (0.58, 9.0, 0.14), (0.38, 6.0, 0.22)]
        {
            let w = stage.w * width;
            ui.rect(
                center_x - w / 2.0,
                feet_y - height / 2.0,
                w,
                height,
                alpha(accent, strength),
                height / 2.0,
            );
        }
        let floor = stage.w * 0.78;
        ui.stroke(
            center_x - floor / 2.0,
            feet_y - 6.0,
            floor,
            12.0,
            alpha(accent, 0.45),
            6.0,
            0.6,
        );
        self.set_clip(ui, None);
        let edge = if self.locker_drag.is_some() {
            alpha(accent, 0.8)
        } else {
            self.palette.card_edge
        };
        ui.stroke(stage.x, stage.y, stage.w, stage.h, edge, 9.0, 0.6);
        self.push(stage, Hit::LockerStage);

        let shown = match self.hovered {
            Some(Hit::Cape(choice)) => choice,
            _ => self.locker_pick,
        };
        ui.split_for_models();
        self.locker_preview = Some(LockerPreview::new(
            ui,
            (center_x, feet_y),
            stage.h * 0.68,
            self.locker_yaw,
            shown,
            gui_scale,
        ));

        ui.text(
            stage.x + 11.0,
            stage.y + 10.0,
            shown.label(),
            7.0,
            Weight::SemiBold,
            rgb(TEXT),
        );
        let state_y = stage.y + 10.0 + ui.line_height(7.0) + 1.0;
        let state_color = if shown == cosmetics::effective() {
            accent
        } else {
            muted
        };
        ui.text(
            stage.x + 11.0,
            state_y,
            state_label(shown),
            4.8,
            Weight::SemiBold,
            state_color,
        );
        let drag_hint = Rect::new(stage.x, stage.y + stage.h - 15.0, stage.w, 10.0);
        centered_text(
            ui,
            drag_hint,
            "Drag to rotate",
            4.4,
            Weight::Regular,
            alpha(muted, 0.8),
        );

        let col = Rect::new(
            stage.x + stage.w + STAGE_GAP,
            body.y,
            (body.x + body.w - stage.x - stage.w - STAGE_GAP).max(0.0),
            body.h,
        );
        let tab = self.locker_tab.min(TABS.len() - 1);
        let (title, _) = TABS[tab];
        ui.text(col.x, col.y - 1.0, title, 8.4, Weight::SemiBold, rgb(TEXT));
        let list = items(tab);
        let unlocked = list.iter().filter(|&&c| cosmetics::unlocked(c)).count();
        let about = format!("{unlocked} of {} unlocked", list.len());
        let about_y = col.y + ui.line_height(8.4) - 1.0;
        ui.text(col.x, about_y, &about, 5.4, Weight::Regular, muted);

        let allowed = mods.cosmetics_allowed();
        let foot_h = ui.line_height(7.2)
            + 3.0
            + 2.0 * ui.line_height(5.2)
            + 8.0
            + if allowed {
                0.0
            } else {
                ui.line_height(4.8) + 4.0
            }
            + STORE_BUTTON_H;
        let foot = Rect::new(col.x, col.y + col.h - foot_h, col.w, foot_h);
        let grid_top = about_y + ui.line_height(5.4) + 10.0;
        let grid = Rect::new(col.x, grid_top, col.w, (foot.y - 10.0 - grid_top).max(0.0));

        let columns = (((grid.w + TILE_GAP) / (TILE_W + TILE_GAP)).floor() as usize).max(1);
        let rows = list.len().div_ceil(columns);
        let content = (rows as f32 * (TILE_H + TILE_GAP) - TILE_GAP).max(0.0);
        self.list_scroll.set_max(content - grid.h);
        let offset = self.list_scroll.offset();
        let cell_w = (grid.w / columns as f32).floor().max(TILE_W);
        self.set_clip(ui, Some(grid));
        for (n, &choice) in list.iter().enumerate() {
            let tile = Rect::new(
                grid.x + (n % columns) as f32 * cell_w + ((cell_w - TILE_W) / 2.0).floor(),
                grid.y + (n / columns) as f32 * (TILE_H + TILE_GAP) - offset,
                TILE_W,
                TILE_H,
            );
            if tile.y + tile.h < grid.y || tile.y > grid.y + grid.h {
                continue;
            }
            self.draw_locker_tile(ui, tile, choice);
        }
        self.set_clip(ui, None);
        self.scrollbar(
            ui,
            Rect::new(grid.x + grid.w - 2.5, grid.y, 2.5, grid.h),
            self.list_scroll,
            content,
        );

        self.draw_locker_foot(ui, foot, allowed);
    }

    fn draw_locker_tile(&mut self, ui: &mut Ui, tile: Rect, choice: CapeChoice) {
        let accent = self.palette.accent;
        let muted = self.palette.muted;
        let open = cosmetics::unlocked(choice);
        let hit = Hit::Cape(choice);
        let picked = choice == self.locker_pick;
        let hovered = self.is_hovered(hit);
        let center = (tile.x + tile.w / 2.0, tile.y + 2.0 + DISC / 2.0);
        if self.is_focused(hit) {
            outline(ui, tile, accent, 6.0);
        }
        let fill = if picked {
            alpha(accent, 0.2)
        } else if hovered {
            rgba(TEXT, 0.09)
        } else {
            rgba(TEXT, 0.05)
        };
        ui.rect(
            center.0 - DISC / 2.0,
            center.1 - DISC / 2.0,
            DISC,
            DISC,
            fill,
            DISC / 2.0,
        );
        if picked {
            ui.stroke(
                center.0 - DISC / 2.0,
                center.1 - DISC / 2.0,
                DISC,
                DISC,
                alpha(accent, 0.9),
                DISC / 2.0,
                0.9,
            );
        }
        let art = choice.thumbnail();
        if art.is_empty() {
            cosmetics_icon(ui, center, 8.0, if picked { rgb(TEXT) } else { muted });
        } else {
            cape_art(ui, art, center, DISC * 0.7, if open { 1.0 } else { 0.4 });
        }
        if !open {
            let badge = (center.0 + DISC * 0.3, center.1 + DISC * 0.3);
            ui.rect(
                badge.0 - 6.5,
                badge.1 - 6.5,
                13.0,
                13.0,
                rgba(0x05070a, 0.9),
                6.5,
            );
            ui.rect(badge.0 - 3.5, badge.1 - 0.5, 7.0, 5.0, rgb(TEXT), 1.2);
            ring(ui, (badge.0, badge.1 - 0.5), 2.2, 0.9, -PI, 0.0, rgb(TEXT));
        }
        let name_y = tile.y + DISC + 7.0;
        let name = fit(ui, choice.label(), 5.8, Weight::SemiBold, tile.w);
        let name_line = Rect::new(tile.x, name_y, tile.w, ui.line_height(5.8));
        let name_color = if open { rgb(TEXT) } else { muted };
        centered_text(ui, name_line, &name, 5.8, Weight::SemiBold, name_color);
        let state_line = Rect::new(
            tile.x,
            name_y + ui.line_height(5.8) + 1.0,
            tile.w,
            ui.line_height(4.6),
        );
        let state_color = if choice == cosmetics::effective() {
            accent
        } else {
            muted
        };
        centered_text(
            ui,
            state_line,
            state_label(choice),
            4.6,
            Weight::Regular,
            state_color,
        );
        self.push(tile, hit);
    }

    fn draw_locker_foot(&mut self, ui: &mut Ui, foot: Rect, allowed: bool) {
        let accent = self.palette.accent;
        let muted = self.palette.muted;
        let choice = self.locker_pick;
        let open = cosmetics::unlocked(choice);
        let equipped = choice == cosmetics::effective();
        ui.rect(foot.x, foot.y - 6.0, foot.w, 0.6, self.palette.divider, 0.0);
        let mut y = foot.y;
        ui.text(foot.x, y, choice.label(), 7.2, Weight::SemiBold, rgb(TEXT));
        y += ui.line_height(7.2) + 3.0;
        let hint = if open {
            choice.hint()
        } else {
            choice.locked_hint()
        };
        for line in wrap(ui, hint, 5.2, foot.w).iter().take(2) {
            ui.text(foot.x, y, line, 5.2, Weight::Regular, muted);
            y += ui.line_height(5.2);
        }
        if !allowed {
            let top = foot.y + ui.line_height(7.2) + 3.0 + 2.0 * ui.line_height(5.2) + 8.0;
            let note = fit(
                ui,
                "This server turns cosmetics off. Others will not see yours here.",
                4.8,
                Weight::Regular,
                foot.w,
            );
            ui.text(foot.x, top, &note, 4.8, Weight::Regular, rgb(DANGER));
        }
        let row = Rect::new(
            foot.x,
            foot.y + foot.h - STORE_BUTTON_H,
            BUTTON_W,
            STORE_BUTTON_H,
        );
        if !open {
            let (label, text) = match choice.offer() {
                Some(Offer::Buy(_)) => ("Get it", "Buying opens makoclient.com in your browser."),
                Some(Offer::Code) => ("Use a code", "Type your code on the Store page."),
                _ => ("", "Not for sale yet."),
            };
            let note_x = if label.is_empty() {
                row.x
            } else {
                self.button(ui, row, Hit::LockerGet, label, true);
                row.x + row.w + 8.0
            };
            let note = fit(
                ui,
                text,
                4.6,
                Weight::Regular,
                (foot.x + foot.w - note_x).max(0.0),
            );
            let line = ui.line_height(4.6);
            ui.text(
                note_x,
                row.y + (row.h - line) / 2.0,
                &note,
                4.6,
                Weight::Regular,
                muted,
            );
        } else if equipped {
            let line = ui.line_height(LABEL.size);
            ui.rect(row.x, row.y, row.w, row.h, alpha(accent, 0.14), 4.0);
            ui.stroke(row.x, row.y, row.w, row.h, alpha(accent, 0.4), 4.0, 0.6);
            let label = "Equipped";
            let width = LABEL.width(ui, label);
            LABEL.draw(
                ui,
                (row.x + (row.w - width) / 2.0, row.y + (row.h - line) / 2.0),
                label,
                self.palette.accent_text,
            );
        } else {
            self.button(ui, row, Hit::Equip, "Equip", true);
        }
    }
}
