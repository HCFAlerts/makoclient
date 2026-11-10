use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};

use mako_physics::{EntityAction, Input, MovePacket, Player, SentState, TickOutput};
use mako_world::{BlockState, Column, ColumnPos, World};
use serde_json::Value;

type Result<T = ()> = std::result::Result<T, Box<dyn Error>>;

fn dir(kind: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join(kind)
        .join("1.8.9")
}

fn int(v: &Value) -> Result<i32> {
    Ok(i32::try_from(v.as_i64().ok_or("expected integer")?)?)
}

fn num(v: &Value) -> Result<f64> {
    v.as_f64().ok_or_else(|| "expected number".into())
}

fn hex64(v: &Value) -> Result<u64> {
    Ok(u64::from_str_radix(v.as_str().ok_or("expected hex")?, 16)?)
}

fn hex32(v: &Value) -> Result<u32> {
    Ok(u32::from_str_radix(v.as_str().ok_or("expected hex")?, 16)?)
}

fn flag(v: &Value) -> Result<bool> {
    v.as_bool().ok_or_else(|| "expected bool".into())
}

fn build_world(scenario: &Value) -> Result<World> {
    let mut world = World::new();
    for cx in -8..=8 {
        for cz in -8..=8 {
            world.insert_column(ColumnPos { x: cx, z: cz }, Column::empty());
        }
    }
    for b in scenario["blocks"].as_array().ok_or("blocks")? {
        let from: Vec<i32> = b["from"]
            .as_array()
            .ok_or("from")?
            .iter()
            .map(int)
            .collect::<Result<_>>()?;
        let to: Vec<i32> = b["to"]
            .as_array()
            .ok_or("to")?
            .iter()
            .map(int)
            .collect::<Result<_>>()?;
        let state = BlockState::new(
            u16::try_from(int(&b["id"])?)?,
            u8::try_from(int(&b["meta"])?)?,
        );
        for x in from[0].min(to[0])..=from[0].max(to[0]) {
            for y in from[1].min(to[1])..=from[1].max(to[1]) {
                for z in from[2].min(to[2])..=from[2].max(to[2]) {
                    world
                        .set_block(x, y, z, state)
                        .ok_or("block outside loaded test area")?;
                }
            }
        }
    }
    Ok(world)
}

struct Step {
    ticks: usize,
    input: Input,
    yaw: Option<f32>,
    pitch: Option<f32>,
    velocity: Option<[f64; 3]>,
}

fn steps(scenario: &Value) -> Result<Vec<Step>> {
    scenario["steps"]
        .as_array()
        .ok_or("steps")?
        .iter()
        .map(|s| {
            let keys = s["keys"].as_str().unwrap_or("");
            Ok(Step {
                ticks: usize::try_from(int(&s["ticks"])?)?,
                input: Input {
                    forward: keys.contains('W'),
                    back: keys.contains('S'),
                    left: keys.contains('A'),
                    right: keys.contains('D'),
                    jump: keys.contains('J'),
                    sneak: keys.contains('N'),
                    sprint: keys.contains('R'),
                    using_item: false,
                },
                yaw: s.get("yaw").map(num).transpose()?.map(|v| v as f32),
                pitch: s.get("pitch").map(num).transpose()?.map(|v| v as f32),
                velocity: s
                    .get("velocity")
                    .map(|v| -> Result<[f64; 3]> {
                        let parts = v.as_array().ok_or("velocity")?;
                        if parts.len() != 3 {
                            return Err("velocity needs [x, y, z]".into());
                        }
                        Ok([num(&parts[0])?, num(&parts[1])?, num(&parts[2])?])
                    })
                    .transpose()?,
            })
        })
        .collect()
}

fn mismatches(player: &Player, expected: &Value, tick: i64) -> Result<Vec<String>> {
    let mut out = Vec::new();
    let doubles = [
        ("x", player.x),
        ("y", player.y),
        ("z", player.z),
        ("motion_x", player.motion_x),
        ("motion_y", player.motion_y),
        ("motion_z", player.motion_z),
    ];
    for (name, actual) in doubles {
        let want = hex64(&expected[name])?;
        if actual.to_bits() != want {
            out.push(format!(
                "tick {tick}: {name} = {actual:?}, java {:?}",
                f64::from_bits(want)
            ));
        }
    }
    for (name, actual) in [("yaw", player.yaw), ("pitch", player.pitch)] {
        let want = hex32(&expected[name])?;
        if actual.to_bits() != want {
            out.push(format!(
                "tick {tick}: {name} = {actual:?}, java {:?}",
                f32::from_bits(want)
            ));
        }
    }
    let flags = [
        ("on_ground", player.on_ground),
        ("sprinting", player.sprinting),
        ("sneaking", player.sneaking),
        ("collided_horizontally", player.collided_horizontally),
    ];
    for (name, actual) in flags {
        if actual != flag(&expected[name])? {
            out.push(format!("tick {tick}: {name} = {actual}, java {}", !actual));
        }
    }
    Ok(out)
}

fn rust_packets(out: &TickOutput) -> Vec<String> {
    let mut list = Vec::new();
    for action in [out.sprint_action, out.sneak_action].into_iter().flatten() {
        let name = match action {
            EntityAction::StartSprinting => "START_SPRINTING",
            EntityAction::StopSprinting => "STOP_SPRINTING",
            EntityAction::StartSneaking => "START_SNEAKING",
            EntityAction::StopSneaking => "STOP_SNEAKING",
        };
        list.push(format!("action {name}"));
    }
    let pos = |x: f64, y: f64, z: f64| {
        format!(
            " x={:x} y={:x} z={:x}",
            x.to_bits(),
            y.to_bits(),
            z.to_bits()
        )
    };
    let look =
        |yaw: f32, pitch: f32| format!(" yaw={:x} pitch={:x}", yaw.to_bits(), pitch.to_bits());
    list.push(match out.packet {
        MovePacket::Ground { on_ground } => format!("ground on_ground={on_ground}"),
        MovePacket::Position { x, y, z, on_ground } => {
            format!("position{} on_ground={on_ground}", pos(x, y, z))
        }
        MovePacket::Look {
            yaw,
            pitch,
            on_ground,
        } => format!("look{} on_ground={on_ground}", look(yaw, pitch)),
        MovePacket::PositionLook {
            x,
            y,
            z,
            yaw,
            pitch,
            on_ground,
        } => format!(
            "position_look{}{} on_ground={on_ground}",
            pos(x, y, z),
            look(yaw, pitch)
        ),
    });
    list
}

fn java_packets(expected: &Value) -> Result<Vec<String>> {
    let Some(packets) = expected.get("packets") else {
        return Err("trace has no packets; record it again with tools/oracle-189".into());
    };
    let mut list = Vec::new();
    for p in packets.as_array().ok_or("packets")? {
        let kind = p["type"].as_str().ok_or("packet type")?;
        if kind == "action" {
            list.push(format!("action {}", p["action"].as_str().ok_or("action")?));
            continue;
        }
        let mut s = kind.to_string();
        if kind.starts_with("position") {
            s += &format!(
                " x={:x} y={:x} z={:x}",
                hex64(&p["x"])?,
                hex64(&p["y"])?,
                hex64(&p["z"])?
            );
        }
        if kind.ends_with("look") {
            s += &format!(
                " yaw={:x} pitch={:x}",
                hex32(&p["yaw"])?,
                hex32(&p["pitch"])?
            );
        }
        s += &format!(" on_ground={}", flag(&p["on_ground"])?);
        list.push(s);
    }
    Ok(list)
}

fn replay(scenario_path: &Path) -> Result<Vec<String>> {
    let scenario: Value = serde_json::from_str(&fs::read_to_string(scenario_path)?)?;
    let name = scenario["name"].as_str().ok_or("name")?;
    let trace_path = dir("traces").join(format!("{name}.json"));
    let trace: Value = serde_json::from_str(&fs::read_to_string(&trace_path).map_err(|e| {
        format!(
            "missing trace {} ({e}); record it with tools/oracle-189 (see docs/04)",
            trace_path.display()
        )
    })?)?;
    let ticks = trace["ticks"].as_array().ok_or("ticks")?;
    let (initial, recorded) = ticks.split_first().ok_or("empty trace")?;

    let world = build_world(&scenario)?;
    let x = f64::from_bits(hex64(&initial["x"])?);
    let y = f64::from_bits(hex64(&initial["y"])?);
    let z = f64::from_bits(hex64(&initial["z"])?);
    let yaw = f32::from_bits(hex32(&initial["yaw"])?);
    let pitch = f32::from_bits(hex32(&initial["pitch"])?);
    let mut player: Player = Player::new(x, y, z, yaw, pitch);
    player.motion_x = f64::from_bits(hex64(&initial["motion_x"])?);
    player.motion_y = f64::from_bits(hex64(&initial["motion_y"])?);
    player.motion_z = f64::from_bits(hex64(&initial["motion_z"])?);
    player.on_ground = flag(&initial["on_ground"])?;
    let last = &initial["last_sent"];
    if last.is_null() {
        return Err(format!("{name}: trace has no last_sent state; record it again").into());
    }
    player.set_sent_state(SentState {
        x: f64::from_bits(hex64(&last["x"])?),
        y: f64::from_bits(hex64(&last["y"])?),
        z: f64::from_bits(hex64(&last["z"])?),
        yaw: f32::from_bits(hex32(&last["yaw"])?),
        pitch: f32::from_bits(hex32(&last["pitch"])?),
        ticks_since_position: int(&last["ticks_since_position"])?,
        sprinting: flag(&last["sprinting"])?,
        sneaking: flag(&last["sneaking"])?,
    });

    let mut inputs = Vec::new();
    for step in steps(&scenario)? {
        for i in 0..step.ticks {
            let velocity = if i == 0 { step.velocity } else { None };
            inputs.push((step.input, step.yaw, step.pitch, velocity));
        }
    }
    if inputs.len() != recorded.len() {
        return Err(format!(
            "{name}: scenario has {} ticks, trace has {}",
            inputs.len(),
            recorded.len()
        )
        .into());
    }

    for (expected, (input, yaw, pitch, velocity)) in recorded.iter().zip(inputs) {
        if let Some([x, y, z]) = velocity {
            player.motion_x = x;
            player.motion_y = y;
            player.motion_z = z;
        }
        if let Some(yaw) = yaw {
            player.yaw = yaw;
        }
        if let Some(pitch) = pitch {
            player.pitch = pitch;
        }
        let output = player.tick(&world, &input);
        let tick = expected["tick"].as_i64().ok_or("tick")?;
        let mut diff = mismatches(&player, expected, tick)?;
        let ours = rust_packets(&output);
        let java = java_packets(expected)?;
        if ours != java {
            diff.push(format!("tick {tick}: packets {ours:?}, java {java:?}"));
        }
        if !diff.is_empty() {
            return Ok(diff.into_iter().map(|d| format!("{name}: {d}")).collect());
        }
    }
    Ok(Vec::new())
}

#[test]
fn movement_matches_vanilla_1_8_9_tick_for_tick() -> Result {
    let mut scenarios: Vec<PathBuf> = fs::read_dir(dir("scenarios"))?
        .map(|e| e.map(|e| e.path()))
        .collect::<std::io::Result<_>>()?;
    scenarios.retain(|p| p.extension().is_some_and(|e| e == "json"));
    scenarios.sort();
    assert!(!scenarios.is_empty());
    let mut failures = Vec::new();
    for path in &scenarios {
        failures.extend(replay(path)?);
    }
    assert!(
        failures.is_empty(),
        "first mismatch per scenario:\n{}",
        failures.join("\n")
    );
    Ok(())
}
