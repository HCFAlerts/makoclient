use std::cell::RefCell;
use std::sync::atomic::{AtomicU8, Ordering};

use mako_render::{Color, Ui, Weight};
use serde::{Deserialize, Serialize};

use crate::menu_theme::Palette;
use crate::widgets::Rect;

const BETA_CAPE_PNG: &[u8] = include_bytes!("../assets/capes/mako-beta.png");
const ROW_H: f32 = 24.0;
const ROW_GAP: f32 = 5.0;
const ROW_MARGIN: f32 = 8.0;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CapeChoice {
    MakoBeta,
    #[default]
    #[serde(other)]
    None,
}

impl CapeChoice {
    pub const ALL: [Self; 2] = [Self::None, Self::MakoBeta];

    pub fn label(self) -> &'static str {
        match self {
            Self::None => "None",
            Self::MakoBeta => "Mako Beta",
        }
    }

    fn hint(self) -> &'static str {
        match self {
            Self::None => "Use the cape from your Minecraft profile",
            Self::MakoBeta => "Comes with the beta",
        }
    }

    pub fn item(self) -> Option<&'static str> {
        match self {
            Self::None => None,
            Self::MakoBeta => Some("mako_beta"),
        }
    }

    pub fn from_item(item: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|choice| choice.item() == Some(item))
    }

    pub fn texture(self) -> Option<(&'static str, &'static [u8])> {
        match self {
            Self::None => None,
            Self::MakoBeta => Some(("mako-beta", BETA_CAPE_PNG)),
        }
    }

    fn index(self) -> u8 {
        match self {
            Self::None => 0,
            Self::MakoBeta => 1,
        }
    }

    fn from_index(index: u8) -> Self {
        match index {
            1 => Self::MakoBeta,
            _ => Self::None,
        }
    }
}

static CHOICE: AtomicU8 = AtomicU8::new(0);

pub fn current() -> CapeChoice {
    CapeChoice::from_index(CHOICE.load(Ordering::Relaxed))
}

pub fn set(choice: CapeChoice) {
    CHOICE.store(choice.index(), Ordering::Relaxed);
}

struct Layout {
    building: Vec<(Rect, CapeChoice)>,
    active: Vec<(Rect, CapeChoice)>,
    pointer: (f32, f32),
}

thread_local! {
    static LAYOUT: RefCell<Layout> = const {
        RefCell::new(Layout {
            building: Vec::new(),
            active: Vec::new(),
            pointer: (-1.0, -1.0),
        })
    };
}

fn alpha(color: Color, amount: f32) -> Color {
    [color[0], color[1], color[2], color[3] * amount]
}

pub fn draw(ui: &mut Ui, area: Rect, palette: &Palette) {
    let selected = current();
    LAYOUT.with(|layout| {
        let mut layout = layout.borrow_mut();
        let pointer = layout.pointer;
        for (n, &choice) in CapeChoice::ALL.iter().enumerate() {
            let y = area.y + n as f32 * (ROW_H + ROW_GAP);
            let rect = Rect::new(area.x, y, (area.w - ROW_MARGIN).max(0.0), ROW_H);
            let fill = if choice == selected {
                alpha(palette.accent, 0.85)
            } else if rect.contains(pointer) {
                palette.card_hover
            } else {
                palette.card
            };
            ui.rect(rect.x, rect.y, rect.w, rect.h, fill, 4.0);
            let line = ui.line_height(5.8);
            ui.text(
                rect.x + 8.0,
                rect.y + 3.0,
                choice.label(),
                5.8,
                Weight::SemiBold,
                palette.accent_text,
            );
            ui.text(
                rect.x + 8.0,
                rect.y + 3.0 + line,
                choice.hint(),
                4.4,
                Weight::Regular,
                palette.muted,
            );
            layout.building.push((rect, choice));
        }
    });
}

pub fn end_frame() {
    LAYOUT.with(|layout| {
        let layout = &mut *layout.borrow_mut();
        layout.active = std::mem::take(&mut layout.building);
    });
}

pub fn pointer(x: f32, y: f32) {
    LAYOUT.with(|layout| layout.borrow_mut().pointer = (x, y));
}

pub fn click() -> bool {
    let hit = LAYOUT.with(|layout| {
        let layout = layout.borrow();
        let pointer = layout.pointer;
        layout
            .active
            .iter()
            .find(|(rect, _)| rect.contains(pointer))
            .map(|&(_, choice)| choice)
    });
    match hit {
        Some(choice) => {
            set(choice);
            true
        }
        None => false,
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn the_beta_cape_texture_is_a_valid_cape() {
        let (_, bytes) = CapeChoice::MakoBeta.texture().unwrap();
        let image = mako_assets::player_cape(bytes).unwrap();
        assert_eq!((image.width, image.height), (64, 32));
    }

    #[test]
    fn indexes_round_trip_and_unknown_means_none() {
        for choice in CapeChoice::ALL {
            assert_eq!(CapeChoice::from_index(choice.index()), choice);
        }
        assert_eq!(CapeChoice::from_index(200), CapeChoice::None);
    }

    #[test]
    fn names_round_trip_and_unknown_names_mean_none() {
        for choice in CapeChoice::ALL {
            let text = serde_json::to_string(&choice).unwrap();
            assert_eq!(serde_json::from_str::<CapeChoice>(&text).unwrap(), choice);
        }
        let unknown = serde_json::from_str::<CapeChoice>("\"gold\"").unwrap();
        assert_eq!(unknown, CapeChoice::None);
    }
}
