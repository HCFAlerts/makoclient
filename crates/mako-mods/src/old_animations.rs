use crate::{ModConfig, OLD_ANIMATIONS};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OldAnimations {
    pub block_hit: bool,
    pub first_person_items: bool,
    pub third_person_item: bool,
    pub armour_tint: bool,
    pub eating: bool,
}

impl Default for OldAnimations {
    fn default() -> Self {
        Self {
            block_hit: false,
            first_person_items: false,
            third_person_item: false,
            armour_tint: true,
            eating: false,
        }
    }
}

impl OldAnimations {
    pub fn resolve(config: &ModConfig, active: bool) -> Self {
        if !active {
            return Self::default();
        }
        let flag = |key| config.flag(OLD_ANIMATIONS, key);
        Self {
            block_hit: flag("block_hit"),
            first_person_items: flag("first_person_items"),
            third_person_item: flag("third_person_item"),
            armour_tint: flag("armour_tint"),
            eating: flag("eating"),
        }
    }
}

pub fn block_hit_swing(enabled: bool, using_item: bool, holds_sword: bool, clicks: u32) -> bool {
    enabled && using_item && holds_sword && clicks > 0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::SettingValue;

    #[test]
    fn mod_off_changes_nothing() {
        let mut config = ModConfig::default();
        for key in [
            "block_hit",
            "first_person_items",
            "third_person_item",
            "eating",
        ] {
            config.set_value(OLD_ANIMATIONS, key, SettingValue::Bool(true));
        }
        config.set_value(OLD_ANIMATIONS, "armour_tint", SettingValue::Bool(false));
        assert_eq!(
            OldAnimations::resolve(&config, false),
            OldAnimations::default()
        );
        let on = OldAnimations::resolve(&config, true);
        assert!(on.block_hit && on.first_person_items && on.third_person_item && on.eating);
        assert!(!on.armour_tint);
    }

    #[test]
    fn every_option_is_its_own_toggle() {
        let mut config = ModConfig::default();
        config.set_value(OLD_ANIMATIONS, "eating", SettingValue::Bool(false));
        for key in [
            "block_hit",
            "first_person_items",
            "third_person_item",
            "armour_tint",
        ] {
            config.set_value(OLD_ANIMATIONS, key, SettingValue::Bool(false));
        }
        let none = OldAnimations::resolve(&config, true);
        assert_eq!(
            none,
            OldAnimations {
                armour_tint: false,
                ..OldAnimations::default()
            }
        );
        config.set_value(OLD_ANIMATIONS, "block_hit", SettingValue::Bool(true));
        assert!(OldAnimations::resolve(&config, true).block_hit);
        assert!(!OldAnimations::resolve(&config, true).eating);
    }

    #[test]
    fn block_hit_swings_only_when_blocking_with_a_sword_and_clicking() {
        assert!(block_hit_swing(true, true, true, 1));
        assert!(!block_hit_swing(false, true, true, 1));
        assert!(!block_hit_swing(true, false, true, 1));
        assert!(!block_hit_swing(true, true, false, 1));
        assert!(!block_hit_swing(true, true, true, 0));
    }

    #[test]
    fn the_mod_is_off_by_default() {
        assert!(!ModConfig::default().enabled(OLD_ANIMATIONS));
    }
}
