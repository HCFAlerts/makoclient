#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum UseKind {
    Nothing,
    Sword,
    Food { always: bool },
    Drink,
    Bow,
    Throw,
    Rod,
    Bucket { holds: u16 },
    Boat,
    GlassBottle,
    EmptyMap,
    LilyPad,
}

pub(crate) const SPLASH_FLAG: i16 = 0x4000;
pub(crate) const ITEM_ARROW: u16 = 262;
pub(crate) const ENCHANTMENT_UNBREAKING: i16 = 34;
pub(crate) const ENCHANTMENT_INFINITY: i16 = 51;

pub(crate) const CONTINUOUS_USE: i32 = 72000;
pub(crate) const FINITE_USE: i32 = 32;
pub(crate) const FOOD_FULL: i32 = 20;
const BOW_MIN_POWER: f32 = 0.1;
const BOW_FULL_TICKS: f32 = 20.0;

pub fn is_food(item: u16) -> bool {
    matches!(use_kind(item, 0), UseKind::Food { .. })
}

pub fn food_use_ticks() -> i32 {
    FINITE_USE
}

pub(crate) fn use_kind(item: u16, damage: i16) -> UseKind {
    match item {
        267 | 268 | 272 | 276 | 283 => UseKind::Sword,
        322 => UseKind::Food { always: true },
        260 | 282 | 297 | 319 | 320 | 349 | 350 | 357 | 360 | 363 | 364 | 365 | 366 | 367 | 375
        | 391 | 392 | 393 | 394 | 396 | 400 | 411 | 412 | 413 | 423 | 424 => {
            UseKind::Food { always: false }
        }
        373 if damage & SPLASH_FLAG != 0 => UseKind::Throw,
        373 | 335 => UseKind::Drink,
        261 => UseKind::Bow,
        332 | 344 | 368 => UseKind::Throw,
        346 => UseKind::Rod,
        325 => UseKind::Bucket { holds: 0 },
        326 => UseKind::Bucket { holds: 8 },
        327 => UseKind::Bucket { holds: 10 },
        333 => UseKind::Boat,
        374 => UseKind::GlassBottle,
        395 => UseKind::EmptyMap,
        111 => UseKind::LilyPad,
        _ => UseKind::Nothing,
    }
}

pub(crate) fn bow_power(draw_ticks: i32) -> f32 {
    let f = draw_ticks as f32 / BOW_FULL_TICKS;
    (f * f + f * 2.0f32) / 3.0f32
}

pub(crate) fn bow_releases_arrow(draw_ticks: i32) -> bool {
    bow_power(draw_ticks) >= BOW_MIN_POWER
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bow_needs_a_short_draw_to_release() {
        assert!(!bow_releases_arrow(1));
        assert!(bow_releases_arrow(3));
        assert_eq!(bow_power(20), 1.0);
    }

    #[test]
    fn items_map_to_their_use() {
        assert_eq!(use_kind(267, 0), UseKind::Sword);
        assert_eq!(use_kind(322, 0), UseKind::Food { always: true });
        assert_eq!(use_kind(373, 8193), UseKind::Drink);
        assert_eq!(use_kind(373, 16421), UseKind::Throw);
        assert_eq!(use_kind(1, 0), UseKind::Nothing);
        assert_eq!(use_kind(325, 0), UseKind::Bucket { holds: 0 });
        assert_eq!(use_kind(327, 0), UseKind::Bucket { holds: 10 });
        assert_eq!(use_kind(333, 0), UseKind::Boat);
        assert_eq!(use_kind(374, 0), UseKind::GlassBottle);
        assert_eq!(use_kind(395, 0), UseKind::EmptyMap);
        assert_eq!(use_kind(111, 0), UseKind::LilyPad);
    }
}
