pub const EFFECT_RECORD: i32 = 1005;

const RECORD_FIRST: i32 = 2256;
const RECORDS: [&str; 12] = [
    "records.13",
    "records.cat",
    "records.blocks",
    "records.chirp",
    "records.far",
    "records.mall",
    "records.mellohi",
    "records.stal",
    "records.strad",
    "records.ward",
    "records.11",
    "records.wait",
];

const NOTE_EVENTS: [&str; 5] = [
    "note.harp",
    "note.bd",
    "note.snare",
    "note.hat",
    "note.bassattack",
];

pub const NOTE_VOLUME: f32 = 3.0;
pub const PISTON_VOLUME: f32 = 0.5;
pub const CHEST_VOLUME: f32 = 0.5;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Pitch {
    Fixed(f32),
    Unit { base: f32, scale: f32 },
    Spread { base: f32, scale: f32 },
    Door,
    Fizz,
}

impl Pitch {
    pub fn roll(self, rng: &mut dyn FnMut() -> f32) -> f32 {
        match self {
            Self::Fixed(value) => value,
            Self::Unit { base, scale } => base + rng() * scale,
            Self::Spread { base, scale } => base + (rng() - rng()) * scale,
            Self::Door => 0.9 + rng() * 0.1,
            Self::Fizz => 2.6 + (rng() - rng()) * 0.8,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Effect {
    pub event: &'static str,
    pub volume: f32,
    pub pitch: Pitch,
}

const fn effect(event: &'static str, volume: f32, pitch: Pitch) -> Option<Effect> {
    Some(Effect {
        event,
        volume,
        pitch,
    })
}

const GHAST: Pitch = Pitch::Spread {
    base: 1.0,
    scale: 0.2,
};

pub fn world_effect(id: i32, coin: f32) -> Option<Effect> {
    match id {
        1000 => effect("random.click", 1.0, Pitch::Fixed(1.0)),
        1001 => effect("random.click", 1.0, Pitch::Fixed(1.2)),
        1002 => effect("random.bow", 1.0, Pitch::Fixed(1.2)),
        1003 => effect(
            if coin < 0.5 {
                "random.door_open"
            } else {
                "random.door_close"
            },
            1.0,
            Pitch::Door,
        ),
        1004 => effect("random.fizz", 0.5, Pitch::Fizz),
        1007 => effect("mob.ghast.charge", 10.0, GHAST),
        1008 => effect("mob.ghast.fireball", 10.0, GHAST),
        1009 => effect("mob.ghast.fireball", 2.0, GHAST),
        1010 => effect("mob.zombie.wood", 2.0, GHAST),
        1011 => effect("mob.zombie.metal", 2.0, GHAST),
        1012 => effect("mob.zombie.woodbreak", 2.0, GHAST),
        1014 => effect("mob.wither.shoot", 2.0, GHAST),
        1015 => effect("mob.bat.takeoff", 0.05, GHAST),
        1016 => effect("mob.zombie.infect", 2.0, GHAST),
        1017 => effect("mob.zombie.unfect", 2.0, GHAST),
        1018 => effect("mob.enderdragon.end", 5.0, GHAST),
        1020 => effect("random.anvil_break", 1.0, Pitch::Door),
        1021 => effect("random.anvil_use", 1.0, Pitch::Door),
        1022 => effect(
            "random.anvil_land",
            0.3,
            Pitch::Unit {
                base: 0.6,
                scale: 0.1,
            },
        ),
        2002 => effect("game.potion.smash", 1.0, Pitch::Door),
        _ => None,
    }
}

pub fn record_event(item: i32) -> Option<&'static str> {
    let index = usize::try_from(item.checked_sub(RECORD_FIRST)?).ok()?;
    RECORDS.get(index).copied()
}

pub fn note_event(instrument: u8) -> &'static str {
    NOTE_EVENTS
        .get(usize::from(instrument))
        .copied()
        .unwrap_or(NOTE_EVENTS[0])
}

pub fn note_pitch(note: u8) -> f32 {
    2f32.powf((f32::from(note.min(24)) - 12.0) / 12.0)
}

pub const BLOCK_PISTON: i32 = 33;
pub const BLOCK_STICKY_PISTON: i32 = 29;

pub fn piston_event(block: i32, byte1: u8) -> Option<&'static str> {
    if block != BLOCK_PISTON && block != BLOCK_STICKY_PISTON {
        return None;
    }
    match byte1 {
        0 => Some("tile.piston.out"),
        1 => Some("tile.piston.in"),
        _ => None,
    }
}

pub fn piston_pitch(roll: f32) -> f32 {
    roll * 0.25 + 0.6
}

pub fn chest_pitch(roll: f32) -> f32 {
    roll * 0.1 + 0.9
}

pub fn chest_event(opened: bool) -> &'static str {
    if opened {
        "random.chestopen"
    } else {
        "random.chestclosed"
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn dispenser_bow_and_door_effects_have_vanilla_values() {
        let click = world_effect(1000, 0.0).unwrap();
        assert_eq!((click.event, click.volume), ("random.click", 1.0));
        assert_eq!(click.pitch.roll(&mut || 0.5), 1.0);
        assert_eq!(world_effect(1001, 0.0).unwrap().pitch, Pitch::Fixed(1.2));
        assert_eq!(world_effect(1002, 0.0).unwrap().event, "random.bow");
        assert_eq!(world_effect(1003, 0.1).unwrap().event, "random.door_open");
        assert_eq!(world_effect(1003, 0.9).unwrap().event, "random.door_close");
    }

    #[test]
    fn pitch_rolls_stay_inside_their_ranges() {
        let mut low = || 0.0;
        let mut high = || 1.0;
        assert_eq!(Pitch::Door.roll(&mut low), 0.9);
        assert!((Pitch::Door.roll(&mut high) - 1.0).abs() < 1e-6);
        assert!((Pitch::Fizz.roll(&mut || 0.5) - 2.6).abs() < 1e-6);
        assert_eq!(GHAST.roll(&mut || 0.3), 1.0);
        let mut calls = [0.0f32, 1.0].into_iter().cycle();
        let spread = GHAST.roll(&mut || calls.next().unwrap());
        assert!((spread - 0.8).abs() < 1e-6);
    }

    #[test]
    fn mob_and_anvil_effects_are_loud_or_quiet_as_in_vanilla() {
        assert_eq!(world_effect(1007, 0.0).unwrap().volume, 10.0);
        assert_eq!(world_effect(1015, 0.0).unwrap().volume, 0.05);
        assert_eq!(world_effect(1018, 0.0).unwrap().volume, 5.0);
        assert_eq!(world_effect(1022, 0.0).unwrap().volume, 0.3);
        assert_eq!(world_effect(2002, 0.0).unwrap().event, "game.potion.smash");
    }

    #[test]
    fn unknown_and_particle_only_effects_make_no_sound() {
        for id in [
            999, 1006, 1013, 1019, 2000, 2001, 2003, 2004, 2005, 9999, -1,
        ] {
            assert!(world_effect(id, 0.0).is_none(), "{id}");
        }
    }

    #[test]
    fn records_map_item_ids_to_events() {
        assert_eq!(record_event(2256), Some("records.13"));
        assert_eq!(record_event(2261), Some("records.mall"));
        assert_eq!(record_event(2267), Some("records.wait"));
        assert_eq!(record_event(2268), None);
        assert_eq!(record_event(0), None);
        assert_eq!(record_event(i32::MIN), None);
    }

    #[test]
    fn note_blocks_pick_instruments_and_octave_pitches() {
        assert_eq!(note_event(0), "note.harp");
        assert_eq!(note_event(4), "note.bassattack");
        assert_eq!(note_event(9), "note.harp");
        assert_eq!(note_pitch(12), 1.0);
        assert_eq!(note_pitch(0), 0.5);
        assert_eq!(note_pitch(24), 2.0);
        assert_eq!(note_pitch(200), 2.0);
    }

    #[test]
    fn pistons_and_chests_play_their_sounds() {
        assert_eq!(piston_event(33, 0), Some("tile.piston.out"));
        assert_eq!(piston_event(29, 1), Some("tile.piston.in"));
        assert_eq!(piston_event(33, 2), None);
        assert_eq!(piston_event(1, 0), None);
        assert!((piston_pitch(0.0) - 0.6).abs() < 1e-6);
        assert!((chest_pitch(1.0) - 1.0).abs() < 1e-6);
        assert_eq!(chest_event(true), "random.chestopen");
        assert_eq!(chest_event(false), "random.chestclosed");
    }
}
