pub const CROSSHAIR_GRID: usize = 15;
const ROW_MASK: u16 = (1 << CROSSHAIR_GRID) - 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CrosshairPixels([u16; CROSSHAIR_GRID]);

impl Default for CrosshairPixels {
    fn default() -> Self {
        let mut pixels = Self::EMPTY;
        let middle = CROSSHAIR_GRID / 2;
        for i in middle - 4..=middle + 4 {
            pixels.set(i, middle, true);
            pixels.set(middle, i, true);
        }
        pixels
    }
}

impl CrosshairPixels {
    pub const EMPTY: Self = Self([0; CROSSHAIR_GRID]);

    pub(crate) fn from_rows(rows: [u16; CROSSHAIR_GRID]) -> Option<Self> {
        rows.iter()
            .all(|row| row & !ROW_MASK == 0)
            .then_some(Self(rows))
    }

    pub fn rows(self) -> [u16; CROSSHAIR_GRID] {
        self.0
    }

    pub fn set(&mut self, x: usize, y: usize, on: bool) {
        if x >= CROSSHAIR_GRID || y >= CROSSHAIR_GRID {
            return;
        }
        let mask = 1 << x;
        if on {
            self.0[y] |= mask;
        } else {
            self.0[y] &= !mask;
        }
    }

    pub fn is_set(self, x: usize, y: usize) -> bool {
        x < CROSSHAIR_GRID && y < CROSSHAIR_GRID && self.0[y] & (1 << x) != 0
    }
}
