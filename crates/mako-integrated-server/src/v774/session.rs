use mako_protocol::Error as ProtocolError;
use mako_protocol::codec::{read_string, write_string};
use mako_protocol::packet::{Handshake, NextState, Packet, packet_id};
use mako_protocol::v774::PROTOCOL;
use mako_protocol::v774::configuration::KnownPack;
use mako_protocol::v774::configuration::clientbound as cfg_cb;
use mako_protocol::v774::configuration::serverbound as cfg_sb;
use mako_protocol::v774::login::{LoginAcknowledged, LoginStart, LoginSuccess};
use mako_world_v774::Dimension;
use thiserror::Error;

use super::registries;

const BRAND_CHANNEL: &str = "minecraft:brand";
const MAX_BRAND_CHARS: usize = 256;
const FEATURE_VANILLA: &str = "minecraft:vanilla";
const CORE_PACK_NAMESPACE: &str = "minecraft";
const CORE_PACK_ID: &str = "core";
const GAME_VERSION: &str = "1.21.11";

#[derive(Debug, Error)]
pub enum SessionError {
    #[error("protocol error: {0}")]
    Protocol(#[from] ProtocolError),
    #[error("client protocol {0} is not 774")]
    UnsupportedProtocol(i32),
    #[error("status requests are not supported")]
    StatusUnsupported,
    #[error("unexpected packet {id:#04x} in {phase}")]
    Unexpected { id: i32, phase: &'static str },
    #[error("the connection is closed")]
    Closed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServerConfig {
    pub brand: String,
    pub dimension: Dimension,
}

impl Default for ServerConfig {
    fn default() -> Self {
        Self {
            brand: "mako".into(),
            dimension: Dimension::OVERWORLD,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Handshake,
    Login,
    AwaitLoginAcknowledged,
    Configuration,
    Play,
    Closed,
}

impl Phase {
    fn name(self) -> &'static str {
        match self {
            Phase::Handshake => "handshake",
            Phase::Login => "login",
            Phase::AwaitLoginAcknowledged => "login (waiting for acknowledgement)",
            Phase::Configuration => "configuration",
            Phase::Play => "play",
            Phase::Closed => "closed",
        }
    }
}

#[derive(Debug, Default)]
pub struct Output {
    pub own: Vec<Vec<u8>>,
    pub broadcast: Vec<Vec<u8>>,
}

impl Output {
    pub fn send<P: Packet>(&mut self, packet: &P) -> Result<(), SessionError> {
        self.own.push(packet.encode()?);
        Ok(())
    }

    pub fn send_all<P: Packet>(&mut self, packet: &P) -> Result<(), SessionError> {
        self.broadcast.push(packet.encode()?);
        Ok(())
    }
}

#[derive(Debug)]
pub struct Session {
    config: ServerConfig,
    phase: Phase,
    uuid: u128,
    name: String,
    client_view_distance: i8,
    client_brand: Option<String>,
}

impl Session {
    pub fn new(config: ServerConfig) -> Self {
        Self {
            config,
            phase: Phase::Handshake,
            uuid: 0,
            name: String::new(),
            client_view_distance: 8,
            client_brand: None,
        }
    }

    pub fn phase(&self) -> Phase {
        self.phase
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn uuid(&self) -> u128 {
        self.uuid
    }

    pub fn client_brand(&self) -> Option<&str> {
        self.client_brand.as_deref()
    }

    fn unexpected(&self, id: i32) -> SessionError {
        SessionError::Unexpected {
            id,
            phase: self.phase.name(),
        }
    }

    pub fn handle(&mut self, payload: &[u8], out: &mut Output) -> Result<(), SessionError> {
        let id = packet_id(payload)?;
        match self.phase {
            Phase::Handshake => self.handshake(id, payload),
            Phase::Login => self.login(id, payload, out),
            Phase::AwaitLoginAcknowledged => self.login_acknowledged(id, payload, out),
            Phase::Configuration => self.configuration(id, payload, out),
            Phase::Play => Ok(()),
            Phase::Closed => Err(SessionError::Closed),
        }
    }

    fn handshake(&mut self, id: i32, payload: &[u8]) -> Result<(), SessionError> {
        if id != Handshake::ID {
            return Err(self.unexpected(id));
        }
        let handshake = Handshake::decode(payload)?;
        if handshake.protocol_version != PROTOCOL {
            return Err(SessionError::UnsupportedProtocol(
                handshake.protocol_version,
            ));
        }
        match handshake.next_state {
            NextState::Login => {
                self.phase = Phase::Login;
                Ok(())
            }
            NextState::Status => Err(SessionError::StatusUnsupported),
        }
    }

    fn login(&mut self, id: i32, payload: &[u8], out: &mut Output) -> Result<(), SessionError> {
        if id != LoginStart::ID {
            return Err(self.unexpected(id));
        }
        let start = LoginStart::decode(payload)?;
        out.send(&LoginSuccess {
            uuid: start.uuid,
            name: start.name.clone(),
            properties: Vec::new(),
        })?;
        self.uuid = start.uuid;
        self.name = start.name;
        self.phase = Phase::AwaitLoginAcknowledged;
        Ok(())
    }

    fn login_acknowledged(
        &mut self,
        id: i32,
        payload: &[u8],
        out: &mut Output,
    ) -> Result<(), SessionError> {
        if id != LoginAcknowledged::ID {
            return Err(self.unexpected(id));
        }
        LoginAcknowledged::decode(payload)?;
        self.phase = Phase::Configuration;
        let mut brand = Vec::new();
        write_string(&mut brand, &self.config.brand, MAX_BRAND_CHARS)?;
        out.send(&cfg_cb::PluginMessage {
            channel: BRAND_CHANNEL.into(),
            data: brand,
        })?;
        out.send(&cfg_cb::FeatureFlags {
            features: vec![FEATURE_VANILLA.into()],
        })?;
        out.send(&cfg_cb::KnownPacks {
            packs: vec![KnownPack {
                namespace: CORE_PACK_NAMESPACE.into(),
                id: CORE_PACK_ID.into(),
                version: GAME_VERSION.into(),
            }],
        })
    }

    fn configuration(
        &mut self,
        id: i32,
        payload: &[u8],
        out: &mut Output,
    ) -> Result<(), SessionError> {
        match id {
            cfg_sb::ClientInformation::ID => {
                let info = cfg_sb::ClientInformation::decode(payload)?;
                self.client_view_distance = info.view_distance;
                Ok(())
            }
            cfg_sb::PluginMessage::ID => {
                let message = cfg_sb::PluginMessage::decode(payload)?;
                if message.channel == BRAND_CHANNEL {
                    let mut data = message.data.as_slice();
                    self.client_brand = read_string(&mut data, MAX_BRAND_CHARS).ok();
                }
                Ok(())
            }
            cfg_sb::KnownPacks::ID => {
                cfg_sb::KnownPacks::decode(payload)?;
                for registry in registries::registries(self.config.dimension) {
                    out.send(&cfg_cb::RegistryData { registry })?;
                }
                out.send(&cfg_cb::UpdateTags {
                    registries: registries::tags(),
                })?;
                out.send(&cfg_cb::FinishConfiguration)
            }
            cfg_sb::AcknowledgeFinishConfiguration::ID => {
                cfg_sb::AcknowledgeFinishConfiguration::decode(payload)?;
                self.phase = Phase::Play;
                Ok(())
            }
            cfg_sb::KeepAlive::ID | cfg_sb::Pong::ID | cfg_sb::ResourcePackResponse::ID => Ok(()),
            _ => Err(self.unexpected(id)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mako_protocol::v774::login::LoginStart;

    const UUID: u128 = 0x1111_2222_3333_4444_5555_6666_7777_8888;

    fn handshake(protocol: i32, next: NextState) -> Vec<u8> {
        Handshake {
            protocol_version: protocol,
            server_address: "localhost".into(),
            server_port: 25565,
            next_state: next,
        }
        .encode()
        .unwrap()
    }

    fn start(session: &mut Session, out: &mut Output) {
        session
            .handle(&handshake(774, NextState::Login), out)
            .unwrap();
        session
            .handle(
                &LoginStart {
                    name: "Tester".into(),
                    uuid: UUID,
                }
                .encode()
                .unwrap(),
                out,
            )
            .unwrap();
    }

    #[test]
    fn rejects_other_protocols() {
        let mut session = Session::new(ServerConfig::default());
        let err = session
            .handle(&handshake(47, NextState::Login), &mut Output::default())
            .unwrap_err();
        assert!(matches!(err, SessionError::UnsupportedProtocol(47)));
    }

    #[test]
    fn status_is_refused() {
        let mut session = Session::new(ServerConfig::default());
        let err = session
            .handle(&handshake(774, NextState::Status), &mut Output::default())
            .unwrap_err();
        assert!(matches!(err, SessionError::StatusUnsupported));
    }

    #[test]
    fn login_answers_with_success() {
        let mut session = Session::new(ServerConfig::default());
        let mut out = Output::default();
        start(&mut session, &mut out);
        assert_eq!(out.own.len(), 1);
        let success = LoginSuccess::decode(&out.own[0]).unwrap();
        assert_eq!(success.uuid, UUID);
        assert_eq!(success.name, "Tester");
        assert_eq!(session.phase(), Phase::AwaitLoginAcknowledged);
    }

    #[test]
    fn packets_out_of_order_are_errors() {
        let mut session = Session::new(ServerConfig::default());
        let err = session
            .handle(&LoginAcknowledged.encode().unwrap(), &mut Output::default())
            .unwrap_err();
        assert!(matches!(err, SessionError::Unexpected { .. }));
    }

    #[test]
    fn configuration_runs_in_order() {
        let mut session = Session::new(ServerConfig::default());
        let mut out = Output::default();
        start(&mut session, &mut out);
        out.own.clear();
        session
            .handle(&LoginAcknowledged.encode().unwrap(), &mut out)
            .unwrap();
        assert_eq!(session.phase(), Phase::Configuration);
        let ids: Vec<i32> = out.own.iter().map(|p| packet_id(p).unwrap()).collect();
        assert_eq!(
            ids,
            [
                cfg_cb::PluginMessage::ID,
                cfg_cb::FeatureFlags::ID,
                cfg_cb::KnownPacks::ID
            ]
        );

        let mut brand = Vec::new();
        write_string(&mut brand, "mako", 256).unwrap();
        session
            .handle(
                &cfg_sb::PluginMessage {
                    channel: BRAND_CHANNEL.into(),
                    data: brand,
                }
                .encode()
                .unwrap(),
                &mut Output::default(),
            )
            .unwrap();
        session
            .handle(
                &cfg_sb::ClientInformation::default().encode().unwrap(),
                &mut Output::default(),
            )
            .unwrap();
        assert_eq!(session.client_brand(), Some("mako"));

        let mut out = Output::default();
        session
            .handle(
                &cfg_sb::KnownPacks { packs: Vec::new() }.encode().unwrap(),
                &mut out,
            )
            .unwrap();
        let ids: Vec<i32> = out.own.iter().map(|p| packet_id(p).unwrap()).collect();
        assert_eq!(
            ids,
            [
                cfg_cb::RegistryData::ID,
                cfg_cb::RegistryData::ID,
                cfg_cb::UpdateTags::ID,
                cfg_cb::FinishConfiguration::ID
            ]
        );
        let dimension = cfg_cb::RegistryData::decode(&out.own[0]).unwrap();
        assert_eq!(dimension.registry.id, registries::REGISTRY_DIMENSION_TYPE);

        session
            .handle(
                &cfg_sb::AcknowledgeFinishConfiguration.encode().unwrap(),
                &mut Output::default(),
            )
            .unwrap();
        assert_eq!(session.phase(), Phase::Play);
    }
}
