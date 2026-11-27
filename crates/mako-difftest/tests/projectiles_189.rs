use std::collections::BTreeMap;
use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};

use mako_physics::{
    Aabb, EntityHit, HitBox, Player, Projectile, entity_box, hook_cast_motion, hook_cast_start,
};
use mako_protocol::play::ClientboundPacket;
use mako_world::{BlockState, Column, ColumnPos, FixedPos, World, angle_degrees};
use serde_json::Value;

type Result<T = ()> = std::result::Result<T, Box<dyn Error>>;

const OBJECT_ARROW: u8 = 60;
const OBJECT_BOBBER: u8 = 90;
const FIRST_TARGET_ID: i32 = 90_000;
const VELOCITY_SCALE: f64 = 8000.0;
const CAST_SPREAD_LIMIT: i32 = 400;

fn dir(kind: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join(kind)
        .join("1.8.9-projectiles")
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

fn f64_bits(v: &Value) -> Result<f64> {
    Ok(f64::from_bits(u64::from_str_radix(
        v.as_str().ok_or("expected hex")?,
        16,
    )?))
}

fn f32_bits(v: &Value) -> Result<f32> {
    Ok(f32::from_bits(u32::from_str_radix(
        v.as_str().ok_or("expected hex")?,
        16,
    )?))
}

fn build_world(scenario: &Value) -> Result<World> {
    let mut world = World::new();
    for cx in -2..=6 {
        for cz in -2..=6 {
            world.insert_column(ColumnPos { x: cx, z: cz }, Column::empty());
        }
    }
    for b in scenario["blocks"].as_array().ok_or("blocks")? {
        let corner = |key: &str| -> Result<Vec<i32>> {
            b[key]
                .as_array()
                .ok_or(key)?
                .iter()
                .map(|v| Ok(i32::try_from(int(v)?)?))
                .collect()
        };
        let (from, to) = (corner("from")?, corner("to")?);
        let state = BlockState::new(
            u16::try_from(int(&b["id"])?)?,
            u8::try_from(int(&b["meta"])?)?,
        );
        for x in from[0]..=to[0] {
            for y in from[1]..=to[1] {
                for z in from[2]..=to[2] {
                    world
                        .set_block(x, y, z, state)
                        .ok_or("block outside loaded test area")?;
                }
            }
        }
    }
    Ok(world)
}

struct Tracked {
    projectile: Projectile,
    fixed: FixedPos,
}

fn blocks(pos: FixedPos) -> [f64; 3] {
    let (x, y, z) = pos.to_blocks();
    [x, y, z]
}

fn angles(yaw: i8, pitch: i8) -> Option<(f32, f32)> {
    Some((angle_degrees(yaw), angle_degrees(pitch)))
}

fn apply(tracked: &mut BTreeMap<i32, Tracked>, packet: ClientboundPacket) {
    let mut moved = |id: i32, delta: Option<[i8; 3]>, look| {
        if let Some(t) = tracked.get_mut(&id) {
            if let Some(d) = delta {
                t.fixed.x += i32::from(d[0]);
                t.fixed.y += i32::from(d[1]);
                t.fixed.z += i32::from(d[2]);
            }
            t.projectile.set_position(blocks(t.fixed), look);
        }
    };
    match packet {
        ClientboundPacket::SpawnObject(p) => {
            if let Some(mut projectile) = Projectile::spawn(
                p.kind,
                blocks(p.pos),
                angle_degrees(p.yaw),
                angle_degrees(p.pitch),
                p.velocity,
            ) {
                projectile.set_owner(match p.kind {
                    OBJECT_ARROW => (p.data > 0).then_some(p.data),
                    OBJECT_BOBBER => Some(p.data),
                    _ => None,
                });
                tracked.insert(
                    p.entity_id,
                    Tracked {
                        projectile,
                        fixed: p.pos,
                    },
                );
            }
        }
        ClientboundPacket::EntityVelocity(p) => {
            if let Some(t) = tracked.get_mut(&p.entity_id) {
                t.projectile.set_velocity(p.velocity);
            }
        }
        ClientboundPacket::DestroyEntities(p) => {
            for id in p.entity_ids {
                tracked.remove(&id);
            }
        }
        ClientboundPacket::EntityRelativeMove(p) => moved(p.entity_id, Some(p.delta), None),
        ClientboundPacket::EntityLook(p) => moved(p.entity_id, None, angles(p.yaw, p.pitch)),
        ClientboundPacket::EntityLookAndRelativeMove(p) => {
            moved(p.entity_id, Some(p.delta), angles(p.yaw, p.pitch))
        }
        ClientboundPacket::EntityTeleport(p) => {
            if let Some(t) = tracked.get_mut(&p.entity_id) {
                t.fixed = p.pos;
                t.projectile
                    .teleport(blocks(p.pos), angle_degrees(p.yaw), angle_degrees(p.pitch));
            }
        }
        _ => {}
    }
}

fn hit_boxes(state: &Value, own_id: i32, own_hit: EntityHit) -> Result<Vec<HitBox>> {
    let mut boxes = vec![HitBox {
        id: own_id,
        bb: entity_box(
            f64_bits(&state["x"])?,
            f64_bits(&state["y"])?,
            f64_bits(&state["z"])?,
            0.6,
            1.8,
        ),
        hit: own_hit,
    }];
    for (i, target) in state["entities"]
        .as_array()
        .into_iter()
        .flatten()
        .enumerate()
    {
        if target["collidable"].as_bool() != Some(true) {
            continue;
        }
        let corners = target["box"]
            .as_array()
            .ok_or("box")?
            .iter()
            .map(f64_bits)
            .collect::<Result<Vec<f64>>>()?;
        let [min_x, min_y, min_z, max_x, max_y, max_z] = corners[..] else {
            return Err("box needs six corners".into());
        };
        boxes.push(HitBox {
            id: FIRST_TARGET_ID + i32::try_from(i)?,
            bb: Aabb {
                min_x,
                min_y,
                min_z,
                max_x,
                max_y,
                max_z,
            },
            hit: if target["player"].as_bool() == Some(true) {
                EntityHit::Remove
            } else {
                EntityHit::Bounce
            },
        });
    }
    Ok(boxes)
}

fn compare(name: &str, tick: i64, id: i32, p: &Projectile, want: &Value) -> Result<Vec<String>> {
    let mut out = Vec::new();
    let pos = p.position();
    let motion = p.motion();
    let (yaw, pitch) = p.rotation();
    for (axis, key) in ["x", "y", "z"].into_iter().enumerate() {
        let w = f64_bits(&want[key])?;
        if pos[axis].to_bits() != w.to_bits() {
            out.push(format!(
                "{name} tick {tick} entity {id}: {key} {} != {w}",
                pos[axis]
            ));
        }
        let key = format!("motion_{key}");
        let w = f64_bits(&want[&key])?;
        if motion[axis].to_bits() != w.to_bits() {
            out.push(format!(
                "{name} tick {tick} entity {id}: {key} {} != {w}",
                motion[axis]
            ));
        }
    }
    for (key, ours) in [("yaw", yaw), ("pitch", pitch)] {
        let w = f32_bits(&want[key])?;
        if ours.to_bits() != w.to_bits() {
            out.push(format!(
                "{name} tick {tick} entity {id}: {key} {ours} != {w}"
            ));
        }
    }
    Ok(out)
}

fn run(trace_path: &Path) -> Result<(usize, Vec<String>)> {
    let trace: Value = serde_json::from_str(&fs::read_to_string(trace_path)?)?;
    let name = trace["scenario"].as_str().ok_or("scenario")?.to_owned();
    let scenario: Value = serde_json::from_str(&fs::read_to_string(
        dir("scenarios").join(format!("{name}.json")),
    )?)?;
    let world = build_world(&scenario)?;
    let ticks = trace["ticks"].as_array().ok_or("ticks")?;
    let own_id = ticks
        .first()
        .and_then(|initial| initial["entity_id"].as_i64())
        .map(i32::try_from)
        .transpose()?
        .unwrap_or(-1);
    let own_hit = if scenario["creative"].as_bool() == Some(true) {
        EntityHit::Pass
    } else {
        EntityHit::Bounce
    };
    let mut tracked = BTreeMap::new();
    let mut randoms: BTreeMap<i32, i64> = BTreeMap::new();
    let mut scratch: Vec<Aabb> = Vec::new();
    let mut checked = 0;
    let mut errors = Vec::new();
    for state in ticks {
        let tick = int(&state["tick"])?;
        if tick < 0 {
            continue;
        }
        for r in state["received"].as_array().into_iter().flatten() {
            if r["type"] != "entity" {
                continue;
            }
            let mut payload = vec![u8::try_from(int(&r["id"])?)?];
            payload.extend(from_hex(r["wire"].as_str().ok_or("wire")?)?);
            apply(&mut tracked, ClientboundPacket::decode(&payload)?);
        }
        let boxes = hit_boxes(state, own_id, own_hit)?;
        for (id, t) in tracked.iter_mut() {
            if let Some(&random) = randoms.get(id) {
                t.projectile.set_random_state(random);
            }
            t.projectile.tick(&world, &boxes, &mut scratch);
        }
        tracked.retain(|_, t| !t.projectile.is_removed());
        let seen = state["projectiles"].as_array().ok_or("projectiles")?;
        randoms.clear();
        for want in seen {
            if let Some(random) = want["random"].as_str() {
                randoms.insert(
                    i32::try_from(int(&want["id"])?)?,
                    i64::from_str_radix(random, 16)?,
                );
            }
        }
        let mut ids: Vec<i32> = Vec::new();
        for want in seen {
            let id = i32::try_from(int(&want["id"])?)?;
            ids.push(id);
            let Some(t) = tracked.get(&id) else {
                errors.push(format!("{name} tick {tick}: entity {id} is not tracked"));
                continue;
            };
            checked += 1;
            errors.extend(compare(&name, tick, id, &t.projectile, want)?);
        }
        for id in tracked.keys() {
            if !ids.contains(id) {
                errors.push(format!("{name} tick {tick}: entity {id} is gone in Java"));
            }
        }
    }
    Ok((checked, errors))
}

#[test]
fn projectiles_match_the_189_client_tick_by_tick() -> Result {
    let mut paths: Vec<PathBuf> = fs::read_dir(dir("traces"))?
        .map(|e| e.map(|e| e.path()))
        .collect::<std::io::Result<_>>()?;
    paths.sort();
    assert!(paths.len() >= 19, "missing projectile traces");
    let mut checked = 0;
    let mut errors = Vec::new();
    for path in &paths {
        let (n, e) = run(path)?;
        checked += n;
        errors.extend(e.into_iter().take(5));
    }
    assert!(checked > 400, "only {checked} projectile states compared");
    assert!(errors.is_empty(), "{}", errors.join("\n"));
    Ok(())
}

fn received(state: &Value) -> Result<Vec<ClientboundPacket>> {
    let mut packets = Vec::new();
    for r in state["received"].as_array().into_iter().flatten() {
        if r["type"] != "entity" {
            continue;
        }
        let mut payload = vec![u8::try_from(int(&r["id"])?)?];
        payload.extend(from_hex(r["wire"].as_str().ok_or("wire")?)?);
        packets.push(ClientboundPacket::decode(&payload)?);
    }
    Ok(packets)
}

fn check_cast(trace_path: &Path) -> Result<Option<Vec<String>>> {
    let trace: Value = serde_json::from_str(&fs::read_to_string(trace_path)?)?;
    let name = trace["scenario"].as_str().ok_or("scenario")?.to_owned();
    let mut hook = None;
    for state in trace["ticks"].as_array().ok_or("ticks")? {
        for packet in received(state)? {
            match (packet, &hook) {
                (ClientboundPacket::SpawnObject(p), None) if p.kind == OBJECT_BOBBER => {
                    let player = Player::new(
                        f64_bits(&state["x"])?,
                        f64_bits(&state["y"])?,
                        f64_bits(&state["z"])?,
                        f32_bits(&state["yaw"])?,
                        f32_bits(&state["pitch"])?,
                    );
                    hook = Some((p.entity_id, p.pos, player));
                }
                (ClientboundPacket::EntityVelocity(v), Some((id, pos, player)))
                    if v.entity_id == *id =>
                {
                    let start = hook_cast_start(player).map(|c| (c * 32.0).floor() as i32);
                    let aim =
                        hook_cast_motion(player, [0.0; 3]).map(|c| (c * VELOCITY_SCALE) as i32);
                    let mut errors = Vec::new();
                    if start != [pos.x, pos.y, pos.z] {
                        errors.push(format!(
                            "{name}: hook starts at {start:?}, Java at {:?}",
                            [pos.x, pos.y, pos.z]
                        ));
                    }
                    for (axis, (&ours, &java)) in aim.iter().zip(&v.velocity).enumerate() {
                        if (ours - i32::from(java)).abs() > CAST_SPREAD_LIMIT {
                            errors.push(format!(
                                "{name}: cast motion axis {axis} is {ours}, Java {java}"
                            ));
                        }
                    }
                    return Ok(Some(errors));
                }
                _ => {}
            }
        }
    }
    Ok(None)
}

#[test]
fn fishing_rod_casts_start_and_aim_like_the_189_server() -> Result {
    let mut casts = 0;
    let mut errors = Vec::new();
    for entry in fs::read_dir(dir("traces"))? {
        let path = entry?.path();
        if let Some(found) = check_cast(&path)? {
            casts += 1;
            errors.extend(found);
        }
    }
    assert!(casts >= 3, "only {casts} rod casts found");
    assert!(errors.is_empty(), "{}", errors.join("\n"));
    Ok(())
}
