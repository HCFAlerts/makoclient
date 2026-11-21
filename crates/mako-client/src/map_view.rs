use mako_render::{MAP_PIXELS, MAP_SLOTS, MapCardIcon};
use mako_world::MapData;

pub const ITEM_FILLED_MAP: u16 = 358;

#[derive(Debug, Clone, Copy)]
struct Entry {
    id: i32,
    revision: u32,
    used: u64,
    frame: u64,
}

#[derive(Debug)]
pub struct MapSlots {
    entries: [Option<Entry>; MAP_SLOTS as usize],
    clock: u64,
    frame: u64,
    pixels: Vec<u8>,
    icons: Vec<MapCardIcon>,
}

impl Default for MapSlots {
    fn default() -> Self {
        Self {
            entries: std::array::from_fn(|_| None),
            clock: 0,
            frame: 0,
            pixels: Vec::new(),
            icons: Vec::new(),
        }
    }
}

impl MapSlots {
    pub fn clear(&mut self) {
        self.entries = [None; MAP_SLOTS as usize];
    }

    pub fn begin_frame(&mut self) {
        self.frame += 1;
    }

    pub fn acquire(&mut self, id: i32, revision: u32, spare: usize) -> Option<(u16, bool)> {
        self.clock += 1;
        let (clock, frame) = (self.clock, self.frame);
        if let Some(index) = self
            .entries
            .iter()
            .position(|entry| entry.is_some_and(|entry| entry.id == id))
            && let Some(entry) = self.entries[index].as_mut()
        {
            let stale = entry.revision != revision;
            *entry = Entry {
                id,
                revision,
                used: clock,
                frame,
            };
            return Some((index as u16, stale));
        }
        let pinned = self
            .entries
            .iter()
            .filter(|entry| entry.is_some_and(|entry| entry.frame == frame))
            .count();
        if pinned + spare >= self.entries.len() {
            return None;
        }
        let index = self.entries.iter().position(Option::is_none).or_else(|| {
            self.entries
                .iter()
                .enumerate()
                .filter_map(|(index, entry)| entry.map(|entry| (index, entry)))
                .filter(|(_, entry)| entry.frame != frame)
                .min_by_key(|(_, entry)| entry.used)
                .map(|(index, _)| index)
        })?;
        self.entries[index] = Some(Entry {
            id,
            revision,
            used: clock,
            frame,
        });
        Some((index as u16, true))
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
        slots.begin_frame();
        assert_eq!(slots.acquire(5, 1, 0), Some((0, true)));
        assert_eq!(slots.acquire(5, 1, 0), Some((0, false)));
        assert_eq!(slots.acquire(5, 2, 0), Some((0, true)));
        assert_eq!(slots.acquire(9, 1, 0), Some((1, true)));
    }

    #[test]
    fn the_least_recently_used_map_from_an_earlier_frame_loses_its_slot() {
        let mut slots = MapSlots::default();
        slots.begin_frame();
        for id in 0..i32::from(MAP_SLOTS) {
            assert_eq!(slots.acquire(id, 1, 0), Some((id as u16, true)));
        }
        slots.begin_frame();
        slots.acquire(0, 1, 0);
        assert_eq!(slots.acquire(i32::from(MAP_SLOTS), 1, 0), Some((1, true)));
        assert_eq!(slots.acquire(0, 1, 0), Some((0, false)));
        assert_eq!(slots.acquire(1, 1, 0), Some((2, true)));
    }

    #[test]
    fn a_slot_used_in_this_frame_is_never_taken_by_another_map() {
        let mut slots = MapSlots::default();
        slots.begin_frame();
        let n = i32::from(MAP_SLOTS);
        let first: Vec<_> = (0..=n).map(|id| slots.acquire(id, 1, 0)).collect();
        assert!(first[..n as usize].iter().all(Option::is_some));
        assert_eq!(first[n as usize], None);
        slots.begin_frame();
        let second: Vec<_> = (0..=n).map(|id| slots.acquire(id, 1, 0)).collect();
        assert_eq!(
            second[..n as usize],
            first[..n as usize]
                .iter()
                .map(|s| s.map(|(slot, _)| (slot, false)))
                .collect::<Vec<_>>()[..]
        );
        assert_eq!(second[n as usize], None);
    }

    #[test]
    fn spare_slots_stay_free_for_the_held_map() {
        let mut slots = MapSlots::default();
        slots.begin_frame();
        let n = i32::from(MAP_SLOTS);
        for id in 0..n - 1 {
            assert!(slots.acquire(id, 1, 1).is_some());
        }
        assert_eq!(slots.acquire(n - 1, 1, 1), None);
        assert_eq!(slots.acquire(1000, 1, 0), Some(((n - 1) as u16, true)));
    }

    #[test]
    fn clearing_forgets_every_upload() {
        let mut slots = MapSlots::default();
        slots.begin_frame();
        slots.acquire(3, 1, 0);
        slots.clear();
        assert_eq!(slots.acquire(3, 1, 0), Some((0, true)));
    }
}
