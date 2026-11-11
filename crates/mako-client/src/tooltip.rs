use mako_inventory::items::language_key;
use mako_render::{Color, rgb};
use mako_world::ItemStack;

use crate::chat::Translations;

const MAX_DEPTH: usize = 16;
const MAX_LORE_LINES: usize = 32;
const WHITE: u32 = 0xffffff;
const AQUA: u32 = 0x55ffff;
const GRAY: u32 = 0xaaaaaa;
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
}

struct Reader<'a> {
    data: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let end = self.at.checked_add(n)?;
        let out = self.data.get(self.at..end)?;
        self.at = end;
        Some(out)
    }

    fn u8(&mut self) -> Option<u8> {
        self.take(1).map(|b| b[0])
    }

    fn u16(&mut self) -> Option<usize> {
        self.take(2).map(|b| usize::from(u16::from_be_bytes([b[0], b[1]])))
    }

    fn i32(&mut self) -> Option<usize> {
        let b = self.take(4)?;
        usize::try_from(i32::from_be_bytes([b[0], b[1], b[2], b[3]])).ok()
    }

    fn string(&mut self) -> Option<String> {
        let len = self.u16()?;
        Some(String::from_utf8_lossy(self.take(len)?).into_owned())
    }

    fn skip(&mut self, tag: u8, depth: usize) -> Option<()> {
        if depth > MAX_DEPTH {
            return None;
        }
        match tag {
            1 => self.take(1).map(drop),
            2 => self.take(2).map(drop),
            3 | 5 => self.take(4).map(drop),
            4 | 6 => self.take(8).map(drop),
            7 => {
                let n = self.i32()?;
                self.take(n).map(drop)
            }
            8 => self.string().map(drop),
            9 => {
                let element = self.u8()?;
                let n = self.i32()?;
                for _ in 0..n {
                    self.skip(element, depth + 1)?;
                }
                Some(())
            }
            10 => loop {
                let tag = self.u8()?;
                if tag == 0 {
                    return Some(());
                }
                self.string()?;
                self.skip(tag, depth + 1)?;
            },
            11 => {
                let n = self.i32()?;
                self.take(n.checked_mul(4)?).map(drop)
            }
            _ => None,
        }
    }

    fn display(&mut self, out: &mut Display) -> Option<()> {
        loop {
            let tag = self.u8()?;
            if tag == 0 {
                return Some(());
            }
            let name = self.string()?;
            match (name.as_str(), tag) {
                ("Name", 8) => out.name = Some(self.string()?),
                ("Lore", 9) => {
                    let element = self.u8()?;
                    let n = self.i32()?;
                    for _ in 0..n {
                        if element == 8 {
                            let line = self.string()?;
                            if out.lore.len() < MAX_LORE_LINES {
                                out.lore.push(line);
                            }
                        } else {
                            self.skip(element, 1)?;
                        }
                    }
                }
                _ => self.skip(tag, 1)?,
            }
        }
    }

    fn root(&mut self) -> Option<Display> {
        let mut out = Display::default();
        if self.u8()? != 10 {
            return None;
        }
        self.string()?;
        loop {
            let tag = self.u8()?;
            if tag == 0 {
                return Some(out);
            }
            let name = self.string()?;
            if name == "display" && tag == 10 {
                self.display(&mut out)?;
            } else {
                self.skip(tag, 1)?;
            }
        }
    }
}

fn display(stack: &ItemStack) -> Display {
    stack
        .raw_tag
        .as_deref()
        .and_then(|raw| Reader { data: raw, at: 0 }.root())
        .unwrap_or_default()
}

fn translate(lang: &Translations, key: &str) -> String {
    let json = serde_json::json!({ "translate": key }).to_string();
    crate::chat::plain(&crate::chat::parse(&json, lang))
}

fn enchantment_name(lang: &Translations, id: i16, level: i16) -> String {
    let name = ENCHANTMENTS
        .iter()
        .find(|(i, _)| *i == id)
        .map_or_else(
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
    for e in &stack.enchantments {
        out.push(Line {
            text: enchantment_name(lang, e.id, e.level),
            color: rgb(GRAY),
        });
    }
    for lore in &extra.lore {
        out.push(Line {
            color: rgb(code_color(lore, GRAY)),
            text: strip_codes(lore),
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use mako_world::Enchantment;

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
        assert_eq!(out[2].color, rgb(GRAY));
    }

    #[test]
    fn broken_tags_are_ignored() {
        let mut stack = sword();
        stack.raw_tag = Some(vec![10, 0, 0, 9, 255].into_boxed_slice());
        assert_eq!(lines(&stack, &lang()).len(), 1);
    }
}
