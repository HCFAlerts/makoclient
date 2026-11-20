#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Meal {
    pub food: i32,
    pub saturation: f32,
}

const fn meal(food: i32, saturation: f32) -> Option<Meal> {
    Some(Meal { food, saturation })
}

pub fn meal_of(item: u16) -> Option<Meal> {
    match item {
        260 => meal(4, 2.4),
        282 => meal(6, 7.2),
        297 => meal(5, 6.0),
        319 | 363 => meal(3, 1.8),
        320 | 364 => meal(8, 12.8),
        322 => meal(4, 9.6),
        349 => meal(2, 0.4),
        350 => meal(5, 6.0),
        357 => meal(2, 0.4),
        360 => meal(2, 1.2),
        365 | 394 => meal(2, 1.2),
        366 => meal(6, 7.2),
        367 => meal(4, 0.8),
        375 => meal(2, 3.2),
        391 => meal(3, 3.6),
        392 => meal(1, 0.6),
        393 => meal(5, 6.0),
        396 => meal(6, 14.4),
        400 => meal(8, 4.8),
        411 => meal(3, 1.8),
        412 => meal(5, 6.0),
        413 => meal(10, 12.0),
        423 => meal(2, 1.2),
        424 => meal(6, 9.6),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn common_foods_match_the_wiki_values() {
        assert_eq!(meal_of(260), meal(4, 2.4));
        assert_eq!(meal_of(297), meal(5, 6.0));
        assert_eq!(meal_of(364), meal(8, 12.8));
        assert_eq!(meal_of(322), meal(4, 9.6));
        assert_eq!(meal_of(392), meal(1, 0.6));
        assert_eq!(meal_of(1), None);
        assert_eq!(meal_of(276), None);
    }

    #[test]
    fn every_edible_item_the_clicker_can_start_eating_has_a_meal() {
        for item in [
            260u16, 282, 297, 319, 320, 322, 349, 350, 357, 360, 363, 364, 365, 366, 367, 375, 391,
            392, 393, 394, 396, 400, 411, 412, 413, 423, 424,
        ] {
            assert!(meal_of(item).is_some(), "item {item}");
        }
    }
}
