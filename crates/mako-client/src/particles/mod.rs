mod rng;
mod spec;

use mako_physics::{Aabb, collision_boxes};
use mako_render::{BlockTiles, ParticleBatch, ParticleInstance};
use mako_world::World;

pub use rng::Rng;
pub use spec::{Behaviour, Sprite};

pub const CAP: usize = 4000;
const HALF: f64 = 0.1;
const MAX_PER_PACKET: i32 = 1000;
const NEAR_SQUARED: f64 = 256.0;
const FAR_SQUARED: f64 = 65536.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Particle {
    pub pos: [f64; 3],
    pub prev: [f64; 3],
    pub vel: [f64; 3],
    pub age: u16,
    pub max_age: u16,
    pub scale: f32,
    pub base_scale: f32,
    pub colour: [f32; 3],
    pub alpha: f32,
    pub gravity: f32,
    pub sprite: Sprite,
    pub behaviour: Behaviour,
    pub on_ground: bool,
    pub collides: bool,
    pub full_bright: bool,
    pub light: [u8; 2],
    pub light_cell: [i32; 3],
    pub seed: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Setting {
    #[default]
    All,
    Decreased,
    Minimal,
}

impl Setting {
    pub fn from_option(value: u8) -> Self {
        match value {
            1 => Self::Decreased,
            2 => Self::Minimal,
            _ => Self::All,
        }
    }
}

pub struct ParticleSystem {
    items: Vec<Particle>,
    cursor: usize,
    pub rng: Rng,
    pub setting: Setting,
    boxes: Vec<Aabb>,
    pub tiles: Option<BlockTiles>,
}

impl ParticleSystem {
    pub fn new(seed: u64) -> Self {
        Self {
            items: Vec::with_capacity(CAP),
            cursor: 0,
            rng: Rng::new(seed),
            setting: Setting::All,
            boxes: Vec::with_capacity(16),
            tiles: None,
        }
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    pub fn clear(&mut self) {
        self.items.clear();
        self.cursor = 0;
    }

    pub fn particles(&self) -> &[Particle] {
        &self.items
    }

    pub fn push(&mut self, particle: Particle) {
        if self.items.len() < CAP {
            self.items.push(particle);
        } else {
            self.items[self.cursor] = particle;
            self.cursor = (self.cursor + 1) % CAP;
        }
    }

    pub fn allowed(&mut self) -> bool {
        match self.setting {
            Setting::All => true,
            Setting::Decreased => self.rng.below(3) != 0,
            Setting::Minimal => false,
        }
    }

    pub fn in_range(eye: [f64; 3], at: [f64; 3], long_distance: bool) -> bool {
        let d = [eye[0] - at[0], eye[1] - at[1], eye[2] - at[2]];
        let squared = d[0] * d[0] + d[1] * d[1] + d[2] * d[2];
        squared <= if long_distance { FAR_SQUARED } else { NEAR_SQUARED }
    }

    pub fn clamp_count(count: i32) -> usize {
        count.clamp(0, MAX_PER_PACKET) as usize
    }

    pub fn tick(&mut self, world: &World) {
        profiling::scope!("particles tick");
        let mut i = 0;
        while i < self.items.len() {
            let mut p = self.items[i];
            let alive = step(&mut p, world, &mut self.boxes, &mut self.rng);
            if alive {
                self.items[i] = p;
                i += 1;
            } else {
                self.items.swap_remove(i);
                if self.cursor >= self.items.len() {
                    self.cursor = 0;
                }
            }
        }
    }

    pub fn fill(&self, batch: &mut ParticleBatch, partial: f64) {
        profiling::scope!("particles fill");
        batch.clear();
        let t = partial.clamp(0.0, 1.0);
        for p in &self.items {
            let position = [
                (p.prev[0] + (p.pos[0] - p.prev[0]) * t) as f32,
                (p.prev[1] + (p.pos[1] - p.prev[1]) * t) as f32,
                (p.prev[2] + (p.pos[2] - p.prev[2]) * t) as f32,
            ];
            let light = if p.full_bright {
                ParticleInstance::FULL_BRIGHT
            } else {
                ParticleInstance::lit(p.light[0], p.light[1])
            };
            let (uv, target) = match p.sprite {
                Sprite::Sheet { cell } => (spec::sheet_uv(cell), true),
                Sprite::Block { rect } => (rect, false),
            };
            let instance = ParticleInstance {
                position,
                half_size: 0.1 * p.scale,
                uv,
                color: [
                    (p.colour[0].clamp(0.0, 1.0) * 255.0) as u8,
                    (p.colour[1].clamp(0.0, 1.0) * 255.0) as u8,
                    (p.colour[2].clamp(0.0, 1.0) * 255.0) as u8,
                    (p.alpha.clamp(0.0, 1.0) * 255.0) as u8,
                ],
                light,
            };
            if target {
                batch.sheet.push(instance);
            } else {
                batch.blocks.push(instance);
            }
        }
    }
}

fn refresh_light(p: &mut Particle, world: &World) {
    let cell = [
        p.pos[0].floor() as i32,
        p.pos[1].floor() as i32,
        p.pos[2].floor() as i32,
    ];
    if cell != p.light_cell {
        p.light_cell = cell;
        p.light = [
            world.sky_light_at(cell[0], cell[1], cell[2]),
            world.block_light_at(cell[0], cell[1], cell[2]),
        ];
    }
}

fn step(p: &mut Particle, world: &World, boxes: &mut Vec<Aabb>, rng: &mut Rng) -> bool {
    p.prev = p.pos;
    p.age += 1;
    if p.age >= p.max_age {
        return false;
    }
    if !spec::tick_behaviour(p, rng) {
        return false;
    }
    p.vel[1] -= 0.04 * f64::from(p.gravity);
    if p.collides {
        move_with_collision(p, world, boxes);
    } else {
        for axis in 0..3 {
            p.pos[axis] += p.vel[axis];
        }
    }
    spec::after_move(p);
    refresh_light(p, world);
    true
}

fn move_with_collision(p: &mut Particle, world: &World, boxes: &mut Vec<Aabb>) {
    let original = p.vel;
    let [x, y, z] = p.pos;
    let mut bb = Aabb::new(x - HALF, y - HALF, z - HALF, x + HALF, y + HALF, z + HALF);
    let sweep = bb.add_coord(p.vel[0], p.vel[1], p.vel[2]);
    boxes.clear();
    let (x0, x1) = (sweep.min_x.floor() as i32, sweep.max_x.floor() as i32);
    let (y0, y1) = (sweep.min_y.floor() as i32, sweep.max_y.floor() as i32);
    let (z0, z1) = (sweep.min_z.floor() as i32, sweep.max_z.floor() as i32);
    for bx in x0..=x1 {
        for by in y0..=y1 {
            for bz in z0..=z1 {
                let state = world.block(bx, by, bz);
                collision_boxes(world, bx, by, bz, state, &sweep, boxes);
            }
        }
    }
    let mut dy = p.vel[1];
    for b in boxes.iter() {
        dy = b.calculate_y_offset(&bb, dy);
    }
    bb = bb.offset(0.0, dy, 0.0);
    let mut dx = p.vel[0];
    for b in boxes.iter() {
        dx = b.calculate_x_offset(&bb, dx);
    }
    bb = bb.offset(dx, 0.0, 0.0);
    let mut dz = p.vel[2];
    for b in boxes.iter() {
        dz = b.calculate_z_offset(&bb, dz);
    }
    bb = bb.offset(0.0, 0.0, dz);
    p.pos = [
        (bb.min_x + bb.max_x) * 0.5,
        (bb.min_y + bb.max_y) * 0.5,
        (bb.min_z + bb.max_z) * 0.5,
    ];
    p.on_ground = original[1] != dy && original[1] < 0.0;
    if original[0] != dx {
        p.vel[0] = 0.0;
    }
    if original[1] != dy {
        p.vel[1] = 0.0;
    }
    if original[2] != dz {
        p.vel[2] = 0.0;
    }
}
