use mako_render::{Ui, Weight, rgb, rgba};
use winit::keyboard::KeyCode;

use crate::widgets::Rect;

const ACTIONS: [Action; 4] = [
    Action::Resume,
    Action::Options,
    Action::Screenshot,
    Action::ToggleHud,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Resume,
    Options,
    Screenshot,
    ToggleHud,
}

fn layout(size: (f32, f32)) -> (Rect, [Rect; 4]) {
    let width = size.0.max(1.0);
    let height = size.1.max(1.0);
    let panel_w = width.min(248.0).min((width - 32.0).max(1.0));
    let panel_h = height.min(190.0).min((height - 24.0).max(1.0));
    let panel = Rect::new(
        ((width - panel_w) * 0.5).max(0.0),
        ((height - panel_h) * 0.5).max(0.0),
        panel_w,
        panel_h,
    );
    let inset_x = 16.0_f32.min(panel_w * 0.06).max(0.0);
    let inset_y = 12.0_f32.min(panel_h * 0.06).max(0.0);
    let gap = 8.0_f32.min(panel_h * 0.025).max(0.0);
    let header_h = 36.0_f32.min(panel_h * 0.2);
    let available = (panel_h - header_h - 2.0 * inset_y - 3.0 * gap).max(0.0);
    let row_h = (available / 4.0).min(44.0).floor();
    let rows = std::array::from_fn(|index| {
        Rect::new(
            panel.x + inset_x,
            panel.y + inset_y + header_h + index as f32 * (row_h + gap),
            (panel_w - 2.0 * inset_x).max(0.0),
            row_h,
        )
    });
    (panel, rows)
}

#[derive(Debug, Clone, Copy, Default)]
pub struct QuickMenu {
    focused: usize,
}

impl QuickMenu {
    pub fn draw(&self, ui: &mut Ui, cursor: (f32, f32), hud_hidden: bool) {
        let (panel, rows) = layout(ui.size());
        ui.rect(
            0.0,
            0.0,
            ui.size().0,
            ui.size().1,
            rgba(0x05070b, 0.58),
            0.0,
        );
        ui.rect(
            panel.x,
            panel.y,
            panel.w,
            panel.h,
            rgba(0x0f1217, 0.97),
            8.0,
        );
        if panel.h >= 48.0 {
            let title_y = panel.y + 12.0_f32.min(panel.h * 0.04);
            ui.text(
                panel.x + 18.0_f32.min(panel.w * 0.06),
                title_y,
                "Quick Menu",
                16.0_f32.min(panel.h * 0.06),
                Weight::SemiBold,
                rgb(0xeef4fa),
            );
        }
        for (index, (action, row)) in ACTIONS.into_iter().zip(rows).enumerate() {
            let hovered = row.contains(cursor);
            let focused = index == self.focused;
            let fill = if focused || hovered {
                rgba(0x0772fe, if focused { 0.26 } else { 0.16 })
            } else {
                rgb(0x151a21)
            };
            ui.rect(row.x, row.y, row.w, row.h, fill, 6.0);
            if focused {
                ui.rect(row.x, row.y, 2.0_f32.min(row.w), row.h, rgb(0x0772fe), 1.0);
            }
            let label = match action {
                Action::Resume => "Resume",
                Action::Options => "Options",
                Action::Screenshot => "Screenshot",
                Action::ToggleHud if hud_hidden => "Show HUD",
                Action::ToggleHud => "Hide HUD",
            };
            let text_size = 13.0_f32.min(row.h * 0.36);
            if row.h > 0.0 && row.w > 0.0 && text_size > 0.0 {
                ui.text(
                    row.x + 14.0_f32.min(row.w * 0.08),
                    row.y + (row.h - ui.line_height(text_size)) * 0.5,
                    label,
                    text_size,
                    Weight::SemiBold,
                    rgb(0xeef4fa),
                );
            }
        }
    }

    pub fn click(&self, size: (f32, f32), cursor: (f32, f32)) -> Option<Action> {
        let (_, rows) = layout(size);
        rows.into_iter()
            .zip(ACTIONS)
            .find_map(|(row, action)| row.contains(cursor).then_some(action))
    }

    pub fn key(&mut self, code: KeyCode, reverse: bool) -> Option<Action> {
        match code {
            KeyCode::Tab if reverse => {
                self.focused = (self.focused + ACTIONS.len() - 1) % ACTIONS.len()
            }
            KeyCode::Tab | KeyCode::ArrowDown => self.focused = (self.focused + 1) % ACTIONS.len(),
            KeyCode::ArrowUp => self.focused = (self.focused + ACTIONS.len() - 1) % ACTIONS.len(),
            KeyCode::Enter | KeyCode::NumpadEnter | KeyCode::Space => {
                return Some(ACTIONS[self.focused]);
            }
            _ => {}
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::{Action, QuickMenu, layout};
    use winit::keyboard::KeyCode;

    #[test]
    fn keyboard_focus_cycles_and_activates_actions() {
        let mut menu = QuickMenu::default();
        assert_eq!(menu.key(KeyCode::Enter, false), Some(Action::Resume));
        assert_eq!(menu.key(KeyCode::ArrowUp, false), None);
        assert_eq!(menu.key(KeyCode::Enter, false), Some(Action::ToggleHud));
        assert_eq!(menu.key(KeyCode::Tab, true), None);
        assert_eq!(menu.key(KeyCode::Enter, false), Some(Action::Screenshot));
        assert_eq!(menu.key(KeyCode::Tab, false), None);
        assert_eq!(menu.key(KeyCode::Enter, false), Some(Action::ToggleHud));
    }

    #[test]
    fn hit_rectangles_match_rows_and_fit_small_windows() {
        let menu = QuickMenu::default();
        let (panel, rows) = layout((320.0, 240.0));
        assert!(panel.x > 0.0 && panel.y > 0.0);
        for (row, action) in rows.into_iter().zip([
            Action::Resume,
            Action::Options,
            Action::Screenshot,
            Action::ToggleHud,
        ]) {
            assert!(row.x >= panel.x && row.y >= panel.y);
            assert!(row.x + row.w <= panel.x + panel.w);
            assert!(row.y + row.h <= panel.y + panel.h);
            let center = (row.x + row.w / 2.0, row.y + row.h / 2.0);
            assert_eq!(menu.click((320.0, 240.0), center), Some(action));
        }
        assert_eq!(menu.click((320.0, 240.0), (0.0, 0.0)), None);
        assert_eq!(menu.click((320.0, 240.0), (panel.x, panel.y)), None);
    }

    #[test]
    fn compact_layout_stays_inside_viewport_without_row_overlap() {
        for size in [
            (320.0, 240.0),
            (480.0, 270.0),
            (120.0, 80.0),
            (320.0, 28.0),
            (24.0, 240.0),
            (1.0, 1.0),
        ] {
            let (panel, rows) = layout(size);
            assert!(panel.x >= 0.0 && panel.y >= 0.0);
            assert!(panel.x + panel.w <= size.0.max(1.0));
            assert!(panel.y + panel.h <= size.1.max(1.0));
            for row in rows {
                assert!(row.x >= panel.x && row.y >= panel.y);
                assert!(row.x + row.w <= panel.x + panel.w);
                assert!(row.y + row.h <= panel.y + panel.h);
            }
            for pair in rows.windows(2) {
                assert!(pair[0].y + pair[0].h <= pair[1].y);
            }
        }
        let short_size = (320.0, 28.0);
        let (_, short_rows) = layout(short_size);
        assert!(short_rows.iter().all(|row| row.h == 0.0));
        let menu = QuickMenu::default();
        assert_eq!(menu.click(short_size, (160.0, 14.0)), None);
    }
}
