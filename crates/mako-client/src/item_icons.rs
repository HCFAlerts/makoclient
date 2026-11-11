use std::collections::BTreeSet;

use mako_assets::{ItemSheet, ItemTexture, VersionJar};
use mako_inventory::items::{self, flat_texture, flat_texture_names, overlay_texture};
use mako_render::{Color, Ui, rgb};
use mako_world::BlockState;
use mako_world::ItemStack;
use mako_world::blocks::{Face, RenderKind, render_tables, tint};

use crate::font::BitmapFont;

const SIZE: f32 = 16.0;
const SCALE: f32 = 10.0;
const WHITE: Color = [1.0, 1.0, 1.0, 1.0];
const LEATHER: u32 = 0xa06540;
const POTION: u32 = 0x385dc6;
const SPAWN_EGG_OVERLAY: u32 = 0xdcdcdc;
const BAR_WIDTH: f32 = 13.0;
const SHADE_LEFT: f32 = 0.8;
const SHADE_RIGHT: f32 = 0.6;
const WOOL: [&str; 16] = [
    "wool_colored_white",
    "wool_colored_orange",
    "wool_colored_magenta",
    "wool_colored_light_blue",
    "wool_colored_yellow",
    "wool_colored_lime",
    "wool_colored_pink",
    "wool_colored_gray",
    "wool_colored_silver",
    "wool_colored_cyan",
    "wool_colored_purple",
    "wool_colored_blue",
    "wool_colored_brown",
    "wool_colored_green",
    "wool_colored_red",
    "wool_colored_black",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Shape {
    Flat,
    Cube,
    Half,
}

struct Fallback {
    id: u16,
    shape: Shape,
    up: &'static str,
    side: &'static str,
}

const fn fb(id: u16, shape: Shape, up: &'static str, side: &'static str) -> Fallback {
    Fallback {
        id,
        shape,
        up,
        side,
    }
}

const FALLBACKS: &[Fallback] = &[
    fb(50, Shape::Flat, "torch_on", "torch_on"),
    fb(76, Shape::Flat, "redstone_torch_on", "redstone_torch_on"),
    fb(65, Shape::Flat, "ladder", "ladder"),
    fb(66, Shape::Flat, "rail_normal", "rail_normal"),
    fb(27, Shape::Flat, "rail_golden", "rail_golden"),
    fb(28, Shape::Flat, "rail_detector", "rail_detector"),
    fb(157, Shape::Flat, "rail_activator", "rail_activator"),
    fb(69, Shape::Flat, "lever", "lever"),
    fb(85, Shape::Cube, "planks_oak", "planks_oak"),
    fb(188, Shape::Cube, "planks_spruce", "planks_spruce"),
    fb(189, Shape::Cube, "planks_birch", "planks_birch"),
    fb(190, Shape::Cube, "planks_jungle", "planks_jungle"),
    fb(191, Shape::Cube, "planks_big_oak", "planks_big_oak"),
    fb(192, Shape::Cube, "planks_acacia", "planks_acacia"),
    fb(107, Shape::Cube, "planks_oak", "planks_oak"),
    fb(183, Shape::Cube, "planks_spruce", "planks_spruce"),
    fb(184, Shape::Cube, "planks_birch", "planks_birch"),
    fb(185, Shape::Cube, "planks_jungle", "planks_jungle"),
    fb(186, Shape::Cube, "planks_big_oak", "planks_big_oak"),
    fb(187, Shape::Cube, "planks_acacia", "planks_acacia"),
    fb(53, Shape::Cube, "planks_oak", "planks_oak"),
    fb(67, Shape::Cube, "cobblestone", "cobblestone"),
    fb(108, Shape::Cube, "brick", "brick"),
    fb(109, Shape::Cube, "stonebrick", "stonebrick"),
    fb(114, Shape::Cube, "nether_brick", "nether_brick"),
    fb(128, Shape::Cube, "sandstone_top", "sandstone_normal"),
    fb(134, Shape::Cube, "planks_spruce", "planks_spruce"),
    fb(135, Shape::Cube, "planks_birch", "planks_birch"),
    fb(136, Shape::Cube, "planks_jungle", "planks_jungle"),
    fb(156, Shape::Cube, "quartz_block_top", "quartz_block_side"),
    fb(163, Shape::Cube, "planks_acacia", "planks_acacia"),
    fb(164, Shape::Cube, "planks_big_oak", "planks_big_oak"),
    fb(
        180,
        Shape::Cube,
        "red_sandstone_top",
        "red_sandstone_normal",
    ),
    fb(44, Shape::Half, "stone_slab_top", "stone_slab_side"),
    fb(126, Shape::Half, "planks_oak", "planks_oak"),
    fb(
        182,
        Shape::Half,
        "red_sandstone_top",
        "red_sandstone_normal",
    ),
    fb(78, Shape::Half, "snow", "snow"),
    fb(96, Shape::Cube, "trapdoor", "trapdoor"),
    fb(167, Shape::Cube, "iron_trapdoor", "iron_trapdoor"),
    fb(102, Shape::Flat, "glass", "glass"),
    fb(101, Shape::Flat, "iron_bars", "iron_bars"),
    fb(139, Shape::Cube, "cobblestone", "cobblestone"),
    fb(77, Shape::Flat, "stone", "stone"),
    fb(143, Shape::Flat, "planks_oak", "planks_oak"),
    fb(70, Shape::Half, "stone", "stone"),
    fb(72, Shape::Half, "planks_oak", "planks_oak"),
    fb(147, Shape::Half, "gold_block", "gold_block"),
    fb(148, Shape::Half, "iron_block", "iron_block"),
    fb(106, Shape::Flat, "vine", "vine"),
    fb(111, Shape::Flat, "waterlily", "waterlily"),
    fb(
        151,
        Shape::Half,
        "daylight_detector_top",
        "daylight_detector_side",
    ),
    fb(54, Shape::Cube, "planks_oak", "planks_oak"),
    fb(146, Shape::Cube, "planks_oak", "planks_oak"),
    fb(130, Shape::Cube, "obsidian", "obsidian"),
    fb(145, Shape::Cube, "anvil_top_damaged_0", "anvil_base"),
    fb(154, Shape::Cube, "hopper_top", "hopper_outside"),
    fb(
        116,
        Shape::Half,
        "enchanting_table_top",
        "enchanting_table_side",
    ),
    fb(138, Shape::Cube, "glass", "glass"),
    fb(122, Shape::Flat, "dragon_egg", "dragon_egg"),
    fb(120, Shape::Half, "endframe_top", "endframe_side"),
    fb(171, Shape::Half, "wool_colored_white", "wool_colored_white"),
    fb(160, Shape::Flat, "glass", "glass"),
    fb(29, Shape::Cube, "piston_top_sticky", "piston_side"),
    fb(33, Shape::Cube, "piston_top_normal", "piston_side"),
    fb(81, Shape::Cube, "cactus_top", "cactus_side"),
];

fn fallback(id: u16) -> Option<&'static Fallback> {
    FALLBACKS.iter().find(|f| f.id == id)
}

pub struct ItemIcons {
    sheet: ItemSheet,
}

fn block_textures() -> Vec<&'static str> {
    let tables = render_tables();
    let mut names = BTreeSet::new();
    for id in 1..198u16 {
        for meta in 0..16u8 {
            let state = tables.state(BlockState::new(id, meta));
            match state.kind {
                RenderKind::Solid | RenderKind::Cutout | RenderKind::Translucent => {
                    for face in [Face::Up, Face::East, Face::North] {
                        names.insert(tables.texture_name(state.tex[face.index()]));
                        names.insert(tables.texture_name(state.overlay[face.index()]));
                    }
                }
                RenderKind::Cross => {
                    names.insert(tables.texture_name(state.tex[Face::Up.index()]));
                }
                _ => {}
            }
        }
    }
    for f in FALLBACKS {
        names.insert(f.up);
        names.insert(f.side);
    }
    names.extend(WOOL);
    names.remove("");
    names.into_iter().collect()
}

impl ItemIcons {
    pub fn empty() -> Self {
        Self {
            sheet: ItemSheet::default(),
        }
    }

    pub fn load(jar: &mut VersionJar, atlas: &mut [u8]) -> Self {
        let blocks = block_textures();
        match jar.paste_item_textures(atlas, &flat_texture_names(), &blocks) {
            Ok(sheet) => Self { sheet },
            Err(error) => {
                log::warn!("cannot load item textures, item icons are hidden: {error}");
                Self::empty()
            }
        }
    }

    fn tile(tile: ItemTexture) -> [f32; 4] {
        [tile.x as f32, tile.y as f32, 16.0, 16.0]
    }

    fn flat(&self, ui: &mut Ui, x: f32, y: f32, tile: Option<ItemTexture>, tint_color: Color) {
        if let Some(tile) = tile {
            ui.sprite(x, y, SIZE, SIZE, Self::tile(tile), tint_color);
        }
    }

    pub fn draw(&self, ui: &mut Ui, x: f32, y: f32, stack: &ItemStack) {
        if self.sheet.is_empty() {
            return;
        }
        if stack.item >= 256 {
            let tile = flat_texture(stack).and_then(|n| self.sheet.item(n));
            self.flat(ui, x, y, tile, WHITE);
            if let Some(name) = overlay_texture(stack) {
                let color = match stack.item {
                    373 => POTION,
                    383 => SPAWN_EGG_OVERLAY,
                    _ => LEATHER,
                };
                self.flat(ui, x, y, self.sheet.item(name), rgb(color));
            }
            return;
        }
        self.block_icon(ui, x, y, stack);
    }

    fn block_icon(&self, ui: &mut Ui, x: f32, y: f32, stack: &ItemStack) {
        let meta = (stack.damage & 15) as u8;
        let tables = render_tables();
        let state = tables.state(BlockState::new(stack.item, meta));
        let block = |name: &str| self.sheet.block(name);
        match state.kind {
            RenderKind::Solid | RenderKind::Cutout | RenderKind::Translucent => {
                let faces = [Face::Up, Face::East, Face::North].map(|face| {
                    let i = face.index();
                    (
                        block(tables.texture_name(state.tex[i])),
                        block(tables.texture_name(state.overlay[i])),
                        tint::color(state.tint[i]),
                    )
                });
                self.cube(ui, x, y, faces, 1.0);
            }
            RenderKind::Cross => {
                let name = tables.texture_name(state.tex[Face::Up.index()]);
                self.flat(ui, x, y, block(name), WHITE);
            }
            _ => {
                let Some(f) = fallback(stack.item) else {
                    return;
                };
                let (up, side) = if stack.item == 171 || stack.item == 160 {
                    (WOOL[usize::from(meta)], WOOL[usize::from(meta)])
                } else {
                    (f.up, f.side)
                };
                match f.shape {
                    Shape::Flat => self.flat(ui, x, y, block(up), WHITE),
                    Shape::Cube | Shape::Half => {
                        let faces = [
                            (block(up), None, [255; 3]),
                            (block(side), None, [255; 3]),
                            (block(side), None, [255; 3]),
                        ];
                        let height = if f.shape == Shape::Half { 0.5 } else { 1.0 };
                        self.cube(ui, x, y, faces, height);
                    }
                }
            }
        }
    }

    fn cube(
        &self,
        ui: &mut Ui,
        x: f32,
        y: f32,
        faces: [(Option<ItemTexture>, Option<ItemTexture>, [u8; 3]); 3],
        height: f32,
    ) {
        let (cx, cy) = (
            x + SIZE / 2.0,
            y + SIZE / 2.0 + (1.0 - height) * 0.25 * SCALE,
        );
        let top = height - 0.5;
        let project = |v: [f32; 3]| -> [f32; 2] {
            let (cos, sin) = (
                -std::f32::consts::FRAC_1_SQRT_2,
                -std::f32::consts::FRAC_1_SQRT_2,
            );
            let x1 = v[0] * cos + v[2] * sin;
            let z1 = -v[0] * sin + v[2] * cos;
            let (c30, s30) = (0.866_025_4_f32, 0.5_f32);
            let y2 = v[1] * c30 - z1 * s30;
            [cx + SCALE * x1, cy - SCALE * y2]
        };
        let low = -0.5;
        let shapes: [([[f32; 3]; 4], f32); 3] = [
            (
                [
                    [-0.5, top, -0.5],
                    [0.5, top, -0.5],
                    [0.5, top, 0.5],
                    [-0.5, top, 0.5],
                ],
                1.0,
            ),
            (
                [
                    [0.5, top, 0.5],
                    [0.5, top, -0.5],
                    [0.5, low, -0.5],
                    [0.5, low, 0.5],
                ],
                SHADE_LEFT,
            ),
            (
                [
                    [0.5, top, -0.5],
                    [-0.5, top, -0.5],
                    [-0.5, low, -0.5],
                    [0.5, low, -0.5],
                ],
                SHADE_RIGHT,
            ),
        ];
        for ((corners, shade), (base, overlay, tint_rgb)) in shapes.into_iter().zip(faces) {
            let points = corners.map(project);
            let color = |tinted: bool| -> Color {
                let t = if tinted { tint_rgb } else { [255; 3] };
                [
                    f32::from(t[0]) / 255.0 * shade,
                    f32::from(t[1]) / 255.0 * shade,
                    f32::from(t[2]) / 255.0 * shade,
                    1.0,
                ]
            };
            if let Some(tile) = base {
                ui.sprite_quad(
                    points,
                    Self::tile(tile),
                    color(tint_rgb != [255; 3] && overlay.is_none()),
                );
            }
            if let Some(tile) = overlay {
                ui.sprite_quad(points, Self::tile(tile), color(true));
            }
        }
    }

    pub fn draw_decorations(
        &self,
        ui: &mut Ui,
        font: &BitmapFont,
        x: f32,
        y: f32,
        stack: &ItemStack,
    ) {
        if stack.count > 1 {
            let text = stack.count.to_string();
            let width = font.width(&text);
            font.draw(ui, x + 19.0 - 2.0 - width, y + 6.0 + 3.0, &text, WHITE);
        }
        let max = items::max_damage(stack.item);
        if max > 0 && stack.damage > 0 {
            let damage = f32::from(stack.damage.min(max as i16));
            let ratio = 1.0 - damage / f32::from(max);
            let filled = (BAR_WIDTH * ratio).round();
            ui.rect(x + 2.0, y + 13.0, BAR_WIDTH, 2.0, rgb(0), 0.0);
            let hue = (ratio / 3.0).max(0.0);
            ui.rect(x + 2.0, y + 13.0, filled, 1.0, hue_color(hue), 0.0);
        }
    }

    pub fn draw_full(&self, ui: &mut Ui, font: &BitmapFont, x: f32, y: f32, stack: &ItemStack) {
        self.draw(ui, x, y, stack);
        self.draw_decorations(ui, font, x, y, stack);
    }
}

fn hue_color(hue: f32) -> Color {
    let h = hue * 6.0;
    let f = h - h.floor();
    let (r, g, b) = match h.floor() as i32 % 6 {
        0 => (1.0, f, 0.0),
        1 => (1.0 - f, 1.0, 0.0),
        2 => (0.0, 1.0, f),
        3 => (0.0, 1.0 - f, 1.0),
        4 => (f, 0.0, 1.0),
        _ => (1.0, 0.0, 1.0 - f),
    };
    [r, g, b, 1.0]
}
