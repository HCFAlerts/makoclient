use super::blocks::{COCOA, LEAVES, LEAVES_2, LOG, LOG_2, VINE, state};
use super::noise::Rng;

pub const AXIS_Y: u8 = 0;
pub const AXIS_X: u8 = 4;
pub const AXIS_Z: u8 = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TreeShape {
    SmallOak,
    FancyOak,
    SwampOak,
    Birch,
    Spruce,
    Pine,
    SmallJungle,
    BigJungle,
    Acacia,
    DarkOak,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TreePart {
    Log(u8),
    Leaves,
    Vine(u8),
    Cocoa(u8),
}

impl TreeShape {
    pub fn state(self, part: TreePart) -> u16 {
        let (log, leaves, variant) = match self {
            Self::SmallOak | Self::FancyOak | Self::SwampOak => (LOG, LEAVES, 0),
            Self::Spruce | Self::Pine => (LOG, LEAVES, 1),
            Self::Birch => (LOG, LEAVES, 2),
            Self::SmallJungle | Self::BigJungle => (LOG, LEAVES, 3),
            Self::Acacia => (LOG_2, LEAVES_2, 0),
            Self::DarkOak => (LOG_2, LEAVES_2, 1),
        };
        match part {
            TreePart::Log(axis) => state(log, variant | axis),
            TreePart::Leaves => state(leaves, variant),
            TreePart::Vine(mask) => state(VINE, mask),
            TreePart::Cocoa(meta) => state(COCOA, meta),
        }
    }

    pub fn trunk_width(self) -> i32 {
        match self {
            Self::BigJungle | Self::DarkOak => 2,
            _ => 1,
        }
    }

    pub fn reach(self) -> i32 {
        match self {
            Self::SmallOak | Self::Birch | Self::SwampOak => 4,
            Self::Spruce | Self::Pine => 4,
            Self::SmallJungle => 5,
            Self::Acacia => 6,
            Self::DarkOak => 7,
            Self::FancyOak => 8,
            Self::BigJungle => 10,
        }
    }
}

const SIDE: i32 = 12;
const SPAN: usize = (SIDE * 2 + 1) as usize;
const TALL: usize = 48;

const EMPTY: u8 = 0;
const LEAF: u8 = 1;
const WOOD: u8 = 2;

struct Canvas {
    grid: Vec<u8>,
    logs: Vec<([i32; 3], u8)>,
    extras: Vec<([i32; 3], TreePart)>,
}

impl Canvas {
    fn new() -> Self {
        Self {
            grid: vec![EMPTY; SPAN * SPAN * TALL],
            logs: Vec::new(),
            extras: Vec::new(),
        }
    }

    fn slot(at: [i32; 3]) -> Option<usize> {
        if at[0].abs() > SIDE || at[2].abs() > SIDE || !(0..TALL as i32).contains(&at[1]) {
            return None;
        }
        Some(((at[1] as usize) * SPAN + (at[2] + SIDE) as usize) * SPAN + (at[0] + SIDE) as usize)
    }

    fn get(&self, at: [i32; 3]) -> u8 {
        Self::slot(at).map_or(EMPTY, |i| self.grid[i])
    }

    fn log(&mut self, at: [i32; 3], axis: u8) {
        if let Some(i) = Self::slot(at)
            && self.grid[i] != WOOD
        {
            self.grid[i] = WOOD;
            self.logs.push((at, axis));
        }
    }

    fn leaf(&mut self, at: [i32; 3]) {
        if let Some(i) = Self::slot(at)
            && self.grid[i] == EMPTY
        {
            self.grid[i] = LEAF;
        }
    }

    fn line(&mut self, from: [i32; 3], to: [i32; 3]) {
        let delta = [to[0] - from[0], to[1] - from[1], to[2] - from[2]];
        let steps = delta.iter().map(|d| d.abs()).max().unwrap_or(0).max(1);
        let axis = if delta[1].abs() >= delta[0].abs().max(delta[2].abs()) {
            AXIS_Y
        } else if delta[0].abs() >= delta[2].abs() {
            AXIS_X
        } else {
            AXIS_Z
        };
        for i in 0..=steps {
            let at = [0, 1, 2]
                .map(|k| from[k] + (delta[k] as f32 * i as f32 / steps as f32).round() as i32);
            self.log(at, axis);
        }
    }

    fn vine_on(&mut self, at: [i32; 3], mask: u8, length: i32) {
        for drop in 0..length {
            let cell = [at[0], at[1] - drop, at[2]];
            if cell[1] < 1 || self.get(cell) != EMPTY {
                break;
            }
            self.extras.push((cell, TreePart::Vine(mask)));
        }
    }

    fn hang_from_leaves(&mut self, rng: &mut Rng, one_in: u32) {
        let leaves: Vec<[i32; 3]> = (0..TALL as i32)
            .flat_map(|y| (-SIDE..=SIDE).flat_map(move |z| (-SIDE..=SIDE).map(move |x| [x, y, z])))
            .filter(|&at| self.get(at) == LEAF)
            .collect();
        for at in leaves {
            for (offset, mask) in FACES {
                let cell = [at[0] - offset[0], at[1], at[2] - offset[1]];
                if self.get(cell) == EMPTY && rng.one_in(one_in) {
                    let length = 1 + rng.below(3) as i32;
                    self.vine_on(cell, mask, length);
                }
            }
        }
    }

    fn vines_on_trunk(&mut self, rng: &mut Rng, one_in: u32) {
        let logs = self.logs.clone();
        for (at, _) in logs {
            for (offset, mask) in FACES {
                let cell = [at[0] - offset[0], at[1], at[2] - offset[1]];
                if self.get(cell) == EMPTY && rng.one_in(one_in) {
                    let length = 2 + rng.below(4) as i32;
                    self.vine_on(cell, mask, length);
                }
            }
        }
    }

    fn finish(self, mut place: impl FnMut([i32; 3], TreePart)) {
        for &(at, axis) in &self.logs {
            place(at, TreePart::Log(axis));
        }
        for y in 0..TALL as i32 {
            for z in -SIDE..=SIDE {
                for x in -SIDE..=SIDE {
                    if self.get([x, y, z]) == LEAF {
                        place([x, y, z], TreePart::Leaves);
                    }
                }
            }
        }
        for (at, part) in self.extras {
            place(at, part);
        }
    }
}

const FACES: [([i32; 2], u8); 4] = [([1, 0], 8), ([-1, 0], 2), ([0, 1], 1), ([0, -1], 4)];

pub fn build(shape: TreeShape, seed: u64, place: impl FnMut([i32; 3], TreePart)) {
    let mut rng = Rng::new(seed);
    let mut canvas = Canvas::new();
    match shape {
        TreeShape::SmallOak => {
            let height = 4 + rng.below(3) as i32;
            round(&mut canvas, &mut rng, height);
        }
        TreeShape::SwampOak => {
            let height = 5 + rng.below(3) as i32;
            round(&mut canvas, &mut rng, height);
            canvas.hang_from_leaves(&mut rng, 5);
        }
        TreeShape::Birch => {
            let height = 5 + rng.below(3) as i32;
            round(&mut canvas, &mut rng, height);
        }
        TreeShape::SmallJungle => {
            let height = 4 + rng.below(7) as i32;
            round(&mut canvas, &mut rng, height);
            canvas.vines_on_trunk(&mut rng, 3);
            canvas.hang_from_leaves(&mut rng, 8);
        }
        TreeShape::FancyOak => fancy(&mut canvas, &mut rng),
        TreeShape::Spruce => {
            let height = 6 + rng.below(5) as i32;
            let bare = 2 + rng.below(2) as i32;
            conifer(&mut canvas, &mut rng, height, bare, 3);
        }
        TreeShape::Pine => {
            let height = 7 + rng.below(5) as i32;
            conifer(&mut canvas, &mut rng, height, 2 + height / 3, 2);
        }
        TreeShape::BigJungle => big_jungle(&mut canvas, &mut rng),
        TreeShape::Acacia => acacia(&mut canvas, &mut rng),
        TreeShape::DarkOak => dark_oak(&mut canvas, &mut rng),
    }
    canvas.finish(place);
}

fn round(canvas: &mut Canvas, rng: &mut Rng, height: i32) {
    for y in 1..=height {
        canvas.log([0, y, 0], AXIS_Y);
    }
    for (layer, radius) in [
        (height - 2, 2i32),
        (height - 1, 2),
        (height, 1),
        (height + 1, 1),
    ] {
        for dz in -radius..=radius {
            for dx in -radius..=radius {
                let corner = dx.abs() == radius && dz.abs() == radius;
                if corner && (layer == height + 1 || rng.one_in(2)) {
                    continue;
                }
                canvas.leaf([dx, layer, dz]);
            }
        }
    }
}

fn blob(canvas: &mut Canvas, rng: &mut Rng, centre: [i32; 3], radius: f32) {
    let reach = radius.ceil() as i32;
    for dy in -reach..=reach {
        for dz in -reach..=reach {
            for dx in -reach..=reach {
                let d = (dx * dx + dz * dz) as f32 + (dy as f32 * 1.25).powi(2);
                let edge = radius * radius;
                if d > edge || (d > edge - 2.0 && rng.one_in(4)) {
                    continue;
                }
                canvas.leaf([centre[0] + dx, centre[1] + dy, centre[2] + dz]);
            }
        }
    }
}

fn cluster(canvas: &mut Canvas, rng: &mut Rng, centre: [i32; 3]) {
    for (dy, limit) in [(-1, 4.5f32), (0, 6.5), (1, 6.5), (2, 3.0)] {
        for dz in -2..=2i32 {
            for dx in -2..=2i32 {
                let d = (dx * dx + dz * dz) as f32;
                if d > limit || (d > limit - 1.5 && rng.one_in(5)) {
                    continue;
                }
                canvas.leaf([centre[0] + dx, centre[1] + dy, centre[2] + dz]);
            }
        }
    }
}

fn fancy(canvas: &mut Canvas, rng: &mut Rng) {
    let height = 9 + rng.below(6) as i32;
    for y in 1..=height {
        canvas.log([0, y, 0], AXIS_Y);
    }
    cluster(canvas, rng, [0, height, 0]);
    let branches = 3 + rng.below(3) as i32;
    let turn = rng.unit() * std::f32::consts::TAU;
    for i in 0..branches {
        let start_y =
            height * 2 / 5 + (height * 3 / 5 - 2) * i / branches.max(1) + rng.below(2) as i32;
        let angle = turn + i as f32 * std::f32::consts::TAU / branches as f32;
        let length = 2.5 + rng.unit() * 1.5;
        let end = [
            (angle.cos() * length).round() as i32,
            start_y + 1 + rng.below(3) as i32,
            (angle.sin() * length).round() as i32,
        ];
        canvas.line([0, start_y, 0], end);
        cluster(canvas, rng, [end[0], end[1], end[2]]);
    }
}

fn disc(canvas: &mut Canvas, y: i32, radius: i32) {
    for dz in -radius..=radius {
        for dx in -radius..=radius {
            if dx.abs() == radius && dz.abs() == radius && radius >= 1 {
                continue;
            }
            canvas.leaf([dx, y, dz]);
        }
    }
}

fn conifer(canvas: &mut Canvas, rng: &mut Rng, height: i32, bare: i32, cap: i32) {
    for y in 1..=height {
        canvas.log([0, y, 0], AXIS_Y);
    }
    let mut radius = rng.below(2) as i32;
    let (mut min, mut max) = (0, 1);
    for y in (bare + 1..=height + 1).rev() {
        disc(canvas, y, radius);
        if radius >= max {
            radius = min;
            min = 1;
            max = (max + 1).min(cap);
        } else {
            radius += 1;
        }
    }
}

fn wide_disc(canvas: &mut Canvas, y: i32, radius: f32, rng: &mut Rng, ragged: bool) {
    let reach = radius.ceil() as i32 + 1;
    for dz in -reach + 1..=reach {
        for dx in -reach + 1..=reach {
            let d = (dx as f32 - 0.5).powi(2) + (dz as f32 - 0.5).powi(2);
            let edge = radius * radius;
            if d > edge || (ragged && d > edge * 0.78 && rng.one_in(3)) {
                continue;
            }
            canvas.leaf([dx, y, dz]);
        }
    }
}

fn big_trunk(canvas: &mut Canvas, height: i32) {
    for y in 1..=height {
        for (dx, dz) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
            canvas.log([dx, y, dz], AXIS_Y);
        }
    }
}

fn big_jungle(canvas: &mut Canvas, rng: &mut Rng) {
    let height = 12 + rng.below(13) as i32;
    big_trunk(canvas, height);
    for (dy, radius) in [(-1, 3.0), (0, 4.2), (1, 3.4), (2, 2.0)] {
        wide_disc(canvas, height + dy, radius, rng, true);
    }
    let branches = 3 + rng.below(3);
    for i in 0..branches {
        let start_y = height / 2 + rng.below((height / 2 - 2).max(1) as u32) as i32;
        let angle = (i as f32 + rng.unit()) * std::f32::consts::TAU / branches as f32;
        let (sx, sz) = (angle.cos(), angle.sin());
        let length = 3 + rng.below(3) as i32;
        let mut last = [0, start_y, 0];
        for step in 1..=length {
            last = [
                (sx * step as f32 * 1.2).round() as i32 + i32::from(sx > 0.0),
                start_y + step / 2,
                (sz * step as f32 * 1.2).round() as i32 + i32::from(sz > 0.0),
            ];
            canvas.log(last, if sx.abs() > sz.abs() { AXIS_X } else { AXIS_Z });
        }
        blob(canvas, rng, [last[0], last[1] + 1, last[2]], 2.6);
    }
    canvas.vines_on_trunk(rng, 4);
    canvas.hang_from_leaves(rng, 10);
    for y in 4..height - 3 {
        for (cell, meta) in [
            ([2, y, 0], 1),
            ([2, y, 1], 1),
            ([-1, y, 0], 3),
            ([-1, y, 1], 3),
            ([0, y, 2], 2),
            ([1, y, 2], 2),
            ([0, y, -1], 0),
            ([1, y, -1], 0),
        ] {
            if canvas.get(cell) == EMPTY && rng.one_in(14) {
                let age = rng.below(3) as u8;
                canvas
                    .extras
                    .push((cell, TreePart::Cocoa(meta | (age << 2))));
            }
        }
    }
}

fn acacia(canvas: &mut Canvas, rng: &mut Rng) {
    const DIRS: [[i32; 2]; 4] = [[1, 0], [-1, 0], [0, 1], [0, -1]];
    let straight = 3 + rng.below(3) as i32;
    let dir = DIRS[rng.below(4) as usize];
    for y in 1..=straight {
        canvas.log([0, y, 0], AXIS_Y);
    }
    let steps = 1 + rng.below(3) as i32;
    let mut end = [0, straight, 0];
    for step in 1..=steps {
        end = [dir[0] * step, straight + step, dir[1] * step];
        canvas.log(end, AXIS_Y);
    }
    canopy(canvas, end, 2);
    if rng.one_in(2) {
        let other = DIRS
            .into_iter()
            .filter(|d| *d != dir)
            .nth(rng.below(3) as usize)
            .unwrap_or(dir);
        let start = straight - 1 - rng.below(2) as i32;
        let steps = 1 + rng.below(2) as i32;
        let mut tip = [0, start, 0];
        for step in 1..=steps {
            tip = [other[0] * step, start + step, other[1] * step];
            canvas.log(tip, AXIS_Y);
        }
        canopy(canvas, tip, 1);
    }
}

fn canopy(canvas: &mut Canvas, centre: [i32; 3], radius: i32) {
    for dz in -radius..=radius {
        for dx in -radius..=radius {
            if radius > 1 && dx.abs() == radius && dz.abs() == radius {
                continue;
            }
            canvas.leaf([centre[0] + dx, centre[1], centre[2] + dz]);
        }
    }
    for dz in -1..=1 {
        for dx in -1..=1 {
            canvas.leaf([centre[0] + dx, centre[1] + 1, centre[2] + dz]);
        }
    }
}

fn dark_oak(canvas: &mut Canvas, rng: &mut Rng) {
    let height = 6 + rng.below(4) as i32;
    big_trunk(canvas, height);
    for (dy, radius) in [(-2, 2.6), (-1, 3.6), (0, 3.9), (1, 3.2), (2, 1.9)] {
        wide_disc(canvas, height + dy, radius, rng, true);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHAPES: [TreeShape; 10] = [
        TreeShape::SmallOak,
        TreeShape::FancyOak,
        TreeShape::SwampOak,
        TreeShape::Birch,
        TreeShape::Spruce,
        TreeShape::Pine,
        TreeShape::SmallJungle,
        TreeShape::BigJungle,
        TreeShape::Acacia,
        TreeShape::DarkOak,
    ];

    fn cells(shape: TreeShape, seed: u64) -> Vec<([i32; 3], TreePart)> {
        let mut out = Vec::new();
        build(shape, seed, |at, part| out.push((at, part)));
        out
    }

    #[test]
    fn every_shape_stays_inside_its_reach_and_sits_on_the_ground() {
        for shape in SHAPES {
            for seed in 0..40 {
                let parts = cells(shape, seed);
                let logs = parts
                    .iter()
                    .filter(|(_, p)| matches!(p, TreePart::Log(_)))
                    .count();
                assert!(logs >= 4, "{shape:?} has {logs} logs");
                assert!(parts.iter().all(|(at, _)| at[1] >= 1));
                assert!(
                    parts
                        .iter()
                        .all(|(at, _)| at[0].abs() <= shape.reach() && at[2].abs() <= shape.reach()),
                    "{shape:?} leaves its reach"
                );
                assert!(parts.iter().any(|(at, p)| at[1] == 1
                    && at[0].abs() <= 1
                    && at[2].abs() <= 1
                    && matches!(p, TreePart::Log(_))));
            }
        }
    }

    #[test]
    fn heights_match_the_published_ranges() {
        let top = |shape, seed| {
            cells(shape, seed)
                .iter()
                .filter(|(_, p)| matches!(p, TreePart::Log(_)))
                .map(|(at, _)| at[1])
                .max()
                .unwrap_or(0)
        };
        for seed in 0..60 {
            assert!((4..=6).contains(&top(TreeShape::SmallOak, seed)));
            assert!((5..=7).contains(&top(TreeShape::Birch, seed)));
            assert!((6..=10).contains(&top(TreeShape::Spruce, seed)));
            assert!((12..=24).contains(&top(TreeShape::BigJungle, seed)));
            assert!((6..=9).contains(&top(TreeShape::DarkOak, seed)));
        }
    }

    #[test]
    fn small_oak_has_two_wide_layers_and_two_narrow_ones() {
        let parts = cells(TreeShape::SmallOak, 3);
        let height = parts
            .iter()
            .filter(|(at, p)| at[0] == 0 && at[2] == 0 && matches!(p, TreePart::Log(_)))
            .count() as i32;
        let width = |layer: i32| {
            let xs: Vec<i32> = parts
                .iter()
                .filter(|(at, p)| at[1] == layer && *p == TreePart::Leaves)
                .map(|(at, _)| at[0])
                .collect();
            xs.iter().max().unwrap_or(&0) - xs.iter().min().unwrap_or(&0) + 1
        };
        assert_eq!(width(height - 2), 5);
        assert_eq!(width(height - 1), 5);
        assert_eq!(width(height), 3);
        assert_eq!(width(height + 1), 3);
    }

    #[test]
    fn jungle_trees_carry_vines_and_big_ones_cocoa() {
        let mut vines = 0;
        let mut cocoa = 0;
        for seed in 0..30 {
            for (_, part) in cells(TreeShape::BigJungle, seed) {
                match part {
                    TreePart::Vine(mask) => {
                        assert!(mask != 0 && mask < 16);
                        vines += 1;
                    }
                    TreePart::Cocoa(_) => cocoa += 1,
                    _ => {}
                }
            }
        }
        assert!(vines > 100 && cocoa > 10);
    }

    #[test]
    fn logs_carry_the_axis_of_their_branch() {
        let axes: std::collections::HashSet<u8> = (0..30)
            .flat_map(|seed| cells(TreeShape::FancyOak, seed))
            .filter_map(|(_, p)| match p {
                TreePart::Log(axis) => Some(axis),
                _ => None,
            })
            .collect();
        assert!(axes.contains(&AXIS_Y) && axes.contains(&AXIS_X) && axes.contains(&AXIS_Z));
    }
}
