use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};

use mako_particles::{Behaviour, Particle, Rng, Sprite, step};
use mako_physics::Aabb;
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
        "DamageParticle" => Behaviour::Crit { gravity: 0.02 },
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
