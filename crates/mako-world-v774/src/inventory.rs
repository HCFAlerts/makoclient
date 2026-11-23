use mako_protocol::v774::entities::clientbound::{CloseContainer, OpenScreen};
use mako_protocol::v774::nbt::Nbt;
use mako_protocol::v774::slot::clientbound::{
    ContainerSetContent, ContainerSetData, ContainerSetSlot, Cooldown, SetCursorItem,
    SetPlayerInventory,
};
use mako_protocol::v774::slot::{MAX_CONTAINER_SLOTS, Slot};
use rustc_hash::FxHashMap;

use crate::registry::RegistryLookups;

pub const PLAYER_MENU_SLOTS: usize = 46;

const HOTBAR_START: usize = 36;
const OFFHAND_SLOT: usize = 45;

pub const fn player_inventory_slot_to_menu_index(slot: i32) -> Option<usize> {
    match slot {
        0..=8 => Some(HOTBAR_START + slot as usize),
        9..=35 => Some(slot as usize),
        36..=39 => Some(8 - (slot - 36) as usize),
        40 => Some(OFFHAND_SLOT),
        _ => None,
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct OpenContainer {
    pub id: i32,
    pub kind: i32,
    pub title: Nbt,
    pub state_id: i32,
    pub slots: Vec<Slot>,
    pub properties: FxHashMap<i16, i16>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct InventoryState {
    pub player_slots: Vec<Slot>,
    pub player_state_id: i32,
    pub cursor: Slot,
    pub held_slot: u8,
    pub open_container: Option<OpenContainer>,
    pub cooldowns: FxHashMap<String, i32>,
}

impl Default for InventoryState {
    fn default() -> Self {
        Self {
            player_slots: vec![Slot::empty(); PLAYER_MENU_SLOTS],
            player_state_id: 0,
            cursor: Slot::empty(),
            held_slot: 0,
            open_container: None,
            cooldowns: FxHashMap::default(),
        }
    }
}

impl InventoryState {
    pub fn open_screen(&mut self, p: &OpenScreen) {
        self.open_container = Some(OpenContainer {
            id: p.container_id,
            kind: p.kind,
            title: p.title.clone(),
            state_id: 0,
            slots: Vec::new(),
            properties: FxHashMap::default(),
        });
    }

    pub fn close_container(&mut self, p: &CloseContainer) -> bool {
        if let Some(open) = &self.open_container
            && (p.container_id == 0 || open.id == p.container_id)
        {
            self.open_container = None;
            return true;
        }
        false
    }

    pub fn apply_content(&mut self, p: &ContainerSetContent) -> bool {
        if p.container_id == 0 {
            self.player_state_id = p.state_id;
            for (dst, src) in self.player_slots.iter_mut().zip(p.items.iter()) {
                *dst = src.clone();
            }
            for dst in self.player_slots.iter_mut().skip(p.items.len()) {
                *dst = Slot::empty();
            }
            self.cursor = p.carried_item.clone();
            return true;
        }
        if let Some(open) = &mut self.open_container
            && open.id == p.container_id
        {
            open.state_id = p.state_id;
            open.slots = p.items.clone();
            self.cursor = p.carried_item.clone();
            return true;
        }
        false
    }

    pub fn apply_slot(&mut self, p: &ContainerSetSlot) -> bool {
        if p.container_id == -1 {
            self.cursor = p.item.clone();
            return true;
        }
        if p.container_id == -2 {
            let Some(idx) = player_inventory_slot_to_menu_index(i32::from(p.slot)) else {
                return false;
            };
            self.player_slots[idx] = p.item.clone();
            return true;
        }
        if p.container_id == 0 {
            let Some(idx) = usize::try_from(p.slot)
                .ok()
                .filter(|&i| i < self.player_slots.len())
            else {
                return false;
            };
            self.player_state_id = p.state_id;
            self.player_slots[idx] = p.item.clone();
            return true;
        }
        if let Some(open) = &mut self.open_container
            && open.id == p.container_id
        {
            let Some(idx) = usize::try_from(p.slot)
                .ok()
                .filter(|&i| i < MAX_CONTAINER_SLOTS)
            else {
                return false;
            };
            if idx >= open.slots.len() {
                open.slots.resize(idx + 1, Slot::empty());
            }
            open.state_id = p.state_id;
            open.slots[idx] = p.item.clone();
            return true;
        }
        false
    }

    pub fn apply_data(&mut self, p: &ContainerSetData) -> bool {
        if let Some(open) = &mut self.open_container
            && open.id == p.container_id
        {
            open.properties.insert(p.property, p.value);
            return true;
        }
        false
    }

    pub fn apply_cursor(&mut self, p: &SetCursorItem) {
        self.cursor = p.item.clone();
    }

    pub fn apply_player_inventory(&mut self, p: &SetPlayerInventory) -> bool {
        let Some(idx) = player_inventory_slot_to_menu_index(p.slot) else {
            return false;
        };
        self.player_slots[idx] = p.item.clone();
        true
    }

    pub fn set_held_slot(&mut self, slot: i32) -> bool {
        if (0..=8).contains(&slot) {
            self.held_slot = slot as u8;
            return true;
        }
        false
    }

    pub fn held_item(&self) -> &Slot {
        &self.player_slots[HOTBAR_START + usize::from(self.held_slot.min(8))]
    }

    pub fn held_item_name<'a>(&self, lookups: &'a RegistryLookups) -> Option<&'a str> {
        let held = self.held_item();
        if held.is_empty() {
            return None;
        }
        lookups.item_name(held.item_id)
    }

    pub fn item_name<'a>(
        &self,
        lookups: &'a RegistryLookups,
        menu_index: usize,
    ) -> Option<&'a str> {
        let slot = self.player_slots.get(menu_index)?;
        if slot.is_empty() {
            return None;
        }
        lookups.item_name(slot.item_id)
    }

    pub fn offhand_item(&self) -> &Slot {
        &self.player_slots[OFFHAND_SLOT]
    }

    pub fn apply_cooldown(&mut self, p: &Cooldown) {
        if p.cooldown_ticks <= 0 {
            self.cooldowns.remove(&p.cooldown_group);
        } else {
            self.cooldowns
                .insert(p.cooldown_group.clone(), p.cooldown_ticks);
        }
    }

    pub fn tick_cooldowns(&mut self) {
        self.cooldowns.retain(|_, ticks| {
            *ticks -= 1;
            *ticks > 0
        });
    }

    pub fn cooldown(&self, group: &str) -> i32 {
        self.cooldowns.get(group).copied().unwrap_or(0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Dimension, World};

    fn item(id: i32, count: i32) -> Slot {
        Slot {
            count,
            item_id: id,
            added: Vec::new(),
            removed: Vec::new(),
        }
    }

    #[test]
    fn player_inventory_mapping_and_slot_updates_match_vanilla() {
        assert_eq!(player_inventory_slot_to_menu_index(0), Some(36));
        assert_eq!(player_inventory_slot_to_menu_index(8), Some(44));
        assert_eq!(player_inventory_slot_to_menu_index(9), Some(9));
        assert_eq!(player_inventory_slot_to_menu_index(35), Some(35));
        assert_eq!(player_inventory_slot_to_menu_index(36), Some(8));
        assert_eq!(player_inventory_slot_to_menu_index(37), Some(7));
        assert_eq!(player_inventory_slot_to_menu_index(38), Some(6));
        assert_eq!(player_inventory_slot_to_menu_index(39), Some(5));
        assert_eq!(player_inventory_slot_to_menu_index(40), Some(45));
        assert_eq!(player_inventory_slot_to_menu_index(41), None);
        assert_eq!(player_inventory_slot_to_menu_index(-1), None);

        let mut inv = InventoryState::default();
        assert!(inv.set_held_slot(2));
        assert!(!inv.set_held_slot(9));

        assert!(inv.apply_player_inventory(&SetPlayerInventory {
            slot: 2,
            item: item(100, 1),
        }));
        assert!(inv.apply_player_inventory(&SetPlayerInventory {
            slot: 40,
            item: item(200, 1),
        }));
        assert!(inv.apply_player_inventory(&SetPlayerInventory {
            slot: 39,
            item: item(300, 1),
        }));
        assert!(!inv.apply_player_inventory(&SetPlayerInventory {
            slot: 99,
            item: item(1, 1),
        }));
        assert_eq!(inv.held_item().item_id, 100);
        assert_eq!(inv.offhand_item().item_id, 200);
        assert_eq!(inv.player_slots[5].item_id, 300);

        assert!(inv.apply_slot(&ContainerSetSlot {
            container_id: -1,
            state_id: 99,
            slot: -1,
            item: item(400, 16),
        }));
        assert_eq!(inv.cursor.item_id, 400);
        assert_eq!(inv.player_state_id, 0);

        assert!(inv.apply_slot(&ContainerSetSlot {
            container_id: -2,
            state_id: 77,
            slot: 36,
            item: item(500, 1),
        }));
        assert_eq!(inv.player_slots[8].item_id, 500);
        assert_eq!(inv.player_state_id, 0);

        assert!(inv.apply_slot(&ContainerSetSlot {
            container_id: 0,
            state_id: 4,
            slot: 10,
            item: item(600, 32),
        }));
        assert_eq!(inv.player_slots[10].item_id, 600);
        assert_eq!(inv.player_state_id, 4);

        inv.apply_cursor(&SetCursorItem {
            item: Slot::empty(),
        });
        assert!(inv.cursor.is_empty());

        let mut items = vec![Slot::empty(); PLAYER_MENU_SLOTS];
        items[38] = item(700, 5);
        assert!(inv.apply_content(&ContainerSetContent {
            container_id: 0,
            state_id: 8,
            items,
            carried_item: item(800, 2),
        }));
        assert_eq!(inv.player_state_id, 8);
        assert_eq!(inv.held_item().item_id, 700);
        assert_eq!(inv.cursor.item_id, 800);
    }

    #[test]
    fn open_container_cooldowns_and_world_reset_work() {
        let mut world = World::new(Dimension::OVERWORLD);
        world.inventory.open_screen(&OpenScreen {
            container_id: 3,
            kind: 2,
            title: Nbt::String("Chest".into()),
        });
        assert!(world.inventory.apply_content(&ContainerSetContent {
            container_id: 3,
            state_id: 1,
            items: vec![item(10, 64), item(11, 12)],
            carried_item: Slot::empty(),
        }));
        assert!(world.inventory.apply_slot(&ContainerSetSlot {
            container_id: 3,
            state_id: 2,
            slot: 5,
            item: item(12, 1),
        }));
        assert!(world.inventory.apply_data(&ContainerSetData {
            container_id: 3,
            property: 0,
            value: 150,
        }));
        let open = world.inventory.open_container.as_ref().unwrap();
        assert_eq!(open.slots.len(), 6);
        assert_eq!(open.slots[5].item_id, 12);
        assert_eq!(open.properties.get(&0), Some(&150));

        assert!(
            !world
                .inventory
                .close_container(&CloseContainer { container_id: 9 })
        );
        world.reset(Dimension::NETHER);
        assert!(world.inventory.open_container.is_none());

        world.inventory.open_screen(&OpenScreen {
            container_id: 4,
            kind: 0,
            title: Nbt::String("Hopper".into()),
        });
        assert!(
            world
                .inventory
                .close_container(&CloseContainer { container_id: 4 })
        );

        world.inventory.apply_cooldown(&Cooldown {
            cooldown_group: "minecraft:ender_pearl".into(),
            cooldown_ticks: 2,
        });
        assert_eq!(world.inventory.cooldown("minecraft:ender_pearl"), 2);
        world.inventory.tick_cooldowns();
        assert_eq!(world.inventory.cooldown("minecraft:ender_pearl"), 1);
        world.inventory.tick_cooldowns();
        assert_eq!(world.inventory.cooldown("minecraft:ender_pearl"), 0);
    }
}
