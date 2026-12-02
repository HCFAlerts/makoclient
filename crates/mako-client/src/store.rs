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
    /// Sold for money through a Stripe payment link that the account server lists (`/v1/store`).
    Buy,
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

    pub fn note(&self) -> String {
        match self.offer {
            Offer::Code => "With a code".into(),
            Offer::Buy => {
                crate::cosmetics::price(self.grant).unwrap_or_else(|| "Coming soon".into())
            }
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

pub const ITEMS: [Item; 6] = [
    cape(
        "Mako Beta cape",
        "The cape of the first Mako players. Found a bug? Report it on GitHub or in our Discord with the steps to see it, and we send you a code for this cape.",
        Offer::Code,
        CapeChoice::MakoBeta,
        "mako_beta",
    ),
    cape(
        "Contributor cape",
        "For people who help build Mako. Get at least 100 commits merged into makoclient/makoclient and you earn a code for this cape.",
        Offer::Code,
        CapeChoice::Contributor,
        "mako_contributor",
    ),
    cape(
        "Sakura cape",
        "Pink blossoms drift down a dark plum cape, in a 4.5 second loop. Only how you look: it never changes the game.",
        Offer::Buy,
        CapeChoice::Sakura,
        "mako_sakura",
    ),
    cape(
        "Storm cape",
        "Rain on a dark sky, and a shark that shows only when the lightning strikes. Only how you look: it never changes the game.",
        Offer::Buy,
        CapeChoice::Storm,
        "mako_storm",
    ),
    cape(
        "Abyss cape",
        "The Mako shark glowing in the deep, with light rising around it. Only how you look: it never changes the game.",
        Offer::Buy,
        CapeChoice::Abyss,
        "mako_abyss",
    ),
    cape(
        "Supporter cape",
        "A gold shark with a shine that sweeps across it. Buying it pays for Mako's servers and development. Only how you look: it never changes the game.",
        Offer::Buy,
        CapeChoice::Supporter,
        "mako_supporter",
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cape_preview_has_pixels() {
        for choice in CapeChoice::ALL.into_iter().skip(1) {
            assert!(cape_back(choice).len() > BACK_W * BACK_H / 2, "{choice:?}");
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
