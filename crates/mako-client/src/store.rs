use std::sync::OnceLock;

use crate::cosmetics::CapeChoice;

pub const CAPE_W: usize = 30;
pub const CAPE_H: usize = 48;
const BACK_W: usize = 10;
const BACK_H: usize = 16;
const PIXEL_SPAN: u8 = (CAPE_W / BACK_W) as u8;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Offer {
    Code,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Item {
    pub name: &'static str,
    /// The longer text in the store's side panel.
    pub about: &'static str,
    pub offer: Offer,
    pub cape: Option<CapeChoice>,
    pub grant: &'static str,
}

impl Item {
    pub fn owned(&self) -> bool {
        crate::cosmetics::owned().is_some_and(|owned| owned.has(self.grant))
    }

    pub fn note(&self) -> &'static str {
        match self.offer {
            Offer::Code => "With a code",
        }
    }
}

const fn cape(
    name: &'static str,
    about: &'static str,
    offer: Offer,
    cape: CapeChoice,
    grant: &'static str,
) -> Item {
    Item {
        name,
        about,
        offer,
        cape: Some(cape),
        grant,
    }
}

pub const ITEMS: [Item; 2] = [
    cape(
        "Mako Beta cape",
        "The cape of the first Mako players. Found a bug? Report it on GitHub or in our Discord with the steps to see it, and we send you a code for this cape.",
        Offer::Code,
        CapeChoice::MakoBeta,
        "mako_beta",
    ),
    cape(
        "Contributor cape",
        "For everyone who helps build Mako. When your pull request is merged into Jan1k1/makoclient, you get a code for this cape.",
        Offer::Code,
        CapeChoice::Contributor,
        "mako_contributor",
    ),
];

pub type Pixel = (u8, u8, u8, u32);
type Pixels = Vec<Pixel>;

pub fn cape_back(choice: CapeChoice) -> &'static [Pixel] {
    static PIXELS: OnceLock<Vec<(CapeChoice, Pixels)>> = OnceLock::new();
    PIXELS
        .get_or_init(|| {
            CapeChoice::ALL
                .into_iter()
                .map(|choice| (choice, back_pixels(choice).unwrap_or_default()))
                .collect()
        })
        .iter()
        .find(|(known, _)| *known == choice)
        .map_or(&[], |(_, pixels)| pixels)
}

fn back_pixels(choice: CapeChoice) -> Option<Pixels> {
    if let Some(hd) = choice.hd() {
        return hd_pixels(&mako_assets::decode_png(hd.frames).ok()?);
    }
    let (_, bytes) = choice.texture()?;
    let image = mako_assets::player_cape(bytes).ok()?;
    let mut pixels = Vec::with_capacity(BACK_W * BACK_H);
    for y in 0..BACK_H {
        for x in 0..BACK_W {
            let at = ((y + 1) * image.width as usize + x + 1) * 4;
            let texel = image.rgba.get(at..at + 4)?;
            if texel[3] >= 128 {
                let span = usize::from(PIXEL_SPAN);
                pixels.push((
                    (x * span) as u8,
                    (y * span) as u8,
                    PIXEL_SPAN,
                    rgb_of(texel),
                ));
            }
        }
    }
    Some(pixels)
}

fn rgb_of(texel: &[u8]) -> u32 {
    u32::from(texel[0]) << 16 | u32::from(texel[1]) << 8 | u32::from(texel[2])
}

fn hd_pixels(frames: &mako_assets::Image) -> Option<Pixels> {
    let (front_w, front_h) = mako_render::HD_CAPE_FRONT;
    let (block_w, block_h) = (front_w as usize / CAPE_W, front_h as usize / CAPE_H);
    let width = frames.width as usize;
    if frames.width < front_w || frames.height < front_h || block_w == 0 || block_h == 0 {
        return None;
    }
    let mut pixels = Vec::with_capacity(CAPE_W * CAPE_H);
    for y in 0..CAPE_H {
        for x in 0..CAPE_W {
            let mut sum = [0u32; 4];
            for dy in 0..block_h {
                for dx in 0..block_w {
                    let at = ((y * block_h + dy) * width + x * block_w + dx) * 4;
                    let texel = frames.rgba.get(at..at + 4)?;
                    for (total, &value) in sum.iter_mut().zip(texel) {
                        *total += u32::from(value);
                    }
                }
            }
            let count = (block_w * block_h) as u32;
            let mean = sum.map(|total| (total / count) as u8);
            if mean[3] >= 128 {
                pixels.push((x as u8, y as u8, 1, rgb_of(&mean)));
            }
        }
    }
    Some(pixels)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cape_preview_has_pixels() {
        for choice in CapeChoice::ALL.into_iter().skip(1) {
            assert!(cape_back(choice).len() > CAPE_W * CAPE_H / 2, "{choice:?}");
        }
        assert!(cape_back(CapeChoice::None).is_empty());
    }

    #[test]
    fn every_item_grants_something_the_owned_list_knows() {
        let all = crate::cosmetics::Owned::from_items(ITEMS.iter().map(|item| item.grant));
        assert!(ITEMS.iter().all(|item| all.has(item.grant)));
    }

    #[test]
    fn every_item_has_a_note_and_a_matching_cape() {
        for item in ITEMS {
            assert!(!item.note().is_empty());
            if let Some(cape) = item.cape {
                assert_eq!(cape.item(), Some(item.grant));
            }
        }
        for choice in CapeChoice::ALL.into_iter().skip(1) {
            assert_eq!(
                ITEMS
                    .iter()
                    .filter(|item| item.cape == Some(choice))
                    .count(),
                1
            );
        }
    }
}
