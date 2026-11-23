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

    fn locked_hint(self) -> &'static str {
        match self {
            Self::None => "",
            Self::MakoBeta => "Get beta access to unlock it",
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
static OWNED: AtomicU8 = AtomicU8::new(0);

const OWNED_KNOWN: u8 = 1;
const OWNED_BETA: u8 = 2;
const OWNED_MAKO_BETA: u8 = 4;

pub const BETA: &str = "beta";

pub fn current() -> CapeChoice {
    CapeChoice::from_index(CHOICE.load(Ordering::Relaxed))
}

pub fn set(choice: CapeChoice) {
    CHOICE.store(choice.index(), Ordering::Relaxed);
}

pub fn effective() -> CapeChoice {
    let choice = current();
    if unlocked(choice) {
        choice
    } else {
        CapeChoice::None
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Owned(u8);

impl Owned {
    pub fn from_items<'a>(items: impl IntoIterator<Item = &'a str>) -> Self {
        let mut bits = OWNED_KNOWN;
        for item in items {
            bits |= match item {
                BETA => OWNED_BETA,
                "mako_beta" => OWNED_MAKO_BETA,
                _ => 0,
            };
        }
        Self(bits)
    }

    pub fn has(self, item: &str) -> bool {
        let bit = match item {
            BETA => OWNED_BETA,
            "mako_beta" => OWNED_MAKO_BETA,
            _ => return false,
        };
        self.0 & bit != 0
    }
}

pub fn set_owned(owned: Owned) {
    OWNED.store(owned.0, Ordering::Relaxed);
}

pub fn owned() -> Option<Owned> {
    let bits = OWNED.load(Ordering::Relaxed);
    (bits & OWNED_KNOWN != 0).then_some(Owned(bits))
}

pub fn unlocked(choice: CapeChoice) -> bool {
    unlocked_in(choice, owned())
}

pub fn unlocked_in(choice: CapeChoice, owned: Option<Owned>) -> bool {
    match (choice.item(), owned) {
        (None, _) | (_, None) => true,
        (Some(item), Some(owned)) => owned.has(item),
    }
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
            let open = unlocked(choice);
            let fill = if open && choice == selected {
                alpha(palette.accent, 0.85)
            } else if open && rect.contains(pointer) {
                palette.card_hover
            } else {
                palette.card
            };
            ui.rect(rect.x, rect.y, rect.w, rect.h, fill, 4.0);
            let line = ui.line_height(5.8);
            let (title, hint) = if open {
                (palette.accent_text, choice.hint())
            } else {
                (palette.muted, choice.locked_hint())
            };
            ui.text(
                rect.x + 8.0,
                rect.y + 3.0,
                choice.label(),
                5.8,
                Weight::SemiBold,
                title,
            );
            ui.text(
                rect.x + 8.0,
                rect.y + 3.0 + line,
                hint,
                4.4,
                Weight::Regular,
                palette.muted,
            );
            if !open {
                continue;
            }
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
    fn owned_items_lock_capes_only_once_known() {
        let none = Owned::from_items([]);
        assert!(!none.has("mako_beta"));
        assert!(!none.has(BETA));
        let beta = Owned::from_items(["beta", "mako_beta", "future"]);
        assert!(beta.has(BETA) && beta.has("mako_beta"));
        assert!(!beta.has("future"));

        assert!(unlocked_in(CapeChoice::MakoBeta, None));
        assert!(!unlocked_in(CapeChoice::MakoBeta, Some(none)));
        assert!(unlocked_in(CapeChoice::None, Some(none)));
        assert!(unlocked_in(CapeChoice::MakoBeta, Some(beta)));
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
