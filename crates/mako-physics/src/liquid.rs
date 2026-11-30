use mako_world::World;

use crate::aabb::Aabb;
use crate::math::floor_double;
use crate::shapes::{blocks_movement, is_lava, is_water};

fn decay(world: &World, x: i32, y: i32, z: i32) -> i32 {
    let s = world.block(x, y, z);
    if !is_water(s.id()) {
        return -1;
    }
    let m = i32::from(s.meta());
    if m >= 8 { 0 } else { m }
}

/// The length is rounded to `f32` before dividing: the real client's water push is larger by exactly the
/// difference between sqrt(2) in double and in float on diagonal flows (draining water traces 897 to 902).
fn normalize(v: [f64; 3]) -> [f64; 3] {
    let d = f64::from((v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt() as f32);
    if d < 1.0E-4 {
        [0.0; 3]
    } else {
        [v[0] / d, v[1] / d, v[2] / d]
    }
}

fn solid_side(world: &World, x: i32, y: i32, z: i32) -> bool {
    let id = world.block(x, y, z).id();
    !is_water(id) && id != 79 && blocks_movement(id)
}

const HORIZONTAL: [(i32, i32); 4] = [(0, -1), (1, 0), (0, 1), (-1, 0)];

pub fn flow_vector(world: &World, x: i32, y: i32, z: i32) -> [f64; 3] {
    let mut v = [0.0f64; 3];
    let i = decay(world, x, y, z);
    for (dx, dz) in HORIZONTAL {
        let (bx, bz) = (x + dx, z + dz);
        let j = decay(world, bx, y, bz);
        if j < 0 {
            if !blocks_movement(world.block(bx, y, bz).id()) {
                let j = decay(world, bx, y - 1, bz);
                if j >= 0 {
                    let k = j - (i - 8);
                    v[0] += f64::from(dx * k);
                    v[2] += f64::from(dz * k);
                }
            }
        } else {
            let l = j - i;
            v[0] += f64::from(dx * l);
            v[2] += f64::from(dz * l);
        }
    }
    if world.block(x, y, z).meta() >= 8 {
        for (dx, dz) in HORIZONTAL {
            let (bx, bz) = (x + dx, z + dz);
            if solid_side(world, bx, y, bz) || solid_side(world, bx, y + 1, bz) {
                v = normalize(v);
                v[1] += -6.0;
                break;
            }
        }
    }
    normalize(v)
}

pub fn water_acceleration(world: &World, bb: &Aabb) -> (bool, [f64; 3]) {
    let i = floor_double(bb.min_x);
    let j = floor_double(bb.max_x + 1.0);
    let k = floor_double(bb.min_y);
    let l = floor_double(bb.max_y + 1.0);
    let i1 = floor_double(bb.min_z);
    let j1 = floor_double(bb.max_z + 1.0);
    let mut found = false;
    let mut sum = [0.0f64; 3];
    for x in i..j {
        for y in k..l {
            for z in i1..j1 {
                let s = world.block(x, y, z);
                if !is_water(s.id()) {
                    continue;
                }
                let level = if s.meta() >= 8 { 0 } else { s.meta() };
                let height = f32::from(level + 1) / 9.0f32;
                let d0 = f64::from((y + 1) as f32 - height);
                if f64::from(l) >= d0 {
                    found = true;
                    let f = flow_vector(world, x, y, z);
                    sum = [sum[0] + f[0], sum[1] + f[1], sum[2] + f[2]];
                }
            }
        }
    }
    let len = (sum[0] * sum[0] + sum[1] * sum[1] + sum[2] * sum[2]).sqrt();
    if len > 0.0 {
        let n = normalize(sum);
        let d1 = 0.014;
        return (found, [n[0] * d1, n[1] * d1, n[2] * d1]);
    }
    (found, [0.0; 3])
}

pub fn lava_in(world: &World, bb: &Aabb) -> bool {
    any_in(world, bb, is_lava)
}

pub fn liquid_in(world: &World, bb: &Aabb) -> bool {
    any_in(world, bb, |id| is_water(id) || is_lava(id))
}

fn any_in(world: &World, bb: &Aabb, pred: impl Fn(u16) -> bool) -> bool {
    let i = floor_double(bb.min_x);
    let j = floor_double(bb.max_x + 1.0);
    let k = floor_double(bb.min_y);
    let l = floor_double(bb.max_y + 1.0);
    let i1 = floor_double(bb.min_z);
    let j1 = floor_double(bb.max_z + 1.0);
    for x in i..j {
        for y in k..l {
            for z in i1..j1 {
                if pred(world.block(x, y, z).id()) {
                    return true;
                }
            }
        }
    }
    false
}
