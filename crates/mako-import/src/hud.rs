use mako_mods::Placement;

const MARGIN: f32 = 2.0;
const WINDOW: (u32, u32) = (1920, 1080);
const MIN_SCALED: (u32, u32) = (320, 240);
const AUTO_SCALE_LIMIT: u32 = 4;
const TEXT_BOX: (f32, f32) = (54.0, 14.0);

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Screen {
    pub width: f32,
    pub height: f32,
}

impl Screen {
    pub(crate) fn for_gui_scale(setting: u8) -> Self {
        let limit = match setting {
            0 => AUTO_SCALE_LIMIT,
            n => u32::from(n),
        };
        let mut scale = 1;
        while scale < limit
            && WINDOW.0 / (scale + 1) >= MIN_SCALED.0
            && WINDOW.1 / (scale + 1) >= MIN_SCALED.1
        {
            scale += 1;
        }
        Self {
            width: (WINDOW.0 / scale) as f32,
            height: (WINDOW.1 / scale) as f32,
        }
    }
}

impl Default for Screen {
    fn default() -> Self {
        Self::for_gui_scale(0)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Spot {
    pub anchor: String,
    pub x: f32,
    pub y: f32,
}

impl Spot {
    pub(crate) fn new(anchor: &str, x: f32, y: f32) -> Self {
        Self {
            anchor: anchor.to_string(),
            x,
            y,
        }
    }

    pub(crate) fn stacked_below(&self) -> Self {
        Self {
            y: self.y
                + if anchors_bottom(&self.anchor) {
                    -TEXT_BOX.1
                } else {
                    TEXT_BOX.1
                },
            ..self.clone()
        }
    }
}

struct Anchor {
    point: (f32, f32),
    edge: (f32, f32),
}

const fn anchor(point: (f32, f32), edge: (f32, f32)) -> Anchor {
    Anchor { point, edge }
}

fn anchor_of(name: &str) -> Option<Anchor> {
    let key: String = name
        .chars()
        .filter(|c| !matches!(c, '_' | '-' | ' '))
        .flat_map(char::to_lowercase)
        .collect();
    Some(match key.as_str() {
        "topleft" => anchor((0.0, 0.0), (0.0, 0.0)),
        "topcenter" => anchor((0.5, 0.0), (0.5, 0.0)),
        "topright" => anchor((1.0, 0.0), (1.0, 0.0)),
        "middleleft" => anchor((0.0, 0.5), (0.0, 0.5)),
        "middlecenter" | "center" => anchor((0.5, 0.5), (0.5, 0.5)),
        "middleright" => anchor((1.0, 0.5), (1.0, 0.5)),
        "bottomleft" => anchor((0.0, 1.0), (0.0, 1.0)),
        "bottomcenter" => anchor((0.5, 1.0), (0.5, 1.0)),
        "bottomright" => anchor((1.0, 1.0), (1.0, 1.0)),
        "bottomcenterleft" => anchor((0.5, 1.0), (1.0, 1.0)),
        "bottomcenterright" => anchor((0.5, 1.0), (0.0, 1.0)),
        _ => return None,
    })
}

pub(crate) fn anchors_bottom(name: &str) -> bool {
    anchor_of(name).is_some_and(|anchor| anchor.edge.1 > 0.5)
}

pub(crate) fn size_of(id: &str) -> (f32, f32) {
    match id {
        mako_mods::KEYSTROKES => (64.0, 88.0),
        mako_mods::ARMOR_STATUS => (46.0, 90.0),
        mako_mods::POTION_STATUS => (80.0, 40.0),
        mako_mods::COORDINATES => (86.0, 36.0),
        mako_mods::DIRECTION => (30.0, 14.0),
        mako_mods::SERVER_ADDRESS => (90.0, 14.0),
        mako_mods::ITEM_COUNTER => (34.0, 18.0),
        _ => TEXT_BOX,
    }
}

fn effective_scale(scale: Option<f32>) -> f32 {
    scale
        .filter(|s| s.is_finite() && *s > 0.0)
        .unwrap_or(1.0)
        .clamp(Placement::MIN_SCALE, Placement::MAX_SCALE)
}

pub(crate) fn top_left(
    spot: &Spot,
    size: (f32, f32),
    screen: Screen,
    scale: Option<f32>,
) -> Option<(f32, f32)> {
    let anchor = anchor_of(&spot.anchor)?;
    let scale = effective_scale(scale);
    let width = size.0 * scale;
    let height = size.1 * scale;
    Some((
        anchor.point.0 * screen.width + spot.x - anchor.edge.0 * width,
        anchor.point.1 * screen.height + spot.y - anchor.edge.1 * height,
    ))
}

pub(crate) fn placement_at(
    top_left: (f32, f32),
    size: (f32, f32),
    screen: Screen,
    scale: Option<f32>,
) -> Placement {
    let scale = effective_scale(scale);
    let room_x = (screen.width - size.0 * scale - 2.0 * MARGIN).max(0.0);
    let room_y = (screen.height - size.1 * scale - 2.0 * MARGIN).max(0.0);
    let fraction = |v: f32, room: f32| {
        if room > 0.0 { (v - MARGIN) / room } else { 0.0 }
    };
    Placement {
        x: fraction(top_left.0, room_x),
        y: fraction(top_left.1, room_y),
        scale,
    }
    .clamped()
}

pub(crate) fn placement(
    id: &str,
    spot: &Spot,
    scale: Option<f32>,
    screen: Screen,
) -> Option<Placement> {
    let size = size_of(id);
    let corner = top_left(spot, size, screen, scale)?;
    Some(placement_at(corner, size, screen, scale))
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    const SIZE: (f32, f32) = (60.0, 14.0);
    const SCREEN: Screen = Screen {
        width: 480.0,
        height: 270.0,
    };

    fn near(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-4
    }

    fn rect_of(p: Placement, size: (f32, f32)) -> (f32, f32) {
        let room_x = SCREEN.width - size.0 * p.scale - 2.0 * MARGIN;
        let room_y = SCREEN.height - size.1 * p.scale - 2.0 * MARGIN;
        (MARGIN + p.x * room_x, MARGIN + p.y * room_y)
    }

    fn landing(anchor: &str, x: f32, y: f32, scale: Option<f32>) -> (f32, f32) {
        let spot = Spot::new(anchor, x, y);
        let corner = top_left(&spot, SIZE, SCREEN, scale).unwrap();
        let p = placement_at(corner, SIZE, SCREEN, scale);
        rect_of(p, (SIZE.0, SIZE.1))
    }

    #[test]
    fn gui_scale_gives_the_same_screen_as_the_client() {
        let size = |s| {
            let screen = Screen::for_gui_scale(s);
            (screen.width, screen.height)
        };
        assert_eq!(size(0), (480.0, 270.0));
        assert_eq!(size(1), (1920.0, 1080.0));
        assert_eq!(size(2), (960.0, 540.0));
        assert_eq!(size(3), (640.0, 360.0));
        assert_eq!(Screen::default(), Screen::for_gui_scale(0));
    }

    #[test]
    fn top_anchors_keep_the_offset_from_the_top_edge() {
        let (x, y) = landing("topLeft", 70.0, 46.0, None);
        assert!(near(x, 70.0) && near(y, 46.0));
        let (x, y) = landing("topCenter", 20.0, 19.0, None);
        assert!(near(x, 240.0 + 20.0 - 30.0) && near(y, 19.0));
        let (x, y) = landing("topRight", -28.0, 15.0, None);
        assert!(near(x + SIZE.0, 480.0 - 28.0) && near(y, 15.0));
    }

    #[test]
    fn middle_anchors_center_the_element_on_the_middle() {
        let (x, y) = landing("middleLeft", 10.0, -27.0, None);
        assert!(near(x, 10.0) && near(y + SIZE.1 / 2.0, 135.0 - 27.0));
        let (x, y) = landing("middleCenter", 0.0, 0.0, None);
        assert!(near(x + SIZE.0 / 2.0, 240.0) && near(y + SIZE.1 / 2.0, 135.0));
        let (x, y) = landing("middleRight", -10.0, 12.0, None);
        assert!(near(x + SIZE.0, 470.0) && near(y + SIZE.1 / 2.0, 147.0));
    }

    #[test]
    fn bottom_anchors_keep_the_offset_from_the_bottom_edge() {
        let (x, y) = landing("bottomLeft", 10.0, -15.0, None);
        assert!(near(x, 10.0) && near(y + SIZE.1, 255.0));
        let (x, y) = landing("bottom_center", 0.0, -40.0, None);
        assert!(near(x + SIZE.0 / 2.0, 240.0) && near(y + SIZE.1, 230.0));
        let (x, y) = landing("bottomRight", -10.0, -15.0, None);
        assert!(near(x + SIZE.0, 470.0) && near(y + SIZE.1, 255.0));
    }

    #[test]
    fn bottom_center_sides_hang_off_the_center_line() {
        let (x, y) = landing("bottomCenterLeft", -124.0, -10.0, None);
        assert!(near(x + SIZE.0, 240.0 - 124.0) && near(y + SIZE.1, 260.0));
        let (x, _) = landing("bottomCenterRight", 124.0, -10.0, None);
        assert!(near(x, 240.0 + 124.0));
    }

    #[test]
    fn scale_grows_the_element_around_its_anchored_edge() {
        let (x, y) = landing("topRight", -10.0, 10.0, Some(2.0));
        assert!(near(x + SIZE.0 * 2.0, 470.0) && near(y, 10.0));
        let (x, y) = landing("bottomLeft", 4.0, -4.0, Some(0.5));
        assert!(near(x, 4.0) && near(y + SIZE.1 * 0.5, 266.0));
        let spot = Spot::new("topLeft", 0.0, 0.0);
        let p = placement("fps", &spot, Some(1.5), SCREEN).unwrap();
        assert_eq!(p.scale, 1.5);
    }

    #[test]
    fn both_spellings_give_the_same_anchor() {
        for (camel, snake) in [
            ("topLeft", "top_left"),
            ("topCenter", "top_center"),
            ("middleRight", "middle_right"),
            ("middleCenter", "middle_center"),
            ("bottomLeft", "bottom_left"),
            ("bottomCenterLeft", "bottom_center_left"),
            ("bottomCenterRight", "bottom_center_right"),
        ] {
            let a = anchor_of(camel).unwrap();
            let b = anchor_of(snake).unwrap();
            assert_eq!((a.point, a.edge), (b.point, b.edge), "{camel}");
        }
        assert!(anchor_of("nowhere").is_none());
    }

    #[test]
    fn a_bigger_screen_keeps_the_pixel_offset() {
        let wide = Screen::for_gui_scale(2);
        let spot = Spot::new("topRight", -10.0, 10.0);
        let corner = top_left(&spot, SIZE, wide, None).unwrap();
        assert!(near(corner.0 + SIZE.0, wide.width - 10.0));
        let p = placement_at(corner, SIZE, wide, None);
        let room = wide.width - SIZE.0 - 2.0 * MARGIN;
        assert!(near(MARGIN + p.x * room + SIZE.0, wide.width - 10.0));
    }

    #[test]
    fn out_of_range_results_are_clamped() {
        let spot = Spot::new("topLeft", 9999.0, -50.0);
        let p = placement("fps", &spot, Some(40.0), SCREEN).unwrap();
        assert_eq!((p.x, p.y, p.scale), (1.0, 0.0, Placement::MAX_SCALE));
        assert!(placement("fps", &Spot::new("bad", 0.0, 0.0), None, SCREEN).is_none());
    }

    #[test]
    fn only_bottom_anchors_count_as_bottom() {
        assert!(anchors_bottom("bottomRight") && anchors_bottom("bottom_center_left"));
        assert!(!anchors_bottom("topLeft") && !anchors_bottom("middleCenter"));
        assert!(!anchors_bottom("nowhere"));
    }

    #[test]
    fn a_stacked_spot_moves_one_text_row_away_from_the_edge() {
        let down = Spot::new("topRight", -28.0, 15.0).stacked_below();
        assert!(near(down.y, 15.0 + TEXT_BOX.1) && near(down.x, -28.0));
        let up = Spot::new("bottomCenterLeft", -130.5, -4.0).stacked_below();
        assert!(near(up.y, -4.0 - TEXT_BOX.1));
        let middle = Spot::new("middleLeft", 0.0, 0.0).stacked_below();
        assert!(near(middle.y, TEXT_BOX.1));
    }
}
