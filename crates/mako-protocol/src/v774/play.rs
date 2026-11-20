use std::io::Read;

use super::chunk::{ChunkData, UnloadChunk};
use super::configuration::whole_body;
use super::nbt::{Nbt, read_network_nbt, write_network_nbt};
use crate::codec::{
    MAX_STRING_CHARS, read_bool, read_f32, read_f64, read_i8, read_i32, read_i64, read_string,
    read_u8, read_var_int, write_bool, write_f32, write_f64, write_i8, write_i32, write_i64,
    write_string, write_u8, write_var_int,
};
use crate::error::{Error, Result};
use crate::packet::{Packet, packet_id};

pub const MAX_WORLD_NAMES: usize = 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GlobalPos {
    pub dimension: String,
    pub position: i64,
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
                Some(GlobalPos {
                    dimension: read_string(r, MAX_STRING_CHARS)?,
                    position: read_i64(r)?,
                })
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
            write_string(out, &death.dimension, MAX_STRING_CHARS)?;
            write_i64(out, death.position);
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
    pub enum PlayPacket {
        BundleDelimiter,
        Login(Box<Login>),
        SyncPosition(SyncPosition),
        KeepAlive(KeepAlive),
        Ping(Ping),
        Disconnect(Disconnect),
        SystemChat(SystemChat),
        ChunkBatchStart,
        ChunkBatchFinished(ChunkBatchFinished),
        ChunkData(Box<ChunkData>),
        UnloadChunk(UnloadChunk),
        StartConfiguration,
        Other(i32),
    }

    pub fn decode(payload: &[u8]) -> Result<PlayPacket> {
        Ok(match packet_id(payload)? {
            BundleDelimiter::ID => PlayPacket::BundleDelimiter,
            Login::ID => PlayPacket::Login(Box::new(Login::decode(payload)?)),
            SyncPosition::ID => PlayPacket::SyncPosition(SyncPosition::decode(payload)?),
            KeepAlive::ID => PlayPacket::KeepAlive(KeepAlive::decode(payload)?),
            Ping::ID => PlayPacket::Ping(Ping::decode(payload)?),
            Disconnect::ID => PlayPacket::Disconnect(Disconnect::decode(payload)?),
            SystemChat::ID => PlayPacket::SystemChat(SystemChat::decode(payload)?),
            ChunkBatchStart::ID => {
                ChunkBatchStart::decode(payload)?;
                PlayPacket::ChunkBatchStart
            }
            ChunkBatchFinished::ID => {
                PlayPacket::ChunkBatchFinished(ChunkBatchFinished::decode(payload)?)
            }
            StartConfiguration::ID => {
                StartConfiguration::decode(payload)?;
                PlayPacket::StartConfiguration
            }
            ChunkData::ID => PlayPacket::ChunkData(Box::new(ChunkData::decode(payload)?)),
            UnloadChunk::ID => PlayPacket::UnloadChunk(UnloadChunk::decode(payload)?),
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
            cb::decode(&[0x63, 1, 2, 3]).unwrap(),
            PlayPacket::Other(0x63)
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
}
