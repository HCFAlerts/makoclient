use std::sync::OnceLock;

use crate::cosmetics::CapeChoice;

pub const SHOP: &str = "https://makoclient.com";
pub const CAPE_W: usize = 10;
pub const CAPE_H: usize = 16;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Offer {
    Buy(&'static str),
    Code,
    Soon,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Item {
    pub name: &'static str,
    pub detail: &'static str,
    pub offer: Offer,
    pub page: &'static str,
    pub cape: Option<CapeChoice>,
    pub grant: &'static str,
}

impl Item {
    pub fn owned(&self) -> bool {
        crate::cosmetics::owned().is_some_and(|owned| owned.has(self.grant))
    }

    pub fn buyable(&self) -> Option<&'static str> {
        (matches!(self.offer, Offer::Buy(_)) && !self.owned()).then_some(self.page)
    }

    pub fn note(&self) -> &'static str {
        match self.offer {
            Offer::Buy(price) => price,
            Offer::Code => "With a code",
            Offer::Soon => "Soon",
        }
    }
}

const fn cape(
    name: &'static str,
    detail: &'static str,
    offer: Offer,
    page: &'static str,
    cape: CapeChoice,
    grant: &'static str,
) -> Item {
    Item {
        name,
        detail,
        offer,
        page,
        cape: Some(cape),
        grant,
    }
}

pub const ITEMS: [Item; 7] = [
    Item {
        name: "Beta access",
        detail: "Play before the public release.",
        offer: Offer::Buy("15 USD"),
        page: "beta",
        cape: None,
        grant: crate::cosmetics::BETA,
    },
    cape(
        "Mako Beta cape",
        "Comes with beta access.",
        Offer::Buy("With beta"),
        "beta",
        CapeChoice::MakoBeta,
        "mako_beta",
    ),
    cape(
        "Invited cape",
        "For players a friend invited.",
        Offer::Code,
        "",
        CapeChoice::Invited,
        "mako_invited",
    ),
    cape(
        "Abyss cape",
        "A light in the deep.",
        Offer::Soon,
        "",
        CapeChoice::Abyss,
        "mako_abyss",
    ),
    cape(
        "Koi cape",
        "Swims upstream.",
        Offer::Soon,
        "",
        CapeChoice::Koi,
        "mako_koi",
    ),
    cape(
        "Storm cape",
        "Thunder over open water.",
        Offer::Soon,
        "",
        CapeChoice::Storm,
        "mako_storm",
    ),
    cape(
        "Sunset cape",
        "The last light of the day.",
        Offer::Soon,
        "",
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

pub fn checkout_url(page: &str, player: &str) -> String {
    let name: String = player
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '_')
        .take(16)
        .collect();
    if name.is_empty() {
        format!("{SHOP}/{page}.html")
    } else {
        format!("{SHOP}/{page}.html#name={name}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_checkout_link_carries_only_a_valid_player_name() {
        assert_eq!(
            checkout_url("beta", "Steve_01"),
            "https://makoclient.com/beta.html#name=Steve_01"
        );
        assert_eq!(
            checkout_url("beta", "a b&c=d#e"),
            "https://makoclient.com/beta.html#name=abcde"
        );
        assert_eq!(
            checkout_url("beta", "x".repeat(40).as_str()),
            format!("https://makoclient.com/beta.html#name={}", "x".repeat(16))
        );
        assert_eq!(
            checkout_url("beta", "&&"),
            "https://makoclient.com/beta.html"
        );
    }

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
    fn only_items_with_a_price_open_the_shop() {
        for item in ITEMS {
            let sold = matches!(item.offer, Offer::Buy(_));
            assert_eq!(!item.page.is_empty(), sold, "{}", item.name);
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
