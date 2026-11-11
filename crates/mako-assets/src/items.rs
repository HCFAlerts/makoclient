use std::collections::HashMap;

use serde_json::Value;

use crate::{Image, Result, VersionJar};

pub const ICON: u32 = 16;
const CELL: u32 = ICON + 2;
const MAX_PARENTS: usize = 16;
const MAX_TEXTURE_LINKS: usize = 8;
const ITEM_MODELS: &str = "assets/minecraft/models/item/";
const ICON_DIRS: [(&str, &str); 2] = [
    ("assets/minecraft/textures/items/", "items/"),
    ("assets/minecraft/textures/blocks/", "blocks/"),
];
const AMBIENT: f32 = 0.4;
const DIFFUSE: f32 = 0.6;
const LIGHTS: [[f32; 3]; 2] = [[0.2, 1.0, -0.7], [-0.2, 1.0, 0.7]];

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Layer {
    pub icon: [f32; 2],
    pub tint: u8,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GuiQuad {
    pub pos: [[f32; 2]; 4],
    pub uv: [[f32; 2]; 4],
    pub shade: f32,
    pub tinted: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ItemModel {
    Flat(Vec<Layer>),
    Block(Vec<GuiQuad>),
}

#[derive(Debug, Clone, Default)]
pub struct ItemModels {
    models: HashMap<String, ItemModel>,
}

impl ItemModels {
    pub fn get(&self, name: &str) -> Option<&ItemModel> {
        self.models.get(name)
    }

    pub fn len(&self) -> usize {
        self.models.len()
    }

    pub fn is_empty(&self) -> bool {
        self.models.is_empty()
    }
}

pub fn place_icons(
    jar: &mut VersionJar,
    rgba: &mut [u8],
    size: u32,
    top: u32,
) -> Result<HashMap<String, [f32; 2]>> {
    let mut sorted: Vec<String> = jar
        .entry_names()
        .into_iter()
        .filter(|n| {
            ICON_DIRS
                .iter()
                .any(|(dir, _)| icon_key(n, dir, "").is_some())
        })
        .collect();
    sorted.sort();
    let cols = size / CELL;
    let rows = (size - top) / CELL;
    let mut icons = HashMap::new();
    let mut index = 0u32;
    for name in &sorted {
        let Some(key) = ICON_DIRS
            .iter()
            .find_map(|(dir, prefix)| icon_key(name, dir, prefix))
        else {
            continue;
        };
        if index >= cols * rows {
            log::warn!("gui atlas full, skipping icon {key}");
            break;
        }
        let image = match crate::decode_png(&jar.read(name)?) {
            Ok(image) if image.width > 0 && image.height >= image.width => image,
            Ok(_) => continue,
            Err(e) => {
                log::warn!("skipping icon {name}: {e}");
                continue;
            }
        };
        let x0 = (index % cols) * CELL;
        let y0 = top + (index / cols) * CELL;
        blit_padded(rgba, size, &image, x0, y0);
        icons.insert(key, [(x0 + 1) as f32, (y0 + 1) as f32]);
        index += 1;
    }
    Ok(icons)
}

fn icon_key(name: &str, dir: &str, prefix: &str) -> Option<String> {
    let stem = name.strip_prefix(dir)?.strip_suffix(".png")?;
    (!stem.is_empty() && !stem.contains('/')).then(|| format!("{prefix}{stem}"))
}

fn blit_padded(dst: &mut [u8], size: u32, src: &Image, x0: u32, y0: u32) {
    let frame = src.width;
    for y in 0..CELL {
        let sy = (y.saturating_sub(1).min(ICON - 1) * frame / ICON) as usize;
        for x in 0..CELL {
            let sx = (x.saturating_sub(1).min(ICON - 1) * frame / ICON) as usize;
            let s = (sy * src.width as usize + sx) * 4;
            let d = ((y0 + y) as usize * size as usize + (x0 + x) as usize) * 4;
            if let (Some(from), Some(to)) = (src.rgba.get(s..s + 4), dst.get_mut(d..d + 4)) {
                to.copy_from_slice(from);
            }
        }
    }
}

impl VersionJar {
    fn entry_names(&self) -> Vec<String> {
        self.archive
            .file_names()
            .filter_map(|n| n.ok().map(|n| n.into_owned()))
            .collect()
    }

    pub fn item_models(&mut self, icons: &HashMap<String, [f32; 2]>) -> ItemModels {
        let names: Vec<String> = self
            .entry_names()
            .iter()
            .filter_map(|n| n.strip_prefix(ITEM_MODELS)?.strip_suffix(".json"))
            .filter(|n| !n.contains('/'))
            .map(str::to_string)
            .collect();
        let mut models = HashMap::new();
        for name in names {
            match self.bake_item(&name, icons) {
                Ok(Some(model)) => {
                    models.insert(name, model);
                }
                Ok(None) => {}
                Err(e) => log::warn!("skipping item model {name}: {e}"),
            }
        }
        ItemModels { models }
    }

    fn model_json(&mut self, path: &str) -> Result<Value> {
        let bytes = self.read(&format!("assets/minecraft/models/{path}.json"))?;
        serde_json::from_slice(&bytes)
            .map_err(|e| crate::Error::UnsupportedImage(format!("{path}: {e}")))
    }

    fn bake_item(
        &mut self,
        name: &str,
        icons: &HashMap<String, [f32; 2]>,
    ) -> Result<Option<ItemModel>> {
        let mut chain = vec![self.model_json(&format!("item/{name}"))?];
        let mut generated = false;
        while chain.len() < MAX_PARENTS {
            let Some(parent) = chain
                .last()
                .and_then(|m| m.get("parent"))
                .and_then(Value::as_str)
                .map(str::to_string)
            else {
                break;
            };
            match parent.as_str() {
                "builtin/generated" | "builtin/compass" | "builtin/clock" => {
                    generated = true;
                    break;
                }
                "builtin/entity" => return Ok(None),
                path => chain.push(self.model_json(path)?),
            }
        }
        let textures = merged_textures(&chain);
        if generated {
            let layers: Vec<Layer> = (0..5u8)
                .map_while(|i| {
                    let texture = resolve(&textures, &format!("layer{i}"))?;
                    Some(Layer {
                        icon: *icons.get(texture)?,
                        tint: i,
                    })
                })
                .collect();
            return Ok((!layers.is_empty()).then_some(ItemModel::Flat(layers)));
        }
        let Some(elements) = chain
            .iter()
            .find_map(|m| m.get("elements").and_then(Value::as_array))
        else {
            return Ok(None);
        };
        let display = chain.iter().find_map(|m| m.get("display")?.get("gui"));
        let transform = Display::from_json(display);
        let mut quads = Vec::new();
        for element in elements {
            bake_element(element, &textures, icons, &transform, &mut quads);
        }
        quads.sort_by(|a, b| a.1.total_cmp(&b.1));
        Ok(Some(ItemModel::Block(
            quads.into_iter().map(|(q, _)| q).collect(),
        )))
    }
}

fn merged_textures(chain: &[Value]) -> HashMap<String, String> {
    let mut textures = HashMap::new();
    for model in chain.iter().rev() {
        if let Some(map) = model.get("textures").and_then(Value::as_object) {
            for (key, value) in map {
                if let Some(value) = value.as_str() {
                    textures.insert(key.clone(), value.to_string());
                }
            }
        }
    }
    textures
}

fn resolve<'a>(textures: &'a HashMap<String, String>, key: &str) -> Option<&'a str> {
    let mut current = textures.get(key.strip_prefix('#').unwrap_or(key))?;
    for _ in 0..MAX_TEXTURE_LINKS {
        match current.strip_prefix('#') {
            Some(next) => current = textures.get(next)?,
            None => return Some(current),
        }
    }
    None
}

type Vec3 = [f32; 3];

fn rotate_x(v: Vec3, degrees: f32) -> Vec3 {
    let (s, c) = degrees.to_radians().sin_cos();
    [v[0], v[1] * c - v[2] * s, v[1] * s + v[2] * c]
}

fn rotate_y(v: Vec3, degrees: f32) -> Vec3 {
    let (s, c) = degrees.to_radians().sin_cos();
    [v[0] * c + v[2] * s, v[1], -v[0] * s + v[2] * c]
}

fn rotate_z(v: Vec3, degrees: f32) -> Vec3 {
    let (s, c) = degrees.to_radians().sin_cos();
    [v[0] * c - v[1] * s, v[0] * s + v[1] * c, v[2]]
}

fn normalize(v: Vec3) -> Vec3 {
    let len = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    if len > 0.0 {
        [v[0] / len, v[1] / len, v[2] / len]
    } else {
        v
    }
}

fn dot(a: Vec3, b: Vec3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

#[derive(Debug, Clone, Copy)]
struct Display {
    rotation: Vec3,
    translation: Vec3,
    scale: Vec3,
}

impl Display {
    fn from_json(value: Option<&Value>) -> Self {
        let triple = |key: &str, default: f32| -> Vec3 {
            let read = |i: usize| {
                value
                    .and_then(|v| v.get(key))
                    .and_then(|v| v.get(i))
                    .and_then(Value::as_f64)
                    .map_or(default, |v| v as f32)
            };
            [read(0), read(1), read(2)]
        };
        let t = triple("translation", 0.0);
        let s = triple("scale", 1.0);
        Self {
            rotation: triple("rotation", 0.0),
            translation: t.map(|v| (v / 16.0).clamp(-1.5, 1.5)),
            scale: s.map(|v| v.clamp(-4.0, 4.0)),
        }
    }

    fn rotate(&self, v: Vec3) -> Vec3 {
        let v = rotate_z(v, self.rotation[2]);
        let v = rotate_x(v, self.rotation[0]);
        rotate_y(v, self.rotation[1])
    }

    fn point(&self, p: Vec3) -> Vec3 {
        let q = [
            (p[0] - 0.5) * 0.5 * self.scale[0],
            (p[1] - 0.5) * 0.5 * self.scale[1],
            (p[2] - 0.5) * 0.5 * self.scale[2],
        ];
        let q = self.rotate(q);
        let q = [
            (q[0] + self.translation[0]) * 20.0,
            (q[1] + self.translation[1]) * 20.0,
            (q[2] + self.translation[2]) * 20.0,
        ];
        let q = rotate_x(rotate_y(q, -135.0), 210.0);
        [q[0] + 8.0, q[1] + 8.0, -q[2]]
    }

    fn normal(&self, n: Vec3) -> Vec3 {
        let n = rotate_x(rotate_y(self.rotate(n), -135.0), 210.0);
        normalize([n[0], n[1], -n[2]])
    }
}

fn light_dirs() -> [Vec3; 2] {
    LIGHTS.map(|l| rotate_y(rotate_x(normalize(l), 165.0), -30.0))
}

fn brightness(normal: Vec3) -> f32 {
    let lit: f32 = light_dirs()
        .iter()
        .map(|l| DIFFUSE * dot(normal, *l).max(0.0))
        .sum();
    (AMBIENT + lit).min(1.0)
}

const FACES: [(&str, Vec3); 6] = [
    ("down", [0.0, -1.0, 0.0]),
    ("up", [0.0, 1.0, 0.0]),
    ("north", [0.0, 0.0, -1.0]),
    ("south", [0.0, 0.0, 1.0]),
    ("west", [-1.0, 0.0, 0.0]),
    ("east", [1.0, 0.0, 0.0]),
];

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

fn face_point(face: &str, from: Vec3, to: Vec3, s: f32, t: f32) -> Vec3 {
    let [fx, fy, fz] = from;
    let [tx, ty, tz] = to;
    match face {
        "down" => [lerp(fx, tx, s), fy, lerp(tz, fz, t)],
        "up" => [lerp(fx, tx, s), ty, lerp(fz, tz, t)],
        "north" => [lerp(tx, fx, s), lerp(ty, fy, t), fz],
        "south" => [lerp(fx, tx, s), lerp(ty, fy, t), tz],
        "west" => [fx, lerp(ty, fy, t), lerp(fz, tz, s)],
        _ => [tx, lerp(ty, fy, t), lerp(tz, fz, s)],
    }
}

fn default_uv(face: &str, from: Vec3, to: Vec3) -> [f32; 4] {
    let [fx, fy, fz] = from;
    let [tx, ty, tz] = to;
    match face {
        "down" => [fx, 16.0 - tz, tx, 16.0 - fz],
        "up" => [fx, fz, tx, tz],
        "north" => [16.0 - tx, 16.0 - ty, 16.0 - fx, 16.0 - fy],
        "south" => [fx, 16.0 - ty, tx, 16.0 - fy],
        "west" => [fz, 16.0 - ty, tz, 16.0 - fy],
        _ => [16.0 - tz, 16.0 - ty, 16.0 - fz, 16.0 - fy],
    }
}

fn vec3(value: Option<&Value>) -> Option<Vec3> {
    let v = value?.as_array()?;
    let get = |i: usize| v.get(i).and_then(Value::as_f64).map(|x| x as f32);
    Some([get(0)?, get(1)?, get(2)?])
}

fn element_rotation(element: &Value, p: Vec3) -> Vec3 {
    let Some(rotation) = element.get("rotation") else {
        return p;
    };
    let origin = vec3(rotation.get("origin")).unwrap_or([8.0, 8.0, 8.0]);
    let angle = rotation.get("angle").and_then(Value::as_f64).unwrap_or(0.0) as f32;
    let axis = rotation.get("axis").and_then(Value::as_str).unwrap_or("y");
    let rescale = rotation
        .get("rescale")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let d = [p[0] - origin[0], p[1] - origin[1], p[2] - origin[2]];
    let mut r = match axis {
        "x" => rotate_x(d, angle),
        "z" => rotate_z(d, angle),
        _ => rotate_y(d, angle),
    };
    if rescale {
        let k = 1.0 / angle.to_radians().cos();
        let keep = match axis {
            "x" => 0,
            "z" => 2,
            _ => 1,
        };
        for (i, v) in r.iter_mut().enumerate() {
            if i != keep {
                *v *= k;
            }
        }
    }
    [r[0] + origin[0], r[1] + origin[1], r[2] + origin[2]]
}

fn bake_element(
    element: &Value,
    textures: &HashMap<String, String>,
    icons: &HashMap<String, [f32; 2]>,
    transform: &Display,
    out: &mut Vec<(GuiQuad, f32)>,
) {
    let (Some(from), Some(to)) = (vec3(element.get("from")), vec3(element.get("to"))) else {
        return;
    };
    let Some(faces) = element.get("faces").and_then(Value::as_object) else {
        return;
    };
    for (face, normal) in FACES {
        let Some(spec) = faces.get(face) else {
            continue;
        };
        let rotated_normal =
            element_rotation(element, [8.0 + normal[0], 8.0 + normal[1], 8.0 + normal[2]]);
        let pivot = element_rotation(element, [8.0, 8.0, 8.0]);
        let local = normalize([
            rotated_normal[0] - pivot[0],
            rotated_normal[1] - pivot[1],
            rotated_normal[2] - pivot[2],
        ]);
        let n = transform.normal(local);
        if n[2] <= 1e-4 {
            continue;
        }
        let Some(texture) = spec
            .get("texture")
            .and_then(Value::as_str)
            .and_then(|t| resolve(textures, t))
        else {
            continue;
        };
        let Some(icon) = icons.get(texture) else {
            continue;
        };
        let uv = match spec.get("uv").and_then(Value::as_array) {
            Some(uv) if uv.len() == 4 => {
                let get = |i: usize| uv[i].as_f64().map_or(0.0, |v| v as f32);
                [get(0), get(1), get(2), get(3)]
            }
            _ => default_uv(face, from, to),
        };
        let turns = spec.get("rotation").and_then(Value::as_i64).unwrap_or(0) / 90;
        let corners = [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)];
        let mut pos = [[0.0; 2]; 4];
        let mut tex = [[0.0; 2]; 4];
        let mut depth = 0.0;
        for (i, &(s, t)) in corners.iter().enumerate() {
            let p = element_rotation(element, face_point(face, from, to, s, t));
            let q = transform.point([p[0] / 16.0, p[1] / 16.0, p[2] / 16.0]);
            pos[i] = [q[0], q[1]];
            depth += q[2];
            let (su, tv) = match turns.rem_euclid(4) {
                1 => (t, 1.0 - s),
                2 => (1.0 - s, 1.0 - t),
                3 => (1.0 - t, s),
                _ => (s, t),
            };
            let u = lerp(uv[0], uv[2], su).clamp(0.0, 16.0) / 16.0 * ICON as f32;
            let v = lerp(uv[1], uv[3], tv).clamp(0.0, 16.0) / 16.0 * ICON as f32;
            tex[i] = [icon[0] + u, icon[1] + v];
        }
        out.push((
            GuiQuad {
                pos,
                uv: tex,
                shade: brightness(n),
                tinted: spec.get("tintindex").is_some(),
            },
            depth / 4.0,
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cube_textures() -> (HashMap<String, String>, HashMap<String, [f32; 2]>) {
        let mut textures = HashMap::new();
        textures.insert("all".to_string(), "blocks/stone".to_string());
        let mut icons = HashMap::new();
        icons.insert("blocks/stone".to_string(), [100.0, 200.0]);
        (textures, icons)
    }

    fn cube() -> Value {
        let face = serde_json::json!({ "texture": "#all" });
        serde_json::json!({
            "from": [0, 0, 0],
            "to": [16, 16, 16],
            "faces": {
                "down": face, "up": face, "north": face,
                "south": face, "west": face, "east": face
            }
        })
    }

    #[test]
    fn a_cube_shows_three_faces_inside_the_slot() {
        let (textures, icons) = cube_textures();
        let mut quads = Vec::new();
        bake_element(
            &cube(),
            &textures,
            &icons,
            &Display::from_json(None),
            &mut quads,
        );
        assert_eq!(quads.len(), 3);
        let (mut min, mut max) = ([f32::MAX; 2], [f32::MIN; 2]);
        for (q, _) in &quads {
            for p in q.pos {
                for i in 0..2 {
                    min[i] = min[i].min(p[i]);
                    max[i] = max[i].max(p[i]);
                }
            }
            for uv in q.uv {
                assert!((100.0..=116.0).contains(&uv[0]) && (200.0..=216.0).contains(&uv[1]));
            }
        }
        let width = max[0] - min[0];
        let height = max[1] - min[1];
        assert!((width - 14.142).abs() < 0.01, "{width}");
        assert!((height - 15.731).abs() < 0.01, "{height}");
        assert!((min[0] + max[0] - 16.0).abs() < 0.01);
        let top = quads
            .iter()
            .map(|(q, _)| q)
            .max_by(|a, b| a.shade.total_cmp(&b.shade))
            .unwrap();
        assert_eq!(top.shade, 1.0);
        let mut shades: Vec<f32> = quads.iter().map(|(q, _)| q.shade).collect();
        shades.sort_by(f32::total_cmp);
        assert!(shades[0] < shades[1] && shades[1] < shades[2]);
    }

    #[test]
    fn display_rotation_turns_the_model() {
        let (textures, icons) = cube_textures();
        let mut slab = cube();
        slab["to"] = serde_json::json!([16, 16, 8]);
        let mut plain = Vec::new();
        bake_element(
            &slab,
            &textures,
            &icons,
            &Display::from_json(None),
            &mut plain,
        );
        let turned = serde_json::json!({ "rotation": [0, 90, 0] });
        let mut quads = Vec::new();
        bake_element(
            &slab,
            &textures,
            &icons,
            &Display::from_json(Some(&turned)),
            &mut quads,
        );
        assert_eq!(quads.len(), 3);
        let brightest = |q: &[(GuiQuad, f32)]| {
            q.iter()
                .max_by(|a, b| a.0.shade.total_cmp(&b.0.shade))
                .map(|(q, _)| q.pos.iter().map(|p| p[0]).sum::<f32>() / 4.0)
                .unwrap_or(0.0)
        };
        let side = |q: &[(GuiQuad, f32)]| {
            q.iter()
                .min_by(|a, b| a.0.shade.total_cmp(&b.0.shade))
                .map(|(q, _)| q.pos.iter().map(|p| p[0]).sum::<f32>() / 4.0)
                .unwrap_or(0.0)
        };
        assert!((brightest(&plain) - brightest(&quads)).abs() < 0.01);
        assert!((side(&plain) - side(&quads)).abs() > 1.0);
    }

    #[test]
    fn texture_links_resolve_and_loops_stop() {
        let mut textures = HashMap::new();
        textures.insert("side".to_string(), "#all".to_string());
        textures.insert("all".to_string(), "blocks/dirt".to_string());
        textures.insert("a".to_string(), "#b".to_string());
        textures.insert("b".to_string(), "#a".to_string());
        assert_eq!(resolve(&textures, "#side"), Some("blocks/dirt"));
        assert_eq!(resolve(&textures, "side"), Some("blocks/dirt"));
        assert_eq!(resolve(&textures, "#a"), None);
        assert_eq!(resolve(&textures, "#missing"), None);
    }

    #[test]
    fn padded_blit_repeats_edges() {
        let mut src = Image {
            width: 16,
            height: 32,
            rgba: vec![0; 16 * 32 * 4],
        };
        src.rgba[0..4].copy_from_slice(&[9, 8, 7, 6]);
        let size = 64;
        let mut dst = vec![0u8; (size * size * 4) as usize];
        blit_padded(&mut dst, size, &src, 0, 0);
        let px = |x: u32, y: u32| {
            let i = ((y * size + x) * 4) as usize;
            [dst[i], dst[i + 1], dst[i + 2], dst[i + 3]]
        };
        assert_eq!(px(0, 0), [9, 8, 7, 6]);
        assert_eq!(px(1, 1), [9, 8, 7, 6]);
        assert_eq!(px(2, 2), [0, 0, 0, 0]);
    }
}
