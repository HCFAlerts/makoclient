pub const SHOP: &str = "https://makoclient.com";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Item {
    pub name: &'static str,
    pub detail: &'static str,
    pub price: &'static str,
    pub page: &'static str,
}

pub const ITEMS: [Item; 2] = [
    Item {
        name: "Beta access",
        detail: "Play Mako Client before the public release.",
        price: "15 USD",
        page: "beta",
    },
    Item {
        name: "Mako Beta cape",
        detail: "Comes with beta access.",
        price: "With beta",
        page: "beta",
    },
];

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
    fn every_item_points_to_a_shop_page() {
        assert!(
            ITEMS
                .iter()
                .all(|item| !item.page.is_empty() && !item.price.is_empty())
        );
    }
}
