use mako_world::blocks::{RenderKind, RenderTables, StateRender, render_tables};
use mako_world::light::{MAX_LIGHT, light_tables};
use mako_world::{BlockState, SECTION_SIZE, Section, SectionPos, World};
use rayon::prelude::*;

use crate::occlusion::Connectivity;
use crate::vertex::{FACE_CROSS, PackedVertex, VertexFields};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TerrainSettings {
    pub smooth_lighting: u8,
    pub fancy: bool,
    pub mipmap_levels: u8,
    pub alternate_blocks: bool,
}

impl Default for TerrainSettings {
    fn default() -> Self {
        Self {
            smooth_lighting: 2,
            fancy: true,
            mipmap_levels: 4,
            alternate_blocks: true,
        }
    }
}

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

const FACE_TANGENTS: [[isize; 2]; 6] = [
    [1, PAD as isize],
    [1, PAD as isize],
    [1, PAD_LAYER as isize],
    [1, PAD_LAYER as isize],
    [PAD_LAYER as isize, PAD as isize],
    [PAD_LAYER as isize, PAD as isize],
];

const FACE_CORNER_SLOTS: [[[usize; 2]; 4]; 6] = face_corner_slots();

const fn face_corner_slots() -> [[[usize; 2]; 4]; 6] {
    let mut out = [[[0usize; 2]; 4]; 6];
    let mut face = 0;
    while face < 6 {
        let (t1, t2) = match face {
            0 | 1 => (0, 2),
            2 | 3 => (0, 1),
            _ => (1, 2),
        };
        let mut c = 0;
        while c < 4 {
            let corner = FACE_CORNERS[face][c];
            out[face][c] = [
                if corner[t1] == 1 { 2 } else { 0 },
                if corner[t2] == 1 { 2 } else { 0 },
            ];
            c += 1;
        }
        face += 1;
    }
    out
}

const FLAG_OCCLUDES: u32 = 1;
const FLAG_NEIGHBOUR_LIGHT: u32 = 2;
const FLAG_LEAVES: u32 = 4;
const FLAG_ROTATE_TOP: u32 = 8;
const GROUP_SHIFT: u32 = 4;

fn neighbour_flags() -> &'static [u32] {
    static FLAGS: std::sync::OnceLock<Vec<u32>> = std::sync::OnceLock::new();
    FLAGS.get_or_init(|| {
        let tables = render_tables();
        let light = light_tables();
        (0..=u16::MAX)
            .map(|id| {
                let state = BlockState(id);
                let info = tables.state(state);
                let neighbour_light = !info.occludes && light.opacity(state) >= MAX_LIGHT;
                let leaves = matches!(state.id(), 18 | 161);
                let rotate_top = matches!(state.id(), 2 | 3 | 12);
                (u32::from(info.occludes) * FLAG_OCCLUDES)
                    | (u32::from(neighbour_light) * FLAG_NEIGHBOUR_LIGHT)
                    | (u32::from(leaves) * FLAG_LEAVES)
                    | (u32::from(rotate_top) * FLAG_ROTATE_TOP)
                    | (u32::from(info.group) << GROUP_SHIFT)
            })
            .collect()
    })
}

fn position_random(x: i32, y: i32, z: i32) -> i64 {
    let h =
        i64::from(x.wrapping_mul(3129871)) ^ i64::from(z).wrapping_mul(116129781) ^ i64::from(y);
    h.wrapping_mul(h)
        .wrapping_mul(42317861)
        .wrapping_add(h.wrapping_mul(11))
}

fn variant_rotation(x: i32, y: i32, z: i32) -> u32 {
    ((position_random(x, y, z) >> 16) as i32).unsigned_abs() % 4
}

#[derive(Clone, Copy)]
struct VertexLight {
    sky: u32,
    block: u32,
    ao: u32,
}

impl VertexLight {
    const fn flat(level: u8) -> Self {
        Self {
            sky: (level >> 4) as u32 * 16,
            block: (level & 15) as u32 * 16,
            ao: 0,
        }
    }
}

fn max_light(a: u8, b: u8) -> u8 {
    ((a >> 4).max(b >> 4) << 4) | (a & 15).max(b & 15)
}

struct Cells<'a> {
    padded: &'a [BlockState; PAD_VOLUME],
    light: &'a [u8; PAD_VOLUME],
    flags: &'a [u32],
}

impl Cells<'_> {
    fn cell(&self, i: usize) -> (u8, bool) {
        let flags = self.flags[usize::from(self.padded[i].0)];
        let own = self.light[i];
        if flags & FLAG_NEIGHBOUR_LIGHT == 0 {
            return (own, flags & FLAG_OCCLUDES != 0);
        }
        let light = FACE_OFFSETS.iter().fold(own, |best, offset| {
            self.light
                .get(i.wrapping_add_signed(*offset))
                .map_or(best, |l| max_light(best, *l))
        });
        (light, flags & FLAG_OCCLUDES != 0)
    }

    fn cell_light(&self, i: usize) -> u8 {
        self.cell(i).0
    }

    fn face_lights(&self, n: usize, face: usize, smooth: u8) -> [VertexLight; 4] {
        if smooth == 0 {
            return [VertexLight::flat(self.cell_light(n)); 4];
        }
        let [t1, t2] = FACE_TANGENTS[face];
        let mut light = [[0u8; 3]; 3];
        let mut solid = [[false; 3]; 3];
        let mut any_solid = false;
        for (a, (light_row, solid_row)) in light.iter_mut().zip(&mut solid).enumerate() {
            for b in 0..3 {
                let i = n.wrapping_add_signed((a as isize - 1) * t1 + (b as isize - 1) * t2);
                (light_row[b], solid_row[b]) = self.cell(i);
                any_solid |= solid_row[b];
            }
        }
        let center = light[1][1];
        if !any_solid && light.iter().flatten().all(|&l| l == center) {
            return [VertexLight::flat(center); 4];
        }
        FACE_CORNER_SLOTS[face].map(|[a, b]| {
            let solid1 = solid[a][1];
            let solid2 = solid[1][b];
            let (corner_light, corner_solid) = if solid1 && solid2 {
                (light[a][1], solid1)
            } else {
                (light[a][b], solid[a][b])
            };
            let mut sky = u32::from(center >> 4);
            let mut block = u32::from(center & 15);
            for l in [light[a][1], light[1][b], corner_light] {
                let l = if l == 0 { center } else { l };
                sky += u32::from(l >> 4);
                block += u32::from(l & 15);
            }
            let ao = if smooth >= 2 {
                u32::from(solid[1][1])
                    + u32::from(solid1)
                    + u32::from(solid2)
                    + u32::from(corner_solid)
            } else {
                0
            };
            VertexLight {
                sky: sky * 4,
                block: block * 4,
                ao,
            }
        })
    }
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
    light: Box<[u8; PAD_VOLUME]>,
}

pub fn snapshot_section(world: &World, pos: SectionPos) -> Option<SectionSnapshot> {
    let section = world.section(pos).filter(|s| !s.is_empty())?;
    let mut padded = Box::new([BlockState::AIR; PAD_VOLUME]);
    let mut light = Box::new([0u8; PAD_VOLUME]);
    load_padded(&mut padded, &mut light, world, pos, section);
    Some(SectionSnapshot { pos, padded, light })
}

fn load_padded(
    padded: &mut [BlockState; PAD_VOLUME],
    light: &mut [u8; PAD_VOLUME],
    world: &World,
    pos: SectionPos,
    section: &Section,
) {
    let mut around: [Option<&Section>; 27] = [None; 27];
    for dy in -1..=1i32 {
        for dz in -1..=1i32 {
            for dx in -1..=1i32 {
                let slot = ((dy + 1) * 9 + (dz + 1) * 3 + (dx + 1)) as usize;
                around[slot] = if (dx, dy, dz) == (0, 0, 0) {
                    Some(section)
                } else {
                    world.section(SectionPos {
                        x: pos.x + dx,
                        y: pos.y + dy,
                        z: pos.z + dz,
                    })
                };
            }
        }
    }

    let blocks = section.blocks();
    for y in 0..SECTION_SIZE {
        for z in 0..SECTION_SIZE {
            let src = Section::index(0, y, z);
            let dst = pad_index(0, y, z);
            padded[dst..dst + SECTION_SIZE].copy_from_slice(&blocks[src..src + SECTION_SIZE]);
            let sky = section.sky_light().row(src);
            let block = section.block_light().row(src);
            for x in 0..SECTION_SIZE {
                light[dst + x] = sky[x] << 4 | block[x];
            }
        }
    }

    let outside = world.default_sky_light() << 4;
    let side = |a: usize| match a {
        0 => (0usize, SECTION_SIZE - 1),
        a if a > SECTION_SIZE => (2, 0),
        a => (1, a - 1),
    };
    for py in 0..PAD {
        for pz in 0..PAD {
            let border_row = py == 0 || py == PAD - 1 || pz == 0 || pz == PAD - 1;
            let step = if border_row { 1 } else { PAD - 1 };
            let (sy, ly) = side(py);
            let (sz, lz) = side(pz);
            for px in (0..PAD).step_by(step) {
                let (sx, lx) = side(px);
                let i = py * PAD_LAYER + pz * PAD + px;
                match around[sy * 9 + sz * 3 + sx] {
                    Some(sec) => {
                        let cell = Section::index(lx, ly, lz);
                        padded[i] = sec.blocks()[cell];
                        light[i] = sec.sky_light().get(cell) << 4 | sec.block_light().get(cell);
                    }
                    None => {
                        padded[i] = BlockState::AIR;
                        light[i] = outside;
                    }
                }
            }
        }
    }
}

pub struct Mesher {
    padded: Box<[BlockState; PAD_VOLUME]>,
    light: Box<[u8; PAD_VOLUME]>,
    lists: [[Vec<PackedVertex>; FACE_SLOTS]; 3],
    tables: &'static RenderTables,
    flags: &'static [u32],
    flood_stack: Vec<u16>,
    settings: TerrainSettings,
}

impl Default for Mesher {
    fn default() -> Self {
        Self::new()
    }
}

impl Mesher {
    pub fn new() -> Self {
        Self::with_settings(TerrainSettings::default())
    }

    pub fn with_settings(settings: TerrainSettings) -> Self {
        Self {
            padded: Box::new([BlockState::AIR; PAD_VOLUME]),
            light: Box::new([0; PAD_VOLUME]),
            lists: Default::default(),
            tables: render_tables(),
            flags: neighbour_flags(),
            flood_stack: Vec::new(),
            settings,
        }
    }

    pub fn set_settings(&mut self, settings: TerrainSettings) {
        self.settings = settings;
    }

    pub fn mesh_section(&mut self, world: &World, pos: SectionPos) -> SectionMesh {
        match snapshot_section(world, pos) {
            Some(snap) => self.mesh_snapshot(&snap),
            None => SectionMesh::default(),
        }
    }

    pub fn mesh_snapshot(&mut self, snap: &SectionSnapshot) -> SectionMesh {
        self.padded.copy_from_slice(&*snap.padded);
        self.light.copy_from_slice(&*snap.light);
        for list in self.lists.iter_mut().flatten() {
            list.clear();
        }
        let connectivity = self.connectivity();
        self.build(snap.pos);
        self.finish(connectivity)
    }

    fn connectivity(&mut self) -> Connectivity {
        let flags = self.flags;
        let fancy = self.settings.fancy;
        let mut rows = [0u16; 256];
        let mut open_cells = 0;
        for y in 0..SECTION_SIZE {
            for z in 0..SECTION_SIZE {
                let base = pad_index(0, y, z);
                let mut row = 0u16;
                for (x, state) in self.padded[base..base + SECTION_SIZE].iter().enumerate() {
                    let f = flags[usize::from(state.0)];
                    let occludes = f & FLAG_OCCLUDES != 0 || (!fancy && f & FLAG_LEAVES != 0);
                    if state.0 < 16 || !occludes {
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

    fn build(&mut self, section: SectionPos) {
        let tables = self.tables;
        let flags = self.flags;
        let settings = self.settings;
        let cells = Cells {
            padded: &self.padded,
            light: &self.light,
            flags,
        };
        let padded = cells.padded;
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
                    let state_flags = flags[usize::from(state.0)];
                    let fast_leaves = !settings.fancy && state_flags & FLAG_LEAVES != 0;
                    let pass = match info.kind {
                        RenderKind::Solid => PASS_OPAQUE,
                        RenderKind::Cutout if fast_leaves => PASS_OPAQUE,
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
                            VertexLight::flat(cells.cell_light(i)),
                            &mut lists[FACE_CROSS as usize],
                        );
                        continue;
                    }
                    let top_rotation =
                        if settings.alternate_blocks && state_flags & FLAG_ROTATE_TOP != 0 {
                            let wx = section.x * SECTION_SIZE as i32 + x as i32;
                            let wy = section.y * SECTION_SIZE as i32 + y as i32;
                            let wz = section.z * SECTION_SIZE as i32 + z as i32;
                            variant_rotation(wx, wy, wz)
                        } else {
                            0
                        };
                    let top =
                        if info.liquid && tables.state(padded[i + PAD_LAYER]).group != info.group {
                            LIQUID_TOP
                        } else {
                            FULL
                        };
                    for (face, offset) in FACE_OFFSETS.iter().enumerate() {
                        let n = i.wrapping_add_signed(*offset);
                        let neighbour = padded[n];
                        if neighbour.0 >= 16 {
                            let nf = flags[usize::from(neighbour.0)];
                            let neighbour_occludes = nf & FLAG_OCCLUDES != 0
                                || (!settings.fancy && nf & FLAG_LEAVES != 0);
                            if neighbour_occludes
                                || (info.group != 0 && u32::from(info.group) == nf >> GROUP_SHIFT)
                            {
                                continue;
                            }
                        }
                        let lights = cells.face_lights(n, face, settings.smooth_lighting);
                        let rotation = if face == 0 { top_rotation } else { 0 };
                        emit_face(&mut lists[face], info, face, origin, top, &lights, rotation);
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
    lights: &[VertexLight; 4],
    rotation: u32,
) {
    let tile = u32::from(info.tex[face]);
    let overlay = u32::from(info.overlay[face]);
    let tint = u32::from(info.tint[face]);
    for (corner, c) in FACE_CORNERS[face].iter().enumerate() {
        let light = lights[corner];
        list.push(PackedVertex::pack(VertexFields {
            x: (origin[0] + c[0]) * FULL,
            y: origin[1] * FULL + c[1] * top,
            z: (origin[2] + c[2]) * FULL,
            corner: corner as u32,
            face: face as u32,
            tile,
            overlay,
            tint,
            rotation,
            sky: light.sky,
            block: light.block,
            ao: light.ao,
        }));
    }
}

fn emit_cross(
    tables: &RenderTables,
    padded: &[BlockState; PAD_VOLUME],
    i: usize,
    info: &StateRender,
    origin: [u32; 3],
    light: VertexLight,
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
                rotation: 0,
                sky: light.sky,
                block: light.block,
                ao: light.ao,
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
    mako_world::light::affected_sections(x, y, z, out);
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

    fn mesh_with(w: &World, x: i32, y: i32, z: i32, settings: TerrainSettings) -> SectionMesh {
        Mesher::with_settings(settings).mesh_section(w, SectionPos { x, y, z })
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

    const GLOWSTONE: BlockState = BlockState::new(89, 0);

    fn face_fields(m: &SectionMesh, face: u32) -> Vec<VertexFields> {
        fields(m).into_iter().filter(|f| f.face == face).collect()
    }

    #[test]
    fn open_sky_gives_full_sky_light_and_no_occlusion_on_top() {
        let mut w = world();
        w.set_block(3, 3, 3, STONE);
        w.compute_light();
        let top = face_fields(&mesh(&w, 0, 0, 0), 0);
        assert_eq!(top.len(), 4);
        for f in top {
            assert_eq!((f.sky, f.block, f.ao), (240, 0, 0));
        }
    }

    #[test]
    fn inner_corners_are_darkened_by_ambient_occlusion() {
        let mut w = world();
        w.set_block(3, 3, 3, STONE);
        w.set_block(4, 4, 3, STONE);
        w.compute_light();
        let top: Vec<_> = face_fields(&mesh(&w, 0, 0, 0), 0)
            .into_iter()
            .filter(|f| f.y == 4 * 16)
            .collect();
        assert_eq!(top.len(), 4);
        for f in top {
            if f.x == 4 * 16 {
                assert!(f.ao >= 1, "{f:?}");
            } else {
                assert_eq!(f.ao, 0, "{f:?}");
            }
        }
    }

    #[test]
    fn block_light_reaches_the_faces_that_look_at_it() {
        let mut w = world();
        w.set_block(3, 3, 3, STONE);
        w.set_block(6, 3, 3, GLOWSTONE);
        w.compute_light();
        let m = mesh(&w, 0, 0, 0);
        let east = face_fields(&m, 4);
        let west = face_fields(&m, 5);
        let east_min = east
            .iter()
            .filter(|f| f.x == 4 * 16)
            .map(|f| f.block)
            .min()
            .unwrap();
        let west_max = west
            .iter()
            .filter(|f| f.x == 3 * 16)
            .map(|f| f.block)
            .max()
            .unwrap();
        assert!(east_min >= 11 * 16, "{east_min}");
        assert!(west_max < east_min, "{west_max} {east_min}");
    }

    #[test]
    fn closed_caves_without_light_are_black() {
        let mut w = world();
        for x in 0..8 {
            for y in 0..8 {
                for z in 0..8 {
                    let inside = (3..5).contains(&x) && (3..5).contains(&y) && (3..5).contains(&z);
                    if !inside {
                        w.set_block(x, y, z, STONE);
                    }
                }
            }
        }
        w.compute_light();
        let m = mesh(&w, 0, 0, 0);
        let inner: Vec<_> = fields(&m)
            .into_iter()
            .filter(|f| {
                [f.x, f.y, f.z]
                    .iter()
                    .all(|c| (3 * 16..=5 * 16).contains(c))
            })
            .collect();
        assert_eq!(inner.len(), 6 * 4 * 4);
        for f in inner {
            assert_eq!((f.sky, f.block), (0, 0), "{f:?}");
        }
        assert!(fields(&m).iter().any(|f| f.sky == 240));
    }

    #[test]
    fn light_of_the_neighbour_section_is_used_at_borders() {
        let mut w = world();
        w.set_block(15, 3, 3, STONE);
        w.set_block(17, 3, 3, GLOWSTONE);
        w.compute_light();
        let east = face_fields(&mesh(&w, 0, 0, 0), 4);
        assert_eq!(east.len(), 4);
        assert!(east.iter().all(|f| f.block >= 12 * 16), "{east:?}");
    }

    #[test]
    fn relighting_a_block_change_is_seen_by_the_next_mesh() {
        let mut w = world();
        w.set_block(3, 3, 3, STONE);
        w.compute_light();
        let before = face_fields(&mesh(&w, 0, 0, 0), 0);
        assert!(before.iter().all(|f| f.sky == 240));
        let mut dirty = Vec::new();
        for (x, z) in [
            (2, 2),
            (3, 2),
            (4, 2),
            (2, 3),
            (3, 3),
            (4, 3),
            (2, 4),
            (3, 4),
            (4, 4),
        ] {
            w.set_block_lit(x, 6, z, STONE, &mut dirty);
        }
        assert!(dirty.contains(&SectionPos { x: 0, y: 0, z: 0 }));
        let after: Vec<_> = face_fields(&mesh(&w, 0, 0, 0), 0)
            .into_iter()
            .filter(|f| f.y == 4 * 16)
            .collect();
        assert!(after.iter().all(|f| f.sky < 240 && f.sky > 0), "{after:?}");
    }

    #[test]
    fn plants_use_the_light_of_their_own_cell() {
        let mut w = world();
        w.set_block(2, 2, 2, STONE);
        w.set_block(2, 3, 2, POPPY);
        w.compute_light();
        for f in fields(&mesh(&w, 0, 0, 0)).iter().filter(|f| f.face == 6) {
            assert_eq!((f.sky, f.ao), (240, 0));
        }
    }

    fn smooth(mode: u8) -> TerrainSettings {
        TerrainSettings {
            smooth_lighting: mode,
            ..TerrainSettings::default()
        }
    }

    #[test]
    fn smooth_lighting_off_is_flat_and_minimum_has_no_ao() {
        let mut w = world();
        w.set_block(3, 3, 3, STONE);
        w.set_block(6, 5, 3, GLOWSTONE);
        w.compute_light();
        let east = |mode| -> Vec<VertexFields> {
            face_fields(&mesh_with(&w, 0, 0, 0, smooth(mode)), 4)
                .into_iter()
                .filter(|f| f.x == 4 * 16)
                .collect()
        };
        let off = east(0);
        let min = east(1);
        let max = east(2);
        assert_eq!(off.len(), 4);
        assert!(off.iter().all(|f| f.ao == 0));
        assert!(
            off.windows(2)
                .all(|p| p[0].sky == p[1].sky && p[0].block == p[1].block)
        );
        assert!(min.iter().all(|f| f.ao == 0));
        assert!(min.windows(2).any(|p| p[0].block != p[1].block));
        for (a, b) in min.iter().zip(&max) {
            assert_eq!((a.sky, a.block), (b.sky, b.block));
        }
    }

    #[test]
    fn smooth_lighting_maximum_keeps_ambient_occlusion() {
        let mut w = world();
        w.set_block(3, 3, 3, STONE);
        w.set_block(4, 4, 3, STONE);
        w.compute_light();
        let top = |mode| -> Vec<VertexFields> {
            face_fields(&mesh_with(&w, 0, 0, 0, smooth(mode)), 0)
                .into_iter()
                .filter(|f| f.y == 4 * 16)
                .collect()
        };
        assert!(top(0).iter().all(|f| f.ao == 0));
        assert!(top(1).iter().all(|f| f.ao == 0));
        assert!(top(2).iter().any(|f| f.ao >= 1));
    }

    #[test]
    fn fast_leaves_cull_like_solids_and_render_opaque() {
        let mut w = world();
        w.set_block(3, 3, 3, LEAVES);
        w.set_block(4, 3, 3, LEAVES);
        let fancy = mesh_with(
            &w,
            0,
            0,
            0,
            TerrainSettings {
                fancy: true,
                ..TerrainSettings::default()
            },
        );
        let fast = mesh_with(
            &w,
            0,
            0,
            0,
            TerrainSettings {
                fancy: false,
                ..TerrainSettings::default()
            },
        );
        assert_eq!(fancy.quad_count(), 12);
        assert_eq!(fancy.counts, [0, 48, 0]);
        assert_eq!(fast.quad_count(), 10);
        assert_eq!(fast.counts, [40, 0, 0]);
    }

    #[test]
    fn fast_leaves_hide_solid_faces() {
        let mut w = world();
        w.set_block(3, 3, 3, STONE);
        w.set_block(4, 3, 3, LEAVES);
        let settings = TerrainSettings {
            fancy: false,
            ..TerrainSettings::default()
        };
        assert_eq!(mesh_with(&w, 0, 0, 0, settings).quad_count(), 10);
        let fancy = TerrainSettings {
            fancy: true,
            ..TerrainSettings::default()
        };
        assert_eq!(mesh_with(&w, 0, 0, 0, fancy).quad_count(), 11);
    }

    #[test]
    fn alternate_blocks_off_gives_no_rotation() {
        let mut w = world();
        for x in 0..16 {
            w.set_block(x, 4, 0, GRASS);
        }
        let off = TerrainSettings {
            alternate_blocks: false,
            ..TerrainSettings::default()
        };
        let m = mesh_with(&w, 0, 0, 0, off);
        assert!(fields(&m).iter().all(|f| f.rotation == 0));
    }

    #[test]
    fn alternate_blocks_rotate_only_top_faces_and_are_deterministic() {
        let mut w = world();
        for x in 0..16 {
            w.set_block(x, 4, 0, GRASS);
        }
        let on = TerrainSettings {
            alternate_blocks: true,
            ..TerrainSettings::default()
        };
        let m = mesh_with(&w, 0, 0, 0, on);
        let f = fields(&m);
        assert!(f.iter().filter(|v| v.face == 0).any(|v| v.rotation != 0));
        assert!(f.iter().filter(|v| v.face != 0).all(|v| v.rotation == 0));
        assert!(f.iter().all(|v| v.rotation < 4));
        assert_eq!(m, mesh_with(&w, 0, 0, 0, on));
    }

    #[test]
    fn alternate_blocks_rotation_matches_the_position_hash() {
        let mut w = world();
        w.set_block(5, 4, 2, GRASS);
        let on = TerrainSettings {
            alternate_blocks: true,
            ..TerrainSettings::default()
        };
        let m = mesh_with(&w, 0, 0, 0, on);
        let expected = variant_rotation(5, 4, 2);
        let top: Vec<_> = fields(&m).into_iter().filter(|f| f.face == 0).collect();
        assert_eq!(top.len(), 4);
        assert!(top.iter().all(|f| f.rotation == expected));
        let off = TerrainSettings {
            alternate_blocks: false,
            ..TerrainSettings::default()
        };
        let m = mesh_with(&w, 0, 0, 0, off);
        assert!(fields(&m).iter().all(|f| f.rotation == 0));
    }

    #[test]
    fn position_random_is_deterministic_and_wraps() {
        assert_eq!(position_random(1, 2, 3), position_random(1, 2, 3));
        assert_ne!(position_random(1, 2, 3), position_random(3, 2, 1));
        let _ = position_random(i32::MAX, i32::MIN, i32::MAX);
        let _ = position_random(-1, -1, -1);
    }
}
