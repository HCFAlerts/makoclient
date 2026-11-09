use std::collections::HashMap;

use mako_assets::{BlockAtlas, Image, UvRect};

const TILE: u32 = 16;
const CELL: u32 = 4;
const NAMES: [&str; 6] = [
    "grass_top",
    "grass_side",
    "grass_side_overlay",
    "dirt",
    "stone",
    "planks_oak",
];

fn pixel(name: &str, x: u32, y: u32) -> [u8; 4] {
    let alt = ((x / CELL) + (y / CELL)).is_multiple_of(2);
    let pick = |a: [u8; 3], b: [u8; 3]| {
        let c = if alt { a } else { b };
        [c[0], c[1], c[2], 255]
    };
    match name {
        "grass_top" => pick([190, 190, 190], [150, 150, 150]),
        "grass_side" | "dirt" => pick([134, 96, 67], [110, 78, 52]),
        "grass_side_overlay" => {
            if y < CELL {
                pick([190, 190, 190], [150, 150, 150])
            } else {
                [0, 0, 0, 0]
            }
        }
        "stone" => pick([128, 128, 128], [104, 104, 104]),
        _ => pick([188, 152, 98], [160, 130, 82]),
    }
}

pub fn checker_atlas() -> BlockAtlas {
    let columns = NAMES.len() as u32;
    let width = columns * TILE;
    let mut rgba = Vec::with_capacity((width * TILE * 4) as usize);
    for y in 0..TILE {
        for x in 0..width {
            let name = NAMES[(x / TILE) as usize];
            rgba.extend_from_slice(&pixel(name, x % TILE, y));
        }
    }
    let tiles = NAMES
        .iter()
        .enumerate()
        .map(|(i, name)| {
            let rect = UvRect {
                u0: i as f32 / columns as f32,
                v0: 0.0,
                u1: (i + 1) as f32 / columns as f32,
                v1: 1.0,
            };
            ((*name).to_owned(), rect)
        })
        .collect::<HashMap<_, _>>();
    BlockAtlas {
        image: Image {
            width,
            height: TILE,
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
        for name in NAMES {
            assert!(atlas.tiles.contains_key(name), "{name}");
        }
    }
}
