use std::path::PathBuf;
use std::time::{Duration, Instant};

use mako_mods::{
    BUILTIN, ClickRate, Combo, Cooldown, Cooldowns, FreeLook, ModConfig, RECONNECT, ServerPolicy,
    SneakToggle, SprintToggle, Stopwatch, Zoom, control,
};
use mako_protocol::play::ClientPacket;
use mako_protocol::play::serverbound::PluginMessage;
use mako_world::Effects;

use crate::crosshair::Crosshair;
use crate::debug_screen;
use crate::hud_mods::{POTION_IDS, PotionLine};
use crate::menu::config_dir;
use crate::visual::Visual;

const MAX_NAME_CHARS: usize = 16;
const MEMORY_INTERVAL: Duration = Duration::from_secs(1);

#[derive(Debug, Clone, Copy)]
struct Timer {
    line: PotionLine,
    since: Instant,
}

pub struct Mods {
    pub config: ModConfig,
    pub policy: ServerPolicy,
    pub sprint: SprintToggle,
    pub sneak: SneakToggle,
    pub freelook: FreeLook,
    pub zoom: Zoom,
    pub left_clicks: ClickRate,
    pub right_clicks: ClickRate,
    pub combo: Combo,
    pub stopwatch: Stopwatch,
    pub cooldowns: Cooldowns,
    pub memory: ProcessMemory,
    pub crosshair: Option<Crosshair>,
    pub visual: Visual,
    path: Option<PathBuf>,
}

#[derive(Debug, Default)]
pub struct ProcessMemory {
    sampled: Option<Instant>,
    bytes: Option<u64>,
}

impl ProcessMemory {
    pub fn bytes(&mut self, now: Instant) -> Option<u64> {
        let stale = self
            .sampled
            .is_none_or(|at| now.saturating_duration_since(at) >= MEMORY_INTERVAL);
        if stale {
            self.sampled = Some(now);
            self.bytes = debug_screen::process_memory();
        }
        self.bytes
    }
}

#[derive(Debug, Default)]
pub struct Potions {
    timers: Vec<Timer>,
    lines: Vec<PotionLine>,
}

pub fn player_file(uuid: Option<&str>, name: &str) -> String {
    let hex: String = uuid
        .unwrap_or_default()
        .chars()
        .filter(char::is_ascii_hexdigit)
        .map(|c| c.to_ascii_lowercase())
        .collect();
    if hex.len() == 32 {
        return format!("{hex}.json");
    }
    let clean: String = name
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '_')
        .take(MAX_NAME_CHARS)
        .collect();
    if clean.is_empty() {
        "offline-player.json".to_string()
    } else {
        format!("offline-{clean}.json")
    }
}

pub fn mods_path(uuid: Option<&str>, name: &str) -> Option<PathBuf> {
    config_dir().map(|dir| dir.join("mods").join(player_file(uuid, name)))
}

impl Mods {
    pub fn new(config: ModConfig, path: Option<PathBuf>) -> Self {
        let mut mods = Self {
            config,
            policy: ServerPolicy::default(),
            sprint: SprintToggle::default(),
            sneak: SneakToggle::default(),
            freelook: FreeLook::default(),
            zoom: Zoom::default(),
            left_clicks: ClickRate::default(),
            right_clicks: ClickRate::default(),
            combo: Combo::default(),
            stopwatch: Stopwatch::default(),
            cooldowns: Cooldowns::default(),
            memory: ProcessMemory::default(),
            crosshair: None,
            visual: Visual::default(),
            path,
        };
        mods.sync();
        mods
    }

    pub fn load(path: Option<PathBuf>) -> Self {
        let config = match path.as_deref().map(ModConfig::load) {
            Some(Ok(config)) => config,
            Some(Err(error)) => {
                log::warn!("{error}; using default mod settings");
                ModConfig::default()
            }
            None => ModConfig::default(),
        };
        Self::new(config, path)
    }

    pub fn active(&self, id: &str) -> bool {
        self.config.enabled(id) && self.policy.allows(id)
    }

    pub fn fly_boost(&self, online: bool) -> f32 {
        let server_allows = !online || self.policy.permits(mako_mods::FLY_BOOST);
        mako_mods::fly_boost_multiplier(
            &self.config,
            self.policy.allows(mako_mods::FLY_BOOST) && server_allows,
        )
    }

    pub fn nick(&self) -> Option<&str> {
        self.active(mako_mods::NICK_HIDER)
            .then(|| self.config.nick_text())
    }

    pub fn nick_hides_skin(&self) -> bool {
        self.active(mako_mods::NICK_HIDER) && self.config.flag(mako_mods::NICK_HIDER, "skin")
    }
    pub fn reason(&self, id: &str) -> Option<&str> {
        self.policy.reason(id)
    }

    pub fn toggle(&mut self, id: &str) -> bool {
        if self.reason(id).is_some() {
            return false;
        }
        let enabled = !self.config.enabled(id);
        self.config.set_enabled(id, enabled);
        self.changed();
        true
    }

    pub fn changed(&mut self) {
        self.sync();
        self.save();
    }

    pub fn save(&self) {
        let Some(path) = &self.path else {
            return;
        };
        if let Err(error) = self.config.save(path) {
            log::warn!("cannot save mod settings to {}: {error}", path.display());
        }
    }

    pub fn sync(&mut self) {
        self.sprint
            .set_enabled(self.active(mako_mods::TOGGLE_SPRINT));
        self.sneak.set_enabled(self.active(mako_mods::TOGGLE_SNEAK));
        if !self.active(mako_mods::FREELOOK) {
            self.freelook.end();
        }
        self.crosshair = self
            .active(mako_mods::CUSTOM_CROSSHAIR)
            .then(|| Crosshair::from_config(&self.config));
        self.zoom.configure(&self.config);
        if !self.active(mako_mods::ZOOM) {
            self.zoom.reset();
        }
        let visual = Visual::from_config(&self.config, |id| self.active(id));
        self.visual = visual;
    }

    pub fn leave_server(&mut self) {
        self.policy.clear();
        self.left_clicks.clear();
        self.right_clicks.clear();
        self.combo.reset();
        self.cooldowns.reset();
        self.freelook.end();
        self.sneak.release();
        self.zoom.reset();
        self.sync();
    }

    pub fn cooldown_seconds(&self, cooldown: Cooldown, now: Instant) -> Option<u32> {
        let length = mako_mods::cooldown_length(&self.config, cooldown);
        self.cooldowns
            .remaining(cooldown, length, now)
            .map(|left| left.as_secs_f32().ceil() as u32)
    }

    pub fn receive(&mut self, channel: &str, data: &[u8]) -> Vec<ClientPacket> {
        let ids = BUILTIN.iter().map(|m| m.id).chain([RECONNECT]);
        let received = self.policy.receive(channel, data, ids);
        if let Some(error) = &received.error {
            log::warn!("ignoring {} message: {error}", control::CHANNEL);
        }
        if received.changed {
            log::info!("server mod rules changed");
            self.sync();
        }
        received
            .replies
            .into_iter()
            .map(|reply| {
                ClientPacket::PluginMessage(PluginMessage {
                    channel: reply.channel.to_string(),
                    data: reply.data,
                })
            })
            .collect()
    }
}

impl Potions {
    pub fn clear(&mut self) {
        self.timers.clear();
        self.lines.clear();
    }

    pub fn applied(&mut self, id: u8, amplifier: i8, ticks: i32, now: Instant) {
        let line = PotionLine {
            id,
            amplifier,
            ticks,
        };
        match self.timers.iter_mut().find(|t| t.line.id == id) {
            Some(timer) => *timer = Timer { line, since: now },
            None => self.timers.push(Timer { line, since: now }),
        }
    }

    pub fn update(&mut self, effects: &Effects, now: Instant) -> &[PotionLine] {
        self.timers.retain(|t| effects.get(t.line.id).is_some());
        self.lines.clear();
        for id in POTION_IDS {
            let Some(effect) = effects.get(id) else {
                continue;
            };
            let line = match self.timers.iter().find(|t| t.line.id == id) {
                Some(timer) if timer.line.ticks >= 32767 => timer.line,
                Some(timer) => {
                    let elapsed = now.saturating_duration_since(timer.since).as_secs_f64() * 20.0;
                    PotionLine {
                        ticks: (f64::from(timer.line.ticks) - elapsed).max(0.0) as i32,
                        ..timer.line
                    }
                }
                None => PotionLine {
                    id,
                    amplifier: effect.amplifier,
                    ticks: 0,
                },
            };
            self.lines.push(line);
        }
        &self.lines
    }

    pub fn lines(&self) -> &[PotionLine] {
        &self.lines
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn player_files_are_safe_names() {
        assert_eq!(
            player_file(Some("069A79F4-44E9-4726-A5BE-FCA90E38AAF5"), "Notch"),
            "069a79f444e94726a5befca90e38aaf5.json"
        );
        assert_eq!(player_file(None, "MakoDev"), "offline-MakoDev.json");
        assert_eq!(
            player_file(Some("short"), "../../evil"),
            "offline-evil.json"
        );
        assert_eq!(player_file(None, "..."), "offline-player.json");
        assert_eq!(
            player_file(None, &"a".repeat(40)),
            format!("offline-{}.json", "a".repeat(16))
        );
    }

    #[test]
    fn server_rules_lock_mods_and_end_freelook() {
        let mut mods = Mods::new(ModConfig::default(), None);
        mods.toggle(mako_mods::FREELOOK);
        mods.toggle(mako_mods::TOGGLE_SPRINT);
        assert!(mods.active(mako_mods::FREELOOK));
        assert!(mods.sprint.is_enabled());
        mods.freelook.begin(0.0, 0.0);
        mods.sprint.press();
        let replies = mods.receive(
            control::CHANNEL,
            br#"{"v":1,"type":"disable","mods":[{"id":"freelook","reason":"No freelook."},"toggle_sprint"]}"#,
        );
        assert_eq!(replies.len(), 2);
        assert!(!mods.active(mako_mods::FREELOOK));
        assert!(!mods.freelook.is_active());
        assert!(!mods.sprint.is_enabled() && !mods.sprint.is_latched());
        assert!(mods.config.enabled(mako_mods::FREELOOK));
        assert!(!mods.toggle(mako_mods::FREELOOK));
        assert_eq!(mods.reason(mako_mods::FREELOOK), Some("No freelook."));
        mods.leave_server();
        assert!(mods.active(mako_mods::FREELOOK));
        assert!(mods.sprint.is_enabled());
    }

    #[test]
    fn toggle_sneak_follows_server_rules_and_releases() {
        let mut mods = Mods::new(ModConfig::default(), None);
        assert!(!mods.active(mako_mods::TOGGLE_SNEAK));
        assert!(mods.toggle(mako_mods::TOGGLE_SNEAK));
        assert!(mods.sneak.is_enabled());
        mods.sneak.press();
        assert!(mods.sneak.is_latched());

        let replies = mods.receive(
            control::CHANNEL,
            br#"{"v":1,"type":"disable","mods":["toggle_sneak"]}"#,
        );
        assert_eq!(replies.len(), 2);
        assert!(!mods.sneak.is_enabled() && !mods.sneak.is_latched());
        assert!(!mods.toggle(mako_mods::TOGGLE_SNEAK));

        mods.receive(
            control::CHANNEL,
            br#"{"v":1,"type":"allow","mods":["toggle_sneak"]}"#,
        );
        assert!(mods.sneak.is_enabled());
        mods.sneak.press();
        mods.leave_server();
        assert!(mods.sneak.is_enabled() && !mods.sneak.is_latched());
    }

    #[test]
    fn fly_boost_is_off_on_servers_until_the_server_allows_it() {
        let mut config = ModConfig::default();
        config.set_enabled(mako_mods::FLY_BOOST, true);
        assert!(config.set_value(
            mako_mods::FLY_BOOST,
            "multiplier",
            mako_mods::SettingValue::Number(3.0)
        ));
        let mut mods = Mods::new(config, None);
        assert_eq!(mods.fly_boost(false), 3.0);
        assert_eq!(mods.fly_boost(true), 1.0);
        mods.receive(
            control::CHANNEL,
            br#"{"v":1,"type":"allow","mods":["fly_boost"]}"#,
        );
        assert_eq!(mods.fly_boost(true), 3.0);
        mods.receive(
            control::CHANNEL,
            br#"{"v":1,"type":"disable","mods":[{"id":"fly_boost","reason":"No."}]}"#,
        );
        assert_eq!(mods.fly_boost(true), 1.0);
        mods.receive(
            control::CHANNEL,
            br#"{"v":1,"type":"allow","mods":["fly_boost"]}"#,
        );
        mods.leave_server();
        assert_eq!(mods.fly_boost(false), 3.0);
        assert_eq!(mods.fly_boost(true), 1.0);
    }

    #[test]
    fn server_can_disable_new_hud_mods() {
        let mut mods = Mods::new(ModConfig::default(), None);
        let ids = [
            mako_mods::PING,
            mako_mods::DIRECTION,
            mako_mods::ITEM_COUNTER,
            mako_mods::PLAYTIME,
            mako_mods::DAY_COUNTER,
            mako_mods::STOPWATCH,
            mako_mods::COMBO,
            mako_mods::CLOCK,
            mako_mods::SERVER_ADDRESS,
            mako_mods::MEMORY,
            mako_mods::HEALTH_INDICATOR,
        ];
        for id in ids {
            assert!(!mods.active(id));
            mods.toggle(id);
            assert!(mods.active(id));
        }
        mods.receive(
            control::CHANNEL,
            br#"{"v":1,"type":"disable","mods":["ping","direction","item_counter","playtime","day_counter","stopwatch","combo_counter","clock","server_address","memory","health_indicator"]}"#,
        );
        assert!(ids.iter().all(|id| !mods.active(id)));
        mods.leave_server();
        assert!(ids.iter().all(|id| mods.active(id)));
    }

    #[test]
    fn server_lock_and_disconnect_reset_zoom_immediately() {
        let mut config = ModConfig::default();
        assert!(config.set_value(
            mako_mods::ZOOM,
            "fov_percent",
            mako_mods::SettingValue::Number(25.0),
        ));
        let mut mods = Mods::new(config, None);
        assert!(!mods.active(mako_mods::ZOOM));
        assert!(mods.toggle(mako_mods::ZOOM));
        mods.zoom.set_held(true);
        assert_eq!(mods.zoom.apply_fov(1.0, 0.5), 0.25);
        assert!(mods.zoom.scroll(1.0));
        assert!(mods.zoom.apply_fov(1.0, 0.5) < 0.25);

        let replies = mods.receive(
            control::CHANNEL,
            br#"{"v":1,"type":"disable","mods":["zoom"]}"#,
        );
        assert_eq!(replies.len(), 2);
        assert!(mods.config.enabled(mako_mods::ZOOM));
        assert!(!mods.active(mako_mods::ZOOM));
        assert!(!mods.toggle(mako_mods::ZOOM));
        assert_eq!(mods.zoom.apply_fov(1.0, 0.0), 1.0);
        assert!(!mods.zoom.scroll(1.0));

        mods.receive(
            control::CHANNEL,
            br#"{"v":1,"type":"allow","mods":["zoom"]}"#,
        );
        assert!(mods.active(mako_mods::ZOOM));
        assert_eq!(mods.zoom.apply_fov(1.0, 0.05), 1.0);

        mods.zoom.set_held(true);
        assert_eq!(mods.zoom.apply_fov(1.0, 0.5), 0.25);
        assert!(mods.zoom.scroll(1.0));
        assert!(mods.zoom.apply_fov(1.0, 0.5) < 0.25);
        mods.leave_server();
        assert!(mods.active(mako_mods::ZOOM));
        assert_eq!(mods.zoom.apply_fov(1.0, 0.0), 1.0);
        mods.zoom.set_held(true);
        assert_eq!(mods.zoom.apply_fov(1.0, 0.5), 0.25);
    }

    #[test]
    fn cooldown_timers_end_when_leaving_the_server() {
        let mut config = ModConfig::default();
        assert!(config.set_value(
            mako_mods::COOLDOWNS,
            "pearl_seconds",
            mako_mods::SettingValue::Number(20.0),
        ));
        let mut mods = Mods::new(config, None);
        let start = Instant::now();
        mods.cooldowns.use_item(mako_mods::ENDER_PEARL, start);
        assert_eq!(mods.cooldown_seconds(Cooldown::EnderPearl, start), Some(20));
        assert_eq!(
            mods.cooldown_seconds(Cooldown::EnderPearl, start + Duration::from_millis(1500)),
            Some(19)
        );
        assert_eq!(mods.cooldown_seconds(Cooldown::GoldenApple, start), None);
        mods.leave_server();
        assert_eq!(mods.cooldown_seconds(Cooldown::EnderPearl, start), None);
    }

    #[test]
    fn vanilla_servers_get_no_extra_packets() {
        let mut mods = Mods::new(ModConfig::default(), None);
        assert!(mods.receive("MC|Brand", b"\x06Spigot").is_empty());
        assert!(mods.receive("REGISTER", b"BungeeCord").is_empty());
        assert!(mods.receive("BungeeCord", b"").is_empty());
    }

    #[test]
    fn crosshair_follows_server_rules_and_restores_user_settings() {
        let mut mods = Mods::new(ModConfig::default(), None);
        assert!(mods.crosshair.is_none());
        assert!(mods.toggle(mako_mods::CUSTOM_CROSSHAIR));
        let chosen = mods.crosshair;
        assert!(chosen.is_some());

        mods.receive(
            control::CHANNEL,
            br#"{"v":1,"type":"disable","mods":["custom_crosshair"]}"#,
        );
        assert!(mods.crosshair.is_none());
        assert!(!mods.toggle(mako_mods::CUSTOM_CROSSHAIR));
        mods.leave_server();
        assert_eq!(mods.crosshair, chosen);
    }

    #[test]
    fn visual_mods_fall_back_to_vanilla_when_the_server_locks_them() {
        let mut mods = Mods::new(ModConfig::default(), None);
        assert_eq!(mods.visual, Visual::default());
        for id in [
            mako_mods::HURT_CAM,
            mako_mods::BLOCK_OUTLINE,
            mako_mods::FOV_CHANGER,
            mako_mods::HIT_COLOUR,
        ] {
            assert!(mods.toggle(id));
        }
        assert!(mods.config.set_value(
            mako_mods::HURT_CAM,
            "strength",
            mako_mods::SettingValue::Number(0.0),
        ));
        mods.sync();
        assert_eq!(mods.visual.hurt_scale, 0.0);
        assert!(mods.visual.no_sprint_fov && mods.visual.no_effects_fov);
        assert_ne!(mods.visual, Visual::default());

        mods.receive(
            control::CHANNEL,
            br#"{"v":1,"type":"disable","mods":["hurt_cam","block_outline","fov_changer","hit_colour"]}"#,
        );
        assert_eq!(mods.visual, Visual::default());
        mods.leave_server();
        assert_ne!(mods.visual, Visual::default());
        mods.receive(
            control::CHANNEL,
            br#"{"v":1,"type":"disable","mods":[{"id":"*","reason":"Locked."}]}"#,
        );
        assert_eq!(mods.visual, Visual::default());
    }

    #[test]
    fn potion_timers_count_down_and_follow_the_effects() {
        let mut potions = Potions::default();
        let mut effects = Effects::default();
        let start = Instant::now();
        effects.apply(mako_world::Effect {
            id: 1,
            amplifier: 1,
            duration: 200,
        });
        potions.applied(1, 1, 200, start);
        let later = start + std::time::Duration::from_secs(2);
        let lines = potions.update(&effects, later).to_vec();
        assert_eq!(lines.len(), 1);
        assert!((158..=160).contains(&lines[0].ticks), "{}", lines[0].ticks);
        effects.remove(1);
        assert!(potions.update(&effects, later).is_empty());
    }
}
