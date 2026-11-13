use std::io::Read;

use crate::codec::{
    read_bool, read_f32, read_i32, read_var_int, write_bool, write_f32, write_i32, write_var_int,
};
use crate::error::Result;
use crate::packet::Packet;

pub const PARTICLE_ICON_CRACK: i32 = 36;
pub const PARTICLE_BLOCK_CRACK: i32 = 37;
pub const PARTICLE_BLOCK_DUST: i32 = 38;

pub fn data_len(id: i32) -> usize {
    match id {
        PARTICLE_ICON_CRACK => 2,
        PARTICLE_BLOCK_CRACK | PARTICLE_BLOCK_DUST => 1,
        _ => 0,
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Particle {
    pub id: i32,
    pub long_distance: bool,
    pub position: [f32; 3],
    pub offset: [f32; 3],
    pub speed: f32,
    pub count: i32,
    pub data: [i32; 2],
}

impl Packet for Particle {
    const ID: i32 = 0x2a;

    fn encode_body(&self, out: &mut Vec<u8>) -> Result<()> {
        write_i32(out, self.id);
        write_bool(out, self.long_distance);
        for v in self.position.into_iter().chain(self.offset) {
            write_f32(out, v);
        }
        write_f32(out, self.speed);
        write_i32(out, self.count);
        for &v in &self.data[..data_len(self.id)] {
            write_var_int(out, v);
        }
        Ok(())
    }

    fn decode_body<R: Read>(r: &mut R) -> Result<Self> {
        let id = read_i32(r)?;
        let long_distance = read_bool(r)?;
        let position = [read_f32(r)?, read_f32(r)?, read_f32(r)?];
        let offset = [read_f32(r)?, read_f32(r)?, read_f32(r)?];
        let speed = read_f32(r)?;
        let count = read_i32(r)?;
        let mut data = [0; 2];
        for slot in data.iter_mut().take(data_len(id)) {
            *slot = read_var_int(r)?;
        }
        Ok(Self {
            id,
            long_distance,
            position,
            offset,
            speed,
            count,
            data,
        })
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn sample(id: i32, data: [i32; 2]) -> Particle {
        Particle {
            id,
            long_distance: true,
            position: [1.5, 64.0, -3.25],
            offset: [0.1, 0.2, 0.3],
            speed: 0.5,
            count: 7,
            data,
        }
    }

    #[test]
    fn round_trips_with_the_data_ints_of_each_id() {
        for (id, data) in [
            (9, [0, 0]),
            (36, [264, 3]),
            (37, [1 | (2 << 12), 0]),
            (38, [98, 0]),
        ] {
            let packet = sample(id, data);
            assert_eq!(Particle::decode(&packet.encode().unwrap()).unwrap(), packet);
        }
    }

    #[test]
    fn data_ints_exist_only_for_item_and_block_particles() {
        let plain = sample(9, [5, 6]).encode().unwrap();
        let block = sample(37, [5, 6]).encode().unwrap();
        assert_eq!(block.len(), plain.len() + 1);
        assert_eq!(Particle::decode(&plain).unwrap().data, [0, 0]);
    }

    #[test]
    fn truncated_data_is_an_error() {
        let mut bytes = sample(36, [1, 2]).encode().unwrap();
        bytes.pop();
        assert!(Particle::decode(&bytes).is_err());
    }
}
