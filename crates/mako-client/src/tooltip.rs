use mako_inventory::items::language_key;
use mako_protocol::nbt::{Nbt, read_root};
use mako_render::{Color, Ui, rgb, rgba};
use mako_world::{Enchantment, ItemStack};

use crate::{chat::Translations, font::BitmapFont};

const MAX_LORE_LINES: usize = 32;
const WHITE: u32 = 0xffffff;
const AQUA: u32 = 0x55ffff;
const GRAY: u32 = 0xaaaaaa;
const DARK_PURPLE: u32 = 0xaa00aa;
const ENCHANTED_BOOK: u16 = 403;
const MAX_STORED_ENCHANTMENTS: usize = 32;
const COLOR_CODES: [u32; 16] = [
    0x000000, 0x0000aa, 0x00aa00, 0x00aaaa, 0xaa0000, 0xaa00aa, 0xffaa00, 0xaaaaaa, 0x555555,
    0x5555ff, 0x55ff55, 0x55ffff, 0xff5555, 0xff55ff, 0xffff55, 0xffffff,
];
const ENCHANTMENTS: [(i16, &str); 25] = [
    (0, "protect.all"),
    (1, "protect.fire"),
    (2, "protect.fall"),
    (3, "protect.explosion"),
    (4, "protect.projectile"),
    (5, "oxygen"),
    (6, "waterWorker"),
    (7, "thorns"),
    (8, "waterWalker"),
    (16, "damage.all"),
    (17, "damage.undead"),
    (18, "damage.arthropods"),
    (19, "knockback"),
    (20, "fire"),
    (21, "lootBonus"),
    (32, "digging"),
    (33, "untouching"),
    (34, "durability"),
    (35, "lootBonusDigger"),
    (48, "arrowDamage"),
    (49, "arrowKnockback"),
    (50, "arrowFire"),
    (51, "arrowInfinite"),
    (61, "lootBonusFishing"),
    (62, "fishingSpeed"),
];

#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    pub text: String,
    pub color: Color,
}

#[derive(Debug, Default, PartialEq, Eq)]
struct Display {
    name: Option<String>,
    lore: Vec<String>,
    hide_flags: i32,
    stored_enchantments: Vec<Enchantment>,
}

fn display(stack: &ItemStack) -> Display {
    let Some(mut raw) = stack.raw_tag.as_deref() else {
        return Display::default();
    };
    let Ok(Some(tag)) = read_root(&mut raw) else {
        return Display::default();
    };
    let display = tag.get("display");
    let name = display.and_then(|tag| tag.str("Name")).map(str::to_owned);
    let lore = display
        .and_then(|tag| tag.get("Lore"))
        .and_then(Nbt::as_list)
        .into_iter()
        .flatten()
        .filter_map(Nbt::as_str)
        .take(MAX_LORE_LINES)
        .map(str::to_owned)
        .collect();
    let stored_enchantments = if stack.item == ENCHANTED_BOOK {
        tag.get("StoredEnchantments")
            .and_then(Nbt::as_list)
            .into_iter()
            .flatten()
            .filter_map(|tag| {
                Some(Enchantment {
                    id: i16::try_from(tag.int("id")?).ok()?,
                    level: i16::try_from(tag.int("lvl")?).ok()?,
                })
            })
            .take(MAX_STORED_ENCHANTMENTS)
            .collect()
    } else {
        Vec::new()
    };
    Display {
        name,
        lore,
        hide_flags: tag.int("HideFlags").unwrap_or(0),
        stored_enchantments,
    }
}

fn translate(lang: &Translations, key: &str) -> String {
    let json = serde_json::json!({ "translate": key }).to_string();
    crate::chat::plain(&crate::chat::parse(&json, lang))
}

fn enchantment_name(lang: &Translations, id: i16, level: i16) -> String {
    let name = ENCHANTMENTS.iter().find(|(i, _)| *i == id).map_or_else(
        || format!("Unknown {id}"),
        |(_, key)| translate(lang, &format!("enchantment.{key}")),
    );
    let level = if (1..=10).contains(&level) {
        translate(lang, &format!("enchantment.level.{level}"))
    } else {
        level.to_string()
    };
    format!("{name} {level}")
}

pub fn strip_codes(text: &str) -> String {
    let mut out = String::new();
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        if c == '\u{a7}' {
            chars.next();
        } else {
            out.push(c);
        }
    }
    out
}

pub fn code_color(text: &str, base: u32) -> u32 {
    let mut color = base;
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        if c == '\u{a7}'
            && let Some(code) = chars.next().and_then(|d| d.to_digit(16))
        {
            color = COLOR_CODES[code as usize];
        }
    }
    color
}

pub fn lines(stack: &ItemStack, lang: &Translations) -> Vec<Line> {
    let extra = display(stack);
    let enchanted = !stack.enchantments.is_empty();
    let base = if enchanted { AQUA } else { WHITE };
    let name = match &extra.name {
        Some(custom) => custom.clone(),
        None => match language_key(stack) {
            Some(key) => translate(lang, &key),
            None => format!("Item {}", stack.item),
        },
    };
    let mut out = vec![Line {
        color: rgb(code_color(&name, base)),
        text: strip_codes(&name),
    }];
    let enchants = if stack.item == ENCHANTED_BOOK && extra.hide_flags & 32 == 0 {
        extra.stored_enchantments.as_slice()
    } else if extra.hide_flags & 1 == 0 {
        stack.enchantments.as_slice()
    } else {
        &[]
    };
    for e in enchants {
        out.push(Line {
            text: enchantment_name(lang, e.id, e.level),
            color: rgb(GRAY),
        });
    }
    for lore in &extra.lore {
        out.push(Line {
            color: rgb(code_color(lore, DARK_PURPLE)),
            text: strip_codes(lore),
        });
    }
    out
}

pub fn draw_lines(ui: &mut Ui, font: &BitmapFont, lines: &[Line], x: f32, y: f32) {
    let (w, h) = ui.size();
    let width = lines
        .iter()
        .map(|l| font.width(&l.text))
        .fold(0.0, f32::max);
    let height = 8.0 + (lines.len().saturating_sub(1)) as f32 * 10.0 + 2.0;
    let mut left = x + 12.0;
    if left + width + 4.0 > w {
        left = x - 16.0 - width;
    }
    let left = left.max(4.0);
    let top = (y - 12.0).clamp(4.0, (h - height - 4.0).max(4.0));
    ui.rect(
        left - 3.0,
        top - 4.0,
        width + 6.0,
        height + 8.0,
        rgba(0x100010, 0.94),
        0.0,
    );
    ui.rect(
        left - 3.0,
        top - 4.0,
        width + 6.0,
        1.0,
        rgba(0x5000ff, 0.8),
        0.0,
    );
    ui.rect(
        left - 3.0,
        top + height + 3.0,
        width + 6.0,
        1.0,
        rgba(0x28007f, 0.8),
        0.0,
    );
    let mut at = top;
    for (i, line) in lines.iter().enumerate() {
        font.draw(ui, left, at, &line.text, line.color);
        at += if i == 0 { 12.0 } else { 10.0 };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lang() -> Translations {
        Translations::parse(
            "item.swordIron.name=Iron Sword\nenchantment.damage.all=Sharpness\nenchantment.level.2=II\n",
        )
    }

    fn sword() -> ItemStack {
        ItemStack {
            item: 267,
            count: 1,
            damage: 0,
            enchantments: Vec::new(),
            tag_hash: 0,
            raw_tag: None,
            dye: None,
        }
    }

    fn name(out: &mut Vec<u8>, text: &str) {
        out.extend((text.len() as u16).to_be_bytes());
        out.extend(text.as_bytes());
    }

    #[test]
    fn plain_item_shows_its_language_name() {
        let out = lines(&sword(), &lang());
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].text, "Iron Sword");
    }

    #[test]
    fn enchantments_use_numerals_from_the_language_file() {
        let mut stack = sword();
        stack.enchantments.push(Enchantment { id: 16, level: 2 });
        let out = lines(&stack, &lang());
        assert_eq!(out[0].color, rgb(AQUA));
        assert_eq!(out[1].text, "Sharpness II");
        stack.enchantments[0].level = 11;
        assert_eq!(lines(&stack, &lang())[1].text, "Sharpness 11");
    }

    #[test]
    fn custom_name_and_lore_come_from_the_tag() {
        let mut raw = vec![10];
        name(&mut raw, "");
        raw.push(10);
        name(&mut raw, "display");
        raw.push(8);
        name(&mut raw, "Name");
        name(&mut raw, "\u{a7}cBlade");
        raw.push(9);
        name(&mut raw, "Lore");
        raw.push(8);
        raw.extend(2i32.to_be_bytes());
        name(&mut raw, "\u{a7}9first");
        name(&mut raw, "second");
        raw.extend([0, 0]);
        let mut stack = sword();
        stack.tag_hash = 1;
        stack.raw_tag = Some(raw.into_boxed_slice());
        let out = lines(&stack, &lang());
        assert_eq!(out[0].text, "Blade");
        assert_eq!(out[0].color, rgb(0xff5555));
        assert_eq!(out[1].text, "first");
        assert_eq!(out[1].color, rgb(0x5555ff));
        assert_eq!(out[2].text, "second");
        assert_eq!(out[2].color, rgb(DARK_PURPLE));
    }

    #[test]
    fn broken_tags_are_ignored() {
        let mut stack = sword();
        stack.raw_tag = Some(vec![10, 0, 0, 9, 255].into_boxed_slice());
        assert_eq!(lines(&stack, &lang()).len(), 1);
    }
}
