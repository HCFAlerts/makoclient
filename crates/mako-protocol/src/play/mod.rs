pub mod clientbound;
pub mod serverbound;

use crate::error::Result;
use crate::packet::Packet;

#[derive(Debug, Clone, PartialEq)]
pub enum ClientboundPacket {
    KeepAlive(clientbound::KeepAlive),
    JoinGame(clientbound::JoinGame),
    Chat(clientbound::ChatMessage),
    TimeUpdate(clientbound::TimeUpdate),
    SpawnPosition(clientbound::SpawnPosition),
    UpdateHealth(clientbound::UpdateHealth),
    Respawn(clientbound::Respawn),
    PlayerPositionAndLook(clientbound::PlayerPositionAndLook),
    HeldItemChange(clientbound::HeldItemChange),
    ChunkData(clientbound::ChunkData),
    MultiBlockChange(clientbound::MultiBlockChange),
    BlockChange(clientbound::BlockChange),
    MapChunkBulk(clientbound::MapChunkBulk),
    ChangeGameState(clientbound::ChangeGameState),
    PluginMessage(clientbound::PluginMessage),
    Disconnect(clientbound::Disconnect),
    SetCompression(clientbound::SetCompression),
    Unknown(i32),
}

impl ClientboundPacket {
    pub fn decode(payload: &[u8]) -> Result<Self> {
        use clientbound as c;
        let id = crate::packet::packet_id(payload)?;
        Ok(match id {
            c::KeepAlive::ID => Self::KeepAlive(c::KeepAlive::decode(payload)?),
            c::JoinGame::ID => Self::JoinGame(c::JoinGame::decode(payload)?),
            c::ChatMessage::ID => Self::Chat(c::ChatMessage::decode(payload)?),
            c::TimeUpdate::ID => Self::TimeUpdate(c::TimeUpdate::decode(payload)?),
            c::SpawnPosition::ID => Self::SpawnPosition(c::SpawnPosition::decode(payload)?),
            c::UpdateHealth::ID => Self::UpdateHealth(c::UpdateHealth::decode(payload)?),
            c::Respawn::ID => Self::Respawn(c::Respawn::decode(payload)?),
            c::PlayerPositionAndLook::ID => {
                Self::PlayerPositionAndLook(c::PlayerPositionAndLook::decode(payload)?)
            }
            c::HeldItemChange::ID => Self::HeldItemChange(c::HeldItemChange::decode(payload)?),
            c::ChunkData::ID => Self::ChunkData(c::ChunkData::decode(payload)?),
            c::MultiBlockChange::ID => {
                Self::MultiBlockChange(c::MultiBlockChange::decode(payload)?)
            }
            c::BlockChange::ID => Self::BlockChange(c::BlockChange::decode(payload)?),
            c::MapChunkBulk::ID => Self::MapChunkBulk(c::MapChunkBulk::decode(payload)?),
            c::ChangeGameState::ID => Self::ChangeGameState(c::ChangeGameState::decode(payload)?),
            c::PluginMessage::ID => Self::PluginMessage(c::PluginMessage::decode(payload)?),
            c::Disconnect::ID => Self::Disconnect(c::Disconnect::decode(payload)?),
            c::SetCompression::ID => Self::SetCompression(c::SetCompression::decode(payload)?),
            other => Self::Unknown(other),
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum ClientPacket {
    KeepAlive(serverbound::KeepAlive),
    Chat(serverbound::Chat),
    Player(serverbound::Player),
    Position(serverbound::PlayerPosition),
    Look(serverbound::PlayerLook),
    PositionAndLook(serverbound::PlayerPositionAndLook),
    HeldItemChange(serverbound::HeldItemChange),
    Animation(serverbound::Animation),
    EntityAction(serverbound::EntityAction),
    ClientSettings(serverbound::ClientSettings),
    ClientStatus(serverbound::ClientStatus),
    PluginMessage(serverbound::PluginMessage),
}

impl ClientPacket {
    pub fn encode(&self) -> Result<Vec<u8>> {
        match self {
            Self::KeepAlive(p) => p.encode(),
            Self::Chat(p) => p.encode(),
            Self::Player(p) => p.encode(),
            Self::Position(p) => p.encode(),
            Self::Look(p) => p.encode(),
            Self::PositionAndLook(p) => p.encode(),
            Self::HeldItemChange(p) => p.encode(),
            Self::Animation(p) => p.encode(),
            Self::EntityAction(p) => p.encode(),
            Self::ClientSettings(p) => p.encode(),
            Self::ClientStatus(p) => p.encode(),
            Self::PluginMessage(p) => p.encode(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Pose {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub yaw: f32,
    pub pitch: f32,
}

impl Pose {
    pub fn apply(&self, p: &clientbound::PlayerPositionAndLook) -> Pose {
        use clientbound::{REL_PITCH, REL_X, REL_Y, REL_YAW, REL_Z};
        Pose {
            x: if p.flags & REL_X != 0 {
                self.x + p.x
            } else {
                p.x
            },
            y: if p.flags & REL_Y != 0 {
                self.y + p.y
            } else {
                p.y
            },
            z: if p.flags & REL_Z != 0 {
                self.z + p.z
            } else {
                p.z
            },
            yaw: if p.flags & REL_YAW != 0 {
                self.yaw + p.yaw
            } else {
                p.yaw
            },
            pitch: if p.flags & REL_PITCH != 0 {
                self.pitch + p.pitch
            } else {
                p.pitch
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use mako_world::{BlockState, Column, ColumnPos, Section};

    use super::clientbound as c;
    use super::serverbound as s;
    use super::*;
    use crate::codec::Position;
    use crate::error::Error;

    fn round_trip<P: Packet + PartialEq + std::fmt::Debug>(p: P) {
        let bytes = p.encode().unwrap();
        assert_eq!(P::decode(&bytes).unwrap(), p);
    }

    #[test]
    fn clientbound_round_trips() {
        round_trip(c::KeepAlive { id: 300 });
        round_trip(c::JoinGame {
            entity_id: 7,
            gamemode: 0,
            dimension: -1,
            difficulty: 2,
            max_players: 20,
            level_type: "default".into(),
            reduced_debug_info: true,
        });
        round_trip(c::ChatMessage {
            json: "{\"text\":\"hi\"}".into(),
            position: 1,
        });
        round_trip(c::TimeUpdate {
            world_age: 123456,
            time_of_day: -6000,
        });
        round_trip(c::SpawnPosition {
            position: Position {
                x: -10,
                y: 64,
                z: 99,
            },
        });
        round_trip(c::UpdateHealth {
            health: 20.0,
            food: 18,
            saturation: 4.5,
        });
        round_trip(c::Respawn {
            dimension: 1,
            difficulty: 1,
            gamemode: 2,
            level_type: "flat".into(),
        });
        round_trip(c::PlayerPositionAndLook {
            x: 1.5,
            y: 64.0,
            z: -3.25,
            yaw: 90.0,
            pitch: -10.0,
            flags: 0x1f,
        });
        round_trip(c::HeldItemChange { slot: 4 });
        round_trip(c::BlockChange {
            position: Position { x: 5, y: 70, z: -5 },
            state: BlockState::new(35, 14),
        });
        round_trip(c::MultiBlockChange {
            chunk_x: -2,
            chunk_z: 3,
            records: vec![
                c::BlockRecord {
                    x: 15,
                    y: 255,
                    z: 0,
                    state: BlockState::new(4095, 15),
                },
                c::BlockRecord {
                    x: 0,
                    y: 0,
                    z: 15,
                    state: BlockState::AIR,
                },
            ],
        });
        round_trip(c::ChangeGameState {
            reason: 3,
            value: 1.0,
        });
        round_trip(c::PluginMessage {
            channel: "MC|Brand".into(),
            data: vec![1, 2, 3],
        });
        round_trip(c::Disconnect {
            reason: "{\"text\":\"bye\"}".into(),
        });
        round_trip(c::SetCompression { threshold: 256 });
    }

    #[test]
    fn serverbound_round_trips_and_ids() {
        round_trip(s::KeepAlive { id: -5 });
        round_trip(s::Chat {
            message: "hello".into(),
        });
        round_trip(s::Player { on_ground: true });
        round_trip(s::PlayerPosition {
            x: 1.0,
            y: 2.0,
            z: 3.0,
            on_ground: false,
        });
        round_trip(s::PlayerLook {
            yaw: 10.0,
            pitch: 20.0,
            on_ground: true,
        });
        round_trip(s::PlayerPositionAndLook {
            x: 1.0,
            y: 2.0,
            z: 3.0,
            yaw: 4.0,
            pitch: 5.0,
            on_ground: false,
        });
        round_trip(s::HeldItemChange { slot: 8 });
        round_trip(s::Animation);
        round_trip(s::EntityAction {
            entity_id: 42,
            action: s::EntityActionKind::StartSprinting,
            jump_boost: 0,
        });
        assert_eq!(
            s::EntityAction {
                entity_id: 7,
                action: s::EntityActionKind::StopSneaking,
                jump_boost: 0,
            }
            .encode()
            .unwrap(),
            vec![0x0b, 7, 1, 0]
        );
        assert!(s::EntityAction::decode(&[0x0b, 1, 9, 0]).is_err());
        round_trip(s::ClientSettings {
            locale: "en_US".into(),
            view_distance: 8,
            chat_mode: 0,
            chat_colors: true,
            skin_parts: 0x7f,
        });
        round_trip(s::ClientStatus { action: 0 });
        round_trip(s::PluginMessage {
            channel: "MC|Brand".into(),
            data: b"mako".to_vec(),
        });
        assert_eq!(s::Animation.encode().unwrap(), vec![0x0a]);
        assert_eq!(s::Player { on_ground: true }.encode().unwrap(), vec![3, 1]);
        assert_eq!(
            s::ClientStatus { action: 0 }.encode().unwrap(),
            vec![0x16, 0]
        );
        assert!(
            s::Chat {
                message: "x".repeat(101)
            }
            .encode()
            .is_err()
        );
    }

    #[test]
    fn known_wire_bytes() {
        assert_eq!(c::KeepAlive { id: 1 }.encode().unwrap(), vec![0x00, 1]);
        assert_eq!(
            c::BlockChange {
                position: Position { x: 0, y: 0, z: 0 },
                state: BlockState::new(1, 0),
            }
            .encode()
            .unwrap(),
            vec![0x23, 0, 0, 0, 0, 0, 0, 0, 0, 16]
        );
        assert_eq!(
            s::HeldItemChange { slot: 2 }.encode().unwrap(),
            vec![0x09, 0, 2]
        );
    }

    #[test]
    fn multi_block_change_limits() {
        let mut bytes = vec![0x22];
        bytes.extend_from_slice(&[0; 8]);
        crate::codec::write_var_int(&mut bytes, i32::MAX);
        assert!(matches!(
            c::MultiBlockChange::decode(&bytes),
            Err(Error::TooManyEntries { .. })
        ));
        let mut bytes = vec![0x22];
        bytes.extend_from_slice(&[0; 8]);
        crate::codec::write_var_int(&mut bytes, -1);
        assert!(matches!(
            c::MultiBlockChange::decode(&bytes),
            Err(Error::NegativeLength(-1))
        ));
        let mut bytes = vec![0x22];
        bytes.extend_from_slice(&[0; 8]);
        crate::codec::write_var_int(&mut bytes, 1);
        bytes.extend_from_slice(&[0, 0]);
        crate::codec::write_var_int(&mut bytes, 70_000);
        assert!(matches!(
            c::MultiBlockChange::decode(&bytes),
            Err(Error::InvalidBlockState(70_000))
        ));
        let mut bytes = vec![0x22];
        bytes.extend_from_slice(&[0; 8]);
        crate::codec::write_var_int(&mut bytes, 60_000);
        assert!(matches!(
            c::MultiBlockChange::decode(&bytes),
            Err(Error::UnexpectedEof)
        ));
    }

    #[test]
    fn bulk_limits() {
        let mut bytes = vec![0x26, 1];
        crate::codec::write_var_int(&mut bytes, i32::MAX);
        assert!(matches!(
            c::MapChunkBulk::decode(&bytes),
            Err(Error::TooManyEntries { .. })
        ));
        let mut bytes = vec![0x26, 1, 1];
        bytes.extend_from_slice(&[0, 0, 0, 0, 0, 0, 0, 0]);
        assert!(matches!(
            c::MapChunkBulk::decode(&bytes),
            Err(Error::UnexpectedEof)
        ));
    }

    #[test]
    fn chunk_data_declared_length_is_bounded() {
        let mut bytes = vec![0x21];
        bytes.extend_from_slice(&[0; 8]);
        bytes.extend_from_slice(&[1, 0, 1]);
        crate::codec::write_var_int(&mut bytes, i32::MAX);
        assert!(matches!(
            c::ChunkData::decode(&bytes),
            Err(Error::ArrayTooLong { .. })
        ));
    }

    #[test]
    fn unload_is_ground_up_with_empty_mask() {
        let unload = c::ChunkData {
            x: 1,
            z: 2,
            ground_up: true,
            mask: 0,
            data: Vec::new(),
        };
        assert!(unload.is_unload());
        assert_eq!(unload.pos(), ColumnPos { x: 1, z: 2 });
        round_trip(unload);
    }

    #[test]
    fn chunk_packets_decode_columns() {
        let mut column = Column::empty();
        let mut section = Section::empty();
        section.set(1, 2, 3, BlockState::new(57, 0));
        column.sections[5] = Some(section);
        let pos = ColumnPos { x: -3, z: 4 };

        let packet = c::ChunkData::from_column(pos, &column, true, true);
        round_trip(packet.clone());
        let decoded = packet.column(true).unwrap();
        assert_eq!(
            decoded.sections[5].as_ref().unwrap().get(1, 2, 3),
            BlockState::new(57, 0)
        );
        assert!(packet.column(false).is_err());

        let bulk = c::MapChunkBulk::from_columns(
            false,
            &[
                (pos, column.clone()),
                (ColumnPos { x: 0, z: 0 }, Column::empty()),
            ],
        )
        .unwrap();
        round_trip(bulk.clone());
        let columns = bulk.columns().unwrap();
        assert_eq!(columns.len(), 2);
        assert_eq!(columns[0].0, pos);
        assert!(columns[1].1.sections.iter().all(Option::is_none));

        let mut bad = bulk;
        bad.data.push(0);
        assert!(matches!(bad.columns(), Err(Error::TrailingBytes(1))));
    }

    #[test]
    fn unknown_ids_are_skipped() {
        let payload = [0x7f, 1, 2, 3];
        assert_eq!(
            ClientboundPacket::decode(&payload).unwrap(),
            ClientboundPacket::Unknown(0x7f)
        );
        assert_eq!(
            ClientboundPacket::decode(&c::KeepAlive { id: 9 }.encode().unwrap()).unwrap(),
            ClientboundPacket::KeepAlive(c::KeepAlive { id: 9 })
        );
        assert!(ClientboundPacket::decode(&[]).is_err());
    }

    #[test]
    fn known_packet_with_bad_body_errors() {
        assert!(ClientboundPacket::decode(&[0x01, 0, 0]).is_err());
    }

    #[test]
    fn relative_flags() {
        let base = Pose {
            x: 10.0,
            y: 64.0,
            z: -4.0,
            yaw: 90.0,
            pitch: 10.0,
        };
        let packet = |flags| c::PlayerPositionAndLook {
            x: 1.0,
            y: 2.0,
            z: 3.0,
            yaw: 4.0,
            pitch: 5.0,
            flags,
        };
        let absolute = base.apply(&packet(0));
        assert_eq!(
            absolute,
            Pose {
                x: 1.0,
                y: 2.0,
                z: 3.0,
                yaw: 4.0,
                pitch: 5.0
            }
        );
        let all = base.apply(&packet(0x1f));
        assert_eq!(
            all,
            Pose {
                x: 11.0,
                y: 66.0,
                z: -1.0,
                yaw: 94.0,
                pitch: 15.0
            }
        );
        let some = base.apply(&packet(c::REL_X | c::REL_PITCH));
        assert_eq!(
            some,
            Pose {
                x: 11.0,
                y: 2.0,
                z: 3.0,
                yaw: 4.0,
                pitch: 15.0
            }
        );
        let some = base.apply(&packet(c::REL_Y | c::REL_Z | c::REL_YAW));
        assert_eq!(
            some,
            Pose {
                x: 1.0,
                y: 66.0,
                z: -1.0,
                yaw: 94.0,
                pitch: 5.0
            }
        );
    }
}
