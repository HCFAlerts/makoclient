use std::collections::{HashMap, HashSet};

use mako_assets::{BANNER_CELL, BANNER_SLOTS, Image, TileSheet};
use mako_protocol::nbt::{Nbt, read_root};
use mako_render::tile_mesh::{dye_color, pattern_file};
use mako_world::{BannerLook, ItemStack};

const MAX_LAYERS: usize = 16;
const BASE_MASK: &str = "base";
const MASK_THRESHOLD: u8 = 128;
const MASK_ALPHA_MIN: u8 = 26;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct BannerSpec {
    base: u8,
    layers: Vec<(&'static str, u8)>,
}

impl BannerSpec {
    pub fn from_stack(stack: &ItemStack) -> Option<Self> {
        let mut raw = stack.raw_tag.as_deref()?;
        let nbt = read_root(&mut raw).ok().flatten()?;
        let tag = nbt.get("BlockEntityTag")?;
        let list = tag.get("Patterns").and_then(Nbt::as_list)?;
        let layers: Vec<(&'static str, u8)> = list
            .iter()
            .filter_map(|entry| {
                let file = pattern_file(entry.str("Pattern")?)?;
                let color = u8::try_from(entry.int("Color")? & 15).ok()?;
                Some((file, color))
            })
            .take(MAX_LAYERS)
            .collect();
        if layers.is_empty() {
            return None;
        }
        let base = tag
            .int("Base")
            .map_or((stack.damage & 15) as u8, |base| (base & 15) as u8);
        Some(Self { base, layers })
    }

    pub fn from_look(look: &BannerLook) -> Option<Self> {
        let layers: Vec<(&'static str, u8)> = (0..usize::from(look.count))
            .filter_map(|index| {
                let file = pattern_file(look.layer_code(index)?)?;
                Some((file, look.layer_color(index)))
            })
            .collect();
        if layers.is_empty() {
            return None;
        }
        Some(Self {
            base: look.base,
            layers,
        })
    }

    pub fn key(&self) -> u64 {
        let mut hash = 0xcbf2_9ce4_8422_2325u64;
        let mut feed = |byte: u8| {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(0x100_0000_01b3);
        };
        feed(self.base);
        for (file, color) in &self.layers {
            file.bytes().for_each(&mut feed);
            feed(*color);
        }
        hash
    }

    pub fn compose(&self, sheet: &TileSheet) -> Option<Image> {
        let cell = BANNER_CELL as usize;
        let base = sheet.rect("banner_base")?;
        let mut out = vec![0u8; cell * cell * 4];
        let copy_rows = base.height.min(BANNER_CELL) as usize;
        let copy_cols = base.width.min(BANNER_CELL) as usize;
        for y in 0..copy_rows {
            for x in 0..copy_cols {
                let src =
                    (((base.y as usize + y) * sheet.image.width as usize) + base.x as usize + x)
                        * 4;
                let dst = (y * cell + x) * 4;
                out[dst..dst + 4].copy_from_slice(sheet.image.rgba.get(src..src + 4)?);
            }
        }
        let layers = std::iter::once((BASE_MASK, self.base)).chain(self.layers.iter().copied());
        for (file, color) in layers {
            let Some(mask) = sheet.rect(&format!("banner/{file}")) else {
                continue;
            };
            let [r, g, b] = dye_color(color);
            let paint = [(r * 255.0) as u8, (g * 255.0) as u8, (b * 255.0) as u8, 255];
            for y in 0..mask.height.min(BANNER_CELL) as usize {
                for x in 0..mask.width.min(BANNER_CELL) as usize {
                    let src = (((mask.y as usize + y) * sheet.image.width as usize)
                        + mask.x as usize
                        + x)
                        * 4;
                    let Some(texel) = sheet.image.rgba.get(src..src + 4) else {
                        continue;
                    };
                    if texel[0] >= MASK_THRESHOLD && texel[3] >= MASK_ALPHA_MIN {
                        let dst = (y * cell + x) * 4;
                        out[dst..dst + 4].copy_from_slice(&paint);
                    }
                }
            }
        }
        Some(Image {
            width: BANNER_CELL,
            height: BANNER_CELL,
            rgba: out,
        })
    }
}

#[derive(Debug, Default)]
pub struct BannerSlots {
    ready: HashMap<u64, usize>,
    owner: HashMap<usize, u64>,
    queued: HashSet<u64>,
    failed: HashSet<u64>,
    pending: Vec<(u64, BannerSpec)>,
    next: usize,
}

impl BannerSlots {
    pub fn lookup(&mut self, spec: &BannerSpec) -> Option<usize> {
        let key = spec.key();
        if let Some(slot) = self.ready.get(&key) {
            return Some(*slot);
        }
        if !self.failed.contains(&key) && self.queued.insert(key) {
            self.pending.push((key, spec.clone()));
        }
        None
    }

    pub fn take_pending(&mut self) -> Vec<(u64, BannerSpec)> {
        std::mem::take(&mut self.pending)
    }

    pub fn claim(&mut self, key: u64) -> usize {
        let slot = self.next % BANNER_SLOTS;
        self.next += 1;
        if let Some(old) = self.owner.remove(&slot) {
            self.ready.remove(&old);
        }
        self.owner.insert(slot, key);
        slot
    }

    pub fn finish(&mut self, key: u64, slot: usize, uploaded: bool) {
        self.queued.remove(&key);
        if uploaded {
            self.ready.insert(key, slot);
        } else {
            self.owner.remove(&slot);
            self.failed.insert(key);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mako_assets::SheetRect;
    use mako_protocol::nbt::write_root;

    fn tagged(patterns: &[(&str, i32)], base: Option<i32>) -> ItemStack {
        let entries: Vec<Nbt> = patterns
            .iter()
            .map(|(code, color)| {
                Nbt::Compound(vec![
                    ("Pattern".into(), Nbt::String((*code).into())),
                    ("Color".into(), Nbt::Int(*color)),
                ])
            })
            .collect();
        let mut tag = vec![("Patterns".to_string(), Nbt::List(entries))];
        if let Some(base) = base {
            tag.push(("Base".into(), Nbt::Int(base)));
        }
        let root = Nbt::Compound(vec![("BlockEntityTag".into(), Nbt::Compound(tag))]);
        let mut raw = Vec::new();
        write_root(&mut raw, Some(&root));
        let mut stack = ItemStack::new(425, 1, 4);
        stack.raw_tag = Some(raw.into());
        stack
    }

    #[test]
    fn plain_banners_have_no_spec() {
        assert!(BannerSpec::from_stack(&ItemStack::new(425, 1, 4)).is_none());
        assert!(BannerSpec::from_stack(&tagged(&[], None)).is_none());
    }

    #[test]
    fn spec_reads_patterns_and_the_base() {
        let spec = BannerSpec::from_stack(&tagged(&[("bs", 1), ("zz", 2), ("cr", 7)], Some(9)))
            .expect("patterns");
        assert_eq!(spec.base, 9);
        assert_eq!(spec.layers.len(), 2);
        let spec = BannerSpec::from_stack(&tagged(&[("bs", 1)], None)).expect("patterns");
        assert_eq!(spec.base, 4);
    }

    #[test]
    fn a_worn_banner_gives_the_same_spec_as_the_stack() {
        let stack = tagged(&[("bs", 1), ("zz", 2), ("cr", 7)], Some(9));
        let look = mako_world::Worn::from_stack(&stack).banner.expect("look");
        assert_eq!(BannerSpec::from_look(&look), BannerSpec::from_stack(&stack));
    }

    #[test]
    fn keys_differ_by_pattern_and_colour() {
        let a = BannerSpec::from_stack(&tagged(&[("bs", 1)], None)).unwrap();
        let b = BannerSpec::from_stack(&tagged(&[("bs", 2)], None)).unwrap();
        let c = BannerSpec::from_stack(&tagged(&[("ts", 1)], None)).unwrap();
        assert_ne!(a.key(), b.key());
        assert_ne!(a.key(), c.key());
        assert_eq!(a.key(), a.clone().key());
    }

    fn sheet() -> TileSheet {
        let mut image = Image {
            width: 8,
            height: 4,
            rgba: vec![0; 8 * 4 * 4],
        };
        for i in 0..4 * 4 {
            image.rgba[i * 4..i * 4 + 4].copy_from_slice(&[10, 10, 10, 255]);
        }
        let mut rects = HashMap::new();
        rects.insert(
            "banner_base".to_string(),
            SheetRect {
                x: 0,
                y: 0,
                width: 4,
                height: 4,
            },
        );
        rects.insert(
            "banner/base".to_string(),
            SheetRect {
                x: 4,
                y: 0,
                width: 4,
                height: 4,
            },
        );
        for y in 0..4 {
            for x in 4..8 {
                let at = (y * 8 + x) * 4;
                image.rgba[at..at + 4].copy_from_slice(&[255, 255, 255, 255]);
            }
        }
        TileSheet {
            image,
            rects,
            font_widths: [0; 128],
        }
    }

    #[test]
    fn compose_paints_the_base_colour_through_the_mask() {
        let spec = BannerSpec {
            base: 1,
            layers: vec![("nonexistent", 2)],
        };
        let out = spec.compose(&sheet()).expect("image");
        assert_eq!((out.width, out.height), (BANNER_CELL, BANNER_CELL));
        let [r, g, b] = dye_color(1);
        assert_eq!(
            out.rgba[0..4],
            [(r * 255.0) as u8, (g * 255.0) as u8, (b * 255.0) as u8, 255]
        );
        let outside = (10 * BANNER_CELL as usize + 10) * 4;
        assert_eq!(out.rgba[outside + 3], 0);
    }

    #[test]
    fn slots_queue_once_and_recycle_round_robin() {
        let mut slots = BannerSlots::default();
        let spec = BannerSpec::from_stack(&tagged(&[("bs", 1)], None)).unwrap();
        assert!(slots.lookup(&spec).is_none());
        assert!(slots.lookup(&spec).is_none());
        let pending = slots.take_pending();
        assert_eq!(pending.len(), 1);
        let slot = slots.claim(pending[0].0);
        slots.finish(pending[0].0, slot, true);
        assert_eq!(slots.lookup(&spec), Some(slot));
        for i in 0..BANNER_SLOTS as u64 {
            let s = slots.claim(1000 + i);
            slots.finish(1000 + i, s, true);
        }
        assert!(slots.lookup(&spec).is_none());
    }

    #[test]
    fn failed_uploads_are_not_requeued() {
        let mut slots = BannerSlots::default();
        let spec = BannerSpec::from_stack(&tagged(&[("bs", 1)], None)).unwrap();
        slots.lookup(&spec);
        let key = slots.take_pending()[0].0;
        let slot = slots.claim(key);
        slots.finish(key, slot, false);
        assert!(slots.lookup(&spec).is_none());
        assert!(slots.take_pending().is_empty());
    }
}
