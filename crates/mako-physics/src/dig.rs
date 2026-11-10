use mako_world::World;

use crate::combat::Point;
use crate::math::floor_double;
use crate::shapes::is_water;

#[derive(Debug, Clone, Copy)]
struct Hardness {
    value: f32,
    tool: bool,
    known: bool,
}

const UNKNOWN: Hardness = Hardness {
    value: 0.0,
    tool: false,
    known: false,
};

const fn fill(table: &mut [Hardness; 256], ids: &[u16], value: f32, tool: bool) {
    let mut i = 0;
    while i < ids.len() {
        table[ids[i] as usize] = Hardness {
            value,
            tool,
            known: true,
        };
        i += 1;
    }
}

const fn build_hardness() -> [Hardness; 256] {
    let mut t = [UNKNOWN; 256];
    fill(&mut t, &[6, 31, 32, 37, 38, 39, 40, 46, 50, 76], 0.0, false);
    fill(&mut t, &[7], -1.0, true);
    fill(&mut t, &[1], 1.5, true);
    fill(&mut t, &[98], 1.5, true);
    fill(&mut t, &[4, 43, 44, 45, 48, 112], 2.0, true);
    fill(&mut t, &[5, 17, 126, 85, 107], 2.0, false);
    fill(&mut t, &[2, 13, 19, 82], 0.6, false);
    fill(&mut t, &[3, 12, 79, 88, 170, 174], 0.5, false);
    fill(&mut t, &[14, 15, 16, 21, 22, 41, 73, 121], 3.0, true);
    fill(&mut t, &[18, 161], 0.2, false);
    fill(&mut t, &[20, 89], 0.3, false);
    fill(&mut t, &[24], 0.8, true);
    fill(&mut t, &[25, 35], 0.8, false);
    fill(&mut t, &[42, 57, 133], 5.0, true);
    fill(&mut t, &[47], 1.5, false);
    fill(&mut t, &[49], 50.0, true);
    fill(&mut t, &[56], 3.0, true);
    fill(&mut t, &[58], 2.5, false);
    fill(&mut t, &[61], 3.5, true);
    fill(&mut t, &[78], 0.1, true);
    fill(&mut t, &[80], 0.2, true);
    fill(&mut t, &[86, 103], 1.0, false);
    fill(&mut t, &[87], 0.4, true);
    fill(&mut t, &[159, 172], 1.25, true);
    t
}

static HARDNESS: [Hardness; 256] = build_hardness();

pub fn is_diggable(id: u16) -> bool {
    HARDNESS.get(usize::from(id)).is_some_and(|h| h.known)
}

fn eye_in_water(world: &World, eye: Point) -> bool {
    let x = floor_double(eye[0]);
    let z = floor_double(eye[2]);
    let y = floor_double(eye[1]);
    let state = world.block(x, y, z);
    if !is_water(state.id()) {
        return false;
    }
    let level = if state.meta() >= 8 { 0 } else { state.meta() };
    let height = f32::from(level + 1) / 9.0f32 - 0.11111111f32;
    eye[1] < f64::from((y + 1) as f32 - height)
}

pub fn damage_per_tick(world: &World, id: u16, on_ground: bool, eye: Point) -> Option<f32> {
    let h = *HARDNESS.get(usize::from(id))?;
    if !h.known {
        return None;
    }
    if h.value < 0.0 {
        return Some(0.0);
    }
    let mut speed = 1.0f32;
    if eye_in_water(world, eye) {
        speed /= 5.0;
    }
    if !on_ground {
        speed /= 5.0;
    }
    Some(speed / h.value / if h.tool { 100.0 } else { 30.0 })
}
