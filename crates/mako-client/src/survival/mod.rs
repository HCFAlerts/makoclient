mod drops;
mod field;
mod rng;

use mako_physics::{Aabb, Clicker, hardness, tool_wear};
use mako_world::item_data::max_damage;
use mako_world::{BlockState, ItemStack, World};

use drops::{Loot, block_drops};
use field::{DropField, PICKUP_DELAY};
use rng::Rng;

const SPREAD: f64 = 0.5;
const POP: f64 = 0.2;
const MAX_CASCADE: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Survival,
    #[cfg(test)]
    Creative,
}

pub struct Survival {
    mode: Mode,
    rng: Rng,
    drops: DropField,
}

impl Survival {
    pub fn new(mode: Mode) -> Self {
        Self {
            mode,
            rng: Rng::from_clock(),
            drops: DropField::default(),
        }
    }

    pub fn is_survival(&self) -> bool {
        self.mode == Mode::Survival
    }

    pub fn tick(
        &mut self,
        world: &mut World,
        player: &Aabb,
        position_of: impl Fn(i32) -> Option<[f64; 3]>,
    ) -> usize {
        if !self.is_survival() {
            return 0;
        }
        self.drops.tick(
            &mut world.entities,
            &mut world.inventory,
            player,
            position_of,
        )
    }

    pub fn after_clicks(
        &mut self,
        world: &mut World,
        clicker: &mut Clicker,
        changed: &mut Vec<[i32; 3]>,
    ) {
        let broken: Vec<_> = clicker.drain_destroyed().collect();
        for (at, state) in broken {
            self.block_broken(world, at, state, changed);
        }
    }

    fn block_broken(
        &mut self,
        world: &mut World,
        at: [i32; 3],
        state: BlockState,
        changed: &mut Vec<[i32; 3]>,
    ) {
        let tool = world.inventory.held().map(|stack| stack.item);
        if self.is_survival() {
            let loot = block_drops(state, tool, &mut self.rng);
            self.drop_loot(world, at, loot);
            wear_tool(world, state.id());
        }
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
                removed += 1;
                if self.is_survival() {
                    let loot = block_drops(gone, None, &mut self.rng);
                    self.drop_loot(world, neighbour, loot);
                }
                queue.push((neighbour, gone));
            }
        }
    }

    fn drop_loot(&mut self, world: &mut World, at: [i32; 3], loot: Vec<Loot>) {
        for Loot {
            item,
            count,
            damage,
        } in loot
        {
            let spot = [0, 1, 2]
                .map(|axis| f64::from(at[axis]) + (1.0 - SPREAD) * 0.5 + self.rng.unit() * SPREAD);
            let motion = [
                self.rng.unit() * POP - POP / 2.0,
                POP,
                self.rng.unit() * POP - POP / 2.0,
            ];
            self.drops.spawn(
                &mut world.entities,
                ItemStack::new(item, count, damage),
                spot,
                motion,
                PICKUP_DELAY,
            );
        }
    }
}

fn wear_tool(world: &mut World, block: u16) {
    if !hardness(block).is_some_and(|hardness| hardness > 0.0) {
        return;
    }
    let Some(stack) = world.inventory.held_mut() else {
        return;
    };
    let wear = tool_wear(stack.item);
    if wear == 0 {
        return;
    }
    stack.damage = stack.damage.saturating_add(wear as i16);
    if i32::from(stack.damage) > i32::from(max_damage(stack.item)) {
        world.inventory.clear_held();
    }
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
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use mako_world::inventory::HOTBAR_START;
    use mako_world::{Column, ColumnPos, Section};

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
        survival.block_broken(world, at, state, &mut changed);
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
        let mut survival = Survival::new(Mode::Survival);
        broken(&mut survival, &mut world, [3, 70, 3], BlockState::new(1, 0));
        assert_eq!(dropped_items(&world), vec![(4, 1)]);
    }

    #[test]
    fn breaking_stone_by_hand_drops_nothing() {
        let mut world = world();
        let mut survival = Survival::new(Mode::Survival);
        broken(&mut survival, &mut world, [3, 70, 3], BlockState::new(1, 0));
        assert!(dropped_items(&world).is_empty());
    }

    #[test]
    fn creative_breaking_drops_nothing() {
        let mut world = world();
        hold(&mut world, 270, 1);
        let mut survival = Survival::new(Mode::Creative);
        broken(&mut survival, &mut world, [3, 70, 3], BlockState::new(1, 0));
        assert!(dropped_items(&world).is_empty());
    }

    #[test]
    fn a_pickaxe_wears_down_and_breaks_after_sixty_stones() {
        let mut world = world();
        hold(&mut world, 270, 1);
        let mut survival = Survival::new(Mode::Survival);
        for _ in 0..59 {
            broken(&mut survival, &mut world, [3, 70, 3], BlockState::new(1, 0));
        }
        assert_eq!(world.inventory.held().unwrap().damage, 59);
        broken(&mut survival, &mut world, [3, 70, 3], BlockState::new(1, 0));
        assert!(world.inventory.held().is_none());
    }

    #[test]
    fn instant_blocks_do_not_wear_the_tool() {
        let mut world = world();
        hold(&mut world, 270, 1);
        let mut survival = Survival::new(Mode::Survival);
        broken(
            &mut survival,
            &mut world,
            [3, 70, 3],
            BlockState::new(31, 1),
        );
        assert_eq!(world.inventory.held().unwrap().damage, 0);
    }

    #[test]
    fn plants_on_top_pop_off_with_their_own_drops() {
        let mut world = world();
        world.set_block(3, 71, 3, BlockState::new(37, 0));
        world.set_block(3, 72, 3, BlockState::new(37, 0));
        let mut survival = Survival::new(Mode::Survival);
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
        let mut survival = Survival::new(Mode::Survival);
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
        let mut survival = Survival::new(Mode::Survival);
        let changed = broken(&mut survival, &mut world, [3, 70, 3], BlockState::new(1, 0));
        assert!(changed.is_empty());
        world.set_block(3, 71, 3, BlockState::new(50, 5));
        let changed = broken(&mut survival, &mut world, [3, 70, 3], BlockState::new(1, 0));
        assert_eq!(changed, vec![[3, 71, 3]]);
    }
}
