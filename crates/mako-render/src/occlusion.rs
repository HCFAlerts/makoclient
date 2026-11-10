use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hasher};

use glam::Vec3;
use mako_world::SectionPos;

const ROWS: usize = 256;

#[derive(Default, Clone, Copy)]
pub struct CoordHasher(u64);

impl Hasher for CoordHasher {
    fn finish(&self) -> u64 {
        self.0
    }

    fn write(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.0 = (self.0.rotate_left(5) ^ u64::from(b)).wrapping_mul(0x517C_C1B7_2722_0A95);
        }
    }

    fn write_i32(&mut self, v: i32) {
        self.0 = (self.0.rotate_left(5) ^ u64::from(v as u32)).wrapping_mul(0x517C_C1B7_2722_0A95);
    }
}

pub type CoordBuild = BuildHasherDefault<CoordHasher>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Connectivity([u8; 6]);

impl Connectivity {
    pub const OPEN: Self = Self([0x3E, 0x3D, 0x3B, 0x37, 0x2F, 0x1F]);
    pub const CLOSED: Self = Self([0; 6]);

    pub fn connects(self, a: usize, b: usize) -> bool {
        self.0[a] >> b & 1 != 0
    }

    pub fn is_open(self) -> bool {
        self == Self::OPEN
    }

    pub fn is_closed(self) -> bool {
        self == Self::CLOSED
    }

    fn link(&mut self, faces: u8) {
        for a in 0..6 {
            if faces >> a & 1 != 0 {
                self.0[a] |= faces & !(1 << a);
            }
        }
    }

    pub fn from_open_rows(rows: &[u16; ROWS], stack: &mut Vec<u16>) -> Self {
        let mut open = *rows;
        let mut conn = Self::CLOSED;
        for row in 0..ROWS {
            while open[row] != 0 {
                let x = open[row].trailing_zeros() as u16;
                open[row] &= !(1 << x);
                stack.clear();
                stack.push(row as u16 * 16 + x);
                let mut faces = 0u8;
                while let Some(cell) = stack.pop() {
                    let (x, r) = (cell & 15, cell >> 4);
                    let (y, z) = (r >> 4, r & 15);
                    if x == 0 {
                        faces |= 1 << 5;
                    } else if open[r as usize] >> (x - 1) & 1 != 0 {
                        open[r as usize] &= !(1 << (x - 1));
                        stack.push(cell - 1);
                    }
                    if x == 15 {
                        faces |= 1 << 4;
                    } else if open[r as usize] >> (x + 1) & 1 != 0 {
                        open[r as usize] &= !(1 << (x + 1));
                        stack.push(cell + 1);
                    }
                    let mut visit = |rr: u16, c: u16| {
                        if open[rr as usize] >> x & 1 != 0 {
                            open[rr as usize] &= !(1 << x);
                            stack.push(c);
                        }
                    };
                    if z == 0 {
                        faces |= 1 << 2;
                    } else {
                        visit(r - 1, cell - 16);
                    }
                    if z == 15 {
                        faces |= 1 << 3;
                    } else {
                        visit(r + 1, cell + 16);
                    }
                    if y == 0 {
                        faces |= 1 << 1;
                    } else {
                        visit(r - 16, cell - 256);
                    }
                    if y == 15 {
                        faces |= 1 << 0;
                    } else {
                        visit(r + 16, cell + 256);
                    }
                }
                conn.link(faces);
                if conn.is_open() {
                    return conn;
                }
            }
        }
        conn
    }
}

const STEP: [[i32; 3]; 6] = [
    [0, 1, 0],
    [0, -1, 0],
    [0, 0, -1],
    [0, 0, 1],
    [1, 0, 0],
    [-1, 0, 0],
];
const START_ENTRY: u8 = 6;

pub fn section_of(eye: Vec3) -> SectionPos {
    SectionPos {
        x: (eye.x / 16.0).floor() as i32,
        y: (eye.y / 16.0).floor() as i32,
        z: (eye.z / 16.0).floor() as i32,
    }
}

#[derive(Default)]
pub struct Occlusion {
    graph: HashMap<SectionPos, Connectivity, CoordBuild>,
    bounds: Option<([i32; 3], [i32; 3])>,
    visited: HashMap<SectionPos, u8, CoordBuild>,
    queue: Vec<(SectionPos, u8)>,
}

impl Occlusion {
    pub fn record(&mut self, pos: SectionPos, conn: Connectivity) {
        let (lo, hi) = self
            .bounds
            .get_or_insert(([pos.x, 0, pos.z], [pos.x, 15, pos.z]));
        for (i, v) in [pos.x, pos.y, pos.z].into_iter().enumerate() {
            lo[i] = lo[i].min(v);
            hi[i] = hi[i].max(v);
        }
        if conn.is_open() {
            self.graph.remove(&pos);
        } else {
            self.graph.insert(pos, conn);
        }
    }

    pub fn forget(&mut self, pos: SectionPos) {
        self.graph.remove(&pos);
    }

    pub fn clear(&mut self) {
        self.graph.clear();
        self.bounds = None;
    }

    fn inside_bounds(&self, p: SectionPos) -> bool {
        self.bounds.is_some_and(|(lo, hi)| {
            p.x >= lo[0] - 1
                && p.x <= hi[0] + 1
                && p.y >= lo[1] - 1
                && p.y <= hi[1] + 1
                && p.z >= lo[2] - 1
                && p.z <= hi[2] + 1
        })
    }

    pub fn flood(
        &mut self,
        eye: Vec3,
        in_frustum: impl Fn(SectionPos) -> bool,
    ) -> Option<&HashMap<SectionPos, u8, CoordBuild>> {
        let start = section_of(eye);
        if !self.inside_bounds(start) || self.graph.get(&start).is_some_and(|c| c.is_closed()) {
            return None;
        }
        self.visited.clear();
        self.queue.clear();
        self.visited.insert(start, 1 << START_ENTRY);
        self.queue.push((start, START_ENTRY));
        while let Some((p, entry)) = self.queue.pop() {
            let conn = self.graph.get(&p).copied().unwrap_or(Connectivity::OPEN);
            for (face, step) in STEP.iter().enumerate() {
                if entry != START_ENTRY && !conn.connects(usize::from(entry), face) {
                    continue;
                }
                let rel = [p.x - start.x, p.y - start.y, p.z - start.z];
                let toward_start = (0..3).any(|a| rel[a] * step[a] < 0);
                if toward_start {
                    continue;
                }
                let q = SectionPos {
                    x: p.x + step[0],
                    y: p.y + step[1],
                    z: p.z + step[2],
                };
                if !self.inside_bounds(q) || !in_frustum(q) {
                    continue;
                }
                let bit = 1u8 << (face ^ 1);
                let seen = self.visited.entry(q).or_insert(0);
                if *seen & bit == 0 {
                    *seen |= bit;
                    self.queue.push((q, (face ^ 1) as u8));
                }
            }
        }
        Some(&self.visited)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rows_with(solid: impl Fn(usize, usize, usize) -> bool) -> [u16; ROWS] {
        let mut rows = [0u16; ROWS];
        for y in 0..16 {
            for z in 0..16 {
                for x in 0..16 {
                    if !solid(x, y, z) {
                        rows[y * 16 + z] |= 1 << x;
                    }
                }
            }
        }
        rows
    }

    fn conn(solid: impl Fn(usize, usize, usize) -> bool) -> Connectivity {
        Connectivity::from_open_rows(&rows_with(solid), &mut Vec::new())
    }

    #[test]
    fn empty_section_is_open_and_solid_section_is_closed() {
        assert!(conn(|_, _, _| false).is_open());
        assert!(conn(|_, _, _| true).is_closed());
    }

    #[test]
    fn wall_separates_only_the_faces_behind_it() {
        let c = conn(|x, _, _| x == 8);
        assert!(!c.connects(4, 5));
        assert!(!c.connects(5, 4));
        assert!(c.connects(0, 4));
        assert!(c.connects(0, 5));
        assert!(c.connects(0, 1));
        assert!(c.connects(2, 3));
        assert!(c.connects(0, 2));
        assert!(c.connects(1, 5));
        assert!(c.connects(3, 5));
    }

    #[test]
    fn sealed_cavity_and_tunnel() {
        let c =
            conn(|x, y, z| !((5..9).contains(&x) && (5..9).contains(&y) && (5..9).contains(&z)));
        assert!(c.is_closed());
        let tunnel = conn(|_, y, z| !(y == 4 && z == 7));
        assert!(tunnel.connects(4, 5));
        assert!(!tunnel.connects(0, 1));
        assert!(!tunnel.connects(4, 0));
    }

    #[test]
    fn bend_connects_two_faces_only() {
        let c = conn(|x, y, z| !((y == 4 && z == 7 && x <= 7) || (x == 7 && y == 4 && z >= 7)));
        assert!(c.connects(5, 3));
        assert!(c.connects(3, 5));
        assert!(!c.connects(5, 4));
        assert!(!c.connects(5, 0));
    }

    fn pos(x: i32, y: i32, z: i32) -> SectionPos {
        SectionPos { x, y, z }
    }

    fn eye_in(p: SectionPos) -> Vec3 {
        Vec3::new(
            p.x as f32 * 16.0 + 8.0,
            p.y as f32 * 16.0 + 8.0,
            p.z as f32 * 16.0 + 8.0,
        )
    }

    fn corridor() -> Occlusion {
        let mut o = Occlusion::default();
        for x in -6..=6 {
            for z in -2..=2 {
                o.record(pos(x, 0, z), Connectivity::OPEN);
            }
        }
        o
    }

    #[test]
    fn solid_wall_hides_what_is_behind_it() {
        let mut o = corridor();
        for z in -2..=2 {
            o.record(pos(2, 0, z), Connectivity::CLOSED);
        }
        let seen = o.flood(eye_in(pos(0, 0, 0)), |_| true).unwrap();
        assert!(seen.contains_key(&pos(1, 0, 0)));
        assert!(seen.contains_key(&pos(2, 0, 0)));
        assert!(!seen.contains_key(&pos(3, 0, 0)));
        assert!(!seen.contains_key(&pos(5, 0, 1)));
        assert!(seen.contains_key(&pos(-5, 0, 0)));
    }

    #[test]
    fn flood_goes_around_a_wall_with_a_gap_but_never_backwards() {
        let mut o = corridor();
        for z in -2..=1 {
            o.record(pos(2, 0, z), Connectivity::CLOSED);
        }
        let seen = o.flood(eye_in(pos(0, 0, 0)), |_| true).unwrap();
        assert!(seen.contains_key(&pos(3, 0, 2)));
        assert!(!seen.contains_key(&pos(3, 0, 0)));
        assert!(!seen.contains_key(&pos(3, 0, 1)));
        assert!(!seen.contains_key(&pos(3, 0, -2)));
    }

    #[test]
    fn tunnel_sections_only_pass_connected_faces() {
        let mut o = corridor();
        let mut straight = Connectivity::CLOSED;
        straight.link(1 << 5 | 1 << 4);
        for z in -2..=2 {
            o.record(pos(2, 0, z), straight);
        }
        let seen = o.flood(eye_in(pos(0, 0, 0)), |_| true).unwrap();
        assert!(seen.contains_key(&pos(2, 0, 0)));
        assert!(seen.contains_key(&pos(3, 0, 0)));

        let mut vertical = Connectivity::CLOSED;
        vertical.link(1 << 0 | 1 << 1);
        o.record(pos(2, 0, 0), vertical);
        let seen = o.flood(eye_in(pos(0, 0, 0)), |_| true).unwrap();
        assert!(seen.contains_key(&pos(2, 0, 0)));
        assert!(!seen.contains_key(&pos(3, 0, 0)));
        assert!(seen.contains_key(&pos(3, 0, 1)));
    }

    #[test]
    fn frustum_limits_the_flood() {
        let mut o = corridor();
        let seen = o.flood(eye_in(pos(0, 0, 0)), |p| p.x <= 1).unwrap();
        assert!(seen.contains_key(&pos(1, 0, 0)));
        assert!(!seen.contains_key(&pos(2, 0, 0)));
    }

    #[test]
    fn camera_inside_solid_or_outside_the_world_falls_back() {
        let mut o = corridor();
        o.record(pos(0, 0, 0), Connectivity::CLOSED);
        assert!(o.flood(eye_in(pos(0, 0, 0)), |_| true).is_none());
        assert!(o.flood(eye_in(pos(1, 0, 0)), |_| true).is_some());
        assert!(o.flood(Vec3::new(5000.0, 40.0, 0.0), |_| true).is_none());
        assert!(o.flood(Vec3::new(0.0, 3000.0, 0.0), |_| true).is_none());
        assert!(o.flood(Vec3::new(-7.0, 8.0, -20.0), |_| true).is_some());
        let mut empty = Occlusion::default();
        assert!(empty.flood(Vec3::ZERO, |_| true).is_none());
    }

    #[test]
    fn camera_far_from_any_player_uses_only_its_own_position() {
        let mut o = corridor();
        for z in -2..=2 {
            o.record(pos(2, 0, z), Connectivity::CLOSED);
        }
        let seen = o.flood(eye_in(pos(5, 0, 0)), |_| true).unwrap();
        assert!(seen.contains_key(&pos(3, 0, 0)));
        assert!(!seen.contains_key(&pos(1, 0, 0)));
    }
}
