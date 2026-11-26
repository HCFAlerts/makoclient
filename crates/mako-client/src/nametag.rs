use mako_mods::{ModConfig, NAMETAG, SettingValue};
use mako_render::LabelStyle;

const MIN_SCALE: f32 = 0.5;
const MAX_SCALE: f32 = 2.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Nametag {
    pub show_own: bool,
    pub style: LabelStyle,
}

impl Nametag {
    pub fn from_config(config: &ModConfig) -> Self {
        let scale = match config.value(NAMETAG, "scale") {
            Some(SettingValue::Number(scale)) if scale.is_finite() => {
                scale.clamp(MIN_SCALE, MAX_SCALE)
            }
            _ => 1.0,
        };
        Self {
            show_own: config.flag(NAMETAG, "show_own"),
            style: LabelStyle {
                background: config.flag(NAMETAG, "background"),
                shadow: config.flag(NAMETAG, "shadow"),
                scale,
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_keep_the_vanilla_look() {
        let tag = Nametag::from_config(&ModConfig::default());
        assert!(!tag.show_own);
        assert_eq!(tag.style, LabelStyle::default());
    }

    #[test]
    fn settings_reach_the_style() {
        let mut config = ModConfig::default();
        assert!(config.set_value(NAMETAG, "show_own", SettingValue::Bool(true)));
        assert!(config.set_value(NAMETAG, "background", SettingValue::Bool(false)));
        assert!(config.set_value(NAMETAG, "shadow", SettingValue::Bool(true)));
        assert!(config.set_value(NAMETAG, "scale", SettingValue::Number(1.5)));
        let tag = Nametag::from_config(&config);
        assert!(tag.show_own);
        assert!(!tag.style.background);
        assert!(tag.style.shadow);
        assert_eq!(tag.style.scale, 1.5);
    }
}
