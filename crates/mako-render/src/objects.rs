use std::f32::consts::PI;

use glam::{Mat3, Mat4, Vec3};
use mako_assets::MobTexture;

use crate::entities::{Armour, EntityMesh, HeldItem, Layer, sheet_uv};
use crate::mob_model::{cube_box, texture_origin};
use crate::mob_parts::{ARMOR_STAND, BOAT, MINECART, Part};
use crate::player_model::{
    ARMOUR_SLOTS, Joint, PlayerPose, display_matrix, hand_matrix, root_matrix,
};
use mako_world::SkinModel;

const HURT_TINT: f32 = 0.3;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PaintingArt {
    pub width: u32,
    pub height: u32,
    pub x: u32,
    pub y: u32,
}

const fn art(width: u32, height: u32, x: u32, y: u32) -> PaintingArt {
    PaintingArt {
        width,
        height,
        x,
        y,
    }
}

pub const PAINTING_ART: [PaintingArt; 26] = [
    art(16, 16, 0, 0),
    art(16, 16, 16, 0),
    art(16, 16, 32, 0),
    art(16, 16, 48, 0),
    art(16, 16, 64, 0),
    art(16, 16, 80, 0),
    art(16, 16, 96, 0),
    art(32, 16, 0, 32),
    art(32, 16, 32, 32),
    art(32, 16, 64, 32),
    art(32, 16, 96, 32),
    art(32, 16, 128, 32),
    art(16, 32, 0, 64),
    art(16, 32, 16, 64),
    art(32, 32, 0, 128),
    art(32, 32, 32, 128),
    art(32, 32, 64, 128),
    art(32, 32, 96, 128),
    art(32, 32, 128, 128),
    art(32, 32, 160, 128),
    art(64, 32, 0, 96),
    art(64, 64, 0, 192),
    art(64, 64, 64, 192),
    art(64, 64, 128, 192),
    art(64, 48, 192, 64),
    art(64, 48, 192, 112),
];

const PAINTING_BACK: (f32, f32) = (200.0, 8.0);
const PAINTING_HALF_DEPTH: f32 = 1.0 / 32.0;
const HANGING_OFFSET: f32 = 0.46875;
const FRAME_BAR: f32 = 1.0 / 16.0;
const FRAME_SIZE: f32 = 0.75;

pub fn facing(direction: u8) -> Vec3 {
    match direction & 3 {
        0 => Vec3::Z,
        1 => Vec3::NEG_X,
        2 => Vec3::NEG_Z,
        _ => Vec3::X,
    }
}

pub fn xp_icon(count: i16) -> u8 {
    match count {
        2477.. => 10,
        1237..=2476 => 9,
        617..=1236 => 8,
        307..=616 => 7,
        149..=306 => 6,
        73..=148 => 5,
        37..=72 => 4,
        17..=36 => 3,
        7..=16 => 2,
        3..=6 => 1,
        _ => 0,
    }
}

pub fn stack_copies(count: u8) -> usize {
    match count {
        0..=1 => 1,
        2..=5 => 2,
        6..=20 => 3,
        21..=40 => 4,
        _ => 5,
    }
}

pub fn tnt_swell(fuse: f32) -> f32 {
    let f = (1.0 - (fuse + 1.0) / 100.0).clamp(0.0, 1.0);
    1.0 + f * f * f * f * 0.3
}

pub fn tnt_flash(fuse: f32) -> f32 {
    if (fuse / 5.0).floor() as i32 % 2 != 0 {
        return 0.0;
    }
    ((1.0 - (fuse + 1.0) / 100.0) * 0.8).clamp(0.0, 1.0)
}

pub fn painting_center(block: Vec3, art: &PaintingArt, direction: u8) -> Vec3 {
    let f = facing(direction);
    let r = (-f).cross(Vec3::Y);
    let lateral = if art.width.is_multiple_of(32) {
        0.5
    } else {
        0.0
    };
    let lift = if art.height.is_multiple_of(32) {
        0.5
    } else {
        0.0
    };
    block + Vec3::splat(0.5) - f * HANGING_OFFSET + r * lateral + Vec3::Y * lift
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StandInstance {
    pub position: Vec3,
    pub yaw: f32,
    pub pose: [[f32; 3]; 6],
    pub small: bool,
    pub arms: bool,
    pub base: bool,
    pub armour: [Option<Armour>; ARMOUR_SLOTS],
    pub hurt: bool,
}

fn radians(angles: [f32; 3]) -> Vec3 {
    Vec3::from(angles) * (PI / 180.0)
}

impl EntityMesh {
    #[allow(clippy::too_many_arguments)]
    fn front_quad(
        &mut self,
        center: Vec3,
        r: Vec3,
        u: Vec3,
        half: (f32, f32),
        origin: (u32, u32),
        rect: [f32; 4],
        color: [f32; 4],
        extra: [f32; 2],
    ) {
        let (hr, hu) = (r * half.0, u * half.1);
        let corners = [
            center + hr - hu,
            center - hr - hu,
            center - hr + hu,
            center + hr + hu,
        ];
        let [u0, v0, u1, v1] = rect;
        let uv = [
            sheet_uv(origin, u1, v1),
            sheet_uv(origin, u0, v1),
            sheet_uv(origin, u0, v0),
            sheet_uv(origin, u1, v0),
        ];
        self.quad(Layer::Model, corners, uv, color, extra);
    }

    #[allow(clippy::too_many_arguments)]
    fn oriented_box(
        &mut self,
        center: Vec3,
        r: Vec3,
        u: Vec3,
        f: Vec3,
        half: Vec3,
        origin: (u32, u32),
        spot: (f32, f32),
        color: [f32; 4],
        extra: [f32; 2],
    ) {
        let rect = [spot.0, spot.1, spot.0 + 1.0, spot.1 + 1.0];
        let lamp = self.lamp_rgb();
        let tint = |shade: f32| {
            [
                color[0] * shade * lamp[0],
                color[1] * shade * lamp[1],
                color[2] * shade * lamp[2],
                color[3],
            ]
        };
        self.front_quad(
            center + f * half.z,
            r,
            u,
            (half.x, half.y),
            origin,
            rect,
            tint(0.8),
            extra,
        );
        self.front_quad(
            center - f * half.z,
            -r,
            u,
            (half.x, half.y),
            origin,
            rect,
            tint(0.8),
            extra,
        );
        self.front_quad(
            center + r * half.x,
            -f,
            u,
            (half.z, half.y),
            origin,
            rect,
            tint(0.6),
            extra,
        );
        self.front_quad(
            center - r * half.x,
            f,
            u,
            (half.z, half.y),
            origin,
            rect,
            tint(0.6),
            extra,
        );
        self.front_quad(
            center + u * half.y,
            r,
            -f,
            (half.x, half.z),
            origin,
            rect,
            tint(1.0),
            extra,
        );
        self.front_quad(
            center - u * half.y,
            r,
            f,
            (half.x, half.z),
            origin,
            rect,
            tint(0.5),
            extra,
        );
    }

    pub fn painting(&mut self, block: Vec3, motive: u8, direction: u8, lamp: [f32; 3]) {
        let Some(art) = PAINTING_ART.get(usize::from(motive)) else {
            return;
        };
        let f = facing(direction);
        let r = (-f).cross(Vec3::Y);
        let center = painting_center(block, art, direction);
        let (w, h) = (art.width as f32 / 16.0, art.height as f32 / 16.0);
        let sheet = texture_origin(MobTexture::Paintings);
        let paint = [
            art.x as f32,
            art.y as f32,
            (art.x + art.width) as f32,
            (art.y + art.height) as f32,
        ];
        let before = self.lamp_rgb();
        self.set_lamp(lamp);
        let color = [lamp[0], lamp[1], lamp[2], 1.0];
        self.front_quad(
            center + f * (PAINTING_HALF_DEPTH + 0.002),
            r,
            Vec3::Y,
            (w / 2.0, h / 2.0),
            sheet,
            paint,
            color,
            [1.0, 0.0],
        );
        self.oriented_box(
            center,
            r,
            Vec3::Y,
            f,
            Vec3::new(w / 2.0, h / 2.0, PAINTING_HALF_DEPTH),
            sheet,
            PAINTING_BACK,
            [1.0; 4],
            [1.0, 0.0],
        );
        self.set_lamp(before);
    }

    pub fn item_frame(
        &mut self,
        block: Vec3,
        direction: u8,
        held: Option<&HeldItem<'_>>,
        rotation: u8,
        lamp: [f32; 3],
    ) {
        let f = facing(direction);
        let r = (-f).cross(Vec3::Y);
        let center = block + Vec3::splat(0.5) - f * HANGING_OFFSET;
        let before = self.lamp_rgb();
        self.set_lamp(lamp);
        let planks = texture_origin(MobTexture::Planks);
        let back = texture_origin(MobTexture::ItemFrameBack);
        let half = FRAME_SIZE / 2.0;
        self.front_quad(
            center + f * (PAINTING_HALF_DEPTH * 0.5),
            r,
            Vec3::Y,
            (half, half),
            back,
            [0.0, 0.0, 16.0, 16.0],
            [lamp[0], lamp[1], lamp[2], 1.0],
            [1.0, 0.0],
        );
        let depth = Vec3::new(0.0, 0.0, PAINTING_HALF_DEPTH);
        for (offset, size) in [
            (Vec3::Y * (half - FRAME_BAR / 2.0), (half, FRAME_BAR / 2.0)),
            (
                Vec3::NEG_Y * (half - FRAME_BAR / 2.0),
                (half, FRAME_BAR / 2.0),
            ),
            (Vec3::X * (half - FRAME_BAR / 2.0), (FRAME_BAR / 2.0, half)),
            (
                Vec3::NEG_X * (half - FRAME_BAR / 2.0),
                (FRAME_BAR / 2.0, half),
            ),
        ] {
            let c = center + r * offset.x + Vec3::Y * offset.y + f * PAINTING_HALF_DEPTH;
            self.oriented_box(
                c,
                r,
                Vec3::Y,
                f,
                Vec3::new(size.0, size.1, depth.z),
                planks,
                (4.0, 4.0),
                [1.0; 4],
                [1.0, 0.0],
            );
        }
        self.set_lamp(before);
        if let Some(held) = held {
            let spin = Mat4::from_rotation_z(-(f32::from(rotation & 7)) * PI / 4.0);
            let basis = Mat4::from_cols(
                r.extend(0.0),
                Vec3::Y.extend(0.0),
                f.extend(0.0),
                (center + f * 0.07).extend(1.0),
            );
            let m = basis
                * spin
                * Mat4::from_scale(Vec3::splat(0.5))
                * Mat4::from_translation(Vec3::splat(-0.5));
            self.held_lit(m, held, lamp, 0.0);
        }
    }

    pub fn xp_orb(
        &mut self,
        center: Vec3,
        count: i16,
        age: f32,
        right: Vec3,
        up: Vec3,
        lamp: [f32; 3],
    ) {
        let icon = u32::from(xp_icon(count));
        let (col, row) = (icon % 4, icon / 4);
        let origin = texture_origin(MobTexture::ExperienceOrb);
        let rect = [
            (col * 16) as f32,
            (row * 16) as f32,
            (col * 16 + 16) as f32,
            (row * 16 + 16) as f32,
        ];
        let f = age / 2.0;
        let color = [
            ((f).sin() + 1.0) * 0.5,
            1.0,
            ((f + 4.188_79).sin() + 1.0) * 0.1,
            1.0,
        ];
        let scale = 0.3 * (0.5 + f32::from(xp_icon(count) % 4) * 0.1 + 0.5);
        let lit = [
            color[0] * lamp[0].max(0.75),
            color[1] * lamp[1].max(0.75),
            color[2] * lamp[2].max(0.75),
            1.0,
        ];
        self.front_quad(
            center + Vec3::Y * 0.1,
            right,
            up,
            (scale, scale),
            origin,
            rect,
            lit,
            [1.0, 0.0],
        );
    }

    pub fn block_cube(
        &mut self,
        base: Vec3,
        held: &HeldItem<'_>,
        scale: f32,
        lamp: [f32; 3],
        flash: f32,
    ) {
        let m = Mat4::from_translation(base + Vec3::Y * (scale / 2.0))
            * Mat4::from_scale(Vec3::splat(scale))
            * Mat4::from_translation(Vec3::splat(-0.5));
        self.held_lit(m, held, lamp, -flash);
    }

    pub fn item_entity(
        &mut self,
        base: Vec3,
        spin: f32,
        bob: f32,
        count: u8,
        held: &HeldItem<'_>,
        lamp: [f32; 3],
    ) {
        let size = 0.5;
        let lift = if held.model.block { 0.15 } else { 0.25 };
        let copies = stack_copies(count);
        for i in 0..copies {
            let offset = if i == 0 {
                Vec3::ZERO
            } else {
                let k = i as f32;
                Vec3::new((k * 2.3).sin() * 0.1, 0.0, (k * 1.7).cos() * 0.1)
            };
            let m = Mat4::from_translation(base + Vec3::Y * (lift + bob) + offset)
                * Mat4::from_rotation_y(spin)
                * Mat4::from_scale(Vec3::splat(size))
                * Mat4::from_translation(Vec3::splat(-0.5));
            self.held_lit(m, held, lamp, 0.0);
        }
    }

    pub fn boat(&mut self, position: Vec3, yaw: f32, lamp: [f32; 3], hurt: bool) {
        let root = Mat4::from_translation(position + Vec3::Y * 0.25)
            * Mat4::from_rotation_y((180.0 - yaw).to_radians())
            * Mat4::from_scale(Vec3::new(-0.75, -0.75, 0.75));
        self.cart_parts(&BOAT, root, MobTexture::Boat, lamp, hurt);
    }

    pub fn minecart(
        &mut self,
        position: Vec3,
        yaw: f32,
        content: Option<&HeldItem<'_>>,
        lamp: [f32; 3],
        hurt: bool,
    ) {
        let root = Mat4::from_translation(position + Vec3::Y * 0.375)
            * Mat4::from_rotation_y((180.0 - yaw).to_radians())
            * Mat4::from_scale(Vec3::new(-1.0, -1.0, 1.0));
        self.cart_parts(&MINECART, root, MobTexture::Minecart, lamp, hurt);
        if let Some(held) = content {
            let m = Mat4::from_translation(position + Vec3::Y * 0.5)
                * Mat4::from_rotation_y((180.0 - yaw).to_radians())
                * Mat4::from_scale(Vec3::splat(0.75))
                * Mat4::from_translation(Vec3::splat(-0.5));
            self.held_lit(m, held, lamp, 0.0);
        }
    }

    fn cart_parts(
        &mut self,
        parts: &[Part],
        root: Mat4,
        texture: MobTexture,
        lamp: [f32; 3],
        hurt: bool,
    ) {
        let origin = texture_origin(texture);
        let extra = [1.0, if hurt { HURT_TINT } else { 0.0 }];
        let color = [lamp[0], lamp[1], lamp[2], 1.0];
        for part in parts {
            let joint = Joint {
                pivot: Vec3::from(part.pivot),
                angles: Vec3::from(part.angles),
            };
            let m = root * joint.matrix();
            for cube in part.cubes {
                self.skin_box(&cube_box(cube), m, Mat3::IDENTITY, origin, color, extra);
            }
        }
    }

    pub fn armor_stand(
        &mut self,
        stand: &StandInstance,
        held: Option<&HeldItem<'_>>,
        lamp: [f32; 3],
    ) {
        let scale = if stand.small { 0.5 } else { 1.0 };
        let base = root_matrix(stand.position, stand.yaw, false);
        let root = Mat4::from_translation(stand.position)
            * Mat4::from_scale(Vec3::splat(scale))
            * Mat4::from_translation(-stand.position)
            * base;
        let angles = stand.pose.map(radians);
        let mut joints = [Joint {
            pivot: Vec3::ZERO,
            angles: Vec3::ZERO,
        }; 10];
        for (joint, part) in joints.iter_mut().zip(&ARMOR_STAND) {
            joint.pivot = Vec3::from(part.pivot);
        }
        joints[0].angles = angles[0];
        joints[1].angles = angles[1];
        joints[2].angles = angles[3];
        joints[3].angles = angles[2];
        joints[4].angles = angles[5];
        joints[5].angles = angles[4];
        for joint in &mut joints[6..9] {
            joint.angles = angles[1];
        }
        let origin = texture_origin(MobTexture::ArmorStand);
        let extra = [1.0, if stand.hurt { HURT_TINT } else { 0.0 }];
        let color = [lamp[0], lamp[1], lamp[2], 1.0];
        for (i, (part, joint)) in ARMOR_STAND.iter().zip(&joints).enumerate() {
            if (i == 9 && !stand.base) || ((i == 2 || i == 3) && !stand.arms) {
                continue;
            }
            let m = root * joint.matrix();
            for cube in part.cubes {
                self.skin_box(&cube_box(cube), m, Mat3::IDENTITY, origin, color, extra);
            }
        }
        let mut skeleton = PlayerPose::default().skeleton(SkinModel::Classic);
        let order = [0usize, 1, 3, 2, 5, 4];
        for (slot, joint) in skeleton.joints.iter_mut().enumerate() {
            joint.angles = angles[order[slot]];
        }
        self.set_lamp(lamp);
        self.armour_set(&stand.armour, &skeleton, root, Mat3::IDENTITY, extra[1]);
        if let Some(held) = held {
            let hand = hand_matrix(root, &skeleton);
            self.held_item(
                hand * display_matrix(&held.model.third_person),
                held,
                Mat3::IDENTITY,
                extra[1],
            );
        }
        self.set_lamp([1.0; 3]);
    }

    pub fn fire(
        &mut self,
        base: Vec3,
        width: f32,
        height: f32,
        right: Vec3,
        toward_camera: Vec3,
        _age: f32,
    ) {
        let origin = texture_origin(MobTexture::Fire);
        let size = width * 1.4;
        let top = height / size.max(0.01);
        for layer in 0..2 {
            let r = if layer == 0 { right } else { -right };
            let depth = toward_camera * (width * 0.55 + 0.03 * layer as f32);
            let h = top.max(0.0) * size;
            let rect = [0.0, 0.0, 16.0, 16.0];
            let c = base + Vec3::Y * (h / 2.0 - 0.0) + depth;
            self.front_quad(
                c,
                r,
                Vec3::Y,
                (size / 2.0, h / 2.0),
                origin,
                rect,
                [1.0; 4],
                [1.0, 0.0],
            );
            self.front_quad(
                c,
                -r,
                Vec3::Y,
                (size / 2.0, h / 2.0),
                origin,
                rect,
                [1.0; 4],
                [1.0, 0.0],
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn xp_icons_follow_the_value_steps() {
        assert_eq!(xp_icon(1), 0);
        assert_eq!(xp_icon(3), 1);
        assert_eq!(xp_icon(17), 3);
        assert_eq!(xp_icon(148), 5);
        assert_eq!(xp_icon(2477), 10);
        assert_eq!(xp_icon(32000), 10);
    }

    #[test]
    fn item_stacks_draw_one_to_five_copies() {
        let counts = [1, 2, 5, 6, 20, 21, 40, 41, 64];
        let copies: Vec<_> = counts.into_iter().map(stack_copies).collect();
        assert_eq!(copies, [1, 2, 2, 3, 3, 4, 4, 5, 5]);
    }

    #[test]
    fn tnt_swells_late_and_flashes_every_other_five_ticks() {
        assert!(tnt_swell(80.0) < 1.001);
        assert!(tnt_swell(0.0) > 1.25);
        assert!(tnt_flash(80.0) < 0.2);
        assert!(tnt_flash(9.0) == 0.0);
        assert!(tnt_flash(4.0) > 0.7);
    }

    #[test]
    fn painting_table_has_every_title() {
        assert_eq!(PAINTING_ART.len(), mako_world::PAINTING_TITLES.len());
        for art in PAINTING_ART {
            assert!(art.width % 16 == 0 && art.height % 16 == 0);
            assert!(art.x + art.width <= 256 && art.y + art.height <= 256);
        }
        assert_eq!(PAINTING_ART[25].width, 64);
        assert_eq!(PAINTING_ART[25].height, 48);
    }

    #[test]
    fn wide_paintings_shift_along_the_wall_and_sit_behind_the_block_centre() {
        let kebab = painting_center(Vec3::ZERO, &PAINTING_ART[0], 0);
        assert!((kebab - Vec3::new(0.5, 0.5, 0.03125)).length() < 1e-5);
        let pool = painting_center(Vec3::ZERO, &PAINTING_ART[7], 0);
        assert!((pool.x - 1.0).abs() < 1e-5);
        let big = painting_center(Vec3::ZERO, &PAINTING_ART[21], 2);
        assert!((big.y - 1.0).abs() < 1e-5);
        assert!((big.x - 0.0).abs() < 1e-5);
    }

    #[test]
    fn facings_are_unit_horizontal_vectors() {
        for d in 0..4 {
            assert!((facing(d).length() - 1.0).abs() < 1e-6);
            assert_eq!(facing(d).y, 0.0);
        }
        assert_eq!(facing(4), facing(0));
    }

    #[test]
    fn paintings_frames_orbs_and_carts_draw_quads() {
        let lamp = [1.0; 3];
        let mut mesh = EntityMesh::default();
        mesh.painting(Vec3::new(1.0, 2.0, 3.0), 7, 1, lamp);
        assert_eq!(mesh.quad_count(), 7);
        mesh.painting(Vec3::ZERO, 99, 0, lamp);
        assert_eq!(mesh.quad_count(), 7);
        let mut mesh = EntityMesh::default();
        mesh.item_frame(Vec3::ZERO, 2, None, 3, lamp);
        assert!(mesh.quad_count() > 10);
        let mut mesh = EntityMesh::default();
        mesh.xp_orb(Vec3::ZERO, 5, 3.0, Vec3::X, Vec3::Y, lamp);
        assert_eq!(mesh.quad_count(), 1);
        let mut mesh = EntityMesh::default();
        mesh.boat(Vec3::ZERO, 30.0, lamp, false);
        mesh.minecart(Vec3::ZERO, 0.0, None, lamp, true);
        assert!(mesh.quad_count() >= 60);
    }

    #[test]
    fn armor_stand_hides_arms_and_base_when_flags_say_so() {
        let stand = |arms, base| StandInstance {
            position: Vec3::ZERO,
            yaw: 0.0,
            pose: mako_world::STAND_DEFAULT_POSE,
            small: false,
            arms,
            base,
            armour: [None; ARMOUR_SLOTS],
            hurt: false,
        };
        let mut full = EntityMesh::default();
        full.armor_stand(&stand(true, true), None, [1.0; 3]);
        let mut bare = EntityMesh::default();
        bare.armor_stand(&stand(false, false), None, [1.0; 3]);
        assert_eq!(full.quad_count() - bare.quad_count(), 18);
    }

    #[test]
    fn fire_draws_double_sided_quads_around_the_entity() {
        let mut mesh = EntityMesh::default();
        mesh.fire(Vec3::ZERO, 0.6, 1.8, Vec3::X, Vec3::Z, 0.0);
        assert_eq!(mesh.quad_count(), 4);
        assert!(mesh.positions().all(|p| p.y >= 0.0 && p.y <= 1.9));
    }
}
