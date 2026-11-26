use mako_mods::Placement;

use crate::hud;
use crate::report::{ModChange, Reason, Unmapped, note};

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct RawMod {
    pub id: String,
    pub enabled: Option<bool>,
    pub anchor: Option<String>,
    pub x: Option<f32>,
    pub y: Option<f32>,
    pub scale: Option<f32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Column {
    Lunar,
    Feather,
}

struct Row {
    mako: &'static str,
    lunar: &'static [&'static str],
    feather: &'static [&'static str],
    place: bool,
}

const fn row(
    mako: &'static str,
    lunar: &'static [&'static str],
    feather: &'static [&'static str],
) -> Row {
    Row {
        mako,
        lunar,
        feather,
        place: true,
    }
}

const fn row_without_position(
    mako: &'static str,
    lunar: &'static [&'static str],
    feather: &'static [&'static str],
) -> Row {
    Row {
        mako,
        lunar,
        feather,
        place: false,
    }
}

const ROWS: &[Row] = &[
    row(mako_mods::FPS, &["FPS"], &["fps"]),
    row(mako_mods::CPS, &["CPS"], &["cps"]),
    row(mako_mods::KEYSTROKES, &["KEYSTROKES"], &["keystrokes"]),
    row(mako_mods::PING, &["PING"], &["ping"]),
    row(mako_mods::DIRECTION, &["DIRECTION_HUD"], &["direction"]),
    row(mako_mods::ARMOR_STATUS, &["ARMORSTATUS"], &["armorStatus"]),
    row(
        mako_mods::POTION_STATUS,
        &["POTION_EFFECTS"],
        &["potionEffects"],
    ),
    row(mako_mods::COORDINATES, &["COORDINATES"], &["coordinates"]),
    row(
        mako_mods::TOGGLE_SPRINT,
        &["TOGGLE_SNEAK"],
        &["toggleSprint"],
    ),
    row_without_position(mako_mods::TOGGLE_SNEAK, &["TOGGLE_SNEAK"], &[]),
    row(mako_mods::FREELOOK, &["FREELOOK"], &[]),
    row(mako_mods::CUSTOM_CROSSHAIR, &["CROSSHAIR"], &["crosshair"]),
    row(mako_mods::ZOOM, &["ZOOM"], &["zoom"]),
    row(mako_mods::ITEM_COUNTER, &["ITEM_COUNTER"], &["itemCounter"]),
    row(mako_mods::PLAYTIME, &["PLAYTIME"], &["playtime"]),
    row(mako_mods::DAY_COUNTER, &["DAY_COUNTER"], &[]),
    row(mako_mods::STOPWATCH, &["STOPWATCH"], &["stopwatch1"]),
    row(mako_mods::RECONNECT, &[], &["reconnect"]),
    row(mako_mods::COMBO, &["COMBO"], &["comboDisplay"]),
    row(mako_mods::CLOCK, &["CLOCK"], &["time"]),
    row(
        mako_mods::SERVER_ADDRESS,
        &["SERVER_ADDRESS"],
        &["serverAddress"],
    ),
    row(mako_mods::MEMORY, &["MEMORY"], &[]),
    row(mako_mods::HURT_CAM, &["HURT_CAM"], &[]),
    row(
        mako_mods::BLOCK_OUTLINE,
        &["BLOCK_OUTLINE"],
        &["blockOverlay"],
    ),
    row(mako_mods::FOV_CHANGER, &["FOV"], &["fovChanger"]),
    row(mako_mods::HIT_COLOUR, &["HIT_COLOR"], &[]),
    row(mako_mods::NICK_HIDER, &["NICK_HIDER"], &["nickHider"]),
    row(mako_mods::COOLDOWNS, &["COOLDOWNS"], &[]),
    row(
        mako_mods::GLINT_COLOR,
        &["GLINT_COLORIZER", "SHINY_POTS"],
        &["glint"],
    ),
    row(mako_mods::MOTION_BLUR, &["MOTION_BLUR"], &["motionBlur"]),
    row(
        mako_mods::OLD_ANIMATIONS,
        &["ONE_SEVEN_VISUALS"],
        &["animations"],
    ),
    row(mako_mods::TNT_COUNTDOWN, &["TNT_COUNTDOWN"], &["tnttimer"]),
    row(
        mako_mods::ENVIRONMENT,
        &["TIME_CHANGER", "WEATHER_CHANGER"],
        &["timeChanger", "weatherchanger"],
    ),
];

const FORBIDDEN_LUNAR: &[&str] = &["REACH_DISPLAY", "MINIMAP"];
const FORBIDDEN_FEATHER: &[&str] = &["reachDisplay", "minimap"];

const CHECK_LUNAR: &[(&str, &str)] = &[
    ("LIGHTING", mako_mods::FULLBRIGHT),
    ("NAMETAG", mako_mods::HEALTH_INDICATOR),
    ("HITBOX", mako_mods::HITBOX),
];
const CHECK_FEATHER: &[(&str, &str)] = &[
    ("toggleSprint", mako_mods::TOGGLE_SNEAK),
    ("perspective", mako_mods::FREELOOK),
    ("systemresources", mako_mods::MEMORY),
    ("hitindicator", mako_mods::HIT_COLOUR),
    ("damageIndicator", mako_mods::HEALTH_INDICATOR),
    ("brightness", mako_mods::FULLBRIGHT),
    ("hitbox", mako_mods::HITBOX),
];

fn placement_of(raw: &RawMod) -> Option<Placement> {
    hud::placement(raw.anchor.as_deref()?, raw.x?, raw.y?, raw.scale)
}

pub(crate) fn map_mods(raws: &[RawMod], column: Column) -> (Vec<ModChange>, Vec<Unmapped>) {
    let mut changes = Vec::new();
    let mut unmapped = Vec::new();
    let mut used = vec![false; raws.len()];
    for row in ROWS {
        let ids = match column {
            Column::Lunar => row.lunar,
            Column::Feather => row.feather,
        };
        let mut matched = Vec::new();
        for (index, raw) in raws.iter().enumerate() {
            if ids.contains(&raw.id.as_str()) {
                used[index] = true;
                matched.push(raw);
            }
        }
        if matched.is_empty() {
            continue;
        }
        let Some(info) = mako_mods::find(row.mako) else {
            unmapped.extend(
                matched
                    .iter()
                    .filter(|raw| raw.enabled == Some(true))
                    .map(|raw| note(&raw.id, Reason::NoMakoMod)),
            );
            continue;
        };
        let enabled = matched
            .iter()
            .filter_map(|raw| raw.enabled)
            .reduce(|a, b| a || b);
        let placement = if row.place && info.hud.is_some() {
            matched.iter().find_map(|raw| placement_of(raw))
        } else {
            None
        };
        if enabled.is_some() || placement.is_some() {
            changes.push(ModChange {
                id: row.mako,
                enabled,
                placement,
                settings: Vec::new(),
            });
        }
    }
    let (forbidden, check) = match column {
        Column::Lunar => (FORBIDDEN_LUNAR, CHECK_LUNAR),
        Column::Feather => (FORBIDDEN_FEATHER, CHECK_FEATHER),
    };
    for (index, raw) in raws.iter().enumerate() {
        if raw.enabled != Some(true) {
            continue;
        }
        if forbidden.contains(&raw.id.as_str()) {
            unmapped.push(note(&raw.id, Reason::NotAllowed));
        } else if let Some((_, mako)) = check.iter().find(|(id, _)| *id == raw.id.as_str()) {
            unmapped.push(note(&raw.id, Reason::NeedsCheck(mako)));
        } else if !used[index] && !raw.id.ends_with("_CHILD") {
            unmapped.push(note(&raw.id, Reason::NoMakoMod));
        }
    }
    (changes, unmapped)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_mapped_mako_id_exists_in_the_catalog_or_is_listed_as_missing() {
        for row in ROWS {
            assert!(
                mako_mods::BUILTIN.iter().any(|m| m.id == row.mako)
                    || matches!(row.mako, mako_mods::RECONNECT | mako_mods::HURT_CAM),
                "{}",
                row.mako
            );
        }
    }

    #[test]
    fn dangerous_mods_have_no_row() {
        for row in ROWS {
            for id in row.lunar.iter().chain(row.feather) {
                let lower = id.to_ascii_lowercase();
                assert!(
                    !lower.contains("reach")
                        && !lower.contains("hitbox")
                        && !lower.contains("minimap"),
                    "{id}"
                );
            }
        }
    }
}
