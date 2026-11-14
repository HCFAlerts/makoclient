use mako_render::{MAP_PIXELS, MAP_SLOTS, MapCardIcon};
use mako_world::MapData;

pub const ITEM_FILLED_MAP: u16 = 358;

#[derive(Debug, Clone, Copy)]
struct Entry {
    id: i32,
    revision: u32,
    used: u64,
}

#[derive(Debug, Default)]
pub struct MapSlots {
    entries: [Option<Entry>; MAP_SLOTS as usize],
    clock: u64,
    pixels: Vec<u8>,
    icons: Vec<MapCardIcon>,
}

impl MapSlots {
    pub fn clear(&mut self) {
        self.entries = [None; MAP_SLOTS as usize];
    }

    pub fn acquire(&mut self, id: i32, revision: u32) -> (u16, bool) {
        self.clock += 1;
        let clock = self.clock;
        if let Some(index) = self
            .entries
            .iter()
            .position(|entry| entry.is_some_and(|entry| entry.id == id))
        {
            let entry = self.entries[index].get_or_insert(Entry {
                id,
                revision,
                used: clock,
            });
            let stale = entry.revision != revision;
            entry.revision = revision;
            entry.used = clock;
            return (index as u16, stale);
        }
        let index = self
            .entries
            .iter()
            .position(Option::is_none)
            .or_else(|| {
                self.entries
                    .iter()
                    .enumerate()
                    .min_by_key(|(_, entry)| entry.map_or(0, |entry| entry.used))
                    .map(|(index, _)| index)
            })
            .unwrap_or(0);
        self.entries[index] = Some(Entry {
            id,
            revision,
            used: clock,
        });
        (index as u16, true)
    }

    pub fn rgba(&mut self, map: &MapData) -> &[u8] {
        self.pixels
            .resize(MAP_PIXELS as usize * MAP_PIXELS as usize * 4, 0);
        map.write_rgba(&mut self.pixels);
        &self.pixels
    }

    pub fn take_icons(&mut self, map: &MapData) -> Vec<MapCardIcon> {
        let mut icons = std::mem::take(&mut self.icons);
        icons.clear();
        icons.extend(map.icons.iter().map(|icon| MapCardIcon {
            kind: icon.kind,
            rotation: icon.rotation,
            x: icon.x,
            z: icon.z,
        }));
        icons
    }

    pub fn return_icons(&mut self, icons: Vec<MapCardIcon>) {
        self.icons = icons;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_map_keeps_its_slot_until_its_data_changes() {
        let mut slots = MapSlots::default();
        assert_eq!(slots.acquire(5, 1), (0, true));
        assert_eq!(slots.acquire(5, 1), (0, false));
        assert_eq!(slots.acquire(5, 2), (0, true));
        assert_eq!(slots.acquire(9, 1), (1, true));
    }

    #[test]
    fn the_least_recently_used_map_loses_its_slot() {
        let mut slots = MapSlots::default();
        for id in 0..i32::from(MAP_SLOTS) {
            assert_eq!(slots.acquire(id, 1), (id as u16, true));
        }
        slots.acquire(0, 1);
        assert_eq!(slots.acquire(100, 1), (1, true));
        assert_eq!(slots.acquire(0, 1), (0, false));
        assert_eq!(slots.acquire(1, 1), (2, true));
    }

    #[test]
    fn clearing_forgets_every_upload() {
        let mut slots = MapSlots::default();
        slots.acquire(3, 1);
        slots.clear();
        assert_eq!(slots.acquire(3, 1), (0, true));
    }
}
