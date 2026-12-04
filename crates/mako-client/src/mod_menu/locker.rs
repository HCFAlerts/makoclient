use std::sync::Arc;

use mako_render::{Color, Ui, Weight, rgb, rgba};

use super::{
    CARD_RADIUS, DANGER, Glyph, Hit, ModMenu, STORE_BUTTON_H, TEXT, alpha, cosmetics_icon, fit,
    lock_icon, outline,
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

const STAGE_SHARE: f32 = 0.4;
const STAGE_MIN_W: f32 = 150.0;
const STAGE_MAX_W: f32 = 380.0;
const COLUMN_GAP: f32 = 18.0;
const TILE_GAP: f32 = 6.0;
const TILE_RATIO: f32 = 1.45;
const TILE_MIN_W: f32 = 60.0;
const TILE_MAX_W: f32 = 96.0;
const TILE_PAD: f32 = 6.0;
const TAB_SIZE: f32 = 6.6;
const TABS_H: f32 = 20.0;
const ENTER_CODE_W: f32 = 70.0;
const SERVER_NOTE: &str = "This server turns cosmetics off. Others will not see yours here.";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum CapeAction {
    Equip,
    Store,
    Nothing,
}

pub(super) fn cape_action(choice: CapeChoice, owned: Option<&cosmetics::Owned>) -> CapeAction {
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

fn items(tab: usize) -> Arc<[CapeChoice]> {
    match tab {
        0 => CapeChoice::listed(),
        _ => Arc::from([]),
    }
}

fn cape_unit(ui: &Ui, height: f32) -> f32 {
    let scale = ui.scale().max(1.0);
    ((height * scale / CAPE_H as f32).floor() / scale).max(1.0 / scale)
}

pub(super) fn cape_art(
    ui: &mut Ui,
    choice: CapeChoice,
    center: (f32, f32),
    height: f32,
    opacity: f32,
) {
    let scale = ui.scale().max(1.0);
    let snap = |v: f32| (v * scale).round() / scale;
    if let Some(slot) = cosmetics::hd_face(choice) {
        let face_h = (height * scale).floor() / scale;
        let face_w = face_h * CAPE_W as f32 / CAPE_H as f32;
        ui.cape_face(
            snap(center.0 - face_w / 2.0),
            snap(center.1 - face_h / 2.0),
            face_w,
            face_h,
            slot,
            rgba(0xffffff, opacity),
        );
        return;
    }
    let unit = cape_unit(ui, height);
    let left = center.0 - unit * CAPE_W as f32 / 2.0;
    let top = center.1 - unit * CAPE_H as f32 / 2.0;
    for &(px, py, span, color) in choice.thumbnail().iter() {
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

impl ModMenu {
    pub(super) fn draw_locker(&mut self, ui: &mut Ui, body: Rect, mods: &Mods, gui_scale: f32) {
        let top = self.draw_locker_tabs(ui, body);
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
        self.draw_locker_stage(ui, stage, gui_scale, mods.cosmetics_allowed());
    }

    fn draw_locker_tabs(&mut self, ui: &mut Ui, body: Rect) -> f32 {
        let mut x = body.x;
        for (i, (label, _)) in TABS.iter().enumerate() {
            let hit = Hit::LockerTab(i);
            let active = self.locker_tab == i;
            let w = ui.text_width(label, TAB_SIZE, Weight::SemiBold);
            let rect = Rect::new(x, body.y, w, ui.line_height(TAB_SIZE) + 3.0);
            let color = if active || self.is_hovered(hit) {
                rgb(TEXT)
            } else {
                self.palette.muted
            };
            ui.text(x, body.y, label, TAB_SIZE, Weight::SemiBold, color);
            if active {
                ui.rect(x, rect.y + rect.h - 1.0, w, 1.0, self.palette.accent, 0.5);
            }
            if self.is_focused(hit) {
                outline(ui, rect, self.palette.accent, 2.0);
            }
            self.push(rect, hit);
            x += w + 14.0;
        }
        body.y + TABS_H
    }

    fn draw_locker_items(&mut self, ui: &mut Ui, col: Rect) {
        let list = items(self.locker_tab.min(TABS.len() - 1));
        let (columns, tile_w) = grid_layout(list.len(), (col.w, col.h));
        let tile_h = (tile_w * TILE_RATIO).floor();
        let rows = list.len().div_ceil(columns);
        let content = (rows as f32 * (tile_h + TILE_GAP) - TILE_GAP).max(0.0);
        self.list_scroll.set_max(content - col.h);
        let offset = self.list_scroll.offset();
        self.set_clip(ui, Some(col));
        for (n, &choice) in list.iter().enumerate() {
            let tile = Rect::new(
                col.x + (n % columns) as f32 * (tile_w + TILE_GAP),
                col.y + (n / columns) as f32 * (tile_h + TILE_GAP) - offset,
                tile_w,
                tile_h,
            );
            if tile.y + tile.h >= col.y && tile.y <= col.y + col.h {
                self.draw_locker_tile(ui, tile, choice);
            }
        }
        self.set_clip(ui, None);
        self.scrollbar(
            ui,
            Rect::new(col.x + col.w - 2.5, col.y, 2.5, col.h),
            self.list_scroll,
            content,
        );
    }

    fn draw_locker_tile(&mut self, ui: &mut Ui, tile: Rect, choice: CapeChoice) {
        let muted = self.palette.muted;
        let accent = self.palette.accent;
        let hit = Hit::Cape(choice);
        let open = cosmetics::unlocked(choice);
        let equipped = choice == cosmetics::effective();
        if self.is_hovered(hit) {
            ui.rect(
                tile.x,
                tile.y,
                tile.w,
                tile.h,
                rgba(TEXT, 0.05),
                CARD_RADIUS,
            );
        }
        if equipped {
            ui.stroke(tile.x, tile.y, tile.w, tile.h, accent, CARD_RADIUS, 1.0);
        }
        if self.is_focused(hit) {
            outline(ui, tile, accent, CARD_RADIUS);
        }

        let name_size = 6.0;
        let state_size = 4.8;
        let text_h = ui.line_height(name_size) + ui.line_height(state_size) + 1.0;
        let art = Rect::new(
            tile.x + TILE_PAD,
            tile.y + TILE_PAD,
            tile.w - 2.0 * TILE_PAD,
            (tile.h - 3.0 * TILE_PAD - text_h).max(0.0),
        );
        let middle = (art.x + art.w / 2.0, art.y + art.h / 2.0);
        if cosmetics::hd_face(choice).is_none() && choice.thumbnail().is_empty() {
            cosmetics_icon(ui, middle, (art.h * 0.16).max(3.0), muted);
        } else {
            cape_art(ui, choice, middle, art.h, if open { 1.0 } else { 0.4 });
        }
        if !open {
            lock_icon(ui, (art.x + art.w - 3.0, art.y + 3.0), 2.2, muted);
        }

        let text_x = tile.x + TILE_PAD;
        let text_w = tile.w - 2.0 * TILE_PAD;
        let mut y = art.y + art.h + TILE_PAD;
        let name = fit(ui, &choice.label(), name_size, Weight::SemiBold, text_w);
        let name_color = if open { rgb(TEXT) } else { muted };
        ui.text(text_x, y, &name, name_size, Weight::SemiBold, name_color);
        y += ui.line_height(name_size) + 1.0;
        let (state, color) = if equipped {
            ("Equipped", self.palette.accent_text)
        } else if open {
            ("Click to wear", alpha(muted, 0.7))
        } else {
            ("Locked", alpha(muted, 0.7))
        };
        ui.text(text_x, y, state, state_size, Weight::Regular, color);
        self.push(tile, hit);
    }

    fn draw_locker_stage(&mut self, ui: &mut Ui, stage: Rect, gui_scale: f32, allowed: bool) {
        let muted = self.palette.muted;
        let shown = match self.hovered {
            Some(Hit::Cape(choice)) => choice,
            _ => self.locker_pick,
        };
        let open = cosmetics::unlocked(shown);
        let picked = self.locker_pick;
        let code = !cosmetics::unlocked(picked) && picked.offer() == Some(Offer::Code);
        let name_size = 7.4;
        let hint_size = 5.0;
        let info_h = ui.line_height(name_size)
            + 2.0
            + ui.line_height(hint_size)
            + if code { 8.0 + STORE_BUTTON_H } else { 0.0 }
            + if allowed {
                0.0
            } else {
                4.0 + ui.line_height(4.8)
            };
        let model = Rect::new(
            stage.x,
            stage.y,
            stage.w,
            (stage.h - info_h - 10.0).max(0.0),
        );
        let center_x = model.x + model.w / 2.0;
        let model_h = (model.h * 0.9).min(model.w * 1.6);
        self.push(model, Hit::LockerStage);
        ui.split_for_models();
        self.locker_preview = Some(LockerPreview::new(
            ui,
            (center_x, model.y + model.h * 0.96),
            model_h,
            self.locker_yaw,
            shown,
            gui_scale,
        ));

        let mut y = model.y + model.h + 10.0;
        let line = |ui: &mut Ui, y: f32, text: &str, size: f32, weight: Weight, color: Color| {
            let text = fit(ui, text, size, weight, stage.w);
            let w = ui.text_width(&text, size, weight);
            ui.text(center_x - w / 2.0, y, &text, size, weight, color);
        };
        line(
            ui,
            y,
            &shown.label(),
            name_size,
            Weight::SemiBold,
            rgb(TEXT),
        );
        y += ui.line_height(name_size) + 2.0;
        let hint = if open {
            shown.hint()
        } else {
            shown.locked_hint()
        };
        line(ui, y, &hint, hint_size, Weight::Regular, muted);
        y += ui.line_height(hint_size);
        if code {
            let button = Rect::new(
                center_x - ENTER_CODE_W / 2.0,
                y + 8.0,
                ENTER_CODE_W,
                STORE_BUTTON_H,
            );
            self.button(ui, button, Hit::CapeButton(picked), "Enter code", true);
            y = button.y + button.h;
        }
        if !allowed {
            line(ui, y + 4.0, SERVER_NOTE, 4.8, Weight::Regular, rgb(DANGER));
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
        assert_eq!(tile, TILE_MAX_W);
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
