//! The sections waiting for a new mesh, kept nearest-first around the
//! camera's chunk without sorting or allocating every frame.

use mako_world::SectionPos;
use rustc_hash::FxHashSet;

/// Rings past this distance share the last bucket; their order is not worth
/// keeping when the camera is that far from them.
const MAX_RING: usize = 64;

#[derive(Default)]
pub struct DirtyQueue {
    members: FxHashSet<SectionPos>,
    /// `rings[d]` holds the members whose column is `d` columns from
    /// `center` (Chebyshev distance, capped at `MAX_RING`).
    rings: Vec<Vec<SectionPos>>,
    center: (i32, i32),
    /// No ring below this index holds a member.
    first: usize,
    scratch: Vec<SectionPos>,
}

fn ring(center: (i32, i32), pos: SectionPos) -> usize {
    let d = (pos.x - center.0)
        .unsigned_abs()
        .max((pos.z - center.1).unsigned_abs());
    (d as usize).min(MAX_RING)
}

impl DirtyQueue {
    pub fn is_empty(&self) -> bool {
        self.members.is_empty()
    }

    #[cfg(test)]
    pub fn len(&self) -> usize {
        self.members.len()
    }

    pub fn insert(&mut self, pos: SectionPos) {
        if !self.members.insert(pos) {
            return;
        }
        self.push(pos);
    }

    fn push(&mut self, pos: SectionPos) {
        let d = ring(self.center, pos);
        if self.rings.len() <= d {
            self.rings.resize_with(d + 1, Vec::new);
        }
        self.rings[d].push(pos);
        self.first = self.first.min(d);
    }

    pub fn clear(&mut self) {
        self.members.clear();
        for ring in &mut self.rings {
            ring.clear();
        }
        self.first = 0;
    }

    pub fn retain(&mut self, mut keep: impl FnMut(&SectionPos) -> bool) {
        self.members.retain(|pos| keep(pos));
        for ring in &mut self.rings {
            ring.retain(|pos| keep(pos));
        }
    }

    /// Moves the queue's center; members are rebucketed only when the
    /// camera enters another chunk column.
    pub fn set_center(&mut self, center: (i32, i32)) {
        if center == self.center {
            return;
        }
        self.center = center;
        let mut moved = std::mem::take(&mut self.scratch);
        for ring in &mut self.rings {
            moved.append(ring);
        }
        self.first = self.rings.len();
        for pos in moved.drain(..) {
            self.push(pos);
        }
        self.scratch = moved;
    }

    /// The member nearest to the center, removed from the queue.
    pub fn pop(&mut self) -> Option<SectionPos> {
        while let Some(ring) = self.rings.get_mut(self.first) {
            if let Some(pos) = ring.pop() {
                self.members.remove(&pos);
                return Some(pos);
            }
            self.first += 1;
        }
        self.first = 0;
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pos(x: i32, y: i32, z: i32) -> SectionPos {
        SectionPos { x, y, z }
    }

    fn drain(queue: &mut DirtyQueue) -> Vec<SectionPos> {
        std::iter::from_fn(|| queue.pop()).collect()
    }

    fn distance(center: (i32, i32), p: SectionPos) -> i32 {
        (p.x - center.0).abs().max((p.z - center.1).abs())
    }

    #[test]
    fn pops_nearest_columns_first_and_each_member_once() {
        let mut queue = DirtyQueue::default();
        queue.set_center((0, 0));
        for p in [pos(5, 0, 0), pos(0, 3, 0), pos(-2, 1, 1), pos(1, 0, -1)] {
            queue.insert(p);
        }
        queue.insert(pos(5, 0, 0));
        assert_eq!(queue.len(), 4);
        let order = drain(&mut queue);
        assert_eq!(order.len(), 4);
        let distances: Vec<i32> = order.iter().map(|p| distance((0, 0), *p)).collect();
        assert_eq!(distances, vec![0, 1, 2, 5]);
        assert!(queue.is_empty());
        assert_eq!(queue.pop(), None);
    }

    #[test]
    fn moving_the_center_reorders_the_members() {
        let mut queue = DirtyQueue::default();
        for x in -10..=10 {
            queue.insert(pos(x, 0, 0));
        }
        queue.set_center((10, 0));
        let order = drain(&mut queue);
        let xs: Vec<i32> = order.iter().map(|p| p.x).collect();
        assert_eq!(xs, (-10..=10).rev().collect::<Vec<_>>());
    }

    #[test]
    fn popping_part_way_then_inserting_nearer_sections_serves_them_next() {
        let mut queue = DirtyQueue::default();
        queue.insert(pos(3, 0, 0));
        queue.insert(pos(4, 0, 0));
        assert_eq!(queue.pop(), Some(pos(3, 0, 0)));
        queue.insert(pos(0, 0, 0));
        assert_eq!(queue.pop(), Some(pos(0, 0, 0)));
        assert_eq!(queue.pop(), Some(pos(4, 0, 0)));
        assert_eq!(queue.pop(), None);
    }

    #[test]
    fn far_sections_share_the_last_ring_and_still_pop() {
        let mut queue = DirtyQueue::default();
        queue.insert(pos(1000, 0, 0));
        queue.insert(pos(-5000, 2, 7));
        queue.insert(pos(2, 0, 0));
        assert_eq!(queue.pop(), Some(pos(2, 0, 0)));
        let mut rest = drain(&mut queue);
        rest.sort_by_key(|p| p.x);
        assert_eq!(rest, vec![pos(-5000, 2, 7), pos(1000, 0, 0)]);
    }

    #[test]
    fn retain_and_clear_drop_members_everywhere() {
        let mut queue = DirtyQueue::default();
        for x in 0..4 {
            for y in 0..3 {
                queue.insert(pos(x, y, 0));
            }
        }
        queue.retain(|p| p.x != 1);
        assert_eq!(queue.len(), 9);
        let order = drain(&mut queue);
        assert!(order.iter().all(|p| p.x != 1));
        assert_eq!(order.len(), 9);
        queue.insert(pos(0, 0, 0));
        queue.clear();
        assert!(queue.is_empty());
        assert_eq!(queue.pop(), None);
        queue.insert(pos(0, 0, 0));
        assert_eq!(queue.pop(), Some(pos(0, 0, 0)));
    }

    #[test]
    fn a_popped_section_can_be_queued_again() {
        let mut queue = DirtyQueue::default();
        queue.insert(pos(0, 0, 0));
        assert_eq!(queue.pop(), Some(pos(0, 0, 0)));
        queue.insert(pos(0, 0, 0));
        assert_eq!(queue.pop(), Some(pos(0, 0, 0)));
        assert_eq!(queue.pop(), None);
    }
}
