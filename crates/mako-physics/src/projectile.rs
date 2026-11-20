use mako_world::{BlockState, World};

use crate::aabb::Aabb;
use crate::combat::{Point, trace_any_block_hit, trace_block_hit};
use crate::math::floor_double;
use crate::shapes::is_water;

const VELOCITY_SCALE: f64 = 8000.0;
const WATER_CONTRACT: f64 = 0.001;
const THROWN_DRAG: f32 = 0.99;
const THROWN_WATER_DRAG: f32 = 0.8;
const ARROW_GRAVITY: f32 = 0.05;
const ARROW_DRAG: f32 = 0.99;
const ARROW_WATER_DRAG: f32 = 0.6;
const ARROW_BACK_OFF: f32 = 0.05;
const ARROW_SHAKE_TICKS: i32 = 7;
const BOBBER_GRAVITY: f32 = 0.04;
const BOBBER_DRAG: f32 = 0.92;
const BOBBER_GLIDE_TICKS: u32 = 3;
const ROTATION_FOLLOW: f32 = 0.2;
const TELEPORT_IGNORE_XZ: f64 = 0.03125;
const TELEPORT_IGNORE_Y: f64 = 0.015625;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ProjectileKind {
    Arrow,
    Thrown { gravity: f32 },
    Bobber,
}

impl ProjectileKind {
    pub fn of_object(kind: u8) -> Option<Self> {
        Some(match kind {
            60 => Self::Arrow,
            61 | 62 | 65 => Self::Thrown { gravity: 0.03 },
            73 => Self::Thrown { gravity: 0.05 },
            75 => Self::Thrown { gravity: 0.07 },
            90 => Self::Bobber,
            _ => return None,
        })
    }

    fn size(self) -> f32 {
        match self {
            Self::Arrow => 0.5,
            Self::Thrown { .. } | Self::Bobber => 0.25,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ProjectileSample {
    pub position: Point,
    pub yaw: f32,
    pub pitch: f32,
    pub shake: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Glide {
    pos: Point,
    yaw: f32,
    pitch: f32,
    steps: u32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Projectile {
    kind: ProjectileKind,
    half_width: f64,
    height: f64,
    pos: Point,
    bounds: Aabb,
    prev: Point,
    motion: Point,
    yaw: f32,
    pitch: f32,
    prev_yaw: f32,
    prev_pitch: f32,
    stuck: Option<([i32; 3], BlockState)>,
    shake: i32,
    glide: Option<Glide>,
    impact: Option<Point>,
}

fn motion_angles(m: Point) -> (f32, f32) {
    let horizontal = (m[0] * m[0] + m[2] * m[2]).sqrt();
    (
        (m[0].atan2(m[2]) * 180.0 / std::f64::consts::PI) as f32,
        (m[1].atan2(horizontal) * 180.0 / std::f64::consts::PI) as f32,
    )
}

fn unwrap_towards(prev: f32, current: f32) -> f32 {
    let mut prev = prev;
    while current - prev < -180.0 {
        prev -= 360.0;
    }
    while current - prev >= 180.0 {
        prev += 360.0;
    }
    prev
}

fn wrap_degrees(angle: f32) -> f32 {
    let mut angle = angle % 360.0;
    if angle >= 180.0 {
        angle -= 360.0;
    }
    if angle < -180.0 {
        angle += 360.0;
    }
    angle
}

fn bounds_at(p: Point, half_width: f64, height: f64) -> Aabb {
    Aabb::new(
        p[0] - half_width,
        p[1],
        p[2] - half_width,
        p[0] + half_width,
        p[1] + height,
        p[2] + half_width,
    )
}

impl Projectile {
    pub fn spawn(
        object: u8,
        pos: Point,
        yaw: f32,
        pitch: f32,
        velocity: Option<[i16; 3]>,
    ) -> Option<Self> {
        let kind = ProjectileKind::of_object(object)?;
        let size = kind.size();
        let half_width = f64::from(size / 2.0);
        let height = f64::from(size);
        let mut projectile = Self {
            kind,
            half_width,
            height,
            pos,
            bounds: bounds_at(pos, half_width, height),
            prev: pos,
            motion: [0.0; 3],
            yaw,
            pitch,
            prev_yaw: 0.0,
            prev_pitch: 0.0,
            stuck: None,
            shake: 0,
            glide: None,
            impact: None,
        };
        if let Some(velocity) = velocity {
            projectile.set_velocity(velocity);
        }
        Some(projectile)
    }

    fn place(&mut self, pos: Point) {
        self.pos = pos;
        self.bounds = bounds_at(pos, self.half_width, self.height);
    }

    fn in_water(&self, world: &World) -> bool {
        let b = &self.bounds;
        let low = [b.min_x, b.min_y, b.min_z].map(|v| floor_double(v + WATER_CONTRACT));
        let high = [b.max_x, b.max_y, b.max_z].map(|v| floor_double(v - WATER_CONTRACT));
        (low[0]..=high[0]).any(|x| {
            (low[1]..=high[1])
                .any(|y| (low[2]..=high[2]).any(|z| is_water(world.block(x, y, z).id())))
        })
    }

    pub fn kind(&self) -> ProjectileKind {
        self.kind
    }

    pub fn position(&self) -> Point {
        self.pos
    }

    pub fn motion(&self) -> Point {
        self.motion
    }

    pub fn rotation(&self) -> (f32, f32) {
        (self.yaw, self.pitch)
    }

    pub fn take_impact(&mut self) -> Option<Point> {
        self.impact.take()
    }

    pub fn is_stuck(&self) -> bool {
        self.stuck.is_some()
    }

    pub fn set_velocity(&mut self, velocity: [i16; 3]) {
        self.motion = velocity.map(|v| f64::from(v) / VELOCITY_SCALE);
        if self.kind != ProjectileKind::Bobber && self.prev_yaw == 0.0 && self.prev_pitch == 0.0 {
            (self.yaw, self.pitch) = motion_angles(self.motion);
            (self.prev_yaw, self.prev_pitch) = (self.yaw, self.pitch);
        }
    }

    pub fn set_position(&mut self, pos: Point, angles: Option<(f32, f32)>) {
        let (yaw, pitch) = angles.unwrap_or((self.yaw, self.pitch));
        if self.kind == ProjectileKind::Bobber {
            self.glide = Some(Glide {
                pos,
                yaw,
                pitch,
                steps: BOBBER_GLIDE_TICKS,
            });
        } else {
            self.place(pos);
            self.yaw = yaw;
            self.pitch = pitch;
        }
    }

    pub fn teleport(&mut self, pos: Point, yaw: f32, pitch: f32) {
        let near = (self.pos[0] - pos[0]).abs() < TELEPORT_IGNORE_XZ
            && (self.pos[1] - pos[1]).abs() < TELEPORT_IGNORE_Y
            && (self.pos[2] - pos[2]).abs() < TELEPORT_IGNORE_XZ;
        if near && self.kind != ProjectileKind::Bobber {
            self.yaw = yaw;
            self.pitch = pitch;
        } else {
            self.set_position(pos, Some((yaw, pitch)));
        }
    }

    pub fn tick(&mut self, world: &World, scratch: &mut Vec<Aabb>) {
        self.prev = self.pos;
        self.prev_yaw = self.yaw;
        self.prev_pitch = self.pitch;
        match self.kind {
            ProjectileKind::Arrow => self.tick_arrow(world, scratch),
            ProjectileKind::Thrown { gravity } => {
                let end = [0, 1, 2].map(|i| self.pos[i] + self.motion[i]);
                if trace_any_block_hit(world, self.pos, end, scratch) {
                    self.impact = Some(self.pos);
                }
                self.advance();
                self.follow_motion();
                let drag = if self.in_water(world) {
                    f64::from(THROWN_WATER_DRAG)
                } else {
                    f64::from(THROWN_DRAG)
                };
                self.motion = self.motion.map(|m| m * drag);
                self.motion[1] -= f64::from(gravity);
            }
            ProjectileKind::Bobber => self.tick_bobber(),
        }
    }

    fn advance(&mut self) {
        for (p, m) in self.pos.iter_mut().zip(self.motion) {
            *p += m;
        }
        self.bounds = bounds_at(self.pos, self.half_width, self.height);
    }

    fn move_bounds(&mut self) {
        let [x, y, z] = self.motion;
        self.bounds = bounds_at(self.pos, self.half_width, self.height).offset(x, y, z);
        let b = &self.bounds;
        self.pos = [
            (b.min_x + b.max_x) / 2.0,
            b.min_y,
            (b.min_z + b.max_z) / 2.0,
        ];
    }

    fn follow_motion(&mut self) {
        let (yaw, pitch) = motion_angles(self.motion);
        self.prev_yaw = unwrap_towards(self.prev_yaw, yaw);
        self.prev_pitch = unwrap_towards(self.prev_pitch, pitch);
        self.yaw = self.prev_yaw + (yaw - self.prev_yaw) * ROTATION_FOLLOW;
        self.pitch = self.prev_pitch + (pitch - self.prev_pitch) * ROTATION_FOLLOW;
    }

    fn tick_arrow(&mut self, world: &World, scratch: &mut Vec<Aabb>) {
        if self.shake > 0 {
            self.shake -= 1;
        }
        if let Some(([x, y, z], state)) = self.stuck {
            if world.block(x, y, z) == state {
                return;
            }
            self.stuck = None;
            self.motion = [0.0; 3];
        }
        let end = [
            self.pos[0] + self.motion[0],
            self.pos[1] + self.motion[1],
            self.pos[2] + self.motion[2],
        ];
        if let Some((point, block)) = trace_block_hit(world, self.pos, end, scratch) {
            let m = [0, 1, 2].map(|i| f64::from((point[i] - self.pos[i]) as f32));
            self.motion = m;
            let length = f64::from((m[0] * m[0] + m[1] * m[1] + m[2] * m[2]).sqrt() as f32);
            self.advance();
            if length > 0.0 {
                for (p, m) in self.pos.iter_mut().zip(m) {
                    *p -= m / length * f64::from(ARROW_BACK_OFF);
                }
            }
            self.stuck = Some((block, world.block(block[0], block[1], block[2])));
            self.shake = ARROW_SHAKE_TICKS;
        } else {
            self.advance();
        }
        self.follow_motion();
        let drag = if self.in_water(world) {
            f64::from(ARROW_WATER_DRAG)
        } else {
            f64::from(ARROW_DRAG)
        };
        self.motion = self.motion.map(|m| m * drag);
        self.motion[1] -= f64::from(ARROW_GRAVITY);
    }

    fn tick_bobber(&mut self) {
        if let Some(glide) = self.glide {
            let steps = f64::from(glide.steps);
            let pos = [0, 1, 2].map(|i| self.pos[i] + (glide.pos[i] - self.pos[i]) / steps);
            self.place(pos);
            self.yaw += wrap_degrees(glide.yaw - self.yaw) / glide.steps as f32;
            self.pitch += (glide.pitch - self.pitch) / glide.steps as f32;
            self.glide = (glide.steps > 1).then_some(Glide {
                steps: glide.steps - 1,
                ..glide
            });
            return;
        }
        self.move_bounds();
        self.follow_motion();
        self.motion[1] -= f64::from(BOBBER_GRAVITY);
        self.motion = self.motion.map(|m| m * f64::from(BOBBER_DRAG));
    }

    pub fn sample(&self, t: f32) -> ProjectileSample {
        let t64 = f64::from(t);
        ProjectileSample {
            position: [0, 1, 2].map(|i| self.prev[i] + (self.pos[i] - self.prev[i]) * t64),
            yaw: self.prev_yaw + (self.yaw - self.prev_yaw) * t,
            pitch: self.prev_pitch + (self.pitch - self.prev_pitch) * t,
            shake: (self.shake as f32 - t).max(0.0),
        }
    }
}
