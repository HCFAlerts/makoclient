use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hasher};
use std::time::{Duration, Instant};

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
        for (a, slot) in self.0.iter_mut().enumerate() {
            if faces >> a & 1 != 0 {
                *slot |= faces & !(1 << a);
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
const QUEUED: u8 = 1 << 7;
const REACH_RADIUS: i32 = 40;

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
    version: u64,
    cache: Reach,
    queue: Vec<u32>,
    dense: Vec<Connectivity>,
    done: Vec<u8>,
    refresh: Duration,
    flooded_at: Option<Instant>,
    recomputes: u32,
    far: i32,
}

#[derive(Default)]
pub struct Reach {
    origin: [i32; 3],
    dims: [usize; 3],
    entries: Vec<u8>,
    start: Option<SectionPos>,
    version: u64,
}

impl Reach {
    fn index(&self, p: SectionPos) -> Option<usize> {
        let rel = [
            p.x - self.origin[0],
            p.y - self.origin[1],
            p.z - self.origin[2],
        ];
        if rel
            .iter()
            .zip(self.dims)
            .any(|(&r, d)| r < 0 || r as usize >= d)
        {
            return None;
        }
        Some((rel[1] as usize * self.dims[2] + rel[2] as usize) * self.dims[0] + rel[0] as usize)
    }

    pub fn cells(&self) -> usize {
        self.entries.len()
    }

    pub fn contains(&self, p: SectionPos) -> bool {
        self.index(p).is_some_and(|i| self.entries[i] != 0)
    }
}

impl Occlusion {
    pub fn record(&mut self, pos: SectionPos, conn: Connectivity) {
        let before = self.bounds;
        let (lo, hi) = self
            .bounds
            .get_or_insert(([pos.x, 0, pos.z], [pos.x, 15, pos.z]));
        for (i, v) in [pos.x, pos.y, pos.z].into_iter().enumerate() {
            lo[i] = lo[i].min(v);
            hi[i] = hi[i].max(v);
        }
        let grown = before != self.bounds;
        let changed = if conn.is_open() {
            self.graph.remove(&pos).is_some()
        } else {
            self.graph.insert(pos, conn) != Some(conn)
        };
        if grown || changed {
            self.version += 1;
        }
    }

    pub fn forget(&mut self, pos: SectionPos) {
        if self.graph.remove(&pos).is_some() {
            self.version += 1;
        }
    }

    pub fn clear(&mut self) {
        self.graph.clear();
        self.bounds = None;
        self.version += 1;
    }

    fn inside_bounds(&self, p: SectionPos) -> bool {
        self.bounds.is_some_and(|(lo, hi)| {
            let near =
                |v: i32, l: i32, h: i32| v >= l.saturating_sub(1) && v <= h.saturating_add(1);
            near(p.x, lo[0], hi[0]) && near(p.y, lo[1], hi[1]) && near(p.z, lo[2], hi[2])
        })
    }

    pub fn set_view_chunks(&mut self, chunks: Option<u32>) {
        let far = chunks.map_or(0, |c| {
            i32::try_from(c).unwrap_or(i32::MAX).saturating_add(1)
        });
        if far != self.far {
            self.far = far;
            self.version += 1;
        }
    }

    pub fn set_refresh(&mut self, refresh: Duration) {
        self.refresh = refresh;
    }

    pub fn is_stale(&self) -> bool {
        self.cache.version != self.version
    }

    pub fn known_hidden(&self, p: SectionPos) -> bool {
        self.cache.start.is_some()
            && self
                .cache
                .index(p)
                .is_some_and(|i| self.cache.entries[i] == 0)
    }

    pub fn recomputes(&self) -> u32 {
        self.recomputes
    }

    pub fn flood(&mut self, eye: Vec3) -> Option<&Reach> {
        let start = section_of(eye);
        if !self.inside_bounds(start) || self.graph.get(&start).is_some_and(|c| c.is_closed()) {
            return None;
        }
        let recent = self
            .flooded_at
            .is_some_and(|at| at.elapsed() < self.refresh);
        if self.cache.start == Some(start) && (self.cache.version == self.version || recent) {
            return Some(&self.cache);
        }
        self.recomputes += 1;
        self.flooded_at = Some(Instant::now());
        let (lo, hi) = self.bounds?;
        let around = [start.x, start.y, start.z];
        let radius = REACH_RADIUS.max(self.far);
        let mut origin = [0i32; 3];
        let mut dims = [0usize; 3];
        for a in 0..3 {
            let low = lo[a]
                .saturating_sub(1)
                .max(around[a].saturating_sub(radius));
            let high = hi[a]
                .saturating_add(1)
                .min(around[a].saturating_add(radius));
            origin[a] = low;
            dims[a] = (i64::from(high) - i64::from(low) + 1).max(0) as usize;
        }
        let reach = &mut self.cache;
        reach.origin = origin;
        reach.dims = dims;
        let cells = reach.dims[0] * reach.dims[1] * reach.dims[2];
        reach.entries.clear();
        reach.entries.resize(cells, 0);
        reach.start = Some(start);
        reach.version = self.version;
        self.dense.clear();
        self.dense.resize(cells, Connectivity::OPEN);
        for (p, conn) in &self.graph {
            if let Some(i) = reach.index(*p) {
                self.dense[i] = *conn;
            }
        }
        self.done.clear();
        self.done.resize(cells, 0);
        self.queue.clear();
        let start_index = reach.index(start)?;
        reach.entries[start_index] = 1 << START_ENTRY;
        self.done[start_index] = QUEUED;
        self.queue.push(start_index as u32);
        let [dx, dy, dz] = reach.dims;
        let origin = reach.origin;
        while let Some(index) = self.queue.pop() {
            let index = index as usize;
            let pending = reach.entries[index] & !self.done[index];
            self.done[index] = (self.done[index] | pending) & !QUEUED;
            let x = index % dx;
            let z = index / dx % dz;
            let y = index / (dx * dz);
            debug_assert!(y < dy);
            let rel = [
                x as i32 + origin[0] - start.x,
                y as i32 + origin[1] - start.y,
                z as i32 + origin[2] - start.z,
            ];
            let exits = if pending & (1 << START_ENTRY) != 0 {
                0x3F
            } else {
                let conn = self.dense[index];
                (0..6)
                    .filter(|entry| pending >> entry & 1 != 0)
                    .fold(0u8, |out, entry| out | conn.0[entry])
            };
            for (face, step) in STEP.iter().enumerate() {
                if exits >> face & 1 == 0 {
                    continue;
                }
                if (0..3).any(|a| rel[a] * step[a] < 0) {
                    continue;
                }
                let q = [x as i32 + step[0], y as i32 + step[1], z as i32 + step[2]];
                if q[0] < 0
                    || q[1] < 0
                    || q[2] < 0
                    || q[0] as usize >= dx
                    || q[1] as usize >= dy
                    || q[2] as usize >= dz
                {
                    continue;
                }
                let qi = (q[1] as usize * dz + q[2] as usize) * dx + q[0] as usize;
                let bit = 1u8 << (face ^ 1);
                if reach.entries[qi] & bit == 0 {
                    reach.entries[qi] |= bit;
                    if self.done[qi] & QUEUED == 0 {
                        self.done[qi] |= QUEUED;
                        self.queue.push(qi as u32);
                    }
                }
            }
        }
        Some(&self.cache)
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
        let seen = o.flood(eye_in(pos(0, 0, 0))).unwrap();
        assert!(seen.contains(pos(1, 0, 0)));
        assert!(seen.contains(pos(2, 0, 0)));
        assert!(!seen.contains(pos(3, 0, 0)));
        assert!(!seen.contains(pos(5, 0, 1)));
        assert!(seen.contains(pos(-5, 0, 0)));
    }

    #[test]
    fn flood_goes_around_a_wall_with_a_gap_but_never_backwards() {
        let mut o = corridor();
        for z in -2..=1 {
            o.record(pos(2, 0, z), Connectivity::CLOSED);
        }
        let seen = o.flood(eye_in(pos(0, 0, 0))).unwrap();
        assert!(seen.contains(pos(3, 0, 2)));
        assert!(!seen.contains(pos(3, 0, 0)));
        assert!(!seen.contains(pos(3, 0, 1)));
        assert!(!seen.contains(pos(3, 0, -2)));
    }

    #[test]
    fn tunnel_sections_only_pass_connected_faces() {
        let mut o = corridor();
        let mut straight = Connectivity::CLOSED;
        straight.link(1 << 5 | 1 << 4);
        for z in -2..=2 {
            o.record(pos(2, 0, z), straight);
        }
        let seen = o.flood(eye_in(pos(0, 0, 0))).unwrap();
        assert!(seen.contains(pos(2, 0, 0)));
        assert!(seen.contains(pos(3, 0, 0)));

        let mut vertical = Connectivity::CLOSED;
        vertical.link(1 << 0 | 1 << 1);
        o.record(pos(2, 0, 0), vertical);
        let seen = o.flood(eye_in(pos(0, 0, 0))).unwrap();
        assert!(seen.contains(pos(2, 0, 0)));
        assert!(!seen.contains(pos(3, 0, 0)));
        assert!(seen.contains(pos(3, 0, 1)));
    }

    fn reached_set(o: &mut Occlusion, from: SectionPos) -> Vec<SectionPos> {
        let reach = o.flood(eye_in(from)).unwrap();
        let mut out = Vec::new();
        for x in -8..=8 {
            for y in -1..=1 {
                for z in -4..=4 {
                    if reach.contains(pos(x, y, z)) {
                        out.push(pos(x, y, z));
                    }
                }
            }
        }
        out
    }

    #[test]
    fn same_camera_section_and_graph_reuse_the_result() {
        let mut o = corridor();
        let first = reached_set(&mut o, pos(0, 0, 0));
        assert_eq!(o.recomputes(), 1);
        let again = reached_set(&mut o, pos(0, 0, 0));
        assert_eq!(first, again);
        assert_eq!(o.recomputes(), 1);
        o.record(pos(3, 0, 0), Connectivity::OPEN);
        o.record(pos(4, 0, 0), Connectivity::OPEN);
        reached_set(&mut o, pos(0, 0, 0));
        assert_eq!(o.recomputes(), 1);
    }

    #[test]
    fn cache_is_invalidated_by_camera_section_graph_and_bounds_changes() {
        let mut o = corridor();
        reached_set(&mut o, pos(0, 0, 0));
        reached_set(&mut o, pos(1, 0, 0));
        assert_eq!(o.recomputes(), 2);

        o.record(pos(3, 0, 0), Connectivity::CLOSED);
        let blocked = reached_set(&mut o, pos(1, 0, 0));
        assert_eq!(o.recomputes(), 3);
        assert!(!blocked.contains(&pos(4, 0, 0)));

        o.forget(pos(3, 0, 0));
        let open = reached_set(&mut o, pos(1, 0, 0));
        assert_eq!(o.recomputes(), 4);
        assert!(open.contains(&pos(4, 0, 0)));

        o.record(pos(7, 0, 0), Connectivity::OPEN);
        reached_set(&mut o, pos(1, 0, 0));
        assert_eq!(o.recomputes(), 5);

        o.clear();
        o.record(pos(0, 0, 0), Connectivity::OPEN);
        let fresh = reached_set(&mut o, pos(0, 0, 0));
        assert_eq!(o.recomputes(), 6);
        assert!(fresh.contains(&pos(0, 0, 0)));
        assert!(!fresh.contains(&pos(5, 0, 0)));
    }

    fn walled() -> Occlusion {
        let mut o = corridor();
        for z in -2..=1 {
            o.record(pos(2, 0, z), Connectivity::CLOSED);
        }
        o
    }

    #[test]
    fn cached_result_equals_a_fresh_flood() {
        let mut cached = walled();
        for from in [
            pos(0, 0, 0),
            pos(-3, 0, 1),
            pos(0, 0, 0),
            pos(5, 0, -2),
            pos(0, 0, 0),
        ] {
            assert_eq!(
                reached_set(&mut cached, from),
                reached_set(&mut walled(), from)
            );
        }
    }

    const MAX_CELLS: usize = (2 * REACH_RADIUS as usize + 1).pow(3);

    #[test]
    fn far_apart_sections_give_a_small_box_and_the_neighbours_are_reached() {
        let mut o = Occlusion::default();
        o.record(pos(0, 0, 0), Connectivity::OPEN);
        o.record(pos(100_000, 0, 0), Connectivity::OPEN);
        let reach = o.flood(eye_in(pos(0, 0, 0))).unwrap();
        assert!(reach.cells() <= MAX_CELLS);
        assert!(reach.contains(pos(1, 0, 0)));
        assert!(reach.contains(pos(-1, 0, 1)));
        assert!(!reach.contains(pos(REACH_RADIUS + 1, 0, 0)));
    }

    #[test]
    fn a_far_camera_is_not_affected_by_an_old_area() {
        let mut old = corridor();
        for z in -2..=2 {
            old.record(pos(2, 0, z), Connectivity::CLOSED);
        }
        let shift = 50_000;
        for x in shift - 3..=shift + 3 {
            for z in -2..=2 {
                old.record(pos(x, 0, z), Connectivity::OPEN);
            }
        }
        old.record(pos(shift + 2, 0, 0), Connectivity::CLOSED);
        let mut fresh = Occlusion::default();
        for x in shift - 3..=shift + 3 {
            for z in -2..=2 {
                fresh.record(pos(x, 0, z), Connectivity::OPEN);
            }
        }
        fresh.record(pos(shift + 2, 0, 0), Connectivity::CLOSED);
        let from = pos(shift, 0, 0);
        let a = old.flood(eye_in(from)).unwrap();
        assert!(a.cells() <= MAX_CELLS);
        let mut seen_old = Vec::new();
        for x in shift - 3..=shift + 3 {
            for z in -2..=2 {
                seen_old.push(a.contains(pos(x, 0, z)));
            }
        }
        let b = fresh.flood(eye_in(from)).unwrap();
        let mut seen_fresh = Vec::new();
        for x in shift - 3..=shift + 3 {
            for z in -2..=2 {
                seen_fresh.push(b.contains(pos(x, 0, z)));
            }
        }
        assert_eq!(seen_old, seen_fresh);
        assert!(
            !old.flood(eye_in(from))
                .unwrap()
                .contains(pos(shift + 3, 0, 0))
        );
    }

    #[test]
    fn extreme_coordinates_neither_overflow_nor_allocate_much() {
        let mut o = Occlusion::default();
        o.record(pos(i32::MAX, 0, i32::MAX), Connectivity::OPEN);
        o.record(pos(i32::MIN, 0, i32::MIN), Connectivity::OPEN);
        o.record(pos(i32::MAX - 1, 0, i32::MAX), Connectivity::OPEN);
        let reach = o
            .flood(Vec3::new(
                i32::MAX as f32 * 16.0,
                8.0,
                i32::MAX as f32 * 16.0,
            ))
            .unwrap();
        assert!(reach.cells() <= MAX_CELLS);
        let reach = o
            .flood(Vec3::new(
                i32::MIN as f32 * 16.0,
                8.0,
                i32::MIN as f32 * 16.0,
            ))
            .unwrap();
        assert!(reach.cells() <= MAX_CELLS);
    }

    #[test]
    fn camera_inside_solid_or_outside_the_world_falls_back() {
        let mut o = corridor();
        o.record(pos(0, 0, 0), Connectivity::CLOSED);
        assert!(o.flood(eye_in(pos(0, 0, 0))).is_none());
        assert!(o.flood(eye_in(pos(1, 0, 0))).is_some());
        assert!(o.flood(Vec3::new(5000.0, 40.0, 0.0)).is_none());
        assert!(o.flood(Vec3::new(0.0, 3000.0, 0.0)).is_none());
        assert!(o.flood(Vec3::new(-7.0, 8.0, -20.0)).is_some());
        let mut empty = Occlusion::default();
        assert!(empty.flood(Vec3::ZERO).is_none());
    }

    #[test]
    #[ignore = "measurement, run with --release --ignored --nocapture"]
    fn flood_cost_at_render_distance_64() {
        let mut o = Occlusion::default();
        o.set_view_chunks(Some(64));
        let mut tunnel = Connectivity::CLOSED;
        tunnel.link(1 << 4 | 1 << 5 | 1 << 0);
        for x in -64..=64 {
            for z in -64..=64 {
                for y in 0..16 {
                    let conn = match y {
                        0..4 => Connectivity::CLOSED,
                        4..6 => tunnel,
                        _ => Connectivity::OPEN,
                    };
                    o.record(pos(x, y, z), conn);
                }
            }
        }
        let started = std::time::Instant::now();
        let rounds = 20;
        for i in 0..rounds {
            o.forget(pos(100, 0, 0));
            o.record(pos(100, 0, 0), Connectivity::CLOSED);
            assert!(o.flood(eye_in(pos(i % 2, 6, 0))).is_some());
        }
        println!(
            "flood over {} cells: {:.2} ms",
            o.cache.cells(),
            started.elapsed().as_secs_f64() * 1e3 / f64::from(rounds)
        );
    }

    #[test]
    fn a_refresh_interval_delays_graph_changes_but_not_camera_moves() {
        let mut o = corridor();
        o.set_refresh(Duration::from_secs(3600));
        reached_set(&mut o, pos(0, 0, 0));
        for z in -2..=2 {
            o.record(pos(2, 0, z), Connectivity::CLOSED);
        }
        let stale = reached_set(&mut o, pos(0, 0, 0));
        assert_eq!(o.recomputes(), 1);
        assert!(o.is_stale());
        assert!(stale.contains(&pos(3, 0, 0)));
        let moved = reached_set(&mut o, pos(1, 0, 0));
        assert_eq!(o.recomputes(), 2);
        assert!(!o.is_stale());
        assert!(!moved.contains(&pos(3, 0, 0)));
    }

    #[test]
    fn camera_far_from_any_player_uses_only_its_own_position() {
        let mut o = corridor();
        for z in -2..=2 {
            o.record(pos(2, 0, z), Connectivity::CLOSED);
        }
        let seen = o.flood(eye_in(pos(5, 0, 0))).unwrap();
        assert!(seen.contains(pos(3, 0, 0)));
        assert!(!seen.contains(pos(1, 0, 0)));
    }
}
