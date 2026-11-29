use std::sync::atomic::{AtomicU8, AtomicU32, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CapeChoice {
    MakoBeta,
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

static MAKO_BETA: CapeInfo = CapeInfo {
    label: "Mako Beta",
    hint: "For players who report a bug",
    locked: "Report a bug to get a code for it",
    item: "mako_beta",
    key: "mako-beta",
    png: include_bytes!("../assets/capes/mako-beta.png"),
};

impl CapeChoice {
    pub const ALL: [Self; 2] = [Self::None, Self::MakoBeta];

    fn info(self) -> Option<&'static CapeInfo> {
        match self {
            Self::None => None,
            Self::MakoBeta => Some(&MAKO_BETA),
        }
    }

    pub fn label(self) -> &'static str {
        self.info().map_or("Profile cape", |info| info.label)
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

    pub fn thumbnail(self) -> &'static [(u8, u8, u32)] {
        crate::store::cape_back(self)
    }

    fn store_item(self) -> Option<&'static crate::store::Item> {
        let item = self.item()?;
        crate::store::ITEMS.iter().find(|entry| entry.grant == item)
    }

    pub fn offer(self) -> Option<crate::store::Offer> {
        self.store_item().map(|entry| entry.offer)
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
    fn capes_have_thumbnails() {
        assert!(!CapeChoice::MakoBeta.thumbnail().is_empty());
        assert!(CapeChoice::None.thumbnail().is_empty());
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
