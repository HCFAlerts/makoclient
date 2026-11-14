use mako_protocol::codec::{write_i8, write_i16};
use mako_protocol::nbt::{Nbt, read_root, write_root};
use mako_protocol::slot::read_slot;
use mako_world::ItemStack;

const LEATHER_ARMOR: [u16; 4] = [298, 299, 300, 301];
const DYE: u16 = 351;
const PAPER: u16 = 339;
const GUNPOWDER: u16 = 289;
const FIREWORK_STAR: u16 = 402;
const FIRE_CHARGE: u16 = 385;
const GOLD_NUGGET: u16 = 371;
const FEATHER: u16 = 288;
const SKULL: u16 = 397;
const DIAMOND: u16 = 264;
const GLOWSTONE_DUST: u16 = 348;
const BANNER: u16 = 425;
const FILLED_MAP: u16 = 358;
const WRITTEN_BOOK: u16 = 387;
const WRITABLE_BOOK: u16 = 386;
const MAX_PATTERNS: usize = 6;

const SHEEP_RGB: [[f32; 3]; 16] = [
    [0.1, 0.1, 0.1],
    [0.6, 0.2, 0.2],
    [0.4, 0.5, 0.2],
    [0.4, 0.3, 0.2],
    [0.2, 0.3, 0.7],
    [0.5, 0.25, 0.7],
    [0.3, 0.5, 0.6],
    [0.6, 0.6, 0.6],
    [0.3, 0.3, 0.3],
    [0.95, 0.5, 0.65],
    [0.5, 0.8, 0.1],
    [0.9, 0.9, 0.2],
    [0.4, 0.6, 0.85],
    [0.7, 0.3, 0.85],
    [0.85, 0.5, 0.2],
    [1.0, 1.0, 1.0],
];

const FIREWORK_COLORS: [i32; 16] = [
    1_908_001, 11_743_532, 3_887_386, 5_320_730, 2_437_522, 8_073_150, 2_651_799, 11_250_603,
    4_408_131, 14_188_952, 4_312_372, 14_602_026, 6_719_955, 12_801_229, 15_435_844, 15_790_320,
];

const LAYER_PATTERNS: &[(&str, [&str; 3])] = &[
    ("bl", ["   ", "   ", "#  "]),
    ("br", ["   ", "   ", "  #"]),
    ("tl", ["#  ", "   ", "   "]),
    ("tr", ["  #", "   ", "   "]),
    ("bs", ["   ", "   ", "###"]),
    ("ts", ["###", "   ", "   "]),
    ("ls", ["#  ", "#  ", "#  "]),
    ("rs", ["  #", "  #", "  #"]),
    ("cs", [" # ", " # ", " # "]),
    ("ms", ["   ", "###", "   "]),
    ("drs", ["#  ", " # ", "  #"]),
    ("dls", ["  #", " # ", "#  "]),
    ("ss", ["# #", "# #", "   "]),
    ("cr", ["# #", " # ", "# #"]),
    ("sc", [" # ", "###", " # "]),
    ("bt", ["   ", " # ", "# #"]),
    ("tt", ["# #", " # ", "   "]),
    ("bts", ["   ", "# #", " # "]),
    ("tts", [" # ", "# #", "   "]),
    ("ld", ["## ", "#  ", "   "]),
    ("rd", ["   ", "  #", " ##"]),
    ("lud", ["   ", "#  ", "## "]),
    ("rud", [" ##", "  #", "   "]),
    ("mc", ["   ", " # ", "   "]),
    ("mr", [" # ", "# #", " # "]),
    ("vh", ["## ", "## ", "## "]),
    ("hh", ["###", "###", "   "]),
    ("vhr", [" ##", " ##", " ##"]),
    ("hhb", ["   ", "###", "###"]),
    ("bo", ["###", "# #", "###"]),
    ("gra", ["# #", " # ", " # "]),
    ("gru", [" # ", " # ", "# #"]),
];

const ITEM_PATTERNS: &[(&str, u16, i16)] = &[
    ("cbo", 106, 0),
    ("cre", SKULL, 4),
    ("bri", 45, 0),
    ("sku", SKULL, 1),
    ("flo", 38, 8),
    ("moj", 322, 1),
];

type Entries = Vec<(String, Nbt)>;

pub(crate) fn tag_entries(stack: &ItemStack) -> Entries {
    let Some(mut raw) = stack.raw_tag.as_deref() else {
        return Vec::new();
    };
    match read_root(&mut raw) {
        Ok(Some(Nbt::Compound(entries))) => entries,
        _ => Vec::new(),
    }
}

fn set(entries: &mut Entries, key: &str, value: Nbt) {
    match entries.iter_mut().find(|(k, _)| k == key) {
        Some((_, slot)) => *slot = value,
        None => entries.push((key.to_owned(), value)),
    }
}

fn compound_in(entries: &mut Entries, key: &str) -> Entries {
    match entries.iter().position(|(k, _)| k == key) {
        Some(at) => match entries.remove(at).1 {
            Nbt::Compound(inner) => inner,
            _ => Vec::new(),
        },
        None => Vec::new(),
    }
}

fn int_of(entries: &Entries, key: &str) -> Option<i32> {
    entries.iter().find(|(k, _)| k == key)?.1.as_int()
}

pub(crate) fn build(item: u16, count: u8, damage: i16, tag: Entries) -> Option<ItemStack> {
    let mut bytes = Vec::new();
    write_i16(&mut bytes, item as i16);
    write_i8(&mut bytes, count as i8);
    write_i16(&mut bytes, damage);
    if tag.is_empty() {
        bytes.push(0);
    } else {
        write_root(&mut bytes, Some(&Nbt::Compound(tag)));
    }
    read_slot(&mut bytes.as_slice()).ok().flatten()
}

fn rebuilt(source: &ItemStack, tag: Entries) -> Option<ItemStack> {
    build(source.item, 1, source.damage, tag)
}

fn dye_index(stack: &ItemStack) -> Option<usize> {
    (stack.item == DYE)
        .then(|| usize::try_from(stack.damage).ok().filter(|&d| d < 16))
        .flatten()
}

pub fn armor_dye(grid: &[Option<ItemStack>]) -> Option<ItemStack> {
    let mut armor = None;
    let mut dyes = Vec::new();
    for stack in grid.iter().flatten() {
        if LEATHER_ARMOR.contains(&stack.item) {
            if armor.is_some() {
                return None;
            }
            armor = Some(stack);
        } else {
            dyes.push(dye_index(stack)?);
        }
    }
    let armor = armor?;
    if dyes.is_empty() {
        return None;
    }
    let (mut red, mut green, mut blue, mut peak, mut count) = (0i32, 0i32, 0i32, 0i32, 0i32);
    if let Some(color) = armor.dye {
        let r = ((color >> 16 & 255) as f32 / 255.0 * 255.0) as i32;
        let g = ((color >> 8 & 255) as f32 / 255.0 * 255.0) as i32;
        let b = ((color & 255) as f32 / 255.0 * 255.0) as i32;
        peak += r.max(g).max(b);
        red += r;
        green += g;
        blue += b;
        count += 1;
    }
    for index in dyes {
        let rgb = SHEEP_RGB[index];
        let r = (rgb[0] * 255.0) as i32;
        let g = (rgb[1] * 255.0) as i32;
        let b = (rgb[2] * 255.0) as i32;
        peak += r.max(g).max(b);
        red += r;
        green += g;
        blue += b;
        count += 1;
    }
    red /= count;
    green /= count;
    blue /= count;
    let average_peak = peak as f32 / count as f32;
    let top = red.max(green).max(blue) as f32;
    let red = (red as f32 * average_peak / top) as i32;
    let green = (green as f32 * average_peak / top) as i32;
    let blue = (blue as f32 * average_peak / top) as i32;
    let color = (((red << 8) + green) << 8) + blue;
    let mut tag = tag_entries(armor);
    let mut display = compound_in(&mut tag, "display");
    set(&mut display, "color", Nbt::Int(color));
    set(&mut tag, "display", Nbt::Compound(display));
    rebuilt(armor, tag)
}

fn star_explosion(stack: &ItemStack) -> Option<Entries> {
    let mut tag = tag_entries(stack);
    match tag.iter().position(|(k, _)| k == "Explosion") {
        Some(at) => match tag.remove(at).1 {
            Nbt::Compound(inner) => Some(inner),
            _ => None,
        },
        None => Some(Vec::new()),
    }
}

pub fn firework(grid: &[Option<ItemStack>]) -> Option<ItemStack> {
    let mut paper = 0;
    let mut gunpowder = 0;
    let mut stars = Vec::new();
    let mut dyes = Vec::new();
    let mut shape = None;
    let mut trail = false;
    let mut twinkle = false;
    let mut other_shape = false;
    for stack in grid.iter().flatten() {
        match stack.item {
            PAPER => paper += 1,
            GUNPOWDER => gunpowder += 1,
            FIREWORK_STAR => stars.push(stack),
            FIRE_CHARGE | GOLD_NUGGET | FEATHER | SKULL => {
                let kind = match stack.item {
                    FIRE_CHARGE => 1,
                    GOLD_NUGGET => 2,
                    SKULL => 3,
                    _ => 4,
                };
                if shape.replace(kind).is_some() {
                    other_shape = true;
                }
            }
            DIAMOND => {
                if trail {
                    return None;
                }
                trail = true;
            }
            GLOWSTONE_DUST => {
                if twinkle {
                    return None;
                }
                twinkle = true;
            }
            _ => dyes.push(dye_index(stack)?),
        }
    }
    let extras = shape.is_some() || trail || twinkle;
    if other_shape {
        return None;
    }
    if paper == 1 && (1..=3).contains(&gunpowder) && dyes.is_empty() && !extras {
        let mut explosions = Vec::new();
        for star in &stars {
            if let Some(inner) = star_explosion(star)
                && !inner.is_empty()
            {
                explosions.push(Nbt::Compound(inner));
            }
        }
        let mut fireworks = vec![("Flight".to_owned(), Nbt::Byte(gunpowder as i8))];
        if !explosions.is_empty() {
            fireworks.push(("Explosions".to_owned(), Nbt::List(explosions)));
        }
        let tag = vec![("Fireworks".to_owned(), Nbt::Compound(fireworks))];
        return build(FIREWORK_ROCKET, 3, 0, tag);
    }
    if paper == 0 && stars.is_empty() && gunpowder == 1 && !dyes.is_empty() {
        let colors = dyes.iter().map(|&d| FIREWORK_COLORS[d]).collect();
        let mut explosion = Vec::new();
        if trail {
            explosion.push(("Trail".to_owned(), Nbt::Byte(1)));
        }
        if twinkle {
            explosion.push(("Flicker".to_owned(), Nbt::Byte(1)));
        }
        explosion.push((
            "Type".to_owned(),
            Nbt::Byte(shape.map_or(0, |kind| kind as i8)),
        ));
        explosion.push(("Colors".to_owned(), Nbt::Ints(colors)));
        let tag = vec![("Explosion".to_owned(), Nbt::Compound(explosion))];
        return build(FIREWORK_STAR, 1, 0, tag);
    }
    if paper == 0 && gunpowder == 0 && stars.len() == 1 && !dyes.is_empty() && !extras {
        let star = stars[0];
        let mut tag = tag_entries(star);
        let mut explosion = star_explosion(star)?;
        let fade = dyes.iter().map(|&d| FIREWORK_COLORS[d]).collect();
        set(&mut explosion, "FadeColors", Nbt::Ints(fade));
        tag.retain(|(k, _)| k != "Explosion");
        tag.push(("Explosion".to_owned(), Nbt::Compound(explosion)));
        return rebuilt(star, tag).map(|mut out| {
            out.damage = star.damage;
            out
        });
    }
    None
}

const FIREWORK_ROCKET: u16 = 401;

fn patterns_of(stack: &ItemStack) -> Vec<Nbt> {
    let mut tag = tag_entries(stack);
    let mut entity = compound_in(&mut tag, "BlockEntityTag");
    match entity.iter().position(|(k, _)| k == "Patterns") {
        Some(at) => match entity.remove(at).1 {
            Nbt::List(list) => list,
            _ => Vec::new(),
        },
        None => Vec::new(),
    }
}

fn with_patterns(banner: &ItemStack, patterns: Vec<Nbt>) -> Option<ItemStack> {
    let mut tag = tag_entries(banner);
    let mut entity = compound_in(&mut tag, "BlockEntityTag");
    set(&mut entity, "Patterns", Nbt::List(patterns));
    set(&mut tag, "BlockEntityTag", Nbt::Compound(entity));
    rebuilt(banner, tag)
}

pub fn banner_copy_source(grid: &[Option<ItemStack>]) -> Option<usize> {
    let mut with = None;
    let mut without = None;
    for (index, cell) in grid.iter().enumerate() {
        let Some(stack) = cell else { continue };
        if stack.item != BANNER {
            return None;
        }
        let slot = if patterns_of(stack).is_empty() {
            &mut without
        } else {
            &mut with
        };
        if slot.replace((index, stack.damage)).is_some() {
            return None;
        }
    }
    let (index, base) = with?;
    (without?.1 == base).then_some(index)
}

pub fn banner_copy(grid: &[Option<ItemStack>]) -> Option<ItemStack> {
    let source = grid.get(banner_copy_source(grid)?)?.as_ref()?;
    let patterns = patterns_of(source);
    with_patterns(source, patterns)
}

pub fn banner_pattern(grid: &[Option<ItemStack>], columns: usize) -> Option<ItemStack> {
    let mut banner = None;
    for stack in grid.iter().flatten() {
        if stack.item == BANNER {
            if banner.is_some() {
                return None;
            }
            banner = Some(stack);
        }
    }
    let banner = banner?;
    let mut patterns = patterns_of(banner);
    if patterns.len() >= MAX_PATTERNS {
        return None;
    }
    let (code, color) = layered(grid, columns).or_else(|| itemised(grid))?;
    patterns.push(Nbt::Compound(vec![
        ("Pattern".to_owned(), Nbt::String(code.to_owned())),
        ("Color".to_owned(), Nbt::Int(color)),
    ]));
    with_patterns(banner, patterns)
}

fn layered(grid: &[Option<ItemStack>], columns: usize) -> Option<(&'static str, i32)> {
    LAYER_PATTERNS.iter().find_map(|(code, rows)| {
        let mut color = None;
        for (row, layer) in rows.iter().enumerate() {
            for column in 0..3 {
                let wanted = layer.as_bytes()[column] == b'#';
                let cell = if column < columns && row < columns {
                    grid.get(column + row * columns)?.as_ref()
                } else {
                    None
                };
                match cell {
                    Some(stack) if stack.item != BANNER => {
                        let dye = dye_index(stack)? as i32;
                        if !wanted || color.is_some_and(|c| c != dye) {
                            return None;
                        }
                        color = Some(dye);
                    }
                    _ if wanted => return None,
                    _ => {}
                }
            }
        }
        Some((*code, color?))
    })
}

fn itemised(grid: &[Option<ItemStack>]) -> Option<(&'static str, i32)> {
    ITEM_PATTERNS.iter().find_map(|(code, item, damage)| {
        let mut color = None;
        let mut found = false;
        for stack in grid.iter().flatten() {
            if stack.item == *item && stack.damage == *damage && !found {
                found = true;
            } else if stack.item != BANNER {
                let dye = dye_index(stack)? as i32;
                if color.is_some_and(|c| c != dye) {
                    return None;
                }
                color = Some(dye);
            }
        }
        found.then_some(())?;
        Some((*code, color?))
    })
}

fn generation(entries: &Entries) -> i32 {
    int_of(entries, "generation").unwrap_or(0)
}

pub fn book_cloning_source(grid: &[Option<ItemStack>]) -> Option<usize> {
    let mut book = None;
    let mut copies = 0u8;
    for (index, cell) in grid.iter().enumerate() {
        let Some(stack) = cell else { continue };
        match stack.item {
            WRITTEN_BOOK => {
                if book.replace(index).is_some() {
                    return None;
                }
            }
            WRITABLE_BOOK => copies += 1,
            _ => return None,
        }
    }
    let index = book?;
    let stack = grid.get(index)?.as_ref()?;
    (copies > 0 && generation(&tag_entries(stack)) < 2).then_some(index)
}

pub fn book_cloning(grid: &[Option<ItemStack>]) -> Option<ItemStack> {
    let source = grid.get(book_cloning_source(grid)?)?.as_ref()?;
    let copies = grid
        .iter()
        .flatten()
        .filter(|stack| stack.item == WRITABLE_BOOK)
        .count();
    let mut tag = tag_entries(source);
    let next = generation(&tag) + 1;
    set(&mut tag, "generation", Nbt::Int(next));
    build(WRITTEN_BOOK, u8::try_from(copies).ok()?, source.damage, tag)
}

pub fn map_extending(grid: &[Option<ItemStack>]) -> Option<ItemStack> {
    let map = grid.iter().flatten().find(|s| s.item == FILLED_MAP)?;
    let mut tag = tag_entries(map);
    set(&mut tag, "map_is_scaling", Nbt::Byte(1));
    rebuilt(map, tag)
}

pub fn kept_cell(grid: &[Option<ItemStack>]) -> Option<usize> {
    book_cloning_source(grid).or_else(|| banner_copy_source(grid))
}
