use std::sync::OnceLock;

pub const SHOP: &str = "https://makoclient.com";
pub const CAPE_W: usize = 10;
pub const CAPE_H: usize = 16;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Preview {
    Beta,
    Cape,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Item {
    pub name: &'static str,
    pub detail: &'static str,
    pub price: &'static str,
    pub page: &'static str,
    pub preview: Preview,
    pub grant: &'static str,
}

impl Item {
    pub fn owned(&self) -> bool {
        crate::cosmetics::owned().is_some_and(|owned| owned.has(self.grant))
    }
}

pub const ITEMS: [Item; 2] = [
    Item {
        name: "Beta access",
        detail: "Play Mako Client before the public release.",
        price: "15 USD",
        page: "beta",
        preview: Preview::Beta,
        grant: crate::cosmetics::BETA,
    },
    Item {
        name: "Mako Beta cape",
        detail: "Comes with beta access.",
        price: "With beta",
        page: "beta",
        preview: Preview::Cape,
        grant: "mako_beta",
    },
];

pub fn cape_back() -> &'static [(u8, u8, u32)] {
    static PIXELS: OnceLock<Vec<(u8, u8, u32)>> = OnceLock::new();
    PIXELS.get_or_init(|| {
        let Some((_, bytes)) = crate::cosmetics::CapeChoice::MakoBeta.texture() else {
            return Vec::new();
        };
        let Ok(image) = mako_assets::player_cape(bytes) else {
            return Vec::new();
        };
        let mut pixels = Vec::with_capacity(CAPE_W * CAPE_H);
        for y in 0..CAPE_H {
            for x in 0..CAPE_W {
                let at = ((y + 1) * image.width as usize + x + 1) * 4;
                let Some(texel) = image.rgba.get(at..at + 4) else {
                    continue;
                };
                if texel[3] >= 128 {
                    let color =
                        u32::from(texel[0]) << 16 | u32::from(texel[1]) << 8 | u32::from(texel[2]);
                    pixels.push((x as u8, y as u8, color));
                }
            }
        }
        pixels
    })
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
        assert!(cape_back().len() > CAPE_W * CAPE_H / 2);
    }

    #[test]
    fn every_item_grants_something_the_owned_list_knows() {
        let all = crate::cosmetics::Owned::from_items(ITEMS.iter().map(|item| item.grant));
        assert!(ITEMS.iter().all(|item| all.has(item.grant)));
    }

    #[test]
    fn every_item_points_to_a_shop_page() {
        assert!(
            ITEMS
                .iter()
                .all(|item| !item.page.is_empty() && !item.price.is_empty())
        );
    }
}
