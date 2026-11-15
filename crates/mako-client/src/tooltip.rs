use std::sync::atomic::{AtomicBool, Ordering};

use mako_inventory::items::{DYES, language_key};
use mako_protocol::nbt::{Nbt, read_root};
use mako_render::tile_mesh::pattern_file;
use mako_render::{Color, Ui, rgb, rgba};
use mako_world::item_data::max_damage;
use mako_world::{Enchantment, ItemStack};

use crate::chat::{self, Span, Translations};
use crate::font::{BitmapFont, Format};
use crate::hud_mods::POTIONS;
use crate::text::{draw_spans, spans_width};

const MAX_LORE_LINES: usize = 32;
const MAX_EFFECTS: usize = 32;
const MAX_PATTERN_LINES: usize = 6;
const WHITE: u32 = 0xffffff;
const AQUA: u32 = 0x55ffff;
const GRAY: u32 = 0xaaaaaa;
const BLUE: u32 = 0x5555ff;
const RED: u32 = 0xff5555;
const DARK_PURPLE: u32 = 0xaa00aa;
const DARK_GRAY: u32 = 0x555555;
const ENCHANTED_BOOK: u16 = 403;
const MAX_STORED_ENCHANTMENTS: usize = 32;
const POTION: u16 = 373;
const SPAWN_EGG: u16 = 383;
const BANNER: u16 = 425;
const SPLASH_BIT: u16 = 0x4000;
const DRINKABLE_BIT: u16 = 0x2000;
const AWKWARD_BIT: u16 = 0x10;
const THICK_BIT: u16 = 0x20;
const LEVEL_TWO_BIT: u16 = 0x20;
const EXTENDED_BIT: u16 = 0x40;
const MUNDANE_BIT: u16 = 0x40;
const HIDE_ADDITIONAL: i32 = 32;
const HARMFUL: [u8; 9] = [2, 4, 7, 9, 15, 17, 18, 19, 20];
// Name id, effect id, duration in ticks for regular, level II and extended.
const POTION_TYPES: [(u16, u8, [u32; 3]); 13] = [
    (1, 10, [900, 440, 1800]),
    (2, 1, [3600, 1800, 9600]),
    (3, 12, [3600, 0, 9600]),
    (4, 19, [900, 430, 1800]),
    (5, 6, [0, 0, 0]),
    (6, 16, [3600, 0, 9600]),
    (8, 18, [1800, 0, 4800]),
    (9, 5, [3600, 1800, 9600]),
    (10, 2, [1800, 0, 4800]),
    (11, 8, [3600, 1800, 9600]),
    (12, 7, [0, 0, 0]),
    (13, 13, [3600, 0, 9600]),
    (14, 14, [3600, 0, 9600]),
];
const EGGS: [(u16, &str); 22] = [
    (50, "Creeper"),
    (51, "Skeleton"),
    (52, "Spider"),
    (54, "Zombie"),
    (55, "Slime"),
    (56, "Ghast"),
    (57, "PigZombie"),
    (58, "Enderman"),
    (59, "CaveSpider"),
    (60, "Silverfish"),
    (61, "Blaze"),
    (62, "LavaSlime"),
    (90, "Pig"),
    (91, "Sheep"),
    (92, "Cow"),
    (93, "Chicken"),
    (94, "Squid"),
    (95, "Wolf"),
    (96, "MushroomCow"),
    (98, "Ozelot"),
    (100, "EntityHorse"),
    (120, "Villager"),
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
    pub spans: Vec<Span>,
}

impl Line {
    pub fn plain(text: String, color: Color) -> Self {
        let spans = vec![Span {
            text: text.clone(),
            color,
            format: Format::default(),
        }];
        Self { text, color, spans }
    }

    pub(crate) fn coded(raw: &str, start: (Color, Format)) -> Self {
        let spans = chat::legacy_from(raw, start, rgb(WHITE));
        let color = spans.last().map_or(start.0, |span| span.color);
        Self {
            text: chat::plain(&spans),
            color,
            spans,
        }
    }

    fn append(&mut self, text: String, color: Color) {
        self.text.push_str(&text);
        self.spans.push(Span {
            text,
            color,
            format: Format::default(),
        });
    }
}

#[derive(Debug, Default, PartialEq, Eq)]
struct Display {
    name: Option<String>,
    lore: Vec<String>,
    hide_flags: i32,
    stored_enchantments: Vec<Enchantment>,
}

fn tag_nbt(stack: &ItemStack) -> Option<Nbt> {
    let mut raw = stack.raw_tag.as_deref()?;
    read_root(&mut raw).ok().flatten()
}

fn display(stack: &ItemStack, tag: Option<&Nbt>) -> Display {
    let Some(tag) = tag else {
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

pub fn enchantment_name(lang: &Translations, id: i16, level: i16) -> String {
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

struct Effect {
    id: u8,
    amplifier: u8,
    ticks: u32,
}

fn brewed_effects(meta: u16) -> Vec<Effect> {
    if meta & (SPLASH_BIT | DRINKABLE_BIT) == 0 {
        return Vec::new();
    }
    let Some(&(_, id, ticks)) = POTION_TYPES.iter().find(|(name, _, _)| *name == meta & 15) else {
        return Vec::new();
    };
    let index = if meta & EXTENDED_BIT != 0 {
        2
    } else if meta & LEVEL_TWO_BIT != 0 {
        1
    } else {
        0
    };
    let ticks = ticks[index];
    let ticks = if meta & SPLASH_BIT != 0 {
        ticks * 3 / 4
    } else {
        ticks
    };
    vec![Effect {
        id,
        amplifier: u8::from(meta & LEVEL_TWO_BIT != 0),
        ticks,
    }]
}

fn custom_effects(nbt: &Nbt) -> Vec<Effect> {
    nbt.get("CustomPotionEffects")
        .and_then(Nbt::as_list)
        .map(|list| {
            list.iter()
                .take(MAX_EFFECTS)
                .filter_map(|entry| {
                    Some(Effect {
                        id: u8::try_from(entry.int("Id")?).ok()?,
                        amplifier: u8::try_from(entry.int("Amplifier").unwrap_or(0)).unwrap_or(0),
                        ticks: u32::try_from(entry.int("Duration").unwrap_or(0)).unwrap_or(0),
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

fn potion_key(id: u8) -> Option<&'static str> {
    POTIONS
        .iter()
        .find(|kind| kind.id == id)
        .map(|kind| kind.key)
}

fn duration(ticks: u32) -> String {
    let seconds = ticks / 20;
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

fn potency(lang: &Translations, amplifier: u8) -> String {
    if (1..=3).contains(&amplifier) {
        translate(lang, &format!("potion.potency.{amplifier}"))
    } else {
        (usize::from(amplifier) + 1).to_string()
    }
}

fn effect_line(lang: &Translations, effect: &Effect) -> Line {
    let name = potion_key(effect.id).map_or_else(
        || format!("Effect {}", effect.id),
        |key| translate(lang, key),
    );
    let name = if effect.amplifier == 0 {
        name
    } else {
        format!("{name} {}", potency(lang, effect.amplifier))
    };
    let text = if effect.ticks == 0 {
        name
    } else {
        format!("{name} ({})", duration(effect.ticks))
    };
    let color = if HARMFUL.contains(&effect.id) {
        RED
    } else {
        BLUE
    };
    Line::plain(text, rgb(color))
}

fn potion_name(lang: &Translations, meta: u16) -> Option<String> {
    if meta == 0 {
        return None;
    }
    let splash = if meta & SPLASH_BIT != 0 {
        format!("{} ", translate(lang, "potion.prefix.grenade"))
    } else {
        String::new()
    };
    if let Some(first) = brewed_effects(meta).first() {
        let key = potion_key(first.id)?;
        return Some(format!(
            "{splash}{}",
            translate(lang, &format!("{key}.postfix"))
        ));
    }
    let base = if meta & AWKWARD_BIT != 0 {
        "awkward"
    } else if meta & THICK_BIT != 0 {
        "thick"
    } else if meta & MUNDANE_BIT != 0 {
        "mundane"
    } else {
        return None;
    };
    Some(format!(
        "{splash}{} {}",
        translate(lang, &format!("potion.prefix.{base}")),
        translate(lang, "item.potion.name")
    ))
}

fn spawn_egg_name(lang: &Translations, meta: u16) -> Option<String> {
    let (_, entity) = EGGS.iter().find(|(id, _)| *id == meta)?;
    Some(format!(
        "{} {}",
        translate(lang, "item.monsterPlacer.name"),
        translate(lang, &format!("entity.{entity}.name"))
    ))
}

fn special_name(stack: &ItemStack, lang: &Translations) -> Option<String> {
    let meta = u16::try_from(stack.damage).ok()?;
    match stack.item {
        POTION => potion_name(lang, meta),
        SPAWN_EGG => spawn_egg_name(lang, meta),
        _ => None,
    }
}

fn banner_lines(lang: &Translations, nbt: &Nbt) -> Vec<Line> {
    nbt.get("BlockEntityTag")
        .and_then(|tag| tag.get("Patterns"))
        .and_then(Nbt::as_list)
        .map_or_else(Vec::new, |list| {
            list.iter()
                .filter_map(|entry| {
                    let file = pattern_file(entry.str("Pattern")?)?;
                    if file == "base" {
                        return None;
                    }
                    let color = DYES[usize::try_from(entry.int("Color")?).ok()? & 15];
                    Some(Line::plain(
                        translate(lang, &format!("item.banner.{file}.{color}")),
                        rgb(GRAY),
                    ))
                })
                .take(MAX_PATTERN_LINES)
                .collect()
        })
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

fn name_of(stack: &ItemStack, lang: &Translations, custom: Option<&String>) -> String {
    match custom {
        Some(custom) => custom.clone(),
        None => special_name(stack, lang).unwrap_or_else(|| match language_key(stack) {
            Some(key) => translate(lang, &key),
            None => format!("Item {}", stack.item),
        }),
    }
}

pub fn display_name(stack: &ItemStack, lang: &Translations) -> String {
    let tag = tag_nbt(stack);
    let extra = display(stack, tag.as_ref());
    name_of(stack, lang, extra.name.as_ref())
}

pub fn has_custom_name(stack: &ItemStack) -> bool {
    let tag = tag_nbt(stack);
    display(stack, tag.as_ref()).name.is_some()
}

static ADVANCED: AtomicBool = AtomicBool::new(false);

pub fn set_advanced(on: bool) {
    ADVANCED.store(on, Ordering::Relaxed);
}

pub fn advanced() -> bool {
    ADVANCED.load(Ordering::Relaxed)
}

pub fn has_subtypes(item: u16) -> bool {
    matches!(
        item,
        1 | 3
            | 5
            | 6
            | 12
            | 17
            | 18
            | 19
            | 24
            | 31
            | 35
            | 37
            | 38
            | 44
            | 95
            | 97
            | 98
            | 126
            | 139
            | 145
            | 155
            | 159
            | 160
            | 161
            | 162
            | 168
            | 171
            | 175
            | 179
            | 182
            | 263
            | 322
            | 349
            | 350
            | 351
            | 373
            | 383
            | 397
            | 425
    )
}

pub fn lines(stack: &ItemStack, lang: &Translations) -> Vec<Line> {
    lines_with(stack, lang, advanced())
}

pub fn lines_with(stack: &ItemStack, lang: &Translations, advanced: bool) -> Vec<Line> {
    let tag = tag_nbt(stack);
    let extra = display(stack, tag.as_ref());
    let meta = u16::try_from(stack.damage).unwrap_or(0);
    let enchanted = !stack.enchantments.is_empty();
    let base = if enchanted { AQUA } else { WHITE };
    let name = name_of(stack, lang, extra.name.as_ref());
    let start = Format {
        italic: extra.name.is_some(),
        ..Format::default()
    };
    let mut title = Line::coded(&name, (rgb(base), start));
    if advanced && !title.text.is_empty() {
        let suffix = if has_subtypes(stack.item) {
            format!(" (#{:04}/{})", stack.item, stack.damage)
        } else {
            format!(" (#{:04})", stack.item)
        };
        title.append(suffix, rgb(WHITE));
    }
    let mut out = vec![title];
    let enchants = if stack.item == ENCHANTED_BOOK && extra.hide_flags & 32 == 0 {
        extra.stored_enchantments.as_slice()
    } else if extra.hide_flags & 1 == 0 {
        stack.enchantments.as_slice()
    } else {
        &[]
    };
    for e in enchants {
        out.push(Line::plain(
            enchantment_name(lang, e.id, e.level),
            rgb(GRAY),
        ));
    }
    if stack.item == POTION && extra.hide_flags & HIDE_ADDITIONAL == 0 {
        let custom = tag.as_ref().map(custom_effects).unwrap_or_default();
        let effects = if custom.is_empty() {
            brewed_effects(meta)
        } else {
            custom
        };
        if effects.is_empty() && meta != 0 {
            out.push(Line::plain(translate(lang, "potion.empty"), rgb(GRAY)));
        }
        out.extend(effects.iter().map(|effect| effect_line(lang, effect)));
    }
    if stack.item == BANNER
        && extra.hide_flags & HIDE_ADDITIONAL == 0
        && let Some(tag) = &tag
    {
        out.extend(banner_lines(lang, tag));
    }
    for lore in &extra.lore {
        let italic = Format {
            italic: true,
            ..Format::default()
        };
        out.push(Line::coded(lore, (rgb(DARK_PURPLE), italic)));
    }
    if advanced {
        let max = max_damage(stack.item);
        if max > 0 && stack.damage > 0 {
            out.push(Line::plain(
                format!(
                    "Durability: {} / {max}",
                    i32::from(max) - i32::from(stack.damage)
                ),
                rgb(GRAY),
            ));
        }
        out.push(Line::plain(
            crate::chat_item::registry_name(stack.item).map_or_else(
                || format!("minecraft:{}", stack.item),
                |name| format!("minecraft:{name}"),
            ),
            rgb(DARK_GRAY),
        ));
        if let Some(Nbt::Compound(tags)) = &tag {
            out.push(Line::plain(
                format!("NBT: {} tag(s)", tags.len()),
                rgb(DARK_GRAY),
            ));
        }
    }
    out
}

pub fn draw_lines(ui: &mut Ui, font: &BitmapFont, lines: &[Line], x: f32, y: f32) {
    let (w, h) = ui.size();
    let width = lines
        .iter()
        .map(|l| spans_width(font, &l.spans))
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
        draw_spans(font, ui, (left, at), &line.spans, 1.0, true);
        at += if i == 0 { 12.0 } else { 10.0 };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mako_protocol::nbt::write_root;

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
    fn custom_names_and_lore_are_italic_and_plain_names_are_not() {
        let mut raw = vec![10];
        name(&mut raw, "");
        raw.push(10);
        name(&mut raw, "display");
        raw.push(8);
        name(&mut raw, "Name");
        name(&mut raw, "Blade");
        raw.push(9);
        name(&mut raw, "Lore");
        raw.push(8);
        raw.extend(1i32.to_be_bytes());
        name(&mut raw, "\u{a7}9first");
        raw.extend([0, 0]);
        let mut stack = sword();
        stack.tag_hash = 1;
        stack.raw_tag = Some(raw.into_boxed_slice());
        let out = lines(&stack, &lang());
        assert!(out[0].spans[0].format.italic);
        assert!(!out[1].spans[0].format.italic);
        assert!(!lines(&sword(), &lang())[0].spans[0].format.italic);
        let lore = &lines(&item_with_lore("plain"), &lang())[1];
        assert!(lore.spans[0].format.italic);
    }

    fn item_with_lore(text: &str) -> ItemStack {
        let mut raw = vec![10];
        name(&mut raw, "");
        raw.push(10);
        name(&mut raw, "display");
        raw.push(9);
        name(&mut raw, "Lore");
        raw.push(8);
        raw.extend(1i32.to_be_bytes());
        name(&mut raw, text);
        raw.extend([0, 0]);
        let mut stack = sword();
        stack.tag_hash = 1;
        stack.raw_tag = Some(raw.into_boxed_slice());
        stack
    }

    #[test]
    fn advanced_suffix_is_white_even_for_coloured_names() {
        let mut stack = sword();
        stack.enchantments.push(Enchantment { id: 16, level: 1 });
        let out = lines_with(&stack, &lang(), true);
        assert_eq!(out[0].spans[0].color, rgb(AQUA));
        assert_eq!(out[0].spans[1].color, rgb(WHITE));
        assert!(!out[0].spans[1].format.italic);
    }

    #[test]
    fn advanced_tooltips_add_the_item_id_and_registry_name() {
        let out = lines_with(&sword(), &lang(), true);
        assert_eq!(out[0].text, "Iron Sword (#0267)");
        assert_eq!(
            out.last().map(|l| l.text.as_str()),
            Some("minecraft:iron_sword")
        );
        assert_eq!(out.last().map(|l| l.color), Some(rgb(DARK_GRAY)));
        assert_eq!(lines_with(&sword(), &lang(), false).len(), 1);
    }

    #[test]
    fn advanced_tooltips_show_damage_values_and_durability() {
        let mut stack = sword();
        stack.damage = 50;
        let out = lines_with(&stack, &lang(), true);
        assert_eq!(out[1].text, "Durability: 200 / 250");
        assert_eq!(out[2].text, "minecraft:iron_sword");
        let wool = lines_with(&item(35, 14), &lang(), true);
        assert_eq!(wool[0].text, "tile.cloth.red.name (#0035/14)");
        assert!(
            !lines_with(&sword(), &lang(), true)
                .iter()
                .any(|l| l.text.starts_with("Durability"))
        );
    }

    #[test]
    fn advanced_tooltips_count_the_tags() {
        let mut raw = vec![10];
        name(&mut raw, "");
        raw.push(3);
        name(&mut raw, "RepairCost");
        raw.extend(1i32.to_be_bytes());
        raw.extend([0]);
        let mut stack = sword();
        stack.tag_hash = 1;
        stack.raw_tag = Some(raw.into_boxed_slice());
        let out = lines_with(&stack, &lang(), true);
        assert_eq!(out.last().map(|l| l.text.as_str()), Some("NBT: 1 tag(s)"));
    }

    #[test]
    fn broken_tags_are_ignored() {
        let mut stack = sword();
        stack.raw_tag = Some(vec![10, 0, 0, 9, 255].into_boxed_slice());
        assert_eq!(lines(&stack, &lang()).len(), 1);
    }

    fn item(item: u16, damage: i16) -> ItemStack {
        ItemStack {
            item,
            count: 1,
            damage,
            enchantments: Vec::new(),
            tag_hash: 0,
            raw_tag: None,
            dye: None,
        }
    }

    fn tagged(root: Nbt) -> Option<Box<[u8]>> {
        let mut out = Vec::new();
        write_root(&mut out, Some(&root));
        Some(out.into_boxed_slice())
    }

    fn brewing_lang() -> Translations {
        Translations::parse(
            "item.potion.name=Potion\nitem.emptyPotion.name=Water Bottle\nitem.monsterPlacer.name=Spawn\nentity.Creeper.name=Creeper\npotion.prefix.grenade=Splash\npotion.prefix.awkward=Awkward\npotion.prefix.mundane=Mundane\npotion.empty=No Effects\npotion.potency.1=II\npotion.moveSpeed=Speed\npotion.moveSpeed.postfix=Potion of Swiftness\npotion.poison=Poison\npotion.poison.postfix=Potion of Poison\npotion.heal=Instant Health\npotion.heal.postfix=Potion of Healing\nitem.banner.cross.red=Red Saltire\nitem.banner.stripe_bottom.red=Red Base Fess\n",
        )
    }

    #[test]
    fn potion_names_follow_the_damage_value() {
        let lang = brewing_lang();
        assert_eq!(
            lines(&item(POTION, 8194), &lang)[0].text,
            "Potion of Swiftness"
        );
        assert_eq!(
            lines(&item(POTION, 16386), &lang)[0].text,
            "Splash Potion of Swiftness"
        );
        assert_eq!(lines(&item(POTION, 16), &lang)[0].text, "Awkward Potion");
        assert_eq!(lines(&item(POTION, 64), &lang)[0].text, "Mundane Potion");
        assert_eq!(lines(&item(POTION, 0), &lang)[0].text, "Water Bottle");
    }

    #[test]
    fn potion_effect_lines_show_level_duration_and_harm() {
        let lang = brewing_lang();
        let level_two = lines(&item(POTION, 8226), &lang);
        assert_eq!(level_two[1].text, "Speed II (1:30)");
        assert_eq!(level_two[1].color, rgb(BLUE));
        let poison = lines(&item(POTION, 8196), &lang);
        assert_eq!(poison[1].text, "Poison (0:45)");
        assert_eq!(poison[1].color, rgb(RED));
        assert_eq!(lines(&item(POTION, 8258), &lang)[1].text, "Speed (8:00)");
        let splash = lines(&item(POTION, 16386), &lang);
        assert_eq!(splash[0].text, "Splash Potion of Swiftness");
        assert_eq!(splash[1].text, "Speed (2:15)");
        assert_eq!(lines(&item(POTION, 8197), &lang)[1].text, "Instant Health");
        assert_eq!(lines(&item(POTION, 16), &lang)[1].text, "No Effects");
    }

    #[test]
    fn custom_potion_effects_come_from_the_tag() {
        let lang = brewing_lang();
        let effect = Nbt::Compound(vec![
            ("Id".into(), Nbt::Byte(19)),
            ("Amplifier".into(), Nbt::Byte(1)),
            ("Duration".into(), Nbt::Int(600)),
        ]);
        let mut stack = item(POTION, 0);
        stack.raw_tag = tagged(Nbt::Compound(vec![(
            "CustomPotionEffects".into(),
            Nbt::List(vec![effect]),
        )]));
        let out = lines(&stack, &lang);
        assert_eq!(out[1].text, "Poison II (0:30)");
        assert_eq!(out[1].color, rgb(RED));
    }

    #[test]
    fn spawn_eggs_are_named_after_their_entity() {
        let lang = brewing_lang();
        assert_eq!(lines(&item(SPAWN_EGG, 50), &lang)[0].text, "Spawn Creeper");
        assert_eq!(lines(&item(SPAWN_EGG, 99), &lang)[0].text, "Spawn");
    }

    #[test]
    fn banner_patterns_list_colour_and_pattern_names() {
        let lang = brewing_lang();
        let pattern = |code: &str| {
            Nbt::Compound(vec![
                ("Color".into(), Nbt::Byte(1)),
                ("Pattern".into(), Nbt::String(code.into())),
            ])
        };
        let banner = |patterns: Vec<Nbt>| {
            tagged(Nbt::Compound(vec![(
                "BlockEntityTag".into(),
                Nbt::Compound(vec![("Patterns".into(), Nbt::List(patterns))]),
            )]))
        };
        let mut stack = item(BANNER, 0);
        stack.raw_tag = banner(vec![pattern("cr"), pattern("bs")]);
        let out = lines(&stack, &lang);
        assert_eq!(out[1].text, "Red Saltire");
        assert_eq!(out[1].color, rgb(GRAY));
        assert_eq!(out[2].text, "Red Base Fess");
        let mut many = item(BANNER, 0);
        many.raw_tag = banner(vec![pattern("bs"); 10]);
        assert_eq!(lines(&many, &lang).len(), 1 + MAX_PATTERN_LINES);
    }
}
