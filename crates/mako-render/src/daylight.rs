use std::f32::consts::PI;

use bytemuck::{Pod, Zeroable};
use glam::Vec3;

pub const DAY_TICKS: f64 = 24000.0;
pub const TICKS_PER_SECOND: f64 = 20.0;
pub const NOON: i64 = 6000;
pub const PLAINS_TEMPERATURE: f32 = 0.8;
pub const UNLIMITED_FOG_CHUNKS: u32 = 32;
pub const FOG_START_FRACTION: f32 = 0.75;

const FOG_BASE: [f32; 3] = [0.752_941_2, 0.847_058_83, 1.0];
const NETHER_FOG: [f32; 3] = [0.2, 0.03, 0.03];
const END_FOG: [f32; 3] = [0.08, 0.06, 0.1];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Dimension {
    #[default]
    Overworld,
    Nether,
    End,
}

impl Dimension {
    pub fn from_id(id: i32) -> Self {
        match id {
            -1 => Self::Nether,
            1 => Self::End,
            _ => Self::Overworld,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SkyState {
    pub time: f64,
    pub dimension: Dimension,
}

impl Default for SkyState {
    fn default() -> Self {
        Self {
            time: NOON as f64,
            dimension: Dimension::Overworld,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DayClock {
    time: f64,
    running: bool,
}

impl Default for DayClock {
    fn default() -> Self {
        Self::fixed(NOON)
    }
}

impl DayClock {
    pub fn fixed(time: i64) -> Self {
        Self {
            time: time as f64,
            running: false,
        }
    }

    pub fn set(&mut self, time_of_day: i64) {
        self.running = time_of_day >= 0;
        self.time = time_of_day.unsigned_abs() as f64;
    }

    pub fn advance(&mut self, seconds: f32) {
        if self.running {
            self.time = (self.time + f64::from(seconds) * TICKS_PER_SECOND) % (DAY_TICKS * 8.0);
        }
    }

    pub fn time(&self) -> f64 {
        self.time
    }
}

pub fn celestial_angle(time: f64) -> f32 {
    let t = (time.rem_euclid(DAY_TICKS) / DAY_TICKS - 0.25).rem_euclid(1.0) as f32;
    let a = 1.0 - ((t * PI).cos() + 1.0) / 2.0;
    t + (a - t) / 3.0
}

pub fn brightness(angle: f32) -> f32 {
    ((angle * 2.0 * PI).cos() * 2.0 + 0.5).clamp(0.0, 1.0)
}

pub fn sun_brightness(angle: f32) -> f32 {
    let dark = (1.0 - ((angle * 2.0 * PI).cos() * 2.0 + 0.2)).clamp(0.0, 1.0);
    (1.0 - dark) * 0.8 + 0.2
}

pub fn star_brightness(angle: f32) -> f32 {
    let b = 1.0 - ((angle * 2.0 * PI).cos() * 2.0 + 0.25).clamp(0.0, 1.0);
    b * b * 0.5
}

pub fn moon_phase(time: f64) -> u32 {
    (time.div_euclid(DAY_TICKS) as i64).rem_euclid(8) as u32
}

fn hsb(hue: f32, saturation: f32, value: f32) -> [f32; 3] {
    let h = (hue - hue.floor()) * 6.0;
    let f = h - h.floor();
    let p = value * (1.0 - saturation);
    let q = value * (1.0 - saturation * f);
    let t = value * (1.0 - saturation * (1.0 - f));
    match h as u32 {
        0 => [value, t, p],
        1 => [q, value, p],
        2 => [p, value, t],
        3 => [p, q, value],
        4 => [t, p, value],
        _ => [value, p, q],
    }
}

pub fn biome_sky_color(temperature: f32) -> [f32; 3] {
    let k = (temperature / 3.0).clamp(-1.0, 1.0);
    hsb(0.622_222_24 - k * 0.05, 0.5 + k * 0.1, 1.0)
}

pub fn sky_color(angle: f32, temperature: f32) -> [f32; 3] {
    let f = brightness(angle);
    biome_sky_color(temperature).map(|c| c * f)
}

pub fn fog_color(angle: f32, sky: [f32; 3], render_chunks: u32) -> [f32; 3] {
    let f = brightness(angle);
    let base = [
        FOG_BASE[0] * (f * 0.94 + 0.06),
        FOG_BASE[1] * (f * 0.94 + 0.06),
        FOG_BASE[2] * (f * 0.91 + 0.09),
    ];
    let blend = 1.0 - (0.25 + 0.75 * render_chunks as f32 / 32.0).powf(0.25);
    [
        base[0] + (sky[0] - base[0]) * blend,
        base[1] + (sky[1] - base[1]) * blend,
        base[2] + (sky[2] - base[2]) * blend,
    ]
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Glow {
    pub color: [f32; 3],
    pub alpha: f32,
    pub east: bool,
}

pub fn horizon_glow(angle: f32) -> Option<Glow> {
    let c = (angle * 2.0 * PI).cos();
    if c <= -0.4 || c >= 0.4 {
        return None;
    }
    let s = c / 0.4 * 0.5 + 0.5;
    let alpha = 1.0 - (1.0 - (s * PI).sin()) * 0.99;
    Some(Glow {
        color: [s * 0.3 + 0.7, s * s * 0.7 + 0.2, 0.2],
        alpha: alpha * alpha,
        east: (angle * 2.0 * PI).sin() < 0.0,
    })
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Environment {
    pub dimension: Dimension,
    pub angle: f32,
    pub sky: [f32; 3],
    pub fog: [f32; 3],
    pub far: f32,
}

impl Environment {
    pub fn new(state: SkyState, render_chunks: Option<u32>) -> Self {
        let chunks = render_chunks.unwrap_or(UNLIMITED_FOG_CHUNKS).max(1);
        let far = chunks as f32 * 16.0;
        let angle = celestial_angle(state.time);
        let (sky, fog) = match state.dimension {
            Dimension::Overworld => {
                let sky = sky_color(angle, PLAINS_TEMPERATURE);
                (sky, fog_color(angle, sky, chunks))
            }
            Dimension::Nether => (NETHER_FOG, NETHER_FOG),
            Dimension::End => (END_FOG, END_FOG),
        };
        Self {
            dimension: state.dimension,
            angle,
            sky,
            fog,
            far,
        }
    }

    pub fn fog_uniform(&self, eye: Vec3) -> FogUniform {
        FogUniform::new(self.fog, eye, self.far * FOG_START_FRACTION, self.far)
    }
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
pub struct FogUniform {
    color_end: [f32; 4],
    eye_start: [f32; 4],
}

impl FogUniform {
    pub fn new(color: [f32; 3], eye: Vec3, start: f32, end: f32) -> Self {
        Self {
            color_end: [color[0], color[1], color[2], end],
            eye_start: [eye.x, eye.y, eye.z, start],
        }
    }

    pub fn disabled() -> Self {
        Self::new([0.0; 3], Vec3::ZERO, 1.0e9, 2.0e9)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-4
    }

    #[test]
    fn noon_is_angle_zero_and_midnight_is_half() {
        assert!(close(celestial_angle(6000.0), 0.0));
        assert!(close(celestial_angle(18000.0), 0.5));
    }

    #[test]
    fn partial_ticks_move_the_angle() {
        assert!(celestial_angle(6000.5) > celestial_angle(6000.0));
        assert!(close(celestial_angle(30000.0), celestial_angle(6000.0)));
    }

    #[test]
    fn brightness_follows_the_day() {
        assert_eq!(brightness(celestial_angle(6000.0)), 1.0);
        assert_eq!(brightness(celestial_angle(18000.0)), 0.0);
        let dusk = brightness(celestial_angle(12000.0));
        assert!(dusk > 0.0 && dusk < 1.0);
    }

    #[test]
    fn sun_brightness_is_full_by_day_and_one_fifth_at_night() {
        assert!(close(sun_brightness(celestial_angle(6000.0)), 1.0));
        assert!(close(sun_brightness(celestial_angle(18000.0)), 0.2));
        let dusk = sun_brightness(celestial_angle(12500.0));
        assert!(dusk > 0.2 && dusk < 1.0);
    }

    #[test]
    fn stars_only_show_at_night() {
        assert_eq!(star_brightness(celestial_angle(6000.0)), 0.0);
        assert!(close(star_brightness(celestial_angle(18000.0)), 0.5));
    }

    #[test]
    fn plains_sky_is_light_blue() {
        let [r, g, b] = biome_sky_color(PLAINS_TEMPERATURE);
        assert!(close(b, 1.0));
        assert!((0.45..0.5).contains(&r), "{r}");
        assert!((0.63..0.68).contains(&g), "{g}");
    }

    #[test]
    fn hsb_primaries() {
        assert_eq!(hsb(0.0, 1.0, 1.0), [1.0, 0.0, 0.0]);
        assert!(close(hsb(1.0 / 3.0, 1.0, 1.0)[1], 1.0));
        assert!(close(hsb(2.0 / 3.0, 1.0, 1.0)[2], 1.0));
        assert_eq!(hsb(0.5, 0.0, 0.7), [0.7, 0.7, 0.7]);
    }

    #[test]
    fn fog_at_night_is_nearly_black() {
        let angle = celestial_angle(18000.0);
        let sky = sky_color(angle, PLAINS_TEMPERATURE);
        assert_eq!(sky, [0.0, 0.0, 0.0]);
        let fog = fog_color(angle, sky, 8);
        assert!(fog.iter().all(|&c| c < 0.1), "{fog:?}");
    }

    #[test]
    fn fog_at_noon_with_max_distance_is_the_base_colour() {
        let angle = celestial_angle(6000.0);
        let sky = sky_color(angle, PLAINS_TEMPERATURE);
        let fog = fog_color(angle, sky, 32);
        assert!(close(fog[0], FOG_BASE[0]) && close(fog[2], FOG_BASE[2]));
    }

    #[test]
    fn short_distance_pulls_fog_toward_the_sky() {
        let angle = celestial_angle(6000.0);
        let sky = sky_color(angle, PLAINS_TEMPERATURE);
        let near = fog_color(angle, sky, 2);
        assert!(near[0] < FOG_BASE[0]);
    }

    #[test]
    fn glow_shows_only_near_the_horizon() {
        assert!(horizon_glow(celestial_angle(6000.0)).is_none());
        assert!(horizon_glow(celestial_angle(18000.0)).is_none());
        let sunset = horizon_glow(celestial_angle(12000.0)).unwrap();
        assert!(!sunset.east);
        let sunrise = horizon_glow(celestial_angle(23000.0)).unwrap();
        assert!(sunrise.east);
        assert!(sunset.alpha > 0.0 && sunset.alpha <= 1.0);
    }

    #[test]
    fn moon_phase_cycles_every_eight_days() {
        assert_eq!(moon_phase(0.0), 0);
        assert_eq!(moon_phase(24000.0 * 3.0 + 5.0), 3);
        assert_eq!(moon_phase(24000.0 * 8.0), 0);
    }

    #[test]
    fn negative_time_freezes_the_clock() {
        let mut clock = DayClock::default();
        clock.set(-13000);
        clock.advance(10.0);
        assert_eq!(clock.time(), 13000.0);
        clock.set(1000);
        clock.advance(1.0);
        assert_eq!(clock.time(), 1020.0);
    }

    #[test]
    fn the_nether_has_a_fixed_red_fog() {
        let env = Environment::new(
            SkyState {
                time: 6000.0,
                dimension: Dimension::Nether,
            },
            Some(8),
        );
        assert_eq!(env.fog, NETHER_FOG);
        assert_eq!(env.far, 128.0);
    }

    #[test]
    fn dimension_ids() {
        assert_eq!(Dimension::from_id(-1), Dimension::Nether);
        assert_eq!(Dimension::from_id(0), Dimension::Overworld);
        assert_eq!(Dimension::from_id(1), Dimension::End);
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Lighting {
    pub sun: f32,
    pub gamma: f32,
    pub ambient: f32,
}

impl Lighting {
    pub const FULL: Self = Self {
        sun: 1.0,
        gamma: 0.0,
        ambient: 0.0,
    };

    fn level(&self, level: f32) -> f32 {
        let b = level.clamp(0.0, 15.0) / 15.0;
        (b / (4.0 - 3.0 * b)) * (1.0 - self.ambient) + self.ambient
    }

    pub fn light(&self, sky: u8, block: u8) -> [f32; 3] {
        let s = self.level(f32::from(sky)) * (self.sun * 0.95 + 0.05);
        let b = self.level(f32::from(block)) * 1.6;
        let s_rg = s * (self.sun * 0.65 + 0.35);
        let warm = [
            b,
            b * ((b * 0.6 + 0.4) * 0.6 + 0.4),
            b * (b * b * 0.6 + 0.4),
        ];
        let base = [s_rg + warm[0], s_rg + warm[1], s + warm[2]];
        base.map(|v| {
            let c = (v * 0.96 + 0.03).clamp(0.0, 1.0);
            let inv = 1.0 - c;
            let boosted = 1.0 - inv * inv * inv * inv;
            let c = c + (boosted - c) * self.gamma;
            (c * 0.96 + 0.03).clamp(0.0, 1.0)
        })
    }
}

#[cfg(test)]
mod lighting_tests {
    use super::*;

    #[test]
    fn full_sky_light_by_day_is_nearly_white_and_darkness_is_dim() {
        let day = Lighting::FULL.light(15, 0);
        assert!(day.iter().all(|c| *c > 0.95), "{day:?}");
        let dark = Lighting::FULL.light(0, 0);
        assert!(dark.iter().all(|c| (*c - 0.0588).abs() < 0.01), "{dark:?}");
    }

    #[test]
    fn night_dims_sky_light_but_torches_stay_warm() {
        let night = Lighting {
            sun: 0.2,
            ..Lighting::FULL
        };
        let sky = night.light(15, 0);
        assert!(sky[2] < 0.5);
        let torch = night.light(0, 14);
        assert!(torch[0] >= torch[2]);
        assert!(torch[0] > sky[0]);
    }

    #[test]
    fn brighter_gamma_lifts_dark_places() {
        let moody = Lighting::FULL.light(4, 0);
        let bright = Lighting {
            gamma: 1.0,
            ..Lighting::FULL
        }
        .light(4, 0);
        assert!(bright[0] > moody[0]);
    }
}
