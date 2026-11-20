use std::io::Read;

use crate::codec::{
    MAX_STRING_CHARS, Position, read_bool, read_f32, read_f64, read_i8, read_i16, read_position,
    read_remaining, read_string, read_u8, read_uuid, read_var_int, write_bool, write_f32,
    write_f64, write_i8, write_i16, write_position, write_string, write_u8, write_uuid,
    write_var_int,
};
use crate::error::{Error, Result};
use crate::packet::Packet;
use crate::slot::{read_slot, write_slot};
use mako_world::ItemStack;

pub const MAX_CHAT_CHARS: usize = 100;
pub const MAX_PLUGIN_DATA: usize = 32767;
const MAX_CHANNEL_CHARS: usize = 20;
// The vanilla 1.8.9 server rejects locales longer than 7 UTF-16 units.
pub(crate) const MAX_LOCALE_CHARS: usize = 7;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeepAlive {
    pub id: i32,
}

impl Packet for KeepAlive {
    const ID: i32 = 0x00;

    fn encode_body(&self, out: &mut Vec<u8>) -> Result<()> {
        write_var_int(out, self.id);
        Ok(())
    }

    fn decode_body<R: Read>(r: &mut R) -> Result<Self> {
        Ok(Self {
            id: read_var_int(r)?,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chat {
    pub message: String,
}

impl Packet for Chat {
    const ID: i32 = 0x01;

    fn encode_body(&self, out: &mut Vec<u8>) -> Result<()> {
        write_string(out, &self.message, MAX_CHAT_CHARS)
    }

    fn decode_body<R: Read>(r: &mut R) -> Result<Self> {
        Ok(Self {
            message: read_string(r, MAX_CHAT_CHARS)?,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum UseAction {
    Interact,
    Attack,
    InteractAt { x: f32, y: f32, z: f32 },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct UseEntity {
    pub target: i32,
    pub action: UseAction,
}

impl Packet for UseEntity {
    const ID: i32 = 0x02;

    fn encode_body(&self, out: &mut Vec<u8>) -> Result<()> {
        write_var_int(out, self.target);
        match self.action {
            UseAction::Interact => write_var_int(out, 0),
            UseAction::Attack => write_var_int(out, 1),
            UseAction::InteractAt { x, y, z } => {
                write_var_int(out, 2);
                write_f32(out, x);
                write_f32(out, y);
                write_f32(out, z);
            }
        }
        Ok(())
    }

    fn decode_body<R: Read>(r: &mut R) -> Result<Self> {
        let target = read_var_int(r)?;
        let action = match read_var_int(r)? {
            0 => UseAction::Interact,
            1 => UseAction::Attack,
            2 => UseAction::InteractAt {
                x: read_f32(r)?,
                y: read_f32(r)?,
                z: read_f32(r)?,
            },
            other => return Err(Error::InvalidUseAction(other)),
        };
        Ok(Self { target, action })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Player {
    pub on_ground: bool,
}

impl Packet for Player {
    const ID: i32 = 0x03;

    fn encode_body(&self, out: &mut Vec<u8>) -> Result<()> {
        write_bool(out, self.on_ground);
        Ok(())
    }

    fn decode_body<R: Read>(r: &mut R) -> Result<Self> {
        Ok(Self {
            on_ground: read_bool(r)?,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlayerPosition {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub on_ground: bool,
}

impl Packet for PlayerPosition {
    const ID: i32 = 0x04;

    fn encode_body(&self, out: &mut Vec<u8>) -> Result<()> {
        write_f64(out, self.x);
        write_f64(out, self.y);
        write_f64(out, self.z);
        write_bool(out, self.on_ground);
        Ok(())
    }

    fn decode_body<R: Read>(r: &mut R) -> Result<Self> {
        Ok(Self {
            x: read_f64(r)?,
            y: read_f64(r)?,
            z: read_f64(r)?,
            on_ground: read_bool(r)?,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlayerLook {
    pub yaw: f32,
    pub pitch: f32,
    pub on_ground: bool,
}

impl Packet for PlayerLook {
    const ID: i32 = 0x05;

    fn encode_body(&self, out: &mut Vec<u8>) -> Result<()> {
        write_f32(out, self.yaw);
        write_f32(out, self.pitch);
        write_bool(out, self.on_ground);
        Ok(())
    }

    fn decode_body<R: Read>(r: &mut R) -> Result<Self> {
        Ok(Self {
            yaw: read_f32(r)?,
            pitch: read_f32(r)?,
            on_ground: read_bool(r)?,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlayerPositionAndLook {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub yaw: f32,
    pub pitch: f32,
    pub on_ground: bool,
}

impl Packet for PlayerPositionAndLook {
    const ID: i32 = 0x06;

    fn encode_body(&self, out: &mut Vec<u8>) -> Result<()> {
        write_f64(out, self.x);
        write_f64(out, self.y);
        write_f64(out, self.z);
        write_f32(out, self.yaw);
        write_f32(out, self.pitch);
        write_bool(out, self.on_ground);
        Ok(())
    }

    fn decode_body<R: Read>(r: &mut R) -> Result<Self> {
        Ok(Self {
            x: read_f64(r)?,
            y: read_f64(r)?,
            z: read_f64(r)?,
            yaw: read_f32(r)?,
            pitch: read_f32(r)?,
            on_ground: read_bool(r)?,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HeldItemChange {
    pub slot: i16,
}

impl Packet for HeldItemChange {
    const ID: i32 = 0x09;

    fn encode_body(&self, out: &mut Vec<u8>) -> Result<()> {
        write_i16(out, self.slot);
        Ok(())
    }

    fn decode_body<R: Read>(r: &mut R) -> Result<Self> {
        Ok(Self { slot: read_i16(r)? })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DigStatus {
    Start = 0,
    Abort = 1,
    Finish = 2,
    DropStack = 3,
    DropItem = 4,
    ReleaseUse = 5,
}

impl DigStatus {
    fn from_id(id: u8) -> Result<Self> {
        Ok(match id {
            0 => Self::Start,
            1 => Self::Abort,
            2 => Self::Finish,
            3 => Self::DropStack,
            4 => Self::DropItem,
            5 => Self::ReleaseUse,
            other => return Err(Error::InvalidDigStatus(other)),
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlayerDigging {
    pub status: DigStatus,
    pub position: Position,
    pub face: u8,
}

impl Packet for PlayerDigging {
    const ID: i32 = 0x07;

    fn encode_body(&self, out: &mut Vec<u8>) -> Result<()> {
        write_u8(out, self.status as u8);
        write_position(out, self.position);
        write_u8(out, self.face);
        Ok(())
    }

    fn decode_body<R: Read>(r: &mut R) -> Result<Self> {
        Ok(Self {
            status: DigStatus::from_id(read_u8(r)?)?,
            position: read_position(r)?,
            face: read_u8(r)?,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerBlockPlacement {
    pub position: Position,
    pub face: u8,
    pub item: Option<ItemStack>,
    pub cursor: [u8; 3],
}

impl PlayerBlockPlacement {
    pub const AIR: Position = Position {
        x: -1,
        y: -1,
        z: -1,
    };
    pub const AIR_FACE: u8 = 255;

    pub fn in_air(item: Option<ItemStack>) -> Self {
        Self {
            position: Self::AIR,
            face: Self::AIR_FACE,
            item,
            cursor: [0; 3],
        }
    }
}

impl Packet for PlayerBlockPlacement {
    const ID: i32 = 0x08;

    fn encode_body(&self, out: &mut Vec<u8>) -> Result<()> {
        write_position(out, self.position);
        write_u8(out, self.face);
        write_slot(out, self.item.as_ref());
        out.extend_from_slice(&self.cursor);
        Ok(())
    }

    fn decode_body<R: Read>(r: &mut R) -> Result<Self> {
        Ok(Self {
            position: read_position(r)?,
            face: read_u8(r)?,
            item: read_slot(r)?,
            cursor: [read_u8(r)?, read_u8(r)?, read_u8(r)?],
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Animation;

impl Packet for Animation {
    const ID: i32 = 0x0a;

    fn encode_body(&self, _out: &mut Vec<u8>) -> Result<()> {
        Ok(())
    }

    fn decode_body<R: Read>(_r: &mut R) -> Result<Self> {
        Ok(Self)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ConfirmTransaction {
    pub window_id: i8,
    pub action: i16,
    pub accepted: bool,
}

impl Packet for ConfirmTransaction {
    const ID: i32 = 0x0f;

    fn encode_body(&self, out: &mut Vec<u8>) -> Result<()> {
        write_i8(out, self.window_id);
        write_i16(out, self.action);
        write_bool(out, self.accepted);
        Ok(())
    }

    fn decode_body<R: Read>(r: &mut R) -> Result<Self> {
        Ok(Self {
            window_id: read_i8(r)?,
            action: read_i16(r)?,
            accepted: read_bool(r)?,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntityActionKind {
    StartSneaking = 0,
    StopSneaking = 1,
    LeaveBed = 2,
    StartSprinting = 3,
    StopSprinting = 4,
    HorseJump = 5,
    OpenInventory = 6,
}

impl EntityActionKind {
    fn from_id(id: i32) -> Result<Self> {
        Ok(match id {
            0 => Self::StartSneaking,
            1 => Self::StopSneaking,
            2 => Self::LeaveBed,
            3 => Self::StartSprinting,
            4 => Self::StopSprinting,
            5 => Self::HorseJump,
            6 => Self::OpenInventory,
            other => return Err(Error::InvalidEntityAction(other)),
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EntityAction {
    pub entity_id: i32,
    pub action: EntityActionKind,
    pub jump_boost: i32,
}

impl Packet for EntityAction {
    const ID: i32 = 0x0b;

    fn encode_body(&self, out: &mut Vec<u8>) -> Result<()> {
        write_var_int(out, self.entity_id);
        write_var_int(out, self.action as i32);
        write_var_int(out, self.jump_boost);
        Ok(())
    }

    fn decode_body<R: Read>(r: &mut R) -> Result<Self> {
        Ok(Self {
            entity_id: read_var_int(r)?,
            action: EntityActionKind::from_id(read_var_int(r)?)?,
            jump_boost: read_var_int(r)?,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TabComplete {
    pub text: String,
    pub looked_at_block: Option<Position>,
}

impl Packet for TabComplete {
    const ID: i32 = 0x14;

    fn encode_body(&self, out: &mut Vec<u8>) -> Result<()> {
        write_string(out, &self.text, MAX_STRING_CHARS)?;
        write_bool(out, self.looked_at_block.is_some());
        if let Some(position) = self.looked_at_block {
            write_position(out, position);
        }
        Ok(())
    }

    fn decode_body<R: Read>(r: &mut R) -> Result<Self> {
        let text = read_string(r, MAX_STRING_CHARS)?;
        let looked_at_block = if read_bool(r)? {
            Some(read_position(r)?)
        } else {
            None
        };
        Ok(Self {
            text,
            looked_at_block,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClientSettings {
    pub locale: String,
    pub view_distance: i8,
    pub chat_mode: i8,
    pub chat_colors: bool,
    pub skin_parts: u8,
}

impl Packet for ClientSettings {
    const ID: i32 = 0x15;

    fn encode_body(&self, out: &mut Vec<u8>) -> Result<()> {
        write_string(out, &self.locale, MAX_LOCALE_CHARS)?;
        write_i8(out, self.view_distance);
        write_i8(out, self.chat_mode);
        write_bool(out, self.chat_colors);
        write_u8(out, self.skin_parts);
        Ok(())
    }

    fn decode_body<R: Read>(r: &mut R) -> Result<Self> {
        Ok(Self {
            locale: read_string(r, MAX_LOCALE_CHARS)?,
            view_distance: read_i8(r)?,
            chat_mode: read_i8(r)?,
            chat_colors: read_bool(r)?,
            skin_parts: read_u8(r)?,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClientStatus {
    pub action: i32,
}

impl ClientStatus {
    pub const PERFORM_RESPAWN: i32 = 0;
    pub const REQUEST_STATS: i32 = 1;
}

impl Packet for ClientStatus {
    const ID: i32 = 0x16;

    fn encode_body(&self, out: &mut Vec<u8>) -> Result<()> {
        write_var_int(out, self.action);
        Ok(())
    }

    fn decode_body<R: Read>(r: &mut R) -> Result<Self> {
        Ok(Self {
            action: read_var_int(r)?,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlayerAbilities {
    pub flags: u8,
    pub fly_speed: f32,
    pub walk_speed: f32,
}

impl Packet for PlayerAbilities {
    const ID: i32 = 0x13;

    fn encode_body(&self, out: &mut Vec<u8>) -> Result<()> {
        write_u8(out, self.flags);
        write_f32(out, self.fly_speed);
        write_f32(out, self.walk_speed);
        Ok(())
    }

    fn decode_body<R: Read>(r: &mut R) -> Result<Self> {
        Ok(Self {
            flags: read_u8(r)?,
            fly_speed: read_f32(r)?,
            walk_speed: read_f32(r)?,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginMessage {
    pub channel: String,
    pub data: Vec<u8>,
}

impl Packet for PluginMessage {
    const ID: i32 = 0x17;

    fn encode_body(&self, out: &mut Vec<u8>) -> Result<()> {
        write_string(out, &self.channel, MAX_CHANNEL_CHARS)?;
        if self.data.len() > MAX_PLUGIN_DATA {
            return Err(Error::ArrayTooLong {
                len: self.data.len(),
                max: MAX_PLUGIN_DATA,
            });
        }
        out.extend_from_slice(&self.data);
        Ok(())
    }

    fn decode_body<R: Read>(r: &mut R) -> Result<Self> {
        Ok(Self {
            channel: read_string(r, MAX_CHANNEL_CHARS)?,
            data: read_remaining(r, MAX_PLUGIN_DATA)?,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum ResourcePackResult {
    SuccessfullyLoaded = 0,
    Declined = 1,
    FailedDownload = 2,
    Accepted = 3,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResourcePackStatus {
    pub hash: String,
    pub status: ResourcePackResult,
}

impl Packet for ResourcePackStatus {
    const ID: i32 = 0x19;

    fn decode_body<R: Read>(r: &mut R) -> Result<Self> {
        let hash = read_string(r, 40)?;
        let status = match read_var_int(r)? {
            0 => ResourcePackResult::SuccessfullyLoaded,
            1 => ResourcePackResult::Declined,
            2 => ResourcePackResult::FailedDownload,
            3 => ResourcePackResult::Accepted,
            value => {
                return Err(Error::InvalidAction {
                    what: "resource pack status",
                    value,
                });
            }
        };
        Ok(Self { hash, status })
    }

    fn encode_body(&self, out: &mut Vec<u8>) -> Result<()> {
        write_string(out, &self.hash, 40)?;
        write_var_int(out, self.status as i32);
        Ok(())
    }
}

pub const STEER_JUMP: u8 = 0x01;
pub const STEER_UNMOUNT: u8 = 0x02;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SteerVehicle {
    pub sideways: f32,
    pub forward: f32,
    pub flags: u8,
}

impl Packet for SteerVehicle {
    const ID: i32 = 0x0c;

    fn encode_body(&self, out: &mut Vec<u8>) -> Result<()> {
        write_f32(out, self.sideways);
        write_f32(out, self.forward);
        write_u8(out, self.flags);
        Ok(())
    }

    fn decode_body<R: Read>(r: &mut R) -> Result<Self> {
        Ok(Self {
            sideways: read_f32(r)?,
            forward: read_f32(r)?,
            flags: read_u8(r)?,
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CreativeInventoryAction {
    pub slot: i16,
    pub item: Option<ItemStack>,
}

impl Packet for CreativeInventoryAction {
    const ID: i32 = 0x10;

    fn encode_body(&self, out: &mut Vec<u8>) -> Result<()> {
        write_i16(out, self.slot);
        write_slot(out, self.item.as_ref());
        Ok(())
    }

    fn decode_body<R: Read>(r: &mut R) -> Result<Self> {
        Ok(Self {
            slot: read_i16(r)?,
            item: read_slot(r)?,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EnchantItem {
    pub window_id: u8,
    pub enchantment: u8,
}

impl Packet for EnchantItem {
    const ID: i32 = 0x11;

    fn encode_body(&self, out: &mut Vec<u8>) -> Result<()> {
        write_u8(out, self.window_id);
        write_u8(out, self.enchantment);
        Ok(())
    }

    fn decode_body<R: Read>(r: &mut R) -> Result<Self> {
        Ok(Self {
            window_id: read_u8(r)?,
            enchantment: read_u8(r)?,
        })
    }
}

pub const MAX_SIGN_LINE_CHARS: usize = 384;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdateSign {
    pub position: Position,
    pub lines: [String; 4],
}

impl Packet for UpdateSign {
    const ID: i32 = 0x12;

    fn encode_body(&self, out: &mut Vec<u8>) -> Result<()> {
        write_position(out, self.position);
        for line in &self.lines {
            write_string(out, line, MAX_SIGN_LINE_CHARS)?;
        }
        Ok(())
    }

    fn decode_body<R: Read>(r: &mut R) -> Result<Self> {
        let position = read_position(r)?;
        let lines = [
            read_string(r, MAX_SIGN_LINE_CHARS)?,
            read_string(r, MAX_SIGN_LINE_CHARS)?,
            read_string(r, MAX_SIGN_LINE_CHARS)?,
            read_string(r, MAX_SIGN_LINE_CHARS)?,
        ];
        Ok(Self { position, lines })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Spectate {
    pub target: u128,
}

impl Packet for Spectate {
    const ID: i32 = 0x18;

    fn encode_body(&self, out: &mut Vec<u8>) -> Result<()> {
        write_uuid(out, self.target);
        Ok(())
    }

    fn decode_body<R: Read>(r: &mut R) -> Result<Self> {
        Ok(Self {
            target: read_uuid(r)?,
        })
    }
}
