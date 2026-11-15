use mako_world::World;
use mako_world::blocks::block_def;
use mako_world::sound_type::{self, SoundType};

use crate::fall::{fall_damage, landing_multiplier};
use crate::math::floor_double;
use crate::player::Player;

const STEP_VOLUME: f32 = 0.15;
const LANDING_STEP_VOLUME: f32 = 0.5;
const LANDING_STEP_PITCH: f32 = 0.75;
const HIT_VOLUME_DIVISOR: f32 = 8.0;
const HIT_PITCH: f32 = 0.5;
const BREAK_PITCH: f32 = 0.8;
const BIG_FALL: i32 = 4;
const STEP_DISTANCE_SCALE: f64 = 0.6;
const FEET_PROBE: f64 = 0.20000000298023224;
const EFFECT_JUMP_BOOST: u8 = 8;
const LADDER: u16 = 65;

fn spread(roll: &mut dyn FnMut() -> f32, width: f32) -> f32 {
    (roll() - roll()) * width
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cue {
    pub event: &'static str,
    pub at: [f64; 3],
    pub volume: f32,
    pub pitch: f32,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct TickStart {
    pub pos: [f64; 3],
    pub on_ground: bool,
    pub fall_distance: f32,
}

#[derive(Debug, Clone, Copy)]
pub struct TickEnd {
    pub pos: [f64; 3],
    pub on_ground: bool,
    pub sneaking: bool,
    pub in_water: bool,
    pub motion: [f64; 3],
    pub entry_motion: [f64; 3],
    pub can_fly: bool,
    pub jump_boost: i32,
    pub floor: u16,
    pub above: u16,
}

impl TickStart {
    pub fn of(player: &Player) -> Self {
        Self {
            pos: [player.x, player.y, player.z],
            on_ground: player.on_ground,
            fall_distance: player.fall_distance,
        }
    }
}

impl TickEnd {
    pub fn of(player: &Player, world: &World) -> Self {
        let bx = floor_double(player.x);
        let by = floor_double(player.y - FEET_PROBE);
        let bz = floor_double(player.z);
        let mut floor = world.block(bx, by, bz).id();
        if floor == 0 {
            let lower = world.block(bx, by - 1, bz).id();
            if is_fence_like(lower) {
                floor = lower;
            }
        }
        Self {
            pos: [player.x, player.y, player.z],
            on_ground: player.on_ground,
            sneaking: player.sneaking,
            in_water: player.touching_water(world),
            motion: player.move_step_motion,
            entry_motion: player.move_entry_motion,
            can_fly: player.abilities.allow_flying,
            jump_boost: world
                .effects
                .get(EFFECT_JUMP_BOOST)
                .map_or(0, |e| i32::from(e.amplifier) + 1),
            floor,
            above: world.block(bx, by + 1, bz).id(),
        }
    }
}

pub fn is_fence_like(id: u16) -> bool {
    let name = block_def(id).name;
    name.ends_with("fence") || name.ends_with("fence_gate") || name.ends_with("wall")
}

fn floor_sound(floor: u16, above: u16) -> Option<SoundType> {
    if floor == 0 {
        return None;
    }
    if sound_type::is_snow_layer(above) {
        return Some(sound_type::SNOW);
    }
    sound_type::sound_type(floor)
}

#[derive(Debug)]
pub struct Walker {
    step_distance: f32,
    next_step: f32,
    was_in_water: bool,
    started: bool,
}

impl Default for Walker {
    fn default() -> Self {
        Self {
            step_distance: 0.0,
            next_step: 1.0,
            was_in_water: false,
            started: false,
        }
    }
}

impl Walker {
    pub fn seed(&mut self, step_distance: f32, next_step: i32, in_water: bool) {
        self.step_distance = step_distance;
        self.next_step = next_step as f32;
        self.was_in_water = in_water;
        self.started = true;
    }

    pub fn reset(&mut self) {
        *self = Self::default();
    }

    pub fn tick(
        &mut self,
        start: &TickStart,
        end: &TickEnd,
        roll: &mut dyn FnMut() -> f32,
        out: &mut Vec<Cue>,
    ) {
        self.landing(start, end, out);
        self.splash(end, roll, out);
        if end.on_ground && end.sneaking && start.on_ground {
            return;
        }
        let dx = end.pos[0] - start.pos[0];
        let dy = if end.floor == LADDER {
            end.pos[1] - start.pos[1]
        } else {
            0.0
        };
        let dz = end.pos[2] - start.pos[2];
        let travelled = (dx * dx + dy * dy + dz * dz).sqrt() * STEP_DISTANCE_SCALE;
        self.step_distance = (f64::from(self.step_distance) + travelled) as f32;
        if self.step_distance <= self.next_step || end.floor == 0 {
            return;
        }
        self.next_step = (self.step_distance as i32 + 1) as f32;
        if end.in_water {
            let [mx, my, mz] = end.motion;
            let speed =
                (mx * mx * 0.200_000_002_980_232_24 + my * my + mz * mz * 0.200_000_002_980_232_24)
                    .sqrt() as f32
                    * 0.35;
            out.push(Cue {
                event: "game.player.swim",
                at: end.pos,
                volume: speed.min(1.0),
                pitch: 1.0 + spread(roll, 0.4),
            });
        }
        if let Some(kind) = floor_sound(end.floor, end.above) {
            out.push(Cue {
                event: kind.step,
                at: end.pos,
                volume: kind.volume * STEP_VOLUME,
                pitch: kind.frequency,
            });
        }
    }

    fn landing(&self, start: &TickStart, end: &TickEnd, out: &mut Vec<Cue>) {
        if !end.on_ground || start.fall_distance <= 0.0 || end.can_fly {
            return;
        }
        let excess = fall_damage(
            start.fall_distance,
            end.jump_boost,
            landing_multiplier(end.floor, end.sneaking),
        );
        if excess < 1 {
            return;
        }
        out.push(Cue {
            event: if excess > BIG_FALL {
                "game.player.hurt.fall.big"
            } else {
                "game.player.hurt.fall.small"
            },
            at: end.pos,
            volume: 1.0,
            pitch: 1.0,
        });
        if end.floor != 0
            && let Some(kind) = sound_type::sound_type(end.floor)
        {
            out.push(Cue {
                event: kind.step,
                at: end.pos,
                volume: kind.volume * LANDING_STEP_VOLUME,
                pitch: kind.frequency * LANDING_STEP_PITCH,
            });
        }
    }

    fn splash(
        &mut self,
        end: &TickEnd,
        roll: &mut dyn FnMut() -> f32,
        out: &mut Vec<Cue>,
    ) {
        if !self.started {
            self.started = true;
            self.was_in_water = end.in_water;
        }
        if end.in_water && !self.was_in_water {
            let [mx, my, mz] = end.entry_motion;
            let speed =
                (mx * mx * 0.200_000_002_980_232_24 + my * my + mz * mz * 0.200_000_002_980_232_24)
                    .sqrt() as f32
                    * 0.2;
            out.push(Cue {
                event: "game.player.swim.splash",
                at: end.pos,
                volume: speed.min(1.0),
                pitch: 1.0 + spread(roll, 0.4),
            });
        }
        self.was_in_water = end.in_water;
    }
}

pub fn hit_cue(block: [i32; 3], id: u16) -> Option<Cue> {
    let kind = sound_type::sound_type(id)?;
    Some(Cue {
        event: kind.step,
        at: center(block),
        volume: (kind.volume + 1.0) / HIT_VOLUME_DIVISOR,
        pitch: kind.frequency * HIT_PITCH,
    })
}

pub fn break_cue(block: [i32; 3], id: u16) -> Option<Cue> {
    let kind = sound_type::sound_type(id)?;
    Some(Cue {
        event: kind.dig,
        at: center(block),
        volume: (kind.volume + 1.0) / 2.0,
        pitch: kind.frequency * BREAK_PITCH,
    })
}

pub fn place_cue(block: [i32; 3], id: u16) -> Option<Cue> {
    let kind = sound_type::sound_type(id)?;
    Some(Cue {
        event: kind.place,
        at: center(block),
        volume: (kind.volume + 1.0) / 2.0,
        pitch: kind.frequency * BREAK_PITCH,
    })
}

fn center(block: [i32; 3]) -> [f64; 3] {
    block.map(|c| f64::from(c) + 0.5)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn roll() -> impl FnMut() -> f32 {
        let mut n = 0.0f32;
        move || {
            n = (n + 0.37) % 1.0;
            n
        }
    }

    const STONE: u16 = 1;
    const GRASS: u16 = 2;
    const WATER: u16 = 9;
    const SNOW_LAYER: u16 = 78;

    fn start_at(x: f64) -> TickStart {
        TickStart {
            pos: [x, 60.0, 0.0],
            on_ground: true,
            ..TickStart::default()
        }
    }

    fn end_at(x: f64, floor: u16) -> TickEnd {
        TickEnd {
            pos: [x, 60.0, 0.0],
            on_ground: true,
            sneaking: false,
            in_water: false,
            motion: [0.0; 3],
            entry_motion: [0.0; 3],
            can_fly: false,
            jump_boost: 0,
            floor,
            above: 0,
        }
    }

    fn walk(walker: &mut Walker, floor: u16, ticks: usize, speed: f64) -> Vec<Cue> {
        let mut out = Vec::new();
        let mut roll = roll();
        for n in 0..ticks {
            let from = n as f64 * speed;
            walker.tick(
                &start_at(from),
                &end_at(from + speed, floor),
                &mut roll,
                &mut out,
            );
        }
        out
    }

    #[test]
    fn a_step_sounds_after_about_one_and_a_half_blocks_of_walking() {
        let mut walker = Walker::default();
        let steps = walk(&mut walker, GRASS, 40, 0.2158);
        let stone = walk(&mut Walker::default(), STONE, 40, 0.2158);
        assert_eq!(steps.len(), 5);
        assert_eq!(steps[0].event, "step.grass");
        assert_eq!(stone[0].event, "step.stone");
        assert!((steps[0].volume - 0.15).abs() < 1e-6);
        assert_eq!(steps[0].pitch, 1.0);
    }

    #[test]
    fn standing_still_in_the_air_or_sneaking_on_the_ground_is_silent() {
        let mut walker = Walker::default();
        assert!(walk(&mut walker, GRASS, 40, 0.0).is_empty());
        assert!(walk(&mut walker, 0, 40, 0.3).is_empty());
        let mut out = Vec::new();
        let mut sneaking = end_at(0.3, GRASS);
        sneaking.sneaking = true;
        for n in 0..40 {
            sneaking.pos[0] = n as f64 * 0.3;
            walker.tick(
                &start_at(n as f64 * 0.3 - 0.3),
                &sneaking,
                &mut roll(),
                &mut out,
            );
        }
        assert!(out.is_empty());
    }

    #[test]
    fn metal_is_higher_pitched_and_liquids_make_no_step() {
        let metal = walk(&mut Walker::default(), 42, 40, 0.2158);
        assert_eq!(metal[0].event, "step.stone");
        assert_eq!(metal[0].pitch, 1.5);
        assert!(walk(&mut Walker::default(), WATER, 40, 0.2158).is_empty());
    }

    #[test]
    fn snow_layers_override_the_block_below() {
        let mut walker = Walker::default();
        let mut out = Vec::new();
        let mut end = end_at(2.0, GRASS);
        end.above = SNOW_LAYER;
        walker.tick(&start_at(0.0), &end, &mut roll(), &mut out);
        assert_eq!(out[0].event, "step.snow");
    }

    #[test]
    fn swimming_adds_the_swim_sound_before_the_step() {
        let mut walker = Walker::default();
        let mut out = Vec::new();
        walker.tick(&start_at(0.0), &end_at(0.0, 0), &mut roll(), &mut out);
        let mut end = end_at(2.0, WATER);
        end.in_water = true;
        end.motion = [0.2, 0.0, 0.2];
        walker.tick(&start_at(0.0), &end, &mut roll(), &mut out);
        assert_eq!(out.len(), 2);
        assert_eq!(out[0].event, "game.player.swim.splash");
        end.pos[0] = 4.0;
        walker.tick(&start_at(2.0), &end, &mut roll(), &mut out);
        assert_eq!(out[2].event, "game.player.swim");
        assert!(out[2].volume > 0.0 && out[2].volume <= 1.0);
    }

    #[test]
    fn splash_plays_once_on_entering_water() {
        let mut walker = Walker::default();
        let mut out = Vec::new();
        walker.tick(&start_at(0.0), &end_at(0.0, 0), &mut roll(), &mut out);
        let mut end = end_at(0.0, 0);
        end.on_ground = false;
        end.in_water = true;
        let start = start_at(0.0);
        end.entry_motion = [0.0, -1.0, 0.0];
        walker.tick(&start, &end, &mut roll(), &mut out);
        walker.tick(&start, &end, &mut roll(), &mut out);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].event, "game.player.swim.splash");
        assert!((out[0].volume - 0.2).abs() < 1e-3);
    }

    #[test]
    fn landing_hurts_only_after_a_fall_beyond_three_blocks() {
        let mut out = Vec::new();
        let mut start = start_at(0.0);
        let end = end_at(0.0, STONE);
        start.fall_distance = 3.0;
        Walker::default().tick(&start, &end, &mut roll(), &mut out);
        assert!(out.is_empty());
        start.fall_distance = 5.0;
        Walker::default().tick(&start, &end, &mut roll(), &mut out);
        assert_eq!(out[0].event, "game.player.hurt.fall.small");
        assert_eq!(out[1].event, "step.stone");
        assert!((out[1].volume - 0.5).abs() < 1e-6);
        assert!((out[1].pitch - 0.75).abs() < 1e-6);
        out.clear();
        start.fall_distance = 8.5;
        Walker::default().tick(&start, &end, &mut roll(), &mut out);
        assert_eq!(out[0].event, "game.player.hurt.fall.big");
        out.clear();
        let mut flyer = end;
        flyer.can_fly = true;
        Walker::default().tick(&start, &flyer, &mut roll(), &mut out);
        assert!(out.is_empty());
        let mut boosted = end;
        boosted.jump_boost = 3;
        start.fall_distance = 5.0;
        Walker::default().tick(&start, &boosted, &mut roll(), &mut out);
        assert!(out.is_empty());
    }

    #[test]
    fn dig_sounds_follow_the_block_type_and_vanilla_scaling() {
        let hit = hit_cue([1, 2, 3], STONE).unwrap();
        assert_eq!(hit.event, "step.stone");
        assert_eq!(hit.at, [1.5, 2.5, 3.5]);
        assert!((hit.volume - 0.25).abs() < 1e-6);
        assert!((hit.pitch - 0.5).abs() < 1e-6);
        let broke = break_cue([0, 0, 0], 20).unwrap();
        assert_eq!(broke.event, "dig.glass");
        assert!((broke.volume - 1.0).abs() < 1e-6);
        assert!((broke.pitch - 0.8).abs() < 1e-6);
        let anvil = place_cue([0, 0, 0], 145).unwrap();
        assert_eq!(anvil.event, "random.anvil_land");
        assert!((anvil.volume - 0.65).abs() < 1e-6);
        assert!(break_cue([0, 0, 0], 0).is_none());
        assert!(hit_cue([0, 0, 0], WATER).is_none());
    }

    #[test]
    fn fences_and_walls_count_as_floor_below_air() {
        assert!(is_fence_like(85));
        assert!(is_fence_like(139));
        assert!(is_fence_like(107));
        assert!(!is_fence_like(STONE));
    }
}
