use glam::Vec3;
use mako_mods::{HEALTH_INDICATOR, SettingValue};
use mako_render::hearts::HeartColor;
use mako_render::{
    ARMOUR_SLOTS, Cape, CapeSwing, Color, EntityMesh, HealthLabel, MobInstance, MobKind, MobLook,
    PlayerInstance, PlayerPose, Ui, rgb, rgba,
};
use mako_world::{Enchantment, ItemStack, SKIN_PARTS_ALL};

use crate::cosmetics::CapeChoice;
use crate::font::BitmapFont;
use crate::health_tag;
use crate::hud_mods::HudFrame;
use crate::mods::Mods;
use crate::skins::Look;

const SKIN: u32 = 0xb4845f;
const HAIR: u32 = 0x3b2a1a;
const SHIRT: u32 = 0x00a8a8;
const PANTS: u32 = 0x3c3ca8;
const DIRT: u32 = 0x866043;
const GRASS: u32 = 0x5d9c3a;
const STONE: u32 = 0x7d7d7d;
const ORE: u32 = 0x5decf5;
const SKY: u32 = 0x8fb6ff;
const LABEL: u32 = 0xa0a0a0;
const FLAME: u32 = 0xe8761a;
const FLAME_CORE: u32 = 0xf6c744;
const FLAME_HEIGHTS: [f32; 12] = [
    22.0, 28.0, 18.0, 30.0, 24.0, 32.0, 20.0, 28.0, 22.0, 30.0, 18.0, 26.0,
];
const TAG_BACK: f32 = 0.25;
const TAG_H: f32 = 10.0;
const HURT_TILT_DEGREES: f32 = 14.0;
const DIAMOND_SWORD: u16 = 276;
const BOW: u16 = 261;
const PLAYER_UNITS: f32 = 2.0;

pub fn size(id: &str) -> Option<(f32, f32)> {
    Some(match id {
        mako_mods::HIT_COLOUR => (90.0, 48.0),
        mako_mods::NICK_HIDER => (90.0, 50.0),
        mako_mods::BLOCK_OUTLINE => (104.0, 44.0),
        mako_mods::HURT_CAM => (96.0, 60.0),
        mako_mods::MOTION_BLUR => (110.0, 36.0),
        mako_mods::FULLBRIGHT => (116.0, 46.0),
        mako_mods::GLINT_COLOR => (40.0, 18.0),
        mako_mods::TNT_COUNTDOWN => (90.0, 48.0),
        mako_mods::LOW_FIRE => (116.0, 46.0),
        _ => return None,
    })
}

pub fn paint(ui: &mut Ui, id: &str, mods: &Mods, frame: &HudFrame, (ox, oy): (f32, f32)) {
    let mut p = Painter { ui, ox, oy, frame };
    match id {
        mako_mods::HIT_COLOUR => hit_colour(&mut p, mods),
        mako_mods::NICK_HIDER => nick(&mut p, mods),
        mako_mods::BLOCK_OUTLINE => outline(&mut p, mods),
        mako_mods::HURT_CAM => hurt_cam(&mut p, mods),
        mako_mods::MOTION_BLUR => motion_blur(&mut p, mods),
        mako_mods::FULLBRIGHT => fullbright(&mut p, mods),
        mako_mods::GLINT_COLOR => glint(&mut p, mods),
        mako_mods::TNT_COUNTDOWN => tnt(&mut p),
        mako_mods::LOW_FIRE => low_fire(&mut p, mods),
        _ => {}
    }
}

struct Painter<'u, 'f> {
    ui: &'u mut Ui,
    ox: f32,
    oy: f32,
    frame: &'f HudFrame<'f>,
}

impl Painter<'_, '_> {
    fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, color: Color) {
        self.ui.rect(self.ox + x, self.oy + y, w, h, color, 0.0);
    }

    fn line(&mut self, from: (f32, f32), to: (f32, f32), width: f32, color: Color) {
        let at = |(x, y): (f32, f32)| (self.ox + x, self.oy + y);
        self.ui.line(at(from), at(to), width, color);
    }

    fn label(&mut self, cx: f32, y: f32, text: &str) {
        let w = self.frame.font.width(text);
        let x = (self.ox + cx - w / 2.0).round();
        self.frame
            .font
            .draw(self.ui, x, self.oy + y, text, rgb(LABEL));
    }

    fn tag(&mut self, cx: f32, y: f32, spans: &[(String, u32)]) {
        let font = self.frame.font;
        let w: f32 = spans.iter().map(|(text, _)| font.width(text)).sum::<f32>() - 1.0;
        let x = (cx - w / 2.0).round();
        self.rect(x - 1.0, y, w + 2.0, TAG_H - 1.0, rgba(0, TAG_BACK));
        let mut pen = self.ox + x;
        for (text, color) in spans {
            pen += font.draw_flat(self.ui, pen, self.oy + y + 1.0, text, rgb(*color));
        }
    }

    fn figure(&mut self, cx: f32, top: f32, skin: u32, hair: Option<u32>, tint: Option<Color>) {
        let x = cx - 4.0;
        let parts = [
            (x, top, 8.0, 8.0, skin),
            (x, top + 8.0, 8.0, 12.0, SHIRT),
            (x - 4.0, top + 8.0, 4.0, 12.0, skin),
            (x + 8.0, top + 8.0, 4.0, 12.0, skin),
            (x, top + 20.0, 8.0, 12.0, PANTS),
        ];
        for (px, py, w, h, color) in parts {
            self.rect(px, py, w, h, rgb(color));
        }
        if let Some(hair) = hair {
            self.rect(x, top, 8.0, 2.0, rgb(hair));
        }
        if let Some(tint) = tint {
            for (px, py, w, h, _) in parts {
                self.rect(px, py, w, h, tint);
            }
        }
    }

    fn block(&mut self, x: f32, y: f32, side: f32, top: Option<u32>, body: u32) {
        self.rect(x, y, side, side, rgb(body));
        if let Some(top) = top {
            self.rect(x, y, side, side / 5.0, rgb(top));
        }
    }
}

fn number(mods: &Mods, id: &str, key: &str, fallback: f32) -> f32 {
    match mods.config.value(id, key) {
        Some(SettingValue::Number(value)) if value.is_finite() => value,
        _ => fallback,
    }
}

fn packed(rgba_value: u32) -> Color {
    rgba(rgba_value >> 8, (rgba_value & 0xff) as f32 / 255.0)
}

#[derive(Debug, Clone, Copy)]
pub struct HealthPreview {
    origin: (f32, f32),
    scale: f32,
    mouse: (f32, f32),
}

impl HealthPreview {
    pub const SIZE: (f32, f32) = (176.0, 76.0);

    pub fn new(ui: &Ui, (x, y): (f32, f32), mouse: (f32, f32), gui_scale: f32) -> Self {
        let scale = ui.scale();
        Self {
            origin: (x * scale / gui_scale, y * scale / gui_scale),
            scale: scale / gui_scale,
            mouse: (mouse.0 / scale - x, mouse.1 / scale - y),
        }
    }

    pub fn draw(
        self,
        mesh: &mut EntityMesh,
        font: &BitmapFont,
        mods: &Mods,
        look: &Look,
        textured: bool,
    ) {
        let player = PlayerInstance {
            position: Vec3::ZERO,
            body_yaw: 0.0,
            pose: PlayerPose::default(),
            model: look.model,
            textured,
            hurt: false,
            death: 0.0,
            skin: look.skin,
            cape: None,
            layers: SKIN_PARTS_ALL,
            local: true,
            armour: [None; ARMOUR_SLOTS],
        };
        let mob = MobInstance::new(MobKind::Zombie, MobLook::default(), Vec3::ZERO);
        let at = |x, y| {
            (
                self.origin.0 + x * self.scale,
                self.origin.1 + y * self.scale,
            )
        };
        let mouse = |x: f32| {
            (
                (x - self.mouse.0).clamp(-55.0, 55.0),
                (36.0 - self.mouse.1).clamp(-45.0, 45.0),
            )
        };
        let (left, right) = (45.0, 131.0);
        let model_scale = self.scale * 25.0;
        mesh.inventory_player(&player, at(left, 72.0), mouse(left), model_scale);
        mesh.inventory_mob(&mob, at(right, 72.0), mouse(right), model_scale);
        let style = health_tag::Style::read(&mods.config);
        let players = mods.config.flag(HEALTH_INDICATOR, "players");
        let name = if look.skin.is_some() {
            "Player"
        } else {
            "Steve"
        };
        mesh.gui_health_label(
            at(left, if players { 2.0 } else { 14.0 }),
            self.scale,
            HealthLabel::Text {
                width: font.width(name),
                glyphs: font.glyph_positions(name),
            },
            [1.0; 4],
        );
        for (x, health, shown) in [
            (left, 17.0, players),
            (right, 7.0, mods.config.flag(HEALTH_INDICATOR, "mobs")),
        ] {
            if shown {
                health_tag::HealthTag {
                    vitals: health_tag::Vitals {
                        health,
                        max_health: Some(20.0),
                        absorption: 0.0,
                        color: HeartColor::Normal,
                    },
                    style,
                }
                .draw_gui(mesh, font, at(x, 14.0), self.scale);
            }
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct LockerPreview {
    anchor: (f32, f32),
    scale: f32,
    yaw: f32,
    cape: CapeChoice,
}

impl LockerPreview {
    pub fn new(
        ui: &Ui,
        (x, y): (f32, f32),
        height: f32,
        yaw: f32,
        cape: CapeChoice,
        gui_scale: f32,
    ) -> Self {
        let factor = ui.scale() / gui_scale;
        Self {
            anchor: (x * factor, y * factor),
            scale: height * factor / PLAYER_UNITS,
            yaw,
            cape,
        }
    }

    pub fn cape(self) -> CapeChoice {
        self.cape
    }

    pub fn draw(self, mesh: &mut EntityMesh, look: &Look, cape: Option<u16>, textured: bool) {
        let player = PlayerInstance {
            position: Vec3::ZERO,
            body_yaw: 0.0,
            pose: PlayerPose::default(),
            model: look.model,
            textured,
            hurt: false,
            death: 0.0,
            skin: look.skin,
            cape: cape.map(|slot| Cape {
                slot,
                swing: CapeSwing::new([0.0; 3], 0.0, 0.0, 0.0, false),
            }),
            layers: SKIN_PARTS_ALL,
            local: true,
            armour: [None; ARMOUR_SLOTS],
        };
        mesh.showcase_player(&player, self.anchor, self.yaw, self.scale);
    }
}

fn hit_colour(p: &mut Painter, mods: &Mods) {
    let id = mako_mods::HIT_COLOUR;
    let strength = number(mods, id, "strength", 30.0) / 100.0;
    let color = mods.config.color(id, "color");
    let tint = rgba(color >> 8, strength.clamp(0.0, 1.0));
    p.figure(22.0, 2.0, SKIN, Some(HAIR), None);
    p.figure(68.0, 2.0, SKIN, Some(HAIR), Some(tint));
    p.label(22.0, 39.0, "Normal");
    p.label(68.0, 39.0, "Hit");
}

fn nick(p: &mut Painter, mods: &Mods) {
    let spans: Vec<(String, u32)> = crate::chat::legacy(mods.config.nick_text(), rgb(0xffffff))
        .into_iter()
        .map(|span| {
            let [r, g, b, _] = span
                .color
                .map(|c| (c.clamp(0.0, 1.0) * 255.0).round() as u32);
            (span.text, r << 16 | g << 8 | b)
        })
        .collect();
    p.tag(45.0, 2.0, &spans);
    p.figure(45.0, 16.0, SKIN, Some(HAIR), None);
}

fn outline(p: &mut Painter, mods: &Mods) {
    let id = mako_mods::BLOCK_OUTLINE;
    let side = 32.0;
    for i in 0..3 {
        p.block(4.0 + i as f32 * side, 8.0, side, Some(GRASS), DIRT);
    }
    let x = 4.0 + side;
    if mods.config.flag(id, "fill") {
        p.rect(
            x,
            8.0,
            side,
            side,
            packed(mods.config.color(id, "fill_color")),
        );
    }
    let width = number(mods, id, "thickness", 2.0) * 0.5;
    let color = packed(mods.config.color(id, "color"));
    p.ui.stroke(p.ox + x, p.oy + 8.0, side, side, color, 0.0, width);
}

fn hurt_cam(p: &mut Painter, mods: &Mods) {
    let strength = number(mods, mako_mods::HURT_CAM, "strength", 100.0) / 100.0;
    let (w, h) = (96.0, 48.0);
    p.rect(0.0, 0.0, w, h, rgb(SKY));
    let angle = (HURT_TILT_DEGREES * strength).to_radians();
    let (sin, cos) = angle.sin_cos();
    let (cx, cy) = (w / 2.0, h / 2.0 + 4.0);
    let room = h - cy - 10.0;
    let half = (w / 2.0 - 2.0).min(room / sin.abs().max(1e-3));
    for step in 0..6 {
        let drop = step as f32 * 1.6;
        let row = |dx: f32| (cx + dx * cos - drop * sin, cy + dx * sin + drop * cos);
        let shade = if step == 0 { GRASS } else { DIRT };
        p.line(row(-half), row(half), 1.8, rgb(shade));
    }
    p.line((cx - 3.0, h / 2.0), (cx + 3.0, h / 2.0), 1.0, rgb(0xffffff));
    p.line((cx, h / 2.0 - 3.0), (cx, h / 2.0 + 3.0), 1.0, rgb(0xffffff));
    let text = format!("Tilt {:.0}°", HURT_TILT_DEGREES * strength);
    p.label(w / 2.0, h + 3.0, &text);
}

fn motion_blur(p: &mut Painter, mods: &Mods) {
    let value = number(mods, mako_mods::MOTION_BLUR, "strength", 5.0);
    let t = ((value - 1.0) / 9.0).clamp(0.0, 1.0);
    let side = 24.0;
    let ghosts = 6;
    for i in (1..=ghosts).rev() {
        let fade = (1.0 - i as f32 / (ghosts as f32 + 1.0)) * t * 0.7;
        let x = 80.0 - i as f32 * 11.0;
        p.rect(x, 6.0, side, side, rgba(ORE, fade));
    }
    p.block(80.0, 6.0, side, None, ORE);
}

fn fullbright(p: &mut Painter, mods: &Mods) {
    let brightness = number(mods, mako_mods::FULLBRIGHT, "brightness", 100.0) / 100.0;
    let side = 16.0;
    let dark = 0.82;
    for (start, shade) in [(4.0, dark), (64.0, dark * (1.0 - brightness))] {
        for i in 0..3 {
            let x = start + i as f32 * side;
            let body = if i == 1 { ORE } else { STONE };
            p.block(x, 4.0, side, None, body);
            p.block(x, 4.0 + side, side, None, STONE);
        }
        p.rect(start, 4.0, side * 3.0, side * 2.0, rgba(0x000000, shade));
    }
    p.label(28.0, 38.0, "Off");
    p.label(88.0, 38.0, "On");
}

fn low_fire(p: &mut Painter, mods: &Mods) {
    let id = mako_mods::LOW_FIRE;
    let lower = number(mods, id, "lower", 50.0) / 100.0;
    let opacity = number(mods, id, "opacity", 100.0) / 100.0;
    let (w, h) = (48.0, 34.0);
    for (start, drop, alpha, name) in [(4.0, 0.0, 1.0, "Off"), (64.0, lower, opacity, "On")] {
        p.rect(start, 2.0, w, h, rgb(SKY));
        let shift = drop * 0.4 * h;
        for (i, height) in FLAME_HEIGHTS.into_iter().enumerate() {
            let x = start + i as f32 * 4.0;
            let top = h - height * 0.8 + shift;
            if top >= h {
                continue;
            }
            p.rect(x, 2.0 + top, 4.0, h - top, rgba(FLAME, alpha));
            let core = top + (h - top) * 0.45;
            p.rect(x + 1.0, 2.0 + core, 2.0, h - core, rgba(FLAME_CORE, alpha));
        }
        p.label(start + w / 2.0, 38.0, name);
    }
}

fn tnt(p: &mut Painter) {
    let side = 24.0;
    for (i, fuse) in [70, 30, 10].into_iter().enumerate() {
        let cx = 15.0 + i as f32 * 30.0;
        let mut text = String::new();
        let color = crate::tnt_timer::label(fuse, &mut text);
        p.tag(cx, 4.0, &[(text, color)]);
        p.block(cx - side / 2.0, 18.0, side, Some(0xdbdbdb), 0xdb2f1f);
        p.rect(
            cx - side / 2.0,
            18.0 + side * 0.4,
            side,
            side * 0.2,
            rgb(0xf0f0f0),
        );
    }
}

fn glint(p: &mut Painter, mods: &Mods) {
    let id = mako_mods::GLINT_COLOR;
    let strength = number(mods, id, "strength", 100.0);
    let tint = mako_mods::glint_tint(mods.config.color(id, "color"), strength);
    p.ui.set_glint_tint(tint);
    let enchanted = |item: u16| {
        let mut stack = ItemStack::new(item, 1, 0);
        stack.enchantments.push(Enchantment { id: 16, level: 1 });
        stack
    };
    let items = p.frame.items;
    items.draw(p.ui, p.ox + 2.0, p.oy + 1.0, &enchanted(DIAMOND_SWORD));
    items.draw(p.ui, p.ox + 22.0, p.oy + 1.0, &enchanted(BOW));
    p.ui.set_glint_tint(mods.visual.glint.tint);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_health_preview_keeps_models_when_mob_hearts_are_disabled() {
        let preview = HealthPreview {
            origin: (0.0, 0.0),
            scale: 1.0,
            mouse: (88.0, 36.0),
        };
        let font = BitmapFont::from_atlas(&[]);
        let look = Look {
            model: mako_world::SkinModel::Classic,
            skin: None,
            cape: None,
        };
        let mut mods = Mods::new(mako_mods::ModConfig::default(), None);
        let mut mesh = EntityMesh::default();
        preview.draw(&mut mesh, &font, &mods, &look, true);
        let with_hearts = mesh.quad_count();
        mesh.clear();
        mods.config
            .set_value(HEALTH_INDICATOR, "mobs", SettingValue::Bool(false));
        preview.draw(&mut mesh, &font, &mods, &look, true);
        assert_eq!(with_hearts - mesh.quad_count(), 15);
        assert!(mesh.quad_count() > 72);
    }

    #[test]
    fn every_scene_mod_exists_and_has_no_hud_element() {
        for info in mako_mods::BUILTIN {
            if size(info.id).is_some() {
                assert!(info.hud.is_none(), "{}", info.id);
            }
        }
        for id in [
            mako_mods::HIT_COLOUR,
            mako_mods::NICK_HIDER,
            mako_mods::BLOCK_OUTLINE,
            mako_mods::HURT_CAM,
            mako_mods::MOTION_BLUR,
            mako_mods::FULLBRIGHT,
            mako_mods::GLINT_COLOR,
            mako_mods::TNT_COUNTDOWN,
            mako_mods::LOW_FIRE,
        ] {
            assert!(mako_mods::find(id).is_some(), "{id}");
            assert!(size(id).is_some(), "{id}");
        }
    }
}
