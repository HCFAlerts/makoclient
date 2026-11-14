use mako_assets::{GuiAtlas, ICON, ItemModel, ItemModels};
use mako_render::projectiles::SpriteLayer;
use mako_render::tile_mesh::dye_color;
use mako_render::{Color, HeldItem, Ui, rgb};
use mako_world::item_data::{durability, item_model};
use mako_world::{ItemStack, Worn};

use crate::font::BitmapFont;

const WHITE: u32 = 0xffffff;
const COUNT_RED: u32 = 0xff5555;
const LEATHER: u32 = 0xa06540;
const WATER_BOTTLE: u32 = 0x385dc6;
const SPRUCE_LEAVES: u32 = 0x619961;
const BIRCH_LEAVES: u32 = 0x80a755;
const BASIC_FOLIAGE: u32 = 0x48b518;
const LILY_PAD: u32 = 0x71c35c;

#[derive(Debug, Clone, Default)]
pub struct ItemIcons {
    models: ItemModels,
    grass: u32,
    foliage: u32,
}

fn shaded(color: u32, shade: f32) -> Color {
    let c = rgb(color);
    [c[0] * shade, c[1] * shade, c[2] * shade, 1.0]
}

fn banner_color(damage: i16) -> u32 {
    let [r, g, b] = dye_color((damage & 15) as u8);
    (((r * 255.0) as u32) << 16) | (((g * 255.0) as u32) << 8) | (b * 255.0) as u32
}

fn potion_color(damage: i16) -> u32 {
    match damage & 15 {
        1 => 0xcd5cab,
        2 => 0x7cafc6,
        3 => 0xe49a3a,
        4 => 0x4e9331,
        5 => 0xf82423,
        6 => 0x1f1fa1,
        8 => 0x484d48,
        9 => 0x932423,
        10 => 0x5a6c81,
        11 => 0x22ff4c,
        12 => 0x430a09,
        13 => 0x2e5299,
        14 => 0x7f8392,
        _ => WATER_BOTTLE,
    }
}

impl ItemIcons {
    pub fn new(models: ItemModels, atlas: &GuiAtlas) -> Self {
        Self {
            models,
            grass: atlas.grass,
            foliage: atlas.foliage,
        }
    }

    pub fn held(&self, worn: &Worn) -> Option<HeldItem<'_>> {
        let name = item_model(worn.item, worn.damage)?;
        self.held_named(name, worn)
    }

    pub fn held_named(&self, name: &str, worn: &Worn) -> Option<HeldItem<'_>> {
        let model = self.models.held(name)?;
        let mut tints = [[1.0; 4]; 5];
        for (layer, tint) in tints.iter_mut().enumerate() {
            let color = self.tint_for(worn.item, worn.damage, worn.dye, layer as u8);
            *tint = shaded(color, 1.0);
        }
        Some(HeldItem {
            model,
            enchanted: worn.enchanted,
            tints,
        })
    }

    pub fn sprite_layers(&self, item: u16, damage: i16) -> impl Iterator<Item = SpriteLayer> + '_ {
        let layers = match item_model(item, damage).and_then(|n| self.models.get(n)) {
            Some(ItemModel::Flat(layers)) => layers.as_slice(),
            _ => &[],
        };
        layers.iter().map(move |layer| SpriteLayer {
            icon: layer.icon,
            color: shaded(self.tint_for(item, damage, None, layer.tint), 1.0),
        })
    }

    fn tint(&self, stack: &ItemStack, layer: u8) -> u32 {
        self.tint_for(stack.item, stack.damage, stack.dye, layer)
    }

    fn tint_for(&self, item: u16, damage: i16, dye: Option<u32>, layer: u8) -> u32 {
        match (item, layer) {
            (2, _) => self.grass,
            (18, _) => match damage & 3 {
                1 => SPRUCE_LEAVES,
                2 => BIRCH_LEAVES,
                _ => self.foliage,
            },
            (161, _) => self.foliage,
            (31, _) if damage != 0 => self.grass,
            (175, _) if matches!(damage, 2 | 3) => self.grass,
            (425, 0) => banner_color(damage),
            (106, _) => BASIC_FOLIAGE,
            (111, _) => LILY_PAD,
            (298..=301, 0) => dye.unwrap_or(LEATHER),
            (373, 0) => potion_color(damage),
            _ => WHITE,
        }
    }

    pub fn draw(&self, ui: &mut Ui, x: f32, y: f32, stack: &ItemStack) {
        let Some(model) = item_model(stack.item, stack.damage).and_then(|n| self.models.get(n))
        else {
            return;
        };
        match model {
            ItemModel::Flat(layers) => {
                for layer in layers {
                    let color = shaded(self.tint(stack, layer.tint), 1.0);
                    let src = [layer.icon[0], layer.icon[1], ICON as f32, ICON as f32];
                    ui.sprite(x, y, ICON as f32, ICON as f32, src, color);
                }
            }
            ItemModel::Block(quads) => {
                for quad in quads {
                    let tint = if quad.tinted {
                        self.tint(stack, 0)
                    } else {
                        WHITE
                    };
                    ui.quad(x, y, &quad.pos, &quad.uv, shaded(tint, quad.shade));
                }
            }
        }
    }

    pub fn draw_overlay(&self, ui: &mut Ui, font: &BitmapFont, x: f32, y: f32, stack: &ItemStack) {
        if stack.count != 1 {
            let mut buf = [0u8; 12];
            let text = format_count(i32::from(stack.count), &mut buf);
            let color = if stack.count < 1 { COUNT_RED } else { WHITE };
            font.draw(ui, x + 17.0 - font.width(text), y + 9.0, text, rgb(color));
        }
        if let Some(worn) = durability(stack.item, stack.damage) {
            let filled = (13.0 - worn * 13.0).round().clamp(0.0, 13.0) as f32;
            let health = (255.0 - worn * 255.0).round() as i32;
            let dark = [
                ((255 - health) / 4).clamp(0, 255) as f32 / 255.0,
                0.25,
                0.0,
                1.0,
            ];
            let bar = [
                (255 - health).clamp(0, 255) as f32 / 255.0,
                health.clamp(0, 255) as f32 / 255.0,
                0.0,
                1.0,
            ];
            ui.rect(x + 2.0, y + 13.0, 13.0, 2.0, rgb(0), 0.0);
            ui.rect(x + 2.0, y + 13.0, 12.0, 1.0, dark, 0.0);
            ui.rect(x + 2.0, y + 13.0, filled, 1.0, bar, 0.0);
        }
    }
}

fn format_count(count: i32, buf: &mut [u8; 12]) -> &str {
    let negative = count < 0;
    let mut n = count.unsigned_abs();
    let mut at = buf.len();
    loop {
        at -= 1;
        buf[at] = b'0' + (n % 10) as u8;
        n /= 10;
        if n == 0 {
            break;
        }
    }
    if negative {
        at -= 1;
        buf[at] = b'-';
    }
    std::str::from_utf8(&buf[at..]).unwrap_or("?")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_format_without_allocating() {
        let mut buf = [0u8; 12];
        assert_eq!(format_count(64, &mut buf), "64");
        assert_eq!(format_count(0, &mut buf), "0");
        assert_eq!(format_count(-128, &mut buf), "-128");
        assert_eq!(format_count(i32::MIN, &mut buf), "-2147483648");
    }

    #[test]
    fn tints_follow_item_kind() {
        let icons = ItemIcons {
            models: ItemModels::default(),
            grass: 0x123456,
            foliage: 0x654321,
        };
        assert_eq!(icons.tint(&ItemStack::new(2, 1, 0), 0), 0x123456);
        assert_eq!(icons.tint(&ItemStack::new(18, 1, 1), 0), SPRUCE_LEAVES);
        assert_eq!(icons.tint(&ItemStack::new(18, 1, 4), 0), 0x654321);
        assert_eq!(icons.tint(&ItemStack::new(31, 1, 0), 0), WHITE);
        assert_eq!(icons.tint(&ItemStack::new(31, 1, 1), 0), 0x123456);
        assert_eq!(icons.tint(&ItemStack::new(298, 1, 0), 0), LEATHER);
        assert_eq!(icons.tint(&ItemStack::new(298, 1, 0), 1), WHITE);
        assert_eq!(icons.tint(&ItemStack::new(373, 1, 16421), 0), 0xf82423);
        assert_eq!(icons.tint(&ItemStack::new(373, 1, 0), 1), WHITE);
        assert_eq!(icons.tint(&ItemStack::new(1, 1, 0), 0), WHITE);
    }

    #[test]
    fn unknown_items_draw_nothing() {
        let icons = ItemIcons::default();
        let mut ui = Ui::new();
        ui.begin(100, 100, 1.0);
        icons.draw(&mut ui, 0.0, 0.0, &ItemStack::new(1, 1, 0));
        let font = BitmapFont::from_atlas(&[]);
        icons.draw_overlay(&mut ui, &font, 0.0, 0.0, &ItemStack::new(276, 1, 500));
        icons.draw_overlay(&mut ui, &font, 0.0, 0.0, &ItemStack::new(1, 64, 0));
    }

    #[test]
    #[ignore]
    fn real_jar_has_a_model_for_every_table_entry() {
        let mut jar = mako_assets::MinecraftDir::locate()
            .unwrap()
            .version("1.8.9")
            .unwrap();
        let atlas = jar.gui_atlas().unwrap();
        let models = jar.item_models(&atlas.icons, &atlas.image.rgba, atlas.image.width);
        let entity_rendered = [
            "chest",
            "trapped_chest",
            "ender_chest",
            "banner",
            "skull_skeleton",
            "skull_wither",
            "skull_zombie",
            "skull_char",
            "skull_creeper",
        ];
        let mut missing = Vec::new();
        let mut checked = 0;
        for id in 0..2300u16 {
            for damage in 0..16 {
                let Some(name) = item_model(id, damage) else {
                    continue;
                };
                checked += 1;
                if models.get(name).is_none() && !entity_rendered.contains(&name) {
                    missing.push(format!("{id}:{damage} {name}"));
                }
            }
        }
        assert!(checked > 400, "{checked}");
        assert!(missing.is_empty(), "no model for {missing:?}");
        for name in ["stone", "grass", "oak_fence", "oak_stairs"] {
            assert!(matches!(models.get(name), Some(ItemModel::Block(q)) if !q.is_empty()));
        }
        for name in ["diamond_sword", "torch", "bottle_splash", "leather_helmet"] {
            assert!(matches!(models.get(name), Some(ItemModel::Flat(l)) if !l.is_empty()));
        }
        println!("{} icons, {} models", atlas.icons.len(), models.len());
    }
}
