use std::io::Read;

use crate::codec::{
    Position, read_position, read_string, read_u8, read_var_int, write_position, write_string,
    write_u8, write_var_int,
};
use crate::error::Result;
use crate::nbt::{self, Nbt};
use crate::packet::Packet;

pub const MAX_SIGN_LINE_CHARS: usize = crate::codec::MAX_STRING_CHARS;

#[derive(Debug, Clone, PartialEq)]
pub struct UpdateBlockEntity {
    pub position: Position,
    pub action: u8,
    pub data: Option<Nbt>,
}

impl Packet for UpdateBlockEntity {
    const ID: i32 = 0x35;

    fn encode_body(&self, out: &mut Vec<u8>) -> Result<()> {
        write_position(out, self.position);
        write_u8(out, self.action);
        nbt::write_root(out, self.data.as_ref());
        Ok(())
    }

    fn decode_body<R: Read>(r: &mut R) -> Result<Self> {
        Ok(Self {
            position: read_position(r)?,
            action: read_u8(r)?,
            data: nbt::read_root(r)?,
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct UpdateSign {
    pub position: Position,
    pub lines: [String; 4],
}

impl Packet for UpdateSign {
    const ID: i32 = 0x33;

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
pub struct BlockAction {
    pub position: Position,
    pub byte1: u8,
    pub byte2: u8,
    pub block: i32,
}

impl Packet for BlockAction {
    const ID: i32 = 0x24;

    fn encode_body(&self, out: &mut Vec<u8>) -> Result<()> {
        write_position(out, self.position);
        write_u8(out, self.byte1);
        write_u8(out, self.byte2);
        write_var_int(out, self.block);
        Ok(())
    }

    fn decode_body<R: Read>(r: &mut R) -> Result<Self> {
        Ok(Self {
            position: read_position(r)?,
            byte1: read_u8(r)?,
            byte2: read_u8(r)?,
            block: read_var_int(r)?,
        })
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::error::Error;

    const AT: Position = Position {
        x: -3,
        y: 70,
        z: 12,
    };

    #[test]
    fn block_entity_round_trips() {
        let packet = UpdateBlockEntity {
            position: AT,
            action: 3,
            data: Some(Nbt::Compound(vec![
                ("SkullType".into(), Nbt::Byte(1)),
                ("Rot".into(), Nbt::Byte(4)),
            ])),
        };
        assert_eq!(
            UpdateBlockEntity::decode(&packet.encode().unwrap()).unwrap(),
            packet
        );
        let empty = UpdateBlockEntity {
            position: AT,
            action: 1,
            data: None,
        };
        assert_eq!(
            UpdateBlockEntity::decode(&empty.encode().unwrap()).unwrap(),
            empty
        );
    }

    #[test]
    fn sign_round_trips_and_rejects_long_lines() {
        let packet = UpdateSign {
            position: AT,
            lines: [
                "\"Hello\"".into(),
                "{\"text\":\"x\"}".into(),
                String::new(),
                "\"end\"".into(),
            ],
        };
        assert_eq!(
            UpdateSign::decode(&packet.encode().unwrap()).unwrap(),
            packet
        );
        let long = UpdateSign {
            position: AT,
            lines: std::array::from_fn(|_| "a".repeat(MAX_SIGN_LINE_CHARS + 1)),
        };
        assert!(long.encode().is_err());
        let mut bytes = packet.encode().unwrap();
        bytes.truncate(bytes.len() - 2);
        assert!(matches!(
            UpdateSign::decode(&bytes),
            Err(Error::UnexpectedEof | Error::Io(_))
        ));
    }

    #[test]
    fn block_action_round_trips() {
        let packet = BlockAction {
            position: AT,
            byte1: 1,
            byte2: 2,
            block: 54,
        };
        assert_eq!(
            BlockAction::decode(&packet.encode().unwrap()).unwrap(),
            packet
        );
        assert!(BlockAction::decode(&[0x24, 0, 0, 0, 0, 0, 0, 0, 0, 1]).is_err());
    }
}
