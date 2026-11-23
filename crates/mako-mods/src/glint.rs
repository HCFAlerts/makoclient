use crate::{GLINT_COLOR, ModConfig, SettingValue};

pub const VANILLA_TINT: [f32; 3] = [0.5, 0.25, 0.8];
pub(crate) const DEFAULT_COLOR: u32 = 0x8040ccff;
pub(crate) const DEFAULT_STRENGTH: f32 = 100.0;
pub(crate) const DEFAULT_SPEED: f32 = 100.0;
pub(crate) const MAX_SPEED: f32 = 300.0;
const POTION_ITEM: u16 = 373;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GlintStyle {
    pub tint: [f32; 3],
    pub shiny_potions: bool,
    pub speed: f32,
}

impl Default for GlintStyle {
    fn default() -> Self {
        Self {
            tint: VANILLA_TINT,
            shiny_potions: false,
            speed: 1.0,
        }
    }
}

impl GlintStyle {
    pub fn resolve(config: &ModConfig, active: bool) -> Self {
        if !active {
            return Self::default();
        }
        let strength = match config.value(GLINT_COLOR, "strength") {
            Some(SettingValue::Number(percent)) => percent,
            _ => DEFAULT_STRENGTH,
        };
        Self {
            tint: tint(config.color(GLINT_COLOR, "color"), strength),
            shiny_potions: config.flag(GLINT_COLOR, "shiny_potions"),
            speed: speed(config.value(GLINT_COLOR, "speed")),
        }
    }
}

pub fn tint(rgba: u32, strength_percent: f32) -> [f32; 3] {
    let strength = if strength_percent.is_finite() {
        strength_percent.clamp(0.0, 300.0) / 100.0
    } else {
        1.0
    };
    [24, 16, 8].map(|shift| ((rgba >> shift) & 0xff) as f32 / 255.0 * strength)
}

fn speed(value: Option<SettingValue>) -> f32 {
    match value {
        Some(SettingValue::Number(percent)) if percent.is_finite() => {
            percent.clamp(0.0, MAX_SPEED) / 100.0
        }
        _ => 1.0,
    }
}

pub fn is_shiny_potion(item: u16) -> bool {
    item == POTION_ITEM
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_colour_at_full_strength_is_vanilla_purple() {
        let t = tint(DEFAULT_COLOR, DEFAULT_STRENGTH);
        for (got, want) in t.iter().zip(VANILLA_TINT) {
            assert!((got - want).abs() < 0.01, "{t:?}");
        }
    }

    #[test]
    fn strength_scales_every_channel() {
        assert_eq!(tint(0xff0000ff, 50.0), [0.5, 0.0, 0.0]);
        assert_eq!(tint(0xffffffff, 200.0), [2.0, 2.0, 2.0]);
    }

    #[test]
    fn bad_strength_is_safe() {
        assert_eq!(tint(0xffffffff, f32::NAN), [1.0; 3]);
        assert_eq!(tint(0xffffffff, -5.0), [0.0; 3]);
        assert_eq!(tint(0xffffffff, 1e9), [3.0; 3]);
    }

    #[test]
    fn inactive_mod_is_vanilla() {
        let mut config = ModConfig::default();
        config.set_value(GLINT_COLOR, "color", SettingValue::Color(0x00ff00ff));
        config.set_value(GLINT_COLOR, "shiny_potions", SettingValue::Bool(true));
        assert_eq!(GlintStyle::resolve(&config, false), GlintStyle::default());
        let style = GlintStyle::resolve(&config, true);
        assert_eq!(style.tint, [0.0, 1.0, 0.0]);
        assert!(style.shiny_potions);
    }

    #[test]
    fn speed_scales_the_scroll_and_is_vanilla_by_default() {
        let mut config = ModConfig::default();
        assert_eq!(GlintStyle::resolve(&config, true).speed, 1.0);
        config.set_value(GLINT_COLOR, "speed", SettingValue::Number(250.0));
        assert_eq!(GlintStyle::resolve(&config, true).speed, 2.5);
        assert_eq!(GlintStyle::resolve(&config, false).speed, 1.0);
        config.set_value(GLINT_COLOR, "speed", SettingValue::Number(0.0));
        assert_eq!(GlintStyle::resolve(&config, true).speed, 0.0);
        assert_eq!(speed(Some(SettingValue::Number(f32::NAN))), 1.0);
        assert_eq!(speed(Some(SettingValue::Number(1e9))), 3.0);
    }

    #[test]
    fn only_potions_are_shiny() {
        assert!(is_shiny_potion(373));
        assert!(!is_shiny_potion(374));
    }
}
