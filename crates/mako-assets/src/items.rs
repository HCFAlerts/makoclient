use std::collections::HashMap;

use crate::{
    GUI_ATLAS_SIZE, ITEM_SHEET_TILES, ITEM_SHEET_X, ITEM_SHEET_Y, ITEM_TILE, Result, VersionJar,
    decode_png,
};

const ITEM_DIR: &str = "assets/minecraft/textures/items/";
const BLOCK_DIR: &str = "assets/minecraft/textures/blocks/";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ItemTexture {
    pub x: u32,
    pub y: u32,
}

#[derive(Debug, Clone, Default)]
pub struct ItemSheet {
    items: HashMap<String, ItemTexture>,
    blocks: HashMap<String, ItemTexture>,
}

impl ItemSheet {
    pub fn item(&self, name: &str) -> Option<ItemTexture> {
        self.items.get(name).copied()
    }

    pub fn block(&self, name: &str) -> Option<ItemTexture> {
        self.blocks.get(name).copied()
    }

    pub fn len(&self) -> usize {
        self.items.len() + self.blocks.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty() && self.blocks.is_empty()
    }
}

impl VersionJar {
    /// Copies the named item and block textures into the item area of the GUI atlas as
    /// 16 by 16 tiles. Animated strips and high resolution packs are reduced to their first
    /// frame at 16 by 16. Missing textures are skipped.
    pub fn paste_item_textures(
        &mut self,
        atlas: &mut [u8],
        items: &[&str],
        blocks: &[&str],
    ) -> Result<ItemSheet> {
        let mut sheet = ItemSheet::default();
        let mut next = 0u32;
        let wanted = items
            .iter()
            .map(|n| (ITEM_DIR, *n, true))
            .chain(blocks.iter().map(|n| (BLOCK_DIR, *n, false)));
        for (dir, name, is_item) in wanted {
            if next >= ITEM_SHEET_TILES * ITEM_SHEET_TILES {
                log::warn!("item sheet is full, {name} is not drawn");
                break;
            }
            let path = format!("{dir}{name}.png");
            let image = match self.read(&path).and_then(|b| decode_png(&b)) {
                Ok(image) => image,
                Err(error) => {
                    log::warn!("skipping item texture {path}: {error}");
                    continue;
                }
            };
            if image.width < ITEM_TILE || image.width % ITEM_TILE != 0 || image.height < image.width
            {
                log::warn!("skipping item texture {path}: unexpected size");
                continue;
            }
            let step = image.width / ITEM_TILE;
            let origin = (
                ITEM_SHEET_X + (next % ITEM_SHEET_TILES) * ITEM_TILE,
                ITEM_SHEET_Y + (next / ITEM_SHEET_TILES) * ITEM_TILE,
            );
            for y in 0..ITEM_TILE {
                for x in 0..ITEM_TILE {
                    let src = (((y * step) * image.width + x * step) * 4) as usize;
                    let dst = (((origin.1 + y) * GUI_ATLAS_SIZE + origin.0 + x) * 4) as usize;
                    if let (Some(from), Some(to)) =
                        (image.rgba.get(src..src + 4), atlas.get_mut(dst..dst + 4))
                    {
                        to.copy_from_slice(from);
                    }
                }
            }
            let tile = ItemTexture {
                x: origin.0,
                y: origin.1,
            };
            let target = if is_item {
                &mut sheet.items
            } else {
                &mut sheet.blocks
            };
            target.insert(name.to_string(), tile);
            next += 1;
        }
        Ok(sheet)
    }
}
