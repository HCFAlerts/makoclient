use crate::ui::Color;

pub const BADGE_WIDTH: f32 = 10.0;
pub const BADGE_ADVANCE: f32 = 12.0;

const WHITE: Color = [1.0; 4];

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BadgeRun {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub color: Color,
}

const fn run(x: u8, y: u8, width: u8) -> BadgeRun {
    BadgeRun {
        x: x as f32,
        y: y as f32,
        width: width as f32,
        color: WHITE,
    }
}

pub const BADGE_RUNS: [BadgeRun; 9] = [
    run(4, 0, 1),
    run(3, 1, 2),
    run(0, 2, 1),
    run(2, 2, 7),
    run(0, 3, 10),
    run(0, 4, 1),
    run(2, 4, 7),
    run(5, 5, 2),
    run(6, 6, 1),
];

#[cfg(test)]
mod tests {
    use super::*;

    const PIXELS: [&[u8; 10]; 7] = [
        b"....#.....",
        b"...##.....",
        b"#.#######.",
        b"##########",
        b"#.#######.",
        b".....##...",
        b"......#...",
    ];

    #[test]
    fn the_runs_draw_the_shark_picture() {
        let mut drawn = [[b'.'; 10]; 7];
        for run in BADGE_RUNS {
            assert!(run.x >= 0.0 && run.x + run.width <= BADGE_WIDTH);
            assert_eq!(run.color, WHITE);
            let row = &mut drawn[run.y as usize];
            for pixel in &mut row[run.x as usize..(run.x + run.width) as usize] {
                assert_eq!(*pixel, b'.');
                *pixel = b'#';
            }
        }
        for (row, expected) in drawn.iter().zip(PIXELS) {
            assert_eq!(row, expected);
        }
        const { assert!(BADGE_ADVANCE > BADGE_WIDTH) };
    }
}
