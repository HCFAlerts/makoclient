use std::io::Read;

use super::chunk::{ChunkData, LightData, UnloadChunk};
use super::configuration::whole_body;
use super::nbt::{Nbt, read_network_nbt, read_optional_network_nbt, write_network_nbt};
use crate::codec::{
    MAX_STRING_CHARS, read_bool, read_f32, read_f64, read_i8, read_i16, read_i32, read_i64,
    read_string, read_u8, read_var_int, read_var_long, write_bool, write_f32, write_f64, write_i8,
    write_i16, write_i32, write_i64, write_string, write_u8, write_var_int, write_var_long,
};
use crate::error::{Error, Result};
use crate::packet::{Packet, packet_id};

pub const MAX_WORLD_NAMES: usize = 1024;
pub const MAX_SECTION_BLOCK_CHANGES: usize = 4096;
pub const MAX_CHAT_COMMAND_CHARS: usize = 256;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BlockPos {
    pub x: i32,
    pub y: i32,
    pub z: i32,
}

impl BlockPos {
    pub const fn from_packed(raw: i64) -> Self {
        Self {
            x: (raw >> 38) as i32,
            z: ((raw << 26) >> 38) as i32,
            y: ((raw << 52) >> 52) as i32,
        }
    }

    pub const fn to_packed(self) -> i64 {
        ((self.x as i64 & 0x3ff_ffff) << 38)
            | ((self.z as i64 & 0x3ff_ffff) << 12)
            | (self.y as i64 & 0xfff)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SectionPos {
    pub x: i32,
    pub y: i32,
    pub z: i32,
}

impl SectionPos {
    pub const fn from_packed(raw: i64) -> Self {
        Self {
            x: (raw >> 42) as i32,
            z: ((raw << 22) >> 42) as i32,
            y: ((raw << 44) >> 44) as i32,
        }
    }

    pub const fn to_packed(self) -> i64 {
        ((self.x as i64 & 0x3f_ffff) << 42)
            | ((self.z as i64 & 0x3f_ffff) << 20)
            | (self.y as i64 & 0xf_ffff)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SectionBlockChange {
    pub x: u8,
    pub y: u8,
    pub z: u8,
    pub state: u32,
}

impl SectionBlockChange {
    fn read(r: &mut &[u8]) -> Result<Self> {
        let raw = read_var_long(r)? as u64;
        let state = u32::try_from(raw >> 12).map_err(|_| Error::InvalidBlockState(i32::MAX))?;
        let pos = (raw & 0xfff) as u16;
        Ok(Self {
            x: ((pos >> 8) & 15) as u8,
            z: ((pos >> 4) & 15) as u8,
            y: (pos & 15) as u8,
            state,
        })
    }

    fn write(self, out: &mut Vec<u8>) {
        let raw = ((u64::from(self.state) << 12)
            | (u64::from(self.x & 15) << 8)
            | (u64::from(self.z & 15) << 4)
            | u64::from(self.y & 15)) as i64;
        write_var_long(out, raw);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GlobalPos {
    pub dimension: String,
    pub position: i64,
}

impl GlobalPos {
    pub const fn block_pos(&self) -> BlockPos {
        BlockPos::from_packed(self.position)
    }

    pub(super) fn read(r: &mut &[u8]) -> Result<Self> {
        Ok(Self {
            dimension: read_string(r, MAX_STRING_CHARS)?,
            position: read_i64(r)?,
        })
    }

    pub(super) fn write(&self, out: &mut Vec<u8>) -> Result<()> {
        write_string(out, &self.dimension, MAX_STRING_CHARS)?;
        write_i64(out, self.position);
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpawnInfo {
    pub dimension_type: i32,
    pub dimension: String,
    pub hashed_seed: i64,
    pub game_mode: i8,
    pub previous_game_mode: u8,
    pub debug: bool,
    pub flat: bool,
    pub death: Option<GlobalPos>,
    pub portal_cooldown: i32,
    pub sea_level: i32,
}

impl SpawnInfo {
    fn read(r: &mut &[u8]) -> Result<Self> {
        Ok(Self {
            dimension_type: read_var_int(r)?,
            dimension: read_string(r, MAX_STRING_CHARS)?,
            hashed_seed: read_i64(r)?,
            game_mode: read_i8(r)?,
            previous_game_mode: read_u8(r)?,
            debug: read_bool(r)?,
            flat: read_bool(r)?,
            death: if read_bool(r)? {
                Some(GlobalPos::read(r)?)
            } else {
                None
            },
            portal_cooldown: read_var_int(r)?,
            sea_level: read_var_int(r)?,
        })
    }

    fn write(&self, out: &mut Vec<u8>) -> Result<()> {
        write_var_int(out, self.dimension_type);
        write_string(out, &self.dimension, MAX_STRING_CHARS)?;
        write_i64(out, self.hashed_seed);
        write_i8(out, self.game_mode);
        write_u8(out, self.previous_game_mode);
        write_bool(out, self.debug);
        write_bool(out, self.flat);
        write_bool(out, self.death.is_some());
        if let Some(death) = &self.death {
            death.write(out)?;
        }
        write_var_int(out, self.portal_cooldown);
        write_var_int(out, self.sea_level);
        Ok(())
    }
}

pub mod clientbound {
    use super::*;

    macro_rules! empty_packet {
        ($name:ident, $id:expr) => {
            #[derive(Debug, Clone, Copy, PartialEq, Eq)]
            pub struct $name;

            impl Packet for $name {
                const ID: i32 = $id;

                fn encode_body(&self, _out: &mut Vec<u8>) -> Result<()> {
                    Ok(())
                }

                fn decode_body<R: Read>(_r: &mut R) -> Result<Self> {
                    Ok(Self)
                }
            }
        };
    }

    empty_packet!(BundleDelimiter, 0x00);
    empty_packet!(ChunkBatchStart, 0x0c);
    empty_packet!(StartConfiguration, 0x74);

    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Login {
        pub entity_id: i32,
        pub hardcore: bool,
        pub world_names: Vec<String>,
        pub max_players: i32,
        pub view_distance: i32,
        pub simulation_distance: i32,
        pub reduced_debug_info: bool,
        pub respawn_screen: bool,
        pub limited_crafting: bool,
        pub spawn: SpawnInfo,
        pub enforces_secure_chat: bool,
    }

    impl Packet for Login {
        const ID: i32 = 0x30;

        fn encode_body(&self, out: &mut Vec<u8>) -> Result<()> {
            write_i32(out, self.entity_id);
            write_bool(out, self.hardcore);
            write_var_int(out, self.world_names.len() as i32);
            for name in &self.world_names {
                write_string(out, name, MAX_STRING_CHARS)?;
            }
            write_var_int(out, self.max_players);
            write_var_int(out, self.view_distance);
            write_var_int(out, self.simulation_distance);
            write_bool(out, self.reduced_debug_info);
            write_bool(out, self.respawn_screen);
            write_bool(out, self.limited_crafting);
            self.spawn.write(out)?;
            write_bool(out, self.enforces_secure_chat);
            Ok(())
        }

        fn decode_body<R: Read>(r: &mut R) -> Result<Self> {
            whole_body(r, |s| {
                let entity_id = read_i32(s)?;
                let hardcore = read_bool(s)?;
                let count = read_var_int(s)?;
                let count = usize::try_from(count)
                    .ok()
                    .filter(|&n| n <= MAX_WORLD_NAMES)
                    .ok_or(Error::TooManyEntries {
                        len: count.max(0) as usize,
                        max: MAX_WORLD_NAMES,
                    })?;
                let mut world_names = Vec::with_capacity(count);
                for _ in 0..count {
                    world_names.push(read_string(s, MAX_STRING_CHARS)?);
                }
                Ok(Self {
                    entity_id,
                    hardcore,
                    world_names,
                    max_players: read_var_int(s)?,
                    view_distance: read_var_int(s)?,
                    simulation_distance: read_var_int(s)?,
                    reduced_debug_info: read_bool(s)?,
                    respawn_screen: read_bool(s)?,
                    limited_crafting: read_bool(s)?,
                    spawn: SpawnInfo::read(s)?,
                    enforces_secure_chat: read_bool(s)?,
                })
            })
        }
    }

    #[derive(Debug, Clone, Copy, PartialEq)]
    pub struct SyncPosition {
        pub teleport_id: i32,
        pub position: [f64; 3],
        pub motion: [f64; 3],
        pub yaw: f32,
        pub pitch: f32,
        pub relative: u32,
    }

    impl Packet for SyncPosition {
        const ID: i32 = 0x46;

        fn encode_body(&self, out: &mut Vec<u8>) -> Result<()> {
            write_var_int(out, self.teleport_id);
            for v in self.position.into_iter().chain(self.motion) {
                write_f64(out, v);
            }
            write_f32(out, self.yaw);
            write_f32(out, self.pitch);
            write_i32(out, self.relative as i32);
            Ok(())
        }

        fn decode_body<R: Read>(r: &mut R) -> Result<Self> {
            whole_body(r, |s| {
                Ok(Self {
                    teleport_id: read_var_int(s)?,
                    position: [read_f64(s)?, read_f64(s)?, read_f64(s)?],
                    motion: [read_f64(s)?, read_f64(s)?, read_f64(s)?],
                    yaw: read_f32(s)?,
                    pitch: read_f32(s)?,
                    relative: read_i32(s)? as u32,
                })
            })
        }
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct KeepAlive {
        pub id: i64,
    }

    impl Packet for KeepAlive {
        const ID: i32 = 0x2b;

        fn encode_body(&self, out: &mut Vec<u8>) -> Result<()> {
            write_i64(out, self.id);
            Ok(())
        }

        fn decode_body<R: Read>(r: &mut R) -> Result<Self> {
            whole_body(r, |s| Ok(Self { id: read_i64(s)? }))
        }
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct Ping {
        pub id: i32,
    }

    impl Packet for Ping {
        const ID: i32 = 0x3b;

        fn encode_body(&self, out: &mut Vec<u8>) -> Result<()> {
            write_i32(out, self.id);
            Ok(())
        }

        fn decode_body<R: Read>(r: &mut R) -> Result<Self> {
            whole_body(r, |s| Ok(Self { id: read_i32(s)? }))
        }
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct Disconnect {
        pub reason: Nbt,
    }

    impl Packet for Disconnect {
        const ID: i32 = 0x20;

        fn encode_body(&self, out: &mut Vec<u8>) -> Result<()> {
            write_network_nbt(out, &self.reason)
        }

        fn decode_body<R: Read>(r: &mut R) -> Result<Self> {
            whole_body(r, |s| {
                Ok(Self {
                    reason: read_network_nbt(s)?,
                })
            })
        }
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct SystemChat {
        pub content: Nbt,
        pub action_bar: bool,
    }

    impl Packet for SystemChat {
        const ID: i32 = 0x77;

        fn encode_body(&self, out: &mut Vec<u8>) -> Result<()> {
            write_network_nbt(out, &self.content)?;
            write_bool(out, self.action_bar);
            Ok(())
        }

        fn decode_body<R: Read>(r: &mut R) -> Result<Self> {
            whole_body(r, |s| {
                Ok(Self {
                    content: read_network_nbt(s)?,
                    action_bar: read_bool(s)?,
                })
            })
        }
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct ChunkBatchFinished {
        pub size: i32,
    }

    impl Packet for ChunkBatchFinished {
        const ID: i32 = 0x0b;

        fn encode_body(&self, out: &mut Vec<u8>) -> Result<()> {
            write_var_int(out, self.size);
            Ok(())
        }

        fn decode_body<R: Read>(r: &mut R) -> Result<Self> {
            whole_body(r, |s| {
                Ok(Self {
                    size: read_var_int(s)?,
                })
            })
        }
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct BlockEntityData {
        pub location: BlockPos,
        pub kind: i32,
        pub data: Option<Nbt>,
    }

    impl Packet for BlockEntityData {
        const ID: i32 = 0x06;

        fn encode_body(&self, out: &mut Vec<u8>) -> Result<()> {
            write_i64(out, self.location.to_packed());
            write_var_int(out, self.kind);
            match &self.data {
                Some(tag) => write_network_nbt(out, tag)?,
                None => write_u8(out, 0),
            }
            Ok(())
        }

        fn decode_body<R: Read>(r: &mut R) -> Result<Self> {
            whole_body(r, |s| {
                Ok(Self {
                    location: BlockPos::from_packed(read_i64(s)?),
                    kind: read_var_int(s)?,
                    data: read_optional_network_nbt(s)?,
                })
            })
        }
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct BlockUpdate {
        pub location: BlockPos,
        pub block_state: i32,
    }

    impl Packet for BlockUpdate {
        const ID: i32 = 0x08;

        fn encode_body(&self, out: &mut Vec<u8>) -> Result<()> {
            write_i64(out, self.location.to_packed());
            write_var_int(out, self.block_state);
            Ok(())
        }

        fn decode_body<R: Read>(r: &mut R) -> Result<Self> {
            whole_body(r, |s| {
                Ok(Self {
                    location: BlockPos::from_packed(read_i64(s)?),
                    block_state: read_var_int(s)?,
                })
            })
        }
    }

    #[derive(Debug, Clone, Copy, PartialEq)]
    pub struct GameEvent {
        pub reason: u8,
        pub value: f32,
    }

    impl Packet for GameEvent {
        const ID: i32 = 0x26;

        fn encode_body(&self, out: &mut Vec<u8>) -> Result<()> {
            write_u8(out, self.reason);
            write_f32(out, self.value);
            Ok(())
        }

        fn decode_body<R: Read>(r: &mut R) -> Result<Self> {
            whole_body(r, |s| {
                Ok(Self {
                    reason: read_u8(s)?,
                    value: read_f32(s)?,
                })
            })
        }
    }

    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct UpdateLight {
        pub chunk_x: i32,
        pub chunk_z: i32,
        pub light: LightData,
    }

    impl Packet for UpdateLight {
        const ID: i32 = 0x2f;

        fn encode_body(&self, out: &mut Vec<u8>) -> Result<()> {
            write_var_int(out, self.chunk_x);
            write_var_int(out, self.chunk_z);
            self.light.write(out);
            Ok(())
        }

        fn decode_body<R: Read>(r: &mut R) -> Result<Self> {
            whole_body(r, |s| {
                Ok(Self {
                    chunk_x: read_var_int(s)?,
                    chunk_z: read_var_int(s)?,
                    light: LightData::read(s)?,
                })
            })
        }
    }

    #[derive(Debug, Clone, Copy, PartialEq)]
    pub struct PlayerAbilities {
        pub flags: i8,
        pub flying_speed: f32,
        pub walking_speed: f32,
    }

    impl Packet for PlayerAbilities {
        const ID: i32 = 0x3e;

        fn encode_body(&self, out: &mut Vec<u8>) -> Result<()> {
            write_i8(out, self.flags);
            write_f32(out, self.flying_speed);
            write_f32(out, self.walking_speed);
            Ok(())
        }

        fn decode_body<R: Read>(r: &mut R) -> Result<Self> {
            whole_body(r, |s| {
                Ok(Self {
                    flags: read_i8(s)?,
                    flying_speed: read_f32(s)?,
                    walking_speed: read_f32(s)?,
                })
            })
        }
    }

    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Respawn {
        pub spawn: SpawnInfo,
        pub copy_metadata: u8,
    }

    impl Packet for Respawn {
        const ID: i32 = 0x50;

        fn encode_body(&self, out: &mut Vec<u8>) -> Result<()> {
            self.spawn.write(out)?;
            write_u8(out, self.copy_metadata);
            Ok(())
        }

        fn decode_body<R: Read>(r: &mut R) -> Result<Self> {
            whole_body(r, |s| {
                Ok(Self {
                    spawn: SpawnInfo::read(s)?,
                    copy_metadata: read_u8(s)?,
                })
            })
        }
    }

    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct SectionBlocksUpdate {
        pub section: SectionPos,
        pub records: Vec<SectionBlockChange>,
    }

    impl Packet for SectionBlocksUpdate {
        const ID: i32 = 0x52;

        fn encode_body(&self, out: &mut Vec<u8>) -> Result<()> {
            if self.records.len() > MAX_SECTION_BLOCK_CHANGES {
                return Err(Error::TooManyEntries {
                    len: self.records.len(),
                    max: MAX_SECTION_BLOCK_CHANGES,
                });
            }
            write_i64(out, self.section.to_packed());
            write_var_int(out, self.records.len() as i32);
            for record in &self.records {
                record.write(out);
            }
            Ok(())
        }

        fn decode_body<R: Read>(r: &mut R) -> Result<Self> {
            whole_body(r, |s| {
                let section = SectionPos::from_packed(read_i64(s)?);
                let count = read_var_int(s)?;
                let count = usize::try_from(count)
                    .ok()
                    .filter(|&n| n <= MAX_SECTION_BLOCK_CHANGES)
                    .ok_or(Error::TooManyEntries {
                        len: count.max(0) as usize,
                        max: MAX_SECTION_BLOCK_CHANGES,
                    })?;
                let mut records = Vec::with_capacity(count);
                for _ in 0..count {
                    records.push(SectionBlockChange::read(s)?);
                }
                Ok(Self { section, records })
            })
        }
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct SetChunkCacheCenter {
        pub chunk_x: i32,
        pub chunk_z: i32,
    }

    impl Packet for SetChunkCacheCenter {
        const ID: i32 = 0x5c;

        fn encode_body(&self, out: &mut Vec<u8>) -> Result<()> {
            write_var_int(out, self.chunk_x);
            write_var_int(out, self.chunk_z);
            Ok(())
        }

        fn decode_body<R: Read>(r: &mut R) -> Result<Self> {
            whole_body(r, |s| {
                Ok(Self {
                    chunk_x: read_var_int(s)?,
                    chunk_z: read_var_int(s)?,
                })
            })
        }
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct SetChunkCacheRadius {
        pub view_distance: i32,
    }

    impl Packet for SetChunkCacheRadius {
        const ID: i32 = 0x5d;

        fn encode_body(&self, out: &mut Vec<u8>) -> Result<()> {
            write_var_int(out, self.view_distance);
            Ok(())
        }

        fn decode_body<R: Read>(r: &mut R) -> Result<Self> {
            whole_body(r, |s| {
                Ok(Self {
                    view_distance: read_var_int(s)?,
                })
            })
        }
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct SetDefaultSpawnPosition {
        pub global_pos: GlobalPos,
        pub yaw: f32,
        pub pitch: f32,
    }

    impl Packet for SetDefaultSpawnPosition {
        const ID: i32 = 0x5f;

        fn encode_body(&self, out: &mut Vec<u8>) -> Result<()> {
            self.global_pos.write(out)?;
            write_f32(out, self.yaw);
            write_f32(out, self.pitch);
            Ok(())
        }

        fn decode_body<R: Read>(r: &mut R) -> Result<Self> {
            whole_body(r, |s| {
                Ok(Self {
                    global_pos: GlobalPos::read(s)?,
                    yaw: read_f32(s)?,
                    pitch: read_f32(s)?,
                })
            })
        }
    }

    #[derive(Debug, Clone, Copy, PartialEq)]
    pub struct SetExperience {
        pub progress: f32,
        pub level: i32,
        pub total: i32,
    }

    impl Packet for SetExperience {
        const ID: i32 = 0x65;

        fn encode_body(&self, out: &mut Vec<u8>) -> Result<()> {
            write_f32(out, self.progress);
            write_var_int(out, self.level);
            write_var_int(out, self.total);
            Ok(())
        }

        fn decode_body<R: Read>(r: &mut R) -> Result<Self> {
            whole_body(r, |s| {
                Ok(Self {
                    progress: read_f32(s)?,
                    level: read_var_int(s)?,
                    total: read_var_int(s)?,
                })
            })
        }
    }

    #[derive(Debug, Clone, Copy, PartialEq)]
    pub struct SetHealth {
        pub health: f32,
        pub food: i32,
        pub saturation: f32,
    }

    impl Packet for SetHealth {
        const ID: i32 = 0x66;

        fn encode_body(&self, out: &mut Vec<u8>) -> Result<()> {
            write_f32(out, self.health);
            write_var_int(out, self.food);
            write_f32(out, self.saturation);
            Ok(())
        }

        fn decode_body<R: Read>(r: &mut R) -> Result<Self> {
            whole_body(r, |s| {
                Ok(Self {
                    health: read_f32(s)?,
                    food: read_var_int(s)?,
                    saturation: read_f32(s)?,
                })
            })
        }
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct SetHeldSlot {
        pub slot: i32,
    }

    impl Packet for SetHeldSlot {
        const ID: i32 = 0x67;

        fn encode_body(&self, out: &mut Vec<u8>) -> Result<()> {
            write_var_int(out, self.slot);
            Ok(())
        }

        fn decode_body<R: Read>(r: &mut R) -> Result<Self> {
            whole_body(r, |s| {
                Ok(Self {
                    slot: read_var_int(s)?,
                })
            })
        }
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct SetSimulationDistance {
        pub distance: i32,
    }

    impl Packet for SetSimulationDistance {
        const ID: i32 = 0x6d;

        fn encode_body(&self, out: &mut Vec<u8>) -> Result<()> {
            write_var_int(out, self.distance);
            Ok(())
        }

        fn decode_body<R: Read>(r: &mut R) -> Result<Self> {
            whole_body(r, |s| {
                Ok(Self {
                    distance: read_var_int(s)?,
                })
            })
        }
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct UpdateTime {
        pub world_age: i64,
        pub time_of_day: i64,
        pub tick_day_time: bool,
    }

    impl Packet for UpdateTime {
        const ID: i32 = 0x6f;

        fn encode_body(&self, out: &mut Vec<u8>) -> Result<()> {
            write_i64(out, self.world_age);
            write_i64(out, self.time_of_day);
            write_bool(out, self.tick_day_time);
            Ok(())
        }

        fn decode_body<R: Read>(r: &mut R) -> Result<Self> {
            whole_body(r, |s| {
                Ok(Self {
                    world_age: read_i64(s)?,
                    time_of_day: read_i64(s)?,
                    tick_day_time: read_bool(s)?,
                })
            })
        }
    }

    use super::super::entities::clientbound as entity_cb;
    use super::super::hud::clientbound as hud_cb;
    use super::super::metadata::clientbound as meta_cb;
    use super::super::slot::clientbound as slot_cb;

    #[derive(Debug, Clone, PartialEq)]
    pub enum PlayPacket {
        BundleDelimiter,
        AcknowledgeBlockChange(entity_cb::AcknowledgeBlockChange),
        Animate(hud_cb::Animate),
        BlockDestruction(hud_cb::BlockDestruction),
        BlockEntityData(Box<BlockEntityData>),
        BlockEvent(hud_cb::BlockEvent),
        BlockUpdate(BlockUpdate),
        BossEvent(Box<hud_cb::BossEvent>),
        ChangeDifficulty(hud_cb::ChangeDifficulty),
        ChunkBatchStart,
        ChunkBatchFinished(ChunkBatchFinished),
        ChunkData(Box<ChunkData>),
        ClearTitles(hud_cb::ClearTitles),
        CloseContainer(entity_cb::CloseContainer),
        ContainerSetContent(Box<slot_cb::ContainerSetContent>),
        ContainerSetData(slot_cb::ContainerSetData),
        ContainerSetSlot(Box<slot_cb::ContainerSetSlot>),
        Cooldown(slot_cb::Cooldown),
        DamageEvent(Box<hud_cb::DamageEvent>),
        DeleteChat(hud_cb::DeleteChat),
        Disconnect(Disconnect),
        DisguisedChat(Box<hud_cb::DisguisedChat>),
        EntityEvent(entity_cb::EntityEvent),
        GameEvent(GameEvent),
        HurtAnimation(entity_cb::HurtAnimation),
        InitializeBorder(Box<hud_cb::InitializeBorder>),
        KeepAlive(KeepAlive),
        LevelEvent(hud_cb::LevelEvent),
        Login(Box<Login>),
        MoveEntityPos(entity_cb::MoveEntityPos),
        MoveEntityPosRot(entity_cb::MoveEntityPosRot),
        MoveEntityRot(entity_cb::MoveEntityRot),
        OpenScreen(entity_cb::OpenScreen),
        Ping(Ping),
        PongResponse(hud_cb::PongResponse),
        PlayerAbilities(PlayerAbilities),
        PlayerChat(Box<hud_cb::PlayerChat>),
        PlayerCombatKill(hud_cb::PlayerCombatKill),
        PlayerInfoRemove(entity_cb::PlayerInfoRemove),
        PlayerInfoUpdate(entity_cb::PlayerInfoUpdate),
        PlayerRotation(hud_cb::PlayerRotation),
        RemoveEntities(entity_cb::RemoveEntities),
        RemoveMobEffect(entity_cb::RemoveMobEffect),
        ResetScore(Box<hud_cb::ResetScore>),
        Respawn(Box<Respawn>),
        RotateHead(entity_cb::RotateHead),
        SectionBlocksUpdate(SectionBlocksUpdate),
        ServerData(Box<hud_cb::ServerData>),
        SetActionBarText(hud_cb::SetActionBarText),
        SetBorderCenter(hud_cb::SetBorderCenter),
        SetBorderLerpSize(hud_cb::SetBorderLerpSize),
        SetBorderSize(hud_cb::SetBorderSize),
        SetBorderWarningDelay(hud_cb::SetBorderWarningDelay),
        SetBorderWarningDistance(hud_cb::SetBorderWarningDistance),
        SetCamera(hud_cb::SetCamera),
        SetChunkCacheCenter(SetChunkCacheCenter),
        SetChunkCacheRadius(SetChunkCacheRadius),
        SetCursorItem(Box<slot_cb::SetCursorItem>),
        SetDefaultSpawnPosition(Box<SetDefaultSpawnPosition>),
        SetDisplayObjective(hud_cb::SetDisplayObjective),
        SetEntityData(meta_cb::SetEntityData),
        SetEntityMotion(entity_cb::SetEntityMotion),
        SetEquipment(slot_cb::SetEquipment),
        SetExperience(SetExperience),
        SetHealth(SetHealth),
        SetHeldSlot(SetHeldSlot),
        SetObjective(Box<hud_cb::SetObjective>),
        SetPassengers(entity_cb::SetPassengers),
        SetPlayerInventory(Box<slot_cb::SetPlayerInventory>),
        SetPlayerTeam(Box<hud_cb::SetPlayerTeam>),
        SetScore(Box<hud_cb::SetScore>),
        SetSimulationDistance(SetSimulationDistance),
        SetSubtitleText(hud_cb::SetSubtitleText),
        SetTitleText(hud_cb::SetTitleText),
        SetTitlesAnimation(hud_cb::SetTitlesAnimation),
        Sound(Box<hud_cb::Sound>),
        SoundEntity(Box<hud_cb::SoundEntity>),
        SpawnEntity(Box<entity_cb::SpawnEntity>),
        StartConfiguration,
        StopSound(hud_cb::StopSound),
        SyncEntityPosition(entity_cb::SyncEntityPosition),
        SyncPosition(SyncPosition),
        SystemChat(SystemChat),
        TabList(Box<hud_cb::TabList>),
        TakeItemEntity(hud_cb::TakeItemEntity),
        TeleportEntity(entity_cb::TeleportEntity),
        TickingState(hud_cb::TickingState),
        TickingStep(hud_cb::TickingStep),
        UnloadChunk(UnloadChunk),
        UpdateAttributes(entity_cb::UpdateAttributes),
        UpdateLight(Box<UpdateLight>),
        UpdateMobEffect(entity_cb::UpdateMobEffect),
        UpdateTime(UpdateTime),
        Other(i32),
    }

    pub fn decode(payload: &[u8]) -> Result<PlayPacket> {
        Ok(match packet_id(payload)? {
            BundleDelimiter::ID => PlayPacket::BundleDelimiter,
            entity_cb::AcknowledgeBlockChange::ID => PlayPacket::AcknowledgeBlockChange(
                entity_cb::AcknowledgeBlockChange::decode(payload)?,
            ),
            hud_cb::Animate::ID => PlayPacket::Animate(hud_cb::Animate::decode(payload)?),
            hud_cb::BlockDestruction::ID => {
                PlayPacket::BlockDestruction(hud_cb::BlockDestruction::decode(payload)?)
            }
            BlockEntityData::ID => {
                PlayPacket::BlockEntityData(Box::new(BlockEntityData::decode(payload)?))
            }
            hud_cb::BlockEvent::ID => PlayPacket::BlockEvent(hud_cb::BlockEvent::decode(payload)?),
            BlockUpdate::ID => PlayPacket::BlockUpdate(BlockUpdate::decode(payload)?),
            hud_cb::BossEvent::ID => {
                PlayPacket::BossEvent(Box::new(hud_cb::BossEvent::decode(payload)?))
            }
            hud_cb::ChangeDifficulty::ID => {
                PlayPacket::ChangeDifficulty(hud_cb::ChangeDifficulty::decode(payload)?)
            }
            ChunkBatchStart::ID => {
                ChunkBatchStart::decode(payload)?;
                PlayPacket::ChunkBatchStart
            }
            ChunkBatchFinished::ID => {
                PlayPacket::ChunkBatchFinished(ChunkBatchFinished::decode(payload)?)
            }
            ChunkData::ID => PlayPacket::ChunkData(Box::new(ChunkData::decode(payload)?)),
            hud_cb::ClearTitles::ID => {
                PlayPacket::ClearTitles(hud_cb::ClearTitles::decode(payload)?)
            }
            entity_cb::CloseContainer::ID => {
                PlayPacket::CloseContainer(entity_cb::CloseContainer::decode(payload)?)
            }
            slot_cb::ContainerSetContent::ID => PlayPacket::ContainerSetContent(Box::new(
                slot_cb::ContainerSetContent::decode(payload)?,
            )),
            slot_cb::ContainerSetData::ID => {
                PlayPacket::ContainerSetData(slot_cb::ContainerSetData::decode(payload)?)
            }
            slot_cb::ContainerSetSlot::ID => {
                PlayPacket::ContainerSetSlot(Box::new(slot_cb::ContainerSetSlot::decode(payload)?))
            }
            slot_cb::Cooldown::ID => PlayPacket::Cooldown(slot_cb::Cooldown::decode(payload)?),
            hud_cb::DamageEvent::ID => {
                PlayPacket::DamageEvent(Box::new(hud_cb::DamageEvent::decode(payload)?))
            }
            hud_cb::DeleteChat::ID => PlayPacket::DeleteChat(hud_cb::DeleteChat::decode(payload)?),
            Disconnect::ID => PlayPacket::Disconnect(Disconnect::decode(payload)?),
            hud_cb::DisguisedChat::ID => {
                PlayPacket::DisguisedChat(Box::new(hud_cb::DisguisedChat::decode(payload)?))
            }
            entity_cb::EntityEvent::ID => {
                PlayPacket::EntityEvent(entity_cb::EntityEvent::decode(payload)?)
            }
            GameEvent::ID => PlayPacket::GameEvent(GameEvent::decode(payload)?),
            entity_cb::HurtAnimation::ID => {
                PlayPacket::HurtAnimation(entity_cb::HurtAnimation::decode(payload)?)
            }
            hud_cb::InitializeBorder::ID => {
                PlayPacket::InitializeBorder(Box::new(hud_cb::InitializeBorder::decode(payload)?))
            }
            KeepAlive::ID => PlayPacket::KeepAlive(KeepAlive::decode(payload)?),
            hud_cb::LevelEvent::ID => PlayPacket::LevelEvent(hud_cb::LevelEvent::decode(payload)?),
            Login::ID => PlayPacket::Login(Box::new(Login::decode(payload)?)),
            entity_cb::MoveEntityPos::ID => {
                PlayPacket::MoveEntityPos(entity_cb::MoveEntityPos::decode(payload)?)
            }
            entity_cb::MoveEntityPosRot::ID => {
                PlayPacket::MoveEntityPosRot(entity_cb::MoveEntityPosRot::decode(payload)?)
            }
            entity_cb::MoveEntityRot::ID => {
                PlayPacket::MoveEntityRot(entity_cb::MoveEntityRot::decode(payload)?)
            }
            entity_cb::OpenScreen::ID => {
                PlayPacket::OpenScreen(entity_cb::OpenScreen::decode(payload)?)
            }
            Ping::ID => PlayPacket::Ping(Ping::decode(payload)?),
            hud_cb::PongResponse::ID => {
                PlayPacket::PongResponse(hud_cb::PongResponse::decode(payload)?)
            }
            PlayerAbilities::ID => PlayPacket::PlayerAbilities(PlayerAbilities::decode(payload)?),
            hud_cb::PlayerChat::ID => {
                PlayPacket::PlayerChat(Box::new(hud_cb::PlayerChat::decode(payload)?))
            }
            hud_cb::PlayerCombatKill::ID => {
                PlayPacket::PlayerCombatKill(hud_cb::PlayerCombatKill::decode(payload)?)
            }
            entity_cb::PlayerInfoRemove::ID => {
                PlayPacket::PlayerInfoRemove(entity_cb::PlayerInfoRemove::decode(payload)?)
            }
            entity_cb::PlayerInfoUpdate::ID => {
                PlayPacket::PlayerInfoUpdate(entity_cb::PlayerInfoUpdate::decode(payload)?)
            }
            hud_cb::PlayerRotation::ID => {
                PlayPacket::PlayerRotation(hud_cb::PlayerRotation::decode(payload)?)
            }
            entity_cb::RemoveEntities::ID => {
                PlayPacket::RemoveEntities(entity_cb::RemoveEntities::decode(payload)?)
            }
            entity_cb::RemoveMobEffect::ID => {
                PlayPacket::RemoveMobEffect(entity_cb::RemoveMobEffect::decode(payload)?)
            }
            hud_cb::ResetScore::ID => {
                PlayPacket::ResetScore(Box::new(hud_cb::ResetScore::decode(payload)?))
            }
            Respawn::ID => PlayPacket::Respawn(Box::new(Respawn::decode(payload)?)),
            entity_cb::RotateHead::ID => {
                PlayPacket::RotateHead(entity_cb::RotateHead::decode(payload)?)
            }
            SectionBlocksUpdate::ID => {
                PlayPacket::SectionBlocksUpdate(SectionBlocksUpdate::decode(payload)?)
            }
            hud_cb::ServerData::ID => {
                PlayPacket::ServerData(Box::new(hud_cb::ServerData::decode(payload)?))
            }
            hud_cb::SetActionBarText::ID => {
                PlayPacket::SetActionBarText(hud_cb::SetActionBarText::decode(payload)?)
            }
            hud_cb::SetBorderCenter::ID => {
                PlayPacket::SetBorderCenter(hud_cb::SetBorderCenter::decode(payload)?)
            }
            hud_cb::SetBorderLerpSize::ID => {
                PlayPacket::SetBorderLerpSize(hud_cb::SetBorderLerpSize::decode(payload)?)
            }
            hud_cb::SetBorderSize::ID => {
                PlayPacket::SetBorderSize(hud_cb::SetBorderSize::decode(payload)?)
            }
            hud_cb::SetBorderWarningDelay::ID => {
                PlayPacket::SetBorderWarningDelay(hud_cb::SetBorderWarningDelay::decode(payload)?)
            }
            hud_cb::SetBorderWarningDistance::ID => PlayPacket::SetBorderWarningDistance(
                hud_cb::SetBorderWarningDistance::decode(payload)?,
            ),
            hud_cb::SetCamera::ID => PlayPacket::SetCamera(hud_cb::SetCamera::decode(payload)?),
            SetChunkCacheCenter::ID => {
                PlayPacket::SetChunkCacheCenter(SetChunkCacheCenter::decode(payload)?)
            }
            SetChunkCacheRadius::ID => {
                PlayPacket::SetChunkCacheRadius(SetChunkCacheRadius::decode(payload)?)
            }
            slot_cb::SetCursorItem::ID => {
                PlayPacket::SetCursorItem(Box::new(slot_cb::SetCursorItem::decode(payload)?))
            }
            SetDefaultSpawnPosition::ID => PlayPacket::SetDefaultSpawnPosition(Box::new(
                SetDefaultSpawnPosition::decode(payload)?,
            )),
            hud_cb::SetDisplayObjective::ID => {
                PlayPacket::SetDisplayObjective(hud_cb::SetDisplayObjective::decode(payload)?)
            }
            meta_cb::SetEntityData::ID => {
                PlayPacket::SetEntityData(meta_cb::SetEntityData::decode(payload)?)
            }
            entity_cb::SetEntityMotion::ID => {
                PlayPacket::SetEntityMotion(entity_cb::SetEntityMotion::decode(payload)?)
            }
            slot_cb::SetEquipment::ID => {
                PlayPacket::SetEquipment(slot_cb::SetEquipment::decode(payload)?)
            }
            SetExperience::ID => PlayPacket::SetExperience(SetExperience::decode(payload)?),
            SetHealth::ID => PlayPacket::SetHealth(SetHealth::decode(payload)?),
            SetHeldSlot::ID => PlayPacket::SetHeldSlot(SetHeldSlot::decode(payload)?),
            hud_cb::SetObjective::ID => {
                PlayPacket::SetObjective(Box::new(hud_cb::SetObjective::decode(payload)?))
            }
            entity_cb::SetPassengers::ID => {
                PlayPacket::SetPassengers(entity_cb::SetPassengers::decode(payload)?)
            }
            slot_cb::SetPlayerInventory::ID => PlayPacket::SetPlayerInventory(Box::new(
                slot_cb::SetPlayerInventory::decode(payload)?,
            )),
            hud_cb::SetPlayerTeam::ID => {
                PlayPacket::SetPlayerTeam(Box::new(hud_cb::SetPlayerTeam::decode(payload)?))
            }
            hud_cb::SetScore::ID => {
                PlayPacket::SetScore(Box::new(hud_cb::SetScore::decode(payload)?))
            }
            SetSimulationDistance::ID => {
                PlayPacket::SetSimulationDistance(SetSimulationDistance::decode(payload)?)
            }
            hud_cb::SetSubtitleText::ID => {
                PlayPacket::SetSubtitleText(hud_cb::SetSubtitleText::decode(payload)?)
            }
            hud_cb::SetTitleText::ID => {
                PlayPacket::SetTitleText(hud_cb::SetTitleText::decode(payload)?)
            }
            hud_cb::SetTitlesAnimation::ID => {
                PlayPacket::SetTitlesAnimation(hud_cb::SetTitlesAnimation::decode(payload)?)
            }
            hud_cb::Sound::ID => PlayPacket::Sound(Box::new(hud_cb::Sound::decode(payload)?)),
            hud_cb::SoundEntity::ID => {
                PlayPacket::SoundEntity(Box::new(hud_cb::SoundEntity::decode(payload)?))
            }
            entity_cb::SpawnEntity::ID => {
                PlayPacket::SpawnEntity(Box::new(entity_cb::SpawnEntity::decode(payload)?))
            }
            StartConfiguration::ID => {
                StartConfiguration::decode(payload)?;
                PlayPacket::StartConfiguration
            }
            hud_cb::StopSound::ID => PlayPacket::StopSound(hud_cb::StopSound::decode(payload)?),
            entity_cb::SyncEntityPosition::ID => {
                PlayPacket::SyncEntityPosition(entity_cb::SyncEntityPosition::decode(payload)?)
            }
            SyncPosition::ID => PlayPacket::SyncPosition(SyncPosition::decode(payload)?),
            SystemChat::ID => PlayPacket::SystemChat(SystemChat::decode(payload)?),
            hud_cb::TabList::ID => PlayPacket::TabList(Box::new(hud_cb::TabList::decode(payload)?)),
            hud_cb::TakeItemEntity::ID => {
                PlayPacket::TakeItemEntity(hud_cb::TakeItemEntity::decode(payload)?)
            }
            entity_cb::TeleportEntity::ID => {
                PlayPacket::TeleportEntity(entity_cb::TeleportEntity::decode(payload)?)
            }
            hud_cb::TickingState::ID => {
                PlayPacket::TickingState(hud_cb::TickingState::decode(payload)?)
            }
            hud_cb::TickingStep::ID => {
                PlayPacket::TickingStep(hud_cb::TickingStep::decode(payload)?)
            }
            UnloadChunk::ID => PlayPacket::UnloadChunk(UnloadChunk::decode(payload)?),
            entity_cb::UpdateAttributes::ID => {
                PlayPacket::UpdateAttributes(entity_cb::UpdateAttributes::decode(payload)?)
            }
            UpdateLight::ID => PlayPacket::UpdateLight(Box::new(UpdateLight::decode(payload)?)),
            entity_cb::UpdateMobEffect::ID => {
                PlayPacket::UpdateMobEffect(entity_cb::UpdateMobEffect::decode(payload)?)
            }
            UpdateTime::ID => PlayPacket::UpdateTime(UpdateTime::decode(payload)?),
            id => PlayPacket::Other(id),
        })
    }
}

pub mod serverbound {
    use super::*;

    macro_rules! empty_packet {
        ($name:ident, $id:expr) => {
            #[derive(Debug, Clone, Copy, PartialEq, Eq)]
            pub struct $name;

            impl Packet for $name {
                const ID: i32 = $id;

                fn encode_body(&self, _out: &mut Vec<u8>) -> Result<()> {
                    Ok(())
                }

                fn decode_body<R: Read>(_r: &mut R) -> Result<Self> {
                    Ok(Self)
                }
            }
        };
    }

    empty_packet!(ClientTickEnd, 0x0c);
    empty_packet!(AcknowledgeConfiguration, 0x0f);
    empty_packet!(PlayerLoaded, 0x2b);

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct ConfirmTeleport {
        pub teleport_id: i32,
    }

    impl Packet for ConfirmTeleport {
        const ID: i32 = 0x00;

        fn encode_body(&self, out: &mut Vec<u8>) -> Result<()> {
            write_var_int(out, self.teleport_id);
            Ok(())
        }

        fn decode_body<R: Read>(r: &mut R) -> Result<Self> {
            Ok(Self {
                teleport_id: read_var_int(r)?,
            })
        }
    }

    #[derive(Debug, Clone, Copy, PartialEq)]
    pub struct ChunkBatchReceived {
        pub chunks_per_tick: f32,
    }

    impl Packet for ChunkBatchReceived {
        const ID: i32 = 0x0a;

        fn encode_body(&self, out: &mut Vec<u8>) -> Result<()> {
            write_f32(out, self.chunks_per_tick);
            Ok(())
        }

        fn decode_body<R: Read>(r: &mut R) -> Result<Self> {
            Ok(Self {
                chunks_per_tick: read_f32(r)?,
            })
        }
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct KeepAlive {
        pub id: i64,
    }

    impl Packet for KeepAlive {
        const ID: i32 = 0x1b;

        fn encode_body(&self, out: &mut Vec<u8>) -> Result<()> {
            write_i64(out, self.id);
            Ok(())
        }

        fn decode_body<R: Read>(r: &mut R) -> Result<Self> {
            Ok(Self { id: read_i64(r)? })
        }
    }

    pub const MOVEMENT_ON_GROUND: u8 = 1 << 0;
    pub const MOVEMENT_HORIZONTAL_COLLISION: u8 = 1 << 1;

    pub const INPUT_FORWARD: u8 = 1 << 0;
    pub const INPUT_BACKWARD: u8 = 1 << 1;
    pub const INPUT_LEFT: u8 = 1 << 2;
    pub const INPUT_RIGHT: u8 = 1 << 3;
    pub const INPUT_JUMP: u8 = 1 << 4;
    pub const INPUT_SHIFT: u8 = 1 << 5;
    pub const INPUT_SPRINT: u8 = 1 << 6;

    pub const CLIENT_COMMAND_RESPAWN: i32 = 0;
    pub const CLIENT_COMMAND_STATS: i32 = 1;

    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct ChatCommand {
        pub command: String,
    }

    impl Packet for ChatCommand {
        const ID: i32 = 0x06;

        fn encode_body(&self, out: &mut Vec<u8>) -> Result<()> {
            write_string(out, &self.command, MAX_CHAT_COMMAND_CHARS)
        }

        fn decode_body<R: Read>(r: &mut R) -> Result<Self> {
            whole_body(r, |s| {
                Ok(Self {
                    command: read_string(s, MAX_CHAT_COMMAND_CHARS)?,
                })
            })
        }
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct ClientCommand {
        pub action: i32,
    }

    impl Packet for ClientCommand {
        const ID: i32 = 0x0b;

        fn encode_body(&self, out: &mut Vec<u8>) -> Result<()> {
            write_var_int(out, self.action);
            Ok(())
        }

        fn decode_body<R: Read>(r: &mut R) -> Result<Self> {
            whole_body(r, |s| {
                Ok(Self {
                    action: read_var_int(s)?,
                })
            })
        }
    }

    #[derive(Debug, Clone, Copy, PartialEq)]
    pub struct MovePlayerPos {
        pub x: f64,
        pub y: f64,
        pub z: f64,
        pub flags: u8,
    }

    impl Packet for MovePlayerPos {
        const ID: i32 = 0x1d;

        fn encode_body(&self, out: &mut Vec<u8>) -> Result<()> {
            write_f64(out, self.x);
            write_f64(out, self.y);
            write_f64(out, self.z);
            write_u8(out, self.flags);
            Ok(())
        }

        fn decode_body<R: Read>(r: &mut R) -> Result<Self> {
            whole_body(r, |s| {
                Ok(Self {
                    x: read_f64(s)?,
                    y: read_f64(s)?,
                    z: read_f64(s)?,
                    flags: read_u8(s)?,
                })
            })
        }
    }

    #[derive(Debug, Clone, Copy, PartialEq)]
    pub struct MovePlayerPosRot {
        pub x: f64,
        pub y: f64,
        pub z: f64,
        pub yaw: f32,
        pub pitch: f32,
        pub flags: u8,
    }

    impl Packet for MovePlayerPosRot {
        const ID: i32 = 0x1e;

        fn encode_body(&self, out: &mut Vec<u8>) -> Result<()> {
            write_f64(out, self.x);
            write_f64(out, self.y);
            write_f64(out, self.z);
            write_f32(out, self.yaw);
            write_f32(out, self.pitch);
            write_u8(out, self.flags);
            Ok(())
        }

        fn decode_body<R: Read>(r: &mut R) -> Result<Self> {
            whole_body(r, |s| {
                Ok(Self {
                    x: read_f64(s)?,
                    y: read_f64(s)?,
                    z: read_f64(s)?,
                    yaw: read_f32(s)?,
                    pitch: read_f32(s)?,
                    flags: read_u8(s)?,
                })
            })
        }
    }

    #[derive(Debug, Clone, Copy, PartialEq)]
    pub struct MovePlayerRot {
        pub yaw: f32,
        pub pitch: f32,
        pub flags: u8,
    }

    impl Packet for MovePlayerRot {
        const ID: i32 = 0x1f;

        fn encode_body(&self, out: &mut Vec<u8>) -> Result<()> {
            write_f32(out, self.yaw);
            write_f32(out, self.pitch);
            write_u8(out, self.flags);
            Ok(())
        }

        fn decode_body<R: Read>(r: &mut R) -> Result<Self> {
            whole_body(r, |s| {
                Ok(Self {
                    yaw: read_f32(s)?,
                    pitch: read_f32(s)?,
                    flags: read_u8(s)?,
                })
            })
        }
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct MovePlayerStatusOnly {
        pub flags: u8,
    }

    impl Packet for MovePlayerStatusOnly {
        const ID: i32 = 0x20;

        fn encode_body(&self, out: &mut Vec<u8>) -> Result<()> {
            write_u8(out, self.flags);
            Ok(())
        }

        fn decode_body<R: Read>(r: &mut R) -> Result<Self> {
            whole_body(r, |s| Ok(Self { flags: read_u8(s)? }))
        }
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct PlayerAbilities {
        pub flags: i8,
    }

    impl Packet for PlayerAbilities {
        const ID: i32 = 0x27;

        fn encode_body(&self, out: &mut Vec<u8>) -> Result<()> {
            write_i8(out, self.flags);
            Ok(())
        }

        fn decode_body<R: Read>(r: &mut R) -> Result<Self> {
            whole_body(r, |s| Ok(Self { flags: read_i8(s)? }))
        }
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct PlayerInput {
        pub inputs: u8,
    }

    impl Packet for PlayerInput {
        const ID: i32 = 0x2a;

        fn encode_body(&self, out: &mut Vec<u8>) -> Result<()> {
            write_u8(out, self.inputs);
            Ok(())
        }

        fn decode_body<R: Read>(r: &mut R) -> Result<Self> {
            whole_body(r, |s| {
                Ok(Self {
                    inputs: read_u8(s)?,
                })
            })
        }
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct Pong {
        pub id: i32,
    }

    impl Packet for Pong {
        const ID: i32 = 0x2c;

        fn encode_body(&self, out: &mut Vec<u8>) -> Result<()> {
            write_i32(out, self.id);
            Ok(())
        }

        fn decode_body<R: Read>(r: &mut R) -> Result<Self> {
            Ok(Self { id: read_i32(r)? })
        }
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct SetHeldSlot {
        pub slot: i16,
    }

    impl Packet for SetHeldSlot {
        const ID: i32 = 0x34;

        fn encode_body(&self, out: &mut Vec<u8>) -> Result<()> {
            write_i16(out, self.slot);
            Ok(())
        }

        fn decode_body<R: Read>(r: &mut R) -> Result<Self> {
            whole_body(r, |s| Ok(Self { slot: read_i16(s)? }))
        }
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct SwingArm {
        pub hand: i32,
    }

    impl Packet for SwingArm {
        const ID: i32 = 0x3c;

        fn encode_body(&self, out: &mut Vec<u8>) -> Result<()> {
            write_var_int(out, self.hand);
            Ok(())
        }

        fn decode_body<R: Read>(r: &mut R) -> Result<Self> {
            whole_body(r, |s| {
                Ok(Self {
                    hand: read_var_int(s)?,
                })
            })
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::clientbound::{self as cb, PlayPacket};
    use super::serverbound as sb;
    use super::*;

    fn spawn() -> SpawnInfo {
        SpawnInfo {
            dimension_type: 0,
            dimension: "minecraft:overworld".into(),
            hashed_seed: -42,
            game_mode: 1,
            previous_game_mode: 255,
            debug: false,
            flat: true,
            death: Some(GlobalPos {
                dimension: "minecraft:the_nether".into(),
                position: 0x1234_5678,
            }),
            portal_cooldown: 0,
            sea_level: 63,
        }
    }

    pub(crate) fn login() -> cb::Login {
        cb::Login {
            entity_id: 7,
            hardcore: false,
            world_names: vec!["minecraft:overworld".into(), "minecraft:the_end".into()],
            max_players: 20,
            view_distance: 4,
            simulation_distance: 4,
            reduced_debug_info: false,
            respawn_screen: true,
            limited_crafting: false,
            spawn: spawn(),
            enforces_secure_chat: false,
        }
    }

    #[test]
    fn play_entry_packets_round_trip() {
        let login = login();
        assert_eq!(
            cb::decode(&login.encode().unwrap()).unwrap(),
            PlayPacket::Login(Box::new(login))
        );
        let sync = cb::SyncPosition {
            teleport_id: 3,
            position: [0.5, -60.0, 0.5],
            motion: [0.0; 3],
            yaw: 90.0,
            pitch: -10.0,
            relative: 0b1_0000_0000,
        };
        assert_eq!(
            cb::decode(&sync.encode().unwrap()).unwrap(),
            PlayPacket::SyncPosition(sync)
        );
        let chat = cb::SystemChat {
            content: Nbt::String("hello".into()),
            action_bar: true,
        };
        assert_eq!(
            cb::decode(&chat.encode().unwrap()).unwrap(),
            PlayPacket::SystemChat(chat)
        );
        let batch = cb::ChunkBatchFinished { size: 81 };
        assert_eq!(
            cb::decode(&batch.encode().unwrap()).unwrap(),
            PlayPacket::ChunkBatchFinished(batch)
        );
        assert_eq!(
            cb::decode(&cb::StartConfiguration.encode().unwrap()).unwrap(),
            PlayPacket::StartConfiguration
        );
        let reply = sb::ConfirmTeleport { teleport_id: 3 };
        assert_eq!(
            sb::ConfirmTeleport::decode(&reply.encode().unwrap()).unwrap(),
            reply
        );
        assert_eq!(sb::PlayerLoaded.encode().unwrap(), vec![0x2b]);
        assert_eq!(sb::AcknowledgeConfiguration.encode().unwrap(), vec![0x0f]);
    }

    #[test]
    fn unknown_play_packets_are_skipped_and_bad_ones_fail() {
        assert_eq!(
            cb::decode(&[0x1a, 1, 2, 3]).unwrap(),
            PlayPacket::Other(0x1a)
        );
        let mut long = cb::KeepAlive { id: 5 }.encode().unwrap();
        long.push(0);
        assert!(cb::decode(&long).is_err());
        let mut names = vec![0x30, 0, 0, 0, 1, 0];
        write_var_int(&mut names, i32::MAX);
        assert!(matches!(
            cb::decode(&names),
            Err(Error::TooManyEntries { .. })
        ));
    }

    #[test]
    fn block_pos_and_section_pos_round_trip_with_extremes() {
        let block_cases = [
            (0, 0, 0),
            (1, 64, -1),
            (-1, -64, 1),
            (-33_554_432, -2048, -33_554_432),
            (33_554_431, 2047, 33_554_431),
            (18_357_644, -61, -20_882_616),
        ];
        for (x, y, z) in block_cases {
            let pos = BlockPos { x, y, z };
            assert_eq!(BlockPos::from_packed(pos.to_packed()), pos);
        }
        let section_cases = [
            (0, 0, 0),
            (-1, -4, 15),
            (-2_097_152, -524_288, -2_097_152),
            (2_097_151, 524_287, 2_097_151),
            (-1234, 19, 5678),
        ];
        for (x, y, z) in section_cases {
            let pos = SectionPos { x, y, z };
            assert_eq!(SectionPos::from_packed(pos.to_packed()), pos);
        }
    }

    #[test]
    fn world_and_player_state_packets_round_trip() {
        use super::super::chunk::LIGHT_ARRAY_BYTES;

        let block_entity = cb::BlockEntityData {
            location: BlockPos {
                x: -17,
                y: -60,
                z: 42,
            },
            kind: 3,
            data: Some(Nbt::Compound(vec![(
                "id".into(),
                Nbt::String("minecraft:chest".into()),
            )])),
        };
        assert_eq!(
            cb::decode(&block_entity.encode().unwrap()).unwrap(),
            PlayPacket::BlockEntityData(Box::new(block_entity))
        );
        let empty_be = cb::BlockEntityData {
            location: BlockPos { x: 0, y: 64, z: 0 },
            kind: 1,
            data: None,
        };
        assert_eq!(
            cb::decode(&empty_be.encode().unwrap()).unwrap(),
            PlayPacket::BlockEntityData(Box::new(empty_be))
        );

        let block_update = cb::BlockUpdate {
            location: BlockPos {
                x: -5,
                y: -64,
                z: 99,
            },
            block_state: 412,
        };
        assert_eq!(
            cb::decode(&block_update.encode().unwrap()).unwrap(),
            PlayPacket::BlockUpdate(block_update)
        );

        let section_update = cb::SectionBlocksUpdate {
            section: SectionPos { x: -2, y: -4, z: 5 },
            records: vec![
                SectionBlockChange {
                    x: 3,
                    y: 7,
                    z: 11,
                    state: 12_345,
                },
                SectionBlockChange {
                    x: 15,
                    y: 0,
                    z: 2,
                    state: 0,
                },
            ],
        };
        let encoded_section = section_update.encode().unwrap();
        let decoded_section = cb::decode(&encoded_section).unwrap();
        assert_eq!(
            decoded_section,
            PlayPacket::SectionBlocksUpdate(section_update.clone())
        );
        if let PlayPacket::SectionBlocksUpdate(s) = decoded_section {
            assert_eq!(
                s.records[0],
                SectionBlockChange {
                    x: 3,
                    y: 7,
                    z: 11,
                    state: 12_345,
                }
            );
        }

        let light = cb::UpdateLight {
            chunk_x: -3,
            chunk_z: 14,
            light: LightData {
                sky_mask: vec![0b101],
                block_mask: vec![0b10],
                empty_sky_mask: vec![0b10],
                empty_block_mask: vec![0b1],
                sky: vec![vec![0xab; LIGHT_ARRAY_BYTES]; 2],
                block: vec![vec![0x55; LIGHT_ARRAY_BYTES]; 1],
            },
        };
        assert_eq!(
            cb::decode(&light.encode().unwrap()).unwrap(),
            PlayPacket::UpdateLight(Box::new(light))
        );

        let game_event = cb::GameEvent {
            reason: 3,
            value: 1.0,
        };
        assert_eq!(
            cb::decode(&game_event.encode().unwrap()).unwrap(),
            PlayPacket::GameEvent(game_event)
        );

        let abilities = cb::PlayerAbilities {
            flags: 0x0d,
            flying_speed: 0.05,
            walking_speed: 0.1,
        };
        assert_eq!(
            cb::decode(&abilities.encode().unwrap()).unwrap(),
            PlayPacket::PlayerAbilities(abilities)
        );

        let respawn = cb::Respawn {
            spawn: spawn(),
            copy_metadata: 0x03,
        };
        assert_eq!(
            cb::decode(&respawn.encode().unwrap()).unwrap(),
            PlayPacket::Respawn(Box::new(respawn))
        );

        let center = cb::SetChunkCacheCenter {
            chunk_x: -10,
            chunk_z: 22,
        };
        assert_eq!(
            cb::decode(&center.encode().unwrap()).unwrap(),
            PlayPacket::SetChunkCacheCenter(center)
        );
        let radius = cb::SetChunkCacheRadius { view_distance: 12 };
        assert_eq!(
            cb::decode(&radius.encode().unwrap()).unwrap(),
            PlayPacket::SetChunkCacheRadius(radius)
        );
        let spawn_pos = cb::SetDefaultSpawnPosition {
            global_pos: GlobalPos {
                dimension: "minecraft:overworld".into(),
                position: BlockPos {
                    x: 8,
                    y: 64,
                    z: -12,
                }
                .to_packed(),
            },
            yaw: 180.0,
            pitch: 0.0,
        };
        assert_eq!(
            spawn_pos.global_pos.block_pos(),
            BlockPos {
                x: 8,
                y: 64,
                z: -12
            }
        );
        assert_eq!(
            cb::decode(&spawn_pos.encode().unwrap()).unwrap(),
            PlayPacket::SetDefaultSpawnPosition(Box::new(spawn_pos))
        );
        let xp = cb::SetExperience {
            progress: 0.5,
            level: 17,
            total: 320,
        };
        assert_eq!(
            cb::decode(&xp.encode().unwrap()).unwrap(),
            PlayPacket::SetExperience(xp)
        );
        let health = cb::SetHealth {
            health: 19.5,
            food: 18,
            saturation: 4.5,
        };
        assert_eq!(
            cb::decode(&health.encode().unwrap()).unwrap(),
            PlayPacket::SetHealth(health)
        );
        let held = cb::SetHeldSlot { slot: 4 };
        assert_eq!(
            cb::decode(&held.encode().unwrap()).unwrap(),
            PlayPacket::SetHeldSlot(held)
        );
        let sim_dist = cb::SetSimulationDistance { distance: 10 };
        assert_eq!(
            cb::decode(&sim_dist.encode().unwrap()).unwrap(),
            PlayPacket::SetSimulationDistance(sim_dist)
        );
        let time = cb::UpdateTime {
            world_age: 123_456,
            time_of_day: -6000,
            tick_day_time: false,
        };
        assert_eq!(
            cb::decode(&time.encode().unwrap()).unwrap(),
            PlayPacket::UpdateTime(time)
        );

        let cmd = sb::ChatCommand {
            command: "gamemode creative".into(),
        };
        assert_eq!(
            sb::ChatCommand::decode(&cmd.encode().unwrap()).unwrap(),
            cmd
        );
        let cc = sb::ClientCommand {
            action: sb::CLIENT_COMMAND_RESPAWN,
        };
        assert_eq!(
            sb::ClientCommand::decode(&cc.encode().unwrap()).unwrap(),
            cc
        );
        let m_pos = sb::MovePlayerPos {
            x: 1.5,
            y: -60.0,
            z: -2.25,
            flags: sb::MOVEMENT_ON_GROUND,
        };
        assert_eq!(
            sb::MovePlayerPos::decode(&m_pos.encode().unwrap()).unwrap(),
            m_pos
        );
        let m_pos_rot = sb::MovePlayerPosRot {
            x: 1.5,
            y: -60.0,
            z: -2.25,
            yaw: 45.0,
            pitch: -15.0,
            flags: sb::MOVEMENT_ON_GROUND | sb::MOVEMENT_HORIZONTAL_COLLISION,
        };
        assert_eq!(
            sb::MovePlayerPosRot::decode(&m_pos_rot.encode().unwrap()).unwrap(),
            m_pos_rot
        );
        let m_rot = sb::MovePlayerRot {
            yaw: -90.0,
            pitch: 12.5,
            flags: 0,
        };
        assert_eq!(
            sb::MovePlayerRot::decode(&m_rot.encode().unwrap()).unwrap(),
            m_rot
        );
        let m_status = sb::MovePlayerStatusOnly {
            flags: sb::MOVEMENT_ON_GROUND,
        };
        assert_eq!(
            sb::MovePlayerStatusOnly::decode(&m_status.encode().unwrap()).unwrap(),
            m_status
        );
        let sb_abil = sb::PlayerAbilities { flags: 0x02 };
        assert_eq!(
            sb::PlayerAbilities::decode(&sb_abil.encode().unwrap()).unwrap(),
            sb_abil
        );
        let input = sb::PlayerInput {
            inputs: sb::INPUT_FORWARD | sb::INPUT_SPRINT,
        };
        assert_eq!(
            sb::PlayerInput::decode(&input.encode().unwrap()).unwrap(),
            input
        );
        let sb_held = sb::SetHeldSlot { slot: 8 };
        assert_eq!(
            sb::SetHeldSlot::decode(&sb_held.encode().unwrap()).unwrap(),
            sb_held
        );
        let swing = sb::SwingArm { hand: 1 };
        assert_eq!(
            sb::SwingArm::decode(&swing.encode().unwrap()).unwrap(),
            swing
        );
    }

    #[test]
    fn section_blocks_update_rejects_oversized_counts() {
        let mut raw = vec![cb::SectionBlocksUpdate::ID as u8];
        write_i64(&mut raw, SectionPos { x: 0, y: 0, z: 0 }.to_packed());
        write_var_int(&mut raw, (MAX_SECTION_BLOCK_CHANGES + 1) as i32);
        assert!(matches!(
            cb::decode(&raw),
            Err(Error::TooManyEntries { .. })
        ));
    }
}
