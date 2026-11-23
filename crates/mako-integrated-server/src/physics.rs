use mako_physics::{Aabb, floor_double};

use crate::chunk::{BlockView, collision_at};

pub const PLAYER_HALF_WIDTH: f64 = 0.3;
pub const STAND_HEIGHT: f64 = 1.8;
pub const SNEAK_HEIGHT_121: f64 = 1.5;
pub const STAND_EYE: f64 = 1.62;
pub const SNEAK_EYE_121: f64 = 1.27;
pub const STEP_HEIGHT: f64 = 0.6;
pub const SPRINT_MODIFIER: f64 = 0.30000001192092896;
const SNEAK_STEP: f64 = 0.05;
const MAX_AXIS: f64 = 10.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MoveQuery {
    pub feet: [f64; 3],
    pub height: f64,
    pub delta: [f64; 3],
    pub on_ground: bool,
    pub sneaking: bool,
    pub step_height: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MoveResult {
    pub pos: [f64; 3],
    pub on_ground: bool,
    pub collided_x: bool,
    pub collided_y: bool,
    pub collided_z: bool,
}

pub fn body_height(version_sneak_shortens: bool, sneaking: bool) -> f64 {
    if version_sneak_shortens && sneaking {
        SNEAK_HEIGHT_121
    } else {
        STAND_HEIGHT
    }
}

pub fn eye_height(version_sneak_shortens: bool, sneaking: bool) -> f64 {
    if version_sneak_shortens && sneaking {
        SNEAK_EYE_121
    } else {
        STAND_EYE
    }
}

pub fn sprint_horizontal_scale(sprinting: bool) -> f64 {
    if sprinting {
        1.0 + SPRINT_MODIFIER
    } else {
        1.0
    }
}

pub const PICK_BORDER: f64 = 0.1;

pub fn body_box(feet: [f64; 3], height: f64) -> Aabb {
    Aabb::new(
        feet[0] - PLAYER_HALF_WIDTH,
        feet[1],
        feet[2] - PLAYER_HALF_WIDTH,
        feet[0] + PLAYER_HALF_WIDTH,
        feet[1] + height,
        feet[2] + PLAYER_HALF_WIDTH,
    )
}

pub fn eye_position(feet: [f64; 3], eye: f64) -> [f64; 3] {
    [feet[0], feet[1] + eye, feet[2]]
}

pub fn reach_to_box(eye: [f64; 3], box_aabb: Aabb) -> f64 {
    let x = eye[0].clamp(box_aabb.min_x, box_aabb.max_x);
    let y = eye[1].clamp(box_aabb.min_y, box_aabb.max_y);
    let z = eye[2].clamp(box_aabb.min_z, box_aabb.max_z);
    let dx = eye[0] - x;
    let dy = eye[1] - y;
    let dz = eye[2] - z;
    (dx * dx + dy * dy + dz * dz).sqrt()
}

pub fn move_body(view: &impl BlockView, scratch: &mut Vec<Aabb>, query: MoveQuery) -> MoveResult {
    let mut dx = clamp_axis(query.delta[0]);
    let mut dy = clamp_axis(query.delta[1]);
    let mut dz = clamp_axis(query.delta[2]);
    let mut bb = body_box(query.feet, query.height);
    if query.on_ground && query.sneaking {
        let (clamped_x, clamped_z) = sneak_clamp(view, bb, dx, dz);
        dx = clamped_x;
        dz = clamped_z;
    }
    let orig_dx = dx;
    let orig_dy = dy;
    let orig_dz = dz;
    let orig_bb = bb;
    collect_boxes(view, scratch, bb.add_coord(dx, dy, dz));
    (bb, dx, dy, dz) = clip_axes(scratch, bb, dx, dy, dz);
    let stepped = query.step_height > 0.0
        && (query.on_ground || (changed(orig_dy, dy) && orig_dy < 0.0))
        && (changed(orig_dx, dx) || changed(orig_dz, dz));
    if stepped {
        let saved_bb = bb;
        let saved = (dx, dy, dz);
        let mut step_y = query.step_height;
        let mut step_x = orig_dx;
        let mut step_z = orig_dz;
        bb = orig_bb;
        collect_boxes(view, scratch, bb.add_coord(step_x, step_y, step_z));
        (bb, step_x, step_y, step_z) = clip_axes(scratch, bb, step_x, step_y, step_z);
        let kept = saved.0 * saved.0 + saved.2 * saved.2;
        let climbed = step_x * step_x + step_z * step_z;
        if kept >= climbed {
            bb = saved_bb;
            dx = saved.0;
            dy = saved.1;
            dz = saved.2;
        } else {
            dx = step_x;
            dy = step_y;
            dz = step_z;
        }
    }
    let pos = [
        (bb.min_x + bb.max_x) * 0.5,
        bb.min_y,
        (bb.min_z + bb.max_z) * 0.5,
    ];
    let landed = orig_dy < 0.0 && changed(orig_dy, dy);
    MoveResult {
        pos,
        on_ground: landed || supported(view, bb),
        collided_x: changed(orig_dx, dx),
        collided_y: changed(orig_dy, dy),
        collided_z: changed(orig_dz, dz),
    }
}

fn clamp_axis(value: f64) -> f64 {
    value.clamp(-MAX_AXIS, MAX_AXIS)
}

fn changed(before: f64, after: f64) -> bool {
    (before - after).abs() > 1.0e-8
}

fn clip_axes(
    scratch: &[Aabb],
    mut bb: Aabb,
    mut dx: f64,
    mut dy: f64,
    mut dz: f64,
) -> (Aabb, f64, f64, f64) {
    for block in scratch {
        dy = block.calculate_y_offset(&bb, dy);
    }
    bb = bb.offset(0.0, dy, 0.0);
    for block in scratch {
        dx = block.calculate_x_offset(&bb, dx);
    }
    bb = bb.offset(dx, 0.0, 0.0);
    for block in scratch {
        dz = block.calculate_z_offset(&bb, dz);
    }
    bb = bb.offset(0.0, 0.0, dz);
    (bb, dx, dy, dz)
}

fn collect_boxes(view: &impl BlockView, scratch: &mut Vec<Aabb>, area: Aabb) {
    scratch.clear();
    let min_x = floor_double(area.min_x);
    let max_x = floor_double(area.max_x);
    let min_y = floor_double(area.min_y);
    let max_y = floor_double(area.max_y);
    let min_z = floor_double(area.min_z);
    let max_z = floor_double(area.max_z);
    let mut x = min_x;
    while x <= max_x {
        let mut y = min_y;
        while y <= max_y {
            let mut z = min_z;
            while z <= max_z {
                if let Some(block) = collision_at(view, x, y, z)
                    && block.intersects(&area)
                {
                    scratch.push(block);
                }
                z += 1;
            }
            y += 1;
        }
        x += 1;
    }
}

pub fn overlaps_blocks(view: &impl BlockView, bb: Aabb) -> bool {
    let min_x = floor_double(bb.min_x);
    let max_x = floor_double(bb.max_x);
    let min_y = floor_double(bb.min_y);
    let max_y = floor_double(bb.max_y);
    let min_z = floor_double(bb.min_z);
    let max_z = floor_double(bb.max_z);
    let mut x = min_x;
    while x <= max_x {
        let mut y = min_y;
        while y <= max_y {
            let mut z = min_z;
            while z <= max_z {
                if let Some(block) = collision_at(view, x, y, z)
                    && block.intersects(&bb)
                {
                    return true;
                }
                z += 1;
            }
            y += 1;
        }
        x += 1;
    }
    false
}

fn sneak_clamp(view: &impl BlockView, bb: Aabb, mut dx: f64, mut dz: f64) -> (f64, f64) {
    while dx != 0.0 && !overlaps_blocks(view, bb.offset(dx, -1.0, 0.0)) {
        dx = approach_zero(dx, SNEAK_STEP);
    }
    while dz != 0.0 && !overlaps_blocks(view, bb.offset(0.0, -1.0, dz)) {
        dz = approach_zero(dz, SNEAK_STEP);
    }
    while dx != 0.0 && dz != 0.0 && !overlaps_blocks(view, bb.offset(dx, -1.0, dz)) {
        dx = approach_zero(dx, SNEAK_STEP);
        dz = approach_zero(dz, SNEAK_STEP);
    }
    (dx, dz)
}

fn approach_zero(value: f64, step: f64) -> f64 {
    if value.abs() < step {
        0.0
    } else if value > 0.0 {
        value - step
    } else {
        value + step
    }
}

fn supported(view: &impl BlockView, bb: Aabb) -> bool {
    let y = floor_double(bb.min_y - 0.05);
    let samples_x = [bb.min_x + 0.001, bb.max_x - 0.001];
    let samples_z = [bb.min_z + 0.001, bb.max_z - 0.001];
    for x in samples_x {
        for z in samples_z {
            let bx = floor_double(x);
            let bz = floor_double(z);
            let Some(block) = collision_at(view, bx, y, bz) else {
                continue;
            };
            let overlaps_x = block.max_x > bb.min_x && block.min_x < bb.max_x;
            let overlaps_z = block.max_z > bb.min_z && block.min_z < bb.max_z;
            if overlaps_x && overlaps_z && (block.max_y - bb.min_y).abs() <= 0.08 {
                return true;
            }
        }
    }
    false
}
