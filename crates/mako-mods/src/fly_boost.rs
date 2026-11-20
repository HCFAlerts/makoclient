use crate::{FLY_BOOST, ModConfig, SettingValue};

pub(crate) const DEFAULT_MULTIPLIER: f32 = 2.0;
pub(crate) const MIN_MULTIPLIER: f32 = 1.0;
pub(crate) const MAX_MULTIPLIER: f32 = 5.0;

pub fn multiplier(config: &ModConfig, allowed: bool) -> f32 {
    if !allowed || !config.enabled(FLY_BOOST) {
        return 1.0;
    }
    match config.value(FLY_BOOST, "multiplier") {
        Some(SettingValue::Number(value)) => value.clamp(MIN_MULTIPLIER, MAX_MULTIPLIER),
        _ => DEFAULT_MULTIPLIER,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn off_by_default_and_only_on_when_allowed() {
        let mut config = ModConfig::default();
        assert_eq!(multiplier(&config, true), 1.0);
        config.set_enabled(FLY_BOOST, true);
        assert_eq!(multiplier(&config, true), DEFAULT_MULTIPLIER);
        assert_eq!(multiplier(&config, false), 1.0);
    }

    #[test]
    fn multiplier_is_clamped_and_saved_with_the_mod() {
        let mut config = ModConfig::default();
        config.set_enabled(FLY_BOOST, true);
        assert!(config.set_value(FLY_BOOST, "multiplier", SettingValue::Number(3.5)));
        assert_eq!(multiplier(&config, true), 3.5);
        assert!(config.set_value(FLY_BOOST, "multiplier", SettingValue::Number(9.0)));
        assert_eq!(multiplier(&config, true), MAX_MULTIPLIER);
        assert!(!config.set_value(FLY_BOOST, "multiplier", SettingValue::Number(f32::NAN)));
        let Ok(loaded) = ModConfig::from_json(&config.to_json()) else {
            panic!("saved settings do not load");
        };
        assert!(loaded.enabled(FLY_BOOST));
        assert_eq!(multiplier(&loaded, true), MAX_MULTIPLIER);
    }
}
