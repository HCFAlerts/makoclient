use mako_mods::ENVIRONMENT;
use mako_render::daylight::{FOG_START_FRACTION, WeatherView};

use crate::mods::Mods;

const TIMES: [Option<f64>; 5] = [
    None,
    Some(1000.0),
    Some(6000.0),
    Some(12_000.0),
    Some(18_000.0),
];
const WEATHERS: [Option<(f32, f32)>; 4] =
    [None, Some((0.0, 0.0)), Some((1.0, 0.0)), Some((1.0, 1.0))];
const FOG_STARTS: [f32; 3] = [FOG_START_FRACTION, 0.9, 0.98];

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Look {
    time: Option<f64>,
    weather: Option<(f32, f32)>,
    pub hide_clouds: bool,
    pub fog_start: f32,
}

impl Default for Look {
    fn default() -> Self {
        Self {
            time: None,
            weather: None,
            hide_clouds: false,
            fog_start: FOG_START_FRACTION,
        }
    }
}

impl Look {
    pub fn read(mods: &Mods) -> Self {
        if !mods.active(ENVIRONMENT) {
            return Self::default();
        }
        let config = &mods.config;
        Self {
            time: TIMES
                .get(config.choice(ENVIRONMENT, "time"))
                .copied()
                .flatten(),
            weather: WEATHERS
                .get(config.choice(ENVIRONMENT, "weather"))
                .copied()
                .flatten(),
            hide_clouds: config.flag(ENVIRONMENT, "hide_clouds"),
            fog_start: FOG_STARTS
                .get(config.choice(ENVIRONMENT, "fog"))
                .copied()
                .unwrap_or(FOG_START_FRACTION),
        }
    }

    pub fn time(&self, server: f64) -> f64 {
        self.time.unwrap_or(server)
    }

    pub fn weather(&self, server: WeatherView) -> WeatherView {
        match self.weather {
            Some((rain, thunder)) => WeatherView {
                rain,
                thunder,
                flash: if thunder > 0.0 { server.flash } else { 0.0 },
                ..server
            },
            None => server,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mako_mods::{ModConfig, SettingValue};

    fn look(settings: &[(&str, SettingValue)]) -> Look {
        let mut mods = Mods::new(ModConfig::default(), None);
        mods.toggle(ENVIRONMENT);
        for (key, value) in settings {
            mods.config.set_value(ENVIRONMENT, key, *value);
        }
        Look::read(&mods)
    }

    #[test]
    fn server_values_pass_through_until_a_setting_is_chosen() {
        let server = WeatherView {
            rain: 0.4,
            thunder: 0.2,
            flash: 0.5,
            time: 3.0,
        };
        let off = Look::read(&Mods::new(ModConfig::default(), None));
        assert_eq!(off, Look::default());
        let plain = look(&[]);
        assert_eq!(plain.time(13_000.0), 13_000.0);
        assert_eq!(plain.weather(server), server);
        assert_eq!(plain.fog_start, FOG_START_FRACTION);
        assert!(!plain.hide_clouds);
    }

    #[test]
    fn chosen_time_weather_fog_and_clouds_replace_the_server_view() {
        let server = WeatherView {
            rain: 1.0,
            thunder: 1.0,
            flash: 0.5,
            time: 3.0,
        };
        let chosen = look(&[
            ("time", SettingValue::Choice(2)),
            ("weather", SettingValue::Choice(1)),
            ("fog", SettingValue::Choice(2)),
            ("hide_clouds", SettingValue::Bool(true)),
        ]);
        assert_eq!(chosen.time(18_000.0), 6000.0);
        let clear = chosen.weather(server);
        assert_eq!((clear.rain, clear.thunder, clear.flash), (0.0, 0.0, 0.0));
        assert_eq!(clear.time, 3.0);
        assert_eq!(chosen.fog_start, 0.98);
        assert!(chosen.hide_clouds);
    }
}
