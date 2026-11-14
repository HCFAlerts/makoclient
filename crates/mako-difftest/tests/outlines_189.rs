use mako_physics::{Pick, outline_box, pick};
use mako_world::{BlockState, Column, ColumnPos, World};
use serde_json::Value;

const AT: [i32; 3] = [8, 160, 8];
type Result<T = ()> = std::result::Result<T, Box<dyn std::error::Error>>;

fn doubles<const N: usize>(value: &Value) -> Result<[f64; N]> {
    let mut values = [0.0; N];
    for (i, entry) in values.iter_mut().enumerate() {
        *entry = value[i].as_f64().ok_or("oracle coordinate")?;
    }
    Ok(values)
}

fn integers<const N: usize>(value: &Value) -> Result<[i32; N]> {
    let mut values = [0; N];
    for (i, entry) in values.iter_mut().enumerate() {
        *entry = i32::try_from(value[i].as_i64().ok_or("oracle cell")?)?;
    }
    Ok(values)
}

#[test]
fn block_outlines_and_rays_match_189() -> Result {
    let mut scratch = Vec::new();
    let mut failures = Vec::new();
    for line in include_str!("../traces/1.8.9/outlines.jsonl").lines() {
        let sample: Value = serde_json::from_str(line)?;
        let cells = sample["cells"].as_array().ok_or("oracle cells")?;
        let mut world = World::new();
        world.insert_column(ColumnPos { x: 0, z: 0 }, Column::empty());
        for cell in cells {
            let [dx, dy, dz, id, meta] = integers(cell)?;
            world.set_block(
                AT[0] + dx,
                AT[1] + dy,
                AT[2] + dz,
                BlockState::new(id as u16, meta as u8),
            );
        }
        let expected = doubles::<6>(&sample["box"])?;
        let actual = outline_box(&world, AT, &mut scratch)
            .map(|bb| [bb.min_x, bb.min_y, bb.min_z, bb.max_x, bb.max_y, bb.max_z]);
        if actual != Some(expected) {
            failures.push(format!(
                "{cells:?}: outline {actual:?}, expected {expected:?}"
            ));
        }
        for ray in sample["rays"].as_array().ok_or("oracle rays")? {
            let eye = doubles(&ray["eye"])?;
            let yaw = ray["yaw"].as_f64().ok_or("oracle yaw")? as f32;
            let pitch = ray["pitch"].as_f64().ok_or("oracle pitch")? as f32;
            let actual = match pick(&world, eye, yaw, pitch, false, [], &mut scratch) {
                Pick::Block { block, pos, face } => Some((block, pos, face)),
                _ => None,
            };
            let expected = if ray["block"].is_null() {
                None
            } else {
                Some((
                    integers(&ray["block"])?,
                    doubles::<3>(&ray["hit"])?,
                    u8::try_from(ray["face"].as_u64().ok_or("oracle face")?)?,
                ))
            };
            let same = match (actual, expected) {
                (Some((ab, ap, af)), Some((eb, ep, ef))) => {
                    ab == eb
                        && af == ef
                        && ap.into_iter().zip(ep).all(|(a, e)| (a - e).abs() <= 1e-12)
                }
                (None, None) => true,
                _ => false,
            };
            if !same {
                failures.push(format!(
                    "{cells:?}: ray {eye:?} yaw {yaw} pitch {pitch} -> {actual:?}, expected {expected:?}"
                ));
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
    Ok(())
}
