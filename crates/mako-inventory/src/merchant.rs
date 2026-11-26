use mako_world::ItemStack;

use mako_protocol::nbt::{Nbt, read_root};

use crate::items::same_item;

fn tag_of(stack: &ItemStack) -> Option<Nbt> {
    read_root(&mut stack.raw_tag.as_deref()?).ok().flatten()
}

fn holds(wanted: &Nbt, given: &Nbt) -> bool {
    match wanted {
        Nbt::Compound(fields) => fields
            .iter()
            .all(|(key, value)| given.get(key).is_some_and(|there| holds(value, there))),
        _ => wanted == given,
    }
}

fn carries_tag(wanted: &ItemStack, given: &ItemStack) -> bool {
    if wanted.tag_hash == 0 || wanted.tag_hash == given.tag_hash {
        return true;
    }
    match (tag_of(wanted), tag_of(given)) {
        (Some(wanted), Some(given)) => holds(&wanted, &given),
        _ => false,
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Trade {
    pub first: ItemStack,
    pub second: Option<ItemStack>,
    pub result: ItemStack,
    pub disabled: bool,
    pub uses: i32,
    pub max_uses: i32,
}

impl Trade {
    pub fn is_disabled(&self) -> bool {
        self.disabled || self.uses >= self.max_uses
    }

    fn accepts(&self, first: &ItemStack, second: Option<&ItemStack>) -> bool {
        let pays = |wanted: &ItemStack, given: &ItemStack| {
            same_item(wanted, given) && carries_tag(wanted, given) && given.count >= wanted.count
        };
        pays(&self.first, first)
            && match (&self.second, second) {
                (None, None) => true,
                (Some(wanted), Some(given)) => pays(wanted, given),
                _ => false,
            }
    }
}

#[derive(Debug, Clone, Default)]
pub struct Merchant {
    trades: Vec<Trade>,
    selected: usize,
}

struct Offer {
    index: usize,
    swapped: bool,
}

impl Merchant {
    pub fn set_trades(&mut self, trades: Vec<Trade>) {
        self.trades = trades;
        self.selected = self.selected.min(self.trades.len().saturating_sub(1));
    }

    pub fn trades(&self) -> &[Trade] {
        &self.trades
    }

    pub fn selected(&self) -> usize {
        self.selected
    }

    pub fn current(&self) -> Option<&Trade> {
        self.trades.get(self.selected)
    }

    pub fn can_step(&self, forward: bool) -> bool {
        if forward {
            self.selected + 1 < self.trades.len()
        } else {
            self.selected > 0
        }
    }

    pub fn step(&mut self, forward: bool) -> bool {
        let can = self.can_step(forward);
        if can {
            self.selected = if forward {
                self.selected + 1
            } else {
                self.selected - 1
            };
        }
        can
    }

    fn find(&self, first: &ItemStack, second: Option<&ItemStack>) -> Option<usize> {
        if self.selected > 0 {
            return self
                .current()
                .filter(|trade| trade.accepts(first, second))
                .map(|_| self.selected);
        }
        self.trades
            .iter()
            .position(|trade| trade.accepts(first, second))
    }

    fn offer(&self, slots: [Option<&ItemStack>; 2]) -> Option<Offer> {
        let (first, second) = match slots {
            [Some(first), second] => (first, second),
            [None, Some(second)] => (second, None),
            [None, None] => return None,
        };
        let moved = slots[0].is_none();
        let open = |index: &usize| !self.trades[*index].is_disabled();
        if let Some(index) = self.find(first, second).filter(open) {
            return Some(Offer {
                index,
                swapped: moved,
            });
        }
        let index = self.find(second?, Some(first)).filter(open)?;
        Some(Offer {
            index,
            swapped: true,
        })
    }

    pub(crate) fn result(&self, slots: [Option<&ItemStack>; 2]) -> Option<ItemStack> {
        self.offer(slots)
            .map(|offer| self.trades[offer.index].result.clone())
    }

    pub(crate) fn pay(&mut self, slots: [Option<&ItemStack>; 2]) -> Option<[u8; 2]> {
        let Offer { index, swapped } = self.offer(slots)?;
        let trade = &mut self.trades[index];
        trade.uses = trade.uses.saturating_add(1);
        let first = trade.first.count;
        let second = trade.second.as_ref().map_or(0, |stack| stack.count);
        Some(if swapped {
            [second, first]
        } else {
            [first, second]
        })
    }
}

#[cfg(test)]
mod tests {
    use mako_world::Inventory;
    use mako_world::inventory::{HOTBAR_START, MAIN_START};

    use super::*;
    use crate::{Layout, Window};

    const EMERALD: u16 = 388;
    const BREAD: u16 = 297;
    const BOOK: u16 = 340;
    const SWORD: u16 = 276;
    const DIAMOND: u16 = 264;

    fn stack(item: u16, count: u8) -> ItemStack {
        ItemStack::new(item, count, 0)
    }

    fn trade(
        first: (u16, u8),
        second: Option<(u16, u8)>,
        result: (u16, u8),
        uses: i32,
        max_uses: i32,
    ) -> Trade {
        Trade {
            first: stack(first.0, first.1),
            second: second.map(|(item, count)| stack(item, count)),
            result: stack(result.0, result.1),
            disabled: false,
            uses,
            max_uses,
        }
    }

    struct Table {
        window: Window,
        inv: Inventory,
        cursor: Option<ItemStack>,
    }

    impl Table {
        fn new(trades: Vec<Trade>) -> Self {
            let mut window = Window::open(5, Layout::merchant());
            window.merchant.set_trades(trades);
            let mut inv = Inventory::default();
            inv.set_slot(MAIN_START, Some(stack(EMERALD, 40)));
            inv.set_slot(HOTBAR_START, Some(stack(EMERALD, 64)));
            inv.set_slot(HOTBAR_START + 2, Some(stack(BOOK, 10)));
            inv.set_slot(HOTBAR_START + 3, Some(stack(DIAMOND, 5)));
            inv.set_slot(HOTBAR_START + 4, Some(stack(BREAD, 60)));
            Self {
                window,
                inv,
                cursor: None,
            }
        }

        fn usual() -> Self {
            Self::new(vec![
                trade((EMERALD, 5), None, (BREAD, 3), 0, 7),
                trade((EMERALD, 12), Some((BOOK, 1)), (SWORD, 1), 2, 7),
                trade((EMERALD, 1), None, (DIAMOND, 1), 7, 7),
            ])
        }

        fn click(&mut self, slot: i32, button: i32, mode: i32) -> Option<ItemStack> {
            self.window
                .slot_click(&mut self.inv, &mut self.cursor, slot, button, mode, false)
        }

        fn carry(&mut self, from: i32, to: i32) {
            self.click(from, 0, 0);
            self.click(to, 0, 0);
        }

        fn at(&self, slot: usize) -> Option<(u16, u8)> {
            self.window
                .stack(&self.inv, slot)
                .map(|stack| (stack.item, stack.count))
        }

        fn held(&self) -> Option<(u16, u8)> {
            self.cursor.as_ref().map(|stack| (stack.item, stack.count))
        }

        fn step(&mut self, forward: bool) {
            self.window.merchant.step(forward);
            self.window.predict_trade(&mut self.inv);
        }
    }

    #[test]
    fn a_paid_trade_shows_its_result_and_takes_the_price() {
        let mut t = Table::usual();
        t.carry(30, 0);
        assert_eq!(t.at(2), Some((BREAD, 3)));
        assert_eq!(t.click(2, 0, 0).map(|s| s.count), Some(3));
        assert_eq!(
            (t.at(0), t.at(2), t.held()),
            (Some((EMERALD, 59)), Some((BREAD, 3)), Some((BREAD, 3)))
        );
        t.click(2, 0, 0);
        assert_eq!((t.at(0), t.held()), (Some((EMERALD, 54)), Some((BREAD, 6))));
    }

    #[test]
    fn a_shift_click_trades_until_the_uses_run_out() {
        let mut t = Table::usual();
        t.inv.set_slot(HOTBAR_START + 4, None);
        t.carry(30, 0);
        t.click(2, 0, 1);
        assert_eq!(t.at(0), Some((EMERALD, 29)));
        assert_eq!(t.at(38), Some((BREAD, 21)));
        assert_eq!(t.at(2), None);
        assert!(t.window.merchant.current().unwrap().is_disabled());
    }

    #[test]
    fn the_first_page_takes_any_trade_and_other_pages_only_their_own() {
        let mut t = Table::usual();
        t.carry(30, 0);
        t.carry(32, 1);
        assert_eq!(t.at(2), Some((SWORD, 1)));
        let mut t = Table::usual();
        t.step(true);
        t.carry(30, 0);
        assert_eq!(t.at(2), None);
        t.carry(32, 1);
        assert_eq!(t.at(2), Some((SWORD, 1)));
    }

    #[test]
    fn the_inputs_may_be_swapped_or_sit_in_the_second_slot() {
        let mut t = Table::usual();
        t.step(true);
        t.carry(32, 0);
        t.carry(30, 1);
        assert_eq!(t.at(2), Some((SWORD, 1)));
        t.click(2, 0, 0);
        assert_eq!((t.at(0), t.at(1)), (Some((BOOK, 9)), Some((EMERALD, 52))));
        let mut t = Table::usual();
        t.carry(30, 1);
        assert_eq!(t.at(2), Some((BREAD, 3)));
        t.click(2, 0, 0);
        assert_eq!((t.at(0), t.at(1)), (None, Some((EMERALD, 59))));
    }

    #[test]
    fn an_extra_item_or_too_few_items_give_nothing() {
        let mut t = Table::usual();
        t.carry(30, 0);
        t.carry(33, 1);
        assert_eq!(t.at(2), None);
        let mut t = Table::usual();
        t.click(30, 1, 0);
        for placed in 1..=5 {
            t.click(0, 1, 0);
            let expected = (placed == 5).then_some((BREAD, 3));
            assert_eq!(t.at(2), expected, "{placed}");
        }
    }

    #[test]
    fn a_used_up_trade_hides_a_later_one_that_would_match() {
        let mut t = Table::new(vec![
            trade((EMERALD, 5), None, (BREAD, 3), 6, 7),
            trade((EMERALD, 5), None, (BOOK, 2), 0, 7),
        ]);
        t.carry(30, 0);
        t.click(2, 0, 1);
        assert_eq!(
            (t.at(0), t.at(2), t.at(34)),
            (Some((EMERALD, 59)), None, Some((BREAD, 63)))
        );
    }

    #[test]
    fn dropping_or_swapping_the_result_pays_the_whole_price() {
        let mut t = Table::usual();
        t.carry(30, 0);
        t.click(2, 0, 4);
        assert_eq!((t.at(0), t.at(2)), (Some((EMERALD, 59)), Some((BREAD, 3))));
        let mut t = Table::usual();
        t.carry(30, 0);
        t.click(2, 4, 2);
        assert_eq!(
            (t.at(0), t.at(2), t.at(34)),
            (Some((EMERALD, 59)), Some((BREAD, 3)), Some((BREAD, 63)))
        );
        let mut t = Table::usual();
        t.carry(30, 0);
        t.click(2, 8, 2);
        assert_eq!((t.at(0), t.at(38)), (Some((EMERALD, 59)), Some((BREAD, 3))));
    }

    #[test]
    fn an_item_on_the_cursor_blocks_a_different_result() {
        let mut t = Table::usual();
        t.carry(30, 0);
        t.click(32, 0, 0);
        t.click(2, 0, 0);
        assert_eq!(
            (t.at(0), t.at(2), t.held()),
            (Some((EMERALD, 64)), Some((BREAD, 3)), Some((BOOK, 10)))
        );
        let mut t = Table::usual();
        t.carry(30, 0);
        t.click(34, 0, 0);
        t.click(2, 0, 0);
        t.click(2, 0, 0);
        assert_eq!(
            (t.at(0), t.held()),
            (Some((EMERALD, 59)), Some((BREAD, 63)))
        );
    }

    #[test]
    fn a_new_list_leaves_the_shown_result_until_the_inputs_change() {
        let mut t = Table::usual();
        t.carry(30, 0);
        t.window
            .merchant
            .set_trades(vec![trade((DIAMOND, 5), None, (BREAD, 3), 0, 7)]);
        assert_eq!(t.at(2), Some((BREAD, 3)));
        t.click(0, 0, 0);
        assert_eq!(t.at(2), None);
    }

    #[test]
    fn a_shorter_list_moves_the_page_back_inside() {
        let mut t = Table::usual();
        t.step(true);
        t.step(true);
        assert!(!t.window.merchant.can_step(true));
        t.window
            .merchant
            .set_trades(vec![trade((DIAMOND, 5), None, (BREAD, 3), 0, 7)]);
        assert_eq!(t.window.merchant.selected(), 0);
        t.window.merchant.set_trades(Vec::new());
        assert!(t.window.merchant.current().is_none());
        assert!(!t.window.merchant.can_step(true) && !t.window.merchant.can_step(false));
    }

    #[test]
    fn shift_clicks_never_fill_the_trade_slots() {
        let mut t = Table::usual();
        t.click(30, 0, 1);
        assert_eq!(
            (t.at(0), t.at(3), t.at(4)),
            (None, Some((EMERALD, 64)), Some((EMERALD, 40)))
        );
        t.click(3, 0, 1);
        assert_eq!(
            (t.at(30), t.at(4)),
            (Some((EMERALD, 64)), Some((EMERALD, 40)))
        );
        let mut t = Table::usual();
        t.carry(30, 0);
        t.click(0, 0, 1);
        assert_eq!(
            (t.at(0), t.at(2), t.at(3)),
            (None, None, Some((EMERALD, 64)))
        );
    }

    #[test]
    fn a_beacon_takes_one_payment_item() {
        let mut window = Window::open(5, Layout::beacon());
        let mut inv = Inventory::default();
        inv.set_slot(HOTBAR_START, Some(stack(EMERALD, 64)));
        inv.set_slot(HOTBAR_START + 1, Some(stack(BOOK, 1)));
        inv.set_slot(HOTBAR_START + 2, Some(stack(DIAMOND, 1)));
        let mut cursor = None;
        window.slot_click(&mut inv, &mut cursor, 28, 0, 0, false);
        window.slot_click(&mut inv, &mut cursor, 0, 0, 0, false);
        assert_eq!(cursor.as_ref().map(|s| s.count), Some(63));
        assert_eq!(window.stack(&inv, 0).map(|s| s.count), Some(1));
        window.slot_click(&mut inv, &mut cursor, 28, 0, 0, false);
        window.slot_click(&mut inv, &mut cursor, 0, 0, 1, false);
        assert!(window.stack(&inv, 0).is_none());
        window.slot_click(&mut inv, &mut cursor, 28, 0, 1, false);
        assert!(window.stack(&inv, 0).is_none());
        window.slot_click(&mut inv, &mut cursor, 29, 0, 1, false);
        assert!(window.stack(&inv, 0).is_none());
        window.slot_click(&mut inv, &mut cursor, 30, 0, 1, false);
        assert_eq!(window.stack(&inv, 0).map(|s| s.item), Some(DIAMOND));
    }

    #[test]
    fn windows_of_an_unknown_type_open_as_chests_of_full_rows() {
        let rows = |kind: &str, slots: usize| {
            Layout::for_window(kind, slots).map(|layout| layout.container / 9)
        };
        assert_eq!(rows("mako:custom", 18), Some(2));
        assert_eq!(rows("minecraft:chest", 14), Some(1));
        assert_eq!(rows("minecraft:container", 0), Some(0));
        assert_eq!(rows("minecraft:chest", 255), None);
        assert_eq!(rows("EntityHorse", 2), None);
    }

    fn tagged(count: u8, fields: Vec<(&str, Nbt)>) -> ItemStack {
        let root = Nbt::Compound(
            fields
                .into_iter()
                .map(|(key, value)| (key.to_string(), value))
                .collect(),
        );
        let mut raw = Vec::new();
        mako_protocol::nbt::write_root(&mut raw, Some(&root));
        let mut stack = stack(EMERALD, count);
        stack.tag_hash = raw.iter().fold(7, |h: u64, b| {
            h.wrapping_mul(31).wrapping_add(u64::from(*b))
        });
        stack.raw_tag = Some(raw.into());
        stack
    }

    fn display(name: &str, lore: Option<&str>) -> (&'static str, Nbt) {
        let text = |text: &str| Nbt::String(text.to_string());
        let mut fields = vec![("Name".to_string(), text(name))];
        if let Some(lore) = lore {
            fields.push(("Lore".to_string(), Nbt::List(vec![text(lore)])));
        }
        ("display", Nbt::Compound(fields))
    }

    #[test]
    fn a_payment_may_carry_more_tags_than_the_trade_wants() {
        let mut wanted = trade((EMERALD, 1), None, (BREAD, 3), 0, 7);
        wanted.first = tagged(1, vec![display("X", None)]);
        let accepts = |fields| wanted.accepts(&tagged(9, fields), None);
        assert!(accepts(vec![display("X", None)]));
        assert!(accepts(vec![
            ("RepairCost", Nbt::Int(5)),
            display("X", None)
        ]));
        assert!(accepts(vec![display("X", Some("L"))]));
        assert!(!accepts(vec![display("Y", None)]));
        assert!(!accepts(vec![("RepairCost", Nbt::Int(5))]));
        assert!(!wanted.accepts(&stack(EMERALD, 9), None));
    }

    #[test]
    fn an_exhausted_trade_does_not_hide_the_swapped_one() {
        let mut t = Table::new(vec![
            trade((EMERALD, 1), Some((BOOK, 1)), (BREAD, 3), 7, 7),
            trade((BOOK, 1), Some((EMERALD, 1)), (DIAMOND, 2), 0, 7),
        ]);
        t.carry(30, 0);
        t.carry(32, 1);
        assert_eq!(t.at(2), Some((DIAMOND, 2)));
    }

    #[test]
    fn a_right_click_takes_the_whole_result() {
        let mut t = Table::usual();
        t.carry(30, 0);
        t.click(2, 1, 0);
        assert_eq!((t.held(), t.at(0)), (Some((BREAD, 3)), Some((EMERALD, 59))));
    }

    #[test]
    fn a_double_click_collects_and_pays_the_result_twice() {
        let mut t = Table::new(vec![trade((EMERALD, 1), None, (BREAD, 3), 0, 7)]);
        t.inv.set_slot(HOTBAR_START + 4, Some(stack(BREAD, 20)));
        t.inv.set_slot(HOTBAR_START, Some(stack(EMERALD, 9)));
        t.carry(30, 0);
        t.click(34, 0, 0);
        t.click(34, 0, 6);
        assert_eq!(
            (t.held(), t.at(0), t.at(2)),
            (Some((BREAD, 26)), Some((EMERALD, 7)), Some((BREAD, 3)))
        );
    }

    #[test]
    fn a_right_click_takes_the_whole_crafting_result() {
        let mut window = Window::open(1, Layout::crafting());
        let mut inv = Inventory::default();
        inv.set_slot(HOTBAR_START, Some(stack(17, 9)));
        let mut cursor = None;
        window.slot_click(&mut inv, &mut cursor, 37, 0, 0, false);
        window.slot_click(&mut inv, &mut cursor, 1, 0, 0, false);
        window.slot_click(&mut inv, &mut cursor, 0, 1, 0, false);
        assert_eq!(cursor.map(|s| (s.item, s.count)), Some((5, 4)));
        assert_eq!(window.stack(&inv, 1).map(|s| s.count), Some(8));
    }
}
