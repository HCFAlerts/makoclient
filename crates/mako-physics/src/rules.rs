use mako_world::{BlockState, World};

use crate::aabb::Aabb;
use crate::shapes;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Version {
    V1_8_9,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlockEffect {
    None,
    Web,
    SoulSand,
    Slime,
}

pub trait Ruleset {
    const VERSION: Version;
    const MOMENTUM_THRESHOLD: f64;
    const STEP_HEIGHT: f32;
    const WIDTH: f32;
    const HEIGHT: f32;
    const JUMP_DELAY: i32;

    fn eye_height(sneaking: bool) -> f32;
    fn slipperiness(id: u16) -> f32;
    fn block_effect(id: u16) -> BlockEffect;
    fn is_climbable(id: u16) -> bool;
    fn collision_boxes(
        world: &World,
        x: i32,
        y: i32,
        z: i32,
        state: BlockState,
        mask: &Aabb,
        out: &mut Vec<Aabb>,
    );
}

#[derive(Debug, Clone, Copy, Default)]
pub struct V189;

impl Ruleset for V189 {
    const VERSION: Version = Version::V1_8_9;
    const MOMENTUM_THRESHOLD: f64 = 0.005;
    const STEP_HEIGHT: f32 = 0.6;
    const WIDTH: f32 = 0.6;
    const HEIGHT: f32 = 1.8;
    const JUMP_DELAY: i32 = 10;

    fn eye_height(sneaking: bool) -> f32 {
        let mut height = 1.62f32;
        if sneaking {
            height -= 0.08f32;
        }
        height
    }

    fn slipperiness(id: u16) -> f32 {
        shapes::slipperiness(id)
    }

    fn block_effect(id: u16) -> BlockEffect {
        match id {
            30 => BlockEffect::Web,
            88 => BlockEffect::SoulSand,
            165 => BlockEffect::Slime,
            _ => BlockEffect::None,
        }
    }

    fn is_climbable(id: u16) -> bool {
        id == 65 || id == 106
    }

    fn collision_boxes(
        world: &World,
        x: i32,
        y: i32,
        z: i32,
        state: BlockState,
        mask: &Aabb,
        out: &mut Vec<Aabb>,
    ) {
        shapes::collision_boxes(world, x, y, z, state, mask, out);
    }
}
