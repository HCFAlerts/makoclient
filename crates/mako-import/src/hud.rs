use mako_mods::Placement;

const WIDTH: f32 = 480.0;
const HEIGHT: f32 = 270.0;

fn anchor_fraction(name: &str) -> Option<(f32, f32)> {
    let key: String = name
        .chars()
        .filter(|c| !matches!(c, '_' | '-' | ' '))
        .flat_map(char::to_lowercase)
        .collect();
    Some(match key.as_str() {
        "topleft" => (0.0, 0.0),
        "topcenter" => (0.5, 0.0),
        "topright" => (1.0, 0.0),
        "middleleft" => (0.0, 0.5),
        "middlecenter" | "center" => (0.5, 0.5),
        "middleright" => (1.0, 0.5),
        "bottomleft" => (0.0, 1.0),
        "bottomcenter" => (0.5, 1.0),
        "bottomright" => (1.0, 1.0),
        _ => return None,
    })
}

pub(crate) fn placement(anchor: &str, x: f32, y: f32, scale: Option<f32>) -> Option<Placement> {
    let (anchor_x, anchor_y) = anchor_fraction(anchor)?;
    let scale = scale.filter(|s| s.is_finite() && *s > 0.0).unwrap_or(1.0);
    Some(
        Placement {
            x: (anchor_x * WIDTH + x) / WIDTH,
            y: (anchor_y * HEIGHT + y) / HEIGHT,
            scale,
        }
        .clamped(),
    )
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn near(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-5
    }

    #[test]
    fn offsets_are_added_to_the_anchor_and_divided_by_the_screen() {
        let p = placement("topLeft", 70.0, 46.0, None).unwrap();
        assert!(near(p.x, 70.0 / 480.0) && near(p.y, 46.0 / 270.0) && p.scale == 1.0);
        let p = placement("bottom_right", -10.0, -20.0, Some(1.5)).unwrap();
        assert!(near(p.x, 470.0 / 480.0) && near(p.y, 250.0 / 270.0) && p.scale == 1.5);
    }

    #[test]
    fn both_spellings_give_the_same_anchor() {
        for (camel, snake) in [
            ("topLeft", "top_left"),
            ("topCenter", "top_center"),
            ("middleRight", "middle_right"),
            ("middleCenter", "middle_center"),
            ("bottomLeft", "bottom_left"),
        ] {
            assert_eq!(anchor_fraction(camel), anchor_fraction(snake), "{camel}");
            assert!(anchor_fraction(camel).is_some());
        }
        assert_eq!(anchor_fraction("nowhere"), None);
    }

    #[test]
    fn out_of_range_results_are_clamped() {
        let p = placement("topLeft", 9999.0, -50.0, Some(40.0)).unwrap();
        assert_eq!((p.x, p.y, p.scale), (1.0, 0.0, Placement::MAX_SCALE));
        assert!(placement("bad", 0.0, 0.0, None).is_none());
    }
}
