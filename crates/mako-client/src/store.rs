use std::sync::OnceLock;

use crate::cosmetics::CapeChoice;

pub const CAPE_W: usize = 10;
pub const CAPE_H: usize = 16;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Offer {
    Reward(&'static str),
    Code,
    Soon,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Item {
    pub name: &'static str,
    pub detail: &'static str,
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
            Offer::Reward(note) => note,
            Offer::Code => "With a code",
            Offer::Soon => "Soon",
        }
    }
}

const fn cape(
    name: &'static str,
    detail: &'static str,
    offer: Offer,
    cape: CapeChoice,
    grant: &'static str,
) -> Item {
    Item {
        name,
        detail,
        offer,
        cape: Some(cape),
        grant,
    }
}

pub const ITEMS: [Item; 6] = [
    cape(
        "Mako Beta cape",
        "For the first beta players.",
        Offer::Reward("Beta players"),
        CapeChoice::MakoBeta,
        "mako_beta",
    ),
    cape(
        "Invited cape",
        "For players a friend invited.",
        Offer::Code,
        CapeChoice::Invited,
        "mako_invited",
    ),
    cape(
        "Abyss cape",
        "A light in the deep.",
        Offer::Soon,
        CapeChoice::Abyss,
        "mako_abyss",
    ),
    cape(
        "Koi cape",
        "Swims upstream.",
        Offer::Soon,
        CapeChoice::Koi,
        "mako_koi",
    ),
    cape(
        "Storm cape",
        "Thunder over open water.",
        Offer::Soon,
        CapeChoice::Storm,
        "mako_storm",
    ),
    cape(
        "Sunset cape",
        "The last light of the day.",
        Offer::Soon,
        CapeChoice::Sunset,
        "mako_sunset",
    ),
];

type Pixels = Vec<(u8, u8, u32)>;

pub fn cape_back(choice: CapeChoice) -> &'static [(u8, u8, u32)] {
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
    let (_, bytes) = choice.texture()?;
    let image = mako_assets::player_cape(bytes).ok()?;
    let mut pixels = Vec::with_capacity(CAPE_W * CAPE_H);
    for y in 0..CAPE_H {
        for x in 0..CAPE_W {
            let at = ((y + 1) * image.width as usize + x + 1) * 4;
            let texel = image.rgba.get(at..at + 4)?;
            if texel[3] >= 128 {
                let color =
                    u32::from(texel[0]) << 16 | u32::from(texel[1]) << 8 | u32::from(texel[2]);
                pixels.push((x as u8, y as u8, color));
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
