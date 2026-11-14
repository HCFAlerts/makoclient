pub const AIR: u16 = 0;
pub const STONE: u16 = 1;
pub const PLANKS: u16 = 5;
pub const BEDROCK: u16 = 7;
pub const LEAVES: u16 = 18;
pub const GLASS: u16 = 20;
pub const SANDSTONE: u16 = 24;
pub const TALLGRASS: u16 = 31;
pub const WOOL: u16 = 35;
pub const SLAB: u16 = 44;
pub const REDSTONE_WIRE: u16 = 55;
pub const ICE: u16 = 79;
pub const GLOWSTONE: u16 = 89;
pub const STAINED_GLASS: u16 = 95;
pub const REDSTONE_BLOCK: u16 = 152;

pub const DIAMOND_SWORD: u16 = 276;
pub const BOW: u16 = 261;
pub const ARROW: u16 = 262;
pub const STEAK: u16 = 364;
pub const ENDER_PEARL: u16 = 368;
pub const GOLDEN_APPLE: u16 = 322;

pub const fn encode_state(id: u16, meta: u8) -> u16 {
    (id << 4) | ((meta as u16) & 0xF)
}

pub const fn state_id(state: u16) -> u16 {
    state >> 4
}

pub const fn state_meta(state: u16) -> u8 {
    (state & 0xF) as u8
}

pub fn full_cube(id: u16) -> bool {
    matches!(
        id,
        1..=5
            | 7
            | 12..=25
            | 35
            | 41..=43
            | 45..=49
            | 52
            | 56..=58
            | 61
            | 62
            | 73
            | 74
            | 79
            | 80
            | 82
            | 84
            | 86
            | 87
            | 89
            | 91
            | 95
            | 97..=100
            | 103
            | 110
            | 112
            | 121
            | 123..=125
            | 129
            | 133
            | 137
            | 138
            | 152
            | 153
            | 155
            | 158
            | 159
            | 161
            | 162
            | 165
            | 166
            | 168..=170
            | 172..=174
            | 179
            | 181
    )
}

pub fn placeable(item: u16) -> Option<u16> {
    if item == 0 || item > 255 {
        return None;
    }
    if full_cube(item) || matches!(item, SLAB | REDSTONE_WIRE | TALLGRASS | LEAVES) {
        Some(encode_state(item, 0))
    } else {
        None
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Shape {
    Empty,
    Full,
    BottomSlab,
    TopSlab,
}

fn shape(state: u16) -> Shape {
    let id = state_id(state);
    let meta = state_meta(state);
    if matches!(id, SLAB | 126 | 182) {
        if meta >= 8 {
            Shape::TopSlab
        } else {
            Shape::BottomSlab
        }
    } else if full_cube(id) {
        Shape::Full
    } else {
        Shape::Empty
    }
}

pub fn collision_box(state: u16, x: i32, y: i32, z: i32) -> Option<mako_physics::Aabb> {
    let x = f64::from(x);
    let y = f64::from(y);
    let z = f64::from(z);
    match shape(state) {
        Shape::Empty => None,
        Shape::Full => Some(mako_physics::Aabb::new(x, y, z, x + 1.0, y + 1.0, z + 1.0)),
        Shape::BottomSlab => Some(mako_physics::Aabb::new(x, y, z, x + 1.0, y + 0.5, z + 1.0)),
        Shape::TopSlab => Some(mako_physics::Aabb::new(
            x,
            y + 0.5,
            z,
            x + 1.0,
            y + 1.0,
            z + 1.0,
        )),
    }
}
