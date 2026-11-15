use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};

use mako_mods::{FreeLook, SneakToggle, SprintToggle};
use mako_physics::{
    Aabb, ClickAction, ClickEnv, ClickInput, ClickSound, Clicker, Cue, DigStatus, EntityAction,
    Input, MovePacket, Pick, Player, SentState, Target, TickEnd, TickOutput, TickStart, Walker,
    break_cue, entity_box, fall_damage, hit_cue, landing_multiplier, pick,
};
use mako_protocol::Packet;
use mako_protocol::play::clientbound::ChatMessage;
use mako_protocol::play::serverbound::PlayerBlockPlacement;
use mako_protocol::slot::read_slot;
use mako_world::inventory::{ARMOR_START, HOTBAR_START};
use mako_world::{
    BlockState, Column, ColumnPos, Effect, Enchantment, Entity, EntityKind, FixedPos, ItemStack,
    World, mob_size, object_size,
};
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

fn stack(spec: &Value) -> Result<ItemStack> {
    let enchantments = match spec.get("ench") {
        Some(list) => list
            .as_array()
            .ok_or("ench")?
            .iter()
            .map(|e| {
                Ok(Enchantment {
                    id: i16::try_from(int(&e[0])?)?,
                    level: i16::try_from(int(&e[1])?)?,
                })
            })
            .collect::<Result<_>>()?,
        None => Vec::new(),
    };
    let name = spec.get("name").and_then(Value::as_str).unwrap_or("");
    let tagged = !name.is_empty() || !enchantments.is_empty();
    let tag_hash = if tagged {
        let seed = name_hash(name);
        enchantments.iter().fold(seed, |h, e| {
            (h ^ u64::from(e.id as u16) << 16 ^ u64::from(e.level as u16))
                .wrapping_mul(0x100_0000_01b3)
        }) | 1
    } else {
        0
    };
    Ok(ItemStack {
        item: u16::try_from(int(&spec["item"])?)?,
        count: spec
            .get("count")
            .map_or(Ok(1), int)
            .and_then(|c| Ok(u8::try_from(c)?))?,
        damage: spec
            .get("damage")
            .map_or(Ok(0), int)
            .and_then(|d| Ok(i16::try_from(d)?))?,
        enchantments,
        tag_hash,
        raw_tag: None,
        dye: None,
    })
}

fn minecart_data(name: &str) -> i32 {
    match name {
        "MinecartChest" => 1,
        "MinecartFurnace" => 2,
        "MinecartTNT" => 3,
        "MinecartSpawner" => 4,
        "MinecartHopper" => 5,
        "MinecartCommandBlock" => 6,
        _ => 0,
    }
}

fn spawn_targets(world: &mut World, scenario: &Value) -> Result {
    for (i, spec) in scenario["entities"]
        .as_array()
        .into_iter()
        .flatten()
        .enumerate()
    {
        let kind = match spec["type"].as_str() {
            Some("pig") => EntityKind::Mob { kind: 90 },
            Some("mob") => EntityKind::Mob {
                kind: u8::try_from(int(&spec["id"])?)?,
            },
            Some("object") => EntityKind::Object {
                kind: u8::try_from(int(&spec["id"])?)?,
                data: minecart_data(spec["name"].as_str().unwrap_or_default()),
            },
            _ => continue,
        };
        let at = FixedPos {
            x: (num(&spec["x"])? * 32.0) as i32,
            y: (num(&spec["y"])? * 32.0) as i32,
            z: (num(&spec["z"])? * 32.0) as i32,
        };
        world
            .entities
            .spawn(i32::try_from(i)?, Entity::new(kind, at, 0, 0));
    }
    Ok(())
}

fn name_hash(name: &str) -> u64 {
    name.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3)
    })
}

fn load_loadout(world: &mut World, scenario: &Value) -> Result {
    if let Some(selected) = scenario.get("selected") {
        world.inventory.select(u8::try_from(int(selected)?)?);
    }
    for spec in scenario
        .get("hotbar")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        let slot = HOTBAR_START + usize::try_from(int(&spec["slot"])?)?;
        world.inventory.set_slot(slot, Some(stack(spec)?));
    }
    for spec in scenario
        .get("armor")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        let slot = ARMOR_START + 3 - usize::try_from(int(&spec["slot"])?)?;
        world.inventory.set_slot(slot, Some(stack(spec)?));
    }
    for spec in scenario
        .get("effects")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        world.effects.apply(Effect {
            id: u8::try_from(int(&spec["id"])?)?,
            amplifier: i8::try_from(int(&spec["amplifier"])?)?,
            duration: 0,
        });
    }
    Ok(())
}

struct Step {
    ticks: usize,
    input: Input,
    yaw: Option<f32>,
    pitch: Option<f32>,
    velocity: Option<[f64; 3]>,
    click: bool,
    hold: bool,
    use_click: bool,
    use_hold: bool,
    slot: Option<u8>,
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
                click: keys.contains('C'),
                hold: keys.contains('L'),
                use_click: keys.contains('V'),
                use_hold: keys.contains('U'),
                slot: s
                    .get("slot")
                    .map(int)
                    .transpose()?
                    .map(u8::try_from)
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

struct FallReplay {
    initial_health: f64,
    health: f64,
    damage: i32,
    landings: usize,
}

impl FallReplay {
    fn new(player: &mut Player, initial: &Value) -> Result<Self> {
        player.fall_distance = f32::from_bits(hex32(&initial["fall_distance"])?);
        let health = num(&initial["health"])?;
        Ok(Self {
            initial_health: health,
            health,
            damage: 0,
            landings: 0,
        })
    }

    fn tick(
        &mut self,
        start: &TickStart,
        end: &TickEnd,
        player: &Player,
        expected: &Value,
        tick: i64,
        diff: &mut Vec<String>,
    ) -> Result {
        let distance = hex32(&expected["fall_distance"])?;
        if player.fall_distance.to_bits() != distance {
            diff.push(format!(
                "tick {tick}: fall distance = {:?}, java {:?}",
                player.fall_distance,
                f32::from_bits(distance)
            ));
        }
        if end.on_ground && start.fall_distance > 0.0 {
            self.landings += 1;
            if !end.can_fly {
                self.damage += fall_damage(
                    start.fall_distance,
                    end.jump_boost,
                    landing_multiplier(end.floor, end.sneaking),
                )
                .max(0);
            }
        }
        let health = num(&expected["health"])?;
        if health < self.health && !end.on_ground && self.landings == 0 {
            diff.push(format!(
                "tick {tick}: health dropped before the first landing"
            ));
        }
        self.health = health;
        Ok(())
    }

    fn verify(self, name: &str) -> Vec<String> {
        if self.landings == 0 {
            return vec![format!("{name}: fall scenario never landed")];
        }
        let server_damage = self.initial_health - self.health;
        if f64::from(self.damage) != server_damage {
            return vec![format!(
                "{name}: predicted fall damage {}, java server applied {server_damage}",
                self.damage
            )];
        }
        Vec::new()
    }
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
        if kind == "held_item" {
            list.push(format!("held_item {}", int(&p["slot"])?));
            continue;
        }
        if kind == "swing" {
            list.push("swing".to_string());
            continue;
        }
        if kind == "dig" {
            let at = p["pos"].as_array().ok_or("pos")?;
            list.push(format!(
                "dig {} {},{},{} face {}",
                p["action"].as_str().ok_or("action")?,
                int(&at[0])?,
                int(&at[1])?,
                int(&at[2])?,
                int(&p["face"])?
            ));
            continue;
        }
        if kind == "use_entity" {
            let mut s = format!(
                "use_entity {} {}",
                p["action"].as_str().ok_or("action")?,
                p["entity"].as_i64().ok_or("entity")?
            );
            if let Some(hit) = p.get("hit") {
                s += &format!(
                    " hit={},{},{}",
                    hit[0].as_str().ok_or("hit")?,
                    hit[1].as_str().ok_or("hit")?,
                    hit[2].as_str().ok_or("hit")?
                );
            }
            list.push(s);
            continue;
        }
        if kind == "use_item" {
            list.push(format!("use_item {}", p["wire"].as_str().ok_or("wire")?));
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

fn targets(expected: &Value) -> Result<Vec<Target>> {
    let Some(list) = expected.get("entities") else {
        return Ok(Vec::new());
    };
    let mut out = Vec::new();
    for (i, e) in list.as_array().ok_or("entities")?.iter().enumerate() {
        if e.get("collidable").and_then(Value::as_bool) == Some(false) {
            continue;
        }
        let b = e["box"]
            .as_array()
            .ok_or("box")?
            .iter()
            .map(|v| hex64(v).map(f64::from_bits))
            .collect::<Result<Vec<f64>>>()?;
        if b.len() != 6 {
            return Err("box needs six values".into());
        }
        let origin = match e.get("at").and_then(Value::as_array) {
            Some(at) => {
                let at = at
                    .iter()
                    .map(|v| hex64(v).map(f64::from_bits))
                    .collect::<Result<Vec<f64>>>()?;
                [at[0], at[1], at[2]]
            }
            None => [(b[0] + b[3]) / 2.0, b[1], (b[2] + b[5]) / 2.0],
        };
        out.push(Target {
            id: i32::try_from(i)?,
            origin,
            bb: Aabb::new(b[0], b[1], b[2], b[3], b[4], b[5]),
            border: f32::from_bits(hex32(&e["margin"])?),
            player: flag(&e["player"])?,
            vehicle: false,
        });
    }
    Ok(out)
}

fn describe(kind: &str, entity: Option<i64>, pos: Option<[u64; 3]>) -> String {
    let mut s = kind.to_string();
    if let Some(entity) = entity {
        s += &format!(" entity={entity}");
    }
    if let Some([x, y, z]) = pos {
        s += &format!(" pos={x:x},{y:x},{z:x}");
    }
    s
}

fn rust_target(pick: &Pick) -> String {
    let bits = |p: [f64; 3]| Some(p.map(f64::to_bits));
    match *pick {
        Pick::None => describe("NONE", None, None),
        Pick::Miss { pos } => describe("MISS", None, bits(pos)),
        Pick::Block {
            pos, block, face, ..
        } => format!(
            "{} block={},{},{} face={face}",
            describe("BLOCK", None, bits(pos)),
            block[0],
            block[1],
            block[2]
        ),
        Pick::Entity { id, pos, .. } => describe("ENTITY", Some(i64::from(id)), bits(pos)),
    }
}

fn java_target(target: &Value) -> Result<String> {
    let mut extra = String::new();
    if let Some(block) = target.get("block") {
        extra = format!(
            " block={},{},{} face={}",
            int(&block[0])?,
            int(&block[1])?,
            int(&block[2])?,
            int(&target["face"])?
        );
    }
    let pos = target
        .get("pos")
        .map(|p| -> Result<[u64; 3]> { Ok([hex64(&p[0])?, hex64(&p[1])?, hex64(&p[2])?]) })
        .transpose()?;
    Ok(describe(
        target["type"].as_str().ok_or("target type")?,
        target.get("entity").and_then(Value::as_i64),
        pos,
    ) + &extra)
}

fn use_wire(packet: &PlayerBlockPlacement) -> Result<String> {
    let bytes = packet.encode()?;
    let body = bytes.get(1..).ok_or("empty packet")?;
    Ok(format!(
        "use_item {}",
        body.iter().map(|b| format!("{b:02x}")).collect::<String>()
    ))
}

fn dig_name(status: DigStatus) -> &'static str {
    match status {
        DigStatus::Start => "START_DESTROY_BLOCK",
        DigStatus::Abort => "ABORT_DESTROY_BLOCK",
        DigStatus::Finish => "STOP_DESTROY_BLOCK",
    }
}

const RANDOM_PITCH: [&str; 3] = [
    "game.player.swim",
    "game.player.swim.splash",
    "random.drink",
];

fn sound_key(name: &str, volume: f32, pitch: f32, at: [f64; 3]) -> String {
    let volume = if name == "random.eat" || name.starts_with("game.player.swim") {
        "random".to_string()
    } else {
        format!("{:08x}", volume.to_bits())
    };
    let pitch = if RANDOM_PITCH.contains(&name) || name == "random.eat" {
        "random".to_string()
    } else {
        format!("{:08x}", pitch.to_bits())
    };
    let [x, y, z] = at.map(|c| format!("{:08x}", (c as f32).to_bits()));
    format!("{name} v={volume} p={pitch} at {x} {y} {z}")
}

fn rust_sounds(cues: &[Cue], clicks: &[ClickSound], own: [f64; 3]) -> Vec<String> {
    let mut keys: Vec<String> = cues
        .iter()
        .map(|c| sound_key(c.event, c.volume, c.pitch, c.at))
        .collect();
    for click in clicks {
        let cue = match *click {
            ClickSound::DigHit { block, id } => hit_cue(block, id),
            ClickSound::Broke { block, id } => break_cue(block, id),
            ClickSound::Placed { .. } => None,
            ClickSound::Eat => Some(Cue {
                event: "random.eat",
                at: own,
                volume: 0.0,
                pitch: 0.0,
            }),
            ClickSound::Drink => Some(Cue {
                event: "random.drink",
                at: own,
                volume: 0.5,
                pitch: 0.0,
            }),
        };
        keys.extend(cue.map(|c| sound_key(c.event, c.volume, c.pitch, c.at)));
    }
    keys.sort();
    keys
}

fn java_sounds(expected: &Value) -> Result<Vec<String>> {
    let mut keys = Vec::new();
    for sound in expected["sounds"].as_array().into_iter().flatten() {
        if sound["from_server"].as_bool() == Some(true) {
            continue;
        }
        let name = sound["name"].as_str().ok_or("sound name")?;
        if name == "game.player.hurt" || name.starts_with("music.") {
            continue;
        }
        let at = ["x", "y", "z"].map(|k| f64::from(f32::from_bits(hex32(&sound[k]).unwrap_or(0))));
        keys.push(sound_key(
            name,
            f32::from_bits(hex32(&sound["volume"])?),
            f32::from_bits(hex32(&sound["pitch"])?),
            at,
        ));
    }
    keys.sort();
    Ok(keys)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mode {
    Plain,
    ToggleSprint,
    ToggleSneak,
    Freelook,
}

fn uses_sprint_key(scenario_path: &Path) -> Result<bool> {
    let scenario: Value = serde_json::from_str(&fs::read_to_string(scenario_path)?)?;
    Ok(steps(&scenario)?.iter().any(|s| s.input.sprint))
}

fn uses_sneak_key(scenario_path: &Path) -> Result<bool> {
    let scenario: Value = serde_json::from_str(&fs::read_to_string(scenario_path)?)?;
    Ok(steps(&scenario)?.iter().any(|s| s.input.sneak))
}

fn replay(scenario_path: &Path, mode: Mode) -> Result<Vec<String>> {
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

    let mut world = build_world(&scenario)?;
    load_loadout(&mut world, &scenario)?;
    spawn_targets(&mut world, &scenario)?;
    let creative = scenario
        .get("creative")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let x = f64::from_bits(hex64(&initial["x"])?);
    let y = f64::from_bits(hex64(&initial["y"])?);
    let z = f64::from_bits(hex64(&initial["z"])?);
    let yaw = f32::from_bits(hex32(&initial["yaw"])?);
    let pitch = f32::from_bits(hex32(&initial["pitch"])?);
    let mut player: Player = Player::new(x, y, z, yaw, pitch);
    if let Some(bounds) = initial.get("bounds") {
        let [min_x, min_y, min_z, max_x, max_y, max_z]: [Value; 6] =
            serde_json::from_value(bounds.clone())?;
        player.bb = Aabb::new(
            f64::from_bits(hex64(&min_x)?),
            f64::from_bits(hex64(&min_y)?),
            f64::from_bits(hex64(&min_z)?),
            f64::from_bits(hex64(&max_x)?),
            f64::from_bits(hex64(&max_y)?),
            f64::from_bits(hex64(&max_z)?),
        );
    }
    player.motion_x = f64::from_bits(hex64(&initial["motion_x"])?);
    player.motion_y = f64::from_bits(hex64(&initial["motion_y"])?);
    player.motion_z = f64::from_bits(hex64(&initial["motion_z"])?);
    player.on_ground = flag(&initial["on_ground"])?;
    player.abilities.allow_flying = creative;
    player.food_level = scenario.get("food").map_or(Ok(20), int)?;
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
            let clicks = u32::from(step.click || step.hold && i == 0);
            let slot = if i == 0 { step.slot } else { None };
            let use_clicks = u32::from(step.use_click || step.use_hold && i == 0);
            inputs.push((
                step.input,
                step.yaw,
                step.pitch,
                velocity,
                ClickInput {
                    clicks,
                    held: step.hold,
                    use_clicks,
                    use_held: step.use_hold,
                },
                slot,
            ));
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

    let events: Vec<&Value> = scenario["events"]
        .as_array()
        .into_iter()
        .flatten()
        .collect();
    let mut applied = vec![false; events.len()];
    let mut clicker = Clicker::default();
    clicker.sync_slot(world.inventory.selected());
    let mut actions = Vec::new();
    let mut scratch = Vec::new();
    let mut walker = Walker::default();
    let mut toggle = SprintToggle::default();
    toggle.set_enabled(true);
    let mut sprint_held = false;
    let mut sneak = SneakToggle::default();
    sneak.set_enabled(true);
    let mut sneak_held = false;
    let mut look = FreeLook::default();
    if mode == Mode::Freelook {
        look.begin(player.yaw, player.pitch);
    }
    if let Some(state) = initial.get("sound_state") {
        walker.seed(
            f32::from_bits(hex32(&state["step_distance"])?),
            int(&state["next_step"])?,
            flag(&state["in_water"])?,
        );
        player.fall_distance = f32::from_bits(hex32(&state["fall_distance"])?);
        player.in_water = flag(&state["in_water"])?;
    }
    let mut fall = if scenario["fall"].as_bool() == Some(true) {
        Some(FallReplay::new(&mut player, initial)?)
    } else {
        None
    };
    for (expected, (mut input, yaw, pitch, velocity, click_input, slot)) in
        recorded.iter().zip(inputs)
    {
        for update in expected["velocity_updates"]
            .as_array()
            .into_iter()
            .flatten()
        {
            let [x, y, z] = serde_json::from_value::<[i16; 3]>(update.clone())?;
            player.motion_x = f64::from(x) / 8000.0;
            player.motion_y = f64::from(y) / 8000.0;
            player.motion_z = f64::from(z) / 8000.0;
        }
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
        let tick = expected["tick"].as_i64().ok_or("tick")?;
        let mut diff = Vec::new();
        match mode {
            Mode::Plain => {}
            Mode::ToggleSprint => {
                if input.sprint != sprint_held {
                    sprint_held = input.sprint;
                    toggle.press();
                }
                input.sprint = toggle.key_down(false);
            }
            Mode::ToggleSneak => {
                if input.sneak != sneak_held {
                    sneak_held = input.sneak;
                    sneak.press();
                }
                input.sneak = sneak.key_down(false, false);
            }
            Mode::Freelook => {
                let before = (player.yaw.to_bits(), player.pitch.to_bits());
                let wiggle = (tick % 7 - 3) as f64;
                if !look.turn(wiggle * 13.0, wiggle * -5.0, 0.5) {
                    diff.push(format!("tick {tick}: freelook was not active"));
                }
                if (player.yaw.to_bits(), player.pitch.to_bits()) != before {
                    diff.push(format!("tick {tick}: freelook turned the player"));
                }
            }
        }
        let mut ours = Vec::new();
        for message in expected["received"].as_array().into_iter().flatten() {
            match message["type"].as_str() {
                Some("slot") if int(&message["window"])? == 0 => {
                    let item = int(&message["item"])?;
                    let stack = u16::try_from(item).ok().map(|item| -> Result<ItemStack> {
                        Ok(ItemStack {
                            item,
                            count: u8::try_from(int(&message["count"])?)?,
                            damage: i16::try_from(int(&message["damage"])?)?,
                            enchantments: Vec::new(),
                            tag_hash: 0,
                            raw_tag: None,
                            dye: None,
                        })
                    });
                    world
                        .inventory
                        .set_slot(usize::try_from(int(&message["slot"])?)?, stack.transpose()?);
                }
                Some("window_items") if int(&message["window"])? == 0 => {
                    for (slot, wire) in message["items"]
                        .as_array()
                        .ok_or("items")?
                        .iter()
                        .enumerate()
                    {
                        let text = wire.as_str().ok_or("wire")?;
                        let bytes = (0..text.len())
                            .step_by(2)
                            .map(|i| u8::from_str_radix(&text[i..i + 2], 16))
                            .collect::<std::result::Result<Vec<u8>, _>>()?;
                        world
                            .inventory
                            .set_slot(slot, read_slot(&mut bytes.as_slice())?);
                    }
                }
                Some("block") => {
                    let at = message["pos"].as_array().ok_or("block pos")?;
                    let state = u16::try_from(int(&message["state"])?)?;
                    world.set_block(int(&at[0])?, int(&at[1])?, int(&at[2])?, BlockState(state));
                }
                Some("status") if int(&message["status"])? == 9 => {
                    clicker.complete_use(&mut world, creative)
                }
                Some("health") => player.food_level = int(&message["food"])?,
                _ => {}
            }
        }
        for event in &events {
            if i64::from(int(&event["tick"])?) == tick
                && let Some(spec) = event.get("client_effect")
            {
                world.effects.apply(Effect {
                    id: u8::try_from(int(&spec["id"])?)?,
                    amplifier: i8::try_from(int(&spec["amplifier"])?)?,
                    duration: 0,
                });
            }
        }
        if expected["stack_changed"].as_bool() == Some(true) {
            for (i, event) in events.iter().enumerate() {
                if !applied[i]
                    && let Some(spec) = event.get("replace")
                    && i64::from(int(&event["tick"])?) <= tick
                {
                    let slot = HOTBAR_START + usize::try_from(int(&spec["slot"])?)?;
                    world.inventory.set_slot(slot, Some(stack(spec)?));
                    applied[i] = true;
                    break;
                }
            }
        }
        if let Some(slot) = slot {
            world.inventory.select(slot);
        }
        if let Some(selected) = expected["selected"].as_i64()
            && selected != i64::from(world.inventory.selected())
        {
            world.inventory.select(u8::try_from(selected)?);
        }
        if let Some(slot) = clicker.sync_slot(world.inventory.selected()) {
            ours.push(format!("held_item {slot}"));
        }
        if let Some(target) = expected.get("target") {
            let picked = pick(
                &world,
                player.eye_position(),
                player.head_yaw,
                player.pitch,
                creative,
                targets(expected)?,
                &mut scratch,
            );
            let (rust, java) = (rust_target(&picked), java_target(target)?);
            if rust != java {
                diff.push(format!("tick {tick}: target {rust}, java {java}"));
            }
            actions.clear();
            let blockers: Vec<Aabb> = targets(expected)?.into_iter().map(|t| t.bb).collect();
            let env = ClickEnv {
                creative,
                on_ground: player.on_ground,
                eye: player.eye_position(),
                food: player.food_level,
                player_box: player.bb,
                blockers: &blockers,
                sneaking: player.sneaking,
                yaw: player.yaw,
                pitch: player.pitch,
                adventure: false,
                local: false,
                own_id: Some(1_000_000),
            };
            clicker.tick(&mut world, &picked, click_input, &env, &mut actions);
            input.using_item = clicker.is_using();
            for action in &actions {
                match action {
                    ClickAction::Swing => ours.push("swing".to_string()),
                    ClickAction::Attack { id, player: other } => {
                        ours.push(format!("use_entity ATTACK {id}"));
                        player.attack(*other);
                    }
                    ClickAction::Dig {
                        status,
                        block: [x, y, z],
                        face,
                    } => ours.push(format!("dig {} {x},{y},{z} face {face}", dig_name(*status))),
                    ClickAction::Changed { .. } => {}
                    ClickAction::InteractAt { id, hit } => ours.push(format!(
                        "use_entity INTERACT_AT {id} hit={:x},{:x},{:x}",
                        hit[0].to_bits(),
                        hit[1].to_bits(),
                        hit[2].to_bits()
                    )),
                    ClickAction::Interact { id } => ours.push(format!("use_entity INTERACT {id}")),
                    ClickAction::UseOnBlock {
                        block,
                        face,
                        cursor,
                        stack,
                    } => ours.push(use_wire(&PlayerBlockPlacement {
                        position: mako_protocol::codec::Position {
                            x: block[0],
                            y: block[1],
                            z: block[2],
                        },
                        face: *face,
                        item: stack.clone(),
                        cursor: *cursor,
                    })?),
                    ClickAction::UseItem { stack } => {
                        ours.push(use_wire(&PlayerBlockPlacement::in_air(stack.clone()))?);
                    }
                    ClickAction::ReleaseUse => {
                        ours.push("dig RELEASE_USE_ITEM 0,0,0 face 0".to_string());
                    }
                }
            }
        }
        if let Some(held) = expected.get("held").filter(|held| !held.is_null()) {
            let ours = world.inventory.held().map_or((-1, 0, 0), |s| {
                (i32::from(s.item), i32::from(s.count), i32::from(s.damage))
            });
            let java = (
                int(&held["item"])?,
                int(&held["count"])?,
                int(&held["damage"])?,
            );
            if ours != java && !(ours.1 == 0 && java.1 == 0) {
                diff.push(format!("tick {tick}: held {ours:?}, java {java:?}"));
            }
        }
        for (i, at) in scenario["probe"]
            .as_array()
            .into_iter()
            .flatten()
            .enumerate()
        {
            let at = at.as_array().ok_or("probe")?;
            let state = world.block(int(&at[0])?, int(&at[1])?, int(&at[2])?);
            let want = int(&expected["probe"][i])?;
            if i32::from(state.0) != want {
                diff.push(format!(
                    "tick {tick}: block {at:?} is {}, java {want}",
                    state.0
                ));
            }
        }
        if expected["sign_editor"] == true {
            return Ok(diff.into_iter().map(|d| format!("{name}: {d}")).collect());
        }
        let click_sounds: Vec<ClickSound> = clicker.drain_sounds().collect();
        let sound_start = TickStart::of(&player);
        let output = player.tick(&world, &input);
        if let Some(fall) = &mut fall {
            fall.tick(
                &sound_start,
                &TickEnd::of(&player, &world),
                &player,
                expected,
                tick,
                &mut diff,
            )?;
        }
        if expected.get("sounds").is_some() {
            let mut cues = Vec::new();
            let mut roll = || 0.5;
            walker.tick(
                &sound_start,
                &TickEnd::of(&player, &world),
                &mut roll,
                &mut cues,
            );
            let own = [sound_start.pos[0], sound_start.pos[1], sound_start.pos[2]];
            let (rust, java) = (
                rust_sounds(&cues, &click_sounds, own),
                java_sounds(expected)?,
            );
            if rust != java {
                diff.push(format!("tick {tick}: sounds {rust:?}, java {java:?}"));
            }
        }
        diff.extend(mismatches(&player, expected, tick)?);
        ours.extend(rust_packets(&output));
        let java = java_packets(expected)?;
        if ours != java {
            diff.push(format!("tick {tick}: packets {ours:?}, java {java:?}"));
        }
        if !diff.is_empty() {
            return Ok(diff.into_iter().map(|d| format!("{name}: {d}")).collect());
        }
    }
    Ok(fall.map_or_else(Vec::new, |fall| fall.verify(name)))
}

#[test]
fn build_height_warning_arrives_as_translated_chat() -> Result {
    let trace: Value =
        serde_json::from_str(include_str!("../traces/1.8.9/placement_height_top.json"))?;
    let warning = trace["ticks"]
        .as_array()
        .ok_or("height trace ticks")?
        .iter()
        .flat_map(|tick| tick["received"].as_array().into_iter().flatten())
        .find(|message| message["type"] == "chat")
        .ok_or("build height warning")?;
    let wire = warning["wire"].as_str().ok_or("chat packet")?;
    let bytes = (0..wire.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&wire[i..i + 2], 16))
        .collect::<std::result::Result<Vec<_>, _>>()?;
    let message = ChatMessage::decode_body(&mut bytes.as_slice())?;
    let content: Value = serde_json::from_str(&message.json)?;
    assert_eq!(content["translate"], "build.tooHigh");
    assert!(matches!(&content["with"][0], Value::String(limit) if limit == "256"));
    assert_eq!(content["color"], "red");
    assert_eq!(message.position, 1);
    Ok(())
}

#[test]
fn movement_matches_vanilla_1_8_9_tick_for_tick() -> Result {
    let scenarios = scenario_paths()?;
    assert!(!scenarios.is_empty());
    let mut failures = Vec::new();
    for path in &scenarios {
        failures.extend(replay(path, Mode::Plain)?);
    }
    assert!(
        failures.is_empty(),
        "first mismatch per scenario:\n{}",
        failures.join("\n")
    );
    Ok(())
}

fn scenario_paths() -> Result<Vec<PathBuf>> {
    json_files(&dir("scenarios"))
}

fn json_files(folder: &Path) -> Result<Vec<PathBuf>> {
    let mut scenarios: Vec<PathBuf> = fs::read_dir(folder)?
        .map(|e| e.map(|e| e.path()))
        .collect::<std::io::Result<_>>()?;
    scenarios.retain(|p| p.extension().is_some_and(|e| e == "json"));
    scenarios.sort();
    Ok(scenarios)
}

#[test]
fn pending_scenarios_load_and_wait_for_a_recording() -> Result {
    let pending = json_files(
        &Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("scenarios")
            .join("1.8.9-pending"),
    )?;
    let recorded: Vec<PathBuf> = scenario_paths()?;
    for path in &pending {
        let scenario: Value = serde_json::from_str(&fs::read_to_string(path)?)?;
        let mut world = build_world(&scenario)?;
        load_loadout(&mut world, &scenario)?;
        assert!(!steps(&scenario)?.is_empty());
        let name = path.file_name().ok_or("file name")?;
        assert!(
            !recorded.iter().any(|done| done.file_name() == Some(name)),
            "{} is recorded; remove it from 1.8.9-pending",
            path.display()
        );
    }
    Ok(())
}

#[test]
fn toggle_sprint_matches_vanilla_held_sprint_key() -> Result {
    let mut checked = 0;
    let mut failures = Vec::new();
    for path in scenario_paths()? {
        if uses_sprint_key(&path)? {
            checked += 1;
            failures.extend(replay(&path, Mode::ToggleSprint)?);
        }
    }
    assert!(checked >= 15, "only {checked} sprint scenarios");
    assert!(
        failures.is_empty(),
        "toggle sprint differs from the held sprint key:\n{}",
        failures.join("\n")
    );
    Ok(())
}

#[test]
fn toggle_sneak_matches_vanilla_held_sneak_key() -> Result {
    let mut checked = 0;
    let mut failures = Vec::new();
    for path in scenario_paths()? {
        if uses_sneak_key(&path)? {
            checked += 1;
            failures.extend(replay(&path, Mode::ToggleSneak)?);
        }
    }
    assert!(checked >= 23, "only {checked} sneak scenarios");
    assert!(
        failures.is_empty(),
        "toggle sneak differs from the held sneak key:\n{}",
        failures.join("\n")
    );
    Ok(())
}

#[test]
fn freelook_never_changes_movement_or_packets() -> Result {
    let mut failures = Vec::new();
    for path in scenario_paths()? {
        failures.extend(replay(&path, Mode::Freelook)?);
    }
    assert!(
        failures.is_empty(),
        "freelook changed what vanilla sends:\n{}",
        failures.join("\n")
    );
    Ok(())
}

#[test]
fn entity_sizes_match_vanilla_1_8_9() -> Result {
    let scenario: Value = serde_json::from_str(&fs::read_to_string(
        dir("scenarios").join("61_entity_sizes.json"),
    )?)?;
    let trace: Value = serde_json::from_str(&fs::read_to_string(
        dir("traces").join("entity_sizes.json"),
    )?)?;
    let spawned = scenario["entities"].as_array().ok_or("entities")?;
    let mut checked = 0;
    for tick in trace["ticks"].as_array().ok_or("ticks")?.iter().skip(1) {
        let recorded = tick["entities"].as_array().ok_or("recorded entities")?;
        assert_eq!(recorded.len(), spawned.len());
        for (spec, entity) in spawned.iter().zip(recorded) {
            let kind = u8::try_from(int(&spec["id"])?)?;
            let size = match spec["type"].as_str().ok_or("type")? {
                "mob" => mob_size(kind),
                "object" => object_size(kind),
                other => return Err(format!("unexpected entity type {other}").into()),
            }
            .ok_or_else(|| format!("no size for {spec}"))?;
            let at = entity["at"].as_array().ok_or("at")?;
            let expected = entity_box(
                f64::from_bits(hex64(&at[0])?),
                f64::from_bits(hex64(&at[1])?),
                f64::from_bits(hex64(&at[2])?),
                size.width,
                size.height,
            );
            let b = entity["box"].as_array().ok_or("box")?;
            let java: Vec<f64> = b
                .iter()
                .map(|v| hex64(v).map(f64::from_bits))
                .collect::<Result<_>>()?;
            let ours = [
                expected.min_x,
                expected.min_y,
                expected.min_z,
                expected.max_x,
                expected.max_y,
                expected.max_z,
            ];
            let drifts = matches!(
                (spec["type"].as_str(), kind),
                (Some("mob"), 65) | (Some("object"), 50 | 60 | 61 | 62 | 65 | 75)
            );
            if drifts {
                let extent = |b: &[f64]| [b[3] - b[0], b[4] - b[1], b[5] - b[2]];
                let want = [
                    f64::from(size.width),
                    f64::from(size.height),
                    f64::from(size.width),
                ];
                for (got, want) in extent(&java).into_iter().zip(want) {
                    assert!(
                        (got - want).abs() < 1e-9,
                        "extent of {spec}: {got} vs {want}"
                    );
                }
            } else {
                assert_eq!(
                    ours.map(f64::to_bits).to_vec(),
                    java.iter().map(|v| v.to_bits()).collect::<Vec<_>>(),
                    "box of {spec}"
                );
            }
            assert_eq!(
                size.border.to_bits(),
                hex32(&entity["margin"])?,
                "border of {spec}"
            );
            assert_eq!(
                size.targetable,
                flag(&entity["collidable"])?,
                "targetable of {spec}"
            );
            checked += 1;
        }
    }
    assert!(checked > 100);
    Ok(())
}
