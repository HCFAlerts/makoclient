use crate::{MENU_BLUR, ModConfig, SettingValue};

pub(crate) const MIN_STRENGTH: f32 = 1.0;
pub(crate) const MAX_STRENGTH: f32 = 10.0;
pub(crate) const DEFAULT_STRENGTH: f32 = 5.0;
pub(crate) const MAX_SATURATION: f32 = 200.0;
pub(crate) const DEFAULT_SATURATION: f32 = 100.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MenuBlur {
    pub radius: f32,
    pub saturation: f32,
}

impl MenuBlur {
    pub fn resolve(config: &ModConfig, active: bool) -> Option<Self> {
        if !active {
            return None;
        }
        let number = |key: &str, fallback: f32| match config.value(MENU_BLUR, key) {
            Some(SettingValue::Number(value)) if value.is_finite() => value,
            _ => fallback,
        };
        let strength = number("strength", DEFAULT_STRENGTH).clamp(MIN_STRENGTH, MAX_STRENGTH);
        let saturation = number("saturation", DEFAULT_SATURATION).clamp(0.0, MAX_SATURATION);
        Some(Self {
            radius: strength / DEFAULT_STRENGTH,
            saturation: saturation / 100.0,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_mod_is_off_by_default_and_none_when_inactive() {
        let config = ModConfig::default();
        assert!(!config.enabled(MENU_BLUR));
        assert_eq!(MenuBlur::resolve(&config, false), None);
        assert_eq!(
            MenuBlur::resolve(&config, true),
            Some(MenuBlur {
                radius: 1.0,
                saturation: 1.0
            })
        );
    }

    #[test]
    fn strength_and_saturation_map_to_the_pass() {
        let mut config = ModConfig::default();
        config.set_value(MENU_BLUR, "strength", SettingValue::Number(10.0));
        config.set_value(MENU_BLUR, "saturation", SettingValue::Number(0.0));
        let blur = MenuBlur::resolve(&config, true);
        assert_eq!(
            blur,
            Some(MenuBlur {
                radius: 2.0,
                saturation: 0.0
            })
        );
        config.set_value(MENU_BLUR, "saturation", SettingValue::Number(500.0));
        assert_eq!(
            MenuBlur::resolve(&config, true).map(|b| b.saturation),
            Some(2.0)
        );
    }
}
