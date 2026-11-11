use std::collections::HashSet;
use std::time::{Duration, Instant};

use glam::Vec3;
use mako_world::{SectionPos, World};

use crate::mesher::mesh_sections;
use crate::world_renderer::WorldRenderer;

const BATCH: usize = 8;
const WINDOW: usize = 96;

#[derive(Default)]
pub struct MeshQueue {
    pending: HashSet<SectionPos>,
    scratch: Vec<(f32, SectionPos)>,
    taken: Vec<SectionPos>,
}

fn distance_squared(eye: Vec3, pos: SectionPos) -> f32 {
    let center = Vec3::new(
        pos.x as f32 * 16.0 + 8.0,
        pos.y as f32 * 16.0 + 8.0,
        pos.z as f32 * 16.0 + 8.0,
    );
    (center - eye).length_squared()
}

impl MeshQueue {
    pub fn push(&mut self, positions: &[SectionPos]) {
        self.pending.extend(positions.iter().copied());
    }

    pub fn len(&self) -> usize {
        self.pending.len()
    }

    pub fn is_empty(&self) -> bool {
        self.pending.is_empty()
    }

    pub fn clear(&mut self) {
        self.pending.clear();
    }

    pub fn take_nearest(&mut self, eye: Vec3, count: usize, out: &mut Vec<SectionPos>) {
        self.scratch.clear();
        self.scratch
            .extend(self.pending.iter().map(|&p| (distance_squared(eye, p), p)));
        let count = count.min(self.scratch.len());
        if count == 0 {
            return;
        }
        if count < self.scratch.len() {
            self.scratch
                .select_nth_unstable_by(count - 1, |a, b| a.0.total_cmp(&b.0));
        }
        for &(_, pos) in &self.scratch[..count] {
            self.pending.remove(&pos);
            out.push(pos);
        }
    }

    pub fn pump(
        &mut self,
        world: &World,
        renderer: &mut WorldRenderer,
        eye: Vec3,
        budget: Duration,
    ) -> usize {
        if self.pending.is_empty() {
            return 0;
        }
        profiling::scope!("mesh queue");
        let start = Instant::now();
        let mut taken = std::mem::take(&mut self.taken);
        taken.clear();
        self.take_nearest(eye, WINDOW, &mut taken);
        taken.sort_by(|a, b| distance_squared(eye, *a).total_cmp(&distance_squared(eye, *b)));
        let mut done = 0;
        for batch in taken.chunks(BATCH) {
            for (pos, mesh) in mesh_sections(world, batch) {
                renderer.update_section(pos, mesh);
            }
            done += batch.len();
            if start.elapsed() >= budget {
                break;
            }
        }
        self.pending.extend(taken[done..].iter().copied());
        self.taken = taken;
        done
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pos(x: i32) -> SectionPos {
        SectionPos { x, y: 0, z: 0 }
    }

    #[test]
    fn nearest_sections_come_first_and_duplicates_collapse() {
        let mut queue = MeshQueue::default();
        queue.push(&[pos(9), pos(1), pos(5), pos(1), pos(-3)]);
        assert_eq!(queue.len(), 4);
        let mut out = Vec::new();
        queue.take_nearest(Vec3::new(0.0, 8.0, 8.0), 2, &mut out);
        out.sort_by_key(|p| p.x);
        assert_eq!(out, vec![pos(-3), pos(1)]);
        let mut rest = Vec::new();
        queue.take_nearest(Vec3::new(0.0, 8.0, 8.0), 10, &mut rest);
        rest.sort_by_key(|p| p.x);
        assert_eq!(rest, vec![pos(5), pos(9)]);
        assert!(queue.is_empty());
    }

    #[test]
    fn order_follows_the_given_eye() {
        let mut queue = MeshQueue::default();
        queue.push(&[pos(-50), pos(50)]);
        let mut out = Vec::new();
        queue.take_nearest(Vec3::new(800.0, 8.0, 8.0), 1, &mut out);
        assert_eq!(out, vec![pos(50)]);
    }
}
