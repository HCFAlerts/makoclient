use mako_world::inventory::{HOTBAR_START, MAIN_START};
use mako_world::{Inventory, ItemStack};

use crate::items::{armor_slot, max_stack};
use crate::merchant::Merchant;
use crate::rules::{is_fuel, is_potion_ingredient};

pub const OUTSIDE: i32 = -999;
pub const MAX_ROWS: usize = 12;
const PLAYER_MAIN_ROWS: usize = 3;
const PLAYER_COLUMNS: usize = 9;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Player,
    Chest,
    Hopper,
    Dispenser,
    Furnace,
    Crafting,
    Anvil,
    Enchanting,
    Brewing,
    Merchant,
    Beacon,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Store {
    Player(u8),
    Container(u8),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rule {
    Any,
    Armor(u8),
    Single,
    Output,
    Fuel,
    Lapis,
    Potion,
    Ingredient,
    BeaconPayment,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SlotSpec {
    pub x: i16,
    pub y: i16,
    pub store: Store,
    pub rule: Rule,
}

#[derive(Debug, Clone)]
pub struct Layout {
    pub kind: Kind,
    pub width: i16,
    pub height: i16,
    pub slots: Vec<SlotSpec>,
    pub container: usize,
}

fn is_beacon_payment(item: u16) -> bool {
    matches!(item, 264..=266 | 388)
}

fn spec(x: i16, y: i16, store: Store, rule: Rule) -> SlotSpec {
    SlotSpec { x, y, store, rule }
}

fn push_player_slots(slots: &mut Vec<SlotSpec>, main_y: i16, hotbar_y: i16) {
    for row in 0..PLAYER_MAIN_ROWS {
        for column in 0..PLAYER_COLUMNS {
            slots.push(spec(
                8 + column as i16 * 18,
                main_y + row as i16 * 18,
                Store::Player((MAIN_START + row * PLAYER_COLUMNS + column) as u8),
                Rule::Any,
            ));
        }
    }
    for column in 0..PLAYER_COLUMNS {
        slots.push(spec(
            8 + column as i16 * 18,
            hotbar_y,
            Store::Player((HOTBAR_START + column) as u8),
            Rule::Any,
        ));
    }
}

fn container_grid(
    slots: &mut Vec<SlotSpec>,
    columns: usize,
    rows: usize,
    x: i16,
    y: i16,
    first: usize,
) {
    for row in 0..rows {
        for column in 0..columns {
            slots.push(spec(
                x + column as i16 * 18,
                y + row as i16 * 18,
                Store::Container((first + row * columns + column) as u8),
                Rule::Any,
            ));
        }
    }
}

impl Layout {
    pub fn player() -> Self {
        let mut slots = vec![spec(144, 36, Store::Player(0), Rule::Output)];
        for row in 0..2 {
            for column in 0..2 {
                slots.push(spec(
                    88 + column * 18,
                    26 + row * 18,
                    Store::Player((1 + row * 2 + column) as u8),
                    Rule::Any,
                ));
            }
        }
        for i in 0..4u8 {
            slots.push(spec(
                8,
                8 + i16::from(i) * 18,
                Store::Player(5 + i),
                Rule::Armor(i),
            ));
        }
        push_player_slots(&mut slots, 84, 142);
        Self {
            kind: Kind::Player,
            width: 176,
            height: 166,
            slots,
            container: 0,
        }
    }

    pub fn chest(rows: usize) -> Self {
        let rows = rows.min(MAX_ROWS);
        let offset = (rows as i16 - 4) * 18;
        let mut slots = Vec::new();
        container_grid(&mut slots, 9, rows, 8, 18, 0);
        push_player_slots(&mut slots, 103 + offset, 161 + offset);
        Self {
            kind: Kind::Chest,
            width: 176,
            height: 114 + rows as i16 * 18,
            slots,
            container: rows * 9,
        }
    }

    pub fn hopper() -> Self {
        let mut slots = Vec::new();
        container_grid(&mut slots, 5, 1, 44, 20, 0);
        push_player_slots(&mut slots, 51, 109);
        Self {
            kind: Kind::Hopper,
            width: 176,
            height: 133,
            slots,
            container: 5,
        }
    }

    pub fn dispenser() -> Self {
        let mut slots = Vec::new();
        container_grid(&mut slots, 3, 3, 62, 17, 0);
        push_player_slots(&mut slots, 84, 142);
        Self {
            kind: Kind::Dispenser,
            width: 176,
            height: 166,
            slots,
            container: 9,
        }
    }

    pub fn furnace() -> Self {
        let mut slots = vec![
            spec(56, 17, Store::Container(0), Rule::Any),
            spec(56, 53, Store::Container(1), Rule::Fuel),
            spec(116, 35, Store::Container(2), Rule::Output),
        ];
        push_player_slots(&mut slots, 84, 142);
        Self {
            kind: Kind::Furnace,
            width: 176,
            height: 166,
            slots,
            container: 3,
        }
    }

    pub fn crafting() -> Self {
        let mut slots = vec![spec(124, 35, Store::Container(0), Rule::Output)];
        container_grid(&mut slots, 3, 3, 30, 17, 1);
        push_player_slots(&mut slots, 84, 142);
        Self {
            kind: Kind::Crafting,
            width: 176,
            height: 166,
            slots,
            container: 10,
        }
    }

    pub fn anvil() -> Self {
        let mut slots = vec![
            spec(27, 47, Store::Container(0), Rule::Any),
            spec(76, 47, Store::Container(1), Rule::Any),
            spec(134, 47, Store::Container(2), Rule::Output),
        ];
        push_player_slots(&mut slots, 84, 142);
        Self {
            kind: Kind::Anvil,
            width: 176,
            height: 166,
            slots,
            container: 3,
        }
    }

    pub fn enchanting() -> Self {
        let mut slots = vec![
            spec(15, 47, Store::Container(0), Rule::Single),
            spec(35, 47, Store::Container(1), Rule::Lapis),
        ];
        push_player_slots(&mut slots, 84, 142);
        Self {
            kind: Kind::Enchanting,
            width: 176,
            height: 166,
            slots,
            container: 2,
        }
    }

    pub fn brewing() -> Self {
        let mut slots = vec![
            spec(56, 46, Store::Container(0), Rule::Potion),
            spec(79, 53, Store::Container(1), Rule::Potion),
            spec(102, 46, Store::Container(2), Rule::Potion),
            spec(79, 17, Store::Container(3), Rule::Ingredient),
        ];
        push_player_slots(&mut slots, 84, 142);
        Self {
            kind: Kind::Brewing,
            width: 176,
            height: 166,
            slots,
            container: 4,
        }
    }

    pub fn merchant() -> Self {
        let mut slots = vec![
            spec(36, 53, Store::Container(0), Rule::Any),
            spec(62, 53, Store::Container(1), Rule::Any),
            spec(120, 53, Store::Container(2), Rule::Output),
        ];
        push_player_slots(&mut slots, 84, 142);
        Self {
            kind: Kind::Merchant,
            width: 176,
            height: 166,
            slots,
            container: 3,
        }
    }

    pub fn beacon() -> Self {
        let mut slots = vec![spec(136, 110, Store::Container(0), Rule::BeaconPayment)];
        push_player_slots(&mut slots, 137, 195);
        for slot in &mut slots[1..] {
            slot.x += 28;
        }
        Self {
            kind: Kind::Beacon,
            width: 230,
            height: 219,
            slots,
            container: 1,
        }
    }

    pub fn for_window(window_type: &str, slot_count: usize) -> Option<Self> {
        Some(match window_type {
            "minecraft:hopper" => Self::hopper(),
            "minecraft:dispenser" | "minecraft:dropper" => Self::dispenser(),
            "minecraft:furnace" => Self::furnace(),
            "minecraft:crafting_table" => Self::crafting(),
            "minecraft:anvil" => Self::anvil(),
            "minecraft:enchanting_table" => Self::enchanting(),
            "minecraft:brewing_stand" => Self::brewing(),
            "minecraft:villager" => Self::merchant(),
            "minecraft:beacon" => Self::beacon(),
            "EntityHorse" => return None,
            _ if slot_count > MAX_ROWS * 9 => return None,
            _ => Self::chest(slot_count / 9),
        })
    }

    pub fn len(&self) -> usize {
        self.slots.len()
    }

    pub fn is_empty(&self) -> bool {
        self.slots.is_empty()
    }
}

#[derive(Debug, Clone, Default)]
pub(crate) struct Drag {
    pub event: u8,
    pub mode: u8,
    pub slots: Vec<usize>,
}

#[derive(Debug, Clone)]
pub struct Window {
    pub id: u8,
    pub layout: Layout,
    pub container: Vec<Option<ItemStack>>,
    pub origin: (i32, i32),
    pub(crate) drag: Drag,
    pub(crate) dropped: Vec<ItemStack>,
    action: i16,
    pub(crate) merge: Option<std::ops::Range<usize>>,
    pub locked: Option<usize>,
    pub take_whole: Option<usize>,
    pub merchant: Merchant,
}

impl Window {
    pub fn player() -> Self {
        Self {
            id: 0,
            layout: Layout::player(),
            container: Vec::new(),
            origin: (0, 0),
            drag: Drag::default(),
            dropped: Vec::new(),
            action: 0,
            merge: None,
            locked: None,
            take_whole: None,
            merchant: Merchant::default(),
        }
    }

    pub fn open(id: u8, layout: Layout) -> Self {
        let container = vec![None; layout.container];
        Self {
            id,
            layout,
            container,
            origin: (0, 0),
            drag: Drag::default(),
            dropped: Vec::new(),
            action: 0,
            merge: None,
            locked: None,
            take_whole: None,
            merchant: Merchant::default(),
        }
    }

    pub fn restrict_merge(&mut self, slots: std::ops::Range<usize>) {
        self.merge = Some(slots);
    }

    pub fn next_action(&mut self) -> i16 {
        self.action = self.action.wrapping_add(1);
        self.action
    }

    pub fn reset_actions(&mut self) {
        self.action = 0;
    }

    pub fn len(&self) -> usize {
        self.layout.len()
    }

    pub fn is_empty(&self) -> bool {
        self.layout.is_empty()
    }

    pub fn stack<'a>(&'a self, inv: &'a Inventory, index: usize) -> Option<&'a ItemStack> {
        match self.layout.slots.get(index)?.store {
            Store::Player(p) => inv.slot(usize::from(p)),
            Store::Container(c) => self.container.get(usize::from(c))?.as_ref(),
        }
    }

    pub fn stack_mut<'a>(
        &'a mut self,
        inv: &'a mut Inventory,
        index: usize,
    ) -> Option<&'a mut ItemStack> {
        match self.layout.slots.get(index)?.store {
            Store::Player(p) => inv.slot_mut(usize::from(p)),
            Store::Container(c) => self.container.get_mut(usize::from(c))?.as_mut(),
        }
    }

    pub fn set_stack(&mut self, inv: &mut Inventory, index: usize, stack: Option<ItemStack>) {
        let Some(slot) = self.layout.slots.get(index) else {
            return;
        };
        match slot.store {
            Store::Player(p) => {
                inv.set_slot(usize::from(p), stack);
            }
            Store::Container(c) => {
                if let Some(target) = self.container.get_mut(usize::from(c)) {
                    *target = stack;
                }
            }
        }
    }

    pub fn is_player_inventory(&self, index: usize) -> bool {
        matches!(
            self.layout.slots.get(index).map(|s| s.store),
            Some(Store::Player(p)) if usize::from(p) >= mako_world::inventory::ARMOR_START
        )
    }

    pub fn valid(&self, index: usize, stack: &ItemStack) -> bool {
        let Some(slot) = self.layout.slots.get(index) else {
            return false;
        };
        match slot.rule {
            Rule::Any | Rule::Single => true,
            Rule::Armor(kind) => {
                armor_slot(stack.item) == Some(kind)
                    || (kind == 0 && (stack.item == 86 || stack.item == 397))
            }
            Rule::Output => false,
            Rule::Fuel => is_fuel(stack) || stack.item == 325,
            Rule::Lapis => stack.item == 351 && stack.damage == 4,
            Rule::Potion => stack.item == 373 || stack.item == 374,
            Rule::Ingredient => is_potion_ingredient(stack),
            Rule::BeaconPayment => is_beacon_payment(stack.item),
        }
    }

    pub(crate) fn can_drag_into(&self, inv: &Inventory, index: usize, held: &ItemStack) -> bool {
        let room = match self.stack(inv, index) {
            None => true,
            Some(there) => {
                there.item == held.item
                    && there.damage == held.damage
                    && there.tag_hash == held.tag_hash
                    && u32::from(there.count) <= u32::from(max_stack(held.item))
            }
        };
        room && self.valid(index, held)
    }

    pub fn limit(&self, index: usize, stack: &ItemStack) -> u8 {
        match self.layout.slots.get(index).map(|s| s.rule) {
            Some(Rule::Armor(_) | Rule::Potion | Rule::Single | Rule::BeaconPayment) => 1,
            Some(Rule::Fuel) if stack.item == 325 => 1,
            _ => 64,
        }
    }

    pub fn slot_at(&self, x: i32, y: i32) -> Option<usize> {
        let (x, y) = (x - self.origin_x(), y - self.origin_y());
        self.layout.slots.iter().position(|s| {
            x >= i32::from(s.x) - 1
                && x < i32::from(s.x) + 17
                && y >= i32::from(s.y) - 1
                && y < i32::from(s.y) + 17
        })
    }

    pub fn outside(&self, x: i32, y: i32) -> bool {
        let (x, y) = (x - self.origin_x(), y - self.origin_y());
        x < 0 || y < 0 || x >= i32::from(self.layout.width) || y >= i32::from(self.layout.height)
    }

    fn origin_x(&self) -> i32 {
        self.origin.0
    }

    fn origin_y(&self) -> i32 {
        self.origin.1
    }
}
