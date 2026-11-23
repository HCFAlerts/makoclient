use mako_physics::Player;
use mako_protocol::codec::read_string;
use mako_protocol::play::ClientPacket;
use mako_world::light::light_tables;
use mako_world::tiles::{CHEST, ENCHANTING_TABLE, ENDER_CHEST, TRAPPED_CHEST};
use mako_world::{BlockState, ItemStack, World};

use crate::chat::Translations;
use crate::containers::ContainerUi;
use crate::survival::Survival;
use crate::survival::anvil::{ANVIL, DAMAGE_CHANCE, Forge, damaged, forge, sacrifice_left};
use crate::survival::enchanting::{
    LAPIS, Offer, ROWS, bookshelves, can_enchant, enchanted, enchantments_for, offers,
};
use crate::survival::tiles::{COOK_TIME, FURNACE, LIT_FURNACE};

const CRAFTING_TABLE: u16 = 58;
const FIRST_ID: u8 = 1;
const LAST_ID: u8 = 100;
const REACH_SQUARED: f64 = 64.0;
const OPAQUE: u8 = 15;
const HALF: usize = crate::survival::tiles::CHEST_SLOTS;
const ITEM_NAME_CHANNEL: &str = "MC|ItemName";
const MAX_NAME_CHARS: usize = 32767;
const OUTPUT: usize = 2;

#[derive(Debug, Clone, PartialEq, Eq)]
enum Target {
    Crafting,
    Chest(Vec<[i32; 3]>),
    Ender([i32; 3]),
    Furnace([i32; 3]),
    Enchanting([i32; 3]),
    Anvil([i32; 3]),
}

impl Target {
    fn block_gone(&self, world: &World) -> bool {
        let (at, wanted) = match self {
            Self::Enchanting(at) => (at, ENCHANTING_TABLE),
            Self::Anvil(at) => (at, ANVIL),
            _ => return false,
        };
        world.block(at[0], at[1], at[2]).id() != wanted
    }
}

#[derive(Default)]
struct Anvil {
    name: String,
    inputs: Option<(Option<ItemStack>, Option<ItemStack>, String, bool)>,
    forge: Forge,
}

struct Open {
    target: Target,
    id: u8,
    centre: [f64; 3],
}

pub type LocalSound = (&'static str, [f64; 3], f32);

#[derive(Default)]
pub struct LocalWindows {
    open: Option<Open>,
    last_id: u8,
    pick: Option<usize>,
    anvil: Anvil,
    sounds: Vec<LocalSound>,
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
            ENCHANTING_TABLE => (
                Target::Enchanting(at),
                "minecraft:enchanting_table",
                "container.enchant",
                vec![None; 2],
            ),
            ANVIL => (
                Target::Anvil(at),
                "minecraft:anvil",
                "container.repair",
                vec![None; 3],
            ),
            _ => return false,
        };
        let id = self.next_id();
        let json = format!("{{\"translate\":\"{title}\"}}");
        if !ui.open_local(&mut world.inventory, id, kind, &json, contents, lang) {
            return false;
        }
        self.pick = None;
        self.anvil = Anvil::default();
        if let Target::Anvil(_) = target
            && let Some(window) = ui.local_window_mut()
        {
            window.take_whole = Some(OUTPUT);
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
            Target::Crafting | Target::Enchanting(_) | Target::Anvil(_) => 0.0,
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

    pub fn client_packets(
        &mut self,
        packets: &[ClientPacket],
        ui: &mut ContainerUi,
        world: &mut World,
        survival: &mut Survival,
    ) {
        let Some(open) = &self.open else {
            return;
        };
        let (id, centre, target) = (open.id, open.centre, open.target.clone());
        for packet in packets {
            match packet {
                ClientPacket::EnchantItem(pick)
                    if pick.window_id == open.id && usize::from(pick.enchantment) < ROWS =>
                {
                    self.pick = Some(usize::from(pick.enchantment));
                }
                ClientPacket::PluginMessage(message) if message.channel == ITEM_NAME_CHANNEL => {
                    if let Ok(name) = read_string(&mut message.data.as_slice(), MAX_NAME_CHARS) {
                        self.anvil.name = name;
                    }
                }
                _ => {}
            }
        }
        if let Target::Anvil(at) = target {
            self.sync_anvil(ui, id, at, centre, world, survival);
        }
    }

    pub fn take_sounds(&mut self) -> Vec<LocalSound> {
        std::mem::take(&mut self.sounds)
    }

    pub fn sync_out(&mut self, ui: &mut ContainerUi, world: &mut World, survival: &mut Survival) {
        let Some(open) = &self.open else {
            return;
        };
        let (id, centre) = (open.id, open.centre);
        match open.target.clone() {
            Target::Furnace(at) => Self::sync_furnace(ui, id, at, survival),
            Target::Enchanting(at) => self.sync_enchanting(ui, id, at, world, survival),
            Target::Anvil(at) => self.sync_anvil(ui, id, at, centre, world, survival),
            _ => {}
        }
    }

    fn sync_enchanting(
        &mut self,
        ui: &mut ContainerUi,
        id: u8,
        at: [i32; 3],
        world: &World,
        survival: &mut Survival,
    ) {
        let pick = self.pick.take();
        let Some(window) = ui.local_window_mut().filter(|window| window.id == id) else {
            return;
        };
        let shelves = bookshelves(world, at);
        let creative = !survival.is_survival();
        let mut shown = offers(
            window.container[0].as_ref(),
            shelves,
            survival.enchant_seed(),
        );
        let lapis = window.container[1]
            .as_ref()
            .filter(|stack| (stack.item, stack.damage) == LAPIS)
            .map_or(0, |stack| stack.count);
        if let Some(row) = pick
            && let Some(item) = window.container[0].clone()
            && can_enchant(&shown[row], row, lapis, survival.experience().1, creative)
        {
            let list = enchantments_for(item.item, shown[row].cost, survival.enchant_seed(), row);
            if !list.is_empty() {
                window.container[0] = Some(enchanted(&item, &list));
                if !creative && let Some(stack) = window.container[1].as_mut() {
                    stack.count -= row as u8 + 1;
                    if stack.count == 0 {
                        window.container[1] = None;
                    }
                }
                survival.enchanted(row as i32 + 1);
                shown = offers(
                    window.container[0].as_ref(),
                    shelves,
                    survival.enchant_seed(),
                );
            }
        }
        Self::show_offers(ui, id, &shown, survival.enchant_seed());
    }

    fn show_offers(ui: &mut ContainerUi, id: u8, shown: &[Offer; ROWS], seed: i32) {
        for (row, offer) in shown.iter().enumerate() {
            let row = row as i16;
            let clue = offer.clue;
            ui.set_window_property(id, row, offer.cost.clamp(0, i32::from(i16::MAX)) as i16);
            ui.set_window_property(id, 4 + row, clue.map_or(-1, |e| e.id));
            ui.set_window_property(id, 7 + row, clue.map_or(-1, |e| e.level));
        }
        ui.set_window_property(id, 3, (seed & -16) as i16);
    }

    fn sync_anvil(
        &mut self,
        ui: &mut ContainerUi,
        id: u8,
        at: [i32; 3],
        centre: [f64; 3],
        world: &mut World,
        survival: &mut Survival,
    ) {
        let Some(window) = ui.local_window_mut().filter(|window| window.id == id) else {
            return;
        };
        let creative = !survival.is_survival();
        let level = survival.experience().1;
        let left = window.container[0].clone();
        let right = window.container[1].clone();
        let forged = &self.anvil.forge;
        let unchanged = self
            .anvil
            .inputs
            .as_ref()
            .is_some_and(|(l, r, _, _)| *l == left && *r == right);
        if unchanged && forged.output.is_some() && window.container[OUTPUT].is_none() {
            survival.spend_levels(forged.cost);
            window.container[0] = None;
            window.container[1] = sacrifice_left(right.as_ref(), forged.units);
            self.anvil = Anvil::default();
            self.wear_anvil(at, centre, world, survival);
            return self.sync_anvil(ui, id, at, centre, world, survival);
        }
        let key = (left, right, self.anvil.name.clone(), creative);
        if self.anvil.inputs.as_ref() != Some(&key) {
            self.anvil.forge = forge(key.0.as_ref(), key.1.as_ref(), &key.2, creative);
            self.anvil.inputs = Some(key);
        }
        let forged = &self.anvil.forge;
        window.container[OUTPUT] = forged.output.clone();
        window.locked = (!forged.can_take(level, creative)).then_some(OUTPUT);
        let cost = forged.cost.clamp(0, i32::from(i16::MAX)) as i16;
        ui.set_window_property(id, 0, cost);
    }

    fn wear_anvil(
        &mut self,
        at: [i32; 3],
        centre: [f64; 3],
        world: &mut World,
        survival: &mut Survival,
    ) {
        let pitch = (survival.roll() * 0.1 + 0.9) as f32;
        let state = world.block(at[0], at[1], at[2]);
        if !survival.is_survival() || survival.roll() >= DAMAGE_CHANCE {
            self.sounds.push(("random.anvil_use", centre, pitch));
            return;
        }
        match damaged(state.meta()) {
            Some(meta) => {
                survival.set_block(world, at, BlockState::new(ANVIL, meta));
                self.sounds.push(("random.anvil_use", centre, pitch));
            }
            None => {
                survival.set_block(world, at, BlockState::AIR);
                self.sounds.push(("random.anvil_break", centre, pitch));
            }
        }
    }

    fn sync_furnace(ui: &mut ContainerUi, id: u8, at: [i32; 3], survival: &Survival) {
        let furnace = survival.tiles().furnace(at);
        if let Some(window) = ui.local_window_mut().filter(|window| window.id == id) {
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
            ui.set_window_property(id, property as i16, value);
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
            let gone = open.target.block_gone(world);
            if (!near || gone) && ui.local_window().is_some_and(|window| window.id == open.id) {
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
                    Target::Crafting
                    | Target::Furnace(_)
                    | Target::Enchanting(_)
                    | Target::Anvil(_) => {}
                }
                self.open = None;
            }
        }
        experience
    }

    pub fn close_for_save(
        &mut self,
        ui: &mut ContainerUi,
        world: &mut World,
        survival: &mut Survival,
        player: &Player,
    ) -> f32 {
        if ui.is_open() {
            ui.close_local(&mut world.inventory);
        }
        self.settle(ui, world, survival, player)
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
        rig.windows
            .sync_out(&mut rig.ui, &mut rig.world, &mut rig.survival);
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

    fn send(rig: &mut Rig, packet: ClientPacket) {
        rig.windows
            .client_packets(&[packet], &mut rig.ui, &mut rig.world, &mut rig.survival);
        rig.windows
            .sync_out(&mut rig.ui, &mut rig.world, &mut rig.survival);
    }

    fn rename(name: &str) -> ClientPacket {
        let mut data = Vec::new();
        mako_protocol::codec::write_string(&mut data, name, MAX_NAME_CHARS).expect("name");
        ClientPacket::PluginMessage(mako_protocol::play::serverbound::PluginMessage {
            channel: ITEM_NAME_CHANNEL.to_string(),
            data,
        })
    }

    fn window(rig: &Rig) -> Vec<Option<ItemStack>> {
        rig.ui.local_window().expect("window").container.clone()
    }

    #[test]
    fn the_enchanting_table_offers_and_applies_enchantments() {
        let mut rig = rig();
        while offers(stack(276, 1).as_ref(), 1, rig.survival.enchant_seed())[1].cost == 0 {
            rig.survival.enchanted(0);
        }
        let at = [3, 64, 3];
        rig.place(at, ENCHANTING_TABLE);
        rig.place([5, 64, 3], crate::survival::enchanting::BOOKSHELF);
        assert!(rig.open(at));
        rig.put(0, stack(276, 1));
        rig.put(1, Some(ItemStack::new(351, 5, 4)));
        rig.windows
            .sync_out(&mut rig.ui, &mut rig.world, &mut rig.survival);
        let seed = rig.survival.enchant_seed();
        let expected = offers(window(&rig)[0].as_ref(), 1, seed);
        for (row, offer) in expected.iter().enumerate() {
            assert_eq!(i32::from(rig.ui.property(row)), offer.cost);
            assert_eq!(rig.ui.property(4 + row), offer.clue.map_or(-1, |e| e.id));
        }
        let row = 1;
        let id = rig.ui.local_window().expect("window").id;
        rig.survival.add_levels(expected[row].cost - 1);
        send(
            &mut rig,
            ClientPacket::EnchantItem(mako_protocol::play::serverbound::EnchantItem {
                window_id: id,
                enchantment: row as u8,
            }),
        );
        assert!(
            window(&rig)[0]
                .as_ref()
                .is_some_and(|s| s.enchantments.is_empty())
        );
        rig.survival.add_levels(1);
        let levels = rig.survival.experience().1;
        send(
            &mut rig,
            ClientPacket::EnchantItem(mako_protocol::play::serverbound::EnchantItem {
                window_id: id,
                enchantment: row as u8,
            }),
        );
        let contents = window(&rig);
        let sword = contents[0].clone().expect("sword");
        assert_eq!(
            sword.enchantments,
            enchantments_for(276, expected[row].cost, seed, row)
        );
        assert_eq!(contents[1].as_ref().map(|s| s.count), Some(3));
        assert_eq!(rig.survival.experience().1, levels - 2);
        assert_ne!(rig.survival.enchant_seed(), seed);
        assert_eq!(rig.ui.property(0), 0);
        rig.close();
        assert_eq!(rig.world.inventory.count_item(351), 3);
        assert_eq!(rig.world.inventory.count_item(276), 1);
    }

    #[test]
    fn the_anvil_renames_and_charges_on_take() {
        let mut rig = rig();
        let at = [3, 64, 3];
        rig.place(at, ANVIL);
        assert!(rig.open(at));
        rig.put(0, stack(276, 1));
        send(&mut rig, rename("Edge"));
        assert_eq!(rig.ui.property(0), 1);
        let out = window(&rig)[OUTPUT].clone().expect("output");
        assert!(
            rig.ui
                .local_window()
                .is_some_and(|w| w.locked == Some(OUTPUT))
        );
        rig.survival.add_levels(3);
        rig.windows
            .sync_out(&mut rig.ui, &mut rig.world, &mut rig.survival);
        assert!(rig.ui.local_window().is_some_and(|w| w.locked.is_none()));
        rig.ui.local_window_mut().expect("window").container[OUTPUT] = None;
        rig.windows
            .sync_out(&mut rig.ui, &mut rig.world, &mut rig.survival);
        assert_eq!(rig.survival.experience().1, 2);
        assert_eq!(window(&rig), vec![None, None, None]);
        assert_eq!(rig.ui.property(0), 0);
        assert_eq!(
            crate::survival::enchantments::Tag::of(&out).name(),
            Some("Edge")
        );
        assert_eq!(rig.windows.take_sounds().len(), 1);
    }

    #[test]
    fn right_clicking_the_anvil_output_takes_and_pays_for_all_of_it() {
        let mut rig = rig();
        let at = [3, 64, 3];
        rig.place(at, ANVIL);
        assert!(rig.open(at));
        rig.put(0, stack(4, 16));
        send(&mut rig, rename("Pile"));
        rig.survival.add_levels(3);
        rig.windows
            .sync_out(&mut rig.ui, &mut rig.world, &mut rig.survival);
        let mut cursor = None;
        rig.ui.local_window_mut().expect("window").slot_click(
            &mut rig.world.inventory,
            &mut cursor,
            OUTPUT as i32,
            1,
            0,
            false,
        );
        assert_eq!(cursor.map(|s| s.count), Some(16));
        rig.windows
            .sync_out(&mut rig.ui, &mut rig.world, &mut rig.survival);
        assert_eq!(window(&rig), vec![None, None, None]);
        assert_eq!(rig.survival.experience().1, 2);
    }

    #[test]
    fn closing_right_after_taking_the_anvil_result_still_pays_for_it() {
        let mut rig = rig();
        let at = [3, 64, 3];
        rig.place(at, ANVIL);
        assert!(rig.open(at));
        rig.survival.add_levels(3);
        rig.put(0, stack(4, 16));
        send(&mut rig, rename("Pile"));
        let window = rig.ui.local_window().expect("window");
        let spec = window.layout.slots[OUTPUT];
        let x = window.origin.0 + i32::from(spec.x) + 8;
        let y = window.origin.1 + i32::from(spec.y) + 8;
        rig.ui.mouse_moved(x as f32, y as f32);
        let mut packets = rig
            .ui
            .mouse_button(&mut rig.world.inventory, 0, true, &rig.lang);
        packets.extend(
            rig.ui
                .mouse_button(&mut rig.world.inventory, 0, false, &rig.lang),
        );
        assert!(!packets.is_empty());
        rig.windows
            .client_packets(&packets, &mut rig.ui, &mut rig.world, &mut rig.survival);
        rig.close();
        assert_eq!(rig.world.inventory.count_item(4), 16);
        assert_eq!(rig.survival.experience().1, 2);
    }

    #[test]
    fn closing_for_a_save_gives_back_workstation_inputs_and_the_cursor() {
        let mut rig = rig();
        let at = [3, 64, 3];
        rig.place(at, ANVIL);
        rig.world
            .inventory
            .set_slot(mako_world::inventory::HOTBAR_START, stack(264, 5));
        assert!(rig.open(at));
        rig.put(0, stack(278, 1));
        let window = rig.ui.local_window().expect("window");
        let spec = window.layout.slots[30];
        let x = window.origin.0 + i32::from(spec.x) + 8;
        let y = window.origin.1 + i32::from(spec.y) + 8;
        rig.ui.mouse_moved(x as f32, y as f32);
        rig.ui
            .mouse_button(&mut rig.world.inventory, 0, true, &rig.lang);
        rig.ui
            .mouse_button(&mut rig.world.inventory, 0, false, &rig.lang);
        assert_eq!(rig.world.inventory.count_item(264), 0);
        rig.windows
            .close_for_save(&mut rig.ui, &mut rig.world, &mut rig.survival, &rig.player);
        assert!(!rig.ui.is_open());
        assert!(rig.windows.open.is_none());
        assert_eq!(rig.world.inventory.count_item(278), 1);
        assert_eq!(rig.world.inventory.count_item(264), 5);
    }

    #[test]
    fn the_anvil_repairs_with_material_and_keeps_the_rest() {
        let mut rig = rig();
        let at = [3, 64, 3];
        rig.place(at, ANVIL);
        assert!(rig.open(at));
        rig.survival.add_levels(10);
        rig.put(0, Some(ItemStack::new(276, 1, 1000)));
        rig.put(1, stack(264, 10));
        rig.windows
            .sync_out(&mut rig.ui, &mut rig.world, &mut rig.survival);
        assert_eq!(rig.ui.property(0), 3);
        rig.ui.local_window_mut().expect("window").container[OUTPUT] = None;
        rig.windows
            .sync_out(&mut rig.ui, &mut rig.world, &mut rig.survival);
        assert_eq!(window(&rig)[1], stack(264, 7));
        assert_eq!(rig.survival.experience().1, 7);
    }

    #[test]
    fn a_broken_anvil_closes_its_window() {
        let mut rig = rig();
        let at = [3, 64, 3];
        rig.place(at, ANVIL);
        assert!(rig.open(at));
        rig.put(0, stack(276, 1));
        rig.world.set_block(3, 64, 3, BlockState::AIR);
        rig.windows
            .settle(&mut rig.ui, &mut rig.world, &mut rig.survival, &rig.player);
        assert!(!rig.ui.is_open());
        assert_eq!(rig.world.inventory.count_item(276), 1);
    }
}
