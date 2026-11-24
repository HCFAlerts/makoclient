use std::path::Path;

use mako_mods::{KeyBind, SettingValue};
use serde_json::{Map, Value};

use crate::keys;
use crate::mods::{Column, RawMod, map_mods};
use crate::options::{self, KeyMode};
use crate::reader::{Scan, valid_name};
use crate::report::{ImportReport, Install, ModChange, Reason, Unmapped, change_for, note};
use crate::servers;

const MOD_KEYS: &[(&str, &str)] = &[
    ("Zoom Key", mako_mods::ZOOM),
    ("Freelook", mako_mods::FREELOOK),
];

pub(crate) fn import(install: &Install, report: &mut ImportReport) {
    let mut scan = Scan::default();
    let root = install.game_dir.as_path();
    let game = root.join("settings").join("game");
    let profile = active_profile(&mut scan, &game);
    if let Some(name) = &profile {
        let label = format!("settings/game/{name}/mods.json");
        if let Some(Value::Object(mods)) = scan.json(&game.join(name).join("mods.json"), &label) {
            let (changes, unmapped) = map_mods(&raw_mods(&mods), Column::Lunar);
            report.mod_changes = changes;
            scan.unmapped.extend(unmapped);
        }
    }
    report.profile = profile;

    let options_dir = root.join("profiles").join("1.8");
    let mut pairs = Vec::new();
    if let Some(text) = scan.text(&options_dir.join("options.txt"), "profiles/1.8/options.txt") {
        pairs.extend(options::parse_pairs(&text));
    }
    if let Some(Value::Object(map)) = scan.json(
        &options_dir.join("optionsLC.txt"),
        "profiles/1.8/optionsLC.txt",
    ) {
        pairs.extend(options::json_pairs(&map));
    }
    let mapped = options::map_options(&pairs, KeyMode::Names);
    report.option_lines = mapped.lines;
    report.sounds = mapped.sounds;
    scan.unmapped.extend(mapped.unmapped);
    let mut places = vec![(options_dir.as_path(), "profiles/1.8/servers.dat")];
    if let Some(shared) = &install.shared_dir {
        places.push((shared.as_path(), ".minecraft/servers.dat"));
    }
    report.servers = servers::read_first(&mut scan, &places);
    apply_mod_keys(&pairs, &mut report.mod_changes, &mut scan.unmapped);
    report.unmapped.extend(scan.unmapped);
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
                scale: None,
            })
        })
        .collect()
}

fn apply_mod_keys(
    pairs: &[(String, String)],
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
        let Some(code) = keys::from_name(value) else {
            continue;
        };
        if code == 0 {
            continue;
        }
        match MOD_KEYS.iter().find(|(known, _)| *known == name) {
            Some((_, id)) if mako_mods::find(id).is_some() => {
                change_for(changes, id)
                    .settings
                    .push(("key", SettingValue::Key(KeyBind::single(code))));
            }
            _ => unmapped.push(note(key, Reason::NoEquivalent)),
        }
    }
}
