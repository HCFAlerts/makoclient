use mako_world::blocks::{RenderKind, RenderTables, StateRender, render_tables};
use mako_world::{BlockState, SECTION_SIZE, Section, SectionPos, World};
use rayon::prelude::*;

use crate::occlusion::Connectivity;
use crate::vertex::{FACE_CROSS, PackedVertex, VertexFields};

const PAD: usize = SECTION_SIZE + 2;
const PAD_LAYER: usize = PAD * PAD;
const PAD_VOLUME: usize = PAD * PAD * PAD;
const FULL: u32 = 16;
const LIQUID_TOP: u32 = 14;

const FACE_OFFSETS: [isize; 6] = [
    PAD_LAYER as isize,
    -(PAD_LAYER as isize),
    -(PAD as isize),
    PAD as isize,
    1,
    -1,
];

const FACE_CORNERS: [[[u32; 3]; 4]; 6] = [
    [[0, 1, 1], [1, 1, 1], [1, 1, 0], [0, 1, 0]],
    [[0, 0, 0], [1, 0, 0], [1, 0, 1], [0, 0, 1]],
    [[1, 1, 0], [1, 0, 0], [0, 0, 0], [0, 1, 0]],
    [[0, 1, 1], [0, 0, 1], [1, 0, 1], [1, 1, 1]],
    [[1, 1, 1], [1, 0, 1], [1, 0, 0], [1, 1, 0]],
    [[0, 1, 0], [0, 0, 0], [0, 0, 1], [0, 1, 1]],
];

const CROSS_QUADS: [[[u32; 3]; 4]; 2] = [
    [[1, 1, 1], [1, 0, 1], [15, 0, 15], [15, 1, 15]],
    [[15, 1, 1], [15, 0, 1], [1, 0, 15], [1, 1, 15]],
];

fn neighbour_flags() -> &'static [u32] {
    static FLAGS: std::sync::OnceLock<Vec<u32>> = std::sync::OnceLock::new();
    FLAGS.get_or_init(|| {
        let tables = render_tables();
        (0..=u16::MAX)
            .map(|id| {
                let info = tables.state(BlockState(id));
                u32::from(info.occludes) | u32::from(info.group) << 1
            })
            .collect()
    })
}

pub const FACE_SLOTS: usize = 7;
pub const PASS_OPAQUE: usize = 0;
pub const PASS_CUTOUT: usize = 1;
pub const PASS_TRANSLUCENT: usize = 2;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SectionMesh {
    pub vertices: Vec<PackedVertex>,
    pub counts: [u32; 3],
    pub face_counts: [[u32; FACE_SLOTS]; 3],
    pub connectivity: Connectivity,
}

impl Default for SectionMesh {
    fn default() -> Self {
        Self {
            vertices: Vec::new(),
            counts: [0; 3],
            face_counts: [[0; FACE_SLOTS]; 3],
            connectivity: Connectivity::OPEN,
        }
    }
}

impl SectionMesh {
    pub fn is_empty(&self) -> bool {
        self.vertices.is_empty()
    }

    pub fn pass(&self, pass: usize) -> &[PackedVertex] {
        let start: u32 = self.counts[..pass].iter().sum();
        &self.vertices[start as usize..(start + self.counts[pass]) as usize]
    }

    pub fn opaque(&self) -> &[PackedVertex] {
        self.pass(PASS_OPAQUE)
    }

    pub fn cutout(&self) -> &[PackedVertex] {
        self.pass(PASS_CUTOUT)
    }

    pub fn translucent(&self) -> &[PackedVertex] {
        self.pass(PASS_TRANSLUCENT)
    }

    pub fn quad_count(&self) -> usize {
        self.vertices.len() / 4
    }
}

const fn pad_index(x: usize, y: usize, z: usize) -> usize {
    (y + 1) * PAD_LAYER + (z + 1) * PAD + (x + 1)
}

#[derive(Clone)]
pub struct SectionSnapshot {
    pub pos: SectionPos,
    padded: Box<[BlockState; PAD_VOLUME]>,
}

pub fn snapshot_section(world: &World, pos: SectionPos) -> Option<SectionSnapshot> {
    let section = world.section(pos).filter(|s| !s.is_empty())?;
    let mut padded = Box::new([BlockState::AIR; PAD_VOLUME]);
    load_padded(&mut padded, world, pos, section);
    Some(SectionSnapshot { pos, padded })
}

fn load_padded(
    padded: &mut [BlockState; PAD_VOLUME],
    world: &World,
    pos: SectionPos,
    section: &Section,
) {
    let at = |dx, dy, dz| {
        world.section(SectionPos {
            x: pos.x + dx,
            y: pos.y + dy,
            z: pos.z + dz,
        })
    };
    let blocks = section.blocks();
    for y in 0..SECTION_SIZE {
        for z in 0..SECTION_SIZE {
            let src = Section::index(0, y, z);
            let dst = pad_index(0, y, z);
            padded[dst..dst + SECTION_SIZE].copy_from_slice(&blocks[src..src + SECTION_SIZE]);
        }
    }

    let west = at(-1, 0, 0);
    let east = at(1, 0, 0);
    for y in 0..SECTION_SIZE {
        for z in 0..SECTION_SIZE {
            padded[pad_index(0, y, z) - 1] =
                west.map_or(BlockState::AIR, |s| s.get(SECTION_SIZE - 1, y, z));
            padded[pad_index(SECTION_SIZE - 1, y, z) + 1] =
                east.map_or(BlockState::AIR, |s| s.get(0, y, z));
        }
    }

    let north = at(0, 0, -1);
    let south = at(0, 0, 1);
    for y in 0..SECTION_SIZE {
        let n = pad_index(0, y, 0) - PAD;
        let s = pad_index(0, y, SECTION_SIZE - 1) + PAD;
        match north {
            Some(sec) => {
                let src = Section::index(0, y, SECTION_SIZE - 1);
                padded[n..n + SECTION_SIZE].copy_from_slice(&sec.blocks()[src..src + SECTION_SIZE]);
            }
            None => padded[n..n + SECTION_SIZE].fill(BlockState::AIR),
        }
        match south {
            Some(sec) => {
                let src = Section::index(0, y, 0);
                padded[s..s + SECTION_SIZE].copy_from_slice(&sec.blocks()[src..src + SECTION_SIZE]);
            }
            None => padded[s..s + SECTION_SIZE].fill(BlockState::AIR),
        }
    }

    let below = at(0, -1, 0);
    let above = at(0, 1, 0);
    for z in 0..SECTION_SIZE {
        let b = pad_index(0, 0, z) - PAD_LAYER;
        let a = pad_index(0, SECTION_SIZE - 1, z) + PAD_LAYER;
        match below {
            Some(sec) => {
                let src = Section::index(0, SECTION_SIZE - 1, z);
                padded[b..b + SECTION_SIZE].copy_from_slice(&sec.blocks()[src..src + SECTION_SIZE]);
            }
            None => padded[b..b + SECTION_SIZE].fill(BlockState::AIR),
        }
        match above {
            Some(sec) => {
                let src = Section::index(0, 0, z);
                padded[a..a + SECTION_SIZE].copy_from_slice(&sec.blocks()[src..src + SECTION_SIZE]);
            }
            None => padded[a..a + SECTION_SIZE].fill(BlockState::AIR),
        }
    }
}

pub struct Mesher {
    padded: Box<[BlockState; PAD_VOLUME]>,
    lists: [[Vec<PackedVertex>; FACE_SLOTS]; 3],
    tables: &'static RenderTables,
    flags: &'static [u32],
    flood_stack: Vec<u16>,
}

impl Default for Mesher {
    fn default() -> Self {
        Self::new()
    }
}

impl Mesher {
    pub fn new() -> Self {
        Self {
            padded: Box::new([BlockState::AIR; PAD_VOLUME]),
            lists: Default::default(),
            tables: render_tables(),
            flags: neighbour_flags(),
            flood_stack: Vec::new(),
        }
    }

    pub fn mesh_section(&mut self, world: &World, pos: SectionPos) -> SectionMesh {
        match snapshot_section(world, pos) {
            Some(snap) => self.mesh_snapshot(&snap),
            None => SectionMesh::default(),
        }
    }

    pub fn mesh_snapshot(&mut self, snap: &SectionSnapshot) -> SectionMesh {
        self.padded.copy_from_slice(&*snap.padded);
        for list in self.lists.iter_mut().flatten() {
            list.clear();
        }
        let connectivity = self.connectivity();
        self.build();
        self.finish(connectivity)
    }

    fn connectivity(&mut self) -> Connectivity {
        let flags = self.flags;
        let mut rows = [0u16; 256];
        let mut open_cells = 0;
        for y in 0..SECTION_SIZE {
            for z in 0..SECTION_SIZE {
                let base = pad_index(0, y, z);
                let mut row = 0u16;
                for (x, state) in self.padded[base..base + SECTION_SIZE].iter().enumerate() {
                    if state.0 < 16 || flags[usize::from(state.0)] & 1 == 0 {
                        row |= 1 << x;
                    }
                }
                rows[y * SECTION_SIZE + z] = row;
                open_cells += row.count_ones();
            }
        }
        match open_cells {
            0 => Connectivity::CLOSED,
            4096 => Connectivity::OPEN,
            _ => Connectivity::from_open_rows(&rows, &mut self.flood_stack),
        }
    }

    fn build(&mut self) {
        let tables = self.tables;
        let flags = self.flags;
        let padded = &*self.padded;
        let lists = &mut self.lists;
        for y in 0..SECTION_SIZE {
            for z in 0..SECTION_SIZE {
                let row = pad_index(0, y, z);
                for x in 0..SECTION_SIZE {
                    let i = row + x;
                    let state = padded[i];
                    if state.0 < 16 {
                        continue;
                    }
                    let info = tables.state(state);
                    let pass = match info.kind {
                        RenderKind::Solid => PASS_OPAQUE,
                        RenderKind::Cutout | RenderKind::Cross => PASS_CUTOUT,
                        RenderKind::Translucent => PASS_TRANSLUCENT,
                        RenderKind::Air | RenderKind::Unsupported => continue,
                    };
                    let origin = [x as u32, y as u32, z as u32];
                    let lists = &mut lists[pass];
                    if info.kind == RenderKind::Cross {
                        emit_cross(
                            tables,
                            padded,
                            i,
                            info,
                            origin,
                            &mut lists[FACE_CROSS as usize],
                        );
                        continue;
                    }
                    let top =
                        if info.liquid && tables.state(padded[i + PAD_LAYER]).group != info.group {
                            LIQUID_TOP
                        } else {
                            FULL
                        };
                    for (face, offset) in FACE_OFFSETS.iter().enumerate() {
                        let n = padded[i.wrapping_add_signed(*offset)];
                        if n.0 >= 16 {
                            let nf = flags[usize::from(n.0)];
                            if nf & 1 != 0 || (info.group != 0 && u32::from(info.group) == nf >> 1)
                            {
                                continue;
                            }
                        }
                        emit_face(&mut lists[face], info, face, origin, top);
                    }
                }
            }
        }
    }

    fn finish(&self, connectivity: Connectivity) -> SectionMesh {
        let mut counts = [0u32; 3];
        let mut face_counts = [[0u32; FACE_SLOTS]; 3];
        let mut total = 0;
        for (pass, lists) in self.lists.iter().enumerate() {
            for (face, list) in lists.iter().enumerate() {
                face_counts[pass][face] = list.len() as u32;
                counts[pass] += list.len() as u32;
                total += list.len();
            }
        }
        if total == 0 {
            return SectionMesh {
                connectivity,
                ..SectionMesh::default()
            };
        }
        let mut vertices = Vec::with_capacity(total);
        for list in self.lists.iter().flatten() {
            vertices.extend_from_slice(list);
        }
        SectionMesh {
            vertices,
            counts,
            face_counts,
            connectivity,
        }
    }
}

fn emit_face(
    list: &mut Vec<PackedVertex>,
    info: &StateRender,
    face: usize,
    origin: [u32; 3],
    top: u32,
) {
    let tile = u32::from(info.tex[face]);
    let overlay = u32::from(info.overlay[face]);
    let tint = u32::from(info.tint[face]);
    for (corner, c) in FACE_CORNERS[face].iter().enumerate() {
        list.push(PackedVertex::pack(VertexFields {
            x: (origin[0] + c[0]) * FULL,
            y: origin[1] * FULL + c[1] * top,
            z: (origin[2] + c[2]) * FULL,
            corner: corner as u32,
            face: face as u32,
            tile,
            overlay,
            tint,
        }));
    }
}

fn emit_cross(
    tables: &RenderTables,
    padded: &[BlockState; PAD_VOLUME],
    i: usize,
    info: &StateRender,
    origin: [u32; 3],
    list: &mut Vec<PackedVertex>,
) {
    let (tile, tint) = if info.top_half {
        tables.double_plant_top(padded[i - PAD_LAYER].meta() & 7)
    } else {
        (info.tex[0], info.tint[0])
    };
    for quad in &CROSS_QUADS {
        for (corner, c) in quad.iter().enumerate() {
            list.push(PackedVertex::pack(VertexFields {
                x: origin[0] * FULL + c[0],
                y: origin[1] * FULL + c[1] * FULL,
                z: origin[2] * FULL + c[2],
                corner: corner as u32,
                face: FACE_CROSS,
                tile: u32::from(tile),
                overlay: 0,
                tint: u32::from(tint),
            }));
        }
    }
}

pub fn mesh_sections(world: &World, positions: &[SectionPos]) -> Vec<(SectionPos, SectionMesh)> {
    positions
        .par_iter()
        .map_init(Mesher::new, |mesher, &pos| {
            (pos, mesher.mesh_section(world, pos))
        })
        .collect()
}

pub fn sections_affected_by(x: i32, y: i32, z: i32, out: &mut Vec<SectionPos>) {
    let (sx, sy, sz) = (x >> 4, y >> 4, z >> 4);
    let (lx, ly, lz) = (x & 15, y & 15, z & 15);
    let axis = |l: i32| match l {
        0 => [-1, 0],
        15 => [0, 1],
        _ => [0, 0],
    };
    let (ax, ay, az) = (axis(lx), axis(ly), axis(lz));
    let start = out.len();
    for dx in ax {
        for dy in ay {
            for dz in az {
                let pos = SectionPos {
                    x: sx + dx,
                    y: sy + dy,
                    z: sz + dz,
                };
                if !out[start..].contains(&pos) {
                    out.push(pos);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use mako_world::{Column, ColumnPos};

    use super::*;
    use crate::vertex::{VertexFields, corner_uv};

    const STONE: BlockState = BlockState::new(1, 0);
    const GLASS: BlockState = BlockState::new(20, 0);
    const LEAVES: BlockState = BlockState::new(18, 0);
    const WATER: BlockState = BlockState::new(9, 0);
    const GRASS: BlockState = BlockState::new(2, 0);
    const POPPY: BlockState = BlockState::new(38, 0);

    fn world() -> World {
        let mut w = World::new();
        for x in -1..=1 {
            for z in -1..=1 {
                w.insert_column(ColumnPos { x, z }, Column::empty());
            }
        }
        w
    }

    fn mesh(w: &World, x: i32, y: i32, z: i32) -> SectionMesh {
        Mesher::new().mesh_section(w, SectionPos { x, y, z })
    }

    fn fields(m: &SectionMesh) -> Vec<VertexFields> {
        m.vertices.iter().map(|v| v.unpack()).collect()
    }

    #[test]
    fn empty_and_missing_sections_give_empty_mesh() {
        let w = world();
        assert!(mesh(&w, 0, 0, 0).is_empty());
        assert!(mesh(&w, 5, 5, 5).is_empty());
    }

    #[test]
    fn lone_block_has_six_faces() {
        let mut w = world();
        w.set_block(3, 3, 3, STONE);
        let m = mesh(&w, 0, 0, 0);
        assert_eq!(m.quad_count(), 6);
        assert_eq!(m.counts, [24, 0, 0]);
    }

    #[test]
    fn two_solid_blocks_share_no_inner_faces() {
        let mut w = world();
        w.set_block(3, 3, 3, STONE);
        w.set_block(4, 3, 3, STONE);
        let m = mesh(&w, 0, 0, 0);
        assert_eq!(m.quad_count(), 10);
        for f in fields(&m) {
            if f.face == 4 {
                assert_eq!(f.x, 5 * 16);
            }
            if f.face == 5 {
                assert_eq!(f.x, 3 * 16);
            }
        }
    }

    #[test]
    fn glass_glass_is_culled_but_leaves_are_not() {
        let mut w = world();
        w.set_block(3, 3, 3, GLASS);
        w.set_block(4, 3, 3, GLASS);
        let m = mesh(&w, 0, 0, 0);
        assert_eq!(m.quad_count(), 10);
        assert_eq!(m.counts, [0, 40, 0]);

        let mut w = world();
        w.set_block(3, 3, 3, LEAVES);
        w.set_block(4, 3, 3, LEAVES);
        assert_eq!(mesh(&w, 0, 0, 0).quad_count(), 12);
    }

    #[test]
    fn different_stained_glass_is_not_culled() {
        let mut w = world();
        w.set_block(3, 3, 3, BlockState::new(95, 1));
        w.set_block(4, 3, 3, BlockState::new(95, 2));
        assert_eq!(mesh(&w, 0, 0, 0).quad_count(), 12);
        w.set_block(4, 3, 3, BlockState::new(95, 1));
        assert_eq!(mesh(&w, 0, 0, 0).quad_count(), 10);
    }

    #[test]
    fn solid_next_to_glass_still_draws_its_face() {
        let mut w = world();
        w.set_block(3, 3, 3, STONE);
        w.set_block(4, 3, 3, GLASS);
        let m = mesh(&w, 0, 0, 0);
        assert_eq!(m.counts, [24, 20, 0]);
    }

    #[test]
    fn faces_are_culled_across_section_borders() {
        let mut w = world();
        w.set_block(15, 3, 3, STONE);
        w.set_block(16, 3, 3, STONE);
        assert_eq!(mesh(&w, 0, 0, 0).quad_count(), 5);
        assert_eq!(mesh(&w, 1, 0, 0).quad_count(), 5);

        w.set_block(5, 15, 5, STONE);
        w.set_block(5, 16, 5, STONE);
        assert_eq!(mesh(&w, 0, 0, 0).quad_count(), 5 + 5);
        assert_eq!(mesh(&w, 0, 1, 0).quad_count(), 5);

        w.set_block(7, 7, 0, STONE);
        w.set_block(7, 7, -1, STONE);
        assert_eq!(mesh(&w, 0, 0, 0).quad_count(), 5 + 5 + 5);
        assert_eq!(mesh(&w, 0, 0, -1).quad_count(), 5);
    }

    #[test]
    fn border_without_neighbour_section_is_open() {
        let mut w = world();
        w.set_block(0, 0, 0, STONE);
        assert_eq!(mesh(&w, 0, 0, 0).quad_count(), 6);
    }

    #[test]
    fn mesher_reuse_does_not_leak_state() {
        let mut w = world();
        w.set_block(15, 3, 3, STONE);
        w.set_block(16, 3, 3, STONE);
        let mut m = Mesher::new();
        let a = m.mesh_section(&w, SectionPos { x: 0, y: 0, z: 0 });
        let b = m.mesh_section(&w, SectionPos { x: 1, y: 0, z: 0 });
        let c = m.mesh_section(&w, SectionPos { x: 0, y: 0, z: 0 });
        assert_eq!(a, c);
        assert_eq!(b.quad_count(), 5);
    }

    #[test]
    fn passes_are_separated() {
        let mut w = world();
        w.set_block(1, 1, 1, STONE);
        w.set_block(3, 1, 1, LEAVES);
        w.set_block(5, 1, 1, WATER);
        w.set_block(7, 1, 1, POPPY);
        let m = mesh(&w, 0, 0, 0);
        assert_eq!(m.counts, [24, 24 + 8, 24]);
        assert_eq!(m.opaque().len(), 24);
        assert_eq!(m.cutout().len(), 32);
        assert_eq!(m.translucent().len(), 24);
    }

    #[test]
    fn cross_block_is_two_crossed_quads() {
        let mut w = world();
        w.set_block(2, 2, 2, POPPY);
        let m = mesh(&w, 0, 0, 0);
        assert_eq!(m.counts, [0, 8, 0]);
        let f = fields(&m);
        assert!(f.iter().all(|v| v.face == FACE_CROSS));
        let xs: Vec<u32> = f.iter().map(|v| v.x).collect();
        assert!(xs.iter().all(|&x| (2 * 16 + 1..=2 * 16 + 15).contains(&x)));
        assert_ne!(f[0].x, f[2].x);
        assert_eq!(f[0].z, f[1].z);
    }

    #[test]
    fn cross_does_not_hide_neighbours() {
        let mut w = world();
        w.set_block(2, 2, 2, STONE);
        w.set_block(2, 3, 2, POPPY);
        let m = mesh(&w, 0, 0, 0);
        assert_eq!(m.counts, [24, 8, 0]);
    }

    #[test]
    fn water_top_is_lowered_unless_covered() {
        let mut w = world();
        w.set_block(2, 2, 2, WATER);
        let m = mesh(&w, 0, 0, 0);
        let max_y = fields(&m).iter().map(|f| f.y).max().unwrap();
        assert_eq!(max_y, 2 * 16 + 14);
        w.set_block(2, 3, 2, WATER);
        let m = mesh(&w, 0, 0, 0);
        assert_eq!(m.quad_count(), 5 + 5);
        let low: Vec<_> = fields(&m)
            .into_iter()
            .filter(|f| f.y == 2 * 16 + 16)
            .collect();
        assert!(!low.is_empty());
    }

    #[test]
    fn grass_block_carries_overlay_and_tint() {
        let mut w = world();
        w.set_block(2, 2, 2, GRASS);
        let m = mesh(&w, 0, 0, 0);
        let tables = render_tables();
        for f in fields(&m) {
            match f.face {
                0 => {
                    assert_eq!(tables.texture_name(f.tile as u16), "grass_top");
                    assert_eq!((f.overlay, f.tint), (0, 1));
                }
                1 => assert_eq!((f.overlay, f.tint), (0, 0)),
                _ => {
                    assert_eq!(tables.texture_name(f.tile as u16), "grass_side");
                    assert_eq!(tables.texture_name(f.overlay as u16), "grass_side_overlay");
                    assert_eq!(f.tint, 1);
                }
            }
        }
    }

    #[test]
    fn double_plant_top_uses_lower_half_type() {
        let mut w = world();
        w.set_block(2, 2, 2, BlockState::new(175, 4));
        w.set_block(2, 3, 2, BlockState::new(175, 8));
        let m = mesh(&w, 0, 0, 0);
        let tables = render_tables();
        let names: Vec<&str> = fields(&m)
            .iter()
            .map(|f| tables.texture_name(f.tile as u16))
            .collect();
        assert!(names.contains(&"double_plant_rose_bottom"));
        assert!(names.contains(&"double_plant_rose_top"));
    }

    #[test]
    fn quads_wind_counter_clockwise_seen_from_outside() {
        let normals = [
            [0, 1, 0],
            [0, -1, 0],
            [0, 0, -1],
            [0, 0, 1],
            [1, 0, 0],
            [-1, 0, 0],
        ];
        for (face, c) in FACE_CORNERS.iter().enumerate() {
            let p = |i: usize| c[i].map(|v| v as i32);
            let a = [p(1)[0] - p(0)[0], p(1)[1] - p(0)[1], p(1)[2] - p(0)[2]];
            let b = [p(2)[0] - p(0)[0], p(2)[1] - p(0)[1], p(2)[2] - p(0)[2]];
            let n = [
                a[1] * b[2] - a[2] * b[1],
                a[2] * b[0] - a[0] * b[2],
                a[0] * b[1] - a[1] * b[0],
            ];
            assert_eq!(n, normals[face], "face {face}");
        }
    }

    #[test]
    fn vertical_face_uv_orientation_is_upright() {
        for (face, c) in FACE_CORNERS.iter().enumerate().skip(2) {
            for (corner, pos) in c.iter().enumerate() {
                let uv = corner_uv(face as u32, corner as u32);
                let is_top = pos[1] == 1;
                assert_eq!(uv[1] == 0.0, is_top, "face {face} corner {corner}");
            }
        }
    }

    #[test]
    fn unsupported_and_unknown_blocks_render_nothing() {
        let mut w = world();
        w.set_block(2, 2, 2, BlockState::new(53, 0));
        w.set_block(4, 2, 2, BlockState::new(300, 0));
        assert!(mesh(&w, 0, 0, 0).is_empty());
    }

    #[test]
    fn unsupported_neighbour_does_not_hide_faces() {
        let mut w = world();
        w.set_block(2, 2, 2, STONE);
        w.set_block(3, 2, 2, BlockState::new(53, 0));
        assert_eq!(mesh(&w, 0, 0, 0).quad_count(), 6);
    }

    #[test]
    fn full_solid_section_only_shows_its_shell() {
        let mut w = world();
        for x in 0..16 {
            for y in 0..16 {
                for z in 0..16 {
                    w.set_block(x, y, z, STONE);
                }
            }
        }
        assert_eq!(mesh(&w, 0, 0, 0).quad_count(), 6 * 256);
    }

    #[test]
    fn parallel_meshing_matches_serial() {
        let mut w = world();
        for x in 0..48 {
            for z in 0..48 {
                w.set_block(x - 16, 4, z - 16, STONE);
                w.set_block(x - 16, 5, z - 16, GRASS);
            }
        }
        let positions: Vec<SectionPos> = (-1..=1)
            .flat_map(|x| (-1..=1).map(move |z| SectionPos { x, y: 0, z }))
            .collect();
        let par = mesh_sections(&w, &positions);
        let mut m = Mesher::new();
        for (pos, mesh) in &par {
            assert_eq!(*mesh, m.mesh_section(&w, *pos));
        }
        assert_eq!(par.len(), 9);
        assert_eq!(par[4].1.quad_count(), 512);
    }

    #[test]
    fn connectivity_follows_the_non_occluding_cells() {
        let mut w = world();
        w.set_block(3, 3, 3, STONE);
        assert!(mesh(&w, 0, 0, 0).connectivity.is_open());
        assert!(mesh(&w, 5, 5, 5).connectivity.is_open());

        for y in 0..16 {
            for z in 0..16 {
                w.set_block(8, y, z, STONE);
            }
        }
        let c = mesh(&w, 0, 0, 0).connectivity;
        assert!(!c.connects(4, 5));
        assert!(c.connects(0, 1));
        assert!(c.connects(0, 4));

        w.set_block(8, 4, 4, GLASS);
        assert!(mesh(&w, 0, 0, 0).connectivity.connects(4, 5));
    }

    #[test]
    fn solid_section_is_closed_even_with_an_empty_mesh() {
        let mut w = world();
        for x in 0..48 {
            for y in 0..48 {
                for z in 0..48 {
                    w.set_block(x - 16, y, z - 16, STONE);
                }
            }
        }
        let m = mesh(&w, 0, 1, 0);
        assert!(m.is_empty());
        assert!(m.connectivity.is_closed());
    }

    #[test]
    fn affected_sections_include_border_neighbours() {
        let mut out = Vec::new();
        sections_affected_by(5, 5, 5, &mut out);
        assert_eq!(out, vec![SectionPos { x: 0, y: 0, z: 0 }]);
        out.clear();
        sections_affected_by(0, 5, 15, &mut out);
        assert_eq!(out.len(), 4);
        assert!(out.contains(&SectionPos { x: -1, y: 0, z: 1 }));
        out.clear();
        sections_affected_by(-16, 0, 0, &mut out);
        assert_eq!(out.len(), 8);
    }
}
