use mako_physics::Player;
use mako_world::light::light_tables;
use mako_world::tiles::{CHEST, ENDER_CHEST, TRAPPED_CHEST};
use mako_world::{ItemStack, World};

use crate::chat::Translations;
use crate::containers::ContainerUi;
use crate::survival::Survival;
use crate::survival::tiles::{COOK_TIME, FURNACE, LIT_FURNACE};

const CRAFTING_TABLE: u16 = 58;
const FIRST_ID: u8 = 1;
const LAST_ID: u8 = 100;
const REACH_SQUARED: f64 = 64.0;
const OPAQUE: u8 = 15;
const HALF: usize = crate::survival::tiles::CHEST_SLOTS;

#[derive(Debug, Clone, PartialEq, Eq)]
enum Target {
    Crafting,
    Chest(Vec<[i32; 3]>),
    Ender([i32; 3]),
    Furnace([i32; 3]),
}

struct Open {
    target: Target,
    id: u8,
    centre: [f64; 3],
}

#[derive(Default)]
pub struct LocalWindows {
    open: Option<Open>,
    last_id: u8,
}

fn chest_halves(world: &World, at: [i32; 3]) -> Vec<[i32; 3]> {
    let id = world.block(at[0], at[1], at[2]).id();
    let same = |dx: i32, dz: i32| world.block(at[0] + dx, at[1], at[2] + dz).id() == id;
    let side = |dx: i32, dz: i32| [at[0] + dx, at[1], at[2] + dz];
    if same(-1, 0) {
        vec![side(-1, 0), at]
    } else if same(1, 0) {
        vec![at, side(1, 0)]
    } else if same(0, -1) {
        vec![side(0, -1), at]
    } else if same(0, 1) {
        vec![at, side(0, 1)]
    } else {
        vec![at]
    }
}

fn covered(world: &World, at: [i32; 3]) -> bool {
    let above = world.block(at[0], at[1] + 1, at[2]);
    light_tables().opacity(above) >= OPAQUE
}

impl LocalWindows {
    fn next_id(&mut self) -> u8 {
        self.last_id = if self.last_id >= LAST_ID {
            FIRST_ID
        } else {
            self.last_id + 1
        };
        self.last_id
    }

    pub fn open(
        &mut self,
        at: [i32; 3],
        ui: &mut ContainerUi,
        world: &mut World,
        survival: &Survival,
        lang: &Translations,
    ) -> bool {
        if self.open.is_some() || ui.is_open() {
            return false;
        }
        let block = world.block(at[0], at[1], at[2]).id();
        let (target, kind, title, contents) = match block {
            CRAFTING_TABLE => (
                Target::Crafting,
                "minecraft:crafting_table",
                "container.crafting",
                vec![None; 10],
            ),
            CHEST | TRAPPED_CHEST => {
                let halves = chest_halves(world, at);
                if halves.iter().any(|half| covered(world, *half)) {
                    return false;
                }
                let contents: Vec<_> = halves
                    .iter()
                    .flat_map(|half| survival.tiles().chest(*half))
                    .collect();
                let title = if halves.len() == 2 {
                    "container.chestDouble"
                } else {
                    "container.chest"
                };
                (Target::Chest(halves), "minecraft:chest", title, contents)
            }
            ENDER_CHEST => {
                if covered(world, at) {
                    return false;
                }
                (
                    Target::Ender(at),
                    "minecraft:chest",
                    "container.enderchest",
                    survival.tiles().ender(),
                )
            }
            FURNACE | LIT_FURNACE => (
                Target::Furnace(at),
                "minecraft:furnace",
                "container.furnace",
                survival.tiles().furnace(at).slots(),
            ),
            _ => return false,
        };
        let id = self.next_id();
        let json = format!("{{\"translate\":\"{title}\"}}");
        if !ui.open_local(&mut world.inventory, id, kind, &json, contents, lang) {
            return false;
        }
        if let Target::Chest(halves) = &target {
            for half in halves {
                world.tiles.open_lid(*half, 1);
            }
        } else if let Target::Ender(at) = &target {
            world.tiles.open_lid(*at, 1);
        }
        self.open = Some(Open {
            target,
            id,
            centre: [
                f64::from(at[0]) + 0.5,
                f64::from(at[1]) + 0.5,
                f64::from(at[2]) + 0.5,
            ],
        });
        true
    }

    fn store(target: &Target, container: &[Option<ItemStack>], survival: &mut Survival) -> f32 {
        let tiles = survival.tiles_mut();
        match target {
            Target::Crafting => 0.0,
            Target::Chest(halves) => {
                for (index, half) in halves.iter().enumerate() {
                    let from = (index * HALF).min(container.len());
                    tiles.set_chest(*half, &container[from..]);
                }
                0.0
            }
            Target::Ender(_) => {
                tiles.set_ender(container);
                0.0
            }
            Target::Furnace(at) => {
                let furnace = tiles.furnace_mut(*at);
                let before = furnace.output.clone();
                furnace.set_slots(container);
                match before {
                    Some(before) => {
                        let left = furnace
                            .output
                            .as_ref()
                            .filter(|out| out.item == before.item && out.damage == before.damage)
                            .map_or(0, |out| out.count);
                        furnace.take_experience(before.count.saturating_sub(left), before.count)
                    }
                    None => 0.0,
                }
            }
        }
    }

    pub fn sync_in(&mut self, ui: &ContainerUi, survival: &mut Survival) -> f32 {
        let Some(open) = &self.open else {
            return 0.0;
        };
        let Some(window) = ui.local_window().filter(|window| window.id == open.id) else {
            return 0.0;
        };
        Self::store(&open.target, &window.container, survival)
    }

    pub fn sync_out(&self, ui: &mut ContainerUi, survival: &Survival) {
        let Some(open) = &self.open else {
            return;
        };
        let Target::Furnace(at) = &open.target else {
            return;
        };
        let furnace = survival.tiles().furnace(*at);
        if let Some(window) = ui.local_window_mut().filter(|window| window.id == open.id) {
            for (slot, stack) in window.container.iter_mut().zip(furnace.slots()) {
                *slot = stack;
            }
        }
        let values = [
            furnace.burn_left,
            furnace.burn_total,
            furnace.cook,
            COOK_TIME,
        ];
        for (property, value) in values.into_iter().enumerate() {
            ui.set_window_property(open.id, property as i16, value);
        }
    }

    pub fn settle(
        &mut self,
        ui: &mut ContainerUi,
        world: &mut World,
        survival: &mut Survival,
        player: &Player,
    ) -> f32 {
        let mut experience = 0.0;
        if let Some(open) = &self.open {
            let [x, y, z] = open.centre;
            let near = (player.x - x).powi(2) + (player.y - y).powi(2) + (player.z - z).powi(2)
                <= REACH_SQUARED;
            if !near && ui.local_window().is_some_and(|window| window.id == open.id) {
                ui.close_local(&mut world.inventory);
            }
        }
        for stack in ui.take_dropped() {
            survival.toss(world, stack, player);
        }
        for stack in ui.take_returned() {
            survival.give(world, stack, player);
        }
        let closed = ui.take_closed();
        let still_shown = ui.local_window().is_some();
        let current = self
            .open
            .as_ref()
            .map(|open| (open.target.clone(), open.id));
        if let Some((target, id)) = current {
            if let Some(window) = closed.filter(|window| window.id == id) {
                experience += Self::store(&target, &window.container, survival);
            }
            if !still_shown {
                match &target {
                    Target::Chest(halves) => {
                        for half in halves {
                            world.tiles.open_lid(*half, 0);
                        }
                    }
                    Target::Ender(at) => {
                        world.tiles.open_lid(*at, 0);
                    }
                    Target::Crafting | Target::Furnace(_) => {}
                }
                self.open = None;
            }
        }
        experience
    }

    pub fn reset(&mut self) {
        self.open = None;
    }
}

#[cfg(test)]
mod tests {
    use mako_world::{BlockState, Column, ColumnPos};

    use super::*;
    use crate::survival::Mode;

    struct Rig {
        ui: ContainerUi,
        world: World,
        survival: Survival,
        windows: LocalWindows,
        lang: Translations,
        player: Player,
    }

    fn rig() -> Rig {
        let mut world = World::new();
        world.insert_column(ColumnPos { x: 0, z: 0 }, Column::empty());
        let mut ui = ContainerUi::new();
        ui.set_local(true);
        let player = Player::new(1.5, 65.0, 1.5, 0.0, 0.0);
        Rig {
            ui,
            world,
            survival: Survival::new(Mode::Survival, [0.0, 65.0, 0.0], None),
            windows: LocalWindows::default(),
            lang: Translations::default(),
            player,
        }
    }

    impl Rig {
        fn place(&mut self, at: [i32; 3], id: u16) {
            self.world
                .set_block(at[0], at[1], at[2], BlockState::new(id, 0));
        }

        fn open(&mut self, at: [i32; 3]) -> bool {
            self.windows.open(
                at,
                &mut self.ui,
                &mut self.world,
                &self.survival,
                &self.lang,
            )
        }

        fn close(&mut self) {
            self.ui.close_local(&mut self.world.inventory);
            self.windows.settle(
                &mut self.ui,
                &mut self.world,
                &mut self.survival,
                &self.player,
            );
        }

        fn put(&mut self, slot: usize, stack: Option<ItemStack>) {
            self.ui.local_window_mut().expect("window").container[slot] = stack;
            self.windows.sync_in(&self.ui, &mut self.survival);
        }
    }

    fn stack(item: u16, count: u8) -> Option<ItemStack> {
        Some(ItemStack::new(item, count, 0))
    }

    #[test]
    fn a_crafting_table_opens_and_gives_the_grid_back() {
        let mut rig = rig();
        rig.place([3, 64, 3], CRAFTING_TABLE);
        assert!(rig.open([3, 64, 3]));
        assert_eq!(rig.ui.local_window().map(|w| w.container.len()), Some(10));
        rig.put(1, stack(17, 2));
        rig.close();
        assert_eq!(rig.world.inventory.count_item(17), 2);
        assert!(rig.windows.open.is_none());
        assert!(rig.ui.local_window().is_none());
    }

    #[test]
    fn chest_contents_are_kept_between_visits() {
        let mut rig = rig();
        let at = [3, 64, 3];
        rig.place(at, CHEST);
        assert!(rig.open(at));
        assert_eq!(rig.world.tiles.lid(at).map(|lid| lid.users), Some(1));
        rig.put(4, stack(264, 5));
        rig.close();
        assert!(rig.open(at));
        assert_eq!(
            rig.ui.local_window().map(|w| w.container[4].clone()),
            Some(stack(264, 5))
        );
    }

    #[test]
    fn two_chests_side_by_side_make_one_large_chest() {
        let mut rig = rig();
        rig.place([3, 64, 3], CHEST);
        rig.place([4, 64, 3], CHEST);
        assert!(rig.open([4, 64, 3]));
        assert_eq!(rig.ui.local_window().map(|w| w.container.len()), Some(54));
        rig.put(0, stack(1, 1));
        rig.put(30, stack(2, 2));
        rig.close();
        assert_eq!(rig.survival.tiles().chest([3, 64, 3])[0], stack(1, 1));
        assert_eq!(rig.survival.tiles().chest([4, 64, 3])[3], stack(2, 2));
    }

    #[test]
    fn a_block_above_stops_a_chest_from_opening() {
        let mut rig = rig();
        rig.place([3, 64, 3], CHEST);
        rig.place([3, 65, 3], 1);
        assert!(!rig.open([3, 64, 3]));
        assert!(!rig.ui.is_open());
    }

    #[test]
    fn a_furnace_window_follows_the_world_furnace() {
        let mut rig = rig();
        let at = [3, 64, 3];
        rig.place(at, FURNACE);
        assert!(rig.open(at));
        rig.put(0, stack(15, 1));
        rig.put(1, stack(280, 1));
        let mut dirty = Vec::new();
        rig.survival.tiles_mut().tick(&mut rig.world, &mut dirty);
        rig.windows.sync_out(&mut rig.ui, &rig.survival);
        let window = rig.ui.local_window().expect("window");
        assert_eq!(window.container[1], None);
        assert_eq!(rig.world.block(3, 64, 3).id(), LIT_FURNACE);
    }

    #[test]
    fn taking_the_smelted_item_pays_experience() {
        let mut rig = rig();
        let at = [3, 64, 3];
        rig.place(at, FURNACE);
        rig.survival.tiles_mut().furnace_mut(at).output = stack(265, 2);
        rig.survival.tiles_mut().furnace_mut(at).experience = 1.4;
        assert!(rig.open(at));
        rig.ui.local_window_mut().expect("window").container[2] = None;
        let paid = rig.windows.sync_in(&rig.ui, &mut rig.survival);
        assert!((paid - 1.4).abs() < 1e-6);
    }

    #[test]
    fn walking_away_closes_the_window_and_keeps_the_items() {
        let mut rig = rig();
        let at = [3, 64, 3];
        rig.place(at, CHEST);
        assert!(rig.open(at));
        rig.put(0, stack(3, 3));
        rig.player.x = 40.0;
        rig.windows
            .settle(&mut rig.ui, &mut rig.world, &mut rig.survival, &rig.player);
        assert!(!rig.ui.is_open());
        assert_eq!(rig.survival.tiles().chest(at)[0], stack(3, 3));
    }
}
