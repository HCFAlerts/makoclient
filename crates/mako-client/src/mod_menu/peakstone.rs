use mako_peakstone::mods::{ModView, Reach};
use mako_render::{Ui, Weight, rgb};

use super::{
    CARD_RADIUS, DANGER, GAP, Hit, ModMenu, Page, SEARCH_H, TEXT, centered_text, contains_query,
    fit,
};
use crate::peakstone_mods::{GAME_VERSION, Status};
use crate::widgets::Rect;

const ROW_H: f32 = 30.0;
const ROW_GAP: f32 = 5.0;
const HEAD_H: f32 = 16.0;
const BUTTON_W: f32 = 46.0;
const BUTTON_H: f32 = 16.0;
const TOP_BUTTON_W: f32 = 50.0;

/// What the player asked for on the Peakstone page. The game does it and refreshes the page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PeakstoneAction {
    Refresh,
    Reload,
    OpenFolder,
    Toggle(String, bool),
    Remove(String, bool),
    Install(String),
}

/// The Peakstone page's data: what runs in the game and the catalog, filled by the game.
#[derive(Debug, Default)]
pub struct PeakstoneView {
    pub installed: Vec<Status>,
    pub catalog: Vec<ModView>,
    pub reach: Option<Reach>,
    pub busy: Option<String>,
    action: Option<PeakstoneAction>,
}

enum Row {
    Head(&'static str, usize),
    Installed(usize),
    Catalog(usize),
    Note(String),
}

fn catalog_button(view: &ModView) -> Option<(&'static str, bool)> {
    match (&view.installed, &view.version) {
        (None, Some(_)) => Some(("Install", true)),
        (Some(have), Some(newest)) if have != newest => Some(("Update", true)),
        (Some(_), _) => None,
        (None, None) => Some(("No 1.8.9", false)),
    }
}

impl ModMenu {
    pub fn peakstone_visible(&self) -> bool {
        self.open && self.page == Page::Peakstone
    }

    pub fn peakstone_view(&mut self) -> &mut PeakstoneView {
        &mut self.peakstone
    }

    pub fn take_peakstone_action(&mut self) -> Option<PeakstoneAction> {
        self.peakstone.action.take()
    }

    pub(super) fn open_peakstone(&mut self) {
        self.peakstone.action = Some(PeakstoneAction::Refresh);
    }

    pub(super) fn peakstone_hit(&mut self, hit: Hit) {
        let view = &self.peakstone;
        let action = match hit {
            Hit::PeakstoneReload => Some(PeakstoneAction::Reload),
            Hit::PeakstoneFolder => Some(PeakstoneAction::OpenFolder),
            Hit::PeakstoneToggle(i) => view
                .installed
                .get(i)
                .map(|s| PeakstoneAction::Toggle(s.id.clone(), !s.enabled)),
            Hit::PeakstoneRemove(i) => view
                .installed
                .get(i)
                .map(|s| PeakstoneAction::Remove(s.id.clone(), s.local)),
            Hit::PeakstoneInstall(i) => view
                .catalog
                .get(i)
                .filter(|m| catalog_button(m).is_some_and(|(_, active)| active))
                .map(|m| PeakstoneAction::Install(m.id.clone())),
            _ => None,
        };
        if self.peakstone.busy.is_none() || matches!(action, Some(PeakstoneAction::Toggle(..))) {
            self.peakstone.action = action;
        }
    }

    fn peakstone_rows(&self) -> Vec<Row> {
        let query = &self.query;
        let view = &self.peakstone;
        let installed: Vec<usize> = (0..view.installed.len())
            .filter(|&i| {
                let s = &view.installed[i];
                contains_query(&s.name, query) || contains_query(&s.id, query)
            })
            .collect();
        let catalog: Vec<usize> = (0..view.catalog.len())
            .filter(|&i| {
                let m = &view.catalog[i];
                contains_query(&m.name, query)
                    || contains_query(&m.summary, query)
                    || contains_query(&m.author, query)
                    || m.categories.iter().any(|c| contains_query(c, query))
            })
            .collect();
        let mut rows = vec![Row::Head("Installed", installed.len())];
        if installed.is_empty() {
            rows.push(Row::Note(if view.installed.is_empty() {
                "No Peakstone mods yet. Install one below, or put a .mpk file in the folder and press Reload."
                    .to_owned()
            } else {
                "No installed mod matches your search.".to_owned()
            }));
        }
        rows.extend(installed.into_iter().map(Row::Installed));
        rows.push(Row::Head("Peakstone catalog", catalog.len()));
        let note = match view.reach {
            None => Some("Loading the catalog...".to_owned()),
            Some(Reach::Unavailable) => Some("The Peakstone catalog opens soon.".to_owned()),
            Some(_) if view.catalog.is_empty() => Some("No mods in the catalog yet.".to_owned()),
            Some(_) if catalog.is_empty() => Some("No catalog mod matches your search.".to_owned()),
            Some(_) => None,
        };
        rows.extend(note.map(Row::Note));
        rows.extend(catalog.into_iter().map(Row::Catalog));
        rows
    }

    pub(super) fn draw_peakstone(&mut self, ui: &mut Ui, body: Rect) {
        let search_w = body.w - 2.0 * (TOP_BUTTON_W + GAP);
        let search = Rect::new(body.x, body.y, search_w, SEARCH_H);
        self.set_clip(ui, Some(search));
        self.draw_search(ui, search);
        self.set_clip(ui, None);
        let reload = Rect::new(search.x + search_w + GAP, body.y, TOP_BUTTON_W, SEARCH_H);
        self.button(ui, reload, Hit::PeakstoneReload, "Reload", false);
        let folder = Rect::new(
            reload.x + TOP_BUTTON_W + GAP,
            body.y,
            TOP_BUTTON_W,
            SEARCH_H,
        );
        self.button(ui, folder, Hit::PeakstoneFolder, "Folder", false);

        let mut top = body.y + SEARCH_H + GAP;
        if let Some(busy) = self.peakstone.busy.clone() {
            ui.text(
                body.x + 2.0,
                top,
                &busy,
                5.2,
                Weight::Regular,
                self.palette.accent_text,
            );
            top += ui.line_height(5.2) + 3.0;
        }
        let list = Rect::new(body.x, top, body.w - 8.0, body.y + body.h - top);
        let rows = self.peakstone_rows();
        let height = |row: &Row| match row {
            Row::Head(..) => HEAD_H,
            Row::Note(_) => ROW_H * 0.8,
            _ => ROW_H,
        };
        let content: f32 = rows.iter().map(|r| height(r) + ROW_GAP).sum::<f32>() - ROW_GAP;
        self.list_scroll.set_max(content - list.h);
        let mut y = list.y - self.list_scroll.offset();
        self.set_clip(ui, Some(list));
        for row in &rows {
            let h = height(row);
            if y + h >= list.y && y <= list.y + list.h {
                let rect = Rect::new(list.x, y, list.w, h);
                match row {
                    Row::Head(title, count) => {
                        self.section(
                            ui,
                            (rect.x, rect.y + 2.0),
                            rect.w,
                            &format!("{title} ({count})"),
                        );
                    }
                    Row::Note(text) => {
                        ui.rect(
                            rect.x,
                            rect.y,
                            rect.w,
                            rect.h,
                            self.palette.card,
                            CARD_RADIUS,
                        );
                        let text = fit(ui, text, 5.4, Weight::Regular, rect.w - 16.0);
                        centered_text(ui, rect, &text, 5.4, Weight::Regular, self.palette.muted);
                    }
                    Row::Installed(i) => self.installed_row(ui, rect, *i),
                    Row::Catalog(i) => self.catalog_row(ui, rect, *i),
                }
            }
            y += h + ROW_GAP;
        }
        self.set_clip(ui, None);
        self.scrollbar(
            ui,
            Rect::new(body.x + body.w - 2.5, list.y, 2.5, list.h),
            self.list_scroll,
            content,
        );
    }

    fn two_lines(
        &mut self,
        ui: &mut Ui,
        rect: Rect,
        title: &str,
        line: &str,
        line_color: [f32; 4],
        room: f32,
    ) {
        ui.rect(
            rect.x,
            rect.y,
            rect.w,
            rect.h,
            self.palette.card,
            CARD_RADIUS,
        );
        let title = fit(ui, title, 6.0, Weight::SemiBold, room);
        let line = fit(ui, line, 5.0, Weight::Regular, room);
        let top = rect.y + (rect.h - ui.line_height(6.0) - ui.line_height(5.0)) / 2.0;
        ui.text(rect.x + 10.0, top, &title, 6.0, Weight::SemiBold, rgb(TEXT));
        ui.text(
            rect.x + 10.0,
            top + ui.line_height(6.0),
            &line,
            5.0,
            Weight::Regular,
            line_color,
        );
    }

    fn installed_row(&mut self, ui: &mut Ui, rect: Rect, i: usize) {
        let Some(status) = self.peakstone.installed.get(i).cloned() else {
            return;
        };
        let (line, color) = match &status.problem {
            Some(problem) => (problem.clone(), rgb(DANGER)),
            None if status.local => (
                format!("Your mod, version {}", status.version),
                self.palette.muted,
            ),
            None => (format!("Version {}", status.version), self.palette.muted),
        };
        let controls = super::SWITCH_W + BUTTON_W + 3.0 * GAP;
        self.two_lines(
            ui,
            rect,
            &status.name,
            &line,
            color,
            rect.w - controls - 10.0,
        );
        let remove = Rect::new(
            rect.x + rect.w - GAP - BUTTON_W,
            rect.y + (rect.h - BUTTON_H) / 2.0,
            BUTTON_W,
            BUTTON_H,
        );
        self.button(ui, remove, Hit::PeakstoneRemove(i), "Remove", false);
        let switch = Rect::new(
            remove.x - GAP - super::SWITCH_W,
            rect.y + (rect.h - super::SWITCH_H) / 2.0,
            super::SWITCH_W,
            super::SWITCH_H,
        );
        self.toggle(ui, switch, Hit::PeakstoneToggle(i), status.enabled);
    }

    fn catalog_row(&mut self, ui: &mut Ui, rect: Rect, i: usize) {
        let Some(view) = self.peakstone.catalog.get(i).cloned() else {
            return;
        };
        let line = match (view.author.is_empty(), view.summary.is_empty()) {
            (false, false) => format!("by {} · {}", view.author, view.summary),
            (false, true) => format!("by {}", view.author),
            _ => view.summary.clone(),
        };
        self.two_lines(
            ui,
            rect,
            &view.name,
            &line,
            self.palette.muted,
            rect.w - BUTTON_W - 3.0 * GAP,
        );
        let button = Rect::new(
            rect.x + rect.w - GAP - BUTTON_W,
            rect.y + (rect.h - BUTTON_H) / 2.0,
            BUTTON_W,
            BUTTON_H,
        );
        match catalog_button(&view) {
            Some((label, true)) => self.button(ui, button, Hit::PeakstoneInstall(i), label, true),
            Some((_, false)) => {
                let label = format!("Not for {GAME_VERSION}");
                let label = fit(ui, &label, 5.0, Weight::Regular, BUTTON_W + 10.0);
                centered_text(ui, button, &label, 5.0, Weight::Regular, self.palette.muted);
            }
            None => centered_text(
                ui,
                button,
                "Installed",
                5.0,
                Weight::Regular,
                self.palette.muted,
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn view(installed: Option<&str>, version: Option<&str>) -> ModView {
        ModView {
            id: "x".to_owned(),
            name: "X".to_owned(),
            summary: String::new(),
            author: String::new(),
            categories: Vec::new(),
            permissions: Vec::new(),
            version: version.map(str::to_owned),
            installed: installed.map(str::to_owned),
            local: false,
            has_icon: false,
        }
    }

    #[test]
    fn the_catalog_button_follows_what_is_installed() {
        assert_eq!(
            catalog_button(&view(None, Some("1.0"))),
            Some(("Install", true))
        );
        assert_eq!(
            catalog_button(&view(Some("1.0"), Some("1.1"))),
            Some(("Update", true))
        );
        assert_eq!(catalog_button(&view(Some("1.1"), Some("1.1"))), None);
        assert_eq!(
            catalog_button(&view(None, None)).map(|(_, a)| a),
            Some(false)
        );
    }
}
