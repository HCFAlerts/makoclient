use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};

use mako_particles::{
    Behaviour, Particle, ParticleSystem, Rng, Sprite, critical_wave, from_packet, step,
};
use mako_physics::Aabb;
use mako_protocol::play::particle::Particle as Packet;
use mako_world::{BlockState, Column, ColumnPos, World};
use serde_json::{Map, Value};

type Result<T = ()> = std::result::Result<T, Box<dyn Error>>;
type Record = Map<String, Value>;

fn dir(kind: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join(kind)
        .join("1.8.9")
}

fn int(v: &Value) -> Result<i32> {
    Ok(i32::try_from(v.as_i64().ok_or("expected integer")?)?)
}

fn field<'a>(r: &'a Record, key: &str) -> Result<&'a Value> {
    r.get(key)
        .ok_or_else(|| format!("missing field {key}").into())
}

fn double(r: &Record, key: &str) -> Result<f64> {
    let hex = field(r, key)?.as_str().ok_or("expected hex double")?;
    Ok(f64::from_bits(u64::from_str_radix(hex, 16)?))
}

fn float(r: &Record, key: &str) -> Result<f32> {
    let hex = field(r, key)?.as_str().ok_or("expected hex float")?;
    Ok(f32::from_bits(u32::from_str_radix(hex, 16)?))
}

fn number(r: &Record, key: &str) -> Result<i32> {
    int(field(r, key)?)
}

fn flag(r: &Record, key: &str) -> Result<bool> {
    field(r, key)?
        .as_bool()
        .ok_or_else(|| format!("{key} is not a bool").into())
}

fn build_world(scenario: &Value) -> Result<World> {
    let mut world = World::new();
    for cx in -2..=2 {
        for cz in -2..=2 {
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

fn behaviour(r: &Record) -> Result<Behaviour> {
    let class = field(r, "class")?.as_str().ok_or("class")?;
    let origin = || -> Result<[f64; 3]> {
        Ok([
            double(r, "startX")?,
            double(r, "startY")?,
            double(r, "startZ")?,
        ])
    };
    Ok(match class {
        "ExplosionSmokeParticle" => Behaviour::Smoke {
            drag: 0.9,
            base: 0,
            lift: false,
        },
        "FireSmokeParticle" | "LargeFireSmokeParticle" => Behaviour::Smoke {
            drag: 0.96,
            base: 0,
            lift: true,
        },
        "SpellParticle" => Behaviour::Smoke {
            drag: 0.96,
            base: number(r, "textureIndex")?,
            lift: true,
        },
        "DamageParticle" => Behaviour::Crit,
        "EmotionParticle" => Behaviour::Drift {
            drag: 0.86,
            animate: false,
            lift: true,
        },
        "NoteParticle" => Behaviour::Drift {
            drag: 0.66,
            animate: false,
            lift: true,
        },
        "FlameParticle" => Behaviour::Drift {
            drag: 0.96,
            animate: false,
            lift: true,
        },
        "CloudParticle" => Behaviour::Drift {
            drag: 0.96,
            animate: true,
            lift: false,
        },
        "RedstoneParticle" => Behaviour::Drift {
            drag: 0.96,
            animate: true,
            lift: true,
        },
        "VillageParticle" => Behaviour::Countdown { drag: 0.99 },
        "RainSplashParticle" | "WaterSplashParticle" => Behaviour::Splash,
        "LavaEmberParticle" => Behaviour::Lava,
        "SnowShovelParticle" => Behaviour::Shovel,
        "Explosion" => Behaviour::Spark,
        "PortalParticle" => Behaviour::Portal { origin: origin()? },
        "EnchantGlyphParticle" => Behaviour::Enchant { origin: origin()? },
        "WaterBubbleParticle" => Behaviour::Bubble,
        "SuspendedParticle" => Behaviour::Suspended,
        "BlockLeakParticle" => Behaviour::Drip {
            lava: float(r, "red")? == 1.0,
            hang: number(r, "ticks")?,
        },
        "SnowballParticle" | "BlockDustParticle" | "BlockParticle" | "BarrierParticle" => {
            Behaviour::Falling
        }
        "FootstepParticle" => Behaviour::Fixed {
            frame: number(r, "footstepAge")?,
            frames: number(r, "footstepMaxAge")?,
        },
        "LargeExplosionParticle" => Behaviour::Fixed {
            frame: number(r, "field_1712")?,
            frames: number(r, "field_1713")?,
        },
        "ExplosionEmitterParticle" => Behaviour::Fixed {
            frame: number(r, "age_")?,
            frames: number(r, "maxAge_")?,
        },
        other => return Err(format!("unmapped particle class {other}").into()),
    })
}

fn base_scale(r: &Record) -> Result<f32> {
    if r.contains_key("prevScale") {
        float(r, "prevScale")
    } else {
        float(r, "scale")
    }
}

fn particle(r: &Record) -> Result<Particle> {
    let pos = [double(r, "x")?, double(r, "y")?, double(r, "z")?];
    let vel = [double(r, "vx")?, double(r, "vy")?, double(r, "vz")?];
    let mut p = Particle::new(pos, vel, behaviour(r)?);
    let b: Vec<f64> = field(r, "box")?
        .as_array()
        .ok_or("box")?
        .iter()
        .map(|v| -> Result<f64> {
            Ok(f64::from_bits(u64::from_str_radix(
                v.as_str().ok_or("box value")?,
                16,
            )?))
        })
        .collect::<Result<_>>()?;
    p.bb = Aabb {
        min_x: b[0],
        min_y: b[1],
        min_z: b[2],
        max_x: b[3],
        max_y: b[4],
        max_z: b[5],
    };
    p.age = number(r, "age")?;
    p.max_age = number(r, "maxAge")?;
    p.scale = base_scale(r)?;
    p.colour = [float(r, "red")?, float(r, "green")?, float(r, "blue")?];
    p.alpha = float(r, "alpha")?;
    p.gravity = float(r, "gravityStrength")?;
    p.sprite = Sprite::Sheet {
        cell: [number(r, "field_5935")?, number(r, "field_5936")?],
    };
    p.on_ground = flag(r, "on_ground")?;
    p.collides = !flag(r, "no_clip")?;
    Ok(p)
}

fn differences(p: &Particle, r: &Record) -> Result<Vec<String>> {
    let mut out = Vec::new();
    let mut check = |name: &str, ours: String, theirs: String| {
        if ours != theirs {
            out.push(format!("{name}: ours {ours}, vanilla {theirs}"));
        }
    };
    let names = ["x", "y", "z"];
    for (i, name) in names.iter().enumerate() {
        check(name, p.pos[i].to_string(), double(r, name)?.to_string());
    }
    let names = ["vx", "vy", "vz"];
    for (i, name) in names.iter().enumerate() {
        check(name, p.vel[i].to_string(), double(r, name)?.to_string());
    }
    check(
        "on_ground",
        p.on_ground.to_string(),
        flag(r, "on_ground")?.to_string(),
    );
    if !matches!(p.behaviour, Behaviour::Fixed { .. }) {
        check("age", p.age.to_string(), number(r, "age")?.to_string());
        check(
            "max_age",
            p.max_age.to_string(),
            number(r, "maxAge")?.to_string(),
        );
    }
    let names = ["red", "green", "blue"];
    for (i, name) in names.iter().enumerate() {
        check(name, p.colour[i].to_string(), float(r, name)?.to_string());
    }
    check("alpha", p.alpha.to_string(), float(r, "alpha")?.to_string());
    check("scale", p.scale.to_string(), base_scale(r)?.to_string());
    if let Sprite::Sheet { cell } = p.sprite {
        check(
            "sprite",
            format!("{cell:?}"),
            format!("{:?}", [number(r, "field_5935")?, number(r, "field_5936")?]),
        );
    }
    Ok(out)
}

const NOT_MODELLED: &[&str] = &["FishingParticle"];

struct Tracked {
    label: String,
    particle: Particle,
    done: bool,
}

fn replay(name: &str) -> Result<(usize, Vec<String>)> {
    let scenario: Value = serde_json::from_str(&fs::read_to_string(
        dir("scenarios").join(format!("{name}.json")),
    )?)?;
    let trace: Value = serde_json::from_str(&fs::read_to_string(
        dir("traces").join(format!("{name}.json")),
    )?)?;
    let world = build_world(&scenario)?;
    let mut rng = Rng::new(1);
    let mut boxes = Vec::new();
    let mut tracked: Vec<Tracked> = Vec::new();
    let mut failures = Vec::new();
    let mut checked = 0;
    for tick in trace["ticks"].as_array().ok_or("ticks")? {
        let Some(states) = tick.get("particles").and_then(Value::as_array) else {
            continue;
        };
        for spawn in tick["spawned"].as_array().ok_or("spawned")? {
            let r = spawn.as_object().ok_or("spawn record")?;
            let class = field(r, "class")?.as_str().ok_or("class")?;
            let skip = NOT_MODELLED.contains(&class);
            tracked.push(Tracked {
                label: format!("{name} #{} {class}", tracked.len()),
                particle: if skip {
                    Particle::new([0.0; 3], [0.0; 3], Behaviour::Falling)
                } else {
                    particle(r)?
                },
                done: skip,
            });
        }
        if states.len() != tracked.len() {
            return Err(format!("{name}: particle list does not match spawns").into());
        }
        let t = int(&tick["tick"])?;
        for (item, state) in tracked.iter_mut().zip(states) {
            if item.done {
                continue;
            }
            let Some(r) = state.as_object() else {
                item.done = true;
                continue;
            };
            let alive = step(&mut item.particle, &world, &mut boxes, &mut rng);
            let removed = flag(r, "removed")?;
            if matches!(item.particle.behaviour, Behaviour::Splash)
                && (item.particle.on_ground || flag(r, "on_ground")?)
            {
                item.done = true;
                continue;
            }
            checked += 1;
            if alive == removed {
                failures.push(format!(
                    "{} tick {t}: ours alive {alive}, vanilla removed {removed}",
                    item.label
                ));
                item.done = true;
            } else if removed {
                item.done = true;
            } else {
                let diff = differences(&item.particle, r)?;
                if !diff.is_empty() {
                    failures.push(format!("{} tick {t}: {}", item.label, diff.join("; ")));
                    item.done = true;
                }
            }
        }
    }
    Ok((checked, failures))
}

#[test]
fn particles_match_vanilla_1_8_9_tick_for_tick() -> Result {
    let mut failures = Vec::new();
    let mut checked = 0;
    for name in ["particles_fall", "particles_ceiling", "particles_water"] {
        let (n, f) = replay(name)?;
        checked += n;
        failures.extend(f);
    }
    assert!(checked > 2000, "only {checked} particle ticks compared");
    assert!(
        failures.is_empty(),
        "{} particles differ, first mismatch each:\n{}",
        failures.len(),
        failures.join("\n")
    );
    Ok(())
}

const CRIT_DRAG: f64 = 0.699_999_988_079_071;
const CRIT_NOISE: f64 = 0.02;
const CRIT_LIFT: f64 = 0.01;
const TOLERANCE: f64 = 1e-9;

fn vector(v: &Value) -> Result<[f64; 3]> {
    let a = v.as_array().ok_or("expected vector")?;
    let get = |i: usize| -> Result<f64> { a.get(i).and_then(Value::as_f64).ok_or("vector".into()) };
    Ok([get(0)?, get(1)?, get(2)?])
}

fn hex_vector(r: &Record, keys: [&str; 3]) -> Result<[f64; 3]> {
    Ok([
        double(r, keys[0])?,
        double(r, keys[1])?,
        double(r, keys[2])?,
    ])
}

fn close(label: &str, ours: [f64; 3], theirs: [f64; 3], tolerance: f64) -> Option<String> {
    (0..3)
        .any(|i| (ours[i] - theirs[i]).abs() > tolerance)
        .then(|| format!("{label}: ours {ours:?}, vanilla {theirs:?}"))
}

fn packet_crits(name: &str) -> Result<(usize, Vec<String>)> {
    let scenario: Value = serde_json::from_str(&fs::read_to_string(
        dir("scenarios").join(format!("{name}.json")),
    )?)?;
    let trace: Value = serde_json::from_str(&fs::read_to_string(
        dir("traces").join(format!("{name}.json")),
    )?)?;
    let world = build_world(&scenario)?;
    let ticks = trace["ticks"].as_array().ok_or("ticks")?;
    let mut births = Vec::new();
    let mut index = 0;
    for (row, tick) in ticks.iter().enumerate() {
        for spawned in tick["spawned"].as_array().into_iter().flatten() {
            let r = spawned.as_object().ok_or("spawn record")?;
            if field(r, "class")?.as_str() == Some("DamageParticle") {
                births.push((row, index, r));
            }
            index += 1;
        }
    }
    let events: Vec<&Value> = scenario["events"]
        .as_array()
        .ok_or("events")?
        .iter()
        .map(|e| &e["particle"])
        .filter(|p| matches!(p["id"].as_i64(), Some(9 | 10)))
        .collect();
    if events.len() != births.len() {
        return Err(format!("{name}: crit events do not match crit spawns").into());
    }
    let mut failures = Vec::new();
    let mut checked = 0;
    let mut rng = Rng::new(1);
    let mut boxes = Vec::new();
    for (n, (event, (row, index, birth))) in events.iter().zip(births).enumerate() {
        let label = format!("{name} crit #{n}");
        let id = int(&event["id"])?;
        let at = vector(&event["at"])?;
        let velocity = vector(&event["velocity"])?;
        let packet = Packet {
            id,
            long_distance: false,
            position: at.map(|a| a as f32),
            offset: velocity.map(|v| v as f32),
            speed: 1.0,
            count: 0,
            data: [0, 0],
        };
        let mut system = ParticleSystem::new(n as u64 + 1);
        from_packet(&mut system, &packet, at, |_, _| None);
        let &[mut p] = system.particles() else {
            return Err(format!("{label}: from_packet made {} particles", system.len()).into());
        };
        let cell = [number(birth, "field_5935")?, number(birth, "field_5936")?];
        if p.sprite != (Sprite::Sheet { cell }) || !matches!(p.behaviour, Behaviour::Crit) {
            failures.push(format!("{label}: kind {:?} {:?}", p.behaviour, p.sprite));
            continue;
        }
        let spawn = hex_vector(birth, ["x", "y", "z"])?;
        let vanilla_start = [spawn[0] - at[0], spawn[1] - at[1], spawn[2] - at[2]];
        let nominal = [
            velocity[0] * 0.4,
            velocity[1] * 0.4 + CRIT_LIFT,
            velocity[2] * 0.4,
        ];
        failures.extend(close(
            &format!("{label} start velocity"),
            p.vel,
            nominal,
            CRIT_NOISE,
        ));
        failures.extend(close(
            &format!("{label} vanilla start velocity"),
            vanilla_start,
            nominal,
            CRIT_NOISE,
        ));
        failures.extend(close(&format!("{label} start"), p.pos, at, 1e-6));
        p.pos = at;
        p.bb = Aabb::new(
            at[0] - 0.1,
            at[1],
            at[2] - 0.1,
            at[0] + 0.1,
            at[1] + 0.2,
            at[2] + 0.1,
        );
        p.vel = vanilla_start;
        p.max_age = number(birth, "maxAge")?;
        let mut states = vec![(birth, true)];
        for tick in &ticks[row..] {
            let Some(state) = tick["particles"].get(index).and_then(Value::as_object) else {
                break;
            };
            states.push((state, false));
        }
        for (t, (state, is_birth)) in states.into_iter().enumerate() {
            let alive = step(&mut p, &world, &mut boxes, &mut rng);
            let removed = !is_birth && flag(state, "removed")?;
            checked += 1;
            if alive == removed {
                failures.push(format!(
                    "{label} tick {t}: ours alive {alive}, vanilla removed {removed}"
                ));
                break;
            }
            if removed {
                break;
            }
            let diff = [
                close("pos", p.pos, hex_vector(state, ["x", "y", "z"])?, TOLERANCE),
                close(
                    "vel",
                    p.vel,
                    hex_vector(state, ["vx", "vy", "vz"])?,
                    TOLERANCE,
                ),
                (p.age != number(state, "age")?).then(|| format!("age {}", p.age)),
                (p.on_ground != flag(state, "on_ground")?).then(|| "on_ground".to_string()),
            ];
            let diff: Vec<String> = diff.into_iter().flatten().collect();
            if !diff.is_empty() {
                failures.push(format!("{label} tick {t}: {}", diff.join("; ")));
                break;
            }
        }
    }
    Ok((checked, failures))
}

#[test]
fn packet_crits_from_from_packet_match_vanilla_1_8_9_tick_for_tick() -> Result {
    let mut failures = Vec::new();
    let mut checked = 0;
    for name in ["particles_fall", "particles_ceiling", "particles_water"] {
        let (n, f) = packet_crits(name)?;
        checked += n;
        failures.extend(f);
    }
    assert!(checked >= 40, "only {checked} crit ticks compared");
    assert!(failures.is_empty(), "{}", failures.join("\n"));
    Ok(())
}

struct Spark {
    start: [f64; 3],
    sphere: [f64; 3],
    noise: [f64; 3],
}

fn spark(pos: [f64; 3], vel: [f64; 3], gravity: f64, centre: [f64; 3], spread: [f64; 3]) -> Spark {
    let first = [
        vel[0] / CRIT_DRAG,
        (vel[1] + gravity) / CRIT_DRAG,
        vel[2] / CRIT_DRAG,
    ];
    let start = [pos[0] - first[0], pos[1] - first[1], pos[2] - first[2]];
    let sphere = [0, 1, 2].map(|i| (start[i] - centre[i]) / spread[i]);
    let noise = [0, 1, 2].map(|i| first[i] - sphere[i] * 0.4);
    Spark {
        start,
        sphere,
        noise,
    }
}

fn mean(values: &[Spark], axis: usize) -> f64 {
    values.iter().map(|s| s.noise[axis]).sum::<f64>() / values.len().max(1) as f64
}

#[test]
fn attack_crits_from_critical_wave_match_vanilla_1_8_9() -> Result {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../mako-client/tests/fixtures");
    let mut world = World::new();
    for cx in -2..=2 {
        for cz in -2..=2 {
            world.insert_column(ColumnPos { x: cx, z: cz }, Column::empty());
        }
    }
    let mut failures = Vec::new();
    let mut compared = 0;
    let (mut all_ours, mut all_vanilla) = (Vec::new(), Vec::new());
    for name in ["critical_animation", "critical_plain", "critical_enchanted"] {
        let trace: Value =
            serde_json::from_str(&fs::read_to_string(fixtures.join(format!("{name}.json")))?)?;
        let ticks = trace["ticks"].as_array().ok_or("ticks")?;
        let target = ticks
            .iter()
            .find_map(|t| t["entities"].get(0))
            .ok_or("no target box")?;
        let b: Vec<f64> = target["box"]
            .as_array()
            .ok_or("box")?
            .iter()
            .map(|v| -> Result<f64> {
                Ok(f64::from_bits(u64::from_str_radix(
                    v.as_str().ok_or("box value")?,
                    16,
                )?))
            })
            .collect::<Result<_>>()?;
        let (width, height) = ((b[3] - b[0]) as f32, (b[4] - b[1]) as f32);
        let centre = [
            (b[0] + b[3]) / 2.0,
            b[1] + f64::from(height) / 2.0,
            (b[2] + b[5]) / 2.0,
        ];
        let spread = [
            f64::from(width) / 4.0,
            f64::from(height) / 4.0,
            f64::from(width) / 4.0,
        ];
        let mut ours = Vec::new();
        let mut gravity = None;
        for seed in 1..=256 {
            let mut system = ParticleSystem::new(seed);
            critical_wave(
                &mut system,
                &world,
                centre,
                width,
                height,
                seed % 2 == 0,
                1.0,
            );
            for p in system.particles() {
                let first = [0, 1, 2].map(|i| p.pos[i] - p.prev[i]);
                let pull = first[1] * CRIT_DRAG - p.vel[1];
                if (*gravity.get_or_insert(pull) - pull).abs() > TOLERANCE {
                    failures.push(format!("{name}: our first tick pull varies, {pull}"));
                }
                ours.push(spark(p.pos, p.vel, pull, centre, spread));
            }
        }
        let gravity = gravity.ok_or("critical_wave made no particles")?;
        let mut vanilla = Vec::new();
        for tick in ticks {
            for r in tick["hit_particles"].as_array().into_iter().flatten() {
                let r = r.as_object().ok_or("hit particle")?;
                if number(r, "age")? != 1 {
                    return Err(format!("{name}: hit particle not recorded at age 1").into());
                }
                let pos = hex_vector(r, ["x", "y", "z"])?;
                let vel = hex_vector(r, ["vx", "vy", "vz"])?;
                vanilla.push(spark(pos, vel, gravity, centre, spread));
            }
        }
        for (who, sparks) in [("ours", &ours), ("vanilla", &vanilla)] {
            for s in sparks.iter() {
                let norm = s.sphere.iter().map(|d| d * d).sum::<f64>().sqrt();
                if norm > 1.0 + TOLERANCE {
                    failures.push(format!(
                        "{name} {who}: start {:?} lies outside the emitter sphere ({norm})",
                        s.start
                    ));
                }
            }
        }
        let centre_noise = [0, 1, 2].map(|axis| mean(&ours, axis));
        for s in &vanilla {
            compared += 1;
            failures.extend(close(
                &format!("{name} start velocity noise"),
                s.noise,
                centre_noise,
                CRIT_NOISE,
            ));
        }
        all_ours.extend(ours);
        all_vanilla.extend(vanilla);
    }
    failures.extend(close(
        "mean start velocity noise",
        [0, 1, 2].map(|axis| mean(&all_vanilla, axis)),
        [0, 1, 2].map(|axis| mean(&all_ours, axis)),
        0.003,
    ));
    assert!(compared > 100, "only {compared} hit particles compared");
    assert!(failures.is_empty(), "{}", failures.join("\n"));
    Ok(())
}
