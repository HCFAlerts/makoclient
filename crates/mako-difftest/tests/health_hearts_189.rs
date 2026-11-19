use mako_render::hearts::{EMPTY_ICON, HeartBar, HeartColor};

#[test]
fn indicator_sprites_match_the_java_189_health_bar() {
    // The 1.8.9 HUD's measured texture X coordinates, one per slot in reading order from the bottom row.
    for line in include_str!("../traces/1.8.9-health.txt").lines() {
        let mut cells = line.split_ascii_whitespace();
        let case = cells.next().unwrap();
        let health = cells.next().unwrap().parse().unwrap();
        let absorption = cells.next().unwrap().parse().unwrap();
        let color = match cells.next().unwrap() {
            "normal" => HeartColor::Normal,
            "poison" => HeartColor::Poison,
            "wither" => HeartColor::Wither,
            _ => panic!("unknown color in {case}"),
        };
        let expected: Vec<u8> = cells.map(|value| value.parse().unwrap()).collect();
        let actual: Vec<_> = HeartBar::new(health, 20.0, absorption, color)
            .icons()
            .map(|slot| slot.fill.unwrap_or(EMPTY_ICON))
            .collect();
        assert_eq!(actual, expected, "{case}");
    }
}
