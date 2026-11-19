use std::collections::HashMap;
use std::sync::{Arc, OnceLock};

use bytemuck::{Pod, Zeroable};

use mako_assets::BlockAtlas;
use mako_world::BlockState;
use mako_world::blocks::{Face, face_texture_name, render_tables, tint};

use crate::biome_colors::{self, Kind};
use crate::lod_layout::{Rect, TILE_CELLS, TileKey};

const GRID: usize = TILE_CELLS as usize + 1;
const HEIGHT_BIAS: f32 = 64.0;
const HEIGHT_SCALE: f32 = 16.0;
const WATER_TOP: f32 = 0.89;
const WATER_DEEP: f32 = 12.0;
const SKIRT_MAX: f32 = 96.0;
const WATER_SHALLOW: [f32; 3] = [58.0, 104.0, 218.0];
const WATER_DEEP_COLOR: [f32; 3] = [22.0, 44.0, 120.0];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SurfaceSample {
    pub height: i32,
    pub block: u16,
    pub data: u8,
    pub biome: u8,
    pub water_level: Option<i32>,
    pub canopy: Option<Canopy>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Canopy {
    pub top: i32,
    pub block: u16,
    pub data: u8,
}

pub trait SurfaceSource: Send + Sync {
    fn sample(&self, x: i32, z: i32) -> SurfaceSample;

    fn sample_area(&self, x: i32, z: i32, _footprint: i32) -> SurfaceSample {
        self.sample(x, z)
    }
}

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Pod, Zeroable)]
pub struct LodVertex {
    pub grid: [u8; 4],
    pub color: [u8; 4],
}

pub const VERTEX_SIZE: u64 = std::mem::size_of::<LodVertex>() as u64;
pub const MAX_TILE_VERTICES: usize = GRID * GRID + 12 * GRID;
pub const MAX_TILE_INDICES: usize = (TILE_CELLS as usize).pow(2) * 6 + 12 * GRID * 6;

#[derive(Debug)]
pub struct TileMesh {
    pub vertices: Vec<LodVertex>,
    pub indices: Option<Vec<u16>>,
    pub min_y: f32,
    pub max_y: f32,
}

#[derive(Debug)]
pub struct TileLayout {
    pub indices: Vec<u16>,
    pub skirt_sources: Vec<u16>,
}

pub fn skirt_drop(ring: u8) -> f32 {
    (f32::from(1u16 << ring) * 2.0 + 4.0).min(SKIRT_MAX)
}

fn vertex_index(i: usize, j: usize) -> u16 {
    (j * GRID + i) as u16
}

fn cell_included(cuts: &[Option<Rect>], origin: (i32, i32), cell: i32, i: i32, j: i32) -> bool {
    let min_x = origin.0 + i * cell;
    let min_z = origin.1 + j * cell;
    let cell_rect = Rect {
        min_x,
        min_z,
        max_x: min_x + cell,
        max_z: min_z + cell,
    };
    !cuts
        .iter()
        .flatten()
        .any(|cut| cut.contains_rect(&cell_rect))
}

pub fn tile_layout(key: &TileKey) -> Option<TileLayout> {
    key.is_cut().then(|| {
        let (origin, cell) = (key.origin(), key.cell());
        build_layout(|i, j| cell_included(&key.cuts, origin, cell, i, j))
    })
}

pub fn build_layout(included: impl Fn(i32, i32) -> bool) -> TileLayout {
    let cells = TILE_CELLS;
    let mut indices = Vec::new();
    let mut skirt_sources: Vec<u16> = Vec::new();
    let mut skirt_of = vec![u16::MAX; GRID * GRID];
    let mut skirt_vertex = |grid_vertex: u16, sources: &mut Vec<u16>| -> u16 {
        let slot = &mut skirt_of[usize::from(grid_vertex)];
        if *slot == u16::MAX {
            *slot = (GRID * GRID + sources.len()) as u16;
            sources.push(grid_vertex);
        }
        *slot
    };
    let open = |i: i32, j: i32| -> bool {
        (0..cells).contains(&i) && (0..cells).contains(&j) && included(i, j)
    };
    for j in 0..cells {
        for i in 0..cells {
            if !included(i, j) {
                continue;
            }
            let (iu, ju) = (i as usize, j as usize);
            let a = vertex_index(iu, ju);
            let b = vertex_index(iu + 1, ju);
            let c = vertex_index(iu, ju + 1);
            let d = vertex_index(iu + 1, ju + 1);
            indices.extend_from_slice(&[a, c, b, b, c, d]);
            let sides = [
                (open(i, j - 1), a, b),
                (open(i, j + 1), c, d),
                (open(i - 1, j), a, c),
                (open(i + 1, j), b, d),
            ];
            for (neighbour, first, second) in sides {
                if neighbour {
                    continue;
                }
                let low_first = skirt_vertex(first, &mut skirt_sources);
                let low_second = skirt_vertex(second, &mut skirt_sources);
                indices
                    .extend_from_slice(&[first, low_first, second, second, low_first, low_second]);
            }
        }
    }
    TileLayout {
        indices,
        skirt_sources,
    }
}

pub fn full_layout() -> &'static Arc<TileLayout> {
    static FULL: OnceLock<Arc<TileLayout>> = OnceLock::new();
    FULL.get_or_init(|| Arc::new(build_layout(|_, _| true)))
}

fn subsamples(ring: u8) -> i32 {
    match ring {
        0 => 1,
        1 => 2,
        2 => 3,
        _ => 4,
    }
}

fn rgb_f(color: [u8; 3]) -> [f32; 3] {
    color.map(f32::from)
}

const PALETTE_STATES: usize = 256 << 4;
const HOLE_SHADE: f32 = 0.3;

#[derive(Debug, Clone)]
pub struct LodPalette {
    top: Vec<Option<([u8; 3], u8)>>,
}

impl LodPalette {
    pub fn from_atlas(atlas: &BlockAtlas) -> Self {
        let tables = render_tables();
        let mut averages: HashMap<&str, Option<[u8; 3]>> = HashMap::new();
        let top = (0..PALETTE_STATES)
            .map(|index| {
                let state = BlockState(index as u16);
                if state.is_air() {
                    return None;
                }
                let name = face_texture_name(state, Face::Up);
                let average = *averages
                    .entry(name)
                    .or_insert_with(|| texture_average(atlas, name));
                average.map(|rgb| (rgb, tables.state(state).tint[Face::Up.index()]))
            })
            .collect();
        Self { top }
    }

    fn top(&self, block: u16, data: u8) -> Option<([u8; 3], u8)> {
        let index = usize::from(BlockState::new(block, data).0);
        self.top.get(index).copied().flatten()
    }
}

fn texture_average(atlas: &BlockAtlas, name: &str) -> Option<[u8; 3]> {
    let rect = atlas.tiles.get(name)?;
    let image = &atlas.image;
    let (width, height) = (image.width as f32, image.height as f32);
    let x0 = (rect.u0 * width).round().max(0.0) as u32;
    let y0 = (rect.v0 * height).round().max(0.0) as u32;
    let x1 = ((rect.u1 * width).round().max(0.0) as u32).min(image.width);
    let y1 = ((rect.v1 * height).round().max(0.0) as u32).min(image.height);
    let mut sum = [0u64; 3];
    let mut count = 0u64;
    let mut holes = 0u64;
    for y in y0..y1 {
        for x in x0..x1 {
            let at = ((y * image.width + x) * 4) as usize;
            let Some(pixel) = image.rgba.get(at..at + 4) else {
                continue;
            };
            if pixel[3] < 128 {
                holes += 1;
                continue;
            }
            for (total, value) in sum.iter_mut().zip(pixel) {
                *total += u64::from(*value);
            }
            count += 1;
        }
    }
    let opaque = count as f32 / (count + holes).max(1) as f32;
    let shade = opaque + (1.0 - opaque) * HOLE_SHADE;
    (count > 0).then(|| sum.map(|total| ((total / count) as f32 * shade) as u8))
}

fn tint_color(kind: u8, biome: u8) -> [u8; 3] {
    let biome_kind = match kind {
        tint::GRASS => Kind::Grass,
        tint::FOLIAGE => Kind::Foliage,
        tint::WATER => Kind::Water,
        _ => return tint::color(kind),
    };
    biome_colors::installed().map_or(tint::color(kind), |c| c.color(biome_kind, biome))
}

pub fn block_color(palette: Option<&LodPalette>, block: u16, data: u8, biome: u8) -> [u8; 3] {
    match palette.and_then(|p| p.top(block, data)) {
        Some((rgb, tint::NONE)) => rgb,
        Some((rgb, kind)) => {
            let tinted = tint_color(kind, biome);
            [0, 1, 2].map(|k| ((u16::from(rgb[k]) * u16::from(tinted[k])) / 255) as u8)
        }
        None => fallback_color(block, data, biome),
    }
}

fn fallback_color(block: u16, data: u8, biome: u8) -> [u8; 3] {
    let colors = biome_colors::installed();
    match block {
        1 => [125, 125, 125],
        2 => colors.map_or([121, 192, 90], |c| c.color(Kind::Grass, biome)),
        3 if data == 2 => [91, 63, 24],
        3 => [134, 96, 67],
        4 | 48 => [122, 122, 122],
        5 => [157, 128, 79],
        7 => [85, 85, 85],
        10 | 11 => [207, 92, 15],
        12 if data == 1 => [169, 88, 33],
        12 => [219, 207, 163],
        13 => [131, 127, 126],
        14..=16 | 21 | 56 | 73 | 74 => [125, 125, 125],
        17 | 162 => [102, 81, 50],
        18 | 161 => colors.map_or([71, 133, 40], |c| c.color(Kind::Foliage, biome)),
        24 => [216, 203, 155],
        78 | 80 => [250, 250, 252],
        79 | 174 => [145, 183, 253],
        82 => [160, 166, 179],
        87 => [111, 54, 53],
        110 => [111, 99, 105],
        172 => [152, 94, 67],
        159 => [209, 177, 161],
        _ => [128, 128, 128],
    }
}

fn water_color(biome: u8, depth: f32) -> [f32; 3] {
    let tint = biome_colors::installed().map_or([255; 3], |c| c.color(Kind::Water, biome));
    let shallow = [
        WATER_SHALLOW[0] * f32::from(tint[0]) / 255.0,
        WATER_SHALLOW[1] * f32::from(tint[1]) / 255.0,
        WATER_SHALLOW[2] * f32::from(tint[2]) / 255.0,
    ];
    let t = (depth / WATER_DEEP).clamp(0.0, 1.0);
    [
        shallow[0] + (WATER_DEEP_COLOR[0] - shallow[0]) * t,
        shallow[1] + (WATER_DEEP_COLOR[1] - shallow[1]) * t,
        shallow[2] + (WATER_DEEP_COLOR[2] - shallow[2]) * t,
    ]
}

fn visible_canopy(sample: &SurfaceSample) -> Option<Canopy> {
    sample
        .canopy
        .filter(|canopy| canopy.top > sample.water_level.unwrap_or(sample.height))
}

fn surface_height(sample: &SurfaceSample) -> f32 {
    if let Some(canopy) = visible_canopy(sample) {
        return canopy.top as f32 + 1.0;
    }
    match sample.water_level {
        Some(level) => level as f32 + WATER_TOP,
        None => sample.height as f32 + 1.0,
    }
}

fn surface_color(palette: Option<&LodPalette>, sample: &SurfaceSample) -> [f32; 3] {
    if let Some(canopy) = visible_canopy(sample) {
        return rgb_f(block_color(
            palette,
            canopy.block,
            canopy.data,
            sample.biome,
        ));
    }
    match sample.water_level {
        Some(level) => water_color(sample.biome, (level - sample.height) as f32),
        None => rgb_f(block_color(
            palette,
            sample.block,
            sample.data,
            sample.biome,
        )),
    }
}

fn pack_height(y: f32) -> [u8; 2] {
    let value = ((y + HEIGHT_BIAS) * HEIGHT_SCALE)
        .round()
        .clamp(0.0, f32::from(u16::MAX)) as u16;
    value.to_le_bytes()
}

pub fn unpack_height(low: u8, high: u8) -> f32 {
    f32::from(u16::from_le_bytes([low, high])) / HEIGHT_SCALE - HEIGHT_BIAS
}

pub fn build_tile(
    source: &dyn SurfaceSource,
    palette: Option<&LodPalette>,
    key: &TileKey,
) -> TileMesh {
    let cell = key.cell();
    let origin = key.origin();
    let n = subsamples(key.ring);
    let weight = 1.0 / (n * n) as f32;
    let footprint = (cell / n).max(1);
    let mut vertices = Vec::with_capacity(GRID * GRID + 4 * GRID);
    let mut min_y = f32::MAX;
    let mut max_y = f32::MIN;
    for j in 0..GRID as i32 {
        for i in 0..GRID as i32 {
            let x = origin.0 + i * cell;
            let z = origin.1 + j * cell;
            let mut height = 0.0;
            let mut color = [0.0f32; 3];
            for sz in 0..n {
                for sx in 0..n {
                    let offset = |k: i32| (2 * k + 1) * cell / (2 * n) - cell / 2;
                    let sample = source.sample_area(x + offset(sx), z + offset(sz), footprint);
                    height += surface_height(&sample) * weight;
                    let c = surface_color(palette, &sample);
                    color[0] += c[0] * weight;
                    color[1] += c[1] * weight;
                    color[2] += c[2] * weight;
                }
            }
            min_y = min_y.min(height);
            max_y = max_y.max(height);
            let [low, high] = pack_height(height);
            vertices.push(LodVertex {
                grid: [i as u8, j as u8, low, high],
                color: [
                    color[0].round() as u8,
                    color[1].round() as u8,
                    color[2].round() as u8,
                    0,
                ],
            });
        }
    }
    let owned = tile_layout(key);
    let (layout, indices) = match &owned {
        None => (full_layout().as_ref(), None),
        Some(layout) => (layout, Some(layout.indices.clone())),
    };
    for &source_vertex in &layout.skirt_sources {
        let mut vertex = vertices[usize::from(source_vertex)];
        vertex.color[3] = 255;
        vertices.push(vertex);
    }
    min_y -= skirt_drop(key.ring);
    TileMesh {
        vertices,
        indices,
        min_y,
        max_y,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Flat(i32);

    impl SurfaceSource for Flat {
        fn sample(&self, _: i32, _: i32) -> SurfaceSample {
            SurfaceSample {
                height: self.0,
                block: 2,
                data: 0,
                biome: 1,
                water_level: None,
                canopy: None,
            }
        }
    }

    struct Slope;

    impl SurfaceSource for Slope {
        fn sample(&self, x: i32, _: i32) -> SurfaceSample {
            SurfaceSample {
                height: 60 + x / 8,
                block: 1,
                data: 0,
                biome: 1,
                water_level: None,
                canopy: None,
            }
        }
    }

    fn key(ring: u8, cut: Option<Rect>) -> TileKey {
        TileKey {
            ring,
            x: 3,
            z: -2,
            cuts: [cut, None],
        }
    }

    #[test]
    fn heights_survive_the_vertex_packing() {
        for y in [-10.0, 0.0, 62.89, 255.9, 350.0, 1900.0] {
            let [low, high] = pack_height(y);
            assert!((unpack_height(low, high) - y).abs() <= 1.0 / HEIGHT_SCALE);
        }
    }

    #[test]
    fn a_flat_tile_has_the_grid_the_skirts_and_the_shared_indices() {
        let mesh = build_tile(&Flat(70), None, &key(0, None));
        let layout = full_layout();
        assert_eq!(
            mesh.vertices.len(),
            GRID * GRID + layout.skirt_sources.len()
        );
        assert_eq!(layout.skirt_sources.len(), 4 * (GRID - 1));
        assert!(mesh.indices.is_none());
        let side = TILE_CELLS as usize;
        assert_eq!(layout.indices.len(), side * side * 6 + 4 * side * 6);
        assert!(mesh.max_y - 71.0 < 1e-3 && mesh.min_y < 71.0 - skirt_drop(0) + 1e-3);
        let top = mesh.vertices[0];
        assert_eq!(top.color[3], 0);
        assert!((unpack_height(top.grid[2], top.grid[3]) - 71.0).abs() < 0.1);
        assert_eq!(mesh.vertices[GRID * GRID].color[3], 255);
    }

    #[test]
    fn every_index_points_at_a_vertex() {
        let plain = key(1, None);
        let (ox, oz) = plain.origin();
        let cut = Rect {
            min_x: ox,
            min_z: oz,
            max_x: ox + plain.size() / 2,
            max_z: oz + plain.size() / 2,
        };
        let tile = key(1, Some(cut));
        let mesh = build_tile(&Slope, None, &tile);
        let indices = mesh.indices.as_ref().unwrap();
        assert!(
            indices
                .iter()
                .all(|i| usize::from(*i) < mesh.vertices.len())
        );
        assert!(indices.len() < full_layout().indices.len());
        assert_eq!(indices.len() % 3, 0);
    }

    #[test]
    fn every_planned_tile_fits_one_vertex_slot() {
        use crate::lod_layout::{LodConfig, plan};
        let full = full_layout();
        for near_chunks in [0, 3, 12, 32, 64] {
            let cfg = LodConfig {
                chunks: 2048,
                near_chunks,
            };
            for (x, z) in [(0, 0), (13, -7), (-500, 260), (1001, 1001)] {
                for key in plan(&cfg, x, z) {
                    let (skirts, indices) = tile_layout(&key)
                        .map_or((full.skirt_sources.len(), full.indices.len()), |layout| {
                            (layout.skirt_sources.len(), layout.indices.len())
                        });
                    assert!(GRID * GRID + skirts <= MAX_TILE_VERTICES, "{key:?}");
                    assert!(indices <= MAX_TILE_INDICES, "{key:?}");
                    assert_eq!(indices % 6, 0);
                }
            }
        }
    }

    #[test]
    fn cut_cells_are_left_out_and_their_edges_get_skirts() {
        let tile = key(0, None);
        let origin = tile.origin();
        let cut = Rect {
            min_x: origin.0,
            min_z: origin.1,
            max_x: origin.0 + TILE_CELLS / 2,
            max_z: origin.1 + TILE_CELLS,
        };
        let layout = build_layout(|i, j| cell_included(&[Some(cut)], origin, 1, i, j));
        let side = TILE_CELLS as usize;
        let cells = side / 2 * side;
        let boundary = side / 2 * 2 + 2 * side;
        assert_eq!(layout.indices.len(), (cells + boundary) * 6);
        assert!(!cell_included(&[Some(cut)], origin, 1, 3, 3));
        assert!(cell_included(&[Some(cut)], origin, 1, TILE_CELLS / 2, 3));
        assert!(!cell_included(
            &[Some(cut)],
            origin,
            1,
            TILE_CELLS / 2 - 1,
            3
        ));
    }

    #[test]
    fn coarse_cells_average_their_samples() {
        struct Spiky;
        impl SurfaceSource for Spiky {
            fn sample(&self, x: i32, z: i32) -> SurfaceSample {
                SurfaceSample {
                    height: if (x.div_euclid(2) + z.div_euclid(2)).rem_euclid(2) == 0 {
                        40
                    } else {
                        80
                    },
                    block: 1,
                    data: 0,
                    biome: 1,
                    water_level: None,
                    canopy: None,
                }
            }
        }
        let mesh = build_tile(&Spiky, None, &key(3, None));
        let v = mesh.vertices[GRID * 5 + 5];
        let height = unpack_height(v.grid[2], v.grid[3]);
        assert!((height - 61.0).abs() < 8.0, "{height}");
    }

    #[test]
    fn water_is_flat_and_blue_and_darker_when_deep() {
        let shallow = SurfaceSample {
            height: 60,
            block: 12,
            data: 0,
            biome: 1,
            water_level: Some(62),
            canopy: None,
        };
        let deep = SurfaceSample {
            height: 40,
            ..shallow
        };
        assert_eq!(surface_height(&shallow), surface_height(&deep));
        let (a, b) = (surface_color(None, &shallow), surface_color(None, &deep));
        assert!(a[2] > a[0] && b[2] > b[0]);
        assert!(b[2] < a[2]);
    }

    #[test]
    fn the_sampler_is_called_at_the_vertex_positions() {
        let mesh = build_tile(&Slope, None, &key(0, None));
        let last = mesh.vertices[GRID * GRID - 1];
        let (ox, _) = key(0, None).origin();
        let expected = 60.0 + ((ox + TILE_CELLS) / 8) as f32 + 1.0;
        assert!((unpack_height(last.grid[2], last.grid[3]) - expected).abs() < 0.1);
    }
}
