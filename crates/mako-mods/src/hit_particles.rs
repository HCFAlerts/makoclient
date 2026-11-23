use crate::{ModConfig, PARTICLE_CHANGER, SettingValue};

pub(crate) const MAX_MULTIPLIER: f32 = 5.0;
pub(crate) const MIN_SIZE: f32 = 50.0;
pub(crate) const MAX_SIZE: f32 = 200.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HitParticles {
    pub crits: u8,
    pub sharpness: u8,
    pub always_show: bool,
    pub size: f32,
}

impl Default for HitParticles {
    fn default() -> Self {
        Self {
            crits: 1,
            sharpness: 1,
            always_show: false,
            size: 1.0,
        }
    }
}

impl HitParticles {
    pub fn resolve(config: &ModConfig, active: bool) -> Self {
        if !active {
            return Self::default();
        }
        let number = |key: &str, fallback: f32| match config.value(PARTICLE_CHANGER, key) {
            Some(SettingValue::Number(value)) if value.is_finite() => value,
            _ => fallback,
        };
        let multiplier = |key: &str| number(key, 1.0).round().clamp(1.0, MAX_MULTIPLIER) as u8;
        Self {
            crits: multiplier("crit_multiplier"),
            sharpness: multiplier("sharpness_multiplier"),
            always_show: config.flag(PARTICLE_CHANGER, "always_show"),
            size: number("size", 100.0).clamp(MIN_SIZE, MAX_SIZE) / 100.0,
        }
    }

    pub fn waves(&self, magic: bool) -> u8 {
        if magic { self.sharpness } else { self.crits }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_mod_is_off_by_default_and_vanilla_when_inactive() {
        let mut config = ModConfig::default();
        assert!(!config.enabled(PARTICLE_CHANGER));
        assert_eq!(
            HitParticles::resolve(&config, true),
            HitParticles::default()
        );
        config.set_value(
            PARTICLE_CHANGER,
            "crit_multiplier",
            SettingValue::Number(4.0),
        );
        config.set_value(PARTICLE_CHANGER, "always_show", SettingValue::Bool(true));
        assert_eq!(
            HitParticles::resolve(&config, false),
            HitParticles::default()
        );
    }

    #[test]
    fn multipliers_and_size_follow_the_settings() {
        let mut config = ModConfig::default();
        for (key, value) in [
            ("crit_multiplier", SettingValue::Number(3.0)),
            ("sharpness_multiplier", SettingValue::Number(5.0)),
            ("size", SettingValue::Number(150.0)),
            ("always_show", SettingValue::Bool(true)),
        ] {
            assert!(config.set_value(PARTICLE_CHANGER, key, value), "{key}");
        }
        let style = HitParticles::resolve(&config, true);
        assert_eq!((style.crits, style.sharpness), (3, 5));
        assert_eq!(style.waves(false), 3);
        assert_eq!(style.waves(true), 5);
        assert_eq!(style.size, 1.5);
        assert!(style.always_show);
    }

    #[test]
    fn out_of_range_values_are_snapped_into_range() {
        let mut config = ModConfig::default();
        config.set_value(
            PARTICLE_CHANGER,
            "crit_multiplier",
            SettingValue::Number(99.0),
        );
        config.set_value(
            PARTICLE_CHANGER,
            "sharpness_multiplier",
            SettingValue::Number(-3.0),
        );
        config.set_value(PARTICLE_CHANGER, "size", SettingValue::Number(1e9));
        let style = HitParticles::resolve(&config, true);
        assert_eq!((style.crits, style.sharpness), (5, 1));
        assert_eq!(style.size, 2.0);
        assert!(!config.set_value(PARTICLE_CHANGER, "size", SettingValue::Number(f32::NAN)));
    }
}
