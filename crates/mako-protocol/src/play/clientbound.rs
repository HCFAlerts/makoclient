use std::io::Read;

use mako_world::{BlockState, Column, ColumnPos};

use crate::chunk::{self, MAX_COLUMN_DATA};
use crate::codec::{
    MAX_STRING_CHARS, Position, read_bool, read_byte_array, read_f32, read_f64, read_i8, read_i32,
    read_i64, read_position, read_remaining, read_string, read_u8, read_u16, read_var_int,
    write_bool, write_byte_array, write_f32, write_f64, write_i8, write_i32, write_i64,
    write_position, write_string, write_u8, write_u16, write_var_int,
};
use crate::error::{Error, Result};
use crate::frame::MAX_DECOMPRESSED_LEN;
use crate::packet::Packet;

pub const MAX_BULK_COLUMNS: usize = 1024;
pub const MAX_BLOCK_RECORDS: usize = 1 << 16;
pub const MAX_PLUGIN_DATA: usize = 1 << 20;
const MAX_CHANNEL_CHARS: usize = 20;
const MAX_LEVEL_TYPE_CHARS: usize = 16;

fn block_state_from_var_int(value: i32) -> Result<BlockState> {
    u16::try_from(value)
        .map(BlockState)
        .map_err(|_| Error::InvalidBlockState(value))
}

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
pub struct JoinGame {
    pub entity_id: i32,
    pub gamemode: u8,
    pub dimension: i8,
    pub difficulty: u8,
    pub max_players: u8,
    pub level_type: String,
    pub reduced_debug_info: bool,
}

impl Packet for JoinGame {
    const ID: i32 = 0x01;

    fn encode_body(&self, out: &mut Vec<u8>) -> Result<()> {
        write_i32(out, self.entity_id);
        write_u8(out, self.gamemode);
        write_i8(out, self.dimension);
        write_u8(out, self.difficulty);
        write_u8(out, self.max_players);
        write_string(out, &self.level_type, MAX_LEVEL_TYPE_CHARS)?;
        write_bool(out, self.reduced_debug_info);
        Ok(())
    }

    fn decode_body<R: Read>(r: &mut R) -> Result<Self> {
        Ok(Self {
            entity_id: read_i32(r)?,
            gamemode: read_u8(r)?,
            dimension: read_i8(r)?,
            difficulty: read_u8(r)?,
            max_players: read_u8(r)?,
            level_type: read_string(r, MAX_LEVEL_TYPE_CHARS)?,
            reduced_debug_info: read_bool(r)?,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChatMessage {
    pub json: String,
    pub position: i8,
}

impl Packet for ChatMessage {
    const ID: i32 = 0x02;

    fn encode_body(&self, out: &mut Vec<u8>) -> Result<()> {
        write_string(out, &self.json, MAX_STRING_CHARS)?;
        write_i8(out, self.position);
        Ok(())
    }

    fn decode_body<R: Read>(r: &mut R) -> Result<Self> {
        Ok(Self {
            json: read_string(r, MAX_STRING_CHARS)?,
            position: read_i8(r)?,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimeUpdate {
    pub world_age: i64,
    pub time_of_day: i64,
}

impl Packet for TimeUpdate {
    const ID: i32 = 0x03;

    fn encode_body(&self, out: &mut Vec<u8>) -> Result<()> {
        write_i64(out, self.world_age);
        write_i64(out, self.time_of_day);
        Ok(())
    }

    fn decode_body<R: Read>(r: &mut R) -> Result<Self> {
        Ok(Self {
            world_age: read_i64(r)?,
            time_of_day: read_i64(r)?,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SpawnPosition {
    pub position: Position,
}

impl Packet for SpawnPosition {
    const ID: i32 = 0x05;

    fn encode_body(&self, out: &mut Vec<u8>) -> Result<()> {
        write_position(out, self.position);
        Ok(())
    }

    fn decode_body<R: Read>(r: &mut R) -> Result<Self> {
        Ok(Self {
            position: read_position(r)?,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct UpdateHealth {
    pub health: f32,
    pub food: i32,
    pub saturation: f32,
}

impl Packet for UpdateHealth {
    const ID: i32 = 0x06;

    fn encode_body(&self, out: &mut Vec<u8>) -> Result<()> {
        write_f32(out, self.health);
        write_var_int(out, self.food);
        write_f32(out, self.saturation);
        Ok(())
    }

    fn decode_body<R: Read>(r: &mut R) -> Result<Self> {
        Ok(Self {
            health: read_f32(r)?,
            food: read_var_int(r)?,
            saturation: read_f32(r)?,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Respawn {
    pub dimension: i32,
    pub difficulty: u8,
    pub gamemode: u8,
    pub level_type: String,
}

impl Packet for Respawn {
    const ID: i32 = 0x07;

    fn encode_body(&self, out: &mut Vec<u8>) -> Result<()> {
        write_i32(out, self.dimension);
        write_u8(out, self.difficulty);
        write_u8(out, self.gamemode);
        write_string(out, &self.level_type, MAX_LEVEL_TYPE_CHARS)
    }

    fn decode_body<R: Read>(r: &mut R) -> Result<Self> {
        Ok(Self {
            dimension: read_i32(r)?,
            difficulty: read_u8(r)?,
            gamemode: read_u8(r)?,
            level_type: read_string(r, MAX_LEVEL_TYPE_CHARS)?,
        })
    }
}

pub const REL_X: u8 = 0x01;
pub const REL_Y: u8 = 0x02;
pub const REL_Z: u8 = 0x04;
pub const REL_YAW: u8 = 0x08;
pub const REL_PITCH: u8 = 0x10;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlayerPositionAndLook {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub yaw: f32,
    pub pitch: f32,
    pub flags: u8,
}

impl Packet for PlayerPositionAndLook {
    const ID: i32 = 0x08;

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
        Ok(Self {
            x: read_f64(r)?,
            y: read_f64(r)?,
            z: read_f64(r)?,
            yaw: read_f32(r)?,
            pitch: read_f32(r)?,
            flags: read_u8(r)?,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HeldItemChange {
    pub slot: i8,
}

impl Packet for HeldItemChange {
    const ID: i32 = 0x09;

    fn encode_body(&self, out: &mut Vec<u8>) -> Result<()> {
        write_i8(out, self.slot);
        Ok(())
    }

    fn decode_body<R: Read>(r: &mut R) -> Result<Self> {
        Ok(Self { slot: read_i8(r)? })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChunkData {
    pub x: i32,
    pub z: i32,
    pub ground_up: bool,
    pub mask: u16,
    pub data: Vec<u8>,
}

impl ChunkData {
    pub fn pos(&self) -> ColumnPos {
        ColumnPos {
            x: self.x,
            z: self.z,
        }
    }

    pub fn is_unload(&self) -> bool {
        self.ground_up && self.mask == 0
    }

    pub fn column(&self, sky_light: bool) -> Result<Column> {
        chunk::decode_column(&self.data, self.mask, self.ground_up, sky_light)
    }

    pub fn from_column(pos: ColumnPos, column: &Column, ground_up: bool, sky_light: bool) -> Self {
        let (mask, data) = chunk::encode_column(column, ground_up, sky_light);
        Self {
            x: pos.x,
            z: pos.z,
            ground_up,
            mask,
            data,
        }
    }
}

impl Packet for ChunkData {
    const ID: i32 = 0x21;

    fn encode_body(&self, out: &mut Vec<u8>) -> Result<()> {
        write_i32(out, self.x);
        write_i32(out, self.z);
        write_bool(out, self.ground_up);
        write_u16(out, self.mask);
        write_byte_array(out, &self.data, MAX_COLUMN_DATA)
    }

    fn decode_body<R: Read>(r: &mut R) -> Result<Self> {
        Ok(Self {
            x: read_i32(r)?,
            z: read_i32(r)?,
            ground_up: read_bool(r)?,
            mask: read_u16(r)?,
            data: read_byte_array(r, MAX_COLUMN_DATA)?,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BlockRecord {
    pub x: u8,
    pub y: u8,
    pub z: u8,
    pub state: BlockState,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MultiBlockChange {
    pub chunk_x: i32,
    pub chunk_z: i32,
    pub records: Vec<BlockRecord>,
}

impl Packet for MultiBlockChange {
    const ID: i32 = 0x22;

    fn encode_body(&self, out: &mut Vec<u8>) -> Result<()> {
        if self.records.len() > MAX_BLOCK_RECORDS {
            return Err(Error::TooManyEntries {
                len: self.records.len(),
                max: MAX_BLOCK_RECORDS,
            });
        }
        write_i32(out, self.chunk_x);
        write_i32(out, self.chunk_z);
        write_var_int(out, self.records.len() as i32);
        for record in &self.records {
            write_u8(out, (record.x & 15) << 4 | (record.z & 15));
            write_u8(out, record.y);
            write_var_int(out, i32::from(record.state.0));
        }
        Ok(())
    }

    fn decode_body<R: Read>(r: &mut R) -> Result<Self> {
        let chunk_x = read_i32(r)?;
        let chunk_z = read_i32(r)?;
        let count = read_var_int(r)?;
        let count = usize::try_from(count).map_err(|_| Error::NegativeLength(i64::from(count)))?;
        if count > MAX_BLOCK_RECORDS {
            return Err(Error::TooManyEntries {
                len: count,
                max: MAX_BLOCK_RECORDS,
            });
        }
        let mut records = Vec::with_capacity(count.min(256));
        for _ in 0..count {
            let horizontal = read_u8(r)?;
            let y = read_u8(r)?;
            let state = block_state_from_var_int(read_var_int(r)?)?;
            records.push(BlockRecord {
                x: horizontal >> 4,
                y,
                z: horizontal & 15,
                state,
            });
        }
        Ok(Self {
            chunk_x,
            chunk_z,
            records,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BlockChange {
    pub position: Position,
    pub state: BlockState,
}

impl Packet for BlockChange {
    const ID: i32 = 0x23;

    fn encode_body(&self, out: &mut Vec<u8>) -> Result<()> {
        write_position(out, self.position);
        write_var_int(out, i32::from(self.state.0));
        Ok(())
    }

    fn decode_body<R: Read>(r: &mut R) -> Result<Self> {
        Ok(Self {
            position: read_position(r)?,
            state: block_state_from_var_int(read_var_int(r)?)?,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BulkColumnMeta {
    pub x: i32,
    pub z: i32,
    pub mask: u16,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MapChunkBulk {
    pub sky_light: bool,
    pub metas: Vec<BulkColumnMeta>,
    pub data: Vec<u8>,
}

impl MapChunkBulk {
    pub fn columns(&self) -> Result<Vec<(ColumnPos, Column)>> {
        let mut cursor = &self.data[..];
        let mut columns = Vec::with_capacity(self.metas.len());
        for meta in &self.metas {
            let column = chunk::decode_column_from(&mut cursor, meta.mask, true, self.sky_light)?;
            columns.push((
                ColumnPos {
                    x: meta.x,
                    z: meta.z,
                },
                column,
            ));
        }
        if !cursor.is_empty() {
            return Err(Error::TrailingBytes(cursor.len()));
        }
        Ok(columns)
    }

    pub fn from_columns(sky_light: bool, columns: &[(ColumnPos, Column)]) -> Result<Self> {
        if columns.len() > MAX_BULK_COLUMNS {
            return Err(Error::TooManyEntries {
                len: columns.len(),
                max: MAX_BULK_COLUMNS,
            });
        }
        let mut metas = Vec::with_capacity(columns.len());
        let mut data = Vec::new();
        for (pos, column) in columns {
            let (mask, bytes) = chunk::encode_column(column, true, sky_light);
            metas.push(BulkColumnMeta {
                x: pos.x,
                z: pos.z,
                mask,
            });
            data.extend_from_slice(&bytes);
        }
        Ok(Self {
            sky_light,
            metas,
            data,
        })
    }
}

impl Packet for MapChunkBulk {
    const ID: i32 = 0x26;

    fn encode_body(&self, out: &mut Vec<u8>) -> Result<()> {
        if self.metas.len() > MAX_BULK_COLUMNS {
            return Err(Error::TooManyEntries {
                len: self.metas.len(),
                max: MAX_BULK_COLUMNS,
            });
        }
        write_bool(out, self.sky_light);
        write_var_int(out, self.metas.len() as i32);
        for meta in &self.metas {
            write_i32(out, meta.x);
            write_i32(out, meta.z);
            write_u16(out, meta.mask);
        }
        out.extend_from_slice(&self.data);
        Ok(())
    }

    fn decode_body<R: Read>(r: &mut R) -> Result<Self> {
        let sky_light = read_bool(r)?;
        let count = read_var_int(r)?;
        let count = usize::try_from(count).map_err(|_| Error::NegativeLength(i64::from(count)))?;
        if count > MAX_BULK_COLUMNS {
            return Err(Error::TooManyEntries {
                len: count,
                max: MAX_BULK_COLUMNS,
            });
        }
        let mut metas = Vec::with_capacity(count.min(64));
        for _ in 0..count {
            metas.push(BulkColumnMeta {
                x: read_i32(r)?,
                z: read_i32(r)?,
                mask: read_u16(r)?,
            });
        }
        let data = read_remaining(r, MAX_DECOMPRESSED_LEN)?;
        Ok(Self {
            sky_light,
            metas,
            data,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChangeGameState {
    pub reason: u8,
    pub value: f32,
}

impl Packet for ChangeGameState {
    const ID: i32 = 0x2b;

    fn encode_body(&self, out: &mut Vec<u8>) -> Result<()> {
        write_u8(out, self.reason);
        write_f32(out, self.value);
        Ok(())
    }

    fn decode_body<R: Read>(r: &mut R) -> Result<Self> {
        Ok(Self {
            reason: read_u8(r)?,
            value: read_f32(r)?,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginMessage {
    pub channel: String,
    pub data: Vec<u8>,
}

impl Packet for PluginMessage {
    const ID: i32 = 0x3f;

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

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Disconnect {
    pub reason: String,
}

impl Packet for Disconnect {
    const ID: i32 = 0x40;

    fn encode_body(&self, out: &mut Vec<u8>) -> Result<()> {
        write_string(out, &self.reason, MAX_STRING_CHARS)
    }

    fn decode_body<R: Read>(r: &mut R) -> Result<Self> {
        Ok(Self {
            reason: read_string(r, MAX_STRING_CHARS)?,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SetCompression {
    pub threshold: i32,
}

impl Packet for SetCompression {
    const ID: i32 = 0x46;

    fn encode_body(&self, out: &mut Vec<u8>) -> Result<()> {
        write_var_int(out, self.threshold);
        Ok(())
    }

    fn decode_body<R: Read>(r: &mut R) -> Result<Self> {
        Ok(Self {
            threshold: read_var_int(r)?,
        })
    }
}
