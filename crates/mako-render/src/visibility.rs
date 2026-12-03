use glam::Vec3;

use crate::mesher::FACE_SLOTS;

pub const ALL_FACES: u8 = 0x7F;
const MARGIN: f32 = 1e-3;

pub const SLOT_ORDER: [usize; FACE_SLOTS] = [1, 4, 2, 0, 6, 5, 3];

pub const fn layout_position(slot: usize) -> usize {
    let mut at = 0;
    while at < FACE_SLOTS {
        if SLOT_ORDER[at] == slot {
            return at;
        }
        at += 1;
    }
    FACE_SLOTS
}

const fn bit(slot: usize) -> u8 {
    1 << layout_position(slot)
}

pub fn facing_mask(eye: Vec3, min: Vec3, max: Vec3) -> u8 {
    let mut mask = bit(6);
    if eye.y > min.y - MARGIN {
        mask |= bit(0);
    }
    if eye.y < max.y + MARGIN {
        mask |= bit(1);
    }
    if eye.z < max.z + MARGIN {
        mask |= bit(2);
    }
    if eye.z > min.z - MARGIN {
        mask |= bit(3);
    }
    if eye.x > min.x - MARGIN {
        mask |= bit(4);
    }
    if eye.x < max.x + MARGIN {
        mask |= bit(5);
    }
    mask
}

pub fn for_each_run(counts: &[u32; FACE_SLOTS], mask: u8, mut f: impl FnMut(u32, u32)) {
    let mut position = 0;
    let mut run_start = 0;
    let mut run_len = 0;
    for (face, &count) in counts.iter().enumerate() {
        if count == 0 {
            continue;
        }
        if mask >> face & 1 != 0 {
            if run_len == 0 {
                run_start = position;
            }
            run_len += count;
        } else if run_len > 0 {
            f(run_start, run_len);
            run_len = 0;
        }
        position += count;
    }
    if run_len > 0 {
        f(run_start, run_len);
    }
}

#[cfg(test)]
mod tests {
    use mako_world::{BlockState, Column, ColumnPos, SectionPos, World};

    use super::*;
    use crate::mesher::{Mesher, PASS_CUTOUT, PASS_OPAQUE, PASS_TRANSLUCENT};
    use crate::vertex::{FACE_CROSS, PackedVertex};

    fn runs(counts: [u32; FACE_SLOTS], mask: u8) -> Vec<(u32, u32)> {
        let mut out = Vec::new();
        for_each_run(&counts, mask, |s, l| out.push((s, l)));
        out
    }

    #[test]
    fn runs_merge_across_empty_faces_and_split_on_hidden_ones() {
        assert_eq!(runs([4, 0, 8, 0, 0, 0, 0], 0b101), vec![(0, 12)]);
        assert_eq!(runs([4, 4, 8, 0, 0, 0, 0], 0b101), vec![(0, 4), (8, 8)]);
        assert_eq!(runs([4, 4, 8, 0, 0, 0, 0], 0), vec![]);
        assert_eq!(runs([0, 0, 0, 0, 0, 0, 0], ALL_FACES), vec![]);
        assert_eq!(runs([4, 4, 8, 0, 0, 0, 4], ALL_FACES), vec![(0, 20)]);
    }

    #[test]
    fn layout_bits_match_the_gpu_cull_shader() {
        let bits: Vec<u8> = (0..FACE_SLOTS).map(bit).collect();
        assert_eq!(
            bits,
            vec![8, 1, 4, 64, 2, 32, 16],
            "cull.wgsl facing() uses these bits"
        );
        let mut seen = [false; FACE_SLOTS];
        for slot in SLOT_ORDER {
            seen[slot] = true;
        }
        assert!(seen.iter().all(|s| *s));
    }

    #[test]
    fn views_from_above_need_at_most_three_runs_and_mostly_one() {
        let min = Vec3::ZERO;
        let max = Vec3::splat(16.0);
        let counts = [4; FACE_SLOTS];
        let mut total = 0;
        for (x, z) in [(-50.0, -50.0), (-50.0, 70.0), (70.0, -50.0), (70.0, 70.0)] {
            let mask = facing_mask(Vec3::new(x, 90.0, z), min, max);
            let n = runs(counts, mask).len();
            assert!(n <= 3);
            total += n;
        }
        assert_eq!(total, 6);
        let mut old_order_total = 0;
        for (x, z) in [(-50.0, -50.0), (-50.0, 70.0), (70.0, -50.0), (70.0, 70.0)] {
            let eye = Vec3::new(x, 90.0, z);
            let shown = [
                eye.y > min.y,
                eye.y < max.y,
                eye.z < max.z,
                eye.z > min.z,
                eye.x > min.x,
                eye.x < max.x,
                true,
            ];
            let old_mask = shown
                .iter()
                .enumerate()
                .fold(0u8, |m, (i, s)| if *s { m | (1 << i) } else { m });
            old_order_total += runs(counts, old_mask).len();
        }
        assert_eq!(old_order_total, 13);
    }

    #[test]
    fn mask_follows_the_given_eye_not_any_player() {
        let min = Vec3::new(16.0, 32.0, 48.0);
        let max = min + Vec3::splat(16.0);
        let inside = facing_mask(min + Vec3::splat(8.0), min, max);
        assert_eq!(inside, ALL_FACES);
        let shown = |mask: u8, slot: usize| (mask >> layout_position(slot)) & 1 == 1;
        let above = facing_mask(Vec3::new(24.0, 500.0, 56.0), min, max);
        assert!(shown(above, 0) && !shown(above, 1));
        let far_west = facing_mask(Vec3::new(-900.0, 40.0, 56.0), min, max);
        assert!(!shown(far_west, 4) && shown(far_west, 5));
    }

    fn terrain_world() -> World {
        let mut w = World::new();
        for x in -1..=1 {
            for z in -1..=1 {
                w.insert_column(ColumnPos { x, z }, Column::empty());
            }
        }
        let stone = BlockState::new(1, 0);
        let water = BlockState::new(9, 0);
        for x in 0..16 {
            for z in 0..16 {
                let h = 3 + ((x * 7 + z * 3) % 5);
                for y in 0..h {
                    w.set_block(x, y, z, stone);
                }
                if h < 5 {
                    w.set_block(x, h, z, water);
                }
            }
        }
        w.set_block(5, 9, 5, stone);
        w.set_block(6, 9, 5, stone);
        w.set_block(9, 10, 9, BlockState::new(18, 0));
        w.set_block(10, 10, 9, BlockState::new(18, 0));
        w
    }

    fn front_facing(quad: &[PackedVertex], eye: Vec3) -> bool {
        let p = |i: usize| Vec3::from(quad[i].local_position());
        let normal = (p(1) - p(0)).cross(p(2) - p(0));
        normal.dot(eye - p(0)) > 0.0
    }

    #[test]
    fn drawn_ranges_contain_every_front_facing_quad() {
        let world = terrain_world();
        let pos = SectionPos { x: 0, y: 0, z: 0 };
        let mesh = Mesher::new().mesh_section(&world, pos);
        assert!(mesh.quad_count() > 50);
        let min = Vec3::ZERO;
        let max = Vec3::splat(16.0);
        let mut eyes = vec![
            Vec3::new(8.0, 200.0, 8.0),
            Vec3::new(-300.0, 6.0, 8.0),
            Vec3::new(8.0, -50.0, 400.0),
            Vec3::new(8.0, 8.0, 8.0),
            Vec3::new(16.0, 4.0, 0.0),
            Vec3::new(0.0, 0.0, 0.0),
        ];
        for i in 0..200 {
            let f = |k: i32| ((i * 7919 + k * 104729) % 1000) as f32 / 1000.0 * 120.0 - 52.0;
            eyes.push(Vec3::new(f(1), f(2), f(3)));
        }
        for eye in eyes {
            let mask = facing_mask(eye, min, max);
            for pass in [PASS_OPAQUE, PASS_CUTOUT, PASS_TRANSLUCENT] {
                let counts = mesh.face_counts[pass];
                let pass_start: usize = mesh.counts[..pass].iter().sum::<u32>() as usize;
                let mut drawn = vec![false; mesh.vertices.len()];
                for_each_run(&counts, mask, |s, l| {
                    for v in 0..l as usize {
                        drawn[pass_start + s as usize + v] = true;
                    }
                });
                let end = pass_start + mesh.counts[pass] as usize;
                for q in (pass_start..end).step_by(4) {
                    if front_facing(&mesh.vertices[q..q + 4], eye) {
                        assert!(drawn[q], "eye {eye:?} pass {pass} quad {q}");
                    }
                }
            }
        }
    }

    #[test]
    fn faces_are_sorted_by_direction_within_each_pass() {
        let world = terrain_world();
        let mesh = Mesher::new().mesh_section(&world, SectionPos { x: 0, y: 0, z: 0 });
        for pass in 0..3 {
            let start: usize = mesh.counts[..pass].iter().sum::<u32>() as usize;
            let mut at = start;
            for (position, &slot) in SLOT_ORDER.iter().enumerate() {
                let n = mesh.face_counts[pass][position] as usize;
                // The cross slot is always drawn and also holds faces that must show from both
                // sides (shared leaf faces, uneven liquid tops), so any direction may be there.
                if slot != FACE_CROSS as usize {
                    for v in &mesh.vertices[at..at + n] {
                        assert_eq!(v.unpack().face as usize, slot);
                    }
                }
                at += n;
            }
            assert_eq!(at, start + mesh.counts[pass] as usize);
        }
    }
}
