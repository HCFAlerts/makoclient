use mako_render::{Color, Ui, Weight, rgb, rgba};

use super::{
    CARD_RADIUS, DANGER, Glyph, Hit, LABEL, ModMenu, TEXT, alpha, centered_text, cosmetics_icon,
    fit, lock_icon, outline,
};
use crate::cosmetics::{self, CapeChoice};
use crate::mod_preview::LockerPreview;
use crate::mods::Mods;
use crate::store::{CAPE_H, CAPE_W, Offer};
use crate::widgets::Rect;

pub(super) const TABS: [(&str, Glyph); 1] = [("Capes", Glyph::Locker)];
pub(super) const START_YAW: f32 = 155.0;
pub(super) const SPIN_DEGREES: f32 = 14.0;
pub(super) const DRAG_DEGREES: f32 = 0.8;

const STAGE_SHARE: f32 = 0.36;
const STAGE_MIN_W: f32 = 150.0;
const STAGE_MAX_W: f32 = 360.0;
const COLUMN_GAP: f32 = 14.0;
const TILE_GAP: f32 = 8.0;
const TILE_RATIO: f32 = 1.55;
const TILE_MIN_W: f32 = 70.0;
const TILE_MAX_W: f32 = 120.0;
const TILE_LIFT: f32 = 1.5;
const TILE_INSET: f32 = 2.0;
const WELL_PAD: f32 = 5.0;
const LIGHT_STEPS: usize = 16;
const FLOOR_STEPS: usize = 9;
const CHIP_H: f32 = 14.0;
const CHIP_GAP: f32 = 5.0;
const CARD_BUTTON_H: f32 = 13.0;
const SERVER_NOTE: &str = "This server turns cosmetics off. Others will not see yours here.";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum CapeAction {
    Equip,
    Store,
    Nothing,
}

pub(super) fn cape_action(choice: CapeChoice, owned: Option<cosmetics::Owned>) -> CapeAction {
    if cosmetics::unlocked_in(choice, owned) {
        CapeAction::Equip
    } else if choice.offer() == Some(Offer::Code) {
        CapeAction::Store
    } else {
        CapeAction::Nothing
    }
}

pub(super) fn count(tab: usize) -> usize {
    items(tab).len()
}

fn items(tab: usize) -> &'static [CapeChoice] {
    match tab {
        0 => &CapeChoice::ALL,
        _ => &[],
    }
}

fn cape_unit(ui: &Ui, height: f32) -> f32 {
    let scale = ui.scale().max(1.0);
    ((height * scale / CAPE_H as f32).floor() / scale).max(1.0 / scale)
}

pub(super) fn cape_art(
    ui: &mut Ui,
    pixels: &[crate::store::Pixel],
    center: (f32, f32),
    height: f32,
    opacity: f32,
) {
    let scale = ui.scale().max(1.0);
    let unit = cape_unit(ui, height);
    let left = center.0 - unit * CAPE_W as f32 / 2.0;
    let top = center.1 - unit * CAPE_H as f32 / 2.0;
    let snap = |v: f32| (v * scale).round() / scale;
    for &(px, py, span, color) in pixels {
        let size = unit * f32::from(span);
        ui.rect(
            snap(left + f32::from(px) * unit),
            snap(top + f32::from(py) * unit),
            size,
            size,
            rgba(color, opacity),
            0.0,
        );
    }
}

fn grid_layout(count: usize, (w, h): (f32, f32)) -> (usize, f32) {
    let count = count.max(1);
    let mut best: Option<(usize, f32)> = None;
    for columns in 1..=count {
        let rows = count.div_ceil(columns);
        let by_w = (w - (columns - 1) as f32 * TILE_GAP) / columns as f32;
        let by_h = (h - (rows - 1) as f32 * TILE_GAP) / rows as f32 / TILE_RATIO;
        let tile = by_w.min(by_h).min(TILE_MAX_W).floor();
        if tile >= TILE_MIN_W && best.is_none_or(|(_, size)| tile >= size) {
            best = Some((columns, tile));
        }
    }
    best.unwrap_or_else(|| {
        let columns = (((w + TILE_GAP) / (TILE_MIN_W + TILE_GAP)).floor() as usize).max(1);
        let tile = (w - (columns - 1) as f32 * TILE_GAP) / columns as f32;
        (columns, tile.clamp(TILE_MIN_W.min(w), TILE_MAX_W).floor())
    })
}

fn soft_ellipse(ui: &mut Ui, (cx, cy): (f32, f32), w: f32, flat: f32, color: Color) {
    for step in 0..FLOOR_STEPS {
        let t = step as f32 / FLOOR_STEPS as f32;
        let width = w * (1.0 - t * 0.72);
        let height = (width * flat).max(1.5);
        ui.rect(
            cx - width / 2.0,
            cy - height / 2.0,
            width,
            height,
            color,
            height / 2.0,
        );
    }
}

fn soft_light(ui: &mut Ui, (cx, cy): (f32, f32), reach: f32, steps: usize, colors: &[Color]) {
    for step in 0..steps {
        let r = reach * (1.0 - step as f32 / steps as f32 * 0.8);
        for &color in colors {
            ui.rect(cx - r, cy - r, 2.0 * r, 2.0 * r, color, r);
        }
    }
}

fn check_mark(ui: &mut Ui, (cx, cy): (f32, f32), r: f32, color: Color) {
    ui.line(
        (cx - r * 0.55, cy),
        (cx - r * 0.15, cy + r * 0.4),
        0.9,
        color,
    );
    ui.line(
        (cx - r * 0.15, cy + r * 0.4),
        (cx + r * 0.6, cy - r * 0.45),
        0.9,
        color,
    );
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
        let top = self.draw_locker_chips(ui, body, mods.cosmetics_allowed());
        let content = Rect::new(body.x, top, body.w, (body.y + body.h - top).max(0.0));
        let stage_w = (content.w * STAGE_SHARE)
            .clamp(STAGE_MIN_W, STAGE_MAX_W)
            .min(content.w)
            .floor();
        let stage = Rect::new(
            content.x + content.w - stage_w,
            content.y,
            stage_w,
            content.h,
        );
        let col = Rect::new(
            content.x,
            content.y,
            (stage.x - COLUMN_GAP - content.x).max(0.0),
            content.h,
        );
        self.draw_locker_items(ui, col);
        ui.rect(
            stage.x,
            stage.y,
            stage.w,
            stage.h,
            self.palette.well,
            CARD_RADIUS,
        );
        ui.stroke(
            stage.x,
            stage.y,
            stage.w,
            stage.h,
            self.palette.card_edge,
            CARD_RADIUS,
            0.5,
        );
        self.draw_locker_stage(ui, stage, gui_scale);
    }

    fn draw_locker_chips(&mut self, ui: &mut Ui, body: Rect, allowed: bool) -> f32 {
        let muted = self.palette.muted;
        let mut x = body.x;
        for (i, (label, _)) in TABS.iter().enumerate() {
            let text = format!("{label}  {}", count(i));
            let w = ui.text_width(&text, 5.6, Weight::SemiBold) + 14.0;
            let chip = Rect::new(x, body.y, w, CHIP_H);
            let hit = Hit::LockerTab(i);
            let active = self.locker_tab == i;
            let fill = if active {
                self.palette.control
            } else if self.is_hovered(hit) {
                self.palette.card_hover
            } else {
                rgba(TEXT, 0.03)
            };
            ui.rect(chip.x, chip.y, chip.w, chip.h, fill, CHIP_H / 2.0);
            if self.is_focused(hit) {
                outline(ui, chip, self.palette.accent, CHIP_H / 2.0);
            }
            let color = if active { rgb(TEXT) } else { muted };
            centered_text(ui, chip, &text, 5.6, Weight::SemiBold, color);
            self.push(chip, hit);
            x += w + CHIP_GAP;
        }
        let list = items(self.locker_tab.min(TABS.len() - 1));
        let unlocked = list.iter().filter(|&&c| cosmetics::unlocked(c)).count();
        let about = format!("{unlocked} of {} unlocked", list.len());
        let about_w = ui.text_width(&about, 5.2, Weight::Regular);
        ui.text(
            body.x + body.w - about_w,
            body.y + (CHIP_H - ui.line_height(5.2)) / 2.0,
            &about,
            5.2,
            Weight::Regular,
            muted,
        );
        let mut top = body.y + CHIP_H + 8.0;
        if !allowed {
            let note = fit(ui, SERVER_NOTE, 4.8, Weight::Regular, body.w);
            ui.text(body.x, top, &note, 4.8, Weight::Regular, rgb(DANGER));
            top += ui.line_height(4.8) + 6.0;
        }
        top
    }

    fn draw_locker_stage(&mut self, ui: &mut Ui, stage: Rect, gui_scale: f32) {
        let accent = self.palette.accent;
        let muted = self.palette.muted;
        let center_x = stage.x + stage.w / 2.0;
        let model_h = (stage.h * 0.72).min(stage.w * 1.3);
        let feet_y = stage.y + stage.h * 0.87;

        let reach = (stage.w * 0.5).min(stage.h * 0.5);
        soft_light(
            ui,
            (center_x, feet_y - model_h * 0.55),
            reach,
            LIGHT_STEPS,
            &[rgba(TEXT, 0.007), alpha(accent, 0.009)],
        );
        soft_ellipse(
            ui,
            (center_x, feet_y),
            stage.w * 0.86,
            0.13,
            rgba(TEXT, 0.012),
        );
        for step in 0..6 {
            let w = stage.w * 0.9 * (1.0 - step as f32 / 6.0 * 0.8);
            ui.rect(
                center_x - w / 2.0,
                feet_y - 0.25,
                w,
                0.5,
                rgba(TEXT, 0.018),
                0.0,
            );
        }
        soft_ellipse(
            ui,
            (center_x, feet_y),
            model_h * 0.5,
            0.2,
            rgba(0x000000, 0.08),
        );
        self.push(stage, Hit::LockerStage);

        let shown = match self.hovered {
            Some(Hit::Cape(choice)) => choice,
            _ => self.locker_pick,
        };
        ui.split_for_models();
        self.locker_preview = Some(LockerPreview::new(
            ui,
            (center_x, feet_y),
            model_h,
            self.locker_yaw,
            shown,
            gui_scale,
        ));

        let text_x = stage.x + 8.0;
        let text_w = (stage.w - 16.0).max(0.0);
        let mut y = stage.y + 7.0;
        if shown != self.locker_pick {
            LABEL.draw(ui, (text_x, y), "Preview", muted);
            y += ui.line_height(LABEL.size) + 1.0;
        }
        let name = fit(ui, shown.label(), 7.4, Weight::SemiBold, text_w);
        ui.text(text_x, y, &name, 7.4, Weight::SemiBold, rgb(TEXT));
        y += ui.line_height(7.4) + 1.0;
        let hint = if cosmetics::unlocked(shown) {
            shown.hint()
        } else {
            shown.locked_hint()
        };
        let hint = fit(ui, hint, 5.0, Weight::Regular, text_w);
        ui.text(text_x, y, &hint, 5.0, Weight::Regular, muted);
        let active = self.locker_drag.is_some() || self.is_hovered(Hit::LockerStage);
        let hint = Rect::new(stage.x, stage.y + stage.h - 10.0, stage.w, 10.0);
        centered_text(
            ui,
            hint,
            "Drag to rotate",
            4.4,
            Weight::Regular,
            alpha(muted, if active { 0.85 } else { 0.45 }),
        );
    }

    fn draw_locker_items(&mut self, ui: &mut Ui, col: Rect) {
        let tab = self.locker_tab.min(TABS.len() - 1);
        let list = items(tab);
        let grid = col;
        let inner = Rect::new(
            grid.x + TILE_INSET,
            grid.y + TILE_INSET,
            (grid.w - 2.0 * TILE_INSET).max(0.0),
            (grid.h - 2.0 * TILE_INSET).max(0.0),
        );
        let (columns, tile_w) = grid_layout(list.len(), (inner.w, inner.h));
        let tile_h = (tile_w * TILE_RATIO).floor();
        let rows = list.len().div_ceil(columns);
        let content = (rows as f32 * (tile_h + TILE_GAP) - TILE_GAP).max(0.0);
        self.list_scroll.set_max(content - inner.h);
        let offset = self.list_scroll.offset();
        let left = inner.x;
        self.set_clip(ui, Some(grid));
        for (n, &choice) in list.iter().enumerate() {
            let tile = Rect::new(
                left + (n % columns) as f32 * (tile_w + TILE_GAP),
                inner.y + (n / columns) as f32 * (tile_h + TILE_GAP) - offset,
                tile_w,
                tile_h,
            );
            if tile.y + tile.h < grid.y || tile.y > grid.y + grid.h {
                continue;
            }
            self.draw_locker_tile(ui, tile, choice);
        }
        self.set_clip(ui, None);
        self.scrollbar(
            ui,
            Rect::new(grid.x + grid.w - 2.5, inner.y, 2.5, inner.h),
            self.list_scroll,
            content,
        );
    }

    fn draw_locker_tile(&mut self, ui: &mut Ui, tile: Rect, choice: CapeChoice) {
        let accent = self.palette.accent;
        let muted = self.palette.muted;
        let open = cosmetics::unlocked(choice);
        let equipped = choice == cosmetics::effective();
        let hit = Hit::Cape(choice);
        let picked = choice == self.locker_pick;
        let hovered = self.is_hovered(hit);
        let lift = if hovered { TILE_LIFT } else { 0.0 };
        let card = Rect::new(tile.x, tile.y - lift, tile.w, tile.h);

        if hovered {
            ui.rect(
                card.x + 1.0,
                card.y + 3.0,
                card.w - 2.0,
                card.h,
                rgba(0x000000, 0.28),
                CARD_RADIUS,
            );
        }
        if self.is_focused(hit) {
            outline(ui, card, accent, CARD_RADIUS);
        }
        let fill = if picked {
            alpha(accent, 0.1)
        } else if hovered {
            rgba(TEXT, 0.07)
        } else {
            rgba(TEXT, 0.03)
        };
        ui.rect(card.x, card.y, card.w, card.h, fill, CARD_RADIUS);

        let name_size = 6.2;
        let state_size = 4.8;
        let info_h = ui.line_height(name_size)
            + 1.0
            + ui.line_height(state_size)
            + 2.0 * 5.0
            + CARD_BUTTON_H
            + WELL_PAD;
        let well = Rect::new(
            card.x + WELL_PAD,
            card.y + WELL_PAD,
            card.w - 2.0 * WELL_PAD,
            (card.h - WELL_PAD - info_h).max(0.0),
        );
        ui.rect(
            well.x,
            well.y,
            well.w,
            well.h,
            self.palette.well,
            CARD_RADIUS - 2.0,
        );
        let middle = (well.x + well.w / 2.0, well.y + well.h / 2.0);
        let glow = if picked {
            alpha(accent, 0.035)
        } else {
            rgba(TEXT, 0.012)
        };
        soft_light(ui, middle, well.w.min(well.h) / 2.0, 8, &[glow]);

        let unit = cape_unit(ui, well.h * 0.68);
        let (cape_w, cape_h) = (unit * CAPE_W as f32, unit * CAPE_H as f32);
        soft_ellipse(
            ui,
            (middle.0, middle.1 + cape_h / 2.0 + 1.5),
            cape_w * 1.5,
            0.22,
            rgba(0x000000, 0.07),
        );
        let art = choice.thumbnail();
        if art.is_empty() {
            let ghost = Rect::new(
                middle.0 - cape_w / 2.0,
                middle.1 - cape_h / 2.0,
                cape_w,
                cape_h,
            );
            ui.rect(
                ghost.x,
                ghost.y,
                ghost.w,
                ghost.h,
                rgba(TEXT, 0.05),
                unit * 0.6,
            );
            ui.stroke(
                ghost.x,
                ghost.y,
                ghost.w,
                ghost.h,
                rgba(TEXT, 0.18),
                unit * 0.6,
                0.6,
            );
            let icon = if picked || hovered {
                rgb(TEXT)
            } else {
                alpha(muted, 0.8)
            };
            cosmetics_icon(ui, middle, (cape_w * 0.26).max(3.0), icon);
        } else {
            cape_art(
                ui,
                art,
                middle,
                well.h * 0.68,
                if open { 1.0 } else { 0.35 },
            );
        }

        let corner = (well.x + well.w - 7.0, well.y + 7.0);
        if !open {
            ui.rect(
                corner.0 - 5.0,
                corner.1 - 5.0,
                10.0,
                10.0,
                rgba(0x05070a, 0.85),
                5.0,
            );
            lock_icon(ui, (corner.0, corner.1 + 0.4), 2.2, rgb(TEXT));
        } else if equipped {
            ui.rect(corner.0 - 5.0, corner.1 - 5.0, 10.0, 10.0, accent, 5.0);
            check_mark(ui, corner, 3.0, rgb(TEXT));
        }

        let text_x = card.x + WELL_PAD + 1.0;
        let name_y = well.y + well.h + 5.0;
        let name = fit(
            ui,
            choice.label(),
            name_size,
            Weight::SemiBold,
            card.w - 2.0 * WELL_PAD - 2.0,
        );
        let name_color = if open { rgb(TEXT) } else { muted };
        ui.text(
            text_x,
            name_y,
            &name,
            name_size,
            Weight::SemiBold,
            name_color,
        );
        let state_color = if equipped {
            self.palette.accent_text
        } else {
            alpha(muted, 0.85)
        };
        ui.text(
            text_x,
            name_y + ui.line_height(name_size) + 1.0,
            state_label(choice),
            state_size,
            Weight::Regular,
            state_color,
        );

        let edge = if picked {
            ui.stroke(
                card.x,
                card.y,
                card.w,
                card.h,
                alpha(accent, 0.9),
                CARD_RADIUS,
                1.0,
            );
            None
        } else if hovered {
            Some((rgba(TEXT, 0.3), 0.7))
        } else {
            Some((self.palette.card_edge, 0.5))
        };
        if let Some((color, width)) = edge {
            ui.stroke(card.x, card.y, card.w, card.h, color, CARD_RADIUS, width);
        }
        self.push(tile, hit);

        let button = Rect::new(
            card.x + WELL_PAD,
            card.y + card.h - WELL_PAD - CARD_BUTTON_H,
            card.w - 2.0 * WELL_PAD,
            CARD_BUTTON_H,
        );
        let action = Hit::CapeButton(choice);
        if equipped {
            ui.rect(
                button.x,
                button.y,
                button.w,
                button.h,
                alpha(accent, 0.14),
                4.0,
            );
            ui.stroke(
                button.x,
                button.y,
                button.w,
                button.h,
                alpha(accent, 0.4),
                4.0,
                0.6,
            );
            let line = ui.line_height(LABEL.size);
            let label = "Equipped";
            let width = LABEL.width(ui, label);
            LABEL.draw(
                ui,
                (
                    button.x + (button.w - width) / 2.0,
                    button.y + (button.h - line) / 2.0,
                ),
                label,
                self.palette.accent_text,
            );
        } else {
            match cape_action(choice, cosmetics::owned()) {
                CapeAction::Equip => self.button(ui, button, action, "Equip", true),
                CapeAction::Store => self.button(ui, button, action, "Use a code", false),
                CapeAction::Nothing => {
                    ui.rect(
                        button.x,
                        button.y,
                        button.w,
                        button.h,
                        rgba(TEXT, 0.03),
                        4.0,
                    );
                    let line = ui.line_height(LABEL.size);
                    let label = "Locked";
                    let width = LABEL.width(ui, label);
                    LABEL.draw(
                        ui,
                        (
                            button.x + (button.w - width) / 2.0,
                            button.y + (button.h - line) / 2.0,
                        ),
                        label,
                        alpha(muted, 0.6),
                    );
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_items_get_large_tiles_side_by_side() {
        let (columns, tile) = grid_layout(2, (260.0, 180.0));
        assert_eq!(columns, 2);
        assert!(tile >= 100.0, "tile {tile}");
        assert!(2.0 * tile + TILE_GAP <= 260.0);
        assert!(tile * TILE_RATIO <= 180.0);
    }

    #[test]
    fn tiles_never_grow_past_the_cap_or_shrink_below_the_minimum() {
        let (_, tile) = grid_layout(1, (600.0, 600.0));
        assert_eq!(tile, TILE_MAX_W);
        let (columns, tile) = grid_layout(40, (260.0, 120.0));
        assert!(tile >= TILE_MIN_W);
        assert!(columns as f32 * (tile + TILE_GAP) - TILE_GAP <= 260.0);
    }

    #[test]
    fn many_items_fit_without_scrolling_when_they_can() {
        let (columns, tile) = grid_layout(6, (300.0, 240.0));
        let rows = 6usize.div_ceil(columns);
        assert!(rows as f32 * (tile * TILE_RATIO + TILE_GAP) - TILE_GAP <= 240.0);
        assert!(columns as f32 * (tile + TILE_GAP) - TILE_GAP <= 300.0);
    }
}
