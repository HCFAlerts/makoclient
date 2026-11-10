pub const PLAYER_WINDOW_SLOTS: usize = 45;
pub const HOTBAR_START: usize = 36;
pub const HOTBAR_SIZE: u8 = 9;
pub const ARMOR_START: usize = 5;
pub const ARMOR_SLOTS: usize = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Enchantment {
    pub id: i16,
    pub level: i16,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemStack {
    pub item: u16,
    pub count: u8,
    pub damage: i16,
    pub enchantments: Vec<Enchantment>,
    pub tag_hash: u64,
}

impl ItemStack {
    pub fn enchantment_level(&self, id: i16) -> i16 {
        self.enchantments
            .iter()
            .find(|e| e.id == id)
            .map_or(0, |e| e.level)
    }
}

#[derive(Debug, Clone)]
pub struct Inventory {
    slots: [Option<ItemStack>; PLAYER_WINDOW_SLOTS],
    selected: u8,
}

impl Default for Inventory {
    fn default() -> Self {
        Self {
            slots: std::array::from_fn(|_| None),
            selected: 0,
        }
    }
}

impl Inventory {
    pub fn selected(&self) -> u8 {
        self.selected
    }

    pub fn select(&mut self, slot: u8) {
        self.selected = slot.min(HOTBAR_SIZE - 1);
    }

    pub fn slot(&self, index: usize) -> Option<&ItemStack> {
        self.slots.get(index)?.as_ref()
    }

    pub fn set_slot(&mut self, index: usize, stack: Option<ItemStack>) -> bool {
        match self.slots.get_mut(index) {
            Some(slot) => {
                *slot = stack;
                true
            }
            None => false,
        }
    }

    pub fn held(&self) -> Option<&ItemStack> {
        self.slot(HOTBAR_START + usize::from(self.selected))
    }

    pub fn max_armor_enchantment_level(&self, id: i16) -> i16 {
        (ARMOR_START..ARMOR_START + ARMOR_SLOTS)
            .filter_map(|i| self.slot(i))
            .map(|stack| stack.enchantment_level(id))
            .max()
            .unwrap_or(0)
    }

    pub fn clear(&mut self) {
        self.slots.fill(None);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Effect {
    pub id: u8,
    pub amplifier: i8,
}

#[derive(Debug, Clone, Default)]
pub struct Effects {
    list: Vec<Effect>,
}

impl Effects {
    pub fn apply(&mut self, effect: Effect) {
        match self.list.iter_mut().find(|e| e.id == effect.id) {
            Some(existing) => *existing = effect,
            None => self.list.push(effect),
        }
    }

    pub fn remove(&mut self, id: u8) {
        self.list.retain(|e| e.id != id);
    }

    pub fn get(&self, id: u8) -> Option<Effect> {
        self.list.iter().find(|e| e.id == id).copied()
    }

    pub fn clear(&mut self) {
        self.list.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stack(item: u16, ench: &[(i16, i16)]) -> ItemStack {
        ItemStack {
            item,
            count: 1,
            damage: 0,
            enchantments: ench
                .iter()
                .map(|&(id, level)| Enchantment { id, level })
                .collect(),
            tag_hash: 0,
        }
    }

    #[test]
    fn held_follows_selected_hotbar_slot() {
        let mut inv = Inventory::default();
        assert!(inv.set_slot(HOTBAR_START + 2, Some(stack(257, &[]))));
        assert!(inv.held().is_none());
        inv.select(2);
        assert_eq!(inv.held().map(|s| s.item), Some(257));
        inv.select(200);
        assert_eq!(inv.selected(), 8);
        assert!(!inv.set_slot(PLAYER_WINDOW_SLOTS, None));
    }

    #[test]
    fn armor_enchantment_takes_the_highest_level() {
        let mut inv = Inventory::default();
        inv.set_slot(5, Some(stack(298, &[(6, 1)])));
        inv.set_slot(8, Some(stack(301, &[(6, 3)])));
        assert_eq!(inv.max_armor_enchantment_level(6), 3);
        assert_eq!(inv.max_armor_enchantment_level(7), 0);
    }

    #[test]
    fn effects_replace_by_id() {
        let mut fx = Effects::default();
        fx.apply(Effect {
            id: 3,
            amplifier: 0,
        });
        fx.apply(Effect {
            id: 3,
            amplifier: 2,
        });
        assert_eq!(fx.get(3).map(|e| e.amplifier), Some(2));
        fx.remove(3);
        assert!(fx.get(3).is_none());
    }
}
