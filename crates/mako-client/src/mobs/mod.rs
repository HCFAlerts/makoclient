mod combat;
mod explosion;
mod sounds;
mod spawn;
mod species;
#[cfg(test)]
mod testing;
mod walk;

use mako_integrated_server::{SavedMob, SavedMobs, knockback_189};
use mako_physics::{Aabb, Player, Projectile, floor_double};
use mako_world::{
    Entity, EntityKind, FLAG_BURNING, FixedPos, ItemStack, MetaValue, SLOT_HELD, World, Worn,
};
use rustc_hash::FxHashSet;

pub use combat::{attack_wear, is_critical, player_damage};
use explosion::{CREEPER_POWER, blast_cells, impact};
pub use sounds::MobSound;
use spawn::{
    FAR_DESPAWN, HOSTILE_CAP, NEAR_DESPAWN, NEAR_DESPAWN_AGE, NEAR_DESPAWN_ODDS, PASSIVE_CAP,
    PASSIVE_CYCLE, SPAWN_RING, cap, chunk_pack, hostile_pack, is_day, light_at, passive_pack,
    settle_y, sky_darkness, spawn_area_chunks,
};
pub use species::Species;
use species::{ITEM_BOW, cooked, wool_colour};
use walk::{Body, Drive, Shape, column_loaded, line_of_sight, steer, step, touches_block};

use crate::net::EntityEvent;
use crate::survival::{Damage, Rng, Survival};

const FIRST_ID: i32 = 0x5000_0000;
const MAX_MOBS: usize = 160;
const MAX_ANIMALS: usize = 60;
const MAX_ARROWS: usize = 48;
const MAX_SAVED: usize = 200;
const MAX_POPULATED: usize = 20_000;
const MAX_COORD: f64 = 3.0e7;
const FIXED_SCALE: f64 = 32.0;
const OBJECT_ARROW: u8 = 60;
const HURT_RESIST: i32 = 20;
const PLAYER_HIT_TICKS: u32 = 100;
const HOSTILE_EXPERIENCE: i32 = 5;
const PASSIVE_EXPERIENCE_SPAN: u32 = 3;
const HURT_HALF: i32 = 10;
const DEATH_TICKS: u32 = 40;
const WANDER_ODDS: u32 = 120;
const WANDER_RANGE: i32 = 10;
const WANDER_TRIES: u32 = 6;
const WANDER_TIMEOUT: u32 = 240;
const ARRIVED: f64 = 0.6;
const STUCK_TICKS: u32 = 30;
const PANIC_TICKS: u32 = 60;
const PANIC_SPEED: f64 = 1.8;
const PANIC_RUN: f64 = 8.0;
const PANIC_RETARGET: u32 = 20;
const DROP_LIMIT: i32 = 3;
const FIRE_TICKS: i32 = 160;
const LAVA_TICKS: i32 = 300;
const FIRE_INTERVAL: i32 = 20;
const SUN_FIRE_ODDS: u32 = 30;
const STRIKE_COOLDOWN: u32 = 20;
const SHOT_COOLDOWN: u32 = 40;
const SHOT_RANGE: f64 = 15.0;
const SHOT_EYE_DROP: f64 = 0.1;
const ARROW_SPEED: f64 = 1.6;
const ARROW_SPREAD: f64 = 0.0075 * 6.0;
const ARROW_LIFT: f64 = 0.2;
const ARROW_REACH: f64 = 0.3;
const ARROW_LIFETIME: u32 = 200;
const ARROW_STUCK_TICKS: u32 = 40;
const FUSE_TICKS: i32 = 30;
const FUSE_START: f64 = 3.0;
const FUSE_HOLD: f64 = 7.0;
const SPIDER_BRIGHT: u8 = 9;
const SPAWN_EVERY: u64 = 5;
const TURN_RATE: f32 = 40.0;
const VOID: f64 = -64.0;
const FALL_SAFE: f32 = 3.0;

#[derive(Debug, Clone, Copy, PartialEq)]
enum Goal {
    Idle,
    Wander { to: [f64; 3], left: u32 },
}

#[derive(Debug, Clone)]
struct Mob {
    id: i32,
    species: Species,
    body: Body,
    yaw: f32,
    health: f32,
    age: u32,
    colour: u8,
    resist: i32,
    last_hurt: f32,
    burning: i32,
    dying: u32,
    gone: bool,
    goal: Goal,
    panic: u32,
    fear: [f64; 3],
    flee: [f64; 3],
    aware: bool,
    provoked: bool,
    cooldown: u32,
    fuse: i32,
    stuck: u32,
    player_hit: u32,
    synced: Option<(FixedPos, i8, bool, i32, u8)>,
}

impl Mob {
    fn new(id: i32, species: Species, pos: [f64; 3], yaw: f32) -> Self {
        Self {
            id,
            species,
            body: Body {
                pos,
                ..Body::default()
            },
            yaw,
            health: species.max_health(),
            age: 0,
            colour: 0,
            resist: 0,
            last_hurt: 0.0,
            burning: 0,
            dying: 0,
            gone: false,
            goal: Goal::Idle,
            panic: 0,
            fear: pos,
            flee: pos,
            aware: false,
            provoked: false,
            cooldown: 0,
            fuse: 0,
            stuck: 0,
            player_hit: 0,
            synced: None,
        }
    }

    fn shape(&self) -> Shape {
        let (width, height) = self.species.size();
        Shape {
            half: width / 2.0,
            height,
        }
    }

    fn eye(&self) -> [f64; 3] {
        let (_, height) = self.species.size();
        [
            self.body.pos[0],
            self.body.pos[1] + height * 0.85,
            self.body.pos[2],
        ]
    }

    fn alive(&self) -> bool {
        self.dying == 0
    }
}

#[derive(Debug, Clone, Copy)]
struct Target {
    pos: [f64; 3],
    eye: [f64; 3],
    body: Aabb,
    alive: bool,
}

enum Action {
    Strike { damage: f32, from: [f64; 3] },
    Shoot { from: [f64; 3], to: [f64; 3] },
    Explode { id: i32, at: [f64; 3] },
}

struct Death {
    species: Species,
    colour: u8,
    at: [f64; 3],
    burning: bool,
    by_player: bool,
}

struct Arrow {
    id: i32,
    shot: Projectile,
    age: u32,
    stuck: u32,
}

pub struct Mobs {
    list: Vec<Mob>,
    arrows: Vec<Arrow>,
    populated: FxHashSet<(i32, i32)>,
    rng: Rng,
    chunk_seed: u64,
    next: i32,
    ticks: u64,
    chunks: usize,
    scratch: Vec<Aabb>,
    actions: Vec<Action>,
    deaths: Vec<Death>,
    events: Vec<(i32, EntityEvent)>,
    sounds: Vec<MobSound>,
    gone: Vec<i32>,
    spawning: bool,
}

impl Default for Mobs {
    fn default() -> Self {
        Self::seeded(Rng::from_clock())
    }
}

fn fixed(pos: [f64; 3]) -> FixedPos {
    let scaled = |v: f64| (v * FIXED_SCALE).round() as i32;
    FixedPos {
        x: scaled(pos[0]),
        y: scaled(pos[1]),
        z: scaled(pos[2]),
    }
}

fn chunk_rng(seed: u64, (x, z): (i32, i32)) -> Rng {
    let mut mixed = seed
        ^ u64::from(x as u32).wrapping_mul(0x9E37_79B9_7F4A_7C15)
        ^ u64::from(z as u32).wrapping_mul(0xC2B2_AE3D_27D4_EB4F);
    mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    Rng::new(mixed ^ (mixed >> 31))
}

fn angle_byte(degrees: f32) -> i8 {
    ((degrees * 256.0 / 360.0).floor() as i32 & 255) as u8 as i8
}

fn wrap(angle: f32) -> f32 {
    (angle + 180.0).rem_euclid(360.0) - 180.0
}

fn turn(from: f32, to: f32, limit: f32) -> f32 {
    wrap(from + wrap(to - from).clamp(-limit, limit))
}

fn facing(dx: f64, dz: f64) -> f32 {
    (dz.atan2(dx).to_degrees() - 90.0) as f32
}

fn distance(a: [f64; 3], b: [f64; 3]) -> f64 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

impl Mobs {
    pub fn seeded(mut rng: Rng) -> Self {
        let chunk_seed = u64::from(rng.next_u32()) << 32 | u64::from(rng.next_u32());
        Self {
            list: Vec::new(),
            arrows: Vec::new(),
            populated: FxHashSet::default(),
            rng,
            chunk_seed,
            next: 0,
            ticks: 0,
            chunks: 0,
            scratch: Vec::new(),
            actions: Vec::new(),
            deaths: Vec::new(),
            events: Vec::new(),
            sounds: Vec::new(),
            gone: Vec::new(),
            spawning: true,
        }
    }

    pub fn stop_spawning(&mut self) {
        self.spawning = false;
    }

    pub fn clear(&mut self) {
        *self = Self::seeded(Rng::from_clock());
    }

    #[cfg(test)]
    pub fn len(&self) -> usize {
        self.list.len()
    }

    pub fn drain_events(&mut self) -> impl Iterator<Item = (i32, EntityEvent)> + '_ {
        self.events.drain(..)
    }

    pub fn drain_sounds(&mut self) -> impl Iterator<Item = MobSound> + '_ {
        self.sounds.drain(..)
    }

    fn count(&self, hostile: bool) -> usize {
        self.list
            .iter()
            .filter(|mob| mob.species.is_hostile() == hostile)
            .count()
    }

    pub fn add(&mut self, species: Species, pos: [f64; 3]) -> Option<i32> {
        if self.list.len() >= MAX_MOBS {
            return None;
        }
        let id = FIRST_ID + self.next;
        self.next += 1;
        let yaw = (self.rng.unit() * 360.0) as f32 - 180.0;
        let mut mob = Mob::new(id, species, pos, yaw);
        if species == Species::Sheep {
            mob.colour = wool_colour(self.rng.below(1000));
        }
        self.list.push(mob);
        Some(id)
    }

    pub fn populate(&mut self, world: &World, chunk: (i32, i32), time: u64) {
        if !self.spawning || !self.populated.insert(chunk) || self.count(false) >= MAX_ANIMALS {
            return;
        }
        let darkness = sky_darkness(time);
        let mut rng = chunk_rng(self.chunk_seed, chunk);
        if let Some(pack) = chunk_pack(world, &mut rng, chunk, darkness, &mut self.scratch) {
            for spot in pack.spots {
                self.add(pack.species, spot);
            }
        }
    }

    fn spawn_cycle(&mut self, world: &World, target: &Target, time: u64) {
        if !self.spawning {
            return;
        }
        if self.ticks.is_multiple_of(20) {
            self.chunks = spawn_area_chunks(world, target.pos);
        }
        let darkness = sky_darkness(time);
        if self.ticks.is_multiple_of(SPAWN_EVERY)
            && target.alive
            && self.count(true) < cap(HOSTILE_CAP, self.chunks)
            && let Some(pack) = hostile_pack(
                world,
                &mut self.rng,
                target.pos,
                darkness,
                &mut self.scratch,
            )
        {
            for spot in pack.spots {
                if self.count(true) < cap(HOSTILE_CAP, self.chunks) {
                    self.add(pack.species, spot);
                }
            }
        }
        if self.ticks.is_multiple_of(PASSIVE_CYCLE)
            && self.count(false) < cap(PASSIVE_CAP, self.chunks)
        {
            let angle = self.rng.unit() * std::f64::consts::TAU;
            let radius = SPAWN_RING.0 + self.rng.unit() * (SPAWN_RING.1 - SPAWN_RING.0);
            let x = floor_double(target.pos[0] + angle.cos() * radius);
            let z = floor_double(target.pos[2] + angle.sin() * radius);
            if column_loaded(world, f64::from(x), f64::from(z))
                && let Some(y) = settle_y(world, x, z, floor_double(target.pos[1]), 24, 24)
                && let Some(pack) =
                    passive_pack(world, &mut self.rng, [x, y, z], darkness, &mut self.scratch)
            {
                for spot in pack.spots {
                    if self.count(false) < cap(PASSIVE_CAP, self.chunks) {
                        self.add(pack.species, spot);
                    }
                }
            }
        }
    }

    pub fn tick(
        &mut self,
        world: &mut World,
        player: &mut Player,
        survival: &mut Survival,
        changed: &mut Vec<[i32; 3]>,
    ) {
        self.ticks += 1;
        let time = survival.time_of_day();
        let target = Target {
            pos: [player.x, player.y, player.z],
            eye: player.eye_position(),
            body: player.bb,
            alive: survival.is_survival() && !survival.vitals().is_dead(),
        };
        self.spawn_cycle(world, &target, time);
        self.actions.clear();
        let darkness = sky_darkness(time);
        let mut list = std::mem::take(&mut self.list);
        for mob in &mut list {
            self.update(mob, world, &target, time, darkness);
        }
        self.list = list;
        self.settle_deaths(world, survival);
        self.run_actions(world, player, survival, changed);
        self.fly_arrows(world, player, survival, &target);
        self.sync(world);
    }

    fn update(&mut self, mob: &mut Mob, world: &World, target: &Target, time: u64, darkness: u8) {
        mob.age += 1;
        mob.resist = (mob.resist - 1).max(0);
        mob.player_hit = mob.player_hit.saturating_sub(1);
        mob.cooldown = mob.cooldown.saturating_sub(1);
        if mob.gone {
            return;
        }
        let shape = mob.shape();
        if mob.dying > 0 {
            mob.dying += 1;
            let _ = step(
                world,
                &mut self.scratch,
                shape,
                &mut mob.body,
                Drive::default(),
            );
            return;
        }
        if !column_loaded(world, mob.body.pos[0], mob.body.pos[2]) {
            return;
        }
        let to_player = distance(mob.body.pos, target.pos);
        if mob.species.is_hostile()
            && (to_player > FAR_DESPAWN
                || (to_player > NEAR_DESPAWN
                    && mob.age > NEAR_DESPAWN_AGE
                    && self.rng.one_in(NEAR_DESPAWN_ODDS)))
        {
            mob.gone = true;
            return;
        }
        if mob.body.pos[1] < VOID {
            self.hurt_mob(mob, 4.0);
        }
        self.burn(mob, world, time);
        if !mob.alive() {
            return;
        }
        let drive = self.think(mob, world, target, darkness);
        let before = mob.body.pos;
        if let Some(landing) = step(world, &mut self.scratch, shape, &mut mob.body, drive) {
            let damage = (landing.fall - FALL_SAFE).ceil();
            if damage >= 1.0 {
                self.hurt_mob(mob, damage);
            }
        }
        let moved = (mob.body.pos[0] - before[0]).hypot(mob.body.pos[2] - before[2]);
        if drive.push != [0.0; 2] && moved < 0.01 {
            mob.stuck += 1;
        } else {
            mob.stuck = 0;
        }
    }

    fn burn(&mut self, mob: &mut Mob, world: &World, time: u64) {
        let shape = mob.shape();
        let bb = walk::bounds(mob.body.pos, shape).contract(0.1, 0.1, 0.1);
        if touches_block(world, &bb, &[10, 11]) {
            mob.burning = mob.burning.max(LAVA_TICKS);
            if mob.age.is_multiple_of(HURT_HALF as u32) {
                self.hurt_mob(mob, 4.0);
            }
        } else if touches_block(world, &bb, &[51]) {
            mob.burning = mob.burning.max(FIRE_TICKS);
        }
        if mob.species.burns_in_daylight()
            && is_day(time)
            && !mob.body.in_water
            && self.rng.one_in(SUN_FIRE_ODDS)
        {
            let head = floor_double(mob.body.pos[1] + shape.height);
            let [x, _, z] = mob.body.pos.map(floor_double);
            if world.sky_light_at(x, head, z) >= 15 {
                mob.burning = mob.burning.max(FIRE_TICKS);
            }
        }
        if mob.body.in_water {
            mob.burning = 0;
        }
        if mob.burning > 0 {
            if mob.burning % FIRE_INTERVAL == 0 {
                self.hurt_mob(mob, 1.0);
            }
            mob.burning -= 1;
        }
    }

    fn hurt_mob(&mut self, mob: &mut Mob, amount: f32) {
        if !mob.alive() {
            return;
        }
        mob.health -= amount;
        self.events.push((mob.id, EntityEvent::Hurt));
        let event = if mob.health <= 0.0 {
            sounds::death_event(mob.species)
        } else {
            sounds::hurt_event(mob.species)
        };
        let (first, second) = (self.rng.unit() as f32, self.rng.unit() as f32);
        self.sounds
            .push(sounds::sound(event, mob.body.pos, false, first, second));
        if mob.health <= 0.0 {
            self.kill(mob);
        }
    }

    fn kill(&mut self, mob: &mut Mob) {
        mob.health = 0.0;
        mob.dying = 1;
        mob.fuse = 0;
        self.events.push((mob.id, EntityEvent::Death));
        self.deaths.push(Death {
            species: mob.species,
            colour: mob.colour,
            at: [mob.body.pos[0], mob.body.pos[1] + 0.3, mob.body.pos[2]],
            burning: mob.burning > 0,
            by_player: mob.player_hit > 0,
        });
    }

    fn think(&mut self, mob: &mut Mob, world: &World, target: &Target, darkness: u8) -> Drive {
        let species = mob.species;
        let shape = mob.shape();
        let pos = mob.body.pos;
        let pull = species.speed();
        let climb = species.climbs();
        let glide = species.glides();
        let mut prey = None;
        if species.is_hostile() && target.alive {
            let range = species.follow_range();
            let seen = distance(pos, target.pos);
            let [x, y, z] = pos.map(floor_double);
            let calm = species == Species::Spider
                && !mob.provoked
                && light_at(world, x, y, z, darkness) >= SPIDER_BRIGHT;
            if !calm && seen <= range && (mob.aware || line_of_sight(world, mob.eye(), target.eye))
            {
                mob.aware = true;
                prey = Some(seen);
            } else {
                mob.aware = false;
            }
        } else {
            mob.aware = false;
        }
        if mob.fuse > 0 && prey.is_none_or(|seen| seen > FUSE_HOLD) {
            mob.fuse -= 1;
        }
        let Some(seen) = prey else {
            return self.wander(mob, world, pull, shape, climb, glide);
        };
        let dx = target.pos[0] - pos[0];
        let dz = target.pos[2] - pos[2];
        mob.yaw = turn(mob.yaw, facing(dx, dz), TURN_RATE);
        let chase = || {
            let heading = steer(world, pos, target.pos, pull, shape.height, DROP_LIMIT, true);
            Drive {
                push: heading.push,
                jump: heading.jump,
                climb,
                glide,
            }
        };
        match species {
            Species::Zombie | Species::Spider => {
                let reach = shape.half + 0.3 + 0.9;
                let level = target.body.min_y < pos[1] + shape.height + 0.3
                    && target.body.max_y > pos[1] - 0.3;
                if dx.hypot(dz) <= reach && level {
                    if mob.cooldown == 0 {
                        mob.cooldown = STRIKE_COOLDOWN;
                        self.events.push((mob.id, EntityEvent::Swing));
                        self.actions.push(Action::Strike {
                            damage: species.melee_damage(),
                            from: pos,
                        });
                    }
                    Drive {
                        climb,
                        ..Drive::default()
                    }
                } else {
                    chase()
                }
            }
            Species::Skeleton => {
                let sight = line_of_sight(world, mob.eye(), target.eye);
                if seen <= SHOT_RANGE && sight {
                    if mob.cooldown == 0 {
                        mob.cooldown = SHOT_COOLDOWN;
                        self.events.push((mob.id, EntityEvent::Swing));
                        let eye = mob.eye();
                        self.actions.push(Action::Shoot {
                            from: [eye[0], eye[1] - SHOT_EYE_DROP, eye[2]],
                            to: [
                                target.pos[0],
                                target.body.min_y + (target.body.max_y - target.body.min_y) / 3.0,
                                target.pos[2],
                            ],
                        });
                    }
                    Drive::default()
                } else {
                    chase()
                }
            }
            Species::Creeper => {
                let swelling = seen < FUSE_START || (mob.fuse > 0 && seen < FUSE_HOLD);
                if swelling {
                    mob.fuse += 1;
                    if mob.fuse >= FUSE_TICKS {
                        self.actions.push(Action::Explode {
                            id: mob.id,
                            at: [pos[0], pos[1] + shape.height / 2.0, pos[2]],
                        });
                    }
                    Drive::default()
                } else {
                    chase()
                }
            }
            _ => Drive::default(),
        }
    }

    fn wander(
        &mut self,
        mob: &mut Mob,
        world: &World,
        pull: f64,
        shape: Shape,
        climb: bool,
        glide: bool,
    ) -> Drive {
        let pos = mob.body.pos;
        if mob.panic > 0 {
            mob.panic -= 1;
            if mob.panic % PANIC_RETARGET == PANIC_RETARGET - 1 {
                let away = [pos[0] - mob.fear[0], pos[2] - mob.fear[2]];
                let length = away[0].hypot(away[1]).max(0.001);
                let jitter = (self.rng.unit() - 0.5) * 3.0;
                mob.flee = [
                    pos[0] + away[0] / length * PANIC_RUN + jitter,
                    pos[1],
                    pos[2] + away[1] / length * PANIC_RUN - jitter,
                ];
            }
            let to = mob.flee;
            let heading = steer(
                world,
                pos,
                to,
                pull * PANIC_SPEED,
                shape.height,
                DROP_LIMIT,
                false,
            );
            if heading.push != [0.0; 2] {
                mob.yaw = turn(mob.yaw, facing(heading.push[0], heading.push[1]), TURN_RATE);
            }
            return Drive {
                push: heading.push,
                jump: heading.jump,
                climb,
                glide,
            };
        }
        match mob.goal {
            Goal::Idle => {
                if self.rng.one_in(WANDER_ODDS)
                    && let Some(to) = self.wander_target(world, pos)
                {
                    mob.goal = Goal::Wander {
                        to,
                        left: WANDER_TIMEOUT,
                    };
                }
                Drive {
                    climb,
                    glide,
                    ..Drive::default()
                }
            }
            Goal::Wander { to, left } => {
                let near = (to[0] - pos[0]).hypot(to[2] - pos[2]) < ARRIVED;
                let heading = steer(world, pos, to, pull * 0.6, shape.height, DROP_LIMIT, false);
                if near || left == 0 || heading.blocked || mob.stuck > STUCK_TICKS {
                    mob.goal = Goal::Idle;
                    mob.stuck = 0;
                    return Drive {
                        climb,
                        glide,
                        ..Drive::default()
                    };
                }
                mob.goal = Goal::Wander { to, left: left - 1 };
                mob.yaw = turn(mob.yaw, facing(heading.push[0], heading.push[1]), TURN_RATE);
                Drive {
                    push: heading.push,
                    jump: heading.jump,
                    climb,
                    glide,
                }
            }
        }
    }

    fn wander_target(&mut self, world: &World, from: [f64; 3]) -> Option<[f64; 3]> {
        for _ in 0..WANDER_TRIES {
            let x = floor_double(from[0]) + self.rng.below(2 * WANDER_RANGE as u32 + 1) as i32
                - WANDER_RANGE;
            let z = floor_double(from[2]) + self.rng.below(2 * WANDER_RANGE as u32 + 1) as i32
                - WANDER_RANGE;
            if !column_loaded(world, f64::from(x), f64::from(z)) {
                continue;
            }
            if let Some(y) = settle_y(world, x, z, floor_double(from[1]), 1, DROP_LIMIT) {
                return Some([f64::from(x) + 0.5, f64::from(y), f64::from(z) + 0.5]);
            }
        }
        None
    }

    pub fn attack(&mut self, id: i32, damage: f32, from: [f64; 3], yaw: f32, sprint: bool) -> bool {
        let Some(index) = self.list.iter().position(|mob| mob.id == id) else {
            return false;
        };
        let mut list = std::mem::take(&mut self.list);
        let hit = self.strike_mob(&mut list[index], damage, from, yaw, sprint);
        self.list = list;
        hit
    }

    fn strike_mob(
        &mut self,
        mob: &mut Mob,
        amount: f32,
        from: [f64; 3],
        yaw: f32,
        sprint: bool,
    ) -> bool {
        if !mob.alive() {
            return false;
        }
        let dealt = if mob.resist > HURT_HALF {
            if amount <= mob.last_hurt {
                return false;
            }
            let extra = amount - mob.last_hurt;
            mob.last_hurt = amount;
            extra
        } else {
            mob.last_hurt = amount;
            mob.resist = HURT_RESIST;
            amount
        };
        mob.player_hit = PLAYER_HIT_TICKS;
        let (velocity, _) = knockback_189(mob.body.vel, mob.body.pos, from, yaw, sprint);
        mob.body.vel = velocity;
        mob.body.on_ground = false;
        if mob.species.is_hostile() {
            mob.provoked = true;
            mob.aware = true;
        } else {
            mob.panic = PANIC_TICKS;
            mob.fear = from;
        }
        self.hurt_mob(mob, dealt);
        true
    }

    fn settle_deaths(&mut self, world: &mut World, survival: &mut Survival) {
        let deaths = std::mem::take(&mut self.deaths);
        for death in deaths {
            for drop in death.species.drops(death.colour) {
                let count = self.rng.between(drop.low, drop.high);
                if count == 0 {
                    continue;
                }
                let item = if death.burning {
                    cooked(drop.item)
                } else {
                    drop.item
                };
                let stack = ItemStack::new(item, count as u8, drop.damage);
                survival.drop_stack(world, stack, death.at);
            }
            if death.by_player {
                let amount = if death.species.is_hostile() {
                    HOSTILE_EXPERIENCE
                } else {
                    1 + self.rng.below(PASSIVE_EXPERIENCE_SPAN) as i32
                };
                survival.award_experience(world, death.at, amount);
            }
        }
        self.gone.clear();
        let entities = &world.entities;
        self.list.retain(|mob| {
            let finished = mob.gone
                || (mob.dying > 1 && entities.get(mob.id).is_none())
                || mob.dying > DEATH_TICKS;
            if finished {
                self.gone.push(mob.id);
            }
            !finished
        });
        for id in self.gone.drain(..) {
            world.entities.remove(id);
        }
    }

    fn run_actions(
        &mut self,
        world: &mut World,
        player: &mut Player,
        survival: &mut Survival,
        changed: &mut Vec<[i32; 3]>,
    ) {
        let actions = std::mem::take(&mut self.actions);
        for action in &actions {
            match *action {
                Action::Strike { damage, from } => {
                    if survival.hurt_player(world, Damage::Mob, damage) {
                        knock_player(player, from);
                    }
                }
                Action::Shoot { from, to } => self.shoot(world, from, to),
                Action::Explode { id, at } => {
                    self.explode(world, player, survival, id, at, changed)
                }
            }
        }
        self.actions = actions;
        self.actions.clear();
    }

    fn shoot(&mut self, world: &mut World, from: [f64; 3], to: [f64; 3]) {
        if self.arrows.len() >= MAX_ARROWS || self.list.len() >= MAX_MOBS {
            return;
        }
        let dx = to[0] - from[0];
        let dz = to[2] - from[2];
        let flat = dx.hypot(dz);
        let aim = [dx, to[1] - from[1] + flat * ARROW_LIFT, dz];
        let length = (aim[0] * aim[0] + aim[1] * aim[1] + aim[2] * aim[2])
            .sqrt()
            .max(1.0e-6);
        let velocity = aim.map(|v| {
            let spread = (self.rng.unit() - 0.5) * 2.0 * ARROW_SPREAD;
            (v / length + spread) * ARROW_SPEED
        });
        let packed = velocity.map(|v| (v * 8000.0).round().clamp(-32_000.0, 32_000.0) as i16);
        let Some(shot) = Projectile::spawn(OBJECT_ARROW, from, 0.0, 0.0, Some(packed)) else {
            return;
        };
        let id = FIRST_ID + self.next;
        self.next += 1;
        let mut entity = Entity::new(
            EntityKind::Object {
                kind: OBJECT_ARROW,
                data: 0,
            },
            fixed(from),
            0,
            0,
        );
        entity.velocity = packed;
        if world.entities.spawn(id, entity) {
            self.arrows.push(Arrow {
                id,
                shot,
                age: 0,
                stuck: 0,
            });
        }
    }

    fn fly_arrows(
        &mut self,
        world: &mut World,
        player: &mut Player,
        survival: &mut Survival,
        target: &Target,
    ) {
        let reach = target.body.expand(ARROW_REACH, ARROW_REACH, ARROW_REACH);
        let mut arrows = std::mem::take(&mut self.arrows);
        arrows.retain_mut(|arrow| {
            arrow.age += 1;
            arrow.shot.tick(world, &mut self.scratch);
            let at = arrow.shot.position();
            let live = !arrow.shot.is_stuck();
            let hit = live
                && target.alive
                && (reach.min_x..=reach.max_x).contains(&at[0])
                && (reach.min_y..=reach.max_y).contains(&at[1])
                && (reach.min_z..=reach.max_z).contains(&at[2]);
            if hit {
                let motion = arrow.shot.motion();
                let speed =
                    (motion[0] * motion[0] + motion[1] * motion[1] + motion[2] * motion[2]).sqrt();
                if survival.hurt_player(world, Damage::Arrow, combat::arrow_damage(speed)) {
                    knock_player(player, [at[0] - motion[0], at[1], at[2] - motion[2]]);
                }
            }
            if !live {
                arrow.stuck += 1;
            }
            let done = hit || arrow.age > ARROW_LIFETIME || arrow.stuck > ARROW_STUCK_TICKS;
            if done {
                world.entities.remove(arrow.id);
            }
            !done
        });
        self.arrows = arrows;
    }

    fn explode(
        &mut self,
        world: &mut World,
        player: &mut Player,
        survival: &mut Survival,
        id: i32,
        at: [f64; 3],
        changed: &mut Vec<[i32; 3]>,
    ) {
        if let Some(mob) = self.list.iter_mut().find(|mob| mob.id == id) {
            mob.gone = true;
        }
        world.entities.remove(id);
        let cells = blast_cells(world, at, CREEPER_POWER, &mut self.rng);
        if let Some(hit) = impact(world, at, CREEPER_POWER, &player.bb)
            && survival.hurt_player(world, Damage::Explosion, hit.damage)
        {
            player.motion_x += hit.push[0];
            player.motion_y += hit.push[1];
            player.motion_z += hit.push[2];
        }
        let mut list = std::mem::take(&mut self.list);
        for mob in &mut list {
            if mob.id == id || !mob.alive() {
                continue;
            }
            let (width, height) = mob.species.size();
            let body = walk::bounds(
                mob.body.pos,
                Shape {
                    half: width / 2.0,
                    height,
                },
            );
            if let Some(hit) = impact(world, at, CREEPER_POWER, &body) {
                for axis in 0..3 {
                    mob.body.vel[axis] += hit.push[axis];
                }
                self.hurt_mob(mob, hit.damage);
            }
        }
        self.list = list;
        survival.blast_blocks(world, &cells, CREEPER_POWER as u32, changed);
    }

    fn sync(&mut self, world: &mut World) {
        for mob in &mut self.list {
            let flags = if mob.burning > 0 { FLAG_BURNING } else { 0 };
            let lit = i32::from(mob.fuse > 0);
            let pos = fixed(mob.body.pos);
            let yaw = angle_byte(mob.yaw);
            let state = (pos, yaw, mob.body.on_ground, lit, flags);
            if mob.synced == Some(state) {
                continue;
            }
            let id = mob.id;
            if world.entities.get(id).is_none() {
                let mut entity = Entity::new(
                    EntityKind::Mob {
                        kind: mob.species.entity_kind(),
                    },
                    pos,
                    yaw,
                    0,
                );
                if mob.species == Species::Skeleton {
                    entity.equipment[SLOT_HELD] = Some(Worn::plain(ITEM_BOW));
                }
                if mob.species == Species::Sheep {
                    entity.meta[16] = i32::from(mob.colour);
                }
                if !world.entities.spawn(id, entity) {
                    continue;
                }
            } else {
                world.entities.teleport(id, pos, yaw, 0, mob.body.on_ground);
            }
            world.entities.head_look(id, yaw);
            world.entities.set_flags(id, flags);
            world.entities.set_max_health(id, mob.species.max_health());
            world
                .entities
                .apply_meta(id, 6, MetaValue::Float(mob.health));
            if mob.species == Species::Creeper {
                world.entities.apply_meta(id, 16, MetaValue::Int(lit));
            }
            mob.synced = Some(state);
        }
    }

    pub fn saved(&self, near: [f64; 3]) -> SavedMobs {
        let mut mobs: Vec<(f64, SavedMob)> = self
            .list
            .iter()
            .filter(|mob| mob.alive())
            .map(|mob| {
                (
                    distance(mob.body.pos, near),
                    SavedMob {
                        kind: i64::from(mob.species.entity_kind()),
                        position: mob.body.pos,
                        yaw: f64::from(mob.yaw),
                        health: f64::from(mob.health),
                        colour: i64::from(mob.colour),
                        burning: i64::from(mob.burning),
                        age: i64::from(mob.age),
                    },
                )
            })
            .collect();
        mobs.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut populated: Vec<[i32; 2]> = self.populated.iter().map(|&(x, z)| [x, z]).collect();
        populated.sort_unstable();
        populated.truncate(MAX_POPULATED);
        SavedMobs {
            mobs: mobs
                .into_iter()
                .take(MAX_SAVED)
                .map(|(_, mob)| mob)
                .collect(),
            populated,
        }
    }

    pub fn restore(&mut self, saved: &SavedMobs) {
        for &[x, z] in saved.populated.iter().take(MAX_POPULATED) {
            self.populated.insert((x, z));
        }
        for mob in saved.mobs.iter().take(MAX_SAVED) {
            let Some(species) = u8::try_from(mob.kind)
                .ok()
                .and_then(Species::from_entity_kind)
            else {
                continue;
            };
            let pos_ok = mob
                .position
                .iter()
                .all(|v| v.is_finite() && v.abs() <= MAX_COORD);
            if !pos_ok || !mob.health.is_finite() || mob.health <= 0.0 || !mob.yaw.is_finite() {
                continue;
            }
            let Some(id) = self.add(species, mob.position) else {
                break;
            };
            if let Some(restored) = self.list.iter_mut().find(|m| m.id == id) {
                restored.health = (mob.health as f32).min(species.max_health());
                restored.yaw = wrap(mob.yaw as f32);
                restored.colour = if species == Species::Sheep {
                    mob.colour.clamp(0, 15) as u8
                } else {
                    0
                };
                restored.burning = mob.burning.clamp(0, i64::from(LAVA_TICKS)) as i32;
                restored.age = mob.age.clamp(0, i64::from(u32::MAX / 2)) as u32;
            }
        }
    }
}

fn knock_player(player: &mut Player, from: [f64; 3]) {
    let (velocity, _) = knockback_189(
        [player.motion_x, player.motion_y, player.motion_z],
        [player.x, player.y, player.z],
        from,
        0.0,
        false,
    );
    player.motion_x = velocity[0];
    player.motion_y = velocity[1];
    player.motion_z = velocity[2];
    player.on_ground = false;
}

#[cfg(test)]
mod tests;
