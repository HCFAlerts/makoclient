use std::collections::HashMap;

use mako_assets::{BlockAtlas, Image, UvRect};
use mako_world::blocks::render_tables;

const TILE: u32 = 16;
const CELL: u32 = 4;

#[derive(Clone, Copy)]
enum Style {
    Opaque,
    Cutout,
    Translucent(u8),
}

fn hash(name: &str) -> u32 {
    name.bytes().fold(0x811C_9DC5u32, |h, b| {
        (h ^ u32::from(b)).wrapping_mul(0x0100_0193)
    })
}

fn is_grey(name: &str) -> bool {
    name == "grass_top"
        || name == "water_still"
        || name == "tallgrass"
        || name == "fern"
        || name == "reeds"
        || name.starts_with("leaves_")
        || name.starts_with("double_plant_grass")
        || name.starts_with("double_plant_fern")
}

fn style(name: &str) -> Style {
    if name == "water_still" {
        Style::Translucent(170)
    } else if name == "ice" || name == "slime" || name.starts_with("glass_") {
        Style::Translucent(140)
    } else if name.starts_with("leaves_")
        || name.starts_with("sapling_")
        || name.starts_with("flower_")
        || name.starts_with("double_plant_")
        || (name.starts_with("mushroom_") && !name.starts_with("mushroom_block"))
        || matches!(
            name,
            "glass"
                | "web"
                | "tallgrass"
                | "fern"
                | "deadbush"
                | "reeds"
                | "mob_spawner"
                | "beacon"
        )
    {
        Style::Cutout
    } else {
        Style::Opaque
    }
}

fn base_color(name: &str) -> [u8; 3] {
    if is_grey(name) {
        return [200, 200, 200];
    }
    let h = hash(name);
    [
        64 + (h & 0x7F) as u8 + ((h >> 21) & 0x1F) as u8,
        64 + ((h >> 7) & 0x7F) as u8,
        64 + ((h >> 14) & 0x7F) as u8,
    ]
}

fn pixel(name: &str, x: u32, y: u32) -> [u8; 4] {
    let alt = ((x / CELL) + (y / CELL)).is_multiple_of(2);
    if name == "grass_side_overlay" {
        return if y < CELL {
            [200, 200, 200, 255]
        } else {
            [0, 0, 0, 0]
        };
    }
    let mut c = base_color(name);
    if name == "grass_side" {
        c = [134, 96, 67];
    }
    if !alt {
        c = c.map(|v| (u16::from(v) * 4 / 5) as u8);
    }
    let alpha = match style(name) {
        Style::Opaque => 255,
        Style::Cutout if alt => 255,
        Style::Cutout => 0,
        Style::Translucent(a) => a,
    };
    [c[0], c[1], c[2], alpha]
}

pub fn checker_atlas() -> BlockAtlas {
    let names: Vec<&str> = render_tables()
        .texture_names()
        .iter()
        .skip(1)
        .map(String::as_str)
        .collect();
    let columns = (names.len() as f32).sqrt().ceil() as u32;
    let rows = (names.len() as u32).div_ceil(columns);
    let width = columns * TILE;
    let height = rows * TILE;
    let mut rgba = vec![0u8; (width * height * 4) as usize];
    for (i, name) in names.iter().enumerate() {
        let (cx, cy) = (i as u32 % columns, i as u32 / columns);
        for y in 0..TILE {
            for x in 0..TILE {
                let at = (((cy * TILE + y) * width + cx * TILE + x) * 4) as usize;
                rgba[at..at + 4].copy_from_slice(&pixel(name, x, y));
            }
        }
    }
    let tiles = names
        .iter()
        .enumerate()
        .map(|(i, name)| {
            let (cx, cy) = (i as u32 % columns, i as u32 / columns);
            let rect = UvRect {
                u0: cx as f32 / columns as f32,
                v0: cy as f32 / rows as f32,
                u1: (cx + 1) as f32 / columns as f32,
                v1: (cy + 1) as f32 / rows as f32,
            };
            ((*name).to_owned(), rect)
        })
        .collect::<HashMap<_, _>>();
    BlockAtlas {
        image: Image {
            width,
            height,
            rgba,
        },
        tiles,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checker_atlas_is_consistent() {
        let atlas = checker_atlas();
        assert_eq!(
            atlas.image.rgba.len(),
            (atlas.image.width * atlas.image.height * 4) as usize
        );
        for name in render_tables().texture_names().iter().skip(1) {
            assert!(atlas.tiles.contains_key(name), "{name}");
        }
    }

    #[test]
    fn overlay_and_cutout_have_transparency() {
        assert_eq!(pixel("grass_side_overlay", 0, 8)[3], 0);
        assert_eq!(pixel("grass_side_overlay", 0, 0)[3], 255);
        assert_eq!(pixel("leaves_oak", CELL, 0)[3], 0);
        assert_eq!(pixel("stone", CELL, 0)[3], 255);
        assert_eq!(pixel("water_still", 0, 0)[3], 170);
    }
}
