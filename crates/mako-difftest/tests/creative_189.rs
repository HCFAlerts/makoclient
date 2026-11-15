use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};

use mako_inventory::creative::{self, Creative, KeyPress, Tooltips};
use mako_inventory::items::{language_key, pick_block_item};
use mako_inventory::{Key, TABS};
use mako_protocol::play::ClientPacket;
use mako_protocol::play::serverbound::HeldItemChange;
use mako_protocol::slot::{read_slot, write_slot};
use mako_world::{Inventory, ItemStack};
use serde_json::Value;

type Result<T = ()> = std::result::Result<T, Box<dyn Error>>;

const KEY_ESCAPE: i64 = 1;
const KEY_BACKSPACE: i64 = 14;
const KEY_INVENTORY: i64 = 18;
const KEY_DROP: i64 = 16;
const KEY_CHAT: i64 = 20;
const KEY_HOTBAR_FIRST: i64 = 2;

const TICK_MS: u64 = 50;

fn dir(kind: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join(kind)
        .join("1.8.9-creative")
}

fn int(v: &Value) -> Result<i64> {
    v.as_i64().ok_or_else(|| "expected integer".into())
}

fn from_hex(text: &str) -> Result<Vec<u8>> {
    if !text.len().is_multiple_of(2) {
        return Err("odd hex length".into());
    }
    (0..text.len())
        .step_by(2)
        .map(|i| Ok(u8::from_str_radix(&text[i..i + 2], 16)?))
        .collect()
}

fn to_hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn stack_from_wire(wire: &Value) -> Result<Option<ItemStack>> {
    let bytes = from_hex(wire.as_str().ok_or("wire")?)?;
    Ok(read_slot(&mut bytes.as_slice())?)
}

fn stack_wire(stack: Option<&ItemStack>) -> String {
    let mut out = Vec::new();
    write_slot(&mut out, stack);
    to_hex(&out)
}

fn body_wire(packet: &ClientPacket) -> Result<String> {
    let bytes = packet.encode()?;
    Ok(to_hex(&bytes[1..]))
}

fn scroll_value(v: &Value) -> Result<f32> {
    if let Some(n) = v.as_f64() {
        return Ok(n as f32);
    }
    let text = v.as_str().ok_or("scroll")?;
    if text.len() == 8 {
        let bits = u32::from_str_radix(text, 16)?;
        Ok(f32::from_bits(bits))
    } else {
        Ok(text.parse::<f32>()?)
    }
}

fn java_packets(tick: &Value) -> Result<Vec<String>> {
    let mut list = Vec::new();
    for p in tick["packets"].as_array().into_iter().flatten() {
        let kind = p["type"].as_str().ok_or("type")?;
        match kind {
            "creative_action" | "close_window" | "client_status" => {
                list.push(format!("{kind} {}", p["wire"].as_str().ok_or("wire")?));
            }
            "held_item" => list.push(format!("held_item {:04x}", int(&p["slot"])?)),
            _ => {}
        }
    }
    Ok(list)
}

fn describe(packet: &ClientPacket) -> Result<String> {
    let kind = match packet {
        ClientPacket::CreativeInventoryAction(_) => "creative_action",
        ClientPacket::CloseWindow(_) => "close_window",
        ClientPacket::ClientStatus(_) => "client_status",
        ClientPacket::HeldItemChange(_) => "held_item",
        other => return Err(format!("unexpected packet {other:?}").into()),
    };
    Ok(format!("{kind} {}", body_wire(packet)?))
}

fn key_for(code: i64) -> Key {
    match code {
        KEY_ESCAPE => Key::Escape,
        KEY_INVENTORY => Key::Inventory,
        KEY_DROP => Key::Drop,
        c if (KEY_HOTBAR_FIRST..KEY_HOTBAR_FIRST + 9).contains(&c) => {
            Key::Hotbar((c - KEY_HOTBAR_FIRST) as u8)
        }
        _ => Key::Other,
    }
}

fn slot_point(creative: &Creative, slot: Option<i64>) -> Result<(i32, i32)> {
    let Some(slot) = slot.filter(|s| *s >= 0) else {
        return Ok((-1, -1));
    };
    let tab = &TABS[creative.tab()];
    let &(x, y) = tab
        .slots
        .get(usize::try_from(slot)?)
        .ok_or("slot outside the tab")?;
    Ok((i32::from(x) + 8, i32::from(y) + 8))
}

fn target_block(scenario: &Value) -> Result<(u16, u8)> {
    let start = &scenario["start"];
    let px = start["x"].as_f64().ok_or("x")?.floor() as i64;
    let py = start["y"].as_f64().ok_or("y")?.floor() as i64 - 1;
    let pz = start["z"].as_f64().ok_or("z")?.floor() as i64;
    for block in scenario["blocks"].as_array().ok_or("blocks")? {
        let from = block["from"].as_array().ok_or("from")?;
        let to = block["to"].as_array().ok_or("to")?;
        let inside = |i: usize, p: i64| {
            int(&from[i]).map(|f| f <= p).unwrap_or(false)
                && int(&to[i]).map(|t| p <= t).unwrap_or(false)
        };
        if inside(0, px) && inside(1, py) && inside(2, pz) {
            return Ok((
                u16::try_from(int(&block["id"])?)?,
                u8::try_from(int(&block["meta"])?)?,
            ));
        }
    }
    Err("no target block".into())
}

fn apply_received(creative: &mut Creative, inv: &mut Inventory, message: &Value) -> Result {
    if message["type"].as_str() == Some("slot") {
        let window = int(&message["window"])?;
        let slot = int(&message["slot"])?;
        let stack = stack_from_wire(&message["wire"])?;
        if window == -1 {
            creative.set_cursor(stack);
        } else if window == 0 && (0..45).contains(&slot) {
            inv.set_slot(usize::try_from(slot)?, stack);
        }
    }
    Ok(())
}

fn ui_event(
    creative: &mut Creative,
    inv: &mut Inventory,
    ui: &Value,
    out: &mut Vec<ClientPacket>,
    tooltips: &dyn Tooltips,
    now_ms: u64,
) -> Result {
    let shift = ui["shift"].as_bool().unwrap_or(false);
    let slot = ui.get("slot").and_then(Value::as_i64);
    if let Some(action) = ui["mouse"].as_str() {
        let (x, y) = match ui.get("at").and_then(Value::as_array) {
            Some(at) => (i32::try_from(int(&at[0])?)?, i32::try_from(int(&at[1])?)?),
            None => slot_point(creative, slot)?,
        };
        let button = i32::try_from(ui.get("button").and_then(Value::as_i64).unwrap_or(0))?;
        match action {
            "press" => out.extend(creative.mouse_press(inv, x, y, button, shift, now_ms)),
            "release" => out.extend(creative.mouse_release(inv, x, y, button, shift)),
            other => return Err(format!("unknown mouse action {other}").into()),
        }
    } else if let Some(scroll) = ui.get("scroll") {
        creative.set_scroll(scroll_value(scroll)?);
    } else if let Some(code) = ui.get("key").and_then(Value::as_i64) {
        let text = ui
            .get("ch")
            .and_then(Value::as_str)
            .and_then(|s| s.chars().next());
        let hover = ui
            .get("hover")
            .and_then(Value::as_i64)
            .and_then(|h| usize::try_from(h).ok());
        let press = KeyPress {
            key: key_for(code),
            text,
            backspace: code == KEY_BACKSPACE,
            chat: code == KEY_CHAT,
            ctrl: ui["ctrl"].as_bool().unwrap_or(false),
        };
        out.extend(creative.key_pressed(inv, press, hover, tooltips));
    } else if ui.get("close").is_some() {
        out.extend(creative.key_pressed(inv, KeyPress::key(Key::Escape), None, tooltips));
    }
    Ok(())
}

fn compare_state(
    creative: &Creative,
    inv: &Inventory,
    ui: &Value,
    tick: i64,
    problems: &mut Vec<String>,
) -> Result {
    let open = ui.get("screen").and_then(Value::as_str).is_some();
    if open != creative.is_open() {
        problems.push(format!(
            "tick {tick}: screen open {open}, ours {}",
            creative.is_open()
        ));
    }
    if !open {
        return Ok(());
    }
    if int(&ui["window"])? != 0 {
        problems.push(format!("tick {tick}: window id not 0"));
    }
    if let Some(tab) = ui.get("tab") {
        let want = usize::try_from(int(tab)?)?;
        if want != creative.tab() {
            problems.push(format!("tick {tick}: tab {want}, ours {}", creative.tab()));
        }
    }
    if let Some(scroll) = ui.get("scroll") {
        let want = scroll_value(scroll)?;
        if want != creative.scroll() {
            problems.push(format!(
                "tick {tick}: scroll {want}, ours {}",
                creative.scroll()
            ));
        }
    }
    if let Some(search) = ui.get("search").and_then(Value::as_str)
        && search != creative.search()
    {
        problems.push(format!(
            "tick {tick}: search {search:?}, ours {:?}",
            creative.search()
        ));
    }
    let cursor = ui["cursor"].as_str().ok_or("cursor")?;
    let ours = stack_wire(creative.cursor());
    if cursor != ours {
        problems.push(format!("tick {tick}: cursor {cursor}, ours {ours}"));
    }
    let slots = ui["slots"].as_array().ok_or("slots")?;
    let ours = creative.slots(inv);
    if slots.len() != ours.len() {
        problems.push(format!(
            "tick {tick}: {} slots, ours {}",
            slots.len(),
            ours.len()
        ));
        return Ok(());
    }
    for (i, wire) in slots.iter().enumerate() {
        let want = wire.as_str().ok_or("slot wire")?;
        let got = stack_wire(ours[i].as_ref());
        if want != got {
            problems.push(format!("tick {tick}: slot {i} is {want}, ours {got}"));
        }
    }
    if let Some(gui) = ui.get("gui") {
        let positions = gui["slots"].as_array().ok_or("gui slots")?;
        let tab = &TABS[creative.tab()];
        for (i, at) in positions.iter().enumerate() {
            let (x, y) = (int(&at[0])?, int(&at[1])?);
            let (sx, sy) = tab.slots[i];
            if (i64::from(sx), i64::from(sy)) != (x, y) {
                problems.push(format!(
                    "tick {tick}: slot {i} at ({x}, {y}), ours ({sx}, {sy})"
                ));
            }
        }
        let size = (int(&gui["width"])?, int(&gui["height"])?);
        if size != (i64::from(creative::WIDTH), i64::from(creative::HEIGHT)) {
            problems.push(format!("tick {tick}: gui size {size:?}"));
        }
    }
    Ok(())
}

fn step_keys(scenario: &Value) -> Vec<(i64, char)> {
    let mut out = Vec::new();
    let mut tick = 0i64;
    for step in scenario["steps"].as_array().into_iter().flatten() {
        let ticks = step["ticks"].as_i64().unwrap_or(0);
        let keys = step["keys"].as_str().unwrap_or("");
        for _ in 0..ticks {
            for ch in keys.chars() {
                out.push((tick, ch));
            }
            tick += 1;
        }
    }
    out
}

fn replay(
    scenario_path: &Path,
    trace_path: &Path,
    tracked: &[Option<ItemStack>],
) -> Result<(Vec<String>, Vec<Option<ItemStack>>)> {
    let scenario: Value = serde_json::from_slice(&fs::read(scenario_path)?)?;
    let trace: Value = serde_json::from_slice(&fs::read(trace_path)?)?;
    let ticks = trace["ticks"].as_array().ok_or("ticks")?;
    let is_creative = scenario["creative"].as_bool().unwrap_or(false);
    let tooltips = VanillaTooltips;
    let mut inv = Inventory::default();
    let initial = &ticks[0]["ui"];
    if let Some(slots) = initial.get("slots").and_then(Value::as_array) {
        for (i, wire) in slots.iter().enumerate() {
            inv.set_slot(i, stack_from_wire(wire)?);
        }
    } else {
        for entry in scenario["inventory"].as_array().into_iter().flatten() {
            let slot = usize::try_from(int(&entry["slot"])?)?;
            inv.set_slot(slot, Some(stack_from_entry(entry)?));
        }
        for entry in scenario["hotbar"].as_array().into_iter().flatten() {
            let slot = 36 + usize::try_from(int(&entry["slot"])?)?;
            inv.set_slot(slot, Some(stack_from_entry(entry)?));
        }
    }
    let selected = u8::try_from(scenario["selected"].as_i64().unwrap_or(0))?;
    inv.select(selected);
    let mut last_selected = inv.selected();
    let mut creative = Creative::new();
    // The oracle records scenarios in sequence; the player container's tracked
    // stacks only resync when a scenario sets up an inventory, otherwise they keep
    // the previous scenario's ending inventory into the next open's creative sync.
    let has_setup = scenario["inventory"]
        .as_array()
        .is_some_and(|a| !a.is_empty())
        || scenario["hotbar"].as_array().is_some_and(|a| !a.is_empty());
    let seed: Vec<Option<ItemStack>> = if has_setup {
        (0..45).map(|i| inv.slot(i).cloned()).collect()
    } else {
        tracked.to_vec()
    };
    creative.set_tracked(seed);
    let events = scenario["events"].as_array().cloned().unwrap_or_default();
    let keys = step_keys(&scenario);
    let mut problems = Vec::new();
    for entry in &ticks[1..] {
        let tick = int(&entry["tick"])?;
        let mut ours = Vec::new();
        if inv.selected() != last_selected {
            ours.push(ClientPacket::HeldItemChange(HeldItemChange {
                slot: i16::from(inv.selected()),
            }));
            last_selected = inv.selected();
        }
        for message in entry["received"].as_array().into_iter().flatten() {
            apply_received(&mut creative, &mut inv, message)?;
        }
        let at_tick = |e: &&Value| e["tick"].as_i64() == Some(tick);
        for event in events.iter().filter(at_tick) {
            let Some(ui) = event.get("ui") else { continue };
            if ui.get("open").and_then(Value::as_str) == Some("inventory") {
                ours.extend(creative.open(&inv));
            } else if creative.is_open() {
                ui_event(
                    &mut creative,
                    &mut inv,
                    ui,
                    &mut ours,
                    &tooltips,
                    u64::try_from(tick)? * TICK_MS,
                )?;
            }
        }
        for &(key_tick, ch) in keys.iter().filter(|(t, _)| *t == tick) {
            let _ = key_tick;
            if ch == 'M' {
                let (block, meta) = target_block(&scenario)?;
                if let Some((item, damage)) = pick_block_item(block, meta) {
                    ours.extend(creative::pick_block(&mut inv, is_creative, item, damage));
                }
            }
        }
        let ours: Vec<String> = ours.iter().map(describe).collect::<Result<_>>()?;
        let java = java_packets(entry)?;
        if ours != java {
            problems.push(format!("tick {tick}: packets {java:?}, ours {ours:?}"));
        }
        if let Some(ui) = entry.get("ui") {
            compare_state(&creative, &inv, ui, tick, &mut problems)?;
        }
        if problems.len() > 12 {
            break;
        }
    }
    let ending = (0..45).map(|i| inv.slot(i).cloned()).collect();
    Ok((problems, ending))
}

fn stack_from_entry(entry: &Value) -> Result<ItemStack> {
    let item = u16::try_from(int(&entry["item"])?)?;
    let count = u8::try_from(entry["count"].as_i64().unwrap_or(1))?;
    let damage = i16::try_from(entry["damage"].as_i64().unwrap_or(0))?;
    Ok(ItemStack::new(item, count, damage))
}

#[test]
fn creative_matches_vanilla_1_8_9_tick_for_tick() -> Result {
    let scenarios = dir("scenarios");
    let traces = dir("traces");
    let mut names: Vec<_> = fs::read_dir(&scenarios)?
        .map(|e| e.map(|e| e.path()))
        .collect::<std::io::Result<_>>()?;
    names.sort();
    assert!(!names.is_empty(), "no scenarios in {scenarios:?}");
    assert!(
        !lang().is_empty(),
        "creative search needs the 1.8.9 language file from a local Minecraft 1.8.9 install"
    );
    let mut failures = Vec::new();
    let mut tracked: Vec<Option<ItemStack>> = vec![None; 45];
    for path in &names {
        let trace = traces.join(path.file_name().ok_or("name")?);
        let (problems, ending) = replay(path, &trace, &tracked)?;
        tracked = ending;
        if !problems.is_empty() {
            failures.push(format!(
                "{}:
  {}",
                path.file_name().and_then(|n| n.to_str()).unwrap_or("?"),
                problems.join(
                    "
  "
                )
            ));
        }
    }
    assert!(
        failures.is_empty(),
        "{}",
        failures.join(
            "
"
        )
    );
    Ok(())
}

struct DumpTooltips;

impl Tooltips for DumpTooltips {
    fn lines(&self, stack: &ItemStack) -> Vec<String> {
        match stack.item {
            35 => vec!["Wool".into()],
            267 => vec!["Iron Sword".into()],
            _ => vec![format!("Item {}", stack.item)],
        }
    }
}

struct VanillaTooltips;

static LANG: std::sync::OnceLock<std::collections::HashMap<String, String>> =
    std::sync::OnceLock::new();

fn lang() -> &'static std::collections::HashMap<String, String> {
    LANG.get_or_init(|| {
        let mut map = std::collections::HashMap::new();
        let load = || -> Option<Vec<u8>> {
            let mut jar = mako_assets::MinecraftDir::locate()
                .ok()?
                .version("1.8.9")
                .ok()?;
            jar.read("assets/minecraft/lang/en_US.lang").ok()
        };
        if let Some(bytes) = load() {
            for line in String::from_utf8_lossy(&bytes).lines() {
                if let Some((key, value)) = line.split_once('=') {
                    map.insert(key.to_string(), value.to_string());
                }
            }
        }
        map
    })
}

fn tr(key: &str) -> String {
    lang().get(key).cloned().unwrap_or_else(|| key.to_string())
}

const POTION_EFFECT: [&str; 18] = [
    "empty",
    "regeneration",
    "moveSpeed",
    "fireResistance",
    "poison",
    "heal",
    "nightVision",
    "weakness",
    "weakness",
    "damageBoost",
    "jump",
    "harm",
    "confusion",
    "waterBreathing",
    "hunger",
    "healthBoost",
    "absorption",
    "saturation",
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

const ENTITIES: [(i16, &str); 30] = [
    (50, "Creeper"),
    (51, "Skeleton"),
    (52, "Spider"),
    (53, "Giant"),
    (54, "Zombie"),
    (55, "Slime"),
    (56, "Ghast"),
    (57, "PigZombie"),
    (58, "Enderman"),
    (59, "CaveSpider"),
    (60, "Silverfish"),
    (61, "Blaze"),
    (62, "LavaSlime"),
    (63, "EnderDragon"),
    (64, "WitherBoss"),
    (65, "Bat"),
    (66, "Witch"),
    (67, "Endermite"),
    (68, "Guardian"),
    (90, "Pig"),
    (91, "Sheep"),
    (92, "Cow"),
    (93, "Chicken"),
    (94, "Squid"),
    (95, "Wolf"),
    (96, "MushroomCow"),
    (97, "SnowMan"),
    (98, "Ozelot"),
    (99, "VillagerGolem"),
    (120, "Villager"),
];

const BANNER_COLORS: [&str; 16] = [
    "Black",
    "Red",
    "Green",
    "Brown",
    "Blue",
    "Purple",
    "Cyan",
    "Light Gray",
    "Gray",
    "Pink",
    "Lime",
    "Yellow",
    "Light Blue",
    "Magenta",
    "Orange",
    "White",
];

struct Nbt<'a> {
    data: &'a [u8],
    at: usize,
}

impl<'a> Nbt<'a> {
    fn u8(&mut self) -> Option<u8> {
        let b = *self.data.get(self.at)?;
        self.at += 1;
        Some(b)
    }
    fn i16(&mut self) -> Option<i16> {
        let b = self.data.get(self.at..self.at + 2)?;
        self.at += 2;
        Some(i16::from_be_bytes([b[0], b[1]]))
    }
    fn i32(&mut self) -> Option<i32> {
        let b = self.data.get(self.at..self.at + 4)?;
        self.at += 4;
        Some(i32::from_be_bytes([b[0], b[1], b[2], b[3]]))
    }
    fn string(&mut self) -> Option<String> {
        let len = usize::from(self.u16()?);
        let b = self.data.get(self.at..self.at + len)?;
        self.at += len;
        Some(String::from_utf8_lossy(b).into_owned())
    }
    fn u16(&mut self) -> Option<u16> {
        let b = self.data.get(self.at..self.at + 2)?;
        self.at += 2;
        Some(u16::from_be_bytes([b[0], b[1]]))
    }
    fn skip(&mut self, tag: u8) -> Option<()> {
        match tag {
            1 => {
                self.u8()?;
            }
            2 => {
                self.i16()?;
            }
            3 | 5 => {
                self.i32()?;
            }
            4 | 6 => {
                self.at += 8;
            }
            7 => {
                let n = self.i32()?;
                self.at += usize::try_from(n).ok()?;
            }
            8 => {
                self.string()?;
            }
            9 => {
                let element = self.u8()?;
                let n = self.i32()?;
                for _ in 0..n {
                    self.skip(element)?;
                }
            }
            10 => loop {
                let tag = self.u8()?;
                if tag == 0 {
                    break;
                }
                self.string()?;
                self.skip(tag)?;
            },
            11 => {
                let n = self.i32()?;
                self.at += usize::try_from(n).ok()? * 4;
            }
            _ => return None,
        }
        Some(())
    }
    fn stored_enchantments(&mut self) -> Vec<(i16, i16)> {
        let mut out = Vec::new();
        if self.u8() != Some(10) {
            return out;
        }
        self.string();
        while let Some(tag) = self.u8() {
            if tag == 0 {
                break;
            }
            let Some(name) = self.string() else { break };
            if name == "StoredEnchantments" && tag == 9 {
                let Some(element) = self.u8() else { break };
                let Some(n) = self.i32() else { break };
                for _ in 0..n {
                    if element != 10 {
                        self.skip(element);
                        continue;
                    }
                    let (mut id, mut lvl) = (0i16, 0i16);
                    while let Some(field_tag) = self.u8() {
                        if field_tag == 0 {
                            break;
                        }
                        let Some(field) = self.string() else { break };
                        match (field.as_str(), field_tag) {
                            ("id", 2) => id = self.i16().unwrap_or(0),
                            ("lvl", 2) => lvl = self.i16().unwrap_or(0),
                            _ => {
                                self.skip(field_tag);
                            }
                        }
                    }
                    out.push((id, lvl));
                }
            } else {
                self.skip(tag);
            }
        }
        out
    }
}

fn enchantment_line(id: i16, level: i16) -> String {
    let name = ENCHANTMENTS
        .iter()
        .find(|(i, _)| *i == id)
        .map(|(_, key)| tr(&format!("enchantment.{key}")))
        .unwrap_or_else(|| format!("Unknown {id}"));
    let level = if (1..=10).contains(&level) {
        tr(&format!("enchantment.level.{level}"))
    } else {
        level.to_string()
    };
    format!("{name} {level}")
}

impl Tooltips for VanillaTooltips {
    fn lines(&self, stack: &ItemStack) -> Vec<String> {
        let mut out = Vec::new();
        if let Some(key) = language_key(stack) {
            out.push(tr(&key));
        }
        match stack.item {
            373 | 438 => {
                let index = usize::from(stack.damage as u16 & 0xF);
                if let Some(effect) = POTION_EFFECT.get(index)
                    && *effect != "empty"
                {
                    let mut name = tr(&format!("potion.{effect}"));
                    if stack.damage & 0x20 != 0 {
                        name.push(' ');
                        name.push_str(&tr("enchantment.level.2"));
                    }
                    out.push(name);
                }
            }
            383 => {
                if let Some((_, entity)) = ENTITIES.iter().find(|(id, _)| *id == stack.damage) {
                    out.push(tr(&format!("entity.{entity}.name")));
                }
            }
            425 => {
                let color = BANNER_COLORS
                    .get(usize::from(stack.damage as u16 & 0xF))
                    .unwrap_or(&"White");
                out.push(format!("{color} Banner"));
            }
            403 => {
                if let Some(raw) = stack.raw_tag.as_deref() {
                    for (id, lvl) in (Nbt { data: raw, at: 0 }).stored_enchantments() {
                        out.push(enchantment_line(id, lvl));
                    }
                }
            }
            _ => {}
        }
        for e in &stack.enchantments {
            out.push(enchantment_line(e.id, e.level));
        }
        out
    }
}

#[test]
fn creative_layout_matches_the_oracle_dump() -> Result {
    let dump: Value = serde_json::from_slice(&fs::read(dir("traces").join("tables.json"))?)?;
    let tabs = dump["creative"]["tabs"].as_array().ok_or("tabs")?;
    assert_eq!(tabs.len(), TABS.len());
    for (i, tab) in tabs.iter().enumerate() {
        let ours = &TABS[i];
        assert_eq!(ours.id, tab["id"].as_str().ok_or("id")?);
        assert_eq!(ours.key, tab["key"].as_str().ok_or("key")?);
        assert_eq!(ours.column, u8::try_from(int(&tab["column"])?)?);
        assert_eq!(ours.top, tab["top"].as_bool().ok_or("top")?);
        assert_eq!(ours.texture, tab["texture"].as_str().ok_or("texture")?);
        let slots = tab["slots"].as_array().ok_or("slots")?;
        assert_eq!(ours.slots.len(), slots.len(), "tab {i} slot count");
        for (j, at) in slots.iter().enumerate() {
            let want = (i16::try_from(int(&at[0])?)?, i16::try_from(int(&at[1])?)?);
            assert_eq!(ours.slots[j], want, "tab {i} slot {j}");
        }
        let empty = Vec::new();
        let items = tab["items"].as_array().unwrap_or(&empty);
        assert_eq!(ours.items.len(), items.len(), "tab {i} item count");
        for (j, item) in items.iter().enumerate() {
            let entry = &ours.items[j];
            assert_eq!(
                entry.item,
                u16::try_from(int(&item["item"])?)?,
                "tab {i} item {j}"
            );
            assert_eq!(entry.damage, i16::try_from(int(&item["damage"])?)?);
            let want_tag = match item.get("wire").and_then(Value::as_str) {
                Some(wire) => from_hex(wire)?[5..].to_vec(),
                None => Vec::new(),
            };
            assert_eq!(entry.tag, want_tag.as_slice(), "tab {i} item {j} tag");
        }
    }
    let searches = dump["creative"]["searches"].as_object().ok_or("searches")?;
    let wool = searches
        .get("wool")
        .and_then(Value::as_array)
        .ok_or("wool")?;
    let results = creative::search_results("wool", &DumpTooltips);
    let got: Vec<(u16, i16)> = results
        .iter()
        .map(|&i| {
            let e = &TABS[creative::SEARCH_TAB].items[i];
            (e.item, e.damage)
        })
        .collect();
    let want: Vec<(u16, i16)> = wool
        .iter()
        .map(|s| {
            Ok((
                u16::try_from(int(&s["item"])?)?,
                i16::try_from(int(&s["damage"])?)?,
            ))
        })
        .collect::<Result<_>>()?;
    assert_eq!(got, want);
    assert!(creative::search_results("zzz", &DumpTooltips).is_empty());
    Ok(())
}
