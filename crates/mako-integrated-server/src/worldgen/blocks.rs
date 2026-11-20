use crate::chunk::{ChunkColumn, SECTION_COUNT, SECTION_VOLUME, air_blocks};

pub const AIR: u16 = 0;
pub const STONE: u16 = 1;
pub const GRASS: u16 = 2;
pub const DIRT: u16 = 3;
pub const BEDROCK: u16 = 7;
pub const WATER: u16 = 9;
pub const LAVA: u16 = 11;
pub const SAND: u16 = 12;
pub const GRAVEL: u16 = 13;
pub const GOLD_ORE: u16 = 14;
pub const IRON_ORE: u16 = 15;
pub const COAL_ORE: u16 = 16;
pub const LOG: u16 = 17;
pub const LEAVES: u16 = 18;
pub const LAPIS_ORE: u16 = 21;
pub const SANDSTONE: u16 = 24;
pub const TALLGRASS: u16 = 31;
pub const DEADBUSH: u16 = 32;
pub const DANDELION: u16 = 37;
pub const POPPY: u16 = 38;
pub const BROWN_MUSHROOM: u16 = 39;
pub const RED_MUSHROOM: u16 = 40;
pub const DIAMOND_ORE: u16 = 56;
pub const REDSTONE_ORE: u16 = 73;
pub const SNOW_LAYER: u16 = 78;
pub const ICE: u16 = 79;
pub const CACTUS: u16 = 81;
pub const CLAY: u16 = 82;
pub const REEDS: u16 = 83;
pub const PUMPKIN: u16 = 86;
pub const VINE: u16 = 106;
pub const MYCELIUM: u16 = 110;
pub const LILY_PAD: u16 = 111;
pub const COCOA: u16 = 127;
pub const EMERALD_ORE: u16 = 129;
pub const LEAVES_2: u16 = 161;
pub const LOG_2: u16 = 162;
pub const DOUBLE_PLANT: u16 = 175;

pub const fn state(id: u16, meta: u8) -> u16 {
    (id << 4) | (meta as u16 & 0xF)
}

pub const fn id_of(state: u16) -> u16 {
    state >> 4
}

pub fn is_plant(id: u16) -> bool {
    matches!(
        id,
        TALLGRASS | DEADBUSH | DANDELION | POPPY | BROWN_MUSHROOM | RED_MUSHROOM | DOUBLE_PLANT
    )
}

pub fn is_liquid(id: u16) -> bool {
    matches!(id, WATER | LAVA | 8 | 10)
}

pub fn is_carvable(id: u16) -> bool {
    matches!(
        id,
        STONE | GRASS | DIRT | SAND | GRAVEL | SANDSTONE | CLAY | MYCELIUM | SNOW_LAYER
    ) || ore(id)
}

fn ore(id: u16) -> bool {
    matches!(
        id,
        GOLD_ORE | IRON_ORE | COAL_ORE | LAPIS_ORE | DIAMOND_ORE | REDSTONE_ORE | EMERALD_ORE
    )
}

pub struct Blocks {
    pub cx: i32,
    pub cz: i32,
    data: Vec<u16>,
}

impl Blocks {
    pub fn new(cx: i32, cz: i32) -> Self {
        Self {
            cx,
            cz,
            data: vec![AIR; SECTION_VOLUME * SECTION_COUNT],
        }
    }

    fn index(lx: usize, y: usize, lz: usize) -> usize {
        (y << 8) | (lz << 4) | lx
    }

    pub fn local(&self, lx: usize, y: i32, lz: usize) -> u16 {
        if !(0..256).contains(&y) {
            return AIR;
        }
        self.data[Self::index(lx, y as usize, lz)]
    }

    pub fn set_local(&mut self, lx: usize, y: i32, lz: usize, value: u16) {
        if (0..256).contains(&y) {
            self.data[Self::index(lx, y as usize, lz)] = value;
        }
    }

    pub fn contains(&self, x: i32, z: i32) -> bool {
        x.div_euclid(16) == self.cx && z.div_euclid(16) == self.cz
    }

    pub fn get(&self, x: i32, y: i32, z: i32) -> u16 {
        if !self.contains(x, z) {
            return AIR;
        }
        self.local(x.rem_euclid(16) as usize, y, z.rem_euclid(16) as usize)
    }

    pub fn set(&mut self, x: i32, y: i32, z: i32, value: u16) -> bool {
        if !self.contains(x, z) || !(0..256).contains(&y) {
            return false;
        }
        self.set_local(
            x.rem_euclid(16) as usize,
            y,
            z.rem_euclid(16) as usize,
            value,
        );
        true
    }

    pub fn into_column(self) -> ChunkColumn {
        let mut column = ChunkColumn::air(self.cx, self.cz);
        for section in 0..SECTION_COUNT {
            let slice = &self.data[section * SECTION_VOLUME..(section + 1) * SECTION_VOLUME];
            let filled = slice.iter().filter(|&&b| b != AIR).count();
            if filled == 0 {
                continue;
            }
            let mut blocks = air_blocks();
            blocks.copy_from_slice(slice);
            column.insert_section(section, blocks, filled as u16);
        }
        column
    }
}
