use std::io::Read;

use crate::codec::{
    Position, read_bool, read_f32, read_i32, read_position, read_string, read_u8, write_bool,
    write_f32, write_i32, write_position, write_string, write_u8,
};

use crate::error::Result;
use crate::packet::Packet;

pub const MAX_SOUND_NAME_CHARS: usize = 256;

#[derive(Debug, Clone, PartialEq)]
pub struct SoundEffect {
    pub name: String,
    pub x: i32,
    pub y: i32,
    pub z: i32,
    pub volume: f32,
    pub pitch: u8,
}

impl SoundEffect {
    pub fn position(&self) -> [f64; 3] {
        [
            f64::from(self.x) / 8.0,
            f64::from(self.y) / 8.0,
            f64::from(self.z) / 8.0,
        ]
    }

    pub fn pitch_factor(&self) -> f32 {
        f32::from(self.pitch) / 63.0
    }
}

impl Packet for SoundEffect {
    const ID: i32 = 0x29;

    fn encode_body(&self, out: &mut Vec<u8>) -> Result<()> {
        write_string(out, &self.name, MAX_SOUND_NAME_CHARS)?;
        write_i32(out, self.x);
        write_i32(out, self.y);
        write_i32(out, self.z);
        write_f32(out, self.volume);
        write_u8(out, self.pitch);
        Ok(())
    }

    fn decode_body<R: Read>(r: &mut R) -> Result<Self> {
        Ok(Self {
            name: read_string(r, MAX_SOUND_NAME_CHARS)?,
            x: read_i32(r)?,
            y: read_i32(r)?,
            z: read_i32(r)?,
            volume: read_f32(r)?,
            pitch: read_u8(r)?,
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct WorldEffect {
    pub id: i32,
    pub position: Position,
    pub data: i32,
    pub relative_volume_disabled: bool,
}

impl Packet for WorldEffect {
    const ID: i32 = 0x28;

    fn encode_body(&self, out: &mut Vec<u8>) -> Result<()> {
        write_i32(out, self.id);
        write_position(out, self.position);
        write_i32(out, self.data);
        write_bool(out, self.relative_volume_disabled);
        Ok(())
    }

    fn decode_body<R: Read>(r: &mut R) -> Result<Self> {
        Ok(Self {
            id: read_i32(r)?,
            position: read_position(r)?,
            data: read_i32(r)?,
            relative_volume_disabled: read_bool(r)?,
        })
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::error::Error;

    #[test]
    fn sound_effect_round_trips_and_scales() {
        let packet = SoundEffect {
            name: "random.click".into(),
            x: 80,
            y: -16,
            z: 4,
            volume: 0.5,
            pitch: 63,
        };
        let bytes = packet.encode().unwrap();
        assert_eq!(SoundEffect::decode(&bytes).unwrap(), packet);
        assert_eq!(packet.position(), [10.0, -2.0, 0.5]);
        assert_eq!(packet.pitch_factor(), 1.0);
    }

    #[test]
    fn sound_effect_rejects_long_names_and_truncation() {
        let mut bytes = vec![0x29];
        crate::codec::write_var_int(&mut bytes, 5000);
        bytes.extend(std::iter::repeat_n(b'a', 5000));
        assert!(SoundEffect::decode(&bytes).is_err());
        let ok = SoundEffect {
            name: "a".into(),
            x: 0,
            y: 0,
            z: 0,
            volume: 1.0,
            pitch: 63,
        }
        .encode()
        .unwrap();
        assert!(matches!(
            SoundEffect::decode(&ok[..ok.len() - 1]),
            Err(Error::UnexpectedEof)
        ));
    }

    #[test]
    fn world_effect_round_trips() {
        let packet = WorldEffect {
            id: 2001,
            position: Position {
                x: -5,
                y: 64,
                z: 12,
            },
            data: 1,
            relative_volume_disabled: false,
        };
        let bytes = packet.encode().unwrap();
        assert_eq!(WorldEffect::decode(&bytes).unwrap(), packet);
    }
}
