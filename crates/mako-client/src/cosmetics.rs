use std::sync::atomic::{AtomicU8, Ordering};

use serde::{Deserialize, Serialize};

const BETA_CAPE_PNG: &[u8] = include_bytes!("../assets/capes/mako-beta.png");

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
            Self::None => "Profile cape",
            Self::MakoBeta => "Mako Beta",
        }
    }

    pub fn hint(self) -> &'static str {
        match self {
            Self::None => "Use the cape from your Minecraft profile",
            Self::MakoBeta => "Comes with the beta",
        }
    }

    pub fn locked_hint(self) -> &'static str {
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

    pub fn thumbnail(self) -> &'static [(u8, u8, u32)] {
        match self {
            Self::None => &[],
            Self::MakoBeta => crate::store::cape_back(),
        }
    }

    pub fn store_page(self) -> Option<&'static str> {
        let item = self.item()?;
        crate::store::ITEMS
            .iter()
            .find(|entry| entry.grant == item)
            .map(|entry| entry.page)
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
    fn locked_capes_point_to_a_store_page() {
        assert_eq!(CapeChoice::MakoBeta.store_page(), Some("beta"));
        assert_eq!(CapeChoice::None.store_page(), None);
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
