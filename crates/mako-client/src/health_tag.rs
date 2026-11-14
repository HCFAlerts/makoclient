const HEARTS: &str = "♥♥♥♥♥♥♥♥♥♥";
const HEART_BYTES: usize = 3;
const MAX_HEARTS: u32 = 10;
const MAX_HEALTH: f32 = 20.0;

pub fn color(health: f32, max_health: Option<f32>) -> u32 {
    let max = max_health
        .filter(|max| max.is_finite() && *max > 0.0)
        .unwrap_or(MAX_HEALTH);
    let fraction = health / max;
    if fraction > 0.6 {
        0x55ff55
    } else if fraction > 0.3 {
        0xffff55
    } else {
        0xff5555
    }
}

pub fn hearts(health: f32) -> u32 {
    (health.max(0.0) / 2.0).ceil() as u32
}

pub fn text(health: f32, hearts_style: bool, buffer: &mut itoa::Buffer) -> &str {
    let count = hearts(health);
    if hearts_style && (1..=MAX_HEARTS).contains(&count) {
        return &HEARTS[..count as usize * HEART_BYTES];
    }
    buffer.format(health.max(0.0).ceil() as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colour_follows_the_fraction_of_twenty_points() {
        assert_eq!(color(20.0, None), 0x55ff55);
        assert_eq!(color(12.5, None), 0x55ff55);
        assert_eq!(color(12.0, None), 0xffff55);
        assert_eq!(color(6.5, None), 0xffff55);
        assert_eq!(color(6.0, None), 0xff5555);
        assert_eq!(color(0.0, None), 0xff5555);
    }

    #[test]
    fn colour_follows_the_server_max_health_when_known() {
        assert_eq!(color(30.0, Some(40.0)), 0x55ff55);
        assert_eq!(color(10.0, Some(60.0)), 0xff5555);
        assert_eq!(color(24.0, Some(40.0)), 0xffff55);
        assert_eq!(color(20.0, Some(20.0)), 0x55ff55);
        assert_eq!(color(20.0, Some(0.0)), 0x55ff55);
        assert_eq!(color(20.0, Some(f32::NAN)), 0x55ff55);
    }

    #[test]
    fn each_heart_is_two_points_and_partial_hearts_round_up() {
        assert_eq!(hearts(0.0), 0);
        assert_eq!(hearts(0.5), 1);
        assert_eq!(hearts(1.0), 1);
        assert_eq!(hearts(19.0), 10);
        assert_eq!(hearts(20.0), 10);
        assert_eq!(hearts(20.5), 11);
        assert_eq!(hearts(-3.0), 0);
    }

    #[test]
    fn hearts_style_falls_back_to_a_number_when_it_cannot_show_hearts() {
        let mut buffer = itoa::Buffer::new();
        assert_eq!(text(19.0, true, &mut buffer), "♥♥♥♥♥♥♥♥♥♥");
        assert_eq!(text(3.0, true, &mut buffer), "♥♥");
        assert_eq!(text(20.5, true, &mut buffer), "21");
        assert_eq!(text(0.0, true, &mut buffer), "0");
        assert_eq!(text(17.2, false, &mut buffer), "18");
    }
}
