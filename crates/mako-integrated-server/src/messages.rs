use std::sync::Arc;

use crate::chunk::{BlockPos, ChunkColumn};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum ProtocolVersion {
    #[default]
    V1_8_9,
    V1_21_11,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum KitPreset {
    #[default]
    PvPStandard,
    Bridging,
    Parkour,
    FpsStress,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum BotMode {
    Idle,
    #[default]
    Strafe,
    CounterHit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum WeatherState {
    #[default]
    Clear,
    Rain,
    Thunder,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EnvironmentControl {
    TimeOfDay(u64),
    Weather(WeatherState),
    TickFreeze(bool),
    RenderDistance(u8),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SandboxConfig {
    pub protocol: ProtocolVersion,
    pub bots: u8,
    pub bot_mode: BotMode,
    pub render_distance: u8,
    pub kit: KitPreset,
}

impl Default for SandboxConfig {
    fn default() -> Self {
        Self {
            protocol: ProtocolVersion::V1_8_9,
            bots: 1,
            bot_mode: BotMode::Strafe,
            render_distance: 4,
            kit: KitPreset::PvPStandard,
        }
    }
}

impl SandboxConfig {
    pub fn bot_count(self) -> u8 {
        self.bots.clamp(1, 3)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BlockActionKind {
    Break,
    Place,
    Interact,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlayerInput {
    pub pos: [f64; 3],
    pub vel: [f64; 3],
    pub yaw: f32,
    pub pitch: f32,
    pub on_ground: bool,
    pub sprinting: bool,
    pub sneaking: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LocalMessage {
    PlayerInput(PlayerInput),
    BlockAction {
        action: BlockActionKind,
        pos: BlockPos,
        face: u8,
        held_slot: u8,
    },
    AttackEntity {
        entity_id: u32,
        client_reach: f32,
    },
    SelectKit(KitPreset),
    SetEnvironment(EnvironmentControl),
    ResetArena,
    Shutdown,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BotCombatStats {
    pub entity_id: u32,
    pub reach: f32,
    pub cps: f32,
    pub combo: u32,
    pub knockback: [f64; 3],
    pub hurt_flash_ticks: u8,
    pub sprint_reset: bool,
}

#[derive(Debug, Clone)]
pub enum ClientMessage {
    DirectChunkLoad {
        cx: i32,
        cz: i32,
        chunk: Arc<ChunkColumn>,
    },
    DirectBlockDelta {
        pos: BlockPos,
        new_state: u16,
    },
    EntityTelemetry(BotCombatStats),
    EntitySnapshot {
        entity_id: u32,
        pos: [f64; 3],
        yaw: f32,
        hurt_flash_ticks: u8,
    },
    PlayerTeleport {
        pos: [f64; 3],
        yaw: f32,
        pitch: f32,
    },
    ArenaReady {
        spawn_pos: [f64; 3],
        load_time_us: u64,
    },
}
