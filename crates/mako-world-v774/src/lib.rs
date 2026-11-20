use mako_protocol::v774::chunk::{ChunkData, ChunkSection, SECTION_BLOCKS};
use rustc_hash::FxHashMap;

pub type BlockState = u32;

pub const AIR: BlockState = 0;
const SMALL_PALETTE: usize = 256;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Dimension {
    pub min_y: i32,
    pub height: u32,
}

impl Dimension {
    pub const OVERWORLD: Self = Self {
        min_y: -64,
        height: 384,
    };

    pub fn sections(self) -> usize {
        (self.height / 16) as usize
    }

    fn section_index(self, y: i32) -> Option<usize> {
        let offset = y.checked_sub(self.min_y)?;
        u32::try_from(offset)
            .ok()
            .filter(|&o| o < self.height)
            .map(|o| (o / 16) as usize)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Section {
    Uniform(BlockState),
    Palette {
        palette: Vec<BlockState>,
        indices: Box<[u8; SECTION_BLOCKS]>,
    },
    Direct(Box<[BlockState; SECTION_BLOCKS]>),
}

fn cell(x: usize, y: usize, z: usize) -> usize {
    (y << 8) | (z << 4) | x
}

impl Section {
    pub fn from_states(states: &[BlockState; SECTION_BLOCKS]) -> Self {
        let first = states[0];
        if states.iter().all(|&s| s == first) {
            return Self::Uniform(first);
        }
        let mut lookup: FxHashMap<BlockState, u8> = FxHashMap::default();
        let mut palette = Vec::new();
        let mut indices = Box::new([0u8; SECTION_BLOCKS]);
        for (slot, &state) in indices.iter_mut().zip(states) {
            let index = match lookup.get(&state) {
                Some(&i) => i,
                None => {
                    if palette.len() == SMALL_PALETTE {
                        return Self::Direct(Box::new(*states));
                    }
                    let i = palette.len() as u8;
                    palette.push(state);
                    lookup.insert(state, i);
                    i
                }
            };
            *slot = index;
        }
        Self::Palette { palette, indices }
    }

    fn from_protocol(section: &ChunkSection) -> Option<Self> {
        let mut states = Box::new([AIR; SECTION_BLOCKS]);
        for (i, state) in states.iter_mut().enumerate() {
            *state = BlockState::try_from(section.blocks.get(i)?).ok()?;
        }
        Some(Self::from_states(&states))
    }

    pub fn get(&self, x: usize, y: usize, z: usize) -> BlockState {
        let i = cell(x & 15, y & 15, z & 15);
        match self {
            Self::Uniform(state) => *state,
            Self::Palette { palette, indices } => palette[usize::from(indices[i])],
            Self::Direct(states) => states[i],
        }
    }

    pub fn set(&mut self, x: usize, y: usize, z: usize, state: BlockState) {
        let i = cell(x & 15, y & 15, z & 15);
        if self.get(x, y, z) == state {
            return;
        }
        let mut states = Box::new([AIR; SECTION_BLOCKS]);
        for yy in 0..16 {
            for zz in 0..16 {
                for xx in 0..16 {
                    states[cell(xx, yy, zz)] = self.get(xx, yy, zz);
                }
            }
        }
        states[i] = state;
        *self = Self::from_states(&states);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Column {
    pub sections: Vec<Section>,
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum WorldError {
    #[error("chunk sections: {0}")]
    Sections(String),
    #[error("block state id out of range")]
    BadState,
}

#[derive(Debug, Clone)]
pub struct World {
    pub dimension: Dimension,
    columns: FxHashMap<(i32, i32), Column>,
}

impl World {
    pub fn new(dimension: Dimension) -> Self {
        Self {
            dimension,
            columns: FxHashMap::default(),
        }
    }

    pub fn load_chunk(&mut self, chunk: &ChunkData) -> Result<(), WorldError> {
        let sections = chunk
            .sections(self.dimension.sections())
            .map_err(|e| WorldError::Sections(e.to_string()))?;
        let sections = sections
            .iter()
            .map(Section::from_protocol)
            .collect::<Option<Vec<_>>>()
            .ok_or(WorldError::BadState)?;
        self.columns.insert((chunk.x, chunk.z), Column { sections });
        Ok(())
    }

    pub fn unload(&mut self, x: i32, z: i32) -> bool {
        self.columns.remove(&(x, z)).is_some()
    }

    pub fn column(&self, x: i32, z: i32) -> Option<&Column> {
        self.columns.get(&(x, z))
    }

    pub fn len(&self) -> usize {
        self.columns.len()
    }

    pub fn is_empty(&self) -> bool {
        self.columns.is_empty()
    }

    pub fn block(&self, x: i32, y: i32, z: i32) -> Option<BlockState> {
        let section = self.dimension.section_index(y)?;
        let column = self.columns.get(&(x >> 4, z >> 4))?;
        let local_y = (y - self.dimension.min_y) as usize & 15;
        Some(
            column
                .sections
                .get(section)?
                .get((x & 15) as usize, local_y, (z & 15) as usize),
        )
    }

    pub fn set_block(&mut self, x: i32, y: i32, z: i32, state: BlockState) -> bool {
        let Some(section) = self.dimension.section_index(y) else {
            return false;
        };
        let local_y = (y - self.dimension.min_y) as usize & 15;
        match self
            .columns
            .get_mut(&(x >> 4, z >> 4))
            .and_then(|c| c.sections.get_mut(section))
        {
            Some(s) => {
                s.set((x & 15) as usize, local_y, (z & 15) as usize, state);
                true
            }
            None => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use mako_protocol::Packet;
    use mako_protocol::codec::{write_i16, write_i32, write_i64, write_u8, write_var_int};

    use super::*;

    fn single(out: &mut Vec<u8>, count: i16, state: i32) {
        write_i16(out, count);
        write_u8(out, 0);
        write_var_int(out, state);
        write_u8(out, 0);
        write_var_int(out, 0);
    }

    fn flat_bottom(out: &mut Vec<u8>) {
        write_i16(out, 1024);
        write_u8(out, 4);
        write_var_int(out, 4);
        for id in [0, 85, 10, 9] {
            write_var_int(out, id);
        }
        let layer_index = [1u64, 2, 2, 3];
        for long in 0..256 {
            let y = long * 16 / 256;
            let index = layer_index.get(y).copied().unwrap_or(0);
            let mut value = 0u64;
            for slot in 0..16 {
                value |= index << (slot * 4);
            }
            write_i64(out, value as i64);
        }
        write_u8(out, 0);
        write_var_int(out, 0);
    }

    fn flat_chunk(x: i32, z: i32) -> ChunkData {
        let mut bytes = vec![0x2c];
        write_i32(&mut bytes, x);
        write_i32(&mut bytes, z);
        write_var_int(&mut bytes, 0);
        let mut data = Vec::new();
        flat_bottom(&mut data);
        for _ in 1..Dimension::OVERWORLD.sections() {
            single(&mut data, 0, 0);
        }
        write_var_int(&mut bytes, data.len() as i32);
        bytes.extend_from_slice(&data);
        for _ in 0..7 {
            write_var_int(&mut bytes, 0);
        }
        ChunkData::decode(&bytes).unwrap()
    }

    #[test]
    fn a_flat_chunk_reads_back_by_world_position() {
        let mut world = World::new(Dimension::OVERWORLD);
        world.load_chunk(&flat_chunk(-1, 2)).unwrap();
        assert_eq!(world.len(), 1);
        assert_eq!(world.block(-16, -64, 32), Some(85));
        assert_eq!(world.block(-1, -63, 47), Some(10));
        assert_eq!(world.block(-8, -61, 40), Some(9));
        assert_eq!(world.block(-8, -60, 40), Some(AIR));
        assert_eq!(world.block(-8, 319, 40), Some(AIR));
        assert_eq!(world.block(-8, 320, 40), None);
        assert_eq!(world.block(-8, -65, 40), None);
        assert_eq!(world.block(0, -64, 32), None);
        let column = world.column(-1, 2).unwrap();
        assert!(
            matches!(column.sections[0], Section::Palette { ref palette, .. } if palette.len() == 4)
        );
        assert!(matches!(column.sections[1], Section::Uniform(AIR)));
        assert!(world.unload(-1, 2));
        assert!(world.is_empty());
    }

    #[test]
    fn set_block_switches_storage_as_the_section_fills() {
        let mut world = World::new(Dimension::OVERWORLD);
        world.load_chunk(&flat_chunk(0, 0)).unwrap();
        assert!(world.set_block(3, 100, 4, 1));
        assert_eq!(world.block(3, 100, 4), Some(1));
        assert!(!world.set_block(16, 100, 4, 1));
        assert!(!world.set_block(3, 400, 4, 1));
        let mut states = Box::new([0u32; SECTION_BLOCKS]);
        for (i, s) in states.iter_mut().enumerate() {
            *s = i as u32;
        }
        let direct = Section::from_states(&states);
        assert!(matches!(direct, Section::Direct(_)));
        assert_eq!(direct.get(15, 15, 15), 4095);
        assert_eq!(
            Section::from_states(&Box::new([7; SECTION_BLOCKS])),
            Section::Uniform(7)
        );
    }

    #[test]
    fn a_chunk_with_the_wrong_height_is_refused() {
        let mut world = World::new(Dimension {
            min_y: 0,
            height: 256,
        });
        assert!(matches!(
            world.load_chunk(&flat_chunk(0, 0)),
            Err(WorldError::Sections(_))
        ));
        assert!(world.is_empty());
    }
}
