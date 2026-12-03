use crate::{ModConfig, OLD_ANIMATIONS};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct OldAnimations {
    pub block_hit: bool,
    pub block_pose: bool,
    pub bow_pose: bool,
    pub first_person_items: bool,
    pub third_person_item: bool,
    pub armour_tint: bool,
    pub eating: bool,
    pub use_swing: bool,
}

impl OldAnimations {
    pub fn resolve(config: &ModConfig, active: bool) -> Self {
        if !active {
            return Self::default();
        }
        let flag = |key| config.flag(OLD_ANIMATIONS, key);
        Self {
            block_hit: flag("block_hit"),
            block_pose: flag("block_pose"),
            bow_pose: flag("bow_pose"),
            first_person_items: flag("first_person_items"),
            third_person_item: flag("third_person_item"),
            armour_tint: flag("armour_tint"),
            eating: flag("eating"),
            use_swing: flag("use_swing"),
        }
    }
}

pub fn block_hit_swing(enabled: bool, using_item: bool, holds_sword: bool, clicks: u32) -> bool {
    enabled && using_item && holds_sword && clicks > 0
}

pub fn use_swing_active(enabled: bool, using_item: bool, attack_held: bool) -> bool {
    enabled && using_item && attack_held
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
            "block_pose",
            "bow_pose",
            "first_person_items",
            "third_person_item",
            "eating",
        ] {
            config.set_value(OLD_ANIMATIONS, key, SettingValue::Bool(true));
        }
        config.set_value(OLD_ANIMATIONS, "armour_tint", SettingValue::Bool(true));
        assert_eq!(
            OldAnimations::resolve(&config, false),
            OldAnimations::default()
        );
        let on = OldAnimations::resolve(&config, true);
        assert!(on.block_hit && on.block_pose && on.bow_pose && on.first_person_items);
        assert!(on.third_person_item && on.eating);
        assert!(on.armour_tint && !OldAnimations::default().armour_tint);
    }

    #[test]
    fn every_option_is_its_own_toggle() {
        let mut config = ModConfig::default();
        config.set_value(OLD_ANIMATIONS, "eating", SettingValue::Bool(false));
        for key in [
            "block_hit",
            "block_pose",
            "bow_pose",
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
        config.set_value(OLD_ANIMATIONS, "bow_pose", SettingValue::Bool(true));
        let bow = OldAnimations::resolve(&config, true);
        assert!(bow.bow_pose && !bow.block_pose && !bow.first_person_items);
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
    fn use_swing_needs_an_item_in_use_and_the_attack_key() {
        assert!(use_swing_active(true, true, true));
        assert!(!use_swing_active(false, true, true));
        assert!(!use_swing_active(true, false, true));
        assert!(!use_swing_active(true, true, false));
    }

    #[test]
    fn use_swing_is_off_by_default_and_follows_the_mod_switch() {
        let mut config = ModConfig::default();
        assert!(!OldAnimations::resolve(&config, true).use_swing);
        config.set_value(OLD_ANIMATIONS, "use_swing", SettingValue::Bool(true));
        assert!(OldAnimations::resolve(&config, true).use_swing);
        assert!(!OldAnimations::resolve(&config, false).use_swing);
    }

    #[test]
    fn the_mod_is_off_by_default() {
        let config = ModConfig::default();
        for id in [OLD_ANIMATIONS, crate::WAYPOINTS, crate::PACK_DISPLAY] {
            assert!(!config.enabled(id));
        }
    }
}
