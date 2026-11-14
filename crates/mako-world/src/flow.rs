use crate::BlockState;
use crate::blocks::{RenderKind, render_tables};

const SIDES: [(i32, i32); 4] = [(0, -1), (1, 0), (0, 1), (-1, 0)];
const FALL_BIT: u8 = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Material {
    Water,
    Lava,
}

fn material(state: BlockState) -> Option<Material> {
    match state.id() {
        8 | 9 => Some(Material::Water),
        10 | 11 => Some(Material::Lava),
        _ => None,
    }
}

fn level(state: BlockState, wanted: Material) -> Option<i32> {
    if material(state)? != wanted {
        return None;
    }
    let meta = state.meta();
    Some(i32::from(if meta >= FALL_BIT { 0 } else { meta }))
}

fn blocks_movement(state: BlockState) -> bool {
    let id = state.id();
    if matches!(id, 0 | 8..=11) {
        return false;
    }
    let info = render_tables().state(state);
    if info.occludes {
        return true;
    }
    match info.kind {
        RenderKind::Air | RenderKind::Cross => false,
        RenderKind::Cutout | RenderKind::Translucent | RenderKind::Solid => true,
        RenderKind::Unsupported => !matches!(
            id,
            27 | 28
                | 50
                | 51
                | 55
                | 65
                | 66
                | 69
                | 70
                | 72
                | 75
                | 76
                | 77
                | 78
                | 90
                | 106
                | 111
                | 119
                | 131
                | 132
                | 143
                | 147
                | 148
                | 157
        ),
    }
}

pub fn flow_vector<F: Fn(i32, i32, i32) -> BlockState>(at: F) -> (i32, i32) {
    let own = at(0, 0, 0);
    let Some(wanted) = material(own) else {
        return (0, 0);
    };
    let own_level = level(own, wanted).unwrap_or(0);
    let (mut x, mut z) = (0, 0);
    for (dx, dz) in SIDES {
        let side = at(dx, 0, dz);
        let diff = match level(side, wanted) {
            Some(l) => l - own_level,
            None if !blocks_movement(side) => match level(at(dx, -1, dz), wanted) {
                Some(l) => l - (own_level - 8),
                None => continue,
            },
            None => continue,
        };
        x += dx * diff;
        z += dz * diff;
    }
    (x, z)
}

pub fn flow_angle(vector: (i32, i32)) -> f32 {
    (vector.1 as f32).atan2(vector.0 as f32) - std::f32::consts::FRAC_PI_2
}

#[cfg(test)]
mod tests {
    use super::*;

    const STONE: BlockState = BlockState::new(1, 0);

    fn grid(
        blocks: &[((i32, i32, i32), BlockState)],
    ) -> impl Fn(i32, i32, i32) -> BlockState + use<> {
        let blocks = blocks.to_vec();
        move |x, y, z| {
            blocks
                .iter()
                .find(|(p, _)| *p == (x, y, z))
                .map_or(BlockState::AIR, |(_, s)| *s)
        }
    }

    #[test]
    fn lone_and_level_water_does_not_flow() {
        let source = BlockState::new(9, 0);
        assert_eq!(flow_vector(grid(&[((0, 0, 0), source)])), (0, 0));
        let level = grid(&[
            ((0, 0, 0), BlockState::new(8, 3)),
            ((1, 0, 0), BlockState::new(8, 3)),
            ((-1, 0, 0), BlockState::new(8, 3)),
        ]);
        assert_eq!(flow_vector(level), (0, 0));
    }

    #[test]
    fn water_flows_towards_the_lower_neighbour() {
        let at = grid(&[
            ((0, 0, 0), BlockState::new(9, 0)),
            ((1, 0, 0), BlockState::new(8, 3)),
        ]);
        assert_eq!(flow_vector(at), (3, 0));
        let at = grid(&[
            ((0, 0, 0), BlockState::new(8, 2)),
            ((0, 0, -1), BlockState::new(8, 5)),
            ((0, 0, 1), BlockState::new(9, 0)),
        ]);
        assert_eq!(flow_vector(at), (0, -3 - 2));
    }

    #[test]
    fn water_flows_towards_an_open_drop() {
        let at = grid(&[
            ((0, 0, 0), BlockState::new(9, 0)),
            ((-1, -1, 0), BlockState::new(8, 1)),
        ]);
        assert_eq!(flow_vector(at), (-9, 0));
        let walled = grid(&[
            ((0, 0, 0), BlockState::new(9, 0)),
            ((-1, 0, 0), STONE),
            ((-1, -1, 0), BlockState::new(8, 1)),
        ]);
        assert_eq!(flow_vector(walled), (0, 0));
    }

    #[test]
    fn falling_water_counts_as_level_zero_and_lava_ignores_water() {
        let at = grid(&[
            ((0, 0, 0), BlockState::new(8, 8)),
            ((0, 0, 1), BlockState::new(8, 4)),
        ]);
        assert_eq!(flow_vector(at), (0, 4));
        let mixed = grid(&[
            ((0, 0, 0), BlockState::new(10, 0)),
            ((1, 0, 0), BlockState::new(8, 4)),
        ]);
        assert_eq!(flow_vector(mixed), (0, 0));
        assert_eq!(flow_vector(grid(&[((0, 0, 0), STONE)])), (0, 0));
    }

    #[test]
    fn angle_turns_the_texture_with_the_flow() {
        assert!((flow_angle((0, 1))).abs() < 1e-6);
        assert!((flow_angle((1, 0)) + std::f32::consts::FRAC_PI_2).abs() < 1e-6);
    }
}
