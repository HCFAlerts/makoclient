use rustc_hash::FxHashMap;

pub const MAP_SIZE: usize = 128;
pub const MAP_PIXELS: usize = MAP_SIZE * MAP_SIZE;
pub const MAX_MAPS: usize = 1024;

const SHADES: [u32; 4] = [180, 220, 255, 135];

const BASE_COLORS: [[u8; 3]; 36] = [
    [0, 0, 0],
    [127, 178, 56],
    [247, 233, 163],
    [199, 199, 199],
    [255, 0, 0],
    [160, 160, 255],
    [167, 167, 167],
    [0, 124, 0],
    [255, 255, 255],
    [164, 168, 184],
    [151, 109, 77],
    [112, 112, 112],
    [64, 64, 255],
    [143, 119, 72],
    [255, 252, 245],
    [216, 127, 51],
    [178, 76, 216],
    [102, 153, 216],
    [229, 229, 51],
    [127, 204, 25],
    [242, 127, 165],
    [76, 76, 76],
    [153, 153, 153],
    [76, 127, 153],
    [127, 63, 178],
    [51, 76, 178],
    [102, 76, 51],
    [102, 127, 51],
    [153, 51, 51],
    [25, 25, 25],
    [250, 238, 77],
    [92, 219, 213],
    [74, 128, 255],
    [0, 217, 58],
    [129, 86, 49],
    [112, 2, 0],
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MapIcon {
    pub kind: u8,
    pub rotation: u8,
    pub x: i8,
    pub z: i8,
}

impl MapIcon {
    pub fn from_packed(packed: u8, x: i8, z: i8) -> Self {
        Self {
            kind: (packed >> 4) & 15,
            rotation: packed & 15,
            x,
            z,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MapPatch<'a> {
    pub columns: usize,
    pub rows: usize,
    pub x: usize,
    pub z: usize,
    pub data: &'a [u8],
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MapData {
    pub scale: i8,
    pub icons: Vec<MapIcon>,
    colors: Box<[u8; MAP_PIXELS]>,
    pub revision: u32,
    stamp: u64,
}

impl MapData {
    fn new() -> Self {
        Self {
            scale: 0,
            icons: Vec::new(),
            colors: Box::new([0; MAP_PIXELS]),
            revision: 0,
            stamp: 0,
        }
    }

    pub fn colors(&self) -> &[u8; MAP_PIXELS] {
        &self.colors
    }

    pub fn write_rgba(&self, out: &mut [u8]) {
        let (pixels, _) = out.as_chunks_mut::<4>();
        for (index, (&code, pixel)) in self.colors.iter().zip(pixels).enumerate() {
            *pixel = pixel_rgba(code, index);
        }
    }
}

pub fn pixel_rgba(code: u8, index: usize) -> [u8; 4] {
    let base = usize::from(code >> 2);
    if base == 0 || base >= BASE_COLORS.len() {
        let alpha = ((index + index / MAP_SIZE) & 1) as u8 * 8 + 16;
        return [0, 0, 0, alpha];
    }
    let shade = SHADES[usize::from(code & 3)];
    let [r, g, b] = BASE_COLORS[base];
    let scale = |c: u8| (u32::from(c) * shade / 255) as u8;
    [scale(r), scale(g), scale(b), 255]
}

#[derive(Debug, Default)]
pub struct Maps {
    maps: FxHashMap<i32, MapData>,
    clock: u64,
}

impl Maps {
    pub fn get(&self, id: i32) -> Option<&MapData> {
        self.maps.get(&id)
    }

    pub fn clear(&mut self) {
        self.maps.clear();
    }

    pub fn update(
        &mut self,
        id: i32,
        scale: i8,
        icons: impl Iterator<Item = MapIcon>,
        patch: Option<MapPatch<'_>>,
    ) -> bool {
        if !self.maps.contains_key(&id) && self.maps.len() >= MAX_MAPS {
            let oldest = self
                .maps
                .iter()
                .min_by_key(|(_, map)| map.stamp)
                .map(|(&id, _)| id);
            if let Some(oldest) = oldest {
                self.maps.remove(&oldest);
            }
        }
        self.clock += 1;
        let map = self.maps.entry(id).or_insert_with(MapData::new);
        map.stamp = self.clock;
        map.scale = scale;
        map.icons.clear();
        map.icons.extend(icons);
        if let Some(patch) = patch
            && patch.x + patch.columns <= MAP_SIZE
            && patch.z + patch.rows <= MAP_SIZE
            && patch.data.len() >= patch.columns * patch.rows
        {
            for row in 0..patch.rows {
                let from = row * patch.columns;
                let to = (patch.z + row) * MAP_SIZE + patch.x;
                map.colors[to..to + patch.columns]
                    .copy_from_slice(&patch.data[from..from + patch.columns]);
            }
        }
        map.revision = map.revision.wrapping_add(1);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn patch<'a>(x: usize, z: usize, columns: usize, rows: usize, data: &'a [u8]) -> MapPatch<'a> {
        MapPatch {
            columns,
            rows,
            x,
            z,
            data,
        }
    }

    #[test]
    fn a_patch_writes_its_rectangle() {
        let mut maps = Maps::default();
        let data = [1, 2, 3, 4, 5, 6];
        assert!(maps.update(3, 2, std::iter::empty(), Some(patch(10, 20, 3, 2, &data))));
        let map = maps.get(3).unwrap();
        assert_eq!(map.scale, 2);
        assert_eq!(
            map.colors()[20 * MAP_SIZE + 10..20 * MAP_SIZE + 13],
            [1, 2, 3]
        );
        assert_eq!(
            map.colors()[21 * MAP_SIZE + 10..21 * MAP_SIZE + 13],
            [4, 5, 6]
        );
        assert_eq!(map.colors()[20 * MAP_SIZE + 9], 0);
        assert_eq!(map.revision, 1);
    }

    #[test]
    fn out_of_range_or_short_patches_are_ignored() {
        let mut maps = Maps::default();
        let data = [9; 8];
        maps.update(1, 0, std::iter::empty(), Some(patch(126, 0, 4, 2, &data)));
        maps.update(1, 0, std::iter::empty(), Some(patch(0, 127, 4, 2, &data)));
        maps.update(1, 0, std::iter::empty(), Some(patch(0, 0, 4, 4, &data)));
        assert!(maps.get(1).unwrap().colors().iter().all(|&c| c == 0));
    }

    #[test]
    fn icons_are_replaced_and_unpacked() {
        let mut maps = Maps::default();
        let icon = MapIcon::from_packed(0x3a, -5, 7);
        assert_eq!((icon.kind, icon.rotation), (3, 10));
        maps.update(1, 0, [icon, icon].into_iter(), None);
        maps.update(1, 0, [icon].into_iter(), None);
        assert_eq!(maps.get(1).unwrap().icons, vec![icon]);
    }

    #[test]
    fn the_map_count_is_bounded_and_the_oldest_map_goes_first() {
        let mut maps = Maps::default();
        for id in 0..MAX_MAPS as i32 {
            assert!(maps.update(id, 0, std::iter::empty(), None));
        }
        assert!(maps.update(0, 0, std::iter::empty(), None));
        assert!(maps.update(-1, 0, std::iter::empty(), None));
        assert!(maps.get(-1).is_some());
        assert!(maps.get(0).is_some());
        assert!(maps.get(1).is_none());
        assert_eq!(maps.maps.len(), MAX_MAPS);
    }

    #[test]
    fn a_wall_of_maps_keeps_every_picture() {
        let mut maps = Maps::default();
        for id in 0..300 {
            let data = vec![(id % 60) as u8 * 4 + 2; MAP_PIXELS];
            maps.update(
                id,
                0,
                std::iter::empty(),
                Some(patch(0, 0, 128, 128, &data)),
            );
        }
        for id in 0..300 {
            let map = maps.get(id).unwrap();
            assert!(map.colors().iter().all(|&c| c == (id % 60) as u8 * 4 + 2));
        }
    }

    fn scaled(rgb: [u32; 3], shade: u32) -> [u8; 4] {
        [
            (rgb[0] * shade / 255) as u8,
            (rgb[1] * shade / 255) as u8,
            (rgb[2] * shade / 255) as u8,
            255,
        ]
    }

    #[test]
    fn colours_use_the_base_table_and_four_shades() {
        assert_eq!(pixel_rgba(4 | 2, 0), [127, 178, 56, 255]);
        assert_eq!(pixel_rgba(4, 0), scaled([127, 178, 56], 180));
        assert_eq!(pixel_rgba(4 | 3, 0), scaled([127, 178, 56], 135));
        assert_eq!(pixel_rgba(8 | 1, 0), scaled([247, 233, 163], 220));
    }

    #[test]
    fn empty_pixels_form_a_faint_checker() {
        assert_eq!(pixel_rgba(0, 0), [0, 0, 0, 16]);
        assert_eq!(pixel_rgba(0, 1), [0, 0, 0, 24]);
        assert_eq!(pixel_rgba(0, MAP_SIZE), [0, 0, 0, 24]);
        assert_eq!(pixel_rgba(3, 5), [0, 0, 0, 24]);
        assert_eq!(pixel_rgba(255, 0), [0, 0, 0, 16]);
    }
}
