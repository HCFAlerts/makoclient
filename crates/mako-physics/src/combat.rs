use mako_world::{BlockState, ItemStack, World};

use crate::aabb::Aabb;
use crate::dig::{damage_per_tick, same_held_item};
use crate::math::{cos, floor_double, sin};
use crate::shapes::{collision_boxes, is_lava, is_water, selection_boxes};

pub type Point = [f64; 3];

const DEGREES_TO_RADIANS: f32 = 0.017453292;
const SURVIVAL_BLOCK_REACH: f64 = 4.5;
const CREATIVE_BLOCK_REACH: f64 = 5.0;
const CREATIVE_ENTITY_REACH: f64 = 6.0;
const SURVIVAL_ENTITY_REACH: f64 = 3.0;
const MISS_COOLDOWN: i32 = 10;
const HIT_DELAY: i32 = 5;
const FACES: [[u8; 2]; 3] = [[4, 5], [0, 1], [2, 3]];
const MAX_CELL_STEPS: usize = 201;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Target {
    pub id: i32,
    pub bb: Aabb,
    pub border: f32,
    pub player: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Pick {
    None,
    Miss {
        pos: Point,
    },
    Block {
        pos: Point,
        block: [i32; 3],
        face: u8,
    },
    Entity {
        id: i32,
        pos: Point,
        player: bool,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DigStatus {
    Start,
    Abort,
    Finish,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClickAction {
    Swing,
    Attack {
        id: i32,
        player: bool,
    },
    Dig {
        status: DigStatus,
        block: [i32; 3],
        face: u8,
    },
    Break {
        block: [i32; 3],
    },
}

#[derive(Debug, Clone, Copy)]
pub struct ClickEnv {
    pub creative: bool,
    pub on_ground: bool,
    pub eye: Point,
}

#[derive(Debug, Clone)]
pub struct Clicker {
    cooldown: i32,
    delay: i32,
    current: [i32; 3],
    hitting: bool,
    hit_item: Option<ItemStack>,
    progress: f32,
    synced_slot: u8,
}

impl Default for Clicker {
    fn default() -> Self {
        Self {
            cooldown: 0,
            delay: 0,
            current: [-1, -1, -1],
            hitting: false,
            hit_item: None,
            progress: 0.0,
            synced_slot: 0,
        }
    }
}

impl Clicker {
    pub fn sync_slot(&mut self, selected: u8) -> Option<u8> {
        (self.synced_slot != selected).then(|| {
            self.synced_slot = selected;
            selected
        })
    }

    pub fn tick(
        &mut self,
        world: &mut World,
        pick: &Pick,
        clicks: u32,
        held: bool,
        env: &ClickEnv,
        out: &mut Vec<ClickAction>,
    ) {
        if self.cooldown > 0 {
            self.cooldown -= 1;
        }
        for _ in 0..clicks {
            if self.cooldown > 0 {
                continue;
            }
            out.push(ClickAction::Swing);
            match *pick {
                Pick::Entity { id, player, .. } => out.push(ClickAction::Attack { id, player }),
                Pick::Block { block, face, .. } => {
                    let id = world.block(block[0], block[1], block[2]).id();
                    if id != 0 {
                        self.click_block(world, block, face, id, env, out);
                    }
                }
                Pick::Miss { .. } | Pick::None => {
                    if !env.creative {
                        self.cooldown = MISS_COOLDOWN;
                    }
                }
            }
        }
        if !held {
            self.cooldown = 0;
        }
        if self.cooldown > 0 {
            return;
        }
        match *pick {
            Pick::Block { block, face, .. } if held => {
                let id = world.block(block[0], block[1], block[2]).id();
                if id != 0 && self.damage_block(world, block, face, id, env, out) {
                    out.push(ClickAction::Swing);
                }
            }
            _ => self.reset(out),
        }
    }

    fn hitting_position(&self, world: &World, block: [i32; 3]) -> bool {
        self.current == block && same_held_item(self.hit_item.as_ref(), world.inventory.held())
    }

    fn reset(&mut self, out: &mut Vec<ClickAction>) {
        if self.hitting {
            out.push(ClickAction::Dig {
                status: DigStatus::Abort,
                block: self.current,
                face: 0,
            });
            self.hitting = false;
            self.progress = 0.0;
        }
    }

    fn destroy(&mut self, world: &mut World, block: [i32; 3], out: &mut Vec<ClickAction>) {
        world.set_block(block[0], block[1], block[2], BlockState::AIR);
        out.push(ClickAction::Break { block });
        self.current[1] = -1;
    }

    fn click_block(
        &mut self,
        world: &mut World,
        block: [i32; 3],
        face: u8,
        id: u16,
        env: &ClickEnv,
        out: &mut Vec<ClickAction>,
    ) -> bool {
        if env.creative {
            out.push(ClickAction::Dig {
                status: DigStatus::Start,
                block,
                face,
            });
            self.destroy(world, block, out);
            self.delay = HIT_DELAY;
            return true;
        }
        if self.hitting && self.hitting_position(world, block) {
            return true;
        }
        let Some(damage) = damage_per_tick(world, id, env.on_ground, env.eye) else {
            return false;
        };
        if self.hitting {
            out.push(ClickAction::Dig {
                status: DigStatus::Abort,
                block: self.current,
                face,
            });
        }
        out.push(ClickAction::Dig {
            status: DigStatus::Start,
            block,
            face,
        });
        if damage >= 1.0 {
            self.destroy(world, block, out);
        } else {
            self.hitting = true;
            self.current = block;
            self.hit_item = world.inventory.held().cloned();
            self.progress = 0.0;
        }
        true
    }

    fn damage_block(
        &mut self,
        world: &mut World,
        block: [i32; 3],
        face: u8,
        id: u16,
        env: &ClickEnv,
        out: &mut Vec<ClickAction>,
    ) -> bool {
        if self.delay > 0 {
            self.delay -= 1;
            return true;
        }
        if env.creative {
            self.delay = HIT_DELAY;
            out.push(ClickAction::Dig {
                status: DigStatus::Start,
                block,
                face,
            });
            self.destroy(world, block, out);
            return true;
        }
        if !self.hitting_position(world, block) {
            return self.click_block(world, block, face, id, env, out);
        }
        let Some(damage) = damage_per_tick(world, id, env.on_ground, env.eye) else {
            return false;
        };
        self.progress += damage;
        if self.progress >= 1.0 {
            self.hitting = false;
            out.push(ClickAction::Dig {
                status: DigStatus::Finish,
                block,
                face,
            });
            self.destroy(world, block, out);
            self.progress = 0.0;
            self.delay = HIT_DELAY;
        }
        true
    }
}

pub fn entity_box(x: f64, y: f64, z: f64, width: f32, height: f32) -> Aabb {
    let half = f64::from(width / 2.0);
    Aabb {
        min_x: x - half,
        min_y: y,
        min_z: z - half,
        max_x: x + half,
        max_y: y + f64::from(height),
        max_z: z + half,
    }
}

pub fn look_vector(yaw: f32, pitch: f32) -> Point {
    let turn = -yaw * DEGREES_TO_RADIANS - std::f32::consts::PI;
    let tilt = -pitch * DEGREES_TO_RADIANS;
    let turn_cos = cos(turn);
    let turn_sin = sin(turn);
    let flat = -cos(tilt);
    let rise = sin(tilt);
    [
        f64::from(turn_sin * flat),
        f64::from(rise),
        f64::from(turn_cos * flat),
    ]
}

pub fn distance(from: Point, to: Point) -> f64 {
    let dx = to[0] - from[0];
    let dy = to[1] - from[1];
    let dz = to[2] - from[2];
    f64::from((dx * dx + dy * dy + dz * dz).sqrt() as f32)
}

fn along(from: Point, direction: Point, length: f64) -> Point {
    [
        from[0] + direction[0] * length,
        from[1] + direction[1] * length,
        from[2] + direction[2] * length,
    ]
}

fn crossing(from: Point, to: Point, axis: usize, plane: f64) -> Option<Point> {
    let dx = to[0] - from[0];
    let dy = to[1] - from[1];
    let dz = to[2] - from[2];
    let delta = [dx, dy, dz][axis];
    if delta * delta < 1.0000000116860974e-7 {
        return None;
    }
    let t = (plane - from[axis]) / delta;
    (0.0..=1.0)
        .contains(&t)
        .then(|| [from[0] + dx * t, from[1] + dy * t, from[2] + dz * t])
}

pub fn intercept(bb: &Aabb, from: Point, to: Point) -> Option<Point> {
    intercept_face(bb, from, to).map(|(p, _)| p)
}

pub fn intercept_face(bb: &Aabb, from: Point, to: Point) -> Option<(Point, u8)> {
    let min = [bb.min_x, bb.min_y, bb.min_z];
    let max = [bb.max_x, bb.max_y, bb.max_z];
    let mut best: Option<(Point, u8, f64)> = None;
    for axis in 0..3 {
        let (a, b) = ((axis + 1) % 3, (axis + 2) % 3);
        for (high, plane) in [min[axis], max[axis]].into_iter().enumerate() {
            let Some(p) = crossing(from, to, axis, plane) else {
                continue;
            };
            if p[a] < min[a] || p[a] > max[a] || p[b] < min[b] || p[b] > max[b] {
                continue;
            }
            let dx = p[0] - from[0];
            let dy = p[1] - from[1];
            let dz = p[2] - from[2];
            let d = dx * dx + dy * dy + dz * dz;
            if best.is_none_or(|(_, _, nearest)| d < nearest) {
                let face = FACES[axis][high];
                best = Some((p, face, d));
            }
        }
    }
    best.map(|(p, face, _)| (p, face))
}

fn gap_squared(bb: &Aabb, p: Point) -> f64 {
    let dx = (bb.min_x - p[0]).max(p[0] - bb.max_x).max(0.0);
    let dy = (bb.min_y - p[1]).max(p[1] - bb.max_y).max(0.0);
    let dz = (bb.min_z - p[2]).max(p[2] - bb.max_z).max(0.0);
    dx * dx + dy * dy + dz * dz
}

fn contains(bb: &Aabb, p: Point) -> bool {
    p[0] > bb.min_x
        && p[0] < bb.max_x
        && p[1] > bb.min_y
        && p[1] < bb.max_y
        && p[2] > bb.min_z
        && p[2] < bb.max_z
}

struct BlockTrace {
    hit: Option<(Point, [i32; 3], u8)>,
    passed: Option<Point>,
}

fn hit_block(
    world: &World,
    cell: [i32; 3],
    from: Point,
    to: Point,
    boxes: &mut Vec<Aabb>,
) -> Result<Option<(Point, u8)>, ()> {
    let state = world.block(cell[0], cell[1], cell[2]);
    let id = state.id();
    if id == 0 || is_water(id) || is_lava(id) {
        return Err(());
    }
    let origin = [f64::from(cell[0]), f64::from(cell[1]), f64::from(cell[2])];
    boxes.clear();
    if !selection_boxes(world, cell[0], cell[1], cell[2], state, boxes) {
        let mask = Aabb::new(
            origin[0] - 1.0,
            origin[1] - 1.0,
            origin[2] - 1.0,
            origin[0] + 2.0,
            origin[1] + 2.0,
            origin[2] + 2.0,
        );
        collision_boxes(world, cell[0], cell[1], cell[2], state, &mask, boxes);
    }
    let local = |p: Point| [p[0] - origin[0], p[1] - origin[1], p[2] - origin[2]];
    let (a, b) = (local(from), local(to));
    let mut best: Option<(Point, u8, f64)> = None;
    for bb in boxes.iter() {
        let Some((p, face)) = intercept_face(&bb.offset(-origin[0], -origin[1], -origin[2]), a, b)
        else {
            continue;
        };
        let d = (p[0] - a[0]) * (p[0] - a[0])
            + (p[1] - a[1]) * (p[1] - a[1])
            + (p[2] - a[2]) * (p[2] - a[2]);
        if best.is_none_or(|(_, _, nearest)| d < nearest) {
            best = Some((p, face, d));
        }
    }
    Ok(best.map(|(p, face, _)| ([p[0] + origin[0], p[1] + origin[1], p[2] + origin[2]], face)))
}

fn trace_blocks(world: &World, from: Point, to: Point, boxes: &mut Vec<Aabb>) -> BlockTrace {
    let mut trace = BlockTrace {
        hit: None,
        passed: None,
    };
    if from.iter().chain(&to).any(|v| v.is_nan()) {
        return trace;
    }
    let goal = to.map(floor_double);
    let mut cell = from.map(floor_double);
    let mut at = from;
    if let Ok(Some((pos, face))) = hit_block(world, cell, at, to, boxes) {
        trace.hit = Some((pos, cell, face));
        return trace;
    }
    for _ in 0..MAX_CELL_STEPS {
        if at.iter().any(|v| v.is_nan()) {
            trace.passed = None;
            return trace;
        }
        if cell == goal {
            return trace;
        }
        let delta = [to[0] - at[0], to[1] - at[1], to[2] - at[2]];
        let mut plane = [0.0f64; 3];
        let mut t = [999.0f64; 3];
        for axis in 0..3 {
            if goal[axis] == cell[axis] {
                continue;
            }
            let step = if goal[axis] > cell[axis] { 1.0 } else { 0.0 };
            plane[axis] = f64::from(cell[axis]) + step;
            t[axis] = (plane[axis] - at[axis]) / delta[axis];
            if t[axis] == 0.0 {
                t[axis] = -1.0e-4;
            }
        }
        let axis = if t[0] < t[1] && t[0] < t[2] {
            0
        } else if t[1] < t[2] {
            1
        } else {
            2
        };
        let scale = t[axis];
        at = [
            at[0] + delta[0] * scale,
            at[1] + delta[1] * scale,
            at[2] + delta[2] * scale,
        ];
        at[axis] = plane[axis];
        let backwards = goal[axis] < cell[axis];
        cell = at.map(floor_double);
        if backwards {
            cell[axis] -= 1;
        }
        match hit_block(world, cell, at, to, boxes) {
            Ok(Some((pos, face))) => {
                trace.hit = Some((pos, cell, face));
                return trace;
            }
            Ok(None) => {}
            Err(()) => trace.passed = Some(at),
        }
    }
    trace
}

pub fn pick(
    world: &World,
    eye: Point,
    yaw: f32,
    pitch: f32,
    creative: bool,
    targets: impl IntoIterator<Item = Target>,
    scratch: &mut Vec<Aabb>,
) -> Pick {
    let look = look_vector(yaw, pitch);
    let block_reach = if creative {
        CREATIVE_BLOCK_REACH
    } else {
        SURVIVAL_BLOCK_REACH
    };
    let trace = trace_blocks(world, eye, along(eye, look, block_reach), scratch);
    let behind = match (trace.hit, trace.passed) {
        (Some((pos, block, face)), _) => Pick::Block { pos, block, face },
        (None, Some(pos)) => Pick::Miss { pos },
        (None, None) => Pick::None,
    };
    let reach = if creative {
        CREATIVE_ENTITY_REACH
    } else {
        block_reach
    };
    let limit = match behind {
        Pick::Block { pos, .. } | Pick::Miss { pos } => distance(eye, pos),
        _ => reach,
    };
    let end = along(eye, look, reach);
    let far = (reach + 1.0) * (reach + 1.0);
    let mut nearest = limit;
    let mut best: Option<(Target, Point)> = None;
    for target in targets {
        let border = f64::from(target.border);
        let bb = target.bb.expand(border, border, border);
        if gap_squared(&bb, eye) > far {
            continue;
        }
        let hit = intercept(&bb, eye, end);
        if contains(&bb, eye) {
            if nearest >= 0.0 {
                best = Some((target, hit.unwrap_or(eye)));
                nearest = 0.0;
            }
        } else if let Some(pos) = hit {
            let d = distance(eye, pos);
            if d < nearest || nearest == 0.0 {
                best = Some((target, pos));
                nearest = d;
            }
        }
    }
    let Some((target, pos)) = best else {
        return behind;
    };
    if !creative && distance(eye, pos) > SURVIVAL_ENTITY_REACH {
        return Pick::Miss { pos };
    }
    if nearest < limit || behind == Pick::None {
        Pick::Entity {
            id: target.id,
            pos,
            player: target.player,
        }
    } else {
        behind
    }
}
