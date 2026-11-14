use glam::{Mat3, Vec3};

use crate::entities::{ARMOUR_TOP, EntityMesh, GUI_TOP, Layer, sheet_uv};
use crate::player_model::entity_shade;
use crate::ui::Color;

pub const ARROW_ORIGIN: (u32, u32) = (768, ARMOUR_TOP);
pub const BOBBER_ORIGIN: (u32, u32) = (800, ARMOUR_TOP);
pub const BOBBER_CELL: (u32, u32) = (8, 16);
pub const BOBBER_SIZE: u32 = 8;

const ARROW_UNIT: f32 = 0.05625;
const ARROW_TAIL: f32 = -12.0;
const ARROW_TIP: f32 = 4.0;
const ARROW_FLETCHING: f32 = -11.0;
const ARROW_HALF_WIDTH: f32 = 2.0;
const ARROW_SHAFT_UV: [f32; 4] = [0.0, 0.0, 16.0, 5.0];
const ARROW_END_UV: [f32; 4] = [0.0, 5.0, 5.0, 10.0];
const SPRITE_HALF_WIDTH: f32 = 0.25;
const SPRITE_BOTTOM: f32 = -0.125;
const SPRITE_TOP: f32 = 0.375;
const BOBBER_HALF: f32 = 0.25;
const ICON: f32 = 16.0;
const LINE_SEGMENTS: u32 = 16;
const LINE_HALF_WIDTH: f32 = 0.0075;
const LINE_SAG_LIFT: f32 = 0.25;
const LINE_COLOR: Color = [0.0, 0.0, 0.0, 1.0];

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ArrowInstance {
    pub position: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    pub shake: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpriteLayer {
    pub icon: [f32; 2],
    pub color: Color,
}

pub fn arrow_direction(yaw: f32, pitch: f32) -> Vec3 {
    let (sin_yaw, cos_yaw) = yaw.to_radians().sin_cos();
    let (sin_pitch, cos_pitch) = pitch.to_radians().sin_cos();
    Vec3::new(sin_yaw * cos_pitch, sin_pitch, cos_yaw * cos_pitch)
}

fn rect_uv(origin: (u32, u32), [u0, v0, u1, v1]: [f32; 4]) -> [[f32; 2]; 4] {
    [
        sheet_uv(origin, u0, v0),
        sheet_uv(origin, u1, v0),
        sheet_uv(origin, u1, v1),
        sheet_uv(origin, u0, v1),
    ]
}

impl EntityMesh {
    fn two_sided(&mut self, corners: [Vec3; 4], uv: [[f32; 2]; 4], base: Color, textured: bool) {
        let normal = (corners[1] - corners[0])
            .cross(corners[3] - corners[0])
            .normalize_or_zero();
        let extra = [if textured { 1.0 } else { 0.0 }, 0.0];
        for (corners, uv, normal) in [
            (corners, uv, normal),
            (
                [corners[1], corners[0], corners[3], corners[2]],
                [uv[1], uv[0], uv[3], uv[2]],
                -normal,
            ),
        ] {
            let shade = if textured {
                entity_shade(Mat3::IDENTITY * normal)
            } else {
                1.0
            };
            let color = [base[0] * shade, base[1] * shade, base[2] * shade, base[3]];
            self.quad(Layer::Model, corners, uv, color, extra);
        }
    }

    pub fn arrow(&mut self, arrow: &ArrowInstance) {
        let pitch = arrow.pitch + -(arrow.shake * 3.0).sin() * arrow.shake;
        let forward = arrow_direction(arrow.yaw, pitch);
        let (sin_yaw, cos_yaw) = arrow.yaw.to_radians().sin_cos();
        let side = Vec3::new(cos_yaw, 0.0, -sin_yaw);
        let up = side.cross(forward).normalize_or_zero();
        let planes = [
            (up + side).normalize_or_zero(),
            (up - side).normalize_or_zero(),
        ];
        let at = |along: f32, across: Vec3, offset: f32| {
            arrow.position + (forward * along + across * offset) * ARROW_UNIT
        };
        let w = ARROW_HALF_WIDTH;
        let shaft = rect_uv(ARROW_ORIGIN, ARROW_SHAFT_UV);
        for across in planes {
            self.two_sided(
                [
                    at(ARROW_TAIL, across, -w),
                    at(ARROW_TIP, across, -w),
                    at(ARROW_TIP, across, w),
                    at(ARROW_TAIL, across, w),
                ],
                shaft,
                [1.0; 4],
                true,
            );
        }
        let [a, b] = planes;
        let end =
            |x: f32, y: f32| at(ARROW_FLETCHING, Vec3::ZERO, 0.0) + (a * x + b * y) * ARROW_UNIT;
        self.two_sided(
            [end(-w, -w), end(w, -w), end(w, w), end(-w, w)],
            rect_uv(ARROW_ORIGIN, ARROW_END_UV),
            [1.0; 4],
            true,
        );
    }

    pub fn thrown_item(
        &mut self,
        position: Vec3,
        right: Vec3,
        up: Vec3,
        layers: impl IntoIterator<Item = SpriteLayer>,
    ) {
        let at = |x: f32, y: f32| position + right * x + up * y;
        let (x0, x1) = (-SPRITE_HALF_WIDTH, SPRITE_HALF_WIDTH);
        let corners = [
            at(x0, SPRITE_TOP),
            at(x1, SPRITE_TOP),
            at(x1, SPRITE_BOTTOM),
            at(x0, SPRITE_BOTTOM),
        ];
        for layer in layers {
            let [u, v] = layer.icon;
            let uv = rect_uv((0, GUI_TOP), [u, v, u + ICON, v + ICON]);
            self.quad(Layer::Model, corners, uv, layer.color, [1.0, 0.0]);
        }
    }

    pub fn bobber(&mut self, position: Vec3, right: Vec3, up: Vec3) {
        let at = |x: f32, y: f32| position + right * x + up * y;
        let h = BOBBER_HALF;
        let size = BOBBER_SIZE as f32;
        self.quad(
            Layer::Model,
            [at(-h, h), at(h, h), at(h, -h), at(-h, -h)],
            rect_uv(BOBBER_ORIGIN, [0.0, 0.0, size, size]),
            [1.0; 4],
            [1.0, 0.0],
        );
    }

    pub fn fishing_line(&mut self, bobber: Vec3, hand: Vec3, eye: Vec3) {
        let span = hand - bobber;
        let point = |i: u32| {
            let t = i as f32 / LINE_SEGMENTS as f32;
            bobber
                + Vec3::new(
                    span.x * t,
                    span.y * (t * t + t) * 0.5 + LINE_SAG_LIFT,
                    span.z * t,
                )
        };
        for i in 0..LINE_SEGMENTS {
            let (a, b) = (point(i), point(i + 1));
            let side = (b - a).cross(a - eye).normalize_or_zero() * LINE_HALF_WIDTH;
            self.two_sided(
                [a - side, b - side, b + side, a + side],
                [[0.0; 2]; 4],
                LINE_COLOR,
                false,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::entities::{SHEET_HEIGHT, SHEET_WIDTH};

    fn texel(uv: [f32; 2]) -> (f32, f32) {
        (uv[0] * SHEET_WIDTH as f32, uv[1] * SHEET_HEIGHT as f32)
    }

    #[test]
    fn arrow_direction_follows_motion_angles() {
        assert!(arrow_direction(0.0, 0.0).distance(Vec3::Z) < 1e-6);
        assert!(arrow_direction(90.0, 0.0).distance(Vec3::X) < 1e-6);
        assert!(arrow_direction(0.0, 90.0).distance(Vec3::Y) < 1e-6);
    }

    #[test]
    fn an_arrow_is_two_crossed_planes_and_an_end_cap_from_its_texture() {
        let mut mesh = EntityMesh::default();
        let position = Vec3::new(10.0, 64.0, -3.0);
        mesh.arrow(&ArrowInstance {
            position,
            yaw: 90.0,
            pitch: 0.0,
            shake: 0.0,
        });
        assert_eq!(mesh.quad_count(), 6);
        let vertices = mesh.model_vertices();
        let xs: Vec<f32> = vertices.iter().map(|v| v.0[0] - position.x).collect();
        let tip = xs.iter().copied().fold(f32::MIN, f32::max);
        let tail = xs.iter().copied().fold(f32::MAX, f32::min);
        assert!((tip - 4.0 * ARROW_UNIT).abs() < 1e-4, "{tip}");
        assert!((tail + 12.0 * ARROW_UNIT).abs() < 1e-4, "{tail}");
        for (_, uv) in &vertices {
            let (x, y) = texel(*uv);
            assert!((768.0..=784.0).contains(&x), "{x}");
            assert!(
                (ARMOUR_TOP as f32..=ARMOUR_TOP as f32 + 10.0).contains(&y),
                "{y}"
            );
        }
    }

    #[test]
    fn a_shaking_arrow_wobbles_its_pitch() {
        let tip = |shake: f32| {
            let mut mesh = EntityMesh::default();
            mesh.arrow(&ArrowInstance {
                position: Vec3::ZERO,
                yaw: 0.0,
                pitch: 0.0,
                shake,
            });
            mesh.model_vertices()
                .iter()
                .map(|v| v.0[1])
                .fold(f32::MIN, f32::max)
        };
        assert!((tip(0.0) - tip(6.5)).abs() > 1e-3);
    }

    #[test]
    fn thrown_items_face_the_camera_with_one_quad_per_layer() {
        let mut mesh = EntityMesh::default();
        let layers = [
            SpriteLayer {
                icon: [32.0, 48.0],
                color: [1.0; 4],
            },
            SpriteLayer {
                icon: [48.0, 48.0],
                color: [1.0, 0.0, 0.0, 1.0],
            },
        ];
        mesh.thrown_item(Vec3::new(0.0, 70.0, 0.0), Vec3::X, Vec3::Y, layers);
        assert_eq!(mesh.quad_count(), 2);
        let vertices = mesh.model_vertices();
        let ys: Vec<f32> = vertices.iter().map(|v| v.0[1]).collect();
        assert!(ys.iter().all(|y| (69.875..=70.375).contains(y)));
        assert!(vertices.iter().all(|v| v.0[2] == 0.0));
        let (u, v) = texel(vertices[0].1);
        assert_eq!((u, v), (32.0, GUI_TOP as f32 + 48.0));
    }

    #[test]
    fn the_bobber_uses_its_particle_cell_and_the_line_sags() {
        let mut mesh = EntityMesh::default();
        mesh.bobber(Vec3::ZERO, Vec3::X, Vec3::Y);
        let vertices = mesh.model_vertices();
        assert_eq!(texel(vertices[0].1), (800.0, ARMOUR_TOP as f32));
        assert_eq!(texel(vertices[2].1), (808.0, ARMOUR_TOP as f32 + 8.0));
        mesh.clear();
        let hand = Vec3::new(8.0, 4.0, 0.0);
        mesh.fishing_line(Vec3::ZERO, hand, Vec3::new(4.0, 2.0, -10.0));
        assert_eq!(mesh.quad_count(), 2 * LINE_SEGMENTS as usize);
        let vertices = mesh.model_vertices();
        let middle = vertices
            .iter()
            .filter(|v| (v.0[0] - 4.0).abs() < 0.3)
            .map(|v| v.0[1])
            .fold(f32::MIN, f32::max);
        assert!(
            middle < 2.0,
            "the line hangs below the straight path: {middle}"
        );
        let lowest = vertices.iter().map(|v| v.0[1]).fold(f32::MAX, f32::min);
        assert!((lowest - LINE_SAG_LIFT).abs() < 0.05, "{lowest}");
    }
}
