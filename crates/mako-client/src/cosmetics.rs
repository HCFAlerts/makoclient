use std::cell::RefCell;
use std::sync::atomic::{AtomicU8, AtomicU32, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};

use mako_render::{Color, Ui, Weight, rgb};
use serde::{Deserialize, Serialize};

use crate::menu_theme::Palette;
use crate::widgets::Rect;

const ROW_H: f32 = 24.0;
const TWO_COLUMNS: f32 = 240.0;
const SWATCH: f32 = 1.2;
const CHOSEN_TEXT: u32 = 0xff_ff_ff;
const LOCKED_ALPHA: f32 = 0.45;
const ROW_GAP: f32 = 5.0;
const ROW_MARGIN: f32 = 8.0;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CapeChoice {
    MakoBeta,
    Invited,
    Abyss,
    Koi,
    Storm,
    Sunset,
    #[default]
    #[serde(other)]
    None,
}

struct CapeInfo {
    label: &'static str,
    hint: &'static str,
    locked: &'static str,
    item: &'static str,
    key: &'static str,
    png: &'static [u8],
}

const SOON: &str = "Not available yet";

static MAKO_BETA: CapeInfo = CapeInfo {
    label: "Mako Beta",
    hint: "Comes with the beta",
    locked: "Get beta access to unlock it",
    item: "mako_beta",
    key: "mako-beta",
    png: include_bytes!("../assets/capes/mako-beta.png"),
};
static INVITED: CapeInfo = CapeInfo {
    label: "Invited",
    hint: "For players a friend invited",
    locked: "Claim it with an invite code",
    item: "mako_invited",
    key: "invited",
    png: include_bytes!("../assets/capes/invited.png"),
};
static ABYSS: CapeInfo = CapeInfo {
    label: "Abyss",
    hint: "A light in the deep",
    locked: SOON,
    item: "mako_abyss",
    key: "abyss",
    png: include_bytes!("../assets/capes/abyss.png"),
};
static KOI: CapeInfo = CapeInfo {
    label: "Koi",
    hint: "Swims upstream",
    locked: SOON,
    item: "mako_koi",
    key: "koi",
    png: include_bytes!("../assets/capes/koi.png"),
};
static STORM: CapeInfo = CapeInfo {
    label: "Storm",
    hint: "Thunder over open water",
    locked: SOON,
    item: "mako_storm",
    key: "storm",
    png: include_bytes!("../assets/capes/storm.png"),
};
static SUNSET: CapeInfo = CapeInfo {
    label: "Sunset",
    hint: "The last light of the day",
    locked: SOON,
    item: "mako_sunset",
    key: "sunset",
    png: include_bytes!("../assets/capes/sunset.png"),
};

impl CapeChoice {
    pub const ALL: [Self; 7] = [
        Self::None,
        Self::MakoBeta,
        Self::Invited,
        Self::Abyss,
        Self::Koi,
        Self::Storm,
        Self::Sunset,
    ];

    fn info(self) -> Option<&'static CapeInfo> {
        match self {
            Self::None => None,
            Self::MakoBeta => Some(&MAKO_BETA),
            Self::Invited => Some(&INVITED),
            Self::Abyss => Some(&ABYSS),
            Self::Koi => Some(&KOI),
            Self::Storm => Some(&STORM),
            Self::Sunset => Some(&SUNSET),
        }
    }

    pub fn label(self) -> &'static str {
        self.info().map_or("None", |info| info.label)
    }

    pub fn hint(self) -> &'static str {
        self.info()
            .map_or("Use the cape from your Minecraft profile", |info| info.hint)
    }

    pub fn locked_hint(self) -> &'static str {
        self.info().map_or("", |info| info.locked)
    }

    pub fn item(self) -> Option<&'static str> {
        self.info().map(|info| info.item)
    }

    pub fn from_item(item: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|choice| choice.item() == Some(item))
    }

    pub fn texture(self) -> Option<(&'static str, &'static [u8])> {
        self.info().map(|info| (info.key, info.png))
    }

    fn index(self) -> u8 {
        self as u8
    }

    fn from_index(index: u8) -> Self {
        Self::ALL
            .into_iter()
            .find(|choice| choice.index() == index)
            .unwrap_or(Self::None)
    }
}

static CHOICE: AtomicU8 = AtomicU8::new(CapeChoice::None as u8);
static OWNED: AtomicU32 = AtomicU32::new(0);

const OWNED_KNOWN: u32 = 1;
const OWNED_BETA: u32 = 2;
const OWNED_CAPES: u32 = 2;

pub const BETA: &str = "beta";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Claim {
    Idle,
    Requested(String),
    Sending,
    Done(String),
    Failed(&'static str),
}

static CLAIM: Mutex<Claim> = Mutex::new(Claim::Idle);

fn claim_slot() -> MutexGuard<'static, Claim> {
    CLAIM.lock().unwrap_or_else(PoisonError::into_inner)
}

pub fn claim() -> Claim {
    claim_slot().clone()
}

pub fn set_claim(claim: Claim) {
    *claim_slot() = claim;
}

pub fn request_claim(code: &str) -> bool {
    let code = code.trim();
    let mut slot = claim_slot();
    if code.is_empty() || matches!(*slot, Claim::Requested(_) | Claim::Sending) {
        return false;
    }
    *slot = Claim::Requested(code.to_string());
    true
}

pub fn take_claim() -> Option<String> {
    let mut slot = claim_slot();
    if !matches!(*slot, Claim::Requested(_)) {
        return None;
    }
    match std::mem::replace(&mut *slot, Claim::Sending) {
        Claim::Requested(code) => Some(code),
        _ => None,
    }
}

pub fn item_label(item: &str) -> Option<&'static str> {
    if item == BETA {
        return Some("Beta access");
    }
    CapeChoice::from_item(item).map(CapeChoice::label)
}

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
pub struct Owned(u32);

impl Owned {
    fn bit(item: &str) -> u32 {
        if item == BETA {
            return OWNED_BETA;
        }
        CapeChoice::from_item(item)
            .map_or(0, |choice| 1 << (OWNED_CAPES + u32::from(choice.index())))
    }

    pub fn from_items<'a>(items: impl IntoIterator<Item = &'a str>) -> Self {
        Self(
            items
                .into_iter()
                .fold(OWNED_KNOWN, |bits, item| bits | Self::bit(item)),
        )
    }

    pub fn has(self, item: &str) -> bool {
        self.0 & Self::bit(item) != 0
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
            let columns = if area.w >= TWO_COLUMNS { 2 } else { 1 };
            let width = (area.w - ROW_MARGIN - ROW_GAP * (columns as f32 - 1.0)) / columns as f32;
            let rect = Rect::new(
                area.x + (n % columns) as f32 * (width + ROW_GAP),
                area.y + (n / columns) as f32 * (ROW_H + ROW_GAP),
                width.max(0.0),
                ROW_H,
            );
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
            let pixels = crate::store::cape_back(choice);
            let scale = ui.scale().max(1.0);
            let unit = (SWATCH * scale).floor().max(1.0) / scale;
            let snap = |v: f32| (v * scale).round() / scale;
            let left = snap(rect.x + 8.0);
            let top = snap(rect.y + (ROW_H - crate::store::CAPE_H as f32 * unit) / 2.0);
            for &(px, py, color) in pixels {
                let color = alpha(rgb(color), if open { 1.0 } else { LOCKED_ALPHA });
                ui.rect(
                    left + f32::from(px) * unit,
                    top + f32::from(py) * unit,
                    unit,
                    unit,
                    color,
                    0.0,
                );
            }
            let text_x = if pixels.is_empty() {
                rect.x + 8.0
            } else {
                rect.x + 8.0 + crate::store::CAPE_W as f32 * unit + 7.0
            };
            let chosen = open && choice == selected;
            let (title, hint) = if chosen {
                (rgb(CHOSEN_TEXT), choice.hint())
            } else if open {
                (palette.accent_text, choice.hint())
            } else {
                (palette.muted, choice.locked_hint())
            };
            ui.text(
                text_x,
                rect.y + 3.0,
                choice.label(),
                5.8,
                Weight::SemiBold,
                title,
            );
            ui.text(
                text_x,
                rect.y + 3.0 + line,
                hint,
                4.4,
                Weight::Regular,
                if chosen {
                    rgb(CHOSEN_TEXT)
                } else {
                    palette.muted
                },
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
    fn every_cape_texture_is_a_valid_cape_with_its_own_key_and_item() {
        let mut keys = std::collections::HashSet::new();
        let mut items = std::collections::HashSet::new();
        for choice in CapeChoice::ALL.into_iter().skip(1) {
            let (key, bytes) = choice.texture().unwrap();
            let image = mako_assets::player_cape(bytes).unwrap();
            assert_eq!((image.width, image.height), (64, 32), "{key}");
            assert!(keys.insert(key));
            assert!(items.insert(choice.item().unwrap()));
            assert_eq!(CapeChoice::from_item(choice.item().unwrap()), Some(choice));
        }
        assert!(CapeChoice::None.texture().is_none());
    }

    #[test]
    fn each_owned_item_sets_only_its_own_bit() {
        let items: Vec<&str> = CapeChoice::ALL
            .into_iter()
            .filter_map(CapeChoice::item)
            .chain([BETA])
            .collect();
        for &item in &items {
            let owned = Owned::from_items([item]);
            for &other in &items {
                assert_eq!(owned.has(other), other == item, "{item} {other}");
            }
        }
        assert!(item_label(BETA).is_some() && item_label("future").is_none());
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
