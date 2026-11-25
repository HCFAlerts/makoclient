use mako_protocol::play::ClientPacket;
use mako_protocol::play::serverbound::{ClientStatus, ConfirmTransaction};
use mako_protocol::play::window::{ClickWindow, CloseWindowRequest};
use mako_world::inventory::{HOTBAR_START, PLAYER_WINDOW_SLOTS};
use mako_world::{Inventory, ItemStack};

use crate::items::max_stack;
use crate::merchant::Trade;
use crate::window::{Kind, Layout, OUTSIDE, Window};

pub const DOUBLE_CLICK_MS: u64 = 250;
const OPEN_INVENTORY_STATUS: i32 = 2;
const MAX_PROPERTIES: usize = 16;
const BUTTON_LEFT: i32 = 0;
const BUTTON_MIDDLE: i32 = 2;
const EFFECTS_LEFT: i32 = 160;
const EFFECTS_PANEL_WIDTH: i32 = 200;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    Escape,
    Inventory,
    Hotbar(u8),
    Drop,
    PickBlock,
    Other,
}

#[derive(Debug, Clone, Default)]
struct Gui {
    drag_splitting: bool,
    drag_button: i32,
    drag_limit: i32,
    drag_slots: Vec<usize>,
    ignore_release: bool,
    double_click: bool,
    last_slot: Option<usize>,
    last_time: Option<u64>,
    last_button: i32,
    shift_clicked: Option<ItemStack>,
}

#[derive(Debug, Clone)]
pub struct Session {
    player: Window,
    container: Option<Window>,
    pub cursor: Option<ItemStack>,
    open: bool,
    gui: Gui,
    creative: bool,
    screen: (i32, i32),
    effects_shown: bool,
    properties: [i16; MAX_PROPERTIES],
    local: bool,
    dropped: Vec<ItemStack>,
    returned: Vec<ItemStack>,
    closed: Option<Window>,
}

impl Default for Session {
    fn default() -> Self {
        Self::new()
    }
}

fn drag_code(stage: i32, limit: i32) -> i32 {
    (stage & 3) | ((limit & 3) << 2)
}

impl Session {
    pub fn new() -> Self {
        let mut session = Self {
            player: Window::player(),
            container: None,
            cursor: None,
            open: false,
            gui: Gui::default(),
            creative: false,
            screen: (427, 240),
            effects_shown: false,
            properties: [0; MAX_PROPERTIES],
            local: false,
            dropped: Vec::new(),
            returned: Vec::new(),
            closed: None,
        };
        session.place();
        session
    }

    pub fn set_creative(&mut self, creative: bool) {
        self.creative = creative;
    }

    pub fn set_local(&mut self, local: bool) {
        self.local = local;
        if !local {
            self.dropped.clear();
            self.returned.clear();
            self.closed = None;
        }
    }

    pub fn container_mut(&mut self) -> Option<&mut Window> {
        self.container.as_mut()
    }

    pub fn take_dropped(&mut self) -> Vec<ItemStack> {
        std::mem::take(&mut self.dropped)
    }

    pub fn take_returned(&mut self) -> Vec<ItemStack> {
        std::mem::take(&mut self.returned)
    }

    pub fn take_closed(&mut self) -> Option<Window> {
        self.closed.take()
    }

    pub fn set_screen_size(&mut self, width: i32, height: i32) {
        self.screen = (width, height);
        self.place();
    }

    pub fn set_effects_shown(&mut self, shown: bool) {
        self.effects_shown = shown;
        self.place();
    }

    fn place(&mut self) {
        let (width, height) = self.screen;
        let effects_shown = self.effects_shown;
        for window in [Some(&mut self.player), self.container.as_mut()]
            .into_iter()
            .flatten()
        {
            let window_width = i32::from(window.layout.width);
            let shifted = effects_shown && window.layout.kind == Kind::Player;
            window.origin = (
                player_left(width, window_width, shifted),
                (height - i32::from(window.layout.height)) / 2,
            );
        }
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    pub fn window(&self) -> &Window {
        self.container.as_ref().unwrap_or(&self.player)
    }

    pub fn window_id(&self) -> u8 {
        self.window().id
    }

    fn active(&mut self) -> &mut Window {
        self.container.as_mut().unwrap_or(&mut self.player)
    }

    pub fn property(&self, index: usize) -> i16 {
        self.properties.get(index).copied().unwrap_or(0)
    }

    pub fn reset(&mut self) {
        let creative = self.creative;
        let local = self.local;
        let screen = self.screen;
        *self = Self::new();
        self.creative = creative;
        self.local = local;
        self.set_screen_size(screen.0, screen.1);
    }

    pub fn open_inventory(&mut self) -> Vec<ClientPacket> {
        if self.open {
            return Vec::new();
        }
        self.show_inventory();
        vec![ClientPacket::ClientStatus(ClientStatus {
            action: OPEN_INVENTORY_STATUS,
        })]
    }

    pub fn show_inventory(&mut self) {
        self.open = true;
        self.gui = Gui::default();
    }

    pub fn close(&mut self, inv: &mut Inventory) -> Vec<ClientPacket> {
        if !self.open {
            return Vec::new();
        }
        let packet = ClientPacket::CloseWindow(CloseWindowRequest {
            window_id: self.window_id(),
        });
        self.server_close(inv);
        vec![packet]
    }

    pub fn server_close(&mut self, inv: &mut Inventory) {
        if self.local && self.open {
            self.keep_leftovers(inv);
        }
        self.cursor = None;
        if self.open && self.container.is_none() {
            self.clear_crafting(inv);
        }
        self.container = None;
        self.open = false;
        self.gui = Gui::default();
        self.player.reset_drag();
    }

    fn keep_leftovers(&mut self, inv: &Inventory) {
        self.returned.extend(self.cursor.take());
        match &self.container {
            None => {
                for slot in 1..5 {
                    self.returned.extend(inv.slot(slot).cloned());
                }
            }
            Some(window) => {
                let grid = match window.layout.kind {
                    Kind::Crafting => 1..10,
                    Kind::Anvil | Kind::Enchanting => 0..2,
                    _ => 0..0,
                };
                for slot in grid {
                    self.returned
                        .extend(window.container.get(slot).cloned().flatten());
                }
                self.closed = Some(window.clone());
            }
        }
    }

    fn clear_crafting(&mut self, inv: &mut Inventory) {
        for slot in 0..5 {
            inv.set_slot(slot, None);
        }
    }

    pub fn server_open(
        &mut self,
        inv: &mut Inventory,
        id: u8,
        window_type: &str,
        slot_count: usize,
    ) -> bool {
        let Some(layout) = Layout::for_window(window_type, slot_count) else {
            return false;
        };
        if self.open {
            self.cursor = None;
            if self.container.is_none() {
                self.clear_crafting(inv);
            }
        }
        self.cursor = None;
        self.container = Some(Window::open(id, layout));
        self.open = true;
        self.gui = Gui::default();
        self.properties = [0; MAX_PROPERTIES];
        self.place();
        true
    }

    pub fn server_set_slot(
        &mut self,
        inv: &mut Inventory,
        window_id: i8,
        slot: i16,
        item: Option<ItemStack>,
    ) {
        if window_id == -1 {
            self.cursor = item;
            return;
        }
        let Ok(slot) = usize::try_from(slot) else {
            return;
        };
        let open_id = i16::from(self.window_id());
        if window_id == 0 && (HOTBAR_START..HOTBAR_START + 9).contains(&slot) {
            let grown = item
                .as_ref()
                .is_some_and(|new| inv.slot(slot).is_none_or(|old| old.count < new.count));
            self.player.set_stack(inv, slot, item);
            if grown {
                inv.start_pop(slot);
            }
        } else if i16::from(window_id) == open_id {
            let window = self.active();
            window.set_stack(inv, slot, item);
            if window
                .crafting_columns()
                .is_some_and(|columns| (1..=columns * columns).contains(&slot))
            {
                window.predict_crafting(inv);
            }
            if slot < 2 {
                window.predict_trade(inv);
            }
        }
    }

    pub fn server_trades(&mut self, window_id: i32, trades: Vec<Trade>) {
        if let Some(window) = self.container.as_mut()
            && i32::from(window.id) == window_id
            && window.layout.kind == Kind::Merchant
        {
            window.merchant.set_trades(trades);
        }
    }

    pub fn step_trade(&mut self, inv: &mut Inventory, forward: bool) -> Option<usize> {
        let window = self.container.as_mut()?;
        if !window.merchant.step(forward) {
            return None;
        }
        window.predict_trade(inv);
        Some(window.merchant.selected())
    }

    pub fn server_window_items(
        &mut self,
        inv: &mut Inventory,
        window_id: u8,
        items: Vec<Option<ItemStack>>,
    ) {
        let target = if window_id == 0 {
            &mut self.player
        } else if self.container.as_ref().is_some_and(|w| w.id == window_id) {
            match self.container.as_mut() {
                Some(window) => window,
                None => return,
            }
        } else {
            return;
        };
        let written = items.len().min(target.len());
        for (slot, item) in items.into_iter().enumerate().take(target.len()) {
            target.set_stack(inv, slot, item);
        }
        if written > 1 {
            target.predict_crafting(inv);
        }
    }

    pub fn server_property(&mut self, window_id: u8, property: i16, value: i16) {
        if self.container.as_ref().is_some_and(|w| w.id == window_id)
            && let Ok(index) = usize::try_from(property)
            && let Some(slot) = self.properties.get_mut(index)
        {
            *slot = value;
        }
    }

    pub fn server_confirm(
        &mut self,
        window_id: i8,
        action: i16,
        accepted: bool,
    ) -> Option<ClientPacket> {
        let known = window_id == 0
            || self
                .container
                .as_ref()
                .is_some_and(|w| i16::from(w.id) == i16::from(window_id));
        (known && !accepted).then_some(ClientPacket::ConfirmTransaction(ConfirmTransaction {
            window_id,
            action,
            accepted: true,
        }))
    }

    fn click(
        &mut self,
        inv: &mut Inventory,
        slot: i32,
        button: i32,
        mode: i32,
        out: &mut Vec<ClientPacket>,
    ) {
        let creative = self.creative;
        let mut cursor = self.cursor.take();
        let window = self.container.as_mut().unwrap_or(&mut self.player);
        let action = window.next_action();
        let clicked = window.slot_click(inv, &mut cursor, slot, button, mode, creative);
        let dropped = std::mem::take(&mut window.dropped);
        let id = window.id;
        self.cursor = cursor;
        if self.local {
            self.dropped.extend(dropped);
        }
        out.push(ClientPacket::ClickWindow(ClickWindow {
            window_id: id,
            slot: slot as i16,
            button: button as i8,
            action,
            mode: mode as i8,
            clicked,
        }));
    }

    fn slot_number(&self, slot: Option<usize>, outside: bool) -> Option<i32> {
        if outside {
            Some(OUTSIDE)
        } else {
            slot.map(|s| s as i32)
        }
    }

    pub fn mouse_press(
        &mut self,
        inv: &mut Inventory,
        x: i32,
        y: i32,
        button: i32,
        shift: bool,
        now_ms: u64,
    ) -> Vec<ClientPacket> {
        let mut out = Vec::new();
        if !self.open {
            return out;
        }
        let window = self.window();
        let slot = window.slot_at(x, y);
        let outside = window.outside(x, y);
        let middle = button == BUTTON_MIDDLE;
        self.gui.double_click = self.gui.last_slot == slot
            && self
                .gui
                .last_time
                .is_some_and(|t| now_ms.wrapping_sub(t) < DOUBLE_CLICK_MS)
            && self.gui.last_button == button;
        self.gui.ignore_release = false;
        if button == 0 || button == 1 || middle {
            let id = self.slot_number(slot, outside);
            if let Some(id) = id
                && !self.gui.drag_splitting
            {
                if self.cursor.is_none() {
                    if middle {
                        self.click(inv, id, button, 3, &mut out);
                    } else {
                        let shifting = id != OUTSIDE && shift;
                        let mut mode = 0;
                        if shifting {
                            self.gui.shift_clicked =
                                slot.and_then(|s| self.window().stack(inv, s).cloned());
                            mode = 1;
                        } else if id == OUTSIDE {
                            mode = 4;
                        }
                        self.click(inv, id, button, mode, &mut out);
                    }
                    self.gui.ignore_release = true;
                } else {
                    self.gui.drag_splitting = true;
                    self.gui.drag_button = button;
                    self.gui.drag_slots.clear();
                    self.gui.drag_limit = match button {
                        BUTTON_LEFT => 0,
                        1 => 1,
                        _ => 2,
                    };
                }
            }
        }
        self.gui.last_slot = slot;
        self.gui.last_time = Some(now_ms);
        self.gui.last_button = button;
        out
    }

    pub fn mouse_drag(&mut self, inv: &Inventory, x: i32, y: i32) {
        if !self.open || !self.gui.drag_splitting {
            return;
        }
        let window = self.window();
        let Some(slot) = window.slot_at(x, y) else {
            return;
        };
        let Some(held) = self.cursor.as_ref() else {
            return;
        };
        let count = usize::from(held.count);
        let eligible = count > self.gui.drag_slots.len()
            && !self.gui.drag_slots.contains(&slot)
            && window.can_drag_into(inv, slot, held);
        if eligible {
            self.gui.drag_slots.push(slot);
        }
    }

    pub fn mouse_release(
        &mut self,
        inv: &mut Inventory,
        x: i32,
        y: i32,
        button: i32,
        shift: bool,
    ) -> Vec<ClientPacket> {
        let mut out = Vec::new();
        if !self.open {
            return out;
        }
        let window = self.window();
        let slot = window.slot_at(x, y);
        let outside = window.outside(x, y);
        let id = self.slot_number(slot, outside);
        let can_merge = slot.is_some_and(|s| {
            !(window.layout.slots[s].rule == crate::window::Rule::Output
                && matches!(
                    window.layout.kind,
                    crate::window::Kind::Player | crate::window::Kind::Crafting
                ))
        });
        if self.gui.double_click && slot.is_some() && button == 0 && can_merge {
            if shift {
                if let (Some(slot), Some(shifted)) = (slot, self.gui.shift_clicked.clone()) {
                    self.shift_similar(inv, slot, &shifted, button, &mut out);
                }
            } else if let Some(id) = id {
                self.click(inv, id, button, 6, &mut out);
            }
            self.gui.double_click = false;
            self.gui.last_time = None;
        } else if self.gui.drag_splitting && self.gui.drag_button != button {
            self.gui.drag_splitting = false;
            self.gui.drag_slots.clear();
            self.gui.ignore_release = true;
            return out;
        } else if self.gui.ignore_release {
            self.gui.ignore_release = false;
            return out;
        } else if self.gui.drag_splitting && !self.gui.drag_slots.is_empty() {
            let limit = self.gui.drag_limit;
            let slots = std::mem::take(&mut self.gui.drag_slots);
            self.click(inv, OUTSIDE, drag_code(0, limit), 5, &mut out);
            for slot in slots {
                self.click(inv, slot as i32, drag_code(1, limit), 5, &mut out);
            }
            self.click(inv, OUTSIDE, drag_code(2, limit), 5, &mut out);
        } else if self.cursor.is_some()
            && let Some(id) = id
        {
            if button == BUTTON_MIDDLE {
                self.click(inv, id, button, 3, &mut out);
            } else {
                let shifting = id != OUTSIDE && shift;
                if shifting {
                    self.gui.shift_clicked =
                        slot.and_then(|s| self.window().stack(inv, s).cloned());
                }
                self.click(inv, id, button, i32::from(shifting), &mut out);
            }
        }
        if self.cursor.is_none() {
            self.gui.last_time = None;
        }
        self.gui.drag_splitting = false;
        out
    }

    fn shift_similar(
        &mut self,
        inv: &mut Inventory,
        slot: usize,
        shifted: &ItemStack,
        button: i32,
        out: &mut Vec<ClientPacket>,
    ) {
        let window = self.window();
        let Some(store) = window.layout.slots.get(slot).map(|s| s.store) else {
            return;
        };
        let same_store = |other: crate::window::Store| {
            std::mem::discriminant(&other) == std::mem::discriminant(&store)
        };
        let targets: Vec<usize> = (0..window.len())
            .filter(|&i| {
                same_store(window.layout.slots[i].store)
                    && window.stack(inv, i).is_some()
                    && window.stack(inv, i).is_some_and(|there| {
                        there.item == shifted.item
                            && there.damage == shifted.damage
                            && there.tag_hash == shifted.tag_hash
                            && u32::from(there.count) <= u32::from(max_stack(shifted.item))
                    })
            })
            .collect();
        for i in targets {
            self.click(inv, i as i32, button, 1, out);
        }
    }

    pub fn key_pressed(
        &mut self,
        inv: &mut Inventory,
        key: Key,
        ctrl: bool,
        focus: Option<usize>,
    ) -> Vec<ClientPacket> {
        let mut out = Vec::new();
        if !self.open {
            return out;
        }
        if matches!(key, Key::Escape | Key::Inventory) {
            out.extend(self.close(inv));
        }
        if let (Key::Hotbar(index), Some(slot), true) = (key, focus, self.cursor.is_none()) {
            self.click(inv, slot as i32, i32::from(index), 2, &mut out);
            return out;
        }
        if let Some(slot) = focus
            && self.window().stack(inv, slot).is_some()
        {
            match key {
                Key::PickBlock => self.click(inv, slot as i32, 0, 3, &mut out),
                Key::Drop => self.click(inv, slot as i32, i32::from(ctrl), 4, &mut out),
                _ => {}
            }
        }
        out
    }

    pub fn slot_count(&self) -> usize {
        self.window().len()
    }

    pub fn player_slots(&self) -> usize {
        PLAYER_WINDOW_SLOTS
    }
}

pub fn player_left(screen_width: i32, window_width: i32, effects_shown: bool) -> i32 {
    if effects_shown {
        EFFECTS_LEFT + (screen_width - window_width - EFFECTS_PANEL_WIDTH) / 2
    } else {
        (screen_width - window_width) / 2
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn centred_without_effects() {
        assert_eq!(player_left(427, 176, false), 125);
        assert_eq!(player_left(854, 176, false), 339);
    }

    #[test]
    fn moved_right_with_effects() {
        assert_eq!(player_left(854, 176, true), 160 + (854 - 176 - 200) / 2);
        assert_eq!(player_left(427, 176, true), 185);
    }

    fn open_player() -> (Session, Inventory) {
        let mut session = Session::new();
        let inv = Inventory::default();
        session.open_inventory();
        (session, inv)
    }

    fn result(session: &Session, inv: &Inventory) -> Option<ItemStack> {
        session.window().stack(inv, 0).cloned()
    }

    #[test]
    fn a_server_set_slot_on_the_grid_predicts_the_result() {
        let (mut session, mut inv) = open_player();
        session.server_set_slot(&mut inv, 0, 1, Some(ItemStack::new(17, 1, 0)));
        assert_eq!(result(&session, &inv), Some(ItemStack::new(5, 4, 0)));
        session.server_set_slot(&mut inv, 0, 1, None);
        assert_eq!(result(&session, &inv), None);
    }

    #[test]
    fn a_bigger_hotbar_stack_from_the_server_starts_the_pop() {
        let (mut session, mut inv) = open_player();
        session.server_set_slot(&mut inv, 0, 36, Some(ItemStack::new(3, 2, 0)));
        assert_eq!(inv.pop(0), 5);
        inv.tick_pop();
        session.server_set_slot(&mut inv, 0, 36, Some(ItemStack::new(3, 2, 0)));
        assert_eq!(inv.pop(0), 4);
        session.server_set_slot(&mut inv, 0, 36, Some(ItemStack::new(3, 1, 0)));
        assert_eq!(inv.pop(0), 4);
        session.server_set_slot(&mut inv, 0, 20, Some(ItemStack::new(3, 9, 0)));
        assert_eq!(inv.pop(0), 4);
    }

    #[test]
    fn a_server_set_slot_on_the_result_is_kept() {
        let (mut session, mut inv) = open_player();
        session.server_set_slot(&mut inv, 0, 0, Some(ItemStack::new(58, 1, 0)));
        assert_eq!(result(&session, &inv), Some(ItemStack::new(58, 1, 0)));
    }

    #[test]
    fn window_items_predict_the_player_result() {
        let (mut session, mut inv) = open_player();
        let mut items = vec![None; PLAYER_WINDOW_SLOTS];
        items[1] = Some(ItemStack::new(17, 2, 0));
        session.server_window_items(&mut inv, 0, items);
        assert_eq!(result(&session, &inv), Some(ItemStack::new(5, 4, 0)));
    }

    #[test]
    fn window_items_with_only_the_result_keep_it() {
        let (mut session, mut inv) = open_player();
        session.server_window_items(&mut inv, 0, vec![Some(ItemStack::new(58, 1, 0))]);
        assert_eq!(result(&session, &inv), Some(ItemStack::new(58, 1, 0)));
    }

    #[test]
    fn a_crafting_table_predicts_from_server_packets() {
        let (mut session, mut inv) = open_player();
        assert!(session.server_open(&mut inv, 9, "minecraft:crafting_table", 10));
        let mut items = vec![None; 46];
        for slot in [1, 2, 3] {
            items[slot] = Some(ItemStack::new(4, 1, 0));
        }
        items[5] = Some(ItemStack::new(280, 1, 0));
        items[8] = Some(ItemStack::new(280, 1, 0));
        session.server_window_items(&mut inv, 9, items);
        assert_eq!(result(&session, &inv), Some(ItemStack::new(274, 1, 0)));
        session.server_set_slot(&mut inv, 9, 2, None);
        assert_eq!(result(&session, &inv), None);
    }

    #[test]
    fn a_hotbar_set_slot_leaves_the_open_table_result_alone() {
        let (mut session, mut inv) = open_player();
        assert!(session.server_open(&mut inv, 9, "minecraft:crafting_table", 10));
        session.server_set_slot(&mut inv, 9, 1, Some(ItemStack::new(17, 1, 0)));
        session.server_set_slot(&mut inv, 0, 36, Some(ItemStack::new(3, 1, 0)));
        assert_eq!(result(&session, &inv), Some(ItemStack::new(5, 4, 0)));
    }

    #[test]
    fn a_local_session_keeps_what_the_server_would_have_dropped() {
        let (mut session, mut inv) = open_player();
        session.set_local(true);
        session.cursor = Some(ItemStack::new(4, 5, 0));
        let mut out = Vec::new();
        session.click(&mut inv, OUTSIDE, 0, 0, &mut out);
        assert_eq!(session.cursor, None);
        assert_eq!(session.take_dropped(), vec![ItemStack::new(4, 5, 0)]);
        session.cursor = Some(ItemStack::new(4, 5, 0));
        session.click(&mut inv, OUTSIDE, 1, 0, &mut out);
        assert_eq!(session.take_dropped(), vec![ItemStack::new(4, 1, 0)]);
        assert_eq!(session.cursor, Some(ItemStack::new(4, 4, 0)));
        session.cursor = None;
        inv.set_slot(36, Some(ItemStack::new(3, 8, 0)));
        let slot = session
            .window()
            .layout
            .slots
            .iter()
            .position(|s| matches!(s.store, crate::window::Store::Player(36)))
            .expect("hotbar slot");
        session.click(&mut inv, slot as i32, 0, 4, &mut out);
        assert_eq!(session.take_dropped(), vec![ItemStack::new(3, 1, 0)]);
        session.click(&mut inv, slot as i32, 1, 4, &mut out);
        assert_eq!(session.take_dropped(), vec![ItemStack::new(3, 7, 0)]);
    }

    #[test]
    fn a_networked_session_records_no_drops() {
        let (mut session, mut inv) = open_player();
        session.cursor = Some(ItemStack::new(4, 5, 0));
        let mut out = Vec::new();
        session.click(&mut inv, OUTSIDE, 0, 0, &mut out);
        assert!(session.take_dropped().is_empty());
    }

    #[test]
    fn closing_a_local_window_returns_the_grid_and_the_cursor() {
        let (mut session, mut inv) = open_player();
        session.set_local(true);
        session.server_set_slot(&mut inv, 0, 1, Some(ItemStack::new(17, 1, 0)));
        session.cursor = Some(ItemStack::new(3, 2, 0));
        session.close(&mut inv);
        assert_eq!(
            session.take_returned(),
            vec![ItemStack::new(3, 2, 0), ItemStack::new(17, 1, 0)]
        );
        assert_eq!(inv.slot(1), None);
        assert!(session.take_closed().is_none());
    }

    #[test]
    fn closing_a_local_table_returns_the_grid_and_keeps_the_window() {
        let (mut session, mut inv) = open_player();
        session.set_local(true);
        session.close(&mut inv);
        assert!(session.server_open(&mut inv, 2, "minecraft:crafting_table", 10));
        let window = session.container_mut().expect("table");
        window.container[0] = Some(ItemStack::new(5, 4, 0));
        window.container[3] = Some(ItemStack::new(17, 1, 0));
        session.close(&mut inv);
        assert_eq!(session.take_returned(), vec![ItemStack::new(17, 1, 0)]);
        let closed = session.take_closed().expect("window");
        assert_eq!(closed.id, 2);
    }

    #[test]
    fn closing_a_local_chest_returns_only_the_cursor() {
        let (mut session, mut inv) = open_player();
        session.set_local(true);
        assert!(session.server_open(&mut inv, 2, "minecraft:chest", 27));
        session.container_mut().expect("chest").container[0] = Some(ItemStack::new(1, 1, 0));
        session.close(&mut inv);
        assert!(session.take_returned().is_empty());
        let closed = session.take_closed().expect("window");
        assert_eq!(closed.container[0], Some(ItemStack::new(1, 1, 0)));
    }
}
