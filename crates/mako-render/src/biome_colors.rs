use std::sync::OnceLock;

use mako_assets::{Image, VersionJar};
use mako_world::biome::biome_climate;

const MAP_SIDE: usize = 256;
const SWAMP: [u8; 2] = [6, 134];
const ROOFED_FOREST: [u8; 2] = [29, 157];
const MESA: [u8; 6] = [37, 38, 39, 165, 166, 167];
const SWAMP_LAND: [u8; 3] = [0x6A, 0x70, 0x39];
const SWAMP_WATER: [u8; 3] = [0xE0, 0xFF, 0xAE];
const MESA_GRASS: [u8; 3] = [0x90, 0x81, 0x4D];
const MESA_FOLIAGE: [u8; 3] = [0x9E, 0x81, 0x4D];
const ROOFED_ADD: u32 = 0x28340A;
const WHITE: [u8; 3] = [0xFF; 3];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Grass,
    Foliage,
    Water,
}

#[derive(Debug, Clone)]
pub struct BiomeColors {
    table: Box<[[[u8; 3]; 256]; 3]>,
}

fn sample(map: &Image, temperature: f32, rainfall: f32) -> [u8; 3] {
    let temperature = f64::from(temperature.clamp(0.0, 1.0));
    let rainfall = f64::from(rainfall.clamp(0.0, 1.0)) * temperature;
    let x = ((1.0 - temperature) * 255.0) as usize;
    let y = ((1.0 - rainfall) * 255.0) as usize;
    let scale_x = map.width as usize / MAP_SIDE;
    let scale_y = map.height as usize / MAP_SIDE;
    let i = ((y * scale_y) * map.width as usize + x * scale_x) * 4;
    match map.rgba.get(i..i + 3) {
        Some(&[r, g, b]) => [r, g, b],
        _ => WHITE,
    }
}

fn roofed(color: [u8; 3]) -> [u8; 3] {
    let packed = u32::from(color[0]) << 16 | u32::from(color[1]) << 8 | u32::from(color[2]);
    let mixed = ((packed & 0xFE_FEFE) + ROOFED_ADD) >> 1;
    [(mixed >> 16) as u8, (mixed >> 8) as u8, mixed as u8]
}

impl BiomeColors {
    pub fn from_images(grass: &Image, foliage: &Image) -> Option<Self> {
        let valid = |image: &Image| {
            image.width > 0
                && image.width == image.height
                && (image.width as usize).is_multiple_of(MAP_SIDE)
                && image.rgba.len() == (image.width * image.height * 4) as usize
        };
        if !valid(grass) || !valid(foliage) {
            return None;
        }
        let mut table = Box::new([[WHITE; 256]; 3]);
        for id in 0..=255u8 {
            let climate = biome_climate(id);
            let mut grass_color = sample(grass, climate.temperature, climate.rainfall);
            let mut foliage_color = sample(foliage, climate.temperature, climate.rainfall);
            if SWAMP.contains(&id) {
                grass_color = SWAMP_LAND;
                foliage_color = SWAMP_LAND;
            } else if ROOFED_FOREST.contains(&id) {
                grass_color = roofed(grass_color);
            } else if MESA.contains(&id) {
                grass_color = MESA_GRASS;
                foliage_color = MESA_FOLIAGE;
            }
            table[0][usize::from(id)] = grass_color;
            table[1][usize::from(id)] = foliage_color;
            table[2][usize::from(id)] = if SWAMP.contains(&id) {
                SWAMP_WATER
            } else {
                WHITE
            };
        }
        Some(Self { table })
    }

    pub fn color(&self, kind: Kind, biome: u8) -> [u8; 3] {
        self.table[kind as usize][usize::from(biome)]
    }
}

static COLORS: OnceLock<BiomeColors> = OnceLock::new();

pub fn installed() -> Option<&'static BiomeColors> {
    COLORS.get()
}

pub fn install(colors: BiomeColors) -> bool {
    COLORS.set(colors).is_ok()
}

pub fn install_from_jar(jar: &mut VersionJar) {
    if COLORS.get().is_some() {
        return;
    }
    match jar.biome_colormaps() {
        Ok((grass, foliage)) => match BiomeColors::from_images(&grass, &foliage) {
            Some(colors) => {
                install(colors);
            }
            None => log::warn!("the biome colour maps are not square, plains colours are used"),
        },
        Err(error) => {
            log::warn!("cannot load the biome colour maps, plains colours are used: {error}")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn map(f: impl Fn(usize, usize) -> [u8; 3]) -> Image {
        let mut rgba = Vec::with_capacity(MAP_SIDE * MAP_SIDE * 4);
        for y in 0..MAP_SIDE {
            for x in 0..MAP_SIDE {
                let [r, g, b] = f(x, y);
                rgba.extend_from_slice(&[r, g, b, 255]);
            }
        }
        Image {
            width: MAP_SIDE as u32,
            height: MAP_SIDE as u32,
            rgba,
        }
    }

    fn colors() -> BiomeColors {
        let grass = map(|x, y| [x as u8, y as u8, 1]);
        let foliage = map(|x, y| [x as u8, y as u8, 2]);
        BiomeColors::from_images(&grass, &foliage).unwrap()
    }

    #[test]
    fn plains_reads_the_map_at_temperature_and_rainfall() {
        let c = colors();
        assert_eq!(c.color(Kind::Grass, 1), [50, 173, 1]);
        assert_eq!(c.color(Kind::Foliage, 1), [50, 173, 2]);
    }

    #[test]
    fn desert_and_snow_sit_at_the_map_corners() {
        let c = colors();
        assert_eq!(c.color(Kind::Grass, 2), [0, 255, 1]);
        assert_eq!(c.color(Kind::Grass, 12), [255, 255, 1]);
        assert_eq!(c.color(Kind::Grass, 30), [255, 255, 1]);
    }

    #[test]
    fn swamp_and_mesa_have_fixed_colours() {
        let c = colors();
        for id in [6, 134] {
            assert_eq!(c.color(Kind::Grass, id), [0x6A, 0x70, 0x39]);
            assert_eq!(c.color(Kind::Foliage, id), [0x6A, 0x70, 0x39]);
            assert_eq!(c.color(Kind::Water, id), [0xE0, 0xFF, 0xAE]);
        }
        for id in [37, 38, 39, 165, 166, 167] {
            assert_eq!(c.color(Kind::Grass, id), [0x90, 0x81, 0x4D]);
            assert_eq!(c.color(Kind::Foliage, id), [0x9E, 0x81, 0x4D]);
        }
        assert_eq!(c.color(Kind::Water, 1), WHITE);
    }

    #[test]
    fn roofed_forest_darkens_the_grass_only() {
        let c = colors();
        let plain = sample(&map(|x, y| [x as u8, y as u8, 1]), 0.7, 0.8);
        let expected = roofed(plain);
        assert_eq!(c.color(Kind::Grass, 29), expected);
        assert_eq!(
            c.color(Kind::Foliage, 29),
            sample(&map(|x, y| [x as u8, y as u8, 2]), 0.7, 0.8)
        );
        assert!(expected[0] < plain[0] || expected[1] < plain[1]);
    }

    #[test]
    fn roofed_mix_matches_the_halved_sum() {
        assert_eq!(roofed([0x91, 0xBD, 0x59]), [0x5C, 0x78, 0x31]);
    }

    #[test]
    fn maps_with_a_wrong_size_are_rejected() {
        let bad = Image {
            width: 100,
            height: 100,
            rgba: vec![0; 40000],
        };
        assert!(BiomeColors::from_images(&bad, &bad).is_none());
    }
}
