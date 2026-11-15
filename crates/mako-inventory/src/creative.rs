#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Entry {
    pub item: u16,
    pub damage: i16,
    pub tag: &'static [u8],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tab {
    pub id: &'static str,
    pub key: &'static str,
    pub icon: (u16, i16),
    pub column: u8,
    pub top: bool,
    pub scrollbar: bool,
    pub tooltip: bool,
    pub texture: &'static str,
    pub items: &'static [Entry],
    pub slots: &'static [(i16, i16)],
}

use mako_protocol::play::ClientPacket;
use mako_protocol::play::serverbound::ClientStatus;
use mako_protocol::play::window::{CloseWindowRequest, CreativeInventoryAction};
use mako_protocol::slot::read_slot;
use mako_world::inventory::{HOTBAR_SIZE, HOTBAR_START, PLAYER_WINDOW_SLOTS};
use mako_world::{Inventory, ItemStack};

use crate::creative_table::TABS;
use crate::items::{has_subtypes, max_stack, tags_equal};
use crate::session::Key;
use crate::text_edit::{Clipboard, EditKey, TextEdit, allowed_char};
use crate::window::Window;

pub const WIDTH: i32 = 195;
pub const HEIGHT: i32 = 136;
pub const TAB_WIDTH: i32 = 28;
pub const TAB_HEIGHT: i32 = 32;
pub const SEARCH_TAB: usize = 5;
pub const INVENTORY_TAB: usize = 11;
pub const GRID_COLUMNS: usize = 9;
pub const GRID_ROWS: usize = 5;
const PLAYER_CRAFT_SLOTS: usize = 5;
pub const GRID_SLOTS: usize = GRID_COLUMNS * GRID_ROWS;
pub const DESTROY_SLOT: usize = PLAYER_WINDOW_SLOTS;
pub const SEARCH_FIELD: (i32, i32, i32) = (82, 6, 89);
pub const SCROLLBAR: (i32, i32, i32, i32, i32) = (175, 18, 12, 112, 15);
const SCROLLBAR_HIT_WIDTH: i32 = 14;
const KNOB_TRAVEL: f32 = 95.0;
pub const MAX_SEARCH_CHARS: usize = 15;
const OPEN_INVENTORY_STATUS: i32 = 2;
const OUTSIDE: i16 = -1;
const MODE_PICKUP: i32 = 0;
const MODE_SHIFT: i32 = 1;
const MODE_SWAP: i32 = 2;
const MODE_CLONE: i32 = 3;
const MODE_THROW: i32 = 4;
const MIDDLE: i32 = 2;
const MODE_DRAG: i32 = 5;
const MODE_PICKUP_ALL: i32 = 6;
const OUTSIDE_WINDOW: i32 = -999;
const DOUBLE_CLICK_MS: u64 = 250;

pub trait Tooltips {
    fn lines(&self, stack: &ItemStack) -> Vec<String>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeyPress {
    pub key: Key,
    pub text: Option<char>,
    pub backspace: bool,
    pub chat: bool,
    pub ctrl: bool,
}

impl KeyPress {
    pub fn key(key: Key) -> Self {
        Self {
            key,
            text: None,
            backspace: false,
            chat: false,
            ctrl: false,
        }
    }
}

pub fn entry_stack(entry: &Entry) -> ItemStack {
    let mut wire = Vec::with_capacity(6 + entry.tag.len());
    wire.extend_from_slice(&(entry.item as i16).to_be_bytes());
    wire.push(1);
    wire.extend_from_slice(&entry.damage.to_be_bytes());
    if entry.tag.is_empty() {
        wire.push(0);
    } else {
        wire.extend_from_slice(entry.tag);
    }
    read_slot(&mut wire.as_slice())
        .ok()
        .flatten()
        .unwrap_or_else(|| ItemStack::new(entry.item, 1, entry.damage))
}

fn drag_code(stage: i32, limit: i32) -> i32 {
    (stage & 3) | ((limit & 3) << 2)
}

pub fn tab_rect(index: usize) -> (i32, i32, i32, i32) {
    let tab = &TABS[index];
    let x = if tab.column == 5 {
        WIDTH - TAB_WIDTH
    } else {
        i32::from(tab.column) * TAB_WIDTH
    };
    let y = if tab.top { -TAB_HEIGHT } else { HEIGHT };
    (x, y, TAB_WIDTH, TAB_HEIGHT)
}

fn strip_codes(text: &str) -> String {
    let mut out = String::new();
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        if c == '\u{a7}' {
            chars.next();
        } else {
            out.extend(c.to_lowercase());
        }
    }
    out
}

fn same_item(a: &ItemStack, b: &ItemStack) -> bool {
    a.item == b.item && a.damage == b.damage && tags_equal(a, b)
}

pub fn search_results(query: &str, tooltips: &dyn Tooltips) -> Vec<usize> {
    let items = TABS[SEARCH_TAB].items;
    if query.is_empty() {
        return (0..items.len()).collect();
    }
    let needle = strip_codes(query);
    items
        .iter()
        .enumerate()
        .filter(|(_, entry)| {
            let stack = entry_stack(entry);
            tooltips
                .lines(&stack)
                .iter()
                .any(|line| strip_codes(line).contains(&needle))
        })
        .map(|(i, _)| i)
        .collect()
}

#[derive(Debug, Clone)]
pub struct Creative {
    tab: usize,
    scroll: f32,
    search: TextEdit,
    results: Vec<usize>,
    clear_search: bool,
    cursor: Option<ItemStack>,
    open: bool,
    ignore_release: bool,
    scrolling: bool,
    pointer_down: bool,
    tracked: Vec<Option<ItemStack>>,
    player: Window,
    gui: Gui,
}

#[derive(Debug, Clone, Default)]
struct Gui {
    drag_splitting: bool,
    drag_button: i32,
    drag_limit: i32,
    drag_slots: Vec<usize>,
    double_click: bool,
    last_slot: Option<usize>,
    last_time: Option<u64>,
    last_button: i32,
    shift_clicked: Option<ItemStack>,
}

impl Default for Creative {
    fn default() -> Self {
        Self::new()
    }
}

impl Creative {
    pub fn new() -> Self {
        let mut player = Window::player();
        player.restrict_merge(HOTBAR_START..HOTBAR_START + usize::from(HOTBAR_SIZE));
        Self {
            tab: 0,
            scroll: 0.0,
            search: TextEdit::new(MAX_SEARCH_CHARS),
            results: (0..TABS[SEARCH_TAB].items.len()).collect(),
            clear_search: false,
            cursor: None,
            open: false,
            ignore_release: false,
            scrolling: false,
            pointer_down: false,
            tracked: vec![None; PLAYER_WINDOW_SLOTS],
            player,
            gui: Gui::default(),
        }
    }

    pub fn reset(&mut self) {
        let tab = self.tab;
        *self = Self::new();
        self.tab = tab;
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    pub fn tab(&self) -> usize {
        self.tab
    }

    pub fn scroll(&self) -> f32 {
        self.scroll
    }

    pub fn knob_offset(&self) -> i32 {
        (KNOB_TRAVEL * self.scroll) as i32
    }

    pub fn search(&self) -> String {
        self.search.text()
    }

    pub fn search_edit(&self) -> &TextEdit {
        &self.search
    }

    pub fn cursor(&self) -> Option<&ItemStack> {
        self.cursor.as_ref()
    }

    pub fn set_cursor(&mut self, stack: Option<ItemStack>) {
        self.cursor = stack;
    }

    pub fn set_tracked(&mut self, stacks: Vec<Option<ItemStack>>) {
        self.tracked = stacks;
        self.tracked.resize(PLAYER_WINDOW_SLOTS, None);
    }

    pub fn open(&mut self, inv: &Inventory) -> Vec<ClientPacket> {
        if self.open {
            return Vec::new();
        }
        let mut out = vec![ClientPacket::ClientStatus(ClientStatus {
            action: OPEN_INVENTORY_STATUS,
        })];
        out.extend(self.show(inv));
        out
    }

    pub fn show(&mut self, inv: &Inventory) -> Vec<ClientPacket> {
        let mut out = Vec::new();
        if self.open {
            return out;
        }
        self.open = true;
        self.ignore_release = false;
        self.scrolling = false;
        self.pointer_down = false;
        self.clear_search = false;
        self.search.clear();
        self.switch_tab(self.tab);
        self.detect(inv, &mut out);
        out
    }

    pub fn close(&mut self) -> Vec<ClientPacket> {
        if !self.open {
            return Vec::new();
        }
        self.server_close();
        vec![ClientPacket::CloseWindow(CloseWindowRequest {
            window_id: 0,
        })]
    }

    pub fn server_close(&mut self) {
        self.open = false;
        self.cursor = None;
        self.scrolling = false;
        self.gui = Gui::default();
        self.player.reset_drag();
    }

    pub fn slot_count(&self) -> usize {
        TABS[self.tab].slots.len()
    }

    fn item_count(&self) -> usize {
        match self.tab {
            SEARCH_TAB => self.results.len(),
            INVENTORY_TAB => 0,
            tab => TABS[tab].items.len(),
        }
    }

    fn entry_at(&self, index: usize) -> Option<&Entry> {
        if self.tab == SEARCH_TAB {
            let i = *self.results.get(index)?;
            TABS[SEARCH_TAB].items.get(i)
        } else {
            TABS[self.tab].items.get(index)
        }
    }

    pub fn rows(&self) -> usize {
        self.item_count().div_ceil(GRID_COLUMNS)
    }

    pub fn needs_scrollbar(&self) -> bool {
        self.tab != INVENTORY_TAB && TABS[self.tab].scrollbar && self.item_count() > GRID_SLOTS
    }

    fn row_offset(&self) -> usize {
        let extra = self.rows() as i32 - GRID_ROWS as i32;
        let offset = (f64::from(self.scroll * extra as f32) + 0.5) as i32;
        usize::try_from(offset).unwrap_or(0)
    }

    fn grid_entry(&self, slot: usize) -> Option<&Entry> {
        if self.tab == INVENTORY_TAB || slot >= GRID_SLOTS {
            return None;
        }
        let index = (self.row_offset() + slot / GRID_COLUMNS) * GRID_COLUMNS + slot % GRID_COLUMNS;
        self.entry_at(index)
    }

    pub fn slots(&self, inv: &Inventory) -> Vec<Option<ItemStack>> {
        let tab = &TABS[self.tab];
        let mut out = Vec::with_capacity(tab.slots.len());
        if self.tab == INVENTORY_TAB {
            for i in 0..PLAYER_WINDOW_SLOTS {
                out.push(inv.slot(i).cloned());
            }
            out.push(None);
        } else {
            for slot in 0..GRID_SLOTS {
                out.push(self.grid_entry(slot).map(entry_stack));
            }
            for i in 0..usize::from(HOTBAR_SIZE) {
                out.push(inv.slot(HOTBAR_START + i).cloned());
            }
        }
        out
    }

    pub fn slot_at(&self, x: i32, y: i32) -> Option<usize> {
        TABS[self.tab].slots.iter().position(|&(sx, sy)| {
            sx != -2000
                && x >= i32::from(sx) - 1
                && x < i32::from(sx) + 17
                && y >= i32::from(sy) - 1
                && y < i32::from(sy) + 17
        })
    }

    pub fn tab_at(&self, x: i32, y: i32) -> Option<usize> {
        (0..TABS.len()).find(|&i| {
            let (tx, ty, tw, th) = tab_rect(i);
            x >= tx && x < tx + tw && y >= ty && y < ty + th
        })
    }

    fn outside(&self, x: i32, y: i32) -> bool {
        x < 0 || y < 0 || x >= WIDTH || y >= HEIGHT
    }

    pub fn set_scroll(&mut self, scroll: f32) {
        self.scroll = scroll.clamp(0.0, 1.0);
    }

    pub fn wheel(&mut self, notches: i32) {
        if notches == 0 || !self.open || !self.needs_scrollbar() {
            return;
        }
        let rows = (self.item_count() / GRID_COLUMNS) as i32 - GRID_ROWS as i32 + 1;
        let step = notches.signum();
        let scroll = (f64::from(self.scroll) - f64::from(step) / f64::from(rows)) as f32;
        self.scroll = scroll.clamp(0.0, 1.0);
    }

    pub fn pointer(&mut self, x: i32, y: i32, down: bool) {
        let (bx, by, _, bh, knob) = SCROLLBAR;
        let on_bar = x >= bx && y >= by && x < bx + SCROLLBAR_HIT_WIDTH && y < by + bh;
        if !self.pointer_down && down && on_bar {
            self.scrolling = self.needs_scrollbar();
        }
        if !down {
            self.scrolling = false;
        }
        self.pointer_down = down;
        if self.scrolling {
            let value = ((y - by) as f32 - 7.5) / ((bh as f32) - knob as f32);
            self.scroll = value.clamp(0.0, 1.0);
        }
    }

    pub fn switch_tab(&mut self, tab: usize) {
        if tab >= TABS.len() {
            return;
        }
        self.tab = tab;
        if tab == SEARCH_TAB {
            self.search.clear();
            self.results = (0..TABS[SEARCH_TAB].items.len()).collect();
        }
        self.scroll = 0.0;
    }

    pub fn set_search(&mut self, text: String, tooltips: &dyn Tooltips) {
        self.search.set(&text);
        self.refresh_search(tooltips);
    }

    fn refresh_search(&mut self, tooltips: &dyn Tooltips) {
        self.results = search_results(&self.search.text().to_lowercase(), tooltips);
        self.scroll = 0.0;
    }

    pub fn edit_key(
        &mut self,
        key: EditKey,
        word: bool,
        select: bool,
        clipboard: &mut dyn Clipboard,
        tooltips: &dyn Tooltips,
    ) {
        if !self.open || self.tab != SEARCH_TAB {
            return;
        }
        if self.clear_search {
            self.clear_search = false;
            self.search.clear();
        }
        if self.search.apply(key, word, select, clipboard) {
            self.refresh_search(tooltips);
        }
    }

    fn action(slot: i16, item: Option<ItemStack>) -> ClientPacket {
        ClientPacket::CreativeInventoryAction(CreativeInventoryAction { slot, item })
    }

    fn detect(&mut self, inv: &Inventory, out: &mut Vec<ClientPacket>) {
        for (i, tracked) in self
            .tracked
            .iter_mut()
            .enumerate()
            .take(PLAYER_WINDOW_SLOTS)
        {
            let now = inv.slot(i);
            if tracked.as_ref() != now {
                *tracked = now.cloned();
                out.push(Self::action(i as i16, now.cloned()));
            }
        }
    }

    fn send_hotbar(inv: &Inventory, index: usize, button: i32, out: &mut Vec<ClientPacket>) {
        if button & 3 == 2 {
            for i in 0..usize::from(HOTBAR_SIZE) {
                out.push(Self::action(
                    (HOTBAR_START + i) as i16,
                    inv.slot(HOTBAR_START + i).cloned(),
                ));
            }
        } else {
            let slot = HOTBAR_START + index;
            out.push(Self::action(slot as i16, inv.slot(slot).cloned()));
        }
    }

    fn drop_outside(&mut self, button: i32, out: &mut Vec<ClientPacket>) {
        let Some(held) = self.cursor.as_mut() else {
            return;
        };
        match button {
            0 => out.push(Self::action(OUTSIDE, self.cursor.take())),
            1 => {
                let mut one = held.clone();
                one.count = 1;
                held.count -= 1;
                if held.count == 0 {
                    self.cursor = None;
                }
                out.push(Self::action(OUTSIDE, Some(one)));
            }
            _ => {}
        }
    }

    fn grid_click(
        &mut self,
        inv: &mut Inventory,
        slot: usize,
        button: i32,
        mode: i32,
        out: &mut Vec<ClientPacket>,
    ) {
        let there = self.grid_entry(slot).map(entry_stack);
        match mode {
            MODE_SWAP => {
                if let Some(mut copy) = there
                    && (0..i32::from(HOTBAR_SIZE)).contains(&button)
                {
                    copy.count = max_stack(copy.item);
                    inv.set_slot(HOTBAR_START + button as usize, Some(copy));
                    self.detect(inv, out);
                }
            }
            MODE_CLONE => {
                if self.cursor.is_none()
                    && let Some(mut copy) = there
                {
                    copy.count = max_stack(copy.item);
                    self.cursor = Some(copy);
                }
            }
            MODE_THROW => {
                if let Some(mut copy) = there {
                    copy.count = if button == 0 { 1 } else { max_stack(copy.item) };
                    out.push(Self::action(OUTSIDE, Some(copy)));
                }
            }
            _ => match (self.cursor.as_mut(), there) {
                (Some(held), Some(stack)) if same_item(held, &stack) => {
                    let max = max_stack(held.item);
                    if button == 0 {
                        if mode == MODE_SHIFT {
                            held.count = max;
                        } else if held.count < max {
                            held.count += 1;
                        }
                    } else if held.count <= 1 {
                        self.cursor = None;
                    } else {
                        held.count -= 1;
                    }
                }
                (None, Some(mut stack)) => {
                    if mode == MODE_SHIFT {
                        stack.count = max_stack(stack.item);
                    }
                    self.cursor = Some(stack);
                }
                _ => self.cursor = None,
            },
        }
    }

    fn hotbar_click(
        &mut self,
        inv: &mut Inventory,
        index: usize,
        button: i32,
        mode: i32,
        out: &mut Vec<ClientPacket>,
    ) {
        let slot = HOTBAR_START + index;
        if mode == MODE_SHIFT {
            inv.set_slot(slot, None);
        } else {
            self.player
                .slot_click(inv, &mut self.cursor, slot as i32, button, mode, true);
        }
        Self::send_hotbar(inv, index, button, out);
    }

    fn inventory_click(
        &mut self,
        inv: &mut Inventory,
        slot: Option<usize>,
        button: i32,
        mode: i32,
        out: &mut Vec<ClientPacket>,
    ) {
        if slot == Some(DESTROY_SLOT) {
            self.cursor = None;
            return;
        }
        if mode == MODE_THROW {
            if let Some(index) = slot
                && let Some(stack) = inv.slot(index).cloned()
            {
                let wanted = if button == 0 {
                    1
                } else {
                    max_stack(stack.item)
                };
                let mut part = stack.clone();
                part.count = wanted.min(stack.count);
                let mut rest = stack;
                rest.count -= part.count;
                inv.set_slot(index, (rest.count > 0).then_some(rest));
                out.push(Self::action(OUTSIDE, Some(part)));
                return;
            }
            if slot.is_none()
                && let Some(held) = self.cursor.take()
            {
                out.push(Self::action(OUTSIDE, Some(held)));
                return;
            }
        }
        let id = slot.map_or(-999, |s| s as i32);
        self.player
            .slot_click(inv, &mut self.cursor, id, button, mode, true);
        self.detect(inv, out);
    }

    fn handle_click(
        &mut self,
        inv: &mut Inventory,
        slot: Option<usize>,
        button: i32,
        mode: i32,
        out: &mut Vec<ClientPacket>,
    ) {
        self.clear_search = true;
        let shift = mode == MODE_SHIFT;
        let mode = if slot.is_none() && mode == MODE_PICKUP {
            MODE_THROW
        } else {
            mode
        };
        if slot.is_none() && self.tab != INVENTORY_TAB {
            self.drop_outside(button, out);
        } else if self.tab == INVENTORY_TAB && slot == Some(DESTROY_SLOT) && shift {
            for i in 0..PLAYER_WINDOW_SLOTS {
                out.push(Self::action(i as i16, None));
            }
        } else if self.tab == INVENTORY_TAB {
            self.inventory_click(inv, slot, button, mode, out);
        } else if let Some(slot) = slot {
            if slot < GRID_SLOTS {
                self.grid_click(inv, slot, button, mode, out);
            } else {
                self.hotbar_click(inv, slot - GRID_SLOTS, button, mode, out);
            }
        }
    }

    fn mouse_click(
        &mut self,
        inv: &mut Inventory,
        x: i32,
        y: i32,
        button: i32,
        shift: bool,
        out: &mut Vec<ClientPacket>,
    ) {
        let outside = self.outside(x, y);
        let slot = if outside { None } else { self.slot_at(x, y) };
        if !outside && slot.is_none() {
            return;
        }
        let mode = if button == MIDDLE {
            MODE_CLONE
        } else if shift && !outside {
            MODE_SHIFT
        } else {
            MODE_PICKUP
        };
        self.handle_click(inv, slot, button, mode, out);
    }

    fn window_slot(&self, slot: usize) -> Option<usize> {
        if self.tab == INVENTORY_TAB {
            (slot < PLAYER_WINDOW_SLOTS).then_some(slot)
        } else {
            slot.checked_sub(GRID_SLOTS)
                .filter(|&i| i < usize::from(HOTBAR_SIZE))
                .map(|i| HOTBAR_START + i)
        }
    }

    fn window_click(
        &mut self,
        inv: &mut Inventory,
        slot: i32,
        button: i32,
        mode: i32,
        out: &mut Vec<ClientPacket>,
    ) {
        self.player
            .slot_click(inv, &mut self.cursor, slot, button, mode, true);
        self.detect(inv, out);
    }

    fn shift_similar(
        &mut self,
        inv: &mut Inventory,
        shifted: &ItemStack,
        button: i32,
        out: &mut Vec<ClientPacket>,
    ) {
        let inventory_tab = self.tab == INVENTORY_TAB;
        let same_store = |other: usize| {
            if inventory_tab {
                other >= PLAYER_CRAFT_SLOTS
            } else {
                other >= HOTBAR_START
            }
        };
        for i in 0..PLAYER_WINDOW_SLOTS {
            let equal = same_store(i)
                && inv.slot(i).is_some_and(|there| {
                    there.item == shifted.item
                        && there.damage == shifted.damage
                        && there.tag_hash == shifted.tag_hash
                        && u32::from(there.count) <= u32::from(max_stack(shifted.item))
                });
            if !equal {
                continue;
            }
            let slot = if inventory_tab {
                i
            } else {
                GRID_SLOTS + i - HOTBAR_START
            };
            self.handle_click(inv, Some(slot), button, MODE_SHIFT, out);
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
        if button == 0 && self.tab_at(x, y).is_some() {
            return out;
        }
        let outside = self.outside(x, y);
        let slot = if outside { None } else { self.slot_at(x, y) };
        self.gui.double_click = self.gui.last_slot == slot
            && self
                .gui
                .last_time
                .is_some_and(|t| now_ms.wrapping_sub(t) < DOUBLE_CLICK_MS)
            && self.gui.last_button == button;
        self.ignore_release = false;
        if matches!(button, 0..=MIDDLE) && (outside || slot.is_some()) && !self.gui.drag_splitting {
            if self.cursor.is_none() {
                if shift && button != MIDDLE && !outside {
                    self.gui.shift_clicked = slot
                        .and_then(|s| self.slots(inv).into_iter().nth(s))
                        .flatten();
                }
                self.mouse_click(inv, x, y, button, shift, &mut out);
                self.ignore_release = true;
            } else {
                self.gui.drag_splitting = true;
                self.gui.drag_button = button;
                self.gui.drag_slots.clear();
                self.gui.drag_limit = button.min(2);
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
        let Some(index) = self.slot_at(x, y).and_then(|s| self.window_slot(s)) else {
            return;
        };
        let Some(held) = self.cursor.as_ref() else {
            return;
        };
        if usize::from(held.count) > self.gui.drag_slots.len()
            && !self.gui.drag_slots.contains(&index)
            && self.player.can_drag_into(inv, index, held)
        {
            self.gui.drag_slots.push(index);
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
        if button == 0
            && let Some(tab) = self.tab_at(x, y)
        {
            self.switch_tab(tab);
            return out;
        }
        let outside = self.outside(x, y);
        let slot = if outside { None } else { self.slot_at(x, y) };
        let merge = slot
            .and_then(|s| self.window_slot(s))
            .filter(|w| (HOTBAR_START..HOTBAR_START + usize::from(HOTBAR_SIZE)).contains(w));
        if self.gui.double_click
            && button == 0
            && let Some(window) = merge
        {
            if shift {
                if let Some(shifted) = self.gui.shift_clicked.clone() {
                    self.shift_similar(inv, &shifted, button, &mut out);
                }
            } else {
                self.window_click(inv, window as i32, button, MODE_PICKUP_ALL, &mut out);
            }
            self.gui.double_click = false;
            self.gui.last_time = None;
        } else if self.gui.drag_splitting && self.gui.drag_button != button {
            self.gui.drag_splitting = false;
            self.gui.drag_slots.clear();
            self.ignore_release = true;
            return out;
        } else if self.ignore_release {
            self.ignore_release = false;
            return out;
        } else if self.gui.drag_splitting && !self.gui.drag_slots.is_empty() {
            let limit = self.gui.drag_limit;
            let slots = std::mem::take(&mut self.gui.drag_slots);
            self.window_click(
                inv,
                OUTSIDE_WINDOW,
                drag_code(0, limit),
                MODE_DRAG,
                &mut out,
            );
            for slot in slots {
                self.window_click(inv, slot as i32, drag_code(1, limit), MODE_DRAG, &mut out);
            }
            self.window_click(
                inv,
                OUTSIDE_WINDOW,
                drag_code(2, limit),
                MODE_DRAG,
                &mut out,
            );
        } else if self.cursor.is_some() {
            self.mouse_click(inv, x, y, button, shift, &mut out);
        }
        if self.cursor.is_none() {
            self.gui.last_time = None;
        }
        self.gui.drag_splitting = false;
        out
    }
    fn hotbar_key(
        &mut self,
        inv: &mut Inventory,
        key: Key,
        focus: Option<usize>,
        out: &mut Vec<ClientPacket>,
    ) -> bool {
        let (Key::Hotbar(index), Some(slot), true) = (key, focus, self.cursor.is_none()) else {
            return false;
        };
        self.handle_click(inv, Some(slot), i32::from(index), MODE_SWAP, out);
        true
    }

    fn key_action(
        &mut self,
        inv: &mut Inventory,
        press: KeyPress,
        focus: Option<usize>,
        out: &mut Vec<ClientPacket>,
    ) {
        match press.key {
            Key::Escape | Key::Inventory => out.extend(self.close()),
            Key::Hotbar(_) => {
                self.hotbar_key(inv, press.key, focus, out);
            }
            Key::Drop => {
                if let Some(slot) = focus
                    && self.slots(inv).get(slot).is_some_and(Option::is_some)
                {
                    self.handle_click(inv, Some(slot), i32::from(press.ctrl), MODE_THROW, out);
                }
            }
            _ => {}
        }
    }

    pub fn key_pressed(
        &mut self,
        inv: &mut Inventory,
        press: KeyPress,
        focus: Option<usize>,
        tooltips: &dyn Tooltips,
    ) -> Vec<ClientPacket> {
        let mut out = Vec::new();
        if !self.open {
            return out;
        }
        if self.tab != SEARCH_TAB {
            if press.chat {
                self.switch_tab(SEARCH_TAB);
            } else {
                self.key_action(inv, press, focus, &mut out);
            }
            return out;
        }
        if self.clear_search {
            self.clear_search = false;
            self.search.clear();
        }
        if self.hotbar_key(inv, press.key, focus, &mut out) {
            return out;
        }
        if press.backspace {
            self.search.backspace(press.ctrl);
            self.refresh_search(tooltips);
        } else if let Some(ch) = press.text.filter(|c| allowed_char(*c)) {
            self.search.insert(ch.encode_utf8(&mut [0; 4]));
            self.refresh_search(tooltips);
        } else {
            self.key_action(inv, press, focus, &mut out);
        }
        out
    }
}

pub fn pick_block(
    inv: &mut Inventory,
    creative: bool,
    item: u16,
    damage: i16,
) -> Vec<ClientPacket> {
    let matches =
        |stack: &ItemStack| stack.item == item && (!has_subtypes(item) || stack.damage == damage);
    let found =
        (0..usize::from(HOTBAR_SIZE)).find(|&i| inv.slot(HOTBAR_START + i).is_some_and(matches));
    let selected = if let Some(i) = found {
        i
    } else if creative {
        let empty = (0..usize::from(HOTBAR_SIZE)).find(|&i| inv.slot(HOTBAR_START + i).is_none());
        let i = empty.unwrap_or_else(|| usize::from(inv.selected()));
        inv.set_slot(HOTBAR_START + i, Some(ItemStack::new(item, 1, damage)));
        i
    } else {
        return Vec::new();
    };
    inv.select(selected as u8);
    if creative {
        let stack = inv.slot(HOTBAR_START + selected).cloned();
        vec![ClientPacket::CreativeInventoryAction(
            CreativeInventoryAction {
                slot: (HOTBAR_START + selected) as i16,
                item: stack,
            },
        )]
    } else {
        Vec::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    static CLOCK: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

    struct FakeTooltips;

    impl Tooltips for FakeTooltips {
        fn lines(&self, stack: &ItemStack) -> Vec<String> {
            match stack.item {
                35 => vec![format!("Wool {}", stack.damage)],
                1 => vec!["Stone".into()],
                267 => vec!["Iron Sword".into()],
                _ => vec![format!("Item {}", stack.item)],
            }
        }
    }

    fn point(tab: usize, slot: usize) -> (i32, i32) {
        let (x, y) = TABS[tab].slots[slot];
        (i32::from(x) + 8, i32::from(y) + 8)
    }

    fn opened() -> (Creative, Inventory) {
        let mut creative = Creative::new();
        let inv = Inventory::default();
        creative.open(&inv);
        (creative, inv)
    }

    fn click(
        creative: &mut Creative,
        inv: &mut Inventory,
        (x, y): (i32, i32),
        button: i32,
        shift: bool,
    ) -> Vec<ClientPacket> {
        let now = CLOCK.fetch_add(1000, std::sync::atomic::Ordering::Relaxed);
        let mut out = creative.mouse_press(inv, x, y, button, shift, now);
        out.extend(creative.mouse_release(inv, x, y, button, shift));
        out
    }

    fn typed(ch: char) -> KeyPress {
        KeyPress {
            text: Some(ch),
            ..KeyPress::key(Key::Other)
        }
    }

    fn actions(packets: &[ClientPacket]) -> Vec<(i16, Option<ItemStack>)> {
        packets
            .iter()
            .filter_map(|p| match p {
                ClientPacket::CreativeInventoryAction(a) => Some((a.slot, a.item.clone())),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn tab_positions_match_vanilla() {
        assert_eq!(tab_rect(0), (0, -32, 28, 32));
        assert_eq!(tab_rect(4), (112, -32, 28, 32));
        assert_eq!(tab_rect(SEARCH_TAB), (167, -32, 28, 32));
        assert_eq!(tab_rect(6), (0, 136, 28, 32));
        assert_eq!(tab_rect(INVENTORY_TAB), (167, 136, 28, 32));
        let (creative, _inv) = opened();
        assert_eq!(creative.tab_at(14, -16), Some(0));
        assert_eq!(creative.tab_at(181, -16), Some(SEARCH_TAB));
        assert_eq!(creative.tab_at(181, 152), Some(INVENTORY_TAB));
        assert_eq!(creative.tab_at(50, 50), None);
    }

    #[test]
    fn tab_switches_on_left_release_only() {
        let (mut creative, mut inv) = opened();
        click(&mut creative, &mut inv, (181, -16), 1, false);
        assert_eq!(creative.tab(), 0);
        click(&mut creative, &mut inv, (181, -16), 0, false);
        assert_eq!(creative.tab(), SEARCH_TAB);
    }

    #[test]
    fn scroll_rows_follow_the_vanilla_formula() {
        let (mut creative, _inv) = opened();
        assert_eq!(creative.rows(), 18);
        creative.set_scroll(0.5);
        assert_eq!(creative.row_offset(), 7);
        creative.set_scroll(1.0);
        assert_eq!(creative.row_offset(), 13);
        assert_eq!(creative.knob_offset(), 95);
        creative.set_scroll(0.0);
        assert_eq!(creative.row_offset(), 0);
        creative.set_scroll(2.0);
        assert_eq!(creative.scroll(), 1.0);
    }

    #[test]
    fn wheel_moves_one_step_per_notch() {
        let (mut creative, _inv) = opened();
        let rows = (TABS[0].items.len() / GRID_COLUMNS) as i32 - 4;
        creative.wheel(-3);
        assert_eq!(creative.scroll(), (1.0 / f64::from(rows)) as f32);
        creative.wheel(5);
        creative.wheel(5);
        assert_eq!(creative.scroll(), 0.0);
        creative.switch_tab(INVENTORY_TAB);
        creative.wheel(-1);
        assert_eq!(creative.scroll(), 0.0);
    }

    #[test]
    fn dragging_the_scrollbar_follows_the_pointer() {
        let (mut creative, _inv) = opened();
        creative.pointer(180, 18 + 7, true);
        assert_eq!(creative.scroll(), 0.0);
        creative.pointer(10, 18 + 112, true);
        assert_eq!(creative.scroll(), 1.0);
        creative.pointer(10, 18 + 56, false);
        assert_eq!(creative.scroll(), 1.0);
        creative.pointer(10, 18 + 56, true);
        assert_eq!(creative.scroll(), 1.0);
    }

    #[test]
    fn switching_tabs_resets_scroll_and_reopen_keeps_tab() {
        let (mut creative, inv) = opened();
        creative.set_scroll(1.0);
        creative.switch_tab(2);
        assert_eq!(creative.scroll(), 0.0);
        assert_eq!(creative.tab(), 2);
        creative.set_scroll(1.0);
        creative.switch_tab(2);
        assert_eq!(creative.scroll(), 0.0);
        creative.close();
        creative.open(&inv);
        assert_eq!(creative.tab(), 2);
    }

    #[test]
    fn search_filters_tooltip_lines() {
        let (mut creative, _inv) = opened();
        creative.switch_tab(SEARCH_TAB);
        creative.set_search("wool".into(), &FakeTooltips);
        assert_eq!(creative.item_count(), 16);
        creative.set_search("Iron Sword".into(), &FakeTooltips);
        assert_eq!(creative.item_count(), 1);
        creative.set_search("".into(), &FakeTooltips);
        assert_eq!(creative.item_count(), TABS[SEARCH_TAB].items.len());
        creative.set_search("zzz".into(), &FakeTooltips);
        assert_eq!(creative.item_count(), 0);
    }

    #[test]
    fn search_typing_and_backspace() {
        let (mut creative, mut inv) = opened();
        creative.switch_tab(SEARCH_TAB);
        for ch in "ab cd".chars() {
            creative.key_pressed(&mut inv, typed(ch), None, &FakeTooltips);
        }
        let backspace = KeyPress {
            backspace: true,
            ..KeyPress::key(Key::Other)
        };
        creative.key_pressed(&mut inv, backspace, None, &FakeTooltips);
        assert_eq!(creative.search(), "ab c");
        let word = KeyPress {
            ctrl: true,
            ..backspace
        };
        creative.key_pressed(&mut inv, word, None, &FakeTooltips);
        assert_eq!(creative.search(), "ab ");
        creative.key_pressed(&mut inv, typed('\u{a7}'), None, &FakeTooltips);
        assert_eq!(creative.search(), "ab ");
        for _ in 0..20 {
            creative.key_pressed(&mut inv, typed('a'), None, &FakeTooltips);
        }
        assert_eq!(creative.search().chars().count(), 15);
    }

    #[test]
    fn first_key_after_a_click_clears_the_search() {
        let (mut creative, mut inv) = opened();
        creative.switch_tab(SEARCH_TAB);
        for ch in "wool".chars() {
            creative.key_pressed(&mut inv, typed(ch), None, &FakeTooltips);
        }
        click(&mut creative, &mut inv, point(SEARCH_TAB, 0), 0, false);
        creative.key_pressed(&mut inv, typed('x'), None, &FakeTooltips);
        assert_eq!(creative.search(), "x");
    }

    #[test]
    fn search_tab_types_inventory_key_and_escape_closes() {
        let (mut creative, mut inv) = opened();
        creative.switch_tab(SEARCH_TAB);
        let e = KeyPress {
            text: Some('e'),
            ..KeyPress::key(Key::Inventory)
        };
        creative.key_pressed(&mut inv, e, None, &FakeTooltips);
        assert_eq!(creative.search(), "e");
        assert!(creative.is_open());
        creative.key_pressed(&mut inv, KeyPress::key(Key::Escape), None, &FakeTooltips);
        assert!(!creative.is_open());
    }

    #[test]
    fn chat_key_opens_the_search_tab() {
        let (mut creative, mut inv) = opened();
        let t = KeyPress {
            text: Some('t'),
            chat: true,
            ..KeyPress::key(Key::Other)
        };
        creative.key_pressed(&mut inv, t, None, &FakeTooltips);
        assert_eq!(creative.tab(), SEARCH_TAB);
        assert_eq!(creative.search(), "");
    }

    #[test]
    fn grid_click_copies_one_shift_and_middle_give_full() {
        let (mut creative, mut inv) = opened();
        let at = point(0, 0);
        creative.mouse_press(&mut inv, at.0, at.1, 0, false, 0);
        assert_eq!(creative.cursor().map(|s| s.count), Some(1));
        creative.set_cursor(None);
        creative.mouse_press(&mut inv, at.0, at.1, 0, true, 0);
        assert_eq!(creative.cursor().map(|s| s.count), Some(64));
        creative.set_cursor(None);
        creative.mouse_press(&mut inv, at.0, at.1, 2, false, 0);
        assert_eq!(creative.cursor().map(|s| s.count), Some(64));
    }

    #[test]
    fn grid_click_with_matching_cursor_adds_and_removes() {
        let (mut creative, mut inv) = opened();
        let at = point(0, 0);
        creative.set_cursor(Some(ItemStack::new(1, 1, 0)));
        click(&mut creative, &mut inv, at, 0, false);
        assert_eq!(creative.cursor().map(|s| s.count), Some(2));
        click(&mut creative, &mut inv, at, 1, false);
        assert_eq!(creative.cursor().map(|s| s.count), Some(1));
        click(&mut creative, &mut inv, at, 0, true);
        assert_eq!(creative.cursor().map(|s| s.count), Some(64));
        click(&mut creative, &mut inv, at, 2, false);
        assert_eq!(creative.cursor().map(|s| s.count), Some(64));
    }

    #[test]
    fn grid_click_with_other_cursor_deletes_it() {
        let (mut creative, mut inv) = opened();
        creative.set_cursor(Some(ItemStack::new(1, 10, 0)));
        click(&mut creative, &mut inv, point(0, 5), 0, false);
        assert!(creative.cursor().is_none());
    }

    #[test]
    fn hotbar_click_sends_the_slot() {
        let (mut creative, mut inv) = opened();
        let at = point(0, 45);
        let packets = click(&mut creative, &mut inv, at, 0, false);
        assert_eq!(actions(&packets), vec![(36, None)]);
        creative.set_cursor(Some(ItemStack::new(1, 5, 0)));
        let packets = click(&mut creative, &mut inv, at, 0, false);
        assert_eq!(actions(&packets), vec![(36, Some(ItemStack::new(1, 5, 0)))]);
        assert!(creative.cursor().is_none());
    }

    fn hold(creative: &mut Creative, inv: &mut Inventory, at: (i32, i32), now: u64) {
        creative.mouse_press(inv, at.0, at.1, 0, false, now);
    }

    #[test]
    fn dragging_over_hotbar_slots_splits_the_cursor() {
        let (mut creative, mut inv) = opened();
        creative.set_cursor(Some(ItemStack::new(1, 9, 0)));
        let (a, b, c) = (point(0, 45), point(0, 46), point(0, 47));
        hold(&mut creative, &mut inv, a, 0);
        for at in [a, b, c] {
            creative.mouse_drag(&inv, at.0, at.1);
        }
        let packets = creative.mouse_release(&mut inv, c.0, c.1, 0, false);
        assert_eq!(
            actions(&packets),
            vec![
                (36, Some(ItemStack::new(1, 3, 0))),
                (37, Some(ItemStack::new(1, 3, 0))),
                (38, Some(ItemStack::new(1, 3, 0))),
            ]
        );
        assert!(creative.cursor().is_none());
    }

    #[test]
    fn dragging_with_the_right_button_places_one_each() {
        let (mut creative, mut inv) = opened();
        creative.set_cursor(Some(ItemStack::new(1, 9, 0)));
        let (a, b) = (point(0, 45), point(0, 46));
        creative.mouse_press(&mut inv, a.0, a.1, 1, false, 0);
        creative.mouse_drag(&inv, a.0, a.1);
        creative.mouse_drag(&inv, b.0, b.1);
        creative.mouse_release(&mut inv, b.0, b.1, 1, false);
        assert_eq!(inv.slot(36).map(|s| s.count), Some(1));
        assert_eq!(inv.slot(37).map(|s| s.count), Some(1));
        assert_eq!(creative.cursor().map(|s| s.count), Some(7));
    }

    #[test]
    fn dragging_never_enters_the_item_grid() {
        let (mut creative, mut inv) = opened();
        creative.set_cursor(Some(ItemStack::new(1, 9, 0)));
        let (grid, hotbar) = (point(0, 0), point(0, 45));
        hold(&mut creative, &mut inv, hotbar, 0);
        creative.mouse_drag(&inv, grid.0, grid.1);
        creative.mouse_drag(&inv, hotbar.0, hotbar.1);
        creative.mouse_release(&mut inv, hotbar.0, hotbar.1, 0, false);
        assert_eq!(inv.slot(36).map(|s| s.count), Some(9));
        assert!(creative.cursor().is_none());
    }

    #[test]
    fn a_plain_click_with_a_cursor_still_places_it() {
        let (mut creative, mut inv) = opened();
        creative.set_cursor(Some(ItemStack::new(1, 5, 0)));
        let at = point(0, 45);
        hold(&mut creative, &mut inv, at, 0);
        creative.mouse_drag(&inv, at.0, at.1);
        let packets = creative.mouse_release(&mut inv, at.0, at.1, 0, false);
        assert_eq!(actions(&packets), vec![(36, Some(ItemStack::new(1, 5, 0)))]);
    }

    #[test]
    fn double_click_on_a_hotbar_slot_gathers_only_from_the_hotbar() {
        let (mut creative, mut inv) = opened();
        creative.switch_tab(INVENTORY_TAB);
        inv.set_slot(9, Some(ItemStack::new(1, 10, 0)));
        inv.set_slot(36, Some(ItemStack::new(1, 5, 0)));
        inv.set_slot(40, Some(ItemStack::new(1, 7, 0)));
        creative.set_tracked(
            (0..PLAYER_WINDOW_SLOTS)
                .map(|i| inv.slot(i).cloned())
                .collect(),
        );
        let at = point(INVENTORY_TAB, 36);
        creative.mouse_press(&mut inv, at.0, at.1, 0, false, 1000);
        creative.mouse_release(&mut inv, at.0, at.1, 0, false);
        creative.mouse_press(&mut inv, at.0, at.1, 0, false, 1100);
        let packets = creative.mouse_release(&mut inv, at.0, at.1, 0, false);
        assert_eq!(creative.cursor().map(|s| s.count), Some(12));
        assert_eq!(inv.slot(9).map(|s| s.count), Some(10));
        assert!(inv.slot(40).is_none());
        assert_eq!(actions(&packets), vec![(40, None)]);
    }

    #[test]
    fn shift_double_click_shift_clicks_every_equal_stack_when_the_first_click_leaves_a_rest() {
        let (mut creative, mut inv) = opened();
        creative.switch_tab(INVENTORY_TAB);
        inv.set_slot(9, Some(ItemStack::new(1, 62, 0)));
        for i in 10..36 {
            inv.set_slot(i, Some(ItemStack::new(3, 64, 0)));
        }
        inv.set_slot(36, Some(ItemStack::new(1, 5, 0)));
        inv.set_slot(40, Some(ItemStack::new(1, 7, 0)));
        creative.set_tracked(
            (0..PLAYER_WINDOW_SLOTS)
                .map(|i| inv.slot(i).cloned())
                .collect(),
        );
        let at = point(INVENTORY_TAB, 36);
        creative.mouse_press(&mut inv, at.0, at.1, 0, true, 1000);
        creative.mouse_release(&mut inv, at.0, at.1, 0, true);
        assert_eq!(inv.slot(36).map(|s| s.count), Some(3));
        assert_eq!(inv.slot(9).map(|s| s.count), Some(64));
        creative.mouse_press(&mut inv, at.0, at.1, 0, true, 1100);
        creative.mouse_release(&mut inv, at.0, at.1, 0, true);
        assert_eq!(inv.slot(40).map(|s| s.count), Some(10));
        assert!(inv.slot(36).is_none());
    }

    #[test]
    fn shift_double_click_without_a_remaining_stack_does_nothing_more() {
        let (mut creative, mut inv) = opened();
        inv.set_slot(36, Some(ItemStack::new(1, 5, 0)));
        inv.set_slot(40, Some(ItemStack::new(1, 7, 0)));
        creative.set_tracked(
            (0..PLAYER_WINDOW_SLOTS)
                .map(|i| inv.slot(i).cloned())
                .collect(),
        );
        let at = point(0, GRID_SLOTS);
        creative.mouse_press(&mut inv, at.0, at.1, 0, true, 1000);
        creative.mouse_release(&mut inv, at.0, at.1, 0, true);
        creative.mouse_press(&mut inv, at.0, at.1, 0, true, 1100);
        creative.mouse_release(&mut inv, at.0, at.1, 0, true);
        assert!(inv.slot(36).is_none());
        assert_eq!(inv.slot(40).map(|s| s.count), Some(7));
    }

    #[test]
    fn slow_second_click_is_not_a_double_click() {
        let (mut creative, mut inv) = opened();
        inv.set_slot(36, Some(ItemStack::new(1, 5, 0)));
        inv.set_slot(40, Some(ItemStack::new(1, 7, 0)));
        creative.set_tracked(
            (0..PLAYER_WINDOW_SLOTS)
                .map(|i| inv.slot(i).cloned())
                .collect(),
        );
        let at = point(0, 45);
        creative.mouse_press(&mut inv, at.0, at.1, 0, false, 1000);
        creative.mouse_release(&mut inv, at.0, at.1, 0, false);
        creative.mouse_press(&mut inv, at.0, at.1, 0, false, 1300);
        creative.mouse_release(&mut inv, at.0, at.1, 0, false);
        assert_eq!(inv.slot(40).map(|s| s.count), Some(7));
    }

    #[test]
    fn shift_click_hotbar_in_item_tab_deletes_it() {
        let (mut creative, mut inv) = opened();
        inv.set_slot(36, Some(ItemStack::new(1, 5, 0)));
        let packets = click(&mut creative, &mut inv, point(0, 45), 0, true);
        assert_eq!(actions(&packets), vec![(36, None)]);
        assert!(inv.slot(36).is_none());
    }

    #[test]
    fn drop_outside_sends_minus_one() {
        let (mut creative, mut inv) = opened();
        creative.set_cursor(Some(ItemStack::new(1, 64, 0)));
        let packets = click(&mut creative, &mut inv, (-1, -1), 0, false);
        assert_eq!(
            actions(&packets),
            vec![(-1, Some(ItemStack::new(1, 64, 0)))]
        );
        assert!(creative.cursor().is_none());
        creative.set_cursor(Some(ItemStack::new(1, 64, 0)));
        let packets = click(&mut creative, &mut inv, (-1, -1), 1, false);
        assert_eq!(actions(&packets), vec![(-1, Some(ItemStack::new(1, 1, 0)))]);
        assert_eq!(creative.cursor().map(|s| s.count), Some(63));
        let packets = click(&mut creative, &mut inv, (-1, -1), 2, false);
        assert!(packets.is_empty());
        assert_eq!(creative.cursor().map(|s| s.count), Some(63));
    }

    #[test]
    fn number_key_on_grid_fills_hotbar_and_detects() {
        let (mut creative, mut inv) = opened();
        inv.set_slot(9, Some(ItemStack::new(1, 1, 0)));
        let packets = creative.key_pressed(
            &mut inv,
            KeyPress::key(Key::Hotbar(2)),
            Some(3),
            &FakeTooltips,
        );
        let sent = actions(&packets);
        assert_eq!(sent.len(), 2);
        assert_eq!(sent[0].0, 9);
        assert_eq!(sent[1].0, 38);
        assert_eq!(
            sent[1].1.as_ref().map(|s| (s.item, s.damage, s.count)),
            Some((1, 3, 64))
        );
    }

    #[test]
    fn number_key_needs_an_empty_cursor() {
        let (mut creative, mut inv) = opened();
        creative.set_cursor(Some(ItemStack::new(1, 1, 0)));
        let packets = creative.key_pressed(
            &mut inv,
            KeyPress::key(Key::Hotbar(2)),
            Some(3),
            &FakeTooltips,
        );
        assert!(packets.is_empty());
        assert!(inv.slot(38).is_none());
    }

    #[test]
    fn number_key_on_hotbar_swaps_and_sends_the_hovered_slot() {
        let (mut creative, mut inv) = opened();
        inv.set_slot(36, Some(ItemStack::new(1, 1, 0)));
        let packets = creative.key_pressed(
            &mut inv,
            KeyPress::key(Key::Hotbar(1)),
            Some(GRID_SLOTS),
            &FakeTooltips,
        );
        assert_eq!(actions(&packets), vec![(36, None)]);
        assert_eq!(inv.slot(37), Some(&ItemStack::new(1, 1, 0)));
    }

    #[test]
    fn drop_key_on_grid_throws_one_or_a_stack() {
        let (mut creative, mut inv) = opened();
        let packets =
            creative.key_pressed(&mut inv, KeyPress::key(Key::Drop), Some(0), &FakeTooltips);
        assert_eq!(actions(&packets)[0].1.as_ref().map(|s| s.count), Some(1));
        let ctrl = KeyPress {
            ctrl: true,
            ..KeyPress::key(Key::Drop)
        };
        let packets = creative.key_pressed(&mut inv, ctrl, Some(0), &FakeTooltips);
        assert_eq!(actions(&packets)[0].1.as_ref().map(|s| s.count), Some(64));
    }

    #[test]
    fn inventory_tab_pickup_and_destroy() {
        let (mut creative, mut inv) = opened();
        creative.switch_tab(INVENTORY_TAB);
        inv.set_slot(9, Some(ItemStack::new(1, 32, 0)));
        creative.set_tracked(
            (0..PLAYER_WINDOW_SLOTS)
                .map(|i| inv.slot(i).cloned())
                .collect(),
        );
        let at = point(INVENTORY_TAB, 9);
        let packets = creative.mouse_press(&mut inv, at.0, at.1, 0, false, 0);
        assert_eq!(actions(&packets), vec![(9, None)]);
        assert_eq!(creative.cursor().map(|s| s.count), Some(32));
        creative.mouse_release(&mut inv, at.0, at.1, 0, false);
        let destroy = point(INVENTORY_TAB, DESTROY_SLOT);
        let packets = click(&mut creative, &mut inv, destroy, 0, false);
        assert!(actions(&packets).is_empty());
        assert!(creative.cursor().is_none());
        let packets = creative.mouse_press(&mut inv, destroy.0, destroy.1, 0, true, 0);
        assert_eq!(actions(&packets).len(), PLAYER_WINDOW_SLOTS);
    }

    #[test]
    fn inventory_tab_outside_throws_the_whole_cursor() {
        let (mut creative, mut inv) = opened();
        creative.switch_tab(INVENTORY_TAB);
        creative.set_cursor(Some(ItemStack::new(1, 32, 0)));
        let packets = click(&mut creative, &mut inv, (-1, -1), 1, false);
        assert_eq!(
            actions(&packets),
            vec![(-1, Some(ItemStack::new(1, 32, 0)))]
        );
    }

    #[test]
    fn open_sends_every_changed_slot() {
        let mut creative = Creative::new();
        let mut inv = Inventory::default();
        inv.set_slot(5, Some(ItemStack::new(298, 1, 0)));
        inv.set_slot(36, Some(ItemStack::new(1, 1, 0)));
        let sent = actions(&creative.open(&inv));
        assert_eq!(
            sent.iter().map(|(s, _)| *s).collect::<Vec<_>>(),
            vec![5, 36]
        );
        creative.close();
        assert!(actions(&creative.open(&inv)).is_empty());
    }

    #[test]
    fn open_clears_the_search() {
        let (mut creative, mut inv) = opened();
        creative.switch_tab(SEARCH_TAB);
        creative.key_pressed(&mut inv, typed('a'), None, &FakeTooltips);
        creative.close();
        creative.open(&inv);
        assert_eq!(creative.tab(), SEARCH_TAB);
        assert_eq!(creative.search(), "");
        assert_eq!(creative.item_count(), TABS[SEARCH_TAB].items.len());
    }

    #[test]
    fn server_close_sends_nothing() {
        let (mut creative, _inv) = opened();
        creative.set_cursor(Some(ItemStack::new(1, 1, 0)));
        creative.server_close();
        assert!(!creative.is_open());
        assert!(creative.cursor().is_none());
        assert!(creative.close().is_empty());
    }

    #[test]
    fn pick_block_selects_existing_hotbar_slot() {
        let mut inv = Inventory::default();
        inv.set_slot(42, Some(ItemStack::new(35, 1, 5)));
        inv.select(1);
        let packets = pick_block(&mut inv, true, 35, 5);
        assert_eq!(inv.selected(), 6);
        assert_eq!(
            actions(&packets),
            vec![(42, Some(ItemStack::new(35, 1, 5)))]
        );
    }

    #[test]
    fn pick_block_uses_first_empty_slot() {
        let mut inv = Inventory::default();
        inv.set_slot(36, Some(ItemStack::new(1, 1, 0)));
        inv.select(4);
        let packets = pick_block(&mut inv, true, 35, 5);
        assert_eq!(inv.selected(), 1);
        assert_eq!(
            actions(&packets),
            vec![(37, Some(ItemStack::new(35, 1, 5)))]
        );
    }

    #[test]
    fn pick_block_replaces_current_when_full() {
        let mut inv = Inventory::default();
        for i in 0..9 {
            inv.set_slot(36 + i, Some(ItemStack::new(1, 1, 0)));
        }
        inv.select(4);
        let packets = pick_block(&mut inv, true, 35, 5);
        assert_eq!(inv.selected(), 4);
        assert_eq!(
            actions(&packets),
            vec![(40, Some(ItemStack::new(35, 1, 5)))]
        );
    }

    #[test]
    fn pick_block_survival_only_selects() {
        let mut inv = Inventory::default();
        inv.set_slot(38, Some(ItemStack::new(35, 3, 5)));
        inv.select(7);
        let packets = pick_block(&mut inv, false, 35, 5);
        assert_eq!(inv.selected(), 2);
        assert!(packets.is_empty());
        let packets = pick_block(&mut inv, false, 35, 4);
        assert_eq!(inv.selected(), 2);
        assert!(packets.is_empty());
    }

    #[test]
    fn pick_block_respects_damage_for_subtypes() {
        let mut inv = Inventory::default();
        inv.set_slot(42, Some(ItemStack::new(35, 1, 4)));
        inv.select(1);
        let packets = pick_block(&mut inv, true, 35, 5);
        assert_eq!(inv.selected(), 0);
        assert_eq!(
            actions(&packets),
            vec![(36, Some(ItemStack::new(35, 1, 5)))]
        );
    }
}
