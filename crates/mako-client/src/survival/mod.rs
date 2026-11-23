pub(crate) mod anvil;
pub(crate) mod bed;
mod clock;
pub(crate) mod difficulty;
mod drops;
pub(crate) mod enchanting;
pub(crate) mod enchantments;
mod experience;
mod field;
mod food;
mod inhabited;
mod orbs;
mod persist;
pub(crate) mod rng;
pub(crate) mod special;
pub(crate) mod tiles;
mod vitals;

use mako_integrated_server::{PlayerData, SavedExperience, SavedTiles};
use mako_inventory::items::armor_points;
use mako_physics::{
    Aabb, Clicker, Player, eye_medium, fall_damage, floor_double, landing_multiplier, unbroken_wear,
};
use mako_world::inventory::{ARMOR_SLOTS, ARMOR_START, PLAYER_WINDOW_SLOTS};
use mako_world::item_data::max_damage;
use mako_world::tiles::WALL_SIGN;
use mako_world::{BlockState, ColumnPos, ItemStack, Medium, SectionPos, World};

use clock::TickClock;
use drops::{Loot, block_drops};
use experience::Experience;
pub use field::Pickup;
use field::{DEATH_PICKUP_DELAY, DropField, PICKUP_DELAY};
use food::meal_of;
use inhabited::Inhabited;
use orbs::OrbField;
pub(crate) use rng::Rng;
pub use tiles::LocalTiles;
pub use vitals::{Damage, Vitals};
use vitals::{Exertion, Surroundings};

const SPREAD: f64 = 0.5;
const POP: f64 = 0.2;
const MAX_CASCADE: usize = 64;
const DEATH_SPREAD: f64 = 0.3;
const DEATH_HEIGHT: f64 = 1.3;
const FEET_PROBE: f64 = 0.2;
const JUMP_SPEED: f64 = 0.3;
const LAVA: [u16; 2] = [10, 11];
const FIRE: [u16; 1] = [51];
const BLAST_TOOL: u16 = 278;
const ENCHANT_SILK_TOUCH: i16 = 33;
const ENCHANT_UNBREAKING: i16 = 34;
const TOSS_SPEED: f64 = 0.3;
const TOSS_LIFT: f64 = 0.1;
const TOSS_WOBBLE: f64 = 0.02;
const TOSS_WOBBLE_UP: f64 = 0.1;
const TOSS_EYE_DROP: f64 = 0.3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Survival,
    Creative,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Wake {
    pub at: [f64; 3],
    pub skipped_night: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Sleep {
    bed: [i32; 3],
    ticks: u32,
}

#[derive(Debug, Default)]
struct Track {
    fall_seen: f32,
    was_on_ground: bool,
    last: Option<[f64; 3]>,
}

pub struct Survival {
    mode: Mode,
    rng: Rng,
    drops: DropField,
    clock: TickClock,
    inhabited: Inhabited,
    vitals: Vitals,
    track: Track,
    spawn: [f64; 3],
    tiles: LocalTiles,
    xp: Experience,
    orbs: OrbField,
    orb_sounds: u32,
    orb_flights: Vec<Pickup>,
    dirty: Vec<SectionPos>,
    keep_inventory: bool,
    enchant_seed: i32,
    difficulty: u8,
    thundering: bool,
    bed: Option<[i32; 3]>,
    sleep: Option<Sleep>,
    wake: Option<Wake>,
    bed_missing: bool,
}

impl Survival {
    pub fn new(mode: Mode, spawn: [f64; 3], time_of_day: Option<u64>) -> Self {
        let mut rng = Rng::from_clock();
        let enchant_seed = rng.next_u32() as i32;
        Self {
            mode,
            rng,
            drops: DropField::default(),
            clock: time_of_day.map_or_else(TickClock::default, TickClock::at),
            inhabited: Inhabited::default(),
            vitals: Vitals::default(),
            track: Track::default(),
            spawn,
            tiles: LocalTiles::default(),
            xp: Experience::default(),
            orbs: OrbField::default(),
            orb_sounds: 0,
            orb_flights: Vec::new(),
            dirty: Vec::new(),
            keep_inventory: false,
            enchant_seed,
            difficulty: difficulty::NORMAL,
            thundering: false,
            bed: None,
            sleep: None,
            wake: None,
            bed_missing: false,
        }
    }

    pub fn is_survival(&self) -> bool {
        self.mode == Mode::Survival
    }

    pub fn set_mode(&mut self, mode: Mode) {
        self.mode = mode;
    }

    pub fn set_time(&mut self, ticks: u64) {
        self.clock.set(ticks);
    }

    pub fn add_time(&mut self, ticks: u64) {
        self.clock.add(ticks);
    }

    pub fn set_daylight_cycle(&mut self, on: bool) {
        self.clock.set_frozen(!on);
    }

    pub fn set_difficulty(&mut self, difficulty: u8) {
        self.difficulty = difficulty.min(difficulty::HARD);
    }

    pub fn set_thundering(&mut self, thundering: bool) {
        self.thundering = thundering;
    }

    pub fn sleeping_in(&self) -> Option<[i32; 3]> {
        self.sleep.map(|sleep| sleep.bed)
    }

    pub fn take_wake(&mut self) -> Option<Wake> {
        self.wake.take()
    }

    pub fn take_bed_missing(&mut self) -> bool {
        std::mem::take(&mut self.bed_missing)
    }

    pub fn try_sleep(
        &mut self,
        world: &World,
        player: &Player,
        clicked: [i32; 3],
        monsters_near: bool,
    ) -> Result<[f64; 3], bed::Refusal> {
        let head = bed::head_of(world, clicked).ok_or(bed::Refusal::Busy)?;
        if self.sleep.is_some() || (self.is_survival() && self.vitals.is_dead()) {
            return Err(bed::Refusal::Busy);
        }
        if !bed::may_sleep(self.clock.time_of_day(), self.thundering) {
            return Err(bed::Refusal::NotNow);
        }
        if !bed::in_reach([player.x, player.y, player.z], head) {
            return Err(bed::Refusal::TooFar);
        }
        if monsters_near {
            return Err(bed::Refusal::NotSafe);
        }
        if self.is_survival() && self.vitals.is_burning() {
            return Err(bed::Refusal::Busy);
        }
        self.sleep = Some(Sleep {
            bed: head,
            ticks: 0,
        });
        self.bed = Some(head);
        self.wake = None;
        Ok(bed::resting_spot(head))
    }

    pub fn leave_bed(&mut self, world: &World) {
        self.wake_up(world, false);
    }

    fn wake_up(&mut self, world: &World, skipped_night: bool) {
        let Some(sleep) = self.sleep.take() else {
            return;
        };
        let at = bed::standing_spot(world, sleep.bed).unwrap_or_else(|| {
            let [x, y, z] = sleep.bed;
            [f64::from(x) + 0.5, f64::from(y) + 1.0, f64::from(z) + 0.5]
        });
        self.wake = Some(Wake { at, skipped_night });
    }

    fn tick_sleep(&mut self, world: &World) {
        let Some(sleep) = self.sleep.as_mut() else {
            return;
        };
        if self.vitals.is_dead() || !bed::is_bed(world, sleep.bed) {
            self.wake_up(world, false);
            return;
        }
        sleep.ticks = (sleep.ticks + 1).min(bed::SLEEP_TICKS);
        if sleep.ticks >= bed::SLEEP_TICKS {
            let morning = bed::next_morning(self.clock.total());
            self.clock.set(morning);
            self.wake_up(world, true);
        } else if !bed::may_sleep(self.clock.time_of_day(), self.thundering) {
            self.wake_up(world, false);
        }
    }

    pub fn place_held_bed(
        &mut self,
        world: &mut World,
        block: [i32; 3],
        face: u8,
        yaw: f32,
    ) -> bool {
        if world
            .inventory
            .held()
            .is_none_or(|held| held.item != bed::BED_ITEM)
        {
            return false;
        }
        if bed::place(world, block, face, yaw, &mut self.dirty).is_none() {
            return false;
        }
        if self.is_survival() {
            let emptied = world.inventory.held_mut().is_some_and(|held| {
                held.count = held.count.saturating_sub(1);
                held.count == 0
            });
            if emptied {
                world.inventory.clear_held();
            }
        }
        true
    }

    pub fn set_keep_inventory(&mut self, keep: bool) {
        self.keep_inventory = keep;
    }

    pub fn add_experience(&mut self, points: i32) {
        self.xp.add(points);
    }

    pub fn add_levels(&mut self, levels: i32) {
        self.xp.add_levels(levels);
    }

    pub fn heal(&mut self, amount: f32) {
        if self.is_survival() {
            self.vitals.heal(amount);
        }
    }

    pub fn kill(&mut self, world: &mut World, player: &Player) {
        if self.vitals.is_dead() {
            return;
        }
        self.vitals.kill();
        self.die(world, player);
    }

    pub fn vitals(&self) -> &Vitals {
        &self.vitals
    }

    pub fn time_of_day(&self) -> u64 {
        self.clock.time_of_day()
    }

    pub fn total_ticks(&self) -> u64 {
        self.clock.total()
    }

    pub fn inhabited_ticks(&self, pos: ColumnPos) -> u64 {
        self.inhabited.at(pos)
    }

    pub fn set_view_distance(&mut self, chunks: u8) {
        self.inhabited.set_radius(chunks);
    }

    pub fn spawn_cell(&self) -> [i32; 3] {
        self.spawn.map(|v| v.floor() as i32)
    }

    pub fn tiles(&self) -> &LocalTiles {
        &self.tiles
    }

    pub fn tiles_mut(&mut self) -> &mut LocalTiles {
        &mut self.tiles
    }

    pub fn saved_tiles(&self) -> SavedTiles {
        self.tiles.saved()
    }

    pub fn restore_tiles(&mut self, saved: &SavedTiles) {
        self.tiles = LocalTiles::restored(saved);
    }

    pub fn take_dirty(&mut self) -> Vec<SectionPos> {
        std::mem::take(&mut self.dirty)
    }

    pub fn snapshot(&self, world: &World, near: [f64; 3]) -> PlayerData {
        let dead = self.is_survival() && self.vitals.is_dead();
        let lost = dead && !self.keep_inventory;
        PlayerData {
            dead,
            vitals: (!dead).then(|| self.vitals.saved()),
            selected: i64::from(world.inventory.selected()),
            inventory: if lost {
                Vec::new()
            } else {
                persist::saved_inventory(&world.inventory)
            },
            spawn: Some(self.spawn),
            drops: self.drops.saved(&world.entities, near),
            mobs: None,
            experience: (!lost).then(|| SavedExperience {
                seed: Some(i64::from(self.enchant_seed)),
                ..self.xp.saved()
            }),
            bed: self.bed,
        }
    }

    pub fn restore(&mut self, world: &mut World, data: &PlayerData) {
        if let Some(spawn) = data.spawn.filter(|spawn| persist::finite_in_range(spawn)) {
            self.spawn = spawn;
        }
        self.bed = data.bed.filter(|bed| {
            (0..mako_world::WORLD_HEIGHT).contains(&bed[1])
                && persist::finite_in_range(&[f64::from(bed[0]), f64::from(bed[2])])
        });
        self.drops.restore(&mut world.entities, &data.drops);
        if data.dead {
            world.inventory.clear();
            return;
        }
        persist::restore_inventory(&mut world.inventory, &data.inventory, data.selected);
        if let Some(saved) = &data.vitals {
            self.vitals = Vitals::restored(saved);
        }
        if let Some(saved) = &data.experience {
            self.xp = Experience::restored(saved);
            if let Some(seed) = saved.seed {
                self.enchant_seed = seed as i32;
            }
        }
    }

    pub fn enchant_seed(&self) -> i32 {
        self.enchant_seed
    }

    pub fn spend_levels(&mut self, levels: i32) {
        if self.is_survival() {
            self.xp.add_levels(-levels);
        }
    }

    pub fn enchanted(&mut self, levels: i32) {
        self.spend_levels(levels);
        self.enchant_seed = self.rng.next_u32() as i32;
    }

    pub fn roll(&mut self) -> f64 {
        self.rng.unit()
    }

    pub fn set_block(&mut self, world: &mut World, at: [i32; 3], state: BlockState) {
        world.set_block_lit(at[0], at[1], at[2], state, &mut self.dirty);
    }

    pub fn experience(&self) -> (f32, i32) {
        (self.xp.bar(), self.xp.level())
    }

    pub fn take_orb_sounds(&mut self) -> u32 {
        std::mem::take(&mut self.orb_sounds)
    }

    pub fn award_experience(&mut self, world: &mut World, at: [f64; 3], amount: i32) {
        for value in orbs::split(amount) {
            let motion = [
                (self.rng.unit() * 0.2 - 0.1) * 2.0,
                self.rng.unit() * 0.4,
                (self.rng.unit() * 0.2 - 0.1) * 2.0,
            ];
            self.orbs.spawn(&mut world.entities, value, at, motion);
        }
    }

    pub fn award_fraction(&mut self, world: &mut World, at: [f64; 3], amount: f32) {
        if !amount.is_finite() || amount <= 0.0 {
            return;
        }
        let whole = amount.floor();
        let extra = f64::from(amount - whole);
        let bonus = i32::from(extra > 0.0 && self.rng.unit() < extra);
        self.award_experience(world, at, whole as i32 + bonus);
    }

    pub fn set_paused(&mut self, paused: bool) {
        self.clock.set_paused(paused);
    }

    pub fn tick(
        &mut self,
        world: &mut World,
        player: &mut Player,
        position_of: impl Fn(i32) -> Option<[f64; 3]>,
    ) -> usize {
        self.clock.tick();
        self.tick_sleep(world);
        self.inhabited.tick(world, [player.x, player.z]);
        self.tiles.tick(world, &mut self.dirty);
        if self.is_survival() {
            if self.vitals.is_dead() {
                return 0;
            }
            let armor = worn_armor(world);
            self.land(world, player, armor);
            self.exert(player);
            let health = self.vitals.health();
            self.vitals
                .tick(surroundings(world, player), armor, self.difficulty);
            if self.vitals.health() < health {
                self.wake_up(world, false);
            }
            player.food_level = self.vitals.food();
            if self.vitals.is_dead() {
                self.die(world, player);
                return 0;
            }
        }
        let picked = self.drops.tick(
            &mut world.entities,
            &mut world.inventory,
            &player.bb,
            &position_of,
        );
        if let Some((value, at)) = self
            .orbs
            .tick(&mut world.entities, &player.bb, &position_of)
        {
            self.xp.add(value);
            self.orb_sounds += 1;
            self.orb_flights.push(Pickup::Orb {
                at,
                value: value.min(i32::from(i16::MAX)) as i16,
            });
        }
        picked
    }

    pub fn take_pickups(&mut self) -> Vec<Pickup> {
        let mut flights = self.drops.take_pickups();
        flights.append(&mut self.orb_flights);
        flights
    }

    pub fn finish_meal(&mut self, world: &mut World, clicker: &mut Clicker) -> bool {
        if !self.is_survival() || clicker.use_ticks().is_none_or(|ticks| ticks.remaining > 0) {
            return false;
        }
        let Some(meal) = world.inventory.held().and_then(|stack| meal_of(stack.item)) else {
            return false;
        };
        clicker.finish_use();
        self.vitals.eat(meal.food, meal.saturation);
        let emptied = world.inventory.held_mut().is_some_and(|stack| {
            stack.count = stack.count.saturating_sub(1);
            stack.count == 0
        });
        if emptied {
            world.inventory.clear_held();
        }
        true
    }

    pub fn attacked(&mut self) {
        if self.is_survival() {
            self.vitals.exert(Exertion::Attack);
        }
    }

    pub fn bed(&self) -> Option<[i32; 3]> {
        self.bed
    }

    pub fn respawn(&mut self, world: &mut World, bed_surroundings: Option<&World>) -> [f64; 3] {
        self.vitals.respawn();
        self.track = Track::default();
        self.sleep = None;
        self.wake = None;
        world.effects.clear();
        if let Some(head) = self.bed {
            if let Some(at) = bed::standing_spot(bed_surroundings.unwrap_or(world), head) {
                return at;
            }
            self.bed = None;
            self.bed_missing = true;
        }
        self.spawn
    }

    fn land(&mut self, world: &World, player: &Player, armor: i32) {
        let distance = std::mem::replace(&mut self.track.fall_seen, player.fall_distance);
        if !player.on_ground || distance <= 0.0 || player.in_water || player.abilities.flying {
            return;
        }
        let below = world
            .block(
                floor_double(player.x),
                floor_double(player.y - FEET_PROBE),
                floor_double(player.z),
            )
            .id();
        let damage = fall_damage(
            distance,
            i32::from(player.effects.jump_boost),
            landing_multiplier(below, player.sneaking),
        );
        if damage > 0 {
            self.vitals.hurt(Damage::Fall, damage as f32, armor);
        }
    }

    fn die(&mut self, world: &mut World, player: &Player) {
        if self.keep_inventory {
            return;
        }
        let at = [player.x, player.y + DEATH_HEIGHT, player.z];
        let owed = self.xp.death_drop();
        self.xp = Experience::default();
        self.award_experience(world, at, owed);
        for slot in 0..PLAYER_WINDOW_SLOTS {
            let Some(stack) = world.inventory.slot(slot).cloned() else {
                continue;
            };
            let motion = [
                (self.rng.unit() - 0.5) * 2.0 * DEATH_SPREAD,
                POP,
                (self.rng.unit() - 0.5) * 2.0 * DEATH_SPREAD,
            ];
            self.drops
                .spawn(&mut world.entities, stack, at, motion, DEATH_PICKUP_DELAY);
        }
        world.inventory.clear();
    }

    pub fn after_clicks(
        &mut self,
        world: &mut World,
        clicker: &mut Clicker,
        changed: &mut Vec<[i32; 3]>,
    ) {
        let broken: Vec<_> = clicker.drain_destroyed().collect();
        for (at, state, tool) in broken {
            self.block_broken(world, at, state, tool.as_ref(), changed);
        }
    }

    fn block_broken(
        &mut self,
        world: &mut World,
        at: [i32; 3],
        state: BlockState,
        tool: Option<&ItemStack>,
        changed: &mut Vec<[i32; 3]>,
    ) {
        self.forget_tile(world, at);
        if self.is_survival() {
            let loot = block_drops(state, tool.map(|stack| stack.item), &mut self.rng);
            self.drop_loot(world, at, loot);
            if !tool.is_some_and(|stack| stack.enchantment_level(ENCHANT_SILK_TOUCH) > 0) {
                let owed = ore_experience(state.id(), &mut self.rng);
                let centre = at.map(|axis| f64::from(axis) + 0.5);
                self.award_experience(world, centre, owed);
            }
            self.vitals.exert(Exertion::BreakBlock);
        }
        self.cascade(world, at, state, changed);
    }

    fn cascade(
        &mut self,
        world: &mut World,
        at: [i32; 3],
        state: BlockState,
        changed: &mut Vec<[i32; 3]>,
    ) {
        let mut queue = vec![(at, state)];
        let mut removed = 0;
        while let Some((pos, state)) = queue.pop() {
            for neighbour in dependents(world, pos, state) {
                if removed >= MAX_CASCADE {
                    return;
                }
                let [x, y, z] = neighbour;
                let gone = world.block(x, y, z);
                world.set_block(x, y, z, BlockState::AIR);
                changed.push(neighbour);
                self.forget_tile(world, neighbour);
                removed += 1;
                if self.is_survival() {
                    let loot = block_drops(gone, None, &mut self.rng);
                    self.drop_loot(world, neighbour, loot);
                }
                queue.push((neighbour, gone));
            }
        }
    }

    pub fn hurt_player(&mut self, world: &World, source: Damage, amount: f32) -> bool {
        if !self.is_survival() {
            return false;
        }
        let amount = difficulty::scaled_damage(self.difficulty, source, amount);
        let hurt = self.vitals.hurt(source, amount, worn_armor(world));
        if hurt {
            self.wake_up(world, false);
        }
        hurt
    }

    pub fn drop_stack(&mut self, world: &mut World, stack: ItemStack, at: [f64; 3]) {
        let motion = [
            self.rng.unit() * POP - POP / 2.0,
            POP,
            self.rng.unit() * POP - POP / 2.0,
        ];
        self.drops
            .spawn(&mut world.entities, stack, at, motion, PICKUP_DELAY);
    }

    pub fn toss(&mut self, world: &mut World, stack: ItemStack, player: &Player) {
        let eye = player.eye_position();
        let yaw = f64::from(player.yaw).to_radians();
        let pitch = f64::from(player.pitch).to_radians();
        let mut motion = [
            -yaw.sin() * pitch.cos() * TOSS_SPEED,
            -pitch.sin() * TOSS_SPEED + TOSS_LIFT,
            yaw.cos() * pitch.cos() * TOSS_SPEED,
        ];
        let angle = self.rng.unit() * std::f64::consts::TAU;
        let wobble = TOSS_WOBBLE * self.rng.unit();
        motion[0] += angle.cos() * wobble;
        motion[1] += (self.rng.unit() - self.rng.unit()) * TOSS_WOBBLE_UP;
        motion[2] += angle.sin() * wobble;
        let at = [eye[0], eye[1] - TOSS_EYE_DROP, eye[2]];
        self.drops
            .spawn(&mut world.entities, stack, at, motion, DEATH_PICKUP_DELAY);
    }

    pub fn toss_held(&mut self, world: &mut World, player: &Player, whole: bool) {
        let Some(held) = world.inventory.held_mut() else {
            return;
        };
        let count = if whole { held.count } else { 1 };
        let mut thrown = held.clone();
        thrown.count = count;
        held.count -= count;
        if held.count == 0 {
            world.inventory.clear_held();
        }
        self.toss(world, thrown, player);
    }

    pub fn place_held_sign(
        &mut self,
        world: &mut World,
        block: [i32; 3],
        face: u8,
        yaw: f32,
    ) -> Option<[i32; 3]> {
        if world.inventory.held()?.item != special::SIGN_ITEM {
            return None;
        }
        let at = special::place_sign(world, block, face, yaw, &mut self.dirty)?;
        if self.is_survival() {
            let emptied = world.inventory.held_mut().is_some_and(|held| {
                held.count = held.count.saturating_sub(1);
                held.count == 0
            });
            if emptied {
                world.inventory.clear_held();
            }
        }
        Some(at)
    }

    pub fn give(&mut self, world: &mut World, stack: ItemStack, player: &Player) {
        if let Some(rest) = field::store(&mut world.inventory, stack) {
            self.toss(world, rest, player);
        }
    }

    pub fn wear_held(&mut self, world: &mut World, wear: i16) {
        if self.is_survival() {
            wear_held(world, wear, &mut self.rng);
        }
    }

    pub fn blast_blocks(
        &mut self,
        world: &mut World,
        cells: &[[i32; 3]],
        yield_odds: u32,
        changed: &mut Vec<[i32; 3]>,
    ) {
        let mut cleared = Vec::with_capacity(cells.len());
        for &[x, y, z] in cells {
            let state = world.block(x, y, z);
            if state.is_air() {
                continue;
            }
            world.set_block(x, y, z, BlockState::AIR);
            changed.push([x, y, z]);
            cleared.push(([x, y, z], state));
        }
        for (at, state) in cleared {
            self.forget_tile(world, at);
            if self.is_survival() && self.rng.one_in(yield_odds.max(1)) {
                let loot = block_drops(state, Some(BLAST_TOOL), &mut self.rng);
                self.drop_loot(world, at, loot);
            }
            self.cascade(world, at, state, changed);
        }
    }

    pub fn world_broke(&mut self, world: &mut World, at: [i32; 3], state: BlockState) {
        self.forget_tile(world, at);
        if self.is_survival() {
            let loot = block_drops(state, None, &mut self.rng);
            self.drop_loot(world, at, loot);
        }
    }

    fn drop_loot(&mut self, world: &mut World, at: [i32; 3], loot: Vec<Loot>) {
        for Loot {
            item,
            count,
            damage,
        } in loot
        {
            self.spill(world, at, ItemStack::new(item, count, damage));
        }
    }

    fn spill(&mut self, world: &mut World, at: [i32; 3], stack: ItemStack) {
        let spot = [0, 1, 2]
            .map(|axis| f64::from(at[axis]) + (1.0 - SPREAD) * 0.5 + self.rng.unit() * SPREAD);
        let motion = [
            self.rng.unit() * POP - POP / 2.0,
            POP,
            self.rng.unit() * POP - POP / 2.0,
        ];
        self.drops
            .spawn(&mut world.entities, stack, spot, motion, PICKUP_DELAY);
    }

    fn forget_tile(&mut self, world: &mut World, at: [i32; 3]) {
        for stack in self.tiles.forget(at) {
            self.spill(world, at, stack);
        }
    }

    fn exert(&mut self, player: &Player) {
        let here = [player.x, player.y, player.z];
        let moved = self.track.last.map_or([0.0; 3], |last| {
            [here[0] - last[0], here[1] - last[1], here[2] - last[2]]
        });
        let flat = moved[0].hypot(moved[2]) as f32;
        if player.in_water {
            self.vitals.exert(Exertion::Swim(
                (flat * flat + (moved[1] * moved[1]) as f32).sqrt(),
            ));
        } else if player.on_ground && player.sprinting {
            self.vitals.exert(Exertion::Sprint(flat));
        }
        if self.track.was_on_ground && !player.on_ground && player.motion_y > JUMP_SPEED {
            self.vitals.exert(if player.sprinting {
                Exertion::SprintJump
            } else {
                Exertion::Jump
            });
        }
        self.track.was_on_ground = player.on_ground;
        self.track.last = Some(here);
    }
}

fn worn_armor(world: &World) -> i32 {
    (ARMOR_START..ARMOR_START + ARMOR_SLOTS)
        .filter_map(|slot| world.inventory.slot(slot))
        .map(|stack| i32::from(armor_points(stack.item)))
        .sum()
}

fn touches(world: &World, bb: &Aabb, ids: &[u16]) -> bool {
    let (x0, x1) = (floor_double(bb.min_x), floor_double(bb.max_x));
    let (y0, y1) = (floor_double(bb.min_y), floor_double(bb.max_y));
    let (z0, z1) = (floor_double(bb.min_z), floor_double(bb.max_z));
    (x0..=x1)
        .any(|x| (y0..=y1).any(|y| (z0..=z1).any(|z| ids.contains(&world.block(x, y, z).id()))))
}

fn surroundings(world: &World, player: &Player) -> Surroundings {
    Surroundings {
        head_in_water: eye_medium(world, player.eye_position()) == Medium::Water,
        in_water: player.in_water,
        in_lava: touches(world, &player.bb.expand(-0.1, -0.4, -0.1), &LAVA),
        in_fire: touches(world, &player.bb.contract(0.001, 0.001, 0.001), &FIRE),
        y: i64::from(floor_double(player.y)),
    }
}

fn wear_held(world: &mut World, wear: i16, rng: &mut Rng) {
    let Some(stack) = world.inventory.held_mut() else {
        return;
    };
    let level = stack.enchantment_level(ENCHANT_UNBREAKING);
    let wear = unbroken_wear(wear, level, |bound| rng.below(bound));
    if wear <= 0 {
        return;
    }
    stack.damage = stack.damage.saturating_add(wear);
    if i32::from(stack.damage) > i32::from(max_damage(stack.item)) {
        world.inventory.clear_held();
    }
}

fn ore_experience(block: u16, rng: &mut Rng) -> i32 {
    let (low, high) = match block {
        16 => (0, 2),
        56 | 129 => (3, 7),
        21 => (2, 5),
        73 | 74 => (1, 5),
        153 => (2, 5),
        52 => (15, 43),
        _ => return 0,
    };
    rng.between(low, high) as i32
}

fn rests_on_below(state: BlockState) -> bool {
    let meta = state.meta();
    match state.id() {
        6
        | 31
        | 32
        | 37..=40
        | 55
        | 59
        | 63
        | 64
        | 70
        | 71
        | 72
        | 78
        | 81
        | 83
        | 104
        | 105
        | 141
        | 142
        | 171
        | 175
        | 193..=197 => true,
        50 | 75 | 76 => meta == 5,
        _ => false,
    }
}

fn is_upper_half(state: BlockState) -> bool {
    matches!(state.id(), 64 | 71 | 175 | 193..=197) && state.meta() & 8 != 0
}

fn dependents(world: &World, at: [i32; 3], state: BlockState) -> Vec<[i32; 3]> {
    let [x, y, z] = at;
    let mut out = Vec::new();
    let above = world.block(x, y + 1, z);
    if rests_on_below(above) {
        out.push([x, y + 1, z]);
    }
    let below = world.block(x, y - 1, z);
    if is_upper_half(state) && below.id() == state.id() {
        out.push([x, y - 1, z]);
    }
    if state.id() == bed::BED {
        let head = state.meta() & 8 != 0;
        let [dx, dz] = match state.meta() & 3 {
            0 => [0, 1],
            1 => [-1, 0],
            2 => [0, -1],
            _ => [1, 0],
        };
        let sign = if head { -1 } else { 1 };
        let other = [x + dx * sign, y, z + dz * sign];
        let found = world.block(other[0], other[1], other[2]);
        if found.id() == bed::BED && (found.meta() & 8 != 0) != head {
            out.push(other);
        }
    }
    for (face, [dx, _, dz]) in [
        (2, [0, 0, -1]),
        (3, [0, 0, 1]),
        (4, [-1, 0, 0]),
        (5, [1, 0, 0]),
    ] {
        let side = world.block(x + dx, y, z + dz);
        if side.id() == WALL_SIGN && side.meta() == face {
            out.push([x + dx, y, z + dz]);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use mako_physics::{ClickEnv, ClickInput, Pick};
    use mako_world::inventory::HOTBAR_START;
    use mako_world::{Column, ColumnPos, Section};

    const SPAWN: [f64; 3] = [0.5, 80.0, 0.5];

    fn world() -> World {
        let mut world = World::new();
        let mut column = Column::empty();
        column.sections[4] = Some(Section::empty());
        world.insert_column(ColumnPos { x: 0, z: 0 }, column);
        world
    }

    fn hold(world: &mut World, item: u16, count: u8) {
        world
            .inventory
            .set_slot(HOTBAR_START, Some(ItemStack::new(item, count, 0)));
    }

    fn broken(
        survival: &mut Survival,
        world: &mut World,
        at: [i32; 3],
        state: BlockState,
    ) -> Vec<[i32; 3]> {
        let mut changed = Vec::new();
        let tool = world.inventory.held().cloned();
        survival.block_broken(world, at, state, tool.as_ref(), &mut changed);
        changed
    }

    fn dropped_items(world: &World) -> Vec<(u16, u8)> {
        let mut found: Vec<_> = world
            .entities
            .iter()
            .filter_map(|(_, e)| e.equipment[mako_world::SLOT_HELD].map(|w| (w.item, e.count)))
            .collect();
        found.sort_unstable();
        found
    }

    #[test]
    fn breaking_stone_with_a_pickaxe_leaves_a_cobblestone_item() {
        let mut world = world();
        hold(&mut world, 270, 1);
        let mut survival = Survival::new(Mode::Survival, SPAWN, None);
        broken(&mut survival, &mut world, [3, 70, 3], BlockState::new(1, 0));
        assert_eq!(dropped_items(&world), vec![(4, 1)]);
    }

    fn orb_value(world: &World) -> i32 {
        world
            .entities
            .iter()
            .filter_map(|(_, e)| match e.kind {
                mako_world::EntityKind::XpOrb { count } => Some(i32::from(count)),
                _ => None,
            })
            .sum()
    }

    #[test]
    fn mining_diamond_ore_leaves_orbs_worth_three_to_seven() {
        let mut world = world();
        hold(&mut world, 257, 1);
        let mut survival = Survival::new(Mode::Survival, SPAWN, None);
        broken(
            &mut survival,
            &mut world,
            [3, 70, 3],
            BlockState::new(56, 0),
        );
        assert!((3..=7).contains(&orb_value(&world)));
    }

    #[test]
    fn plain_stone_gives_no_experience_and_silk_touch_gives_none_for_ore() {
        let mut world = world();
        hold(&mut world, 257, 1);
        let mut survival = Survival::new(Mode::Survival, SPAWN, None);
        broken(&mut survival, &mut world, [3, 70, 3], BlockState::new(1, 0));
        assert_eq!(orb_value(&world), 0);
        let mut silk = ItemStack::new(257, 1, 0);
        silk.enchantments = vec![mako_world::inventory::Enchantment { id: 33, level: 1 }];
        world.inventory.set_slot(HOTBAR_START, Some(silk));
        broken(
            &mut survival,
            &mut world,
            [3, 70, 3],
            BlockState::new(56, 0),
        );
        assert_eq!(orb_value(&world), 0);
    }

    #[test]
    fn creative_mining_gives_no_experience() {
        let mut world = world();
        let mut survival = Survival::new(Mode::Creative, SPAWN, None);
        broken(
            &mut survival,
            &mut world,
            [3, 70, 3],
            BlockState::new(56, 0),
        );
        assert_eq!(orb_value(&world), 0);
    }

    #[test]
    fn walking_into_an_orb_pays_its_points_and_a_level_follows() {
        let mut world = world();
        let mut survival = Survival::new(Mode::Survival, SPAWN, None);
        let mut player = standing(70.0);
        survival.award_experience(&mut world, [0.5, 70.0, 0.5], 9);
        assert_eq!(orb_value(&world), 9);
        for _ in 0..12 {
            survival.tick(&mut world, &mut player, |_| Some([0.5, 70.0, 0.5]));
        }
        assert_eq!(orb_value(&world), 0);
        let (bar, level) = survival.experience();
        assert_eq!(level, 1);
        assert!((bar - 2.0 / 9.0).abs() < 1e-5);
        assert!(survival.take_orb_sounds() >= 1);
    }

    #[test]
    fn a_creative_player_picks_up_items_and_orbs_after_the_delay() {
        let mut world = world();
        let mut survival = Survival::new(Mode::Creative, SPAWN, None);
        let mut player = standing(70.0);
        let spot = [0.5, 70.0, 0.5];
        survival.drop_stack(&mut world, ItemStack::new(4, 3, 0), spot);
        survival.award_experience(&mut world, spot, 9);
        for _ in 0..PICKUP_DELAY - 1 {
            survival.tick(&mut world, &mut player, |_| Some(spot));
        }
        assert_eq!(dropped_items(&world), vec![(4, 3)]);
        for _ in 0..8 {
            survival.tick(&mut world, &mut player, |_| Some(spot));
        }
        assert!(dropped_items(&world).is_empty());
        assert_eq!(orb_value(&world), 0);
        let stored = world
            .inventory
            .slot(HOTBAR_START)
            .map(|s| (s.item, s.count));
        assert_eq!(stored, Some((4, 3)));
        assert_eq!(survival.experience().1, 1);
        assert_eq!(survival.take_pickups().len(), 4);
    }

    #[test]
    fn a_thrown_item_waits_forty_ticks_before_anyone_can_take_it() {
        let mut world = world();
        let mut survival = Survival::new(Mode::Creative, SPAWN, None);
        let mut player = standing(70.0);
        survival.toss(&mut world, ItemStack::new(4, 1, 0), &player);
        let spot = [player.x, player.y + 0.3, player.z];
        for _ in 0..DEATH_PICKUP_DELAY - 1 {
            survival.tick(&mut world, &mut player, |_| Some(spot));
        }
        assert_eq!(dropped_items(&world).len(), 1);
        survival.tick(&mut world, &mut player, |_| Some(spot));
        assert!(dropped_items(&world).is_empty());
    }

    #[test]
    fn dying_drops_orbs_and_resets_the_levels() {
        let mut world = world();
        let mut survival = Survival::new(Mode::Survival, SPAWN, None);
        survival.xp.add(100);
        let level = survival.xp.level();
        let mut player = standing(70.0);
        fall_onto(&mut survival, &mut world, &mut player, 40.0);
        assert!(survival.vitals().is_dead());
        assert_eq!(orb_value(&world), (level * 7).min(100));
        assert_eq!(survival.experience(), (0.0, 0));
    }

    #[test]
    fn experience_survives_a_save_and_load() {
        let mut world = world();
        let mut survival = lived_in(&mut world);
        survival.xp.add(321);
        let data = survival.snapshot(&world, SPAWN);
        let text = serde_json::to_string(&data).expect("json");
        let data: PlayerData = serde_json::from_str(&text).expect("parse");
        let mut fresh = Survival::new(Mode::Survival, SPAWN, None);
        fresh.restore(&mut world, &data);
        assert_eq!(fresh.experience(), survival.experience());
    }

    #[test]
    fn breaking_stone_by_hand_drops_nothing() {
        let mut world = world();
        let mut survival = Survival::new(Mode::Survival, SPAWN, None);
        broken(&mut survival, &mut world, [3, 70, 3], BlockState::new(1, 0));
        assert!(dropped_items(&world).is_empty());
    }

    #[test]
    fn creative_breaking_drops_nothing() {
        let mut world = world();
        hold(&mut world, 270, 1);
        let mut survival = Survival::new(Mode::Creative, SPAWN, None);
        broken(&mut survival, &mut world, [3, 70, 3], BlockState::new(1, 0));
        assert!(dropped_items(&world).is_empty());
    }

    fn dig(survival: &mut Survival, world: &mut World, clicker: &mut Clicker, state: BlockState) {
        let at = [3, 70, 3];
        world.set_block(at[0], at[1], at[2], state);
        let env = ClickEnv {
            creative: false,
            on_ground: true,
            eye: [0.5, 71.6, 0.5],
            food: 20,
            player_box: Aabb::new(0.2, 70.0, 0.2, 0.8, 71.8, 0.8),
            blockers: &[],
            sneaking: false,
            yaw: 0.0,
            pitch: 0.0,
            adventure: false,
            local: true,
            own_id: None,
            own_uuid: None,
        };
        let pick = Pick::Block {
            pos: [3.5, 71.0, 3.5],
            block: at,
            face: 1,
        };
        let mut out = Vec::new();
        for tick in 0..200 {
            let input = ClickInput {
                clicks: u32::from(tick == 0),
                held: true,
                ..ClickInput::default()
            };
            clicker.tick(world, &pick, input, &env, &mut out);
            survival.after_clicks(world, clicker, &mut Vec::new());
            if world.block(at[0], at[1], at[2]).is_air() {
                break;
            }
        }
        assert!(world.block(at[0], at[1], at[2]).is_air());
        for _ in 0..10 {
            clicker.tick(world, &Pick::None, ClickInput::default(), &env, &mut out);
        }
    }

    #[test]
    fn a_tool_that_breaks_on_its_last_block_still_harvests_it() {
        let mut world = world();
        hold(&mut world, 270, 1);
        if let Some(stack) = world.inventory.held_mut() {
            stack.damage = max_damage(270) as i16;
        }
        let mut survival = Survival::new(Mode::Survival, SPAWN, None);
        let mut clicker = Clicker::default();
        dig(
            &mut survival,
            &mut world,
            &mut clicker,
            BlockState::new(1, 0),
        );
        assert!(world.inventory.held().is_none());
        assert_eq!(dropped_items(&world), [(4, 1)]);
    }

    #[test]
    fn one_broken_block_wears_the_tool_once() {
        let mut world = world();
        hold(&mut world, 270, 1);
        let mut survival = Survival::new(Mode::Survival, SPAWN, None);
        let mut clicker = Clicker::default();
        dig(
            &mut survival,
            &mut world,
            &mut clicker,
            BlockState::new(1, 0),
        );
        assert_eq!(world.inventory.held().unwrap().damage, 1);
    }

    #[test]
    fn a_pickaxe_wears_down_and_breaks_after_sixty_stones() {
        let mut world = world();
        hold(&mut world, 270, 1);
        let mut survival = Survival::new(Mode::Survival, SPAWN, None);
        let mut clicker = Clicker::default();
        for _ in 0..59 {
            dig(
                &mut survival,
                &mut world,
                &mut clicker,
                BlockState::new(1, 0),
            );
        }
        assert_eq!(world.inventory.held().unwrap().damage, 59);
        dig(
            &mut survival,
            &mut world,
            &mut clicker,
            BlockState::new(1, 0),
        );
        assert!(world.inventory.held().is_none());
    }

    #[test]
    fn instant_blocks_do_not_wear_the_tool() {
        let mut world = world();
        hold(&mut world, 270, 1);
        let mut survival = Survival::new(Mode::Survival, SPAWN, None);
        let mut clicker = Clicker::default();
        dig(
            &mut survival,
            &mut world,
            &mut clicker,
            BlockState::new(31, 1),
        );
        assert_eq!(world.inventory.held().unwrap().damage, 0);
    }

    #[test]
    fn plants_on_top_pop_off_with_their_own_drops() {
        let mut world = world();
        world.set_block(3, 71, 3, BlockState::new(37, 0));
        world.set_block(3, 72, 3, BlockState::new(37, 0));
        let mut survival = Survival::new(Mode::Survival, SPAWN, None);
        let changed = broken(&mut survival, &mut world, [3, 70, 3], BlockState::new(2, 0));
        assert_eq!(changed, vec![[3, 71, 3], [3, 72, 3]]);
        assert!(world.block(3, 71, 3).is_air());
        assert_eq!(dropped_items(&world), vec![(3, 1), (37, 1), (37, 1)]);
    }

    #[test]
    fn breaking_a_door_half_takes_the_other_half_and_gives_one_door() {
        let mut world = world();
        world.set_block(3, 70, 3, BlockState::new(64, 0));
        world.set_block(3, 71, 3, BlockState::new(64, 8));
        let mut survival = Survival::new(Mode::Survival, SPAWN, None);
        let top = world.block(3, 71, 3);
        world.set_block(3, 71, 3, BlockState::AIR);
        let changed = broken(&mut survival, &mut world, [3, 71, 3], top);
        assert_eq!(changed, vec![[3, 70, 3]]);
        assert_eq!(dropped_items(&world), vec![(324, 1)]);
    }

    #[test]
    fn side_mounted_torches_stay_when_the_block_below_goes() {
        let mut world = world();
        world.set_block(3, 71, 3, BlockState::new(50, 1));
        let mut survival = Survival::new(Mode::Survival, SPAWN, None);
        let changed = broken(&mut survival, &mut world, [3, 70, 3], BlockState::new(1, 0));
        assert!(changed.is_empty());
        world.set_block(3, 71, 3, BlockState::new(50, 5));
        let changed = broken(&mut survival, &mut world, [3, 70, 3], BlockState::new(1, 0));
        assert_eq!(changed, vec![[3, 71, 3]]);
    }

    fn standing(y: f64) -> Player {
        let mut player = Player::new(0.5, y, 0.5, 0.0, 0.0);
        player.on_ground = true;
        player
    }

    fn fall_onto(survival: &mut Survival, world: &mut World, player: &mut Player, distance: f32) {
        player.on_ground = false;
        player.fall_distance = distance;
        survival.tick(world, player, |_| None);
        player.on_ground = true;
        player.fall_distance = 0.0;
        survival.tick(world, player, |_| None);
    }

    #[test]
    fn landing_costs_a_heart_half_for_every_part_of_a_block_over_three() {
        let mut world = world();
        let mut survival = Survival::new(Mode::Survival, SPAWN, None);
        let mut player = standing(70.0);
        fall_onto(&mut survival, &mut world, &mut player, 3.0);
        assert_eq!(survival.vitals().health(), 20.0);
        fall_onto(&mut survival, &mut world, &mut player, 8.0);
        assert_eq!(survival.vitals().health(), 15.0);
    }

    #[test]
    fn landing_in_water_or_on_slime_is_safe() {
        let mut world = world();
        world.set_block(0, 69, 0, BlockState::new(165, 0));
        let mut survival = Survival::new(Mode::Survival, SPAWN, None);
        let mut player = standing(70.0);
        fall_onto(&mut survival, &mut world, &mut player, 30.0);
        assert_eq!(survival.vitals().health(), 20.0);
        let mut wet = standing(70.0);
        wet.in_water = true;
        world.set_block(0, 69, 0, BlockState::AIR);
        fall_onto(&mut survival, &mut world, &mut wet, 30.0);
        assert_eq!(survival.vitals().health(), 20.0);
    }

    #[test]
    fn a_fatal_fall_kills_and_creative_players_ignore_it() {
        let mut world = world();
        let mut survival = Survival::new(Mode::Survival, SPAWN, None);
        let mut player = standing(70.0);
        fall_onto(&mut survival, &mut world, &mut player, 40.0);
        assert!(survival.vitals().is_dead());
        let mut creative = Survival::new(Mode::Creative, SPAWN, None);
        fall_onto(&mut creative, &mut world, &mut player, 40.0);
        assert_eq!(creative.vitals().health(), 20.0);
    }

    #[test]
    fn dying_drops_every_stack_where_the_player_stood_and_empties_the_inventory() {
        let mut world = world();
        hold(&mut world, 276, 1);
        world.inventory.set_slot(12, Some(ItemStack::new(4, 32, 0)));
        world
            .inventory
            .set_slot(ARMOR_START, Some(ItemStack::new(306, 1, 0)));
        let mut survival = Survival::new(Mode::Survival, SPAWN, None);
        let mut player = standing(70.0);
        fall_onto(&mut survival, &mut world, &mut player, 40.0);
        assert!(survival.vitals().is_dead());
        assert!((0..PLAYER_WINDOW_SLOTS).all(|slot| world.inventory.slot(slot).is_none()));
        assert_eq!(dropped_items(&world), vec![(4, 32), (276, 1), (306, 1)]);
        assert!(world.entities.iter().all(|(_, e)| {
            let (x, y, z) = e.pos.to_blocks();
            (x - 0.5).abs() < 0.1 && (y - 71.3).abs() < 0.1 && (z - 0.5).abs() < 0.1
        }));
    }

    #[test]
    fn respawning_restores_the_player_at_the_spawn_with_nothing_in_hand() {
        let mut world = world();
        hold(&mut world, 276, 1);
        let mut survival = Survival::new(Mode::Survival, SPAWN, None);
        let mut player = standing(70.0);
        fall_onto(&mut survival, &mut world, &mut player, 40.0);
        let at = survival.respawn(&mut world, None);
        assert_eq!(at, SPAWN);
        assert_eq!(survival.vitals().health(), 20.0);
        assert_eq!(survival.vitals().food(), 20);
        assert!(world.inventory.held().is_none());
        let mut fresh = standing(70.0);
        fall_onto(&mut survival, &mut world, &mut fresh, 5.0);
        assert_eq!(survival.vitals().health(), 18.0);
    }

    #[test]
    fn the_void_kills_a_player_below_the_world() {
        let mut world = world();
        let mut survival = Survival::new(Mode::Survival, SPAWN, None);
        let mut player = Player::new(0.5, -80.0, 0.5, 0.0, 0.0);
        for _ in 0..60 {
            survival.tick(&mut world, &mut player, |_| None);
        }
        assert!(survival.vitals().is_dead());
    }

    #[test]
    fn jumping_and_sprinting_tire_the_player_out() {
        let mut world = world();
        let mut survival = Survival::new(Mode::Survival, SPAWN, None);
        let mut player = standing(70.0);
        player.sprinting = true;
        survival.tick(&mut world, &mut player, |_| None);
        player.on_ground = false;
        player.motion_y = 0.33;
        survival.tick(&mut world, &mut player, |_| None);
        player.on_ground = true;
        for _ in 0..200 {
            player.x += 0.28;
            survival.tick(&mut world, &mut player, |_| None);
        }
        assert!(survival.vitals().saturation() < 5.0);
    }

    fn eat_for(
        survival: &mut Survival,
        world: &mut World,
        clicker: &mut Clicker,
        ticks: u32,
    ) -> bool {
        let env = ClickEnv {
            creative: false,
            on_ground: true,
            eye: [0.5, 71.6, 0.5],
            food: 10,
            player_box: Aabb::new(0.2, 70.0, 0.2, 0.8, 71.8, 0.8),
            blockers: &[],
            sneaking: false,
            yaw: 0.0,
            pitch: 0.0,
            adventure: false,
            local: true,
            own_id: None,
            own_uuid: None,
        };
        let input = ClickInput {
            use_held: true,
            ..ClickInput::default()
        };
        let mut out = Vec::new();
        let mut finished = false;
        for _ in 0..ticks {
            clicker.tick(world, &Pick::None, input, &env, &mut out);
            finished |= survival.finish_meal(world, clicker);
        }
        finished
    }

    #[test]
    fn a_meal_is_eaten_after_thirty_two_ticks_and_uses_up_one_item() {
        let mut world = world();
        hold(&mut world, 297, 2);
        let mut survival = Survival::new(Mode::Survival, SPAWN, None);
        survival.vitals.eat(-10, -5.0);
        let mut clicker = Clicker::default();
        assert!(!eat_for(&mut survival, &mut world, &mut clicker, 31));
        assert_eq!(survival.vitals().food(), 10);
        assert!(eat_for(&mut survival, &mut world, &mut clicker, 1));
        assert_eq!(survival.vitals().food(), 15);
        assert_eq!(world.inventory.held().unwrap().count, 1);
        assert!(!clicker.is_using());
    }

    #[test]
    fn the_last_bite_empties_the_slot_and_tools_are_not_food() {
        let mut world = world();
        hold(&mut world, 297, 1);
        let mut survival = Survival::new(Mode::Survival, SPAWN, None);
        survival.vitals.eat(-10, 0.0);
        let mut clicker = Clicker::default();
        assert!(eat_for(&mut survival, &mut world, &mut clicker, 32));
        assert!(world.inventory.held().is_none());
        hold(&mut world, 276, 1);
        let mut clicker = Clicker::default();
        assert!(!eat_for(&mut survival, &mut world, &mut clicker, 40));
        assert_eq!(survival.vitals().food(), 15);
    }

    #[test]
    fn every_player_tick_moves_the_clock_in_both_modes_until_paused() {
        let mut world = world();
        let mut player = standing(70.0);
        for mode in [Mode::Survival, Mode::Creative] {
            let mut survival = Survival::new(mode, SPAWN, None);
            for _ in 0..100 {
                survival.tick(&mut world, &mut player, |_| None);
            }
            assert_eq!(survival.time_of_day(), 1100);
            survival.set_paused(true);
            for _ in 0..100 {
                survival.tick(&mut world, &mut player, |_| None);
            }
            assert_eq!(survival.time_of_day(), 1100);
            survival.set_paused(false);
            survival.tick(&mut world, &mut player, |_| None);
            assert_eq!(survival.time_of_day(), 1101);
        }
    }

    fn lived_in(world: &mut World) -> Survival {
        let mut survival = Survival::new(Mode::Survival, SPAWN, None);
        survival.vitals.hurt(Damage::Fall, 7.0, 0);
        survival.vitals.eat(-5, 0.0);
        survival.vitals.exhaust(2.5);
        hold(world, 270, 1);
        world.inventory.select(0);
        world.inventory.set_slot(20, Some(ItemStack::new(4, 33, 0)));
        survival.drops.spawn(
            &mut world.entities,
            ItemStack::new(4, 5, 0),
            [2.5, 70.0, 2.5],
            [0.0; 3],
            0,
        );
        survival
    }

    #[test]
    fn the_player_state_survives_a_save_and_load() {
        let mut world = world();
        let survival = lived_in(&mut world);
        let data = survival.snapshot(&world, [0.0, 70.0, 0.0]);
        let text = serde_json::to_string(&data).expect("json");
        let data: PlayerData = serde_json::from_str(&text).expect("parse");

        let mut fresh = self::world();
        let mut loaded = Survival::new(Mode::Survival, [9.0, 9.0, 9.0], None);
        loaded.restore(&mut fresh, &data);
        assert_eq!(loaded.vitals.saved(), survival.vitals.saved());
        assert_eq!(loaded.spawn, SPAWN);
        assert_eq!(
            fresh.inventory.slot(HOTBAR_START).map(|s| s.item),
            Some(270)
        );
        assert_eq!(fresh.inventory.slot(20).map(|s| s.count), Some(33));
        assert_eq!(dropped_items(&fresh), vec![(4, 5)]);
    }

    #[test]
    fn a_world_without_player_data_starts_full_and_empty() {
        let mut world = world();
        let mut survival = Survival::new(Mode::Survival, SPAWN, None);
        survival.restore(&mut world, &PlayerData::default());
        assert_eq!(survival.vitals, Vitals::default());
        assert!(world.inventory.held().is_none());
        assert!(dropped_items(&world).is_empty());
    }

    #[test]
    fn saving_on_the_death_screen_does_not_keep_the_items() {
        let mut world = world();
        let mut survival = lived_in(&mut world);
        survival.vitals.hurt(Damage::Void, 100.0, 0);
        assert!(survival.vitals.is_dead());
        let data = survival.snapshot(&world, [0.0, 70.0, 0.0]);
        assert!(data.dead);
        assert!(data.inventory.is_empty());
        assert!(data.vitals.is_none());

        let mut fresh = self::world();
        let mut loaded = Survival::new(Mode::Survival, SPAWN, None);
        loaded.restore(&mut fresh, &data);
        assert!(!loaded.vitals.is_dead());
        assert_eq!(loaded.vitals, Vitals::default());
        assert!(fresh.inventory.slot(20).is_none());
    }

    #[test]
    fn nonsense_vitals_are_clamped() {
        let saved = mako_integrated_server::SavedVitals {
            health: f64::NAN,
            food: 900,
            saturation: -4.0,
            exhaustion: 1.0e9,
            food_timer: -1,
            air: i64::MIN,
            burning: i64::MAX,
        };
        let vitals = Vitals::restored(&saved);
        assert_eq!(vitals.health(), 20.0);
        assert_eq!(vitals.food(), 20);
        assert_eq!(vitals.saturation(), 0.0);
        assert!(vitals.air() <= 300);
        assert!(!vitals.is_dead());
    }

    fn beside_bed() -> Player {
        let mut player = standing(65.0);
        player.x = 5.5;
        player.z = 5.5;
        player
    }

    fn bedroom(time: u64) -> (World, Survival, [i32; 3]) {
        let mut world = world();
        for x in 0..16 {
            for z in 0..16 {
                world.set_block(x, 64, z, BlockState::new(1, 0));
            }
        }
        hold(&mut world, bed::BED_ITEM, 1);
        let mut survival = Survival::new(Mode::Survival, SPAWN, Some(time));
        assert!(survival.place_held_bed(&mut world, [4, 64, 4], 1, 0.0));
        assert!(world.inventory.held().is_none());
        (world, survival, [4, 65, 5])
    }

    #[test]
    fn sleeping_through_the_night_wakes_the_player_beside_the_bed_in_the_morning() {
        let (mut world, mut survival, head) = bedroom(18_000);
        let mut player = standing(65.0);
        player.x = 5.5;
        player.z = 5.5;
        let spot = survival
            .try_sleep(&world, &player, [4, 65, 4], false)
            .expect("asleep");
        assert_eq!(spot, [4.5, 65.5625, 5.5]);
        assert_eq!(survival.sleeping_in(), Some(head));
        assert_eq!(survival.bed, Some(head));
        for _ in 0..bed::SLEEP_TICKS - 1 {
            survival.tick(&mut world, &mut player, |_| None);
        }
        assert!(survival.take_wake().is_none());
        survival.tick(&mut world, &mut player, |_| None);
        let wake = survival.take_wake().expect("awake");
        assert!(wake.skipped_night);
        assert_eq!(survival.time_of_day(), 0);
        assert!(survival.sleeping_in().is_none());
        let cell = [
            wake.at[0].floor() as i32,
            wake.at[1] as i32,
            wake.at[2].floor() as i32,
        ];
        assert!(!bed::is_bed(&world, cell));
        assert_eq!(cell[1], 65);
    }

    #[test]
    fn beds_refuse_daytime_monsters_and_far_players() {
        let (world, mut survival, _) = bedroom(6000);
        let mut player = standing(65.0);
        player.x = 4.5;
        player.z = 6.5;
        assert_eq!(
            survival.try_sleep(&world, &player, [4, 65, 4], false),
            Err(bed::Refusal::NotNow)
        );
        survival.set_thundering(true);
        assert!(
            survival
                .try_sleep(&world, &player, [4, 65, 4], false)
                .is_ok()
        );
        let (world, mut survival, _) = bedroom(14_000);
        assert_eq!(
            survival.try_sleep(&world, &player, [4, 65, 4], true),
            Err(bed::Refusal::NotSafe)
        );
        player.x = 12.5;
        assert_eq!(
            survival.try_sleep(&world, &player, [4, 65, 4], false),
            Err(bed::Refusal::TooFar)
        );
        assert_eq!(survival.bed, None);
    }

    #[test]
    fn a_hit_or_sneak_wakes_the_player_without_skipping_the_night() {
        let (mut world, mut survival, _) = bedroom(14_000);
        let player = beside_bed();
        survival
            .try_sleep(&world, &player, [4, 65, 4], false)
            .unwrap();
        assert!(survival.hurt_player(&world, Damage::Mob, 2.0));
        let wake = survival.take_wake().expect("woken by the hit");
        assert!(!wake.skipped_night);
        survival
            .try_sleep(&world, &player, [4, 65, 5], false)
            .unwrap();
        survival.leave_bed(&world);
        assert!(survival.take_wake().is_some());
        survival
            .try_sleep(&world, &player, [4, 65, 5], false)
            .unwrap();
        world.set_block(4, 65, 5, BlockState::AIR);
        let mut player = beside_bed();
        survival.tick(&mut world, &mut player, |_| None);
        assert!(survival.take_wake().is_some());
        assert_eq!(survival.time_of_day(), 14_001);
    }

    fn starving_in_bed(health: f64) -> (World, Survival, Player) {
        let (world, mut survival, _) = bedroom(14_000);
        let player = beside_bed();
        survival.set_difficulty(difficulty::HARD);
        survival.vitals = Vitals::restored(&mako_integrated_server::SavedVitals {
            health,
            food: 0,
            saturation: 0.0,
            exhaustion: 0.0,
            food_timer: 79,
            air: 300,
            burning: 0,
        });
        survival
            .try_sleep(&world, &player, [4, 65, 4], false)
            .unwrap();
        (world, survival, player)
    }

    #[test]
    fn starvation_wakes_a_sleeper_without_skipping_the_night() {
        let (mut world, mut survival, mut player) = starving_in_bed(10.0);
        survival.tick(&mut world, &mut player, |_| None);
        assert_eq!(survival.vitals.health(), 9.0);
        let wake = survival.take_wake().expect("woken by starvation");
        assert!(!wake.skipped_night);
        assert!(survival.sleeping_in().is_none());
    }

    #[test]
    fn a_player_who_starves_in_bed_never_sleeps_through_the_night() {
        let (mut world, mut survival, mut player) = starving_in_bed(1.0);
        for _ in 0..bed::SLEEP_TICKS * 2 {
            survival.tick(&mut world, &mut player, |_| None);
        }
        assert!(survival.vitals.is_dead());
        assert!(survival.take_wake().is_some_and(|wake| !wake.skipped_night));
        assert_eq!(
            survival.time_of_day(),
            14_000 + u64::from(bed::SLEEP_TICKS) * 2
        );
    }

    #[test]
    fn a_dead_sleeper_does_not_advance_the_sleep_timer() {
        let (mut world, mut survival, mut player) = starving_in_bed(10.0);
        assert!(survival.vitals.hurt(Damage::Void, 100.0, 0));
        assert!(survival.vitals.is_dead());
        survival.tick(&mut world, &mut player, |_| None);
        assert!(survival.take_wake().is_some_and(|wake| !wake.skipped_night));
    }

    #[test]
    fn a_bed_outside_the_loaded_columns_survives_a_respawn() {
        let (stored, mut survival, head) = bedroom(14_000);
        let player = beside_bed();
        survival
            .try_sleep(&stored, &player, [4, 65, 4], false)
            .unwrap();
        let mut active = World::new();
        let at = survival.respawn(&mut active, Some(&stored));
        assert!((at[0] - 4.5).abs() <= 1.0 && (at[2] - 5.0).abs() <= 1.5);
        assert_eq!(survival.bed(), Some(head));
        assert!(!survival.take_bed_missing());
        assert_eq!(survival.respawn(&mut active, Some(&World::new())), SPAWN);
        assert_eq!(survival.bed(), None);
        assert!(survival.take_bed_missing());
    }

    #[test]
    fn the_player_respawns_at_the_bed_until_it_is_gone() {
        let (mut world, mut survival, head) = bedroom(14_000);
        let player = beside_bed();
        survival
            .try_sleep(&world, &player, [4, 65, 4], false)
            .unwrap();
        let at = survival.respawn(&mut world, None);
        assert!((at[0] - 4.5).abs() <= 1.0 && (at[2] - 5.0).abs() <= 1.5);
        assert!(!survival.take_bed_missing());
        let data = survival.snapshot(&world, SPAWN);
        assert_eq!(data.bed, Some(head));
        let mut restored = Survival::new(Mode::Survival, SPAWN, None);
        restored.restore(&mut world, &data);
        assert_eq!(restored.bed, Some(head));
        world.set_block(head[0], head[1], head[2], BlockState::AIR);
        assert_eq!(survival.respawn(&mut world, None), SPAWN);
        assert!(survival.take_bed_missing());
        assert_eq!(survival.bed, None);
        assert_eq!(survival.respawn(&mut world, None), SPAWN);
        assert!(!survival.take_bed_missing());
    }

    #[test]
    fn breaking_either_half_removes_the_bed_and_drops_one_bed() {
        for half in [[4, 65, 4], [4, 65, 5]] {
            let (mut world, mut survival, _) = bedroom(6000);
            let state = world.block(half[0], half[1], half[2]);
            world.set_block(half[0], half[1], half[2], BlockState::AIR);
            let changed = broken(&mut survival, &mut world, half, state);
            assert_eq!(changed.len(), 1);
            assert!(!bed::is_bed(&world, [4, 65, 4]) && !bed::is_bed(&world, [4, 65, 5]));
            assert_eq!(dropped_items(&world), vec![(bed::BED_ITEM, 1)]);
        }
    }

    #[test]
    fn mob_hits_scale_with_the_difficulty() {
        let world = world();
        let hit = |difficulty: u8, amount: f32| {
            let mut survival = Survival::new(Mode::Survival, SPAWN, None);
            survival.set_difficulty(difficulty);
            survival.hurt_player(&world, Damage::Mob, amount);
            20.0 - survival.vitals().health()
        };
        assert_eq!(hit(difficulty::PEACEFUL, 4.0), 0.0);
        assert_eq!(hit(difficulty::EASY, 4.0), 3.0);
        assert_eq!(hit(difficulty::NORMAL, 4.0), 4.0);
        assert_eq!(hit(difficulty::HARD, 4.0), 6.0);
    }
}
