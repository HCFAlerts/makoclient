use std::cmp::Reverse;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use mako_mods::{KeyBind, SettingValue};
use serde_json::{Map, Value};

use crate::keys;
use crate::mods::{Column, RawMod, map_mods};
use crate::options::{self, KeyMode};
use crate::reader::{Scan, valid_name};
use crate::report::{
    ImportReport, Install, ModChange, Reason, Unmapped, enable_all, note, set_setting,
};
use crate::servers;

const MOD_KEYS: &[(&str, &str)] = &[
    ("Zoom Key", mako_mods::ZOOM),
    ("of.key.zoom", mako_mods::ZOOM),
    ("Freelook", mako_mods::FREELOOK),
    ("Waypoint Menu", mako_mods::WAYPOINTS),
];

const PROFILE_KEYS: &[(&str, &str, &str)] = &[
    ("ZOOM", "zoomKeybind", mako_mods::ZOOM),
    ("FREELOOK", "freelook", mako_mods::FREELOOK),
];

const OPTION_FILES: &[&str] = &["options.txt", "optionsLC.txt"];
const MAX_CONTROL_NAME_CHARS: usize = 64;

struct Source {
    dir: PathBuf,
    label: &'static str,
}

pub(crate) fn import(install: &Install, report: &mut ImportReport) {
    let mut scan = Scan::default();
    let root = install.game_dir.as_path();
    let game = root.join("settings").join("game");
    let profile = active_profile(&mut scan, &game);
    let mut profile_keys = Vec::new();
    if let Some(name) = &profile {
        let dir = game.join(name);
        let label = format!("settings/game/{name}/mods.json");
        if let Some(Value::Object(mods)) = scan.json(&dir.join("mods.json"), &label) {
            let (changes, unmapped) = map_mods(&raw_mods(&mods), Column::Lunar);
            report.mod_changes = changes;
            scan.unmapped.extend(unmapped);
            profile_keys = profile_keys_of(&mods);
        }
        let label = format!("settings/game/{name}/controls.json");
        if let Some(Value::Object(controls)) = scan.json(&dir.join("controls.json"), &label) {
            scan.unmapped.extend(bound_controls(&controls));
        }
    }
    report.profile = profile;

    let configured = game_directory(&mut scan, root);
    let sources = sources(install, configured);
    let mut pairs = Vec::new();
    if let Some(source) = sources.iter().find(|source| has_options(&source.dir)) {
        if let Some(text) = scan.text(
            &source.dir.join("options.txt"),
            &format!("{}/options.txt", source.label),
        ) {
            pairs.extend(options::parse_pairs(&text));
        }
        if let Some(Value::Object(map)) = scan.json(
            &source.dir.join("optionsLC.txt"),
            &format!("{}/optionsLC.txt", source.label),
        ) {
            pairs.extend(options::json_pairs(&map));
        }
    }
    let mode = options::key_mode(&pairs);
    let mapped = options::map_options(&pairs, mode);
    report.option_lines = mapped.lines;
    report.sounds = mapped.sounds;
    scan.unmapped.extend(mapped.unmapped);

    let labels: Vec<String> = sources
        .iter()
        .map(|source| format!("{}/servers.dat", source.label))
        .collect();
    let places: Vec<(&Path, &str)> = sources
        .iter()
        .zip(&labels)
        .map(|(source, label)| (source.dir.as_path(), label.as_str()))
        .collect();
    report.servers = servers::read_first(&mut scan, &places);

    apply_mod_keys(&pairs, mode, &mut report.mod_changes, &mut scan.unmapped);
    for (id, code) in profile_keys {
        set_setting(
            &mut report.mod_changes,
            id,
            "key",
            SettingValue::Key(KeyBind::single(code)),
        );
    }
    enable_all(&mut report.mod_changes, &mapped.enable);
    report.unmapped.extend(scan.unmapped);
}

fn game_directory(scan: &mut Scan, root: &Path) -> Option<PathBuf> {
    let value = scan.json(
        &root.join("settings").join("launcher.json"),
        "settings/launcher.json",
    )?;
    let path = PathBuf::from(value.pointer("/settings/gameDirectory")?.as_str()?.trim());
    path.is_absolute().then_some(path)
}

fn has_options(dir: &Path) -> bool {
    OPTION_FILES.iter().any(|name| dir.join(name).is_file())
}

fn modified(dir: &Path) -> Option<SystemTime> {
    OPTION_FILES
        .iter()
        .filter_map(|name| std::fs::metadata(dir.join(name)).ok()?.modified().ok())
        .max()
}

fn sources(install: &Install, configured: Option<PathBuf>) -> Vec<Source> {
    let mut rest = vec![Source {
        dir: install.game_dir.join("profiles").join("1.8"),
        label: "profiles/1.8",
    }];
    if let Some(shared) = &install.shared_dir {
        rest.push(Source {
            dir: shared.clone(),
            label: ".minecraft",
        });
    }
    if let Some(dir) = &configured {
        rest.retain(|source| source.dir != *dir);
    }
    rest.sort_by_key(|source| Reverse(modified(&source.dir)));
    let mut found: Vec<Source> = configured
        .into_iter()
        .map(|dir| Source {
            dir,
            label: "game folder",
        })
        .collect();
    found.extend(rest);
    found
}

fn active_profile(scan: &mut Scan, game: &Path) -> Option<String> {
    let value = scan.json(
        &game.join("profile_manager.json"),
        "settings/game/profile_manager.json",
    )?;
    let list: &[Value] = match &value {
        Value::Array(items) => items.as_slice(),
        Value::Object(map) => map.get("profiles")?.as_array()?.as_slice(),
        _ => return None,
    };
    let flagged = |flag: &str| {
        list.iter()
            .find(|profile| profile.get(flag).and_then(Value::as_bool) == Some(true))
    };
    let name = flagged("active")
        .or_else(|| flagged("default"))?
        .get("name")?
        .as_str()?;
    valid_name(name).then(|| name.to_string())
}

fn number(value: Option<&Value>) -> Option<f32> {
    value?.as_f64().map(|n| n as f32).filter(|n| n.is_finite())
}

fn raw_mods(mods: &Map<String, Value>) -> Vec<RawMod> {
    mods.iter()
        .filter_map(|(id, value)| {
            let entry = value.as_object()?;
            Some(RawMod {
                id: id.clone(),
                enabled: entry.get("enabled").and_then(Value::as_bool),
                anchor: entry
                    .get("position")
                    .and_then(Value::as_str)
                    .map(str::to_string),
                x: number(entry.get("x")),
                y: number(entry.get("y")),
                scale: number(
                    entry
                        .get("options")
                        .and_then(|options| options.get("scale")),
                ),
            })
        })
        .collect()
}

fn profile_keys_of(mods: &Map<String, Value>) -> Vec<(&'static str, i32)> {
    PROFILE_KEYS
        .iter()
        .filter_map(|(mod_id, option, id)| {
            let text = mods.get(*mod_id)?.get("options")?.get(*option)?.as_str()?;
            let code = keys::from_lwjgl_name(text).filter(|code| *code != 0)?;
            mako_mods::find(id).map(|_| (*id, code))
        })
        .collect()
}

fn bound_controls(controls: &Map<String, Value>) -> Vec<Unmapped> {
    controls
        .iter()
        .filter(|(name, _)| name.chars().count() <= MAX_CONTROL_NAME_CHARS)
        .filter(|(_, value)| {
            value
                .as_str()
                .is_some_and(|text| text.starts_with("KEY_") && text != "KEY_NONE")
        })
        .map(|(name, _)| note(name, Reason::NoEquivalent))
        .collect()
}

fn apply_mod_keys(
    pairs: &[(String, String)],
    mode: KeyMode,
    changes: &mut Vec<ModChange>,
    unmapped: &mut Vec<Unmapped>,
) {
    for (key, value) in pairs {
        let Some(name) = key.strip_prefix("key_") else {
            continue;
        };
        if name.starts_with("key.") {
            continue;
        }
        let Some(code) = options::key_code(value, mode) else {
            continue;
        };
        if code == 0 {
            continue;
        }
        match MOD_KEYS.iter().find(|(known, _)| *known == name) {
            Some(&(_, id)) if mako_mods::find(id).is_some() => {
                set_setting(changes, id, "key", SettingValue::Key(KeyBind::single(code)));
            }
            _ => unmapped.push(note(key, Reason::NoEquivalent)),
        }
    }
}
