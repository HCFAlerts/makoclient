use std::sync::Arc;
use std::time::Instant;

use crate::archive::{compress_grid, decompress_grid};
use crate::blocks::{
    GLASS, GLOWSTONE, LEAVES, REDSTONE_BLOCK, REDSTONE_WIRE, SANDSTONE, SLAB, STAINED_GLASS, STONE,
    TALLGRASS, WOOL, encode_state,
};
use crate::chunk::ArenaGrid;
use crate::error::ServerError;
use crate::messages::{ProtocolVersion, SandboxConfig};

pub const SPAWN_POS: [f64; 3] = [0.5, 65.0, 0.5];
pub const PIT_CENTER: [f64; 3] = [-32.5, 49.0, -32.5];

#[derive(Clone)]
pub struct PrewarmedArena {
    compressed: Vec<u8>,
    template: ArenaGrid,
    protocol: ProtocolVersion,
}

impl std::fmt::Debug for PrewarmedArena {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("PrewarmedArena")
            .field("compressed_bytes", &self.compressed.len())
            .field("protocol", &self.protocol)
            .finish()
    }
}

impl PrewarmedArena {
    pub fn bake(config: &SandboxConfig) -> Result<Arc<Self>, ServerError> {
        let template = build_arena(config.protocol);
        let compressed = compress_grid(&template)?;
        Ok(Arc::new(Self {
            compressed,
            template,
            protocol: config.protocol,
        }))
    }

    pub fn live_only(config: &SandboxConfig) -> Arc<Self> {
        Arc::new(Self {
            compressed: Vec::new(),
            template: build_arena(config.protocol),
            protocol: config.protocol,
        })
    }

    pub fn compressed(&self) -> &[u8] {
        &self.compressed
    }

    pub fn protocol(&self) -> ProtocolVersion {
        self.protocol
    }

    pub fn template(&self) -> &ArenaGrid {
        &self.template
    }

    pub fn chunk(&self, cx: i32, cz: i32) -> Option<Arc<crate::chunk::ChunkColumn>> {
        self.template.chunk(cx, cz)
    }

    pub fn spawn_pos(&self) -> [f64; 3] {
        SPAWN_POS
    }

    pub fn load_compressed(bytes: &[u8]) -> Result<ArenaGrid, ServerError> {
        decompress_grid(bytes)
    }

    pub fn decompress_us(&self) -> Result<(ArenaGrid, u64), ServerError> {
        let started = Instant::now();
        let grid = decompress_grid(&self.compressed)?;
        let micros = u64::try_from(started.elapsed().as_micros()).unwrap_or(u64::MAX);
        Ok((grid, micros))
    }
}

fn build_arena(protocol: ProtocolVersion) -> ArenaGrid {
    let mut grid = ArenaGrid::empty();
    let glass_meta = match protocol {
        ProtocolVersion::V1_8_9 => 0,
        ProtocolVersion::V1_21_11 => 3,
    };
    fill_platform(&mut grid);
    fill_pads(&mut grid);
    fill_runway(&mut grid);
    fill_parkour(&mut grid);
    fill_pit(&mut grid);
    fill_monument(&mut grid, glass_meta);
    grid
}

fn fill_platform(grid: &mut ArenaGrid) {
    grid.fill_box([-6, 64, -6], [6, 64, 6], encode_state(STONE, 0));
    grid.set_block(-6, 63, -6, encode_state(GLOWSTONE, 0));
    grid.set_block(6, 63, -6, encode_state(GLOWSTONE, 0));
    grid.set_block(-6, 63, 6, encode_state(GLOWSTONE, 0));
    grid.set_block(6, 63, 6, encode_state(GLOWSTONE, 0));
    grid.set_block(4, 65, 0, encode_state(SLAB, 0));
}

fn fill_pads(grid: &mut ArenaGrid) {
    grid.set_block(-3, 64, -4, encode_state(WOOL, 14));
    grid.set_block(-1, 64, -4, encode_state(WOOL, 4));
    grid.set_block(1, 64, -4, encode_state(WOOL, 5));
    grid.set_block(3, 64, -4, encode_state(WOOL, 3));
}

fn fill_runway(grid: &mut ArenaGrid) {
    grid.fill_box([8, 64, -1], [11, 64, 1], encode_state(SANDSTONE, 0));
    let mut x = 12;
    while x <= 75 {
        grid.set_block(x, 64, 0, encode_state(STONE, 0));
        x += 1;
    }
    grid.set_block(8, 64, 3, encode_state(STONE, 0));
}

fn fill_parkour(grid: &mut ArenaGrid) {
    place_lane(grid, 64, 12);
    place_lane(grid, 68, 36);
    place_lane(grid, 72, 58);
}

fn place_lane(grid: &mut ArenaGrid, y: i32, mut z: i32) {
    for gap in [1, 2, 3] {
        grid.fill_box([-1, y, z], [1, y, z + 1], encode_state(SANDSTONE, 0));
        z += 2 + gap;
    }
    grid.fill_box([-1, y, z], [1, y, z + 1], encode_state(STONE, 0));
}

fn fill_pit(grid: &mut ArenaGrid) {
    grid.fill_box([-40, 48, -40], [-25, 48, -25], encode_state(STONE, 0));
    grid.fill_box([-40, 49, -40], [-25, 64, -25], encode_state(STONE, 0));
    grid.fill_box([-39, 49, -39], [-26, 64, -26], encode_state(0, 0));
}

fn fill_monument(grid: &mut ArenaGrid, glass_meta: u8) {
    let mut y = 64;
    while y <= 96 {
        let mut x = 24;
        while x <= 39 {
            let mut z = 24;
            while z <= 39 {
                let edge = x == 24 || x == 39 || z == 24 || z == 39;
                let checker = ((x + z + y) & 1) == 0;
                let state = if y == 64 {
                    encode_state(REDSTONE_BLOCK, 0)
                } else if y == 65 && checker {
                    encode_state(REDSTONE_WIRE, 0)
                } else if edge && checker {
                    encode_state(GLASS, 0)
                } else if edge {
                    encode_state(STAINED_GLASS, glass_meta)
                } else if checker {
                    encode_state(LEAVES, 0)
                } else if y % 5 == 0 {
                    encode_state(TALLGRASS, 1)
                } else {
                    0
                };
                if state != 0 {
                    grid.set_block(x, y, z, state);
                }
                z += 1;
            }
            x += 1;
        }
        y += 1;
    }
}

impl ArenaGrid {
    pub(crate) fn fill_box(&mut self, start: [i32; 3], end: [i32; 3], state: u16) {
        let [x0, y0, z0] = start;
        let [x1, y1, z1] = end;
        let mut x = x0;
        while x <= x1 {
            let mut y = y0;
            while y <= y1 {
                let mut z = z0;
                while z <= z1 {
                    self.set_block(x, y, z, state);
                    z += 1;
                }
                y += 1;
            }
            x += 1;
        }
    }
}
