use rustc_hash::FxHashMap;

pub const BREAK_EXPIRY_TICKS: u32 = 400;
pub const MAX_BREAKS: usize = 1024;
pub const MAX_STAGE: i8 = 9;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Entry {
    pos: [i32; 3],
    stage: u8,
    refreshed: u32,
}

#[derive(Debug, Default)]
pub struct BlockBreaks {
    now: u32,
    entries: FxHashMap<i32, Entry>,
}

impl BlockBreaks {
    pub fn set(&mut self, entity: i32, pos: [i32; 3], stage: i8) {
        if !(0..=MAX_STAGE).contains(&stage) {
            self.entries.remove(&entity);
            return;
        }
        if self.entries.len() >= MAX_BREAKS && !self.entries.contains_key(&entity) {
            return;
        }
        self.entries.insert(
            entity,
            Entry {
                pos,
                stage: stage as u8,
                refreshed: self.now,
            },
        );
    }

    pub fn tick(&mut self) {
        self.now = self.now.wrapping_add(1);
        let now = self.now;
        self.entries
            .retain(|_, entry| now.wrapping_sub(entry.refreshed) <= BREAK_EXPIRY_TICKS);
    }

    pub fn clear(&mut self) {
        self.entries.clear();
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn iter(&self) -> impl Iterator<Item = ([i32; 3], u8)> + '_ {
        self.entries.values().map(|entry| (entry.pos, entry.stage))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sorted(breaks: &BlockBreaks) -> Vec<([i32; 3], u8)> {
        let mut all: Vec<_> = breaks.iter().collect();
        all.sort_unstable();
        all
    }

    #[test]
    fn one_entry_per_entity_and_a_new_position_replaces_the_old() {
        let mut breaks = BlockBreaks::default();
        breaks.set(7, [1, 2, 3], 4);
        breaks.set(7, [5, 6, 7], 5);
        breaks.set(8, [1, 2, 3], 0);
        assert_eq!(breaks.len(), 2);
        assert_eq!(sorted(&breaks), vec![([1, 2, 3], 0), ([5, 6, 7], 5)]);
    }

    #[test]
    fn stages_outside_the_range_remove_the_entry() {
        let mut breaks = BlockBreaks::default();
        breaks.set(1, [0, 0, 0], 9);
        assert_eq!(breaks.len(), 1);
        breaks.set(1, [0, 0, 0], 10);
        assert!(breaks.is_empty());
        breaks.set(1, [0, 0, 0], 0);
        breaks.set(1, [0, 0, 0], -1);
        assert!(breaks.is_empty());
        breaks.set(2, [0, 0, 0], 3);
        breaks.set(2, [0, 0, 0], i8::MIN);
        assert!(breaks.is_empty());
    }

    #[test]
    fn entries_expire_after_400_ticks_without_a_refresh() {
        let mut breaks = BlockBreaks::default();
        breaks.set(1, [0, 0, 0], 2);
        for _ in 0..BREAK_EXPIRY_TICKS {
            breaks.tick();
        }
        assert_eq!(breaks.len(), 1);
        breaks.tick();
        assert!(breaks.is_empty());
    }

    #[test]
    fn a_refresh_restarts_the_expiry() {
        let mut breaks = BlockBreaks::default();
        breaks.set(1, [0, 0, 0], 2);
        for _ in 0..300 {
            breaks.tick();
        }
        breaks.set(1, [0, 0, 0], 3);
        for _ in 0..BREAK_EXPIRY_TICKS {
            breaks.tick();
        }
        assert_eq!(sorted(&breaks), vec![([0, 0, 0], 3)]);
        breaks.tick();
        assert!(breaks.is_empty());
    }

    #[test]
    fn the_table_is_bounded() {
        let mut breaks = BlockBreaks::default();
        for id in 0..(MAX_BREAKS as i32 + 50) {
            breaks.set(id, [id, 0, 0], 1);
        }
        assert_eq!(breaks.len(), MAX_BREAKS);
        breaks.set(0, [9, 9, 9], 2);
        assert_eq!(breaks.len(), MAX_BREAKS);
        breaks.set(MAX_BREAKS as i32 + 1, [0, 0, 0], 99);
        assert_eq!(breaks.len(), MAX_BREAKS);
    }
}
