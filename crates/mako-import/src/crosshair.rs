use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use mako_mods::{CROSSHAIR_GRID, CrosshairPixels};

const PREFIX: &str = "LCCH-";
const MAX_GRID: usize = 64;

pub(crate) fn decode(text: &str) -> Option<CrosshairPixels> {
    let (size, data) = text.trim().strip_prefix(PREFIX)?.split_once('-')?;
    let size: usize = size.parse().ok().filter(|n| (1..=MAX_GRID).contains(n))?;
    let bytes = STANDARD.decode(data.trim()).ok()?;
    if bytes.len() < (size * size).div_ceil(8) {
        return None;
    }
    let lit: Vec<(usize, usize)> = (0..size * size)
        .filter(|i| (bytes[i / 8] >> (i % 8)) & 1 == 1)
        .map(|i| (i % size, i / size))
        .collect();
    if lit.is_empty() {
        return None;
    }
    let mut pixels = CrosshairPixels::EMPTY;
    if size <= CROSSHAIR_GRID {
        let shift = (CROSSHAIR_GRID - size) / 2;
        for (x, y) in lit {
            pixels.set(x + shift, y + shift, true);
        }
        return Some(pixels);
    }
    let crop = (size - CROSSHAIR_GRID) / 2;
    let window = crop..crop + CROSSHAIR_GRID;
    if lit
        .iter()
        .all(|(x, y)| window.contains(x) && window.contains(y))
    {
        for (x, y) in lit {
            pixels.set(x - crop, y - crop, true);
        }
    } else {
        for (x, y) in lit {
            pixels.set(x * CROSSHAIR_GRID / size, y * CROSSHAIR_GRID / size, true);
        }
    }
    Some(pixels)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn encode(size: usize, lit: &[(usize, usize)]) -> String {
        let mut bytes = vec![0u8; (size * size).div_ceil(8)];
        for &(x, y) in lit {
            let i = y * size + x;
            bytes[i / 8] |= 1 << (i % 8);
        }
        format!("{PREFIX}{size}-{}", STANDARD.encode(bytes))
    }

    fn lit(pixels: CrosshairPixels) -> Vec<(usize, usize)> {
        (0..CROSSHAIR_GRID)
            .flat_map(|y| (0..CROSSHAIR_GRID).map(move |x| (x, y)))
            .filter(|&(x, y)| pixels.is_set(x, y))
            .collect()
    }

    #[test]
    fn a_small_grid_is_centered() {
        let plus = [
            (2, 0),
            (2, 1),
            (0, 2),
            (1, 2),
            (2, 2),
            (3, 2),
            (4, 2),
            (2, 3),
            (2, 4),
        ];
        let pixels = decode(&encode(5, &plus)).unwrap();
        let mut expected: Vec<(usize, usize)> = plus.iter().map(|&(x, y)| (x + 5, y + 5)).collect();
        expected.sort_by_key(|&(x, y)| (y, x));
        assert_eq!(lit(pixels), expected);
        assert!(pixels.is_set(7, 7));
    }

    #[test]
    fn the_bit_layout_is_row_major_and_least_significant_first() {
        let pixels = decode("LCCH-3-AgE=").unwrap();
        assert_eq!(lit(pixels), [(7, 6), (8, 8)]);
        let off_center = decode(&encode(3, &[(0, 1)])).unwrap();
        assert_eq!(lit(off_center), [(6, 7)]);
    }

    #[test]
    fn a_big_grid_that_fits_the_middle_is_cropped() {
        let pixels = decode(&encode(21, &[(10, 10), (10, 5), (14, 10)])).unwrap();
        assert_eq!(lit(pixels), [(7, 2), (7, 7), (11, 7)]);
    }

    #[test]
    fn a_big_grid_with_far_pixels_is_scaled_down() {
        let pixels = decode(&encode(30, &[(0, 0), (29, 29), (15, 15)])).unwrap();
        assert_eq!(lit(pixels), [(0, 0), (7, 7), (14, 14)]);
    }

    #[test]
    fn broken_or_empty_values_are_refused() {
        for bad in [
            "",
            "LCCH-",
            "LCCH-0-AA==",
            "LCCH-65-AA==",
            "LCCH-x-AA==",
            "LCCH-5-!!!",
            "LCCH-5-AA==",
            "LCCH-1-AA==",
            "NOPE-3-AgE=",
        ] {
            assert!(decode(bad).is_none(), "{bad}");
        }
    }
}
