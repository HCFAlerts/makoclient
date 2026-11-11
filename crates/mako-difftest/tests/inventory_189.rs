use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};

use mako_inventory::{Key, Session};
use mako_protocol::Packet;
use mako_protocol::play::ClientPacket;
use mako_protocol::play::window::OpenWindow;
use mako_protocol::slot::{read_slot, write_slot};
use mako_world::{Inventory, ItemStack};
use serde_json::Value;

type Result<T = ()> = std::result::Result<T, Box<dyn Error>>;

const KEY_ESCAPE: i64 = 1;
const KEY_INVENTORY: i64 = 18;
const KEY_DROP: i64 = 16;
const KEY_HOTBAR_FIRST: i64 = 2;
const TICK_MS: u64 = 50;
const OUTSIDE_POINT: (i32, i32) = (1, 1);

fn dir(kind: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join(kind)
        .join("1.8.9-inventory")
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

fn java_packets(tick: &Value) -> Result<Vec<String>> {
    let mut list = Vec::new();
    for p in tick["packets"].as_array().ok_or("packets")? {
        let kind = p["type"].as_str().ok_or("type")?;
        if matches!(
            kind,
            "click_window" | "close_window" | "confirm" | "client_status"
        ) {
            list.push(format!("{kind} {}", p["wire"].as_str().ok_or("wire")?));
        }
    }
    Ok(list)
}

fn drag_add(entry: &str) -> Option<(String, u16)> {
    let wire = entry.strip_prefix("click_window ")?;
    let bytes = from_hex(wire).ok()?;
    let [_, slot_hi, slot_lo, button, action_hi, action_lo, mode, ..] = bytes[..] else {
        return None;
    };
    if mode != 5 || button & 3 != 1 {
        return None;
    }
    let key = format!("slot {slot_hi:02x}{slot_lo:02x} button {button}");
    Some((key, u16::from_be_bytes([action_hi, action_lo])))
}

/// The game keeps dragged-over slots in a hash set, so the order of the add-slot packets
/// is arbitrary. Compare them as a group: same slots, same range of action numbers.
fn canonical(list: Vec<String>) -> Vec<String> {
    let mut out = Vec::new();
    let mut group: Vec<(String, u16)> = Vec::new();
    let flush = |group: &mut Vec<(String, u16)>, out: &mut Vec<String>| {
        if group.is_empty() {
            return;
        }
        let mut keys: Vec<&str> = group.iter().map(|g| g.0.as_str()).collect();
        let mut actions: Vec<u16> = group.iter().map(|g| g.1).collect();
        keys.sort_unstable();
        actions.sort_unstable();
        out.push(format!("drag group {keys:?} actions {actions:?}"));
        group.clear();
    };
    for entry in list {
        match drag_add(&entry) {
            Some(item) => group.push(item),
            None => {
                flush(&mut group, &mut out);
                out.push(entry);
            }
        }
    }
    flush(&mut group, &mut out);
    out
}

fn describe(packet: &ClientPacket) -> Result<String> {
    let kind = match packet {
        ClientPacket::ClickWindow(_) => "click_window",
        ClientPacket::CloseWindow(_) => "close_window",
        ClientPacket::ConfirmTransaction(_) => "confirm",
        ClientPacket::ClientStatus(_) => "client_status",
        other => return Err(format!("unexpected packet {other:?}").into()),
    };
    Ok(format!("{kind} {}", body_wire(packet)?))
}

fn slot_point(session: &Session, slot: Option<i64>) -> Result<(i32, i32)> {
    let Some(slot) = slot.filter(|s| *s >= 0) else {
        return Ok(OUTSIDE_POINT);
    };
    let window = session.window();
    let spec = window
        .layout
        .slots
        .get(usize::try_from(slot)?)
        .ok_or("slot outside the window")?;
    Ok((
        window.origin.0 + i32::from(spec.x) + 8,
        window.origin.1 + i32::from(spec.y) + 8,
    ))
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

fn apply_received(
    session: &mut Session,
    inv: &mut Inventory,
    message: &Value,
    out: &mut Vec<ClientPacket>,
) -> Result {
    match message["type"].as_str() {
        Some("slot") => {
            session.server_set_slot(
                inv,
                i8::try_from(int(&message["window"])?)?,
                i16::try_from(int(&message["slot"])?)?,
                stack_from_wire(&message["wire"])?,
            );
        }
        Some("window_items") => {
            let items = message["items"]
                .as_array()
                .ok_or("items")?
                .iter()
                .map(stack_from_wire)
                .collect::<Result<Vec<_>>>()?;
            session.server_window_items(inv, u8::try_from(int(&message["window"])?)?, items);
        }
        Some("open_window") => {
            let mut bytes = vec![OpenWindow::ID as u8];
            bytes.extend(from_hex(message["wire"].as_str().ok_or("wire")?)?);
            let open = OpenWindow::decode(&bytes)?;
            session.server_open(
                inv,
                open.window_id,
                &open.window_type,
                usize::from(open.slot_count),
            );
        }
        Some("close_window") => session.server_close(inv),
        Some("confirm") => {
            if let Some(reply) = session.server_confirm(
                i8::try_from(int(&message["window"])?)?,
                i16::try_from(int(&message["action"])?)?,
                message["accepted"].as_bool().ok_or("accepted")?,
            ) {
                out.push(reply);
            }
        }
        Some("property") => session.server_property(
            u8::try_from(int(&message["window"])?)?,
            i16::try_from(int(&message["property"])?)?,
            i16::try_from(int(&message["value"])?)?,
        ),
        _ => {}
    }
    Ok(())
}

fn ui_event(
    session: &mut Session,
    inv: &mut Inventory,
    ui: &Value,
    tick: i64,
    out: &mut Vec<ClientPacket>,
) -> Result {
    let now = u64::try_from(tick)? * TICK_MS;
    let shift = ui["shift"].as_bool().unwrap_or(false);
    let ctrl = ui["ctrl"].as_bool().unwrap_or(false);
    let slot = ui.get("slot").and_then(Value::as_i64);
    if let Some(action) = ui["mouse"].as_str() {
        let (x, y) = slot_point(session, slot)?;
        let button = i32::try_from(ui.get("button").and_then(Value::as_i64).unwrap_or(0))?;
        match action {
            "press" => out.extend(session.mouse_press(inv, x, y, button, shift, now)),
            "drag" => session.mouse_drag(inv, x, y),
            "release" => out.extend(session.mouse_release(inv, x, y, button, shift)),
            other => return Err(format!("unknown mouse action {other}").into()),
        }
    } else if let Some(code) = ui.get("key").and_then(Value::as_i64) {
        let focus = ui
            .get("hover")
            .and_then(Value::as_i64)
            .and_then(|h| usize::try_from(h).ok());
        out.extend(session.key_pressed(inv, key_for(code), ctrl, focus));
    } else if ui.get("close").is_some() {
        out.extend(session.key_pressed(inv, Key::Escape, false, None));
    }
    Ok(())
}

fn compare_state(
    session: &Session,
    inv: &Inventory,
    ui: &Value,
    tick: i64,
    problems: &mut Vec<String>,
) -> Result {
    let open = ui.get("screen").and_then(Value::as_str).is_some();
    if open != session.is_open() {
        problems.push(format!(
            "tick {tick}: screen open {open}, ours {}",
            session.is_open()
        ));
    }
    let window = session.window();
    let id = int(&ui["window"])?;
    if id != i64::from(window.id) {
        problems.push(format!("tick {tick}: window id {id}, ours {}", window.id));
    }
    let cursor = ui["cursor"].as_str().ok_or("cursor")?;
    let ours = stack_wire(session.cursor.as_ref());
    if cursor != ours {
        problems.push(format!("tick {tick}: cursor {cursor}, ours {ours}"));
    }
    let slots = ui["slots"].as_array().ok_or("slots")?;
    if slots.len() != window.len() {
        problems.push(format!(
            "tick {tick}: {} slots, ours {}",
            slots.len(),
            window.len()
        ));
        return Ok(());
    }
    for (i, wire) in slots.iter().enumerate() {
        let want = wire.as_str().ok_or("slot wire")?;
        let got = stack_wire(window.stack(inv, i));
        if want != got {
            problems.push(format!("tick {tick}: slot {i} is {want}, ours {got}"));
        }
    }
    if let Some(gui) = ui.get("gui") {
        let positions = gui["slots"].as_array().ok_or("gui slots")?;
        for (i, (spec, at)) in window.layout.slots.iter().zip(positions).enumerate() {
            let (x, y) = (int(&at[0])?, int(&at[1])?);
            if (i64::from(spec.x), i64::from(spec.y)) != (x, y) {
                problems.push(format!(
                    "tick {tick}: slot {i} at ({x}, {y}), ours ({}, {})",
                    spec.x, spec.y
                ));
            }
        }
        let size = (int(&gui["width"])?, int(&gui["height"])?);
        let ours = (
            i64::from(window.layout.width),
            i64::from(window.layout.height),
        );
        if size != ours {
            problems.push(format!("tick {tick}: gui size {size:?}, ours {ours:?}"));
        }
    }
    Ok(())
}

fn replay(scenario_path: &Path, trace_path: &Path) -> Result<Vec<String>> {
    let scenario: Value = serde_json::from_slice(&fs::read(scenario_path)?)?;
    let trace: Value = serde_json::from_slice(&fs::read(trace_path)?)?;
    let ticks = trace["ticks"].as_array().ok_or("ticks")?;
    let initial = &ticks[0]["ui"];
    let mut inv = Inventory::default();
    for (i, wire) in initial["slots"]
        .as_array()
        .ok_or("slots")?
        .iter()
        .enumerate()
    {
        inv.set_slot(i, stack_from_wire(wire)?);
    }
    let mut session = Session::new();
    let events = scenario["events"].as_array().ok_or("events")?;
    let mut problems = Vec::new();
    for entry in &ticks[1..] {
        let tick = int(&entry["tick"])?;
        let mut ours = Vec::new();
        for message in entry["received"].as_array().ok_or("received")? {
            apply_received(&mut session, &mut inv, message, &mut ours)?;
        }
        let at_tick = |e: &&Value| e["tick"].as_i64() == Some(tick);
        for event in events.iter().filter(at_tick) {
            let Some(ui) = event.get("ui") else { continue };
            if ui.get("open").is_none() && session.is_open() {
                ui_event(&mut session, &mut inv, ui, tick, &mut ours)?;
            }
        }
        for event in events.iter().filter(at_tick) {
            if event
                .get("ui")
                .and_then(|ui| ui.get("open"))
                .and_then(Value::as_str)
                == Some("inventory")
            {
                ours.extend(session.open_inventory());
            }
        }
        let ours: Vec<String> = ours.iter().map(describe).collect::<Result<_>>()?;
        let ours = canonical(ours);
        let java = canonical(java_packets(entry)?);
        if ours != java {
            problems.push(format!("tick {tick}: packets {java:?}, ours {ours:?}"));
        }
        compare_state(&session, &inv, &entry["ui"], tick, &mut problems)?;
        if problems.len() > 12 {
            break;
        }
    }
    Ok(problems)
}

#[test]
fn inventory_clicks_match_vanilla_1_8_9_tick_for_tick() -> Result {
    let scenarios = dir("scenarios");
    let traces = dir("traces");
    let mut names: Vec<_> = fs::read_dir(&scenarios)?
        .map(|e| e.map(|e| e.path()))
        .collect::<std::io::Result<_>>()?;
    names.sort();
    assert!(!names.is_empty(), "no scenarios in {scenarios:?}");
    let mut failures = Vec::new();
    for path in &names {
        let trace = traces.join(path.file_name().ok_or("name")?);
        let problems = replay(path, &trace)?;
        if !problems.is_empty() {
            failures.push(format!(
                "{}:\n  {}",
                path.file_name().and_then(|n| n.to_str()).unwrap_or("?"),
                problems.join("\n  ")
            ));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
    Ok(())
}
