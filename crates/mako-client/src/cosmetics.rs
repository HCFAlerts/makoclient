use std::sync::atomic::{AtomicU8, AtomicU32, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CapeChoice {
    MakoBeta,
    Contributor,
    Sakura,
    Storm,
    Abyss,
    Supporter,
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
    hd: Option<HdArt>,
}

#[derive(Debug, Clone, Copy)]
pub struct HdArt {
    pub frames: &'static [u8],
    pub frame: std::time::Duration,
}

static MAKO_BETA: CapeInfo = CapeInfo {
    label: "Mako Beta",
    hint: "For players who report a bug",
    locked: "Report a bug to get a code for it",
    item: "mako_beta",
    key: "mako-beta",
    png: include_bytes!("../assets/capes/mako-beta.png"),
    hd: Some(HdArt {
        frames: include_bytes!("../assets/capes/mako-beta-hd.png"),
        frame: std::time::Duration::from_millis(125),
    }),
};

static CONTRIBUTOR: CapeInfo = CapeInfo {
    label: "Contributor",
    hint: "For people with 100 merged commits",
    locked: "Get 100 commits merged into Mako to earn it",
    item: "mako_contributor",
    key: "contributor",
    png: include_bytes!("../assets/capes/contributor.png"),
    hd: Some(HdArt {
        frames: include_bytes!("../assets/capes/contributor-hd.png"),
        frame: std::time::Duration::from_millis(125),
    }),
};

macro_rules! store_cape {
    ($name:ident, $label:literal, $hint:literal, $item:literal, $key:literal) => {
        static $name: CapeInfo = CapeInfo {
            label: $label,
            hint: $hint,
            locked: "Buy it in the Store",
            item: $item,
            key: $key,
            png: include_bytes!(concat!("../assets/capes/", $key, ".png")),
            hd: Some(HdArt {
                frames: include_bytes!(concat!("../assets/capes/", $key, "-hd.png")),
                frame: std::time::Duration::from_millis(125),
            }),
        };
    };
}

store_cape!(
    SAKURA,
    "Sakura",
    "Blossoms falling in the wind",
    "mako_sakura",
    "sakura"
);
store_cape!(
    STORM,
    "Storm",
    "Rain, and a shark in the lightning",
    "mako_storm",
    "storm"
);
store_cape!(
    ABYSS,
    "Abyss",
    "A shark glowing in the deep",
    "mako_abyss",
    "abyss"
);
store_cape!(
    SUPPORTER,
    "Supporter",
    "For players who fund Mako",
    "mako_supporter",
    "supporter"
);

impl CapeChoice {
    pub const ALL: [Self; 7] = [
        Self::None,
        Self::MakoBeta,
        Self::Contributor,
        Self::Sakura,
        Self::Storm,
        Self::Abyss,
        Self::Supporter,
    ];

    fn info(self) -> Option<&'static CapeInfo> {
        match self {
            Self::None => None,
            Self::MakoBeta => Some(&MAKO_BETA),
            Self::Contributor => Some(&CONTRIBUTOR),
            Self::Sakura => Some(&SAKURA),
            Self::Storm => Some(&STORM),
            Self::Abyss => Some(&ABYSS),
            Self::Supporter => Some(&SUPPORTER),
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

    pub fn hd(self) -> Option<HdArt> {
        self.info().and_then(|info| info.hd)
    }

    pub fn texture(self) -> Option<(&'static str, &'static [u8])> {
        self.info().map(|info| (info.key, info.png))
    }

    pub fn thumbnail(self) -> &'static [crate::store::Pixel] {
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
static HD_READY: AtomicU8 = AtomicU8::new(0);

fn hd_index(choice: CapeChoice) -> Option<u16> {
    let position = CapeChoice::ALL
        .into_iter()
        .filter(|c| c.hd().is_some())
        .position(|c| c == choice)?;
    u16::try_from(position)
        .ok()
        .filter(|&index| index < mako_render::HD_CAPES)
}

pub fn hd_face(choice: CapeChoice) -> Option<u16> {
    let index = hd_index(choice)?;
    (HD_READY.load(Ordering::Relaxed) & (1 << index) != 0).then_some(index)
}

pub fn hd_slot(choice: CapeChoice) -> Option<u16> {
    hd_face(choice).map(mako_render::hd_cape_slot)
}

pub fn install_hd(renderer: &mut mako_render::Renderer) {
    let mut ready = 0u8;
    for choice in CapeChoice::ALL {
        let (Some(index), Some(hd), Some((_, png))) =
            (hd_index(choice), choice.hd(), choice.texture())
        else {
            continue;
        };
        let images = mako_assets::decode_png(hd.frames)
            .and_then(|frames| Ok((frames, mako_assets::player_cape(png)?)));
        match images {
            Ok((frames, small)) => {
                let base = hd_base(&small, &frames);
                if renderer.set_hd_cape(index, &base, frames, hd.frame) {
                    ready |= 1 << index;
                }
            }
            Err(error) => log::warn!("cannot read the HD cape {}: {error}", choice.label()),
        }
    }
    HD_READY.store(ready, Ordering::Relaxed);
}

fn hd_base(small: &mako_assets::Image, frames: &mako_assets::Image) -> mako_assets::Image {
    let scale = mako_render::HD_CAPE_SCALE as usize;
    let (width, height) = (
        mako_render::HD_CAPE_WIDTH as usize,
        mako_render::HD_CAPE_HEIGHT as usize,
    );
    let (front_w, front_h) = mako_render::HD_CAPE_FRONT;
    let (front_w, front_h) = (front_w as usize, front_h as usize);
    let framed = frames.width as usize >= front_w && frames.height as usize >= front_h;
    let mut rgba = vec![0u8; width * height * 4];
    for (i, target) in rgba.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        let (x, y) = (i % width, i / width);
        let in_front = framed
            && (scale..scale + front_w).contains(&x)
            && (scale..scale + front_h).contains(&y);
        let (source, at) = if in_front {
            (
                &frames.rgba,
                ((y - scale) * frames.width as usize + x - scale) * 4,
            )
        } else {
            (
                &small.rgba,
                ((y / scale) * small.width as usize + x / scale) * 4,
            )
        };
        if let Some(texel) = source.get(at..at + 4) {
            target.copy_from_slice(texel);
        }
    }
    mako_assets::Image {
        width: width as u32,
        height: height as u32,
        rgba,
    }
}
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

/// The Store's paid offers, as the account server lists them (`/v1/store`): item, price text, checkout address.
static OFFERS: Mutex<Vec<mako_auth::StoreOffer>> = Mutex::new(Vec::new());
/// A Buy click waiting for the cosmetics thread, which adds the player's uuid and opens the checkout.
static BUY: Mutex<Option<String>> = Mutex::new(None);

pub fn set_offers(offers: Vec<mako_auth::StoreOffer>) {
    *OFFERS.lock().unwrap_or_else(PoisonError::into_inner) = offers;
}

/// The price text of an item on sale, or `None` when the server does not sell it (yet).
pub fn price(item: &str) -> Option<String> {
    OFFERS
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .iter()
        .find(|offer| offer.item == item)
        .map(|offer| offer.price.clone())
}

pub fn checkout_url(item: &str) -> Option<String> {
    OFFERS
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .iter()
        .find(|offer| offer.item == item)
        .map(|offer| offer.url.clone())
}

pub fn request_buy(item: &str) {
    *BUY.lock().unwrap_or_else(PoisonError::into_inner) = Some(item.to_string());
}

pub fn take_buy() -> Option<String> {
    BUY.lock().unwrap_or_else(PoisonError::into_inner).take()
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
    fn the_hd_base_keeps_the_small_cape_and_puts_the_first_frame_on_the_front() {
        let (front_w, front_h) = mako_render::HD_CAPE_FRONT;
        let scale = mako_render::HD_CAPE_SCALE;
        let small = mako_assets::Image {
            width: 64,
            height: 32,
            rgba: [10, 20, 30, 255].repeat(64 * 32),
        };
        let frames = mako_assets::Image {
            width: front_w,
            height: front_h,
            rgba: [200, 100, 50, 255].repeat((front_w * front_h) as usize),
        };
        let base = hd_base(&small, &frames);
        assert_eq!(
            (base.width, base.height),
            (mako_render::HD_CAPE_WIDTH, mako_render::HD_CAPE_HEIGHT)
        );
        let at = |x: u32, y: u32| {
            let i = ((y * base.width + x) * 4) as usize;
            &base.rgba[i..i + 4]
        };
        assert_eq!(at(0, 0), [10, 20, 30, 255]);
        assert_eq!(at(scale, scale), [200, 100, 50, 255]);
        assert_eq!(
            at(scale + front_w - 1, scale + front_h - 1),
            [200, 100, 50, 255]
        );
        assert_eq!(at(scale + front_w, scale), [10, 20, 30, 255]);
    }

    #[test]
    fn every_hd_cape_has_whole_front_faces_and_its_own_index() {
        let (front_w, front_h) = mako_render::HD_CAPE_FRONT;
        for choice in [CapeChoice::MakoBeta, CapeChoice::Contributor] {
            let hd = choice.hd().unwrap();
            let frames = mako_assets::decode_png(hd.frames).unwrap();
            assert_eq!(frames.width % front_w, 0);
            assert_eq!(frames.height % front_h, 0);
            assert!((frames.width / front_w) * (frames.height / front_h) > 1);
            assert!(!hd.frame.is_zero());
        }
        assert_eq!(hd_index(CapeChoice::MakoBeta), Some(0));
        assert_eq!(hd_index(CapeChoice::Contributor), Some(1));
        assert_eq!(hd_index(CapeChoice::None), None);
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
