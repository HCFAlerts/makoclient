use mako_world::inventory::{HOTBAR_SIZE, HOTBAR_START, MAIN_START};
use mako_world::{Inventory, ItemStack};

use crate::crafting;
use crate::items::{
    armor_slot, can_merge, container_item, has_subtypes, is_stackable, max_stack, same_item,
    tags_equal,
};
use crate::rules::is_smeltable;
use crate::window::{Kind, OUTSIDE, Rule, Window};

const MAX_TRANSFER_RETRIES: usize = 4096;
const HOTBAR_COUNT: usize = 9;

fn split(stack: &mut ItemStack, count: u8) -> ItemStack {
    let count = count.min(stack.count);
    stack.count -= count;
    let mut part = stack.clone();
    part.count = count;
    part
}

fn clamp_count(count: i32) -> u8 {
    count.clamp(0, i32::from(i8::MAX)) as u8
}

fn result_taken(before: Option<&ItemStack>, after: Option<&ItemStack>) -> bool {
    match (before, after) {
        (Some(_), None) => true,
        (Some(before), Some(after)) => after.count < before.count,
        _ => false,
    }
}

impl Window {
    pub fn reset_drag(&mut self) {
        self.drag.event = 0;
        self.drag.slots.clear();
    }

    fn can_add(
        &self,
        inv: &Inventory,
        index: usize,
        stack: &ItemStack,
        size_matters: bool,
    ) -> bool {
        match self.stack(inv, index) {
            None => true,
            Some(held) => {
                if same_item(held, stack) && tags_equal(held, stack) {
                    let extra = if size_matters {
                        0
                    } else {
                        u32::from(stack.count)
                    };
                    u32::from(held.count) + extra <= u32::from(max_stack(stack.item))
                } else {
                    false
                }
            }
        }
    }

    fn can_merge_slot(&self, index: usize) -> bool {
        let output = self.layout.slots.get(index).map(|s| s.rule) == Some(Rule::Output);
        let allowed = self
            .merge
            .as_ref()
            .is_none_or(|slots| slots.contains(&index));
        allowed
            && self.locked != Some(index)
            && !(output && matches!(self.layout.kind, Kind::Player | Kind::Crafting))
    }

    fn gives_whole_stacks(&self, index: usize) -> bool {
        self.layout.slots.get(index).map(|s| s.rule) == Some(Rule::Output)
            && matches!(
                self.layout.kind,
                Kind::Player | Kind::Crafting | Kind::Merchant
            )
    }

    fn take_from_slot(
        &mut self,
        inv: &mut Inventory,
        index: usize,
        count: u8,
    ) -> Option<ItemStack> {
        let whole = self.gives_whole_stacks(index);
        let stack = self.stack_mut(inv, index)?;
        let count = if whole { stack.count } else { count };
        let part = split(stack, count);
        let empty = stack.count == 0;
        if empty {
            self.set_stack(inv, index, None);
        }
        Some(part)
    }

    pub(crate) fn crafting_columns(&self) -> Option<usize> {
        match self.layout.kind {
            Kind::Player => Some(2),
            Kind::Crafting => Some(3),
            _ => None,
        }
    }

    fn crafting_matrix(&self, inv: &Inventory) -> Vec<Option<ItemStack>> {
        let Some(columns) = self.crafting_columns() else {
            return Vec::new();
        };
        (1..=columns * columns)
            .map(|i| self.stack(inv, i).cloned())
            .collect()
    }

    pub(crate) fn predict_crafting(&mut self, inv: &mut Inventory) {
        if let Some(columns) = self.crafting_columns() {
            let grid = self.crafting_matrix(inv);
            let result = crafting::find(&grid, columns);
            self.set_stack(inv, 0, result);
        }
    }

    fn consume_craft(&mut self, inv: &mut Inventory) {
        let Some(columns) = self.crafting_columns() else {
            return;
        };
        let kept = crafting::kept_cell(&self.crafting_matrix(inv)).map(|cell| cell + 1);
        for index in 1..=columns * columns {
            let Some(mut stack) = self.stack(inv, index).cloned() else {
                continue;
            };
            if Some(index) == kept && stack.count == 1 {
                continue;
            }
            if stack.count > 1 {
                stack.count -= 1;
                self.set_stack(inv, index, Some(stack));
            } else {
                let left = container_item(stack.item).map(|item| ItemStack::new(item, 1, 0));
                self.set_stack(inv, index, left);
            }
        }
    }

    fn merchant_inputs<'a>(&'a self, inv: &'a Inventory) -> [Option<&'a ItemStack>; 2] {
        [self.stack(inv, 0), self.stack(inv, 1)]
    }

    pub fn predict_trade(&mut self, inv: &mut Inventory) {
        if self.layout.kind == Kind::Merchant {
            let result = self.merchant.result(self.merchant_inputs(inv));
            self.set_stack(inv, 2, result);
        }
    }

    fn pay_trade(&mut self, inv: &mut Inventory) {
        let mut merchant = std::mem::take(&mut self.merchant);
        let price = merchant.pay(self.merchant_inputs(inv));
        self.merchant = merchant;
        for (index, count) in price.into_iter().flatten().enumerate() {
            if count > 0 {
                self.take_from_slot(inv, index, count);
            }
        }
        self.predict_trade(inv);
    }

    fn merchant_click(
        &mut self,
        inv: &mut Inventory,
        cursor: &mut Option<ItemStack>,
        slot: i32,
        button: i32,
        mode: i32,
        creative: bool,
    ) -> Option<ItemStack> {
        let before = self.merchant_inputs(inv).map(|stack| stack.cloned());
        let taking = slot == 2 && matches!(mode, 0 | 2 | 4);
        let held = taking.then(|| self.stack(inv, 2).cloned()).flatten();
        let result = self.slot_click_inner(inv, cursor, slot, button, mode, creative);
        if let Some(held) = held
            && result_taken(Some(&held), self.stack(inv, 2))
        {
            self.pay_trade(inv);
        } else if before != self.merchant_inputs(inv).map(|stack| stack.cloned()) {
            self.predict_trade(inv);
        }
        result
    }

    fn craft_shifted(&mut self, inv: &mut Inventory, index: usize) {
        if index == 2 && self.layout.kind == Kind::Merchant {
            self.pay_trade(inv);
        }
        if index == 0 && self.crafting_columns().is_some() {
            self.consume_craft(inv);
            self.predict_crafting(inv);
        }
    }

    pub fn slot_click(
        &mut self,
        inv: &mut Inventory,
        cursor: &mut Option<ItemStack>,
        slot: i32,
        button: i32,
        mode: i32,
        creative: bool,
    ) -> Option<ItemStack> {
        if self.locked.is_some() && self.locked == usize::try_from(slot).ok() && mode != 5 {
            return None;
        }
        if self.take_whole.is_some() && self.take_whole == usize::try_from(slot).ok() {
            return self.whole_click(inv, cursor, slot, button, mode, creative);
        }
        if self.layout.kind == Kind::Merchant {
            return self.merchant_click(inv, cursor, slot, button, mode, creative);
        }
        if self.crafting_columns().is_none() {
            return self.slot_click_inner(inv, cursor, slot, button, mode, creative);
        }
        let before = self.crafting_matrix(inv);
        let taking = slot == 0 && matches!(mode, 0 | 2 | 4);
        let held_before = taking.then(|| self.stack(inv, 0).cloned()).flatten();
        let result = self.slot_click_inner(inv, cursor, slot, button, mode, creative);
        if let Some(before) = held_before
            && result_taken(Some(&before), self.stack(inv, 0))
        {
            self.consume_craft(inv);
        }
        if before != self.crafting_matrix(inv) {
            self.predict_crafting(inv);
        }
        result
    }

    fn whole_click(
        &mut self,
        inv: &mut Inventory,
        cursor: &mut Option<ItemStack>,
        slot: i32,
        button: i32,
        mode: i32,
        creative: bool,
    ) -> Option<ItemStack> {
        let button = match (mode, button) {
            (0, 1) => 0,
            (4, 0) => 1,
            _ => button,
        };
        if mode == 1 {
            let mut trial = self.clone();
            let mut trial_inv = inv.clone();
            let mut trial_cursor = cursor.clone();
            trial.slot_click_inner(
                &mut trial_inv,
                &mut trial_cursor,
                slot,
                button,
                mode,
                creative,
            );
            let index = usize::try_from(slot).ok()?;
            if trial.stack(&trial_inv, index).is_some() {
                return None;
            }
        }
        self.slot_click_inner(inv, cursor, slot, button, mode, creative)
    }

    fn slot_click_inner(
        &mut self,
        inv: &mut Inventory,
        cursor: &mut Option<ItemStack>,
        slot: i32,
        button: i32,
        mode: i32,
        creative: bool,
    ) -> Option<ItemStack> {
        let index = usize::try_from(slot).ok().filter(|&i| i < self.len());
        if mode == 5 {
            self.drag_step(inv, cursor, index, button, creative);
            return None;
        }
        if self.drag.event != 0 {
            self.reset_drag();
            return None;
        }
        if (mode == 0 || mode == 1) && (button == 0 || button == 1) {
            if slot == OUTSIDE {
                if let Some(held) = cursor.as_mut() {
                    if button == 0 {
                        self.dropped.extend(cursor.take());
                    } else {
                        let one = split(held, 1);
                        self.dropped.push(one);
                        if held.count == 0 {
                            *cursor = None;
                        }
                    }
                }
                return None;
            }
            let index = index?;
            if mode == 1 {
                return self.shift_click(inv, index);
            }
            return self.plain_click(inv, cursor, index, button);
        }
        if mode == 2 && (0..i32::from(HOTBAR_SIZE)).contains(&button) {
            if let Some(index) = index {
                self.hotbar_swap(inv, index, button as usize);
            }
            return None;
        }
        if mode == 3 && creative && cursor.is_none() {
            if let Some(index) = index
                && let Some(held) = self.stack(inv, index)
            {
                let mut copy = held.clone();
                copy.count = max_stack(copy.item);
                *cursor = Some(copy);
            }
            return None;
        }
        if mode == 4 && cursor.is_none() {
            if let Some(index) = index {
                let count = match self.stack(inv, index) {
                    Some(_) if button == 0 => 1,
                    Some(held) => held.count,
                    None => return None,
                };
                let part = self.take_from_slot(inv, index, count);
                self.dropped.extend(part);
            }
            return None;
        }
        if mode == 6
            && let Some(index) = index
        {
            self.double_click(inv, cursor, index, button);
        }
        None
    }

    fn plain_click(
        &mut self,
        inv: &mut Inventory,
        cursor: &mut Option<ItemStack>,
        index: usize,
        button: i32,
    ) -> Option<ItemStack> {
        let clicked = self.stack(inv, index).cloned();
        let result = clicked.clone();
        match (clicked, cursor.take()) {
            (None, None) => {}
            (None, Some(mut held)) => {
                if self.valid(index, &held) {
                    let wanted = if button == 0 { held.count } else { 1 };
                    let count = wanted.min(self.limit(index, &held));
                    let placed = split(&mut held, count);
                    self.set_stack(inv, index, Some(placed));
                    if held.count != 0 {
                        *cursor = Some(held);
                    }
                } else {
                    *cursor = Some(held);
                }
            }
            (Some(slot_stack), None) => {
                let wanted = if button == 0 {
                    slot_stack.count
                } else {
                    slot_stack.count.div_ceil(2)
                };
                *cursor = self.take_from_slot(inv, index, wanted);
            }
            (Some(mut slot_stack), Some(mut held)) => {
                if self.valid(index, &held) {
                    if same_item(&slot_stack, &held) && tags_equal(&slot_stack, &held) {
                        let wanted = if button == 0 { held.count } else { 1 };
                        let room = self.limit(index, &held).saturating_sub(slot_stack.count);
                        let stack_room = max_stack(held.item).saturating_sub(slot_stack.count);
                        let count = wanted.min(room).min(stack_room);
                        split(&mut held, count);
                        slot_stack.count += count;
                        self.set_stack(inv, index, Some(slot_stack));
                        if held.count != 0 {
                            *cursor = Some(held);
                        }
                    } else if held.count <= self.limit(index, &held) {
                        self.set_stack(inv, index, Some(held));
                        *cursor = Some(slot_stack);
                    } else {
                        *cursor = Some(held);
                    }
                } else if slot_stack.item == held.item
                    && max_stack(held.item) > 1
                    && (!has_subtypes(held.item) || slot_stack.damage == held.damage)
                    && tags_equal(&slot_stack, &held)
                {
                    let count = slot_stack.count;
                    if count > 0
                        && u32::from(count) + u32::from(held.count)
                            <= u32::from(max_stack(held.item))
                    {
                        held.count += count;
                        self.set_stack(inv, index, None);
                    }
                    *cursor = Some(held);
                } else {
                    *cursor = Some(held);
                }
            }
        }
        result
    }

    fn shift_click(&mut self, inv: &mut Inventory, index: usize) -> Option<ItemStack> {
        let first = self.transfer(inv, index)?;
        let item = first.item;
        self.craft_shifted(inv, index);
        for _ in 0..MAX_TRANSFER_RETRIES {
            if self.stack(inv, index).map(|s| s.item) != Some(item) {
                break;
            }
            if self.transfer(inv, index).is_none() {
                break;
            }
            self.craft_shifted(inv, index);
        }
        Some(first)
    }

    fn hotbar_swap(&mut self, inv: &mut Inventory, index: usize, hotbar: usize) {
        let hotbar_slot = HOTBAR_START + hotbar;
        let Some(slot_stack) = self.stack(inv, index).cloned() else {
            let Some(held) = inv.slot(hotbar_slot).cloned() else {
                return;
            };
            if self.valid(index, &held) {
                inv.set_slot(hotbar_slot, None);
                self.set_stack(inv, index, Some(held));
            }
            return;
        };
        let hotbar_stack = inv.slot(hotbar_slot).cloned();
        let in_inventory = self.is_player_inventory(index);
        let mut allowed = match &hotbar_stack {
            None => true,
            Some(stack) => in_inventory && self.valid(index, stack),
        };
        let mut empty = None;
        if !allowed {
            empty = first_empty_stack(inv);
            allowed = empty.is_some();
        }
        if !allowed {
            return;
        }
        inv.set_slot(hotbar_slot, Some(slot_stack.clone()));
        let invalid_here = match &hotbar_stack {
            Some(stack) => !in_inventory || !self.valid(index, stack),
            None => false,
        };
        if invalid_here {
            if empty.is_some()
                && let Some(stack) = hotbar_stack
            {
                add_to_inventory(inv, stack);
                self.set_stack(inv, index, None);
            }
        } else {
            self.set_stack(inv, index, hotbar_stack);
        }
    }

    fn double_click(
        &mut self,
        inv: &mut Inventory,
        cursor: &mut Option<ItemStack>,
        index: usize,
        button: i32,
    ) {
        let Some(mut held) = cursor.take() else {
            return;
        };
        let source_has_stack = self.stack(inv, index).is_some();
        if source_has_stack {
            *cursor = Some(held);
            return;
        }
        let count = self.len();
        let (start, step): (i64, i64) = if button == 0 {
            (0, 1)
        } else {
            (count as i64 - 1, -1)
        };
        let max = max_stack(held.item);
        for pass in 0..2 {
            let mut at = start;
            while at >= 0 && (at as usize) < count && held.count < max {
                let i = at as usize;
                at += step;
                let Some(candidate) = self.stack(inv, i) else {
                    continue;
                };
                let full = candidate.count == max_stack(candidate.item);
                let take = (max - held.count).min(candidate.count);
                let whole_only = self.take_whole == Some(i) || self.gives_whole_stacks(i);
                let whole = !whole_only || take == candidate.count;
                let eligible = self.can_add(inv, i, &held, true)
                    && self.can_merge_slot(i)
                    && whole
                    && (pass != 0 || !full);
                if !eligible {
                    continue;
                }
                if let Some(part) = self.take_from_slot(inv, i, take) {
                    held.count += part.count;
                    if i == 2 && self.layout.kind == Kind::Merchant {
                        self.pay_trade(inv);
                    }
                }
            }
        }
        *cursor = Some(held);
    }

    fn drag_step(
        &mut self,
        inv: &mut Inventory,
        cursor: &mut Option<ItemStack>,
        index: Option<usize>,
        button: i32,
        creative: bool,
    ) {
        let previous = self.drag.event;
        self.drag.event = (button & 3) as u8;
        let changed = (previous != 1 || self.drag.event != 2) && previous != self.drag.event;
        if changed || cursor.is_none() {
            self.reset_drag();
        } else if self.drag.event == 0 {
            self.drag.mode = ((button >> 2) & 3) as u8;
            if self.drag.mode == 0 || self.drag.mode == 1 || (self.drag.mode == 2 && creative) {
                self.drag.event = 1;
                self.drag.slots.clear();
            } else {
                self.reset_drag();
            }
        } else if self.drag.event == 1 {
            let (Some(index), Some(held)) = (index, cursor.as_ref()) else {
                return;
            };
            if self.can_add(inv, index, held, true)
                && self.valid(index, held)
                && usize::from(held.count) > self.drag.slots.len()
                && !self.drag.slots.contains(&index)
            {
                self.drag.slots.push(index);
            }
        } else if self.drag.event == 2 {
            if !self.drag.slots.is_empty()
                && let Some(template) = cursor.clone()
            {
                let slots = std::mem::take(&mut self.drag.slots);
                let mut remaining = i32::from(template.count);
                for &slot in &slots {
                    if self.can_add(inv, slot, &template, true)
                        && self.valid(slot, &template)
                        && usize::from(template.count) >= slots.len()
                    {
                        let existing = self.stack(inv, slot).map_or(0, |s| i32::from(s.count));
                        let base = match self.drag.mode {
                            0 => i32::from(template.count) / slots.len() as i32,
                            1 => 1,
                            _ => i32::from(max_stack(template.item)),
                        };
                        let mut placed = template.clone();
                        let total = (base + existing)
                            .min(i32::from(max_stack(template.item)))
                            .min(i32::from(self.limit(slot, &template)));
                        placed.count = clamp_count(total);
                        remaining -= total - existing;
                        self.set_stack(inv, slot, Some(placed));
                    }
                }
                *cursor = (remaining > 0).then(|| {
                    let mut left = template;
                    left.count = clamp_count(remaining);
                    left
                });
            }
            self.reset_drag();
        } else {
            self.reset_drag();
        }
    }

    fn merge(
        &mut self,
        inv: &mut Inventory,
        stack: &mut ItemStack,
        start: usize,
        end: usize,
        reverse: bool,
    ) -> bool {
        let mut changed = false;
        let max = max_stack(stack.item);
        let order: Vec<usize> = if reverse {
            (start..end).rev().collect()
        } else {
            (start..end).collect()
        };
        if is_stackable(stack) {
            for &i in &order {
                if stack.count == 0 {
                    break;
                }
                let Some(target) = self.stack_mut(inv, i) else {
                    continue;
                };
                if can_merge(target, stack) {
                    let total = u32::from(target.count) + u32::from(stack.count);
                    if total <= u32::from(max) {
                        stack.count = 0;
                        target.count = total as u8;
                        changed = true;
                    } else if target.count < max {
                        stack.count -= max - target.count;
                        target.count = max;
                        changed = true;
                    }
                }
            }
        }
        if stack.count > 0 {
            for &i in &order {
                if i < self.len() && self.stack(inv, i).is_none() {
                    self.set_stack(inv, i, Some(stack.clone()));
                    stack.count = 0;
                    changed = true;
                    break;
                }
            }
        }
        changed
    }

    fn transfer(&mut self, inv: &mut Inventory, index: usize) -> Option<ItemStack> {
        let original = self.stack(inv, index)?.clone();
        let mut stack = original.clone();
        let total = self.len();
        let container = self.layout.container;
        let moved = match self.layout.kind {
            Kind::Player => self.transfer_player(inv, &mut stack, index),
            Kind::Chest | Kind::Hopper | Kind::Dispenser => {
                if index < container {
                    self.merge(inv, &mut stack, container, total, true)
                } else {
                    self.merge(inv, &mut stack, 0, container, false)
                }
            }
            Kind::Furnace => {
                if index == 2 {
                    self.merge(inv, &mut stack, 3, 39, true)
                } else if index != 0 && index != 1 {
                    if is_smeltable(&stack) {
                        self.merge(inv, &mut stack, 0, 1, false)
                    } else if self.valid(1, &stack) {
                        self.merge(inv, &mut stack, 1, 2, false)
                    } else if (3..30).contains(&index) {
                        self.merge(inv, &mut stack, 30, 39, false)
                    } else if (30..39).contains(&index) {
                        self.merge(inv, &mut stack, 3, 30, false)
                    } else {
                        false
                    }
                } else {
                    self.merge(inv, &mut stack, 3, 39, false)
                }
            }
            Kind::Crafting => {
                if index == 0 {
                    self.merge(inv, &mut stack, 10, 46, true)
                } else if (10..37).contains(&index) {
                    self.merge(inv, &mut stack, 37, 46, false)
                } else if (37..46).contains(&index) {
                    self.merge(inv, &mut stack, 10, 37, false)
                } else {
                    self.merge(inv, &mut stack, 10, 46, false)
                }
            }
            Kind::Anvil => {
                if index == 2 {
                    self.merge(inv, &mut stack, 3, 39, true)
                } else if index != 0 && index != 1 {
                    (3..39).contains(&index) && self.merge(inv, &mut stack, 0, 2, false)
                } else {
                    self.merge(inv, &mut stack, 3, 39, false)
                }
            }
            Kind::Merchant => match index {
                2 => self.merge(inv, &mut stack, 3, 39, true),
                3..30 => self.merge(inv, &mut stack, 30, 39, false),
                30..39 => self.merge(inv, &mut stack, 3, 30, false),
                _ => self.merge(inv, &mut stack, 3, 39, false),
            },
            Kind::Beacon => {
                if index == 0 {
                    self.merge(inv, &mut stack, 1, 37, true)
                } else if self.stack(inv, 0).is_none() && self.valid(0, &stack) && stack.count == 1
                {
                    self.merge(inv, &mut stack, 0, 1, false)
                } else if index < 28 {
                    self.merge(inv, &mut stack, 28, 37, false)
                } else {
                    self.merge(inv, &mut stack, 1, 28, false)
                }
            }
            Kind::Enchanting => self.transfer_enchanting(inv, &mut stack, index),
            Kind::Brewing => self.transfer_brewing(inv, &mut stack, index),
        };
        if !moved {
            return None;
        }
        if stack.count == 0 {
            self.set_stack(inv, index, None);
        } else {
            self.set_stack(inv, index, Some(stack.clone()));
        }
        if stack.count == original.count {
            return None;
        }
        Some(original)
    }

    fn transfer_player(
        &mut self,
        inv: &mut Inventory,
        stack: &mut ItemStack,
        index: usize,
    ) -> bool {
        if index == 0 || (1..9).contains(&index) {
            return self.merge(inv, stack, 9, 45, index == 0);
        }
        if let Some(kind) = armor_slot(stack.item) {
            let target = 5 + usize::from(kind);
            if self.stack(inv, target).is_none() {
                return self.merge(inv, stack, target, target + 1, false);
            }
        }
        if (9..36).contains(&index) {
            self.merge(inv, stack, 36, 45, false)
        } else if (36..45).contains(&index) {
            self.merge(inv, stack, 9, 36, false)
        } else {
            self.merge(inv, stack, 9, 45, false)
        }
    }

    fn transfer_enchanting(
        &mut self,
        inv: &mut Inventory,
        stack: &mut ItemStack,
        index: usize,
    ) -> bool {
        if index < 2 {
            return self.merge(inv, stack, 2, 38, true);
        }
        if stack.item == 351 && stack.damage == 4 {
            return self.merge(inv, stack, 1, 2, true);
        }
        if self.stack(inv, 0).is_some() || !self.valid(0, stack) {
            return false;
        }
        if stack.tag_hash != 0 && stack.count == 1 {
            self.set_stack(inv, 0, Some(stack.clone()));
            stack.count = 0;
        } else if stack.count >= 1 {
            let mut one = stack.clone();
            one.count = 1;
            one.enchantments.clear();
            one.tag_hash = 0;
            one.raw_tag = None;
            self.set_stack(inv, 0, Some(one));
            stack.count -= 1;
        }
        true
    }

    fn transfer_brewing(
        &mut self,
        inv: &mut Inventory,
        stack: &mut ItemStack,
        index: usize,
    ) -> bool {
        if index < 4 {
            return self.merge(inv, stack, 4, 40, true);
        }
        if self.valid(3, stack) {
            if self.merge(inv, stack, 3, 4, false) {
                return true;
            }
        } else if self.valid(0, stack) {
            return self.merge(inv, stack, 0, 3, false);
        }
        if (4..31).contains(&index) {
            self.merge(inv, stack, 31, 40, false)
        } else if (31..40).contains(&index) {
            self.merge(inv, stack, 4, 31, false)
        } else {
            self.merge(inv, stack, 4, 40, false)
        }
    }
}

fn first_empty_stack(inv: &Inventory) -> Option<usize> {
    (HOTBAR_START..HOTBAR_START + HOTBAR_COUNT)
        .chain(MAIN_START..HOTBAR_START)
        .find(|&i| inv.slot(i).is_none())
}

fn add_to_inventory(inv: &mut Inventory, mut stack: ItemStack) -> bool {
    let order: Vec<usize> = (HOTBAR_START..HOTBAR_START + 9)
        .chain(MAIN_START..HOTBAR_START)
        .collect();
    if is_stackable(&stack) {
        let max = max_stack(stack.item);
        for &i in &order {
            if stack.count == 0 {
                break;
            }
            if let Some(target) = inv.slot_mut(i)
                && can_merge(target, &stack)
                && same_item(target, &stack)
            {
                let room = max.saturating_sub(target.count);
                let moved = room.min(stack.count);
                target.count += moved;
                stack.count -= moved;
            }
        }
    }
    if stack.count > 0
        && let Some(i) = first_empty_stack(inv)
    {
        inv.set_slot(i, Some(stack));
        return true;
    }
    stack.count == 0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::window::Layout;

    fn player() -> (Window, Inventory) {
        (Window::player(), Inventory::default())
    }

    fn table() -> (Window, Inventory) {
        (Window::open(1, Layout::crafting()), Inventory::default())
    }

    fn put(window: &mut Window, inv: &mut Inventory, index: usize, item: u16, count: u8) {
        window.set_stack(inv, index, Some(ItemStack::new(item, count, 0)));
    }

    fn click(
        window: &mut Window,
        inv: &mut Inventory,
        cursor: &mut Option<ItemStack>,
        slot: i32,
        button: i32,
        mode: i32,
    ) {
        window.slot_click(inv, cursor, slot, button, mode, false);
    }

    fn at(window: &Window, inv: &Inventory, index: usize) -> Option<ItemStack> {
        window.stack(inv, index).cloned()
    }

    fn held(inv: &Inventory, index: usize) -> Option<ItemStack> {
        inv.slot(index).cloned()
    }

    #[test]
    fn a_locked_slot_ignores_clicks() {
        let mut window = Window::open(1, Layout::anvil());
        let mut inv = Inventory::default();
        let mut cursor = None;
        put(&mut window, &mut inv, 2, 276, 1);
        window.locked = Some(2);
        for mode in 0..=4 {
            click(&mut window, &mut inv, &mut cursor, 2, 0, mode);
        }
        assert_eq!(cursor, None);
        assert_eq!(at(&window, &inv, 2), Some(ItemStack::new(276, 1, 0)));
        window.locked = None;
        click(&mut window, &mut inv, &mut cursor, 2, 0, 0);
        assert_eq!(cursor, Some(ItemStack::new(276, 1, 0)));
    }

    #[test]
    fn double_click_does_not_gather_from_a_locked_slot() {
        let mut window = Window::open(1, Layout::anvil());
        let mut inv = Inventory::default();
        let mut cursor = Some(ItemStack::new(4, 3, 0));
        put(&mut window, &mut inv, 2, 4, 5);
        window.locked = Some(2);
        click(&mut window, &mut inv, &mut cursor, 3, 0, 6);
        assert_eq!(cursor, Some(ItemStack::new(4, 3, 0)));
        assert_eq!(at(&window, &inv, 2), Some(ItemStack::new(4, 5, 0)));
    }

    #[test]
    fn a_take_whole_slot_gives_up_its_stack_only_in_full() {
        let mut window = Window::open(1, Layout::anvil());
        let mut inv = Inventory::default();
        window.take_whole = Some(2);
        let mut cursor = None;
        put(&mut window, &mut inv, 2, 4, 16);
        click(&mut window, &mut inv, &mut cursor, 2, 1, 0);
        assert_eq!(cursor.take(), Some(ItemStack::new(4, 16, 0)));
        assert_eq!(at(&window, &inv, 2), None);
        put(&mut window, &mut inv, 2, 4, 16);
        click(&mut window, &mut inv, &mut cursor, 2, 0, 4);
        assert_eq!(window.dropped, vec![ItemStack::new(4, 16, 0)]);
        assert_eq!(at(&window, &inv, 2), None);
        for slot in 4..39 {
            put(&mut window, &mut inv, slot, 1, 64);
        }
        put(&mut window, &mut inv, 3, 4, 56);
        put(&mut window, &mut inv, 2, 4, 16);
        click(&mut window, &mut inv, &mut cursor, 2, 0, 1);
        assert_eq!(at(&window, &inv, 2), Some(ItemStack::new(4, 16, 0)));
        assert_eq!(at(&window, &inv, 3), Some(ItemStack::new(4, 56, 0)));
        window.set_stack(&mut inv, 3, None);
        cursor = Some(ItemStack::new(4, 56, 0));
        click(&mut window, &mut inv, &mut cursor, 3, 0, 6);
        assert_eq!(cursor, Some(ItemStack::new(4, 56, 0)));
        assert_eq!(at(&window, &inv, 2), Some(ItemStack::new(4, 16, 0)));
        cursor = Some(ItemStack::new(4, 40, 0));
        click(&mut window, &mut inv, &mut cursor, 3, 0, 6);
        assert_eq!(cursor, Some(ItemStack::new(4, 56, 0)));
        assert_eq!(at(&window, &inv, 2), None);
    }

    fn seeded_table(item: u16, count: u8) -> (Window, Inventory, Option<ItemStack>) {
        let (mut window, mut inv) = table();
        let mut cursor = Some(ItemStack::new(item, count, 0));
        click(&mut window, &mut inv, &mut cursor, 1, 0, 0);
        (window, inv, cursor)
    }

    #[test]
    fn placing_a_log_predicts_planks_before_the_server_answers() {
        let (mut window, mut inv) = player();
        let mut cursor = None;
        put(&mut window, &mut inv, 36, 17, 2);
        click(&mut window, &mut inv, &mut cursor, 36, 0, 0);
        assert_eq!(cursor, Some(ItemStack::new(17, 2, 0)));
        assert_eq!(at(&window, &inv, 0), None);
        click(&mut window, &mut inv, &mut cursor, 1, 0, 0);
        assert_eq!(cursor, None);
        assert_eq!(at(&window, &inv, 0), Some(ItemStack::new(5, 4, 0)));
    }

    #[test]
    fn taking_the_result_consumes_one_item_per_cell() {
        let (mut window, mut inv) = player();
        let mut cursor = None;
        put(&mut window, &mut inv, 36, 17, 2);
        click(&mut window, &mut inv, &mut cursor, 36, 0, 0);
        click(&mut window, &mut inv, &mut cursor, 1, 0, 0);
        click(&mut window, &mut inv, &mut cursor, 0, 0, 0);
        assert_eq!(cursor, Some(ItemStack::new(5, 4, 0)));
        assert_eq!(at(&window, &inv, 1), Some(ItemStack::new(17, 1, 0)));
        assert_eq!(at(&window, &inv, 0), Some(ItemStack::new(5, 4, 0)));
        click(&mut window, &mut inv, &mut cursor, 0, 0, 0);
        assert_eq!(cursor, Some(ItemStack::new(5, 8, 0)));
        assert_eq!(at(&window, &inv, 1), None);
        assert_eq!(at(&window, &inv, 0), None);
    }

    #[test]
    fn emptying_the_grid_clears_the_result() {
        let (mut window, mut inv, mut cursor) = seeded_table(17, 1);
        assert_eq!(at(&window, &inv, 0), Some(ItemStack::new(5, 4, 0)));
        click(&mut window, &mut inv, &mut cursor, 1, 0, 0);
        assert_eq!(cursor, Some(ItemStack::new(17, 1, 0)));
        assert_eq!(at(&window, &inv, 0), None);
    }

    #[test]
    fn a_grid_without_a_recipe_has_no_result() {
        let (mut window, mut inv) = player();
        let mut cursor = None;
        put(&mut window, &mut inv, 36, 3, 1);
        put(&mut window, &mut inv, 37, 1, 1);
        click(&mut window, &mut inv, &mut cursor, 36, 0, 0);
        click(&mut window, &mut inv, &mut cursor, 1, 0, 0);
        click(&mut window, &mut inv, &mut cursor, 37, 0, 0);
        click(&mut window, &mut inv, &mut cursor, 2, 0, 0);
        assert_eq!(at(&window, &inv, 0), None);
    }

    #[test]
    fn the_result_follows_the_grid_as_it_fills() {
        let (mut window, mut inv) = player();
        let mut cursor = None;
        put(&mut window, &mut inv, 36, 5, 4);
        click(&mut window, &mut inv, &mut cursor, 36, 0, 0);
        for slot in [1, 3] {
            click(&mut window, &mut inv, &mut cursor, slot, 1, 0);
        }
        assert_eq!(at(&window, &inv, 0), Some(ItemStack::new(280, 4, 0)));
        for slot in [2, 4] {
            click(&mut window, &mut inv, &mut cursor, slot, 1, 0);
        }
        assert_eq!(at(&window, &inv, 0), Some(ItemStack::new(58, 1, 0)));
    }

    #[test]
    fn dragging_planks_over_the_grid_predicts_a_crafting_table() {
        let (mut window, mut inv) = player();
        let mut cursor = Some(ItemStack::new(5, 4, 0));
        click(&mut window, &mut inv, &mut cursor, OUTSIDE, 0, 5);
        for slot in 1..=4 {
            click(&mut window, &mut inv, &mut cursor, slot, 1, 5);
        }
        click(&mut window, &mut inv, &mut cursor, OUTSIDE, 2, 5);
        assert_eq!(cursor, None);
        assert_eq!(at(&window, &inv, 0), Some(ItemStack::new(58, 1, 0)));
    }

    #[test]
    fn the_cake_recipe_leaves_empty_buckets_behind() {
        let (mut window, mut inv) = table();
        let mut cursor = Some(ItemStack::new(296, 1, 0));
        for (index, item) in [
            (1, 335),
            (2, 335),
            (3, 335),
            (4, 353),
            (5, 344),
            (6, 353),
            (7, 296),
            (8, 296),
        ] {
            put(&mut window, &mut inv, index, item, 1);
        }
        click(&mut window, &mut inv, &mut cursor, 9, 0, 0);
        assert_eq!(at(&window, &inv, 0), Some(ItemStack::new(354, 1, 0)));
        click(&mut window, &mut inv, &mut cursor, 0, 0, 0);
        assert_eq!(cursor, Some(ItemStack::new(354, 1, 0)));
        for index in 1..=3 {
            assert_eq!(at(&window, &inv, index), Some(ItemStack::new(325, 1, 0)));
        }
        for index in 4..=9 {
            assert_eq!(at(&window, &inv, index), None);
        }
        assert_eq!(at(&window, &inv, 0), None);
    }

    #[test]
    fn shift_click_crafts_until_the_grid_is_empty() {
        let (mut window, mut inv, mut cursor) = seeded_table(17, 3);
        assert_eq!(at(&window, &inv, 0), Some(ItemStack::new(5, 4, 0)));
        click(&mut window, &mut inv, &mut cursor, 0, 0, 1);
        assert_eq!(cursor, None);
        assert_eq!(at(&window, &inv, 1), None);
        assert_eq!(at(&window, &inv, 0), None);
        assert_eq!(held(&inv, 44), Some(ItemStack::new(5, 12, 0)));
    }

    #[test]
    fn shift_click_stops_when_the_inventory_is_full() {
        let (mut window, mut inv) = table();
        for slot in 9..45 {
            inv.set_slot(slot, Some(ItemStack::new(3, 64, 0)));
        }
        let mut cursor = Some(ItemStack::new(17, 3, 0));
        click(&mut window, &mut inv, &mut cursor, 1, 0, 0);
        click(&mut window, &mut inv, &mut cursor, 0, 0, 1);
        assert_eq!(at(&window, &inv, 1), Some(ItemStack::new(17, 3, 0)));
        assert_eq!(at(&window, &inv, 0), Some(ItemStack::new(5, 4, 0)));
        assert_eq!(held(&inv, 44), Some(ItemStack::new(3, 64, 0)));
    }

    #[test]
    fn shift_click_crafts_a_partial_stack_when_only_some_room_is_left() {
        let (mut window, mut inv) = table();
        for slot in 9..44 {
            inv.set_slot(slot, Some(ItemStack::new(3, 64, 0)));
        }
        inv.set_slot(44, Some(ItemStack::new(5, 62, 0)));
        let mut cursor = Some(ItemStack::new(17, 3, 0));
        click(&mut window, &mut inv, &mut cursor, 1, 0, 0);
        click(&mut window, &mut inv, &mut cursor, 0, 0, 1);
        assert_eq!(held(&inv, 44), Some(ItemStack::new(5, 64, 0)));
        assert_eq!(at(&window, &inv, 1), Some(ItemStack::new(17, 2, 0)));
        assert_eq!(at(&window, &inv, 0), Some(ItemStack::new(5, 4, 0)));
    }

    #[test]
    fn right_click_takes_the_whole_result_and_crafts_once() {
        let (mut window, mut inv, mut cursor) = seeded_table(17, 2);
        click(&mut window, &mut inv, &mut cursor, 0, 1, 0);
        assert_eq!(cursor, Some(ItemStack::new(5, 4, 0)));
        assert_eq!(at(&window, &inv, 1), Some(ItemStack::new(17, 1, 0)));
        assert_eq!(at(&window, &inv, 0), Some(ItemStack::new(5, 4, 0)));
    }

    #[test]
    fn the_drop_key_crafts_once_for_one_and_for_the_whole_result() {
        let (mut window, mut inv, mut cursor) = seeded_table(17, 2);
        click(&mut window, &mut inv, &mut cursor, 0, 0, 4);
        assert_eq!(at(&window, &inv, 1), Some(ItemStack::new(17, 1, 0)));
        assert_eq!(at(&window, &inv, 0), Some(ItemStack::new(5, 4, 0)));
        click(&mut window, &mut inv, &mut cursor, 0, 1, 4);
        assert_eq!(at(&window, &inv, 1), None);
        assert_eq!(at(&window, &inv, 0), None);
    }

    #[test]
    fn a_number_key_moves_the_result_into_the_hotbar() {
        let (mut window, mut inv, mut cursor) = seeded_table(17, 1);
        click(&mut window, &mut inv, &mut cursor, 0, 0, 2);
        assert_eq!(held(&inv, 36), Some(ItemStack::new(5, 4, 0)));
        assert_eq!(at(&window, &inv, 1), None);
        assert_eq!(at(&window, &inv, 0), None);
    }

    #[test]
    fn the_cursor_merges_with_the_result_only_when_it_fits() {
        let (mut window, mut inv) = table();
        put(&mut window, &mut inv, 1, 17, 1);
        window.predict_crafting(&mut inv);
        let mut cursor = Some(ItemStack::new(5, 60, 0));
        click(&mut window, &mut inv, &mut cursor, 0, 0, 0);
        assert_eq!(cursor, Some(ItemStack::new(5, 64, 0)));
        assert_eq!(at(&window, &inv, 1), None);
        assert_eq!(at(&window, &inv, 0), None);

        let (mut window, mut inv) = table();
        put(&mut window, &mut inv, 1, 17, 1);
        window.predict_crafting(&mut inv);
        let mut cursor = Some(ItemStack::new(5, 62, 0));
        click(&mut window, &mut inv, &mut cursor, 0, 0, 0);
        assert_eq!(cursor, Some(ItemStack::new(5, 62, 0)));
        assert_eq!(at(&window, &inv, 1), Some(ItemStack::new(17, 1, 0)));
        assert_eq!(at(&window, &inv, 0), Some(ItemStack::new(5, 4, 0)));
    }

    #[test]
    fn a_different_cursor_item_cannot_take_the_result() {
        let (mut window, mut inv, _) = seeded_table(17, 1);
        let mut cursor = Some(ItemStack::new(3, 1, 0));
        click(&mut window, &mut inv, &mut cursor, 0, 0, 0);
        assert_eq!(cursor, Some(ItemStack::new(3, 1, 0)));
        assert_eq!(at(&window, &inv, 1), Some(ItemStack::new(17, 1, 0)));
        assert_eq!(at(&window, &inv, 0), Some(ItemStack::new(5, 4, 0)));
    }

    #[test]
    fn two_damaged_pickaxes_repair_in_the_player_grid() {
        let (mut window, mut inv) = player();
        let mut cursor = None;
        inv.set_slot(36, Some(ItemStack::new(257, 1, 200)));
        inv.set_slot(37, Some(ItemStack::new(257, 1, 200)));
        for (from, to) in [(36, 1), (37, 2)] {
            click(&mut window, &mut inv, &mut cursor, from, 0, 0);
            click(&mut window, &mut inv, &mut cursor, to, 0, 0);
        }
        assert_eq!(at(&window, &inv, 0), Some(ItemStack::new(257, 1, 138)));
        click(&mut window, &mut inv, &mut cursor, 0, 0, 0);
        assert_eq!(cursor, Some(ItemStack::new(257, 1, 138)));
        assert_eq!(at(&window, &inv, 1), None);
        assert_eq!(at(&window, &inv, 2), None);
        assert_eq!(at(&window, &inv, 0), None);
    }

    #[test]
    fn a_chest_window_keeps_its_first_slot() {
        let (mut window, mut inv) = (Window::open(2, Layout::chest(3)), Inventory::default());
        put(&mut window, &mut inv, 0, 17, 1);
        let mut cursor = None;
        click(&mut window, &mut inv, &mut cursor, 1, 0, 0);
        assert_eq!(at(&window, &inv, 0), Some(ItemStack::new(17, 1, 0)));
    }
}
