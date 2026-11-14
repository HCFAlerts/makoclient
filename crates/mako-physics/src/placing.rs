use mako_world::{BlockState, ItemStack, World};

use crate::aabb::Aabb;
use crate::activate::horizontal_facing;
use crate::shapes::{Kind, blocks_movement, collision_boxes, is_opaque_cube, kind};

const AIR: u16 = 0;
const FLOWING_WATER: u16 = 8;
const LAVA: u16 = 11;
const FIRE: u16 = 51;
const SNOW_LAYER: u16 = 78;
const TALL_GRASS: u16 = 31;
const DEAD_BUSH: u16 = 32;
const VINE: u16 = 106;
const GLASS: u16 = 20;
const STAINED_GLASS: u16 = 95;
const GLOWSTONE: u16 = 89;
const HOPPER: u16 = 154;
const REDSTONE_WIRE: u16 = 55;
const FARMLAND: u16 = 60;
const SOUL_SAND: u16 = 88;
const SUGAR_CANE: u16 = 83;
const WORLD_TOP: i32 = 256;
const FLINT_AND_STEEL: u16 = 259;
const FLINT_AND_STEEL_DURABILITY: i16 = 64;
const FACE_DOWN: u8 = 0;
const FACE_UP: u8 = 1;
const FACE_OFFSETS: [[i32; 3]; 6] = [
    [0, -1, 0],
    [0, 1, 0],
    [0, 0, -1],
    [0, 0, 1],
    [-1, 0, 0],
    [1, 0, 0],
];
const HORIZONTAL_OFFSETS: [[i32; 2]; 4] = [[0, 1], [-1, 0], [0, -1], [1, 0]];
const OPPOSITE_FACING_META: [u8; 4] = [2, 5, 3, 4];
const STAIR_META: [u8; 4] = [2, 1, 3, 0];
const SIDE_FACES: [u8; 4] = [2, 5, 3, 4];
const STAIRS: &[u16] = &[
    53, 67, 108, 109, 114, 128, 134, 135, 136, 156, 163, 164, 180,
];
const DOOR_ITEMS: &[(u16, u16)] = &[
    (324, 64),
    (330, 71),
    (427, 193),
    (428, 194),
    (429, 195),
    (430, 196),
    (431, 197),
];
const SEED_ITEMS: &[(u16, u16, u16)] = &[
    (295, 59, FARMLAND),
    (361, 104, FARMLAND),
    (362, 105, FARMLAND),
    (391, 141, FARMLAND),
    (392, 142, FARMLAND),
    (372, 115, SOUL_SAND),
];
const REED_ITEMS: &[(u16, u16)] = &[
    (338, SUGAR_CANE),
    (354, 92),
    (356, 93),
    (379, 117),
    (380, 118),
    (390, 140),
    (404, 149),
    (410, HOPPER),
];
const SIGN: u16 = 323;
const BED: u16 = 355;
const SKULL: u16 = 397;
const SPAWN_EGG: u16 = 383;

type Cell = ([i32; 3], BlockState);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Placement {
    Refused,
    Declined,
    Swing,
    Assumed,
    Placed { first: Cell, second: Option<Cell> },
    Ignite { at: [i32; 3] },
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct View {
    pub eye: [f64; 3],
    pub yaw: f32,
    pub cursor: [f32; 3],
    pub adventure: bool,
}

pub(crate) fn is_block_item(item: u16) -> bool {
    item != AIR && item < 256
}

pub(crate) fn flint_durability() -> i16 {
    FLINT_AND_STEEL_DURABILITY
}

fn is_replaceable(state: BlockState) -> bool {
    match state.id() {
        AIR | FLOWING_WATER..=LAVA | TALL_GRASS | DEAD_BUSH | VINE | FIRE => true,
        SNOW_LAYER => state.meta() == 0,
        _ => false,
    }
}

fn is_plain_cube(item: u16) -> bool {
    matches!(
        item,
        1..=5
            | 7
            | 12..=16
            | 19..=22
            | 24
            | 35
            | 41
            | 42
            | 45
            | 47..=49
            | 56
            | 57
            | 73
            | 80
            | 82
            | 87
            | 89
            | 95
            | 98
            | 112
            | 121
            | 133
            | 159
            | 172..=174
    )
}

fn step(at: [i32; 3], face: u8) -> [i32; 3] {
    let offset = FACE_OFFSETS[usize::from(face.min(5))];
    [at[0] + offset[0], at[1] + offset[1], at[2] + offset[2]]
}

fn behind(at: [i32; 3], face: u8) -> [i32; 3] {
    step(at, face ^ 1)
}

fn up(at: [i32; 3]) -> [i32; 3] {
    step(at, FACE_UP)
}

fn down(at: [i32; 3]) -> [i32; 3] {
    step(at, FACE_DOWN)
}

fn block_at(world: &World, at: [i32; 3]) -> BlockState {
    world.block(at[0], at[1], at[2])
}

fn is_normal_cube(world: &World, at: [i32; 3]) -> bool {
    is_opaque_cube(block_at(world, at).id())
}

fn has_solid_top(world: &World, at: [i32; 3]) -> bool {
    let state = block_at(world, at);
    let id = state.id();
    is_opaque_cube(id)
        || (kind(id) == Kind::Slab && state.meta() & 8 != 0)
        || (kind(id) == Kind::Stairs && state.meta() & 4 != 0)
        || id == HOPPER
        || (id == SNOW_LAYER && state.meta() == 7)
}

fn is_solid_material(world: &World, at: [i32; 3]) -> bool {
    let id = block_at(world, at).id();
    id != AIR && blocks_movement(id)
}

fn torch_support(world: &World, at: [i32; 3], face: u8) -> bool {
    match face {
        FACE_UP => {
            let below = down(at);
            let id = block_at(world, below).id();
            has_solid_top(world, below)
                || matches!(kind(id), Kind::Fence | Kind::Wall)
                || id == GLASS
                || id == STAINED_GLASS
        }
        2..=5 => is_normal_cube(world, behind(at, face)),
        _ => false,
    }
}

fn torch_any_support(world: &World, at: [i32; 3]) -> bool {
    (1..6).any(|face| torch_support(world, at, face))
}

fn torch_meta(face: u8) -> u8 {
    match face {
        5 => 1,
        4 => 2,
        3 => 3,
        2 => 4,
        _ => 5,
    }
}

fn torch_state(world: &World, item: u16, at: [i32; 3], face: u8) -> BlockState {
    let facing = if torch_support(world, at, face) {
        face
    } else {
        SIDE_FACES
            .iter()
            .copied()
            .find(|&side| is_normal_cube(world, behind(at, side)))
            .unwrap_or(FACE_UP)
    };
    BlockState::new(item, torch_meta(facing))
}

fn ladder_support(world: &World, at: [i32; 3], face: u8) -> bool {
    (2..6).contains(&face) && is_normal_cube(world, behind(at, face))
}

fn ladder_state(world: &World, at: [i32; 3], face: u8) -> BlockState {
    let facing = if ladder_support(world, at, face) {
        face
    } else {
        SIDE_FACES
            .iter()
            .copied()
            .find(|&side| ladder_support(world, at, side))
            .unwrap_or(2)
    };
    BlockState::new(65, facing)
}

fn lever_state(world: &World, at: [i32; 3], face: u8, view: &View) -> BlockState {
    let along_x = horizontal_facing(view.yaw) & 1 == 1;
    let supported = |side: u8| is_normal_cube(world, behind(at, side));
    let facing = if supported(face) {
        face
    } else {
        (0..6).find(|&side| supported(side)).unwrap_or(FACE_DOWN)
    };
    let meta = match facing {
        FACE_DOWN => {
            if along_x {
                0
            } else {
                7
            }
        }
        FACE_UP => {
            if along_x {
                6
            } else {
                5
            }
        }
        5 => 1,
        4 => 2,
        3 => 3,
        _ => 4,
    };
    BlockState::new(69, meta)
}

fn button_state(world: &World, item: u16, at: [i32; 3], face: u8) -> BlockState {
    let facing = if is_normal_cube(world, behind(at, face)) {
        face
    } else {
        FACE_DOWN
    };
    let meta = match facing {
        FACE_DOWN => 0,
        FACE_UP => 5,
        5 => 1,
        4 => 2,
        3 => 3,
        _ => 4,
    };
    BlockState::new(item, meta)
}

fn piston_facing(view: &View, at: [i32; 3]) -> u8 {
    let [x, y, z] = view.eye;
    if (x as f32 - at[0] as f32).abs() < 2.0 && (z as f32 - at[2] as f32).abs() < 2.0 {
        if y - f64::from(at[1]) > 2.0 {
            return 1;
        }
        if f64::from(at[1]) - y > 0.0 {
            return 0;
        }
    }
    OPPOSITE_FACING_META[usize::from(horizontal_facing(view.yaw))]
}

fn axis_meta(face: u8) -> u8 {
    match face {
        0 | 1 => 0,
        2 | 3 => 8,
        _ => 4,
    }
}

fn upper_half(face: u8, cursor_y: f32) -> bool {
    face != FACE_DOWN && (face == FACE_UP || cursor_y <= 0.5)
}

fn chest_neighbours(world: &World, at: [i32; 3], id: u16) -> usize {
    HORIZONTAL_OFFSETS
        .iter()
        .filter(|[dx, dz]| block_at(world, [at[0] + dx, at[1], at[2] + dz]).id() == id)
        .count()
}

fn can_place_chest(world: &World, at: [i32; 3], id: u16) -> bool {
    let neighbours = chest_neighbours(world, at, id);
    if neighbours > 1 {
        return false;
    }
    !HORIZONTAL_OFFSETS.iter().any(|[dx, dz]| {
        let other = [at[0] + dx, at[1], at[2] + dz];
        block_at(world, other).id() == id && chest_neighbours(world, other, id) > 0
    })
}

fn chest_placement(world: &World, at: [i32; 3], id: u16, facing: usize) -> Placement {
    let mut first = BlockState::new(id, OPPOSITE_FACING_META[facing]);
    let mut second = None;
    for (side, [dx, dz]) in HORIZONTAL_OFFSETS.into_iter().enumerate() {
        let neighbour = [at[0] + dx, at[1], at[2] + dz];
        if block_at(world, neighbour).id() == id {
            if side % 2 == facing % 2 {
                first = BlockState::new(id, OPPOSITE_FACING_META[(side + 2) & 3]);
            } else {
                second = Some((neighbour, first));
            }
            break;
        }
    }
    Placement::Placed {
        first: (at, first),
        second,
    }
}

fn can_place_at(world: &World, item: u16, at: [i32; 3], face: u8) -> bool {
    match item {
        50 | 76 => torch_any_support(world, at),
        65 => (2..6).any(|side| ladder_support(world, at, side)),
        54 | 146 => can_place_chest(world, at, item),
        69 | 77 | 143 => is_normal_cube(world, behind(at, face)),
        96 | 167 => {
            let support = block_at(world, behind(at, face));
            (2..6).contains(&face)
                && (is_opaque_cube(support.id())
                    || support.id() == GLOWSTONE
                    || matches!(kind(support.id()), Kind::Slab | Kind::Stairs))
        }
        107 | 183..=187 => is_solid_material(world, down(at)),
        27 | 28 | 66 | 157 | 70 | 72 | 147 | 148 => has_solid_top(world, down(at)),
        171 => block_at(world, down(at)).id() != AIR,
        _ => true,
    }
}

fn placed_state(
    world: &World,
    item: u16,
    damage: i16,
    at: [i32; 3],
    face: u8,
    view: &View,
) -> Option<BlockState> {
    let facing = usize::from(horizontal_facing(view.yaw));
    let meta = (damage & 15) as u8;
    let state = match item {
        17 | 162 => BlockState::new(item, (meta & 3) | axis_meta(face)),
        170 => BlockState::new(item, axis_meta(face)),
        155 => {
            if meta == 2 {
                BlockState::new(item, [2, 2, 4, 4, 3, 3][usize::from(face.min(5))])
            } else {
                BlockState::new(item, meta)
            }
        }
        44 | 126 | 182 => {
            let top = if upper_half(face, view.cursor[1]) {
                0
            } else {
                8
            };
            BlockState::new(item, (meta & 7) | top)
        }
        id if STAIRS.contains(&id) => {
            let half = if upper_half(face, view.cursor[1]) {
                0
            } else {
                4
            };
            BlockState::new(item, STAIR_META[facing] | half)
        }
        50 | 76 => torch_state(world, item, at, face),
        65 => ladder_state(world, at, face),
        61 | 130 => BlockState::new(item, OPPOSITE_FACING_META[facing]),
        23 | 158 | 29 | 33 => BlockState::new(item, piston_facing(view, at)),
        86 | 91 => BlockState::new(item, ((facing + 2) & 3) as u8),
        96 | 167 => {
            let top = if view.cursor[1] > 0.5 { 8 } else { 0 };
            BlockState::new(item, face.saturating_sub(2) | top)
        }
        107 | 183..=187 => BlockState::new(item, facing as u8),
        145 => BlockState::new(item, ((facing + 1) & 3) as u8 | (((damage & 3) as u8) << 2)),
        69 => lever_state(world, at, face, view),
        77 | 143 => button_state(world, item, at, face),
        id if is_plain_cube(id) => BlockState::new(id, meta),
        _ => return None,
    };
    Some(state)
}

fn is_blocked(world: &World, at: [i32; 3], id: u16, player_box: &Aabb, blockers: &[Aabb]) -> bool {
    let cell = Aabb::new(
        f64::from(at[0]),
        f64::from(at[1]),
        f64::from(at[2]),
        f64::from(at[0] + 1),
        f64::from(at[1] + 1),
        f64::from(at[2] + 1),
    );
    let mut boxes = Vec::new();
    match kind(id) {
        Kind::Full | Kind::Stairs => boxes.push(cell),
        _ => collision_boxes(
            world,
            at[0],
            at[1],
            at[2],
            BlockState::new(id, 0),
            &cell,
            &mut boxes,
        ),
    }
    boxes
        .iter()
        .any(|bb| bb.intersects(player_box) || blockers.iter().any(|other| bb.intersects(other)))
}

struct Context<'a> {
    world: &'a World,
    stack: &'a ItemStack,
    block: [i32; 3],
    face: u8,
    view: &'a View,
    player_box: &'a Aabb,
    blockers: &'a [Aabb],
}

impl Context<'_> {
    fn clicked(&self) -> BlockState {
        block_at(self.world, self.block)
    }

    fn target(&self) -> ([i32; 3], u8) {
        let clicked = self.clicked();
        if clicked.id() == SNOW_LAYER && clicked.meta() == 0 {
            (self.block, FACE_UP)
        } else if is_replaceable(clicked) {
            (self.block, self.face)
        } else {
            (step(self.block, self.face), self.face)
        }
    }

    fn can_be_placed(&self, at: [i32; 3], face: u8, id: u16) -> bool {
        if is_blocked(self.world, at, id, self.player_box, self.blockers) {
            return false;
        }
        if !is_replaceable(block_at(self.world, at)) {
            return false;
        }
        can_place_at(self.world, id, at, face)
    }

    fn block_item(&self) -> Placement {
        let item = self.stack.item;
        if matches!(item, 44 | 126 | 182) {
            return self.slab();
        }
        let (at, face) = self.target();
        if !self.can_be_placed(at, face, item) {
            return Placement::Refused;
        }
        if self.view.adventure {
            return Placement::Declined;
        }
        if !(0..WORLD_TOP).contains(&at[1]) {
            return Placement::Swing;
        }
        if matches!(item, 54 | 146) {
            return chest_placement(
                self.world,
                at,
                item,
                usize::from(horizontal_facing(self.view.yaw)),
            );
        }
        match placed_state(self.world, item, self.stack.damage, at, face, self.view) {
            Some(state) => Placement::Placed {
                first: (at, state),
                second: None,
            },
            None => Placement::Assumed,
        }
    }

    fn slab(&self) -> Placement {
        let item = self.stack.item;
        let variant = (self.stack.damage & 7) as u8;
        let clicked = self.clicked();
        let top = clicked.meta() & 8 != 0;
        let merges_clicked = clicked.id() == item
            && ((self.face == FACE_UP && !top) || (self.face == FACE_DOWN && top));
        let neighbour = step(self.block, self.face);
        let neighbour_state = block_at(self.world, neighbour);
        let can = merges_clicked || neighbour_state.id() == item || {
            let (at, face) = self.target();
            self.can_be_placed(at, face, item)
        };
        if !can {
            return Placement::Refused;
        }
        if self.view.adventure {
            return Placement::Declined;
        }
        let double = if item == 44 {
            43
        } else if item == 182 {
            181
        } else {
            125
        };
        if merges_clicked && clicked.meta() & 7 == variant {
            return self.merge(self.block, double, variant);
        }
        if neighbour_state.id() == item && neighbour_state.meta() & 7 == variant {
            return self.merge(neighbour, double, variant);
        }
        let (at, face) = self.target();
        if !self.can_be_placed(at, face, item) {
            return Placement::Swing;
        }
        if !(0..WORLD_TOP).contains(&at[1]) {
            return Placement::Swing;
        }
        match placed_state(self.world, item, self.stack.damage, at, face, self.view) {
            Some(state) => Placement::Placed {
                first: (at, state),
                second: None,
            },
            None => Placement::Assumed,
        }
    }

    fn merge(&self, at: [i32; 3], double: u16, variant: u8) -> Placement {
        let full = Aabb::new(
            f64::from(at[0]),
            f64::from(at[1]),
            f64::from(at[2]),
            f64::from(at[0] + 1),
            f64::from(at[1] + 1),
            f64::from(at[2] + 1),
        );
        if full.intersects(self.player_box) || self.blockers.iter().any(|b| full.intersects(b)) {
            return Placement::Swing;
        }
        Placement::Placed {
            first: (at, BlockState::new(double, variant)),
            second: None,
        }
    }

    fn door(&self, block_id: u16) -> Placement {
        if self.face != FACE_UP {
            return Placement::Declined;
        }
        let (at, _) = self.target();
        if self.view.adventure
            || at[1] >= WORLD_TOP - 1
            || !has_solid_top(self.world, down(at))
            || !is_replaceable(block_at(self.world, at))
            || !is_replaceable(block_at(self.world, up(at)))
        {
            return Placement::Declined;
        }
        let facing = usize::from(horizontal_facing(self.view.yaw));
        let side = |turn: usize| {
            let [dx, dz] = HORIZONTAL_OFFSETS[(facing + turn) & 3];
            [at[0] + dx, at[1], at[2] + dz]
        };
        let (right, left) = (side(1), side(3));
        let solid = |cell: [i32; 3]| {
            usize::from(is_normal_cube(self.world, cell))
                + usize::from(is_normal_cube(self.world, up(cell)))
        };
        let has_door = |cell: [i32; 3]| {
            block_at(self.world, cell).id() == block_id
                || block_at(self.world, up(cell)).id() == block_id
        };
        let hinge_right = (has_door(left) && !has_door(right)) || solid(right) > solid(left);
        let lower = BlockState::new(block_id, ((facing + 1) & 3) as u8);
        let upper = BlockState::new(block_id, 8 | u8::from(hinge_right));
        Placement::Placed {
            first: (at, lower),
            second: Some((up(at), upper)),
        }
    }

    fn seed(&self, crop: u16, soil: u16) -> Placement {
        let above = up(self.block);
        if self.face != FACE_UP
            || self.view.adventure
            || self.clicked().id() != soil
            || block_at(self.world, above).id() != AIR
        {
            return Placement::Declined;
        }
        Placement::Placed {
            first: (above, BlockState::new(crop, 0)),
            second: None,
        }
    }

    fn dust(&self) -> Placement {
        let (at, _) = self.target();
        if self.view.adventure
            || !is_replaceable(block_at(self.world, at))
            || !(has_solid_top(self.world, down(at))
                || block_at(self.world, down(at)).id() == GLOWSTONE)
        {
            return Placement::Declined;
        }
        Placement::Placed {
            first: (at, BlockState::new(REDSTONE_WIRE, 0)),
            second: None,
        }
    }

    fn ignite(&self) -> Placement {
        if self.view.adventure {
            return Placement::Declined;
        }
        Placement::Ignite {
            at: step(self.block, self.face),
        }
    }

    fn sign(&self) -> Placement {
        let clicked = self.clicked().id();
        let at = step(self.block, self.face);
        if self.face == FACE_DOWN
            || clicked == AIR
            || !blocks_movement(clicked)
            || self.view.adventure
            || !is_replaceable(block_at(self.world, at))
        {
            return Placement::Declined;
        }
        Placement::Swing
    }

    fn skull(&self) -> Placement {
        if self.face == FACE_DOWN || self.view.adventure {
            return Placement::Declined;
        }
        let clicked = self.clicked();
        let at = if is_replaceable(clicked) {
            self.block
        } else if blocks_movement(clicked.id()) {
            step(self.block, self.face)
        } else {
            return Placement::Declined;
        };
        if !is_replaceable(block_at(self.world, at)) {
            return Placement::Declined;
        }
        Placement::Swing
    }

    fn reed(&self, block_id: u16) -> Placement {
        if self.view.adventure {
            return Placement::Declined;
        }
        let (at, face) = self.target();
        let below = down(at);
        let supported = match block_id {
            92 => is_solid_material(self.world, below),
            93 | 149 => has_solid_top(self.world, below),
            SUGAR_CANE => {
                let base = block_at(self.world, below).id();
                base == SUGAR_CANE
                    || (matches!(base, 2 | 3 | 12)
                        && HORIZONTAL_OFFSETS.iter().any(|[dx, dz]| {
                            matches!(
                                block_at(self.world, [below[0] + dx, below[1], below[2] + dz]).id(),
                                8 | 9
                            )
                        }))
            }
            _ => true,
        };
        if !supported
            || !(0..WORLD_TOP).contains(&at[1])
            || is_blocked(self.world, at, block_id, self.player_box, self.blockers)
            || !is_replaceable(block_at(self.world, at))
        {
            return Placement::Swing;
        }
        let facing = usize::from(horizontal_facing(self.view.yaw));
        let meta = match block_id {
            93 | 149 => ((facing + 2) & 3) as u8,
            HOPPER => match face ^ 1 {
                FACE_UP => FACE_DOWN,
                other => other,
            },
            _ => 0,
        };
        Placement::Placed {
            first: (at, BlockState::new(block_id, meta)),
            second: None,
        }
    }
}

pub(crate) fn place(
    world: &World,
    stack: &ItemStack,
    block: [i32; 3],
    face: u8,
    view: &View,
    player_box: &Aabb,
    blockers: &[Aabb],
) -> Placement {
    if stack.count == 0 {
        return Placement::Declined;
    }
    let context = Context {
        world,
        stack,
        block,
        face: face.min(5),
        view,
        player_box,
        blockers,
    };
    let item = stack.item;
    if is_block_item(item) {
        return context.block_item();
    }
    if let Some(&(_, door)) = DOOR_ITEMS.iter().find(|(id, _)| *id == item) {
        return context.door(door);
    }
    if let Some(&(_, crop, soil)) = SEED_ITEMS.iter().find(|(id, _, _)| *id == item) {
        return context.seed(crop, soil);
    }
    if let Some(&(_, id)) = REED_ITEMS.iter().find(|(reed, _)| *reed == item) {
        return context.reed(id);
    }
    match item {
        REDSTONE_ITEM => context.dust(),
        FLINT_AND_STEEL => context.ignite(),
        SIGN => context.sign(),
        SKULL => context.skull(),
        BED | SPAWN_EGG => Placement::Swing,
        _ => Placement::Declined,
    }
}

const REDSTONE_ITEM: u16 = 331;

#[cfg(test)]
mod tests {
    use mako_world::{Column, ColumnPos};

    use super::*;

    const FLOOR: i32 = 60;
    const STONE: u16 = 1;

    fn world() -> World {
        let mut world = World::new();
        world.insert_column(ColumnPos { x: 0, z: 0 }, Column::empty());
        for x in 0..8 {
            for z in 0..8 {
                world.set_block(x, FLOOR, z, BlockState::new(STONE, 0));
            }
        }
        world.set_block(5, FLOOR + 1, 5, BlockState::new(STONE, 0));
        world
    }

    fn view(yaw: f32) -> View {
        View {
            eye: [20.0, 62.0, 20.0],
            yaw,
            cursor: [0.5, 1.0, 0.5],
            adventure: false,
        }
    }

    fn put(
        world: &World,
        item: u16,
        damage: i16,
        block: [i32; 3],
        face: u8,
        v: &View,
    ) -> Placement {
        let stack = ItemStack::new(item, 3, damage);
        let player = Aabb::new(100.0, 70.0, 100.0, 101.0, 72.0, 101.0);
        place(world, &stack, block, face, v, &player, &[])
    }

    fn placed(placement: Placement) -> (Cell, Option<Cell>) {
        match placement {
            Placement::Placed { first, second } => (first, second),
            other => panic!("not placed: {other:?}"),
        }
    }

    fn top() -> [i32; 3] {
        [2, FLOOR, 2]
    }

    fn post() -> [i32; 3] {
        [5, FLOOR + 1, 5]
    }

    #[test]
    fn stairs_face_the_player_and_flip_with_the_cursor() {
        let w = world();
        for (yaw, meta) in [(0.0, 2), (90.0, 1), (180.0, 3), (-90.0, 0)] {
            let (first, _) = placed(put(&w, 53, 0, top(), 1, &view(yaw)));
            assert_eq!(first, ([2, FLOOR + 1, 2], BlockState::new(53, meta)));
        }
        let mut high = view(0.0);
        high.cursor = [0.5, 0.75, 0.0];
        let (first, _) = placed(put(&w, 53, 0, post(), 4, &high));
        assert_eq!(first.0, [4, FLOOR + 1, 5]);
        assert_eq!(first.1.meta() & 4, 4);
        let (first, _) = placed(put(&w, 53, 0, top(), 0, &view(0.0)));
        assert_eq!(first.1.meta() & 4, 4);
        high.cursor[1] = 0.25;
        let (first, _) = placed(put(&w, 53, 0, post(), 4, &high));
        assert_eq!(first.1.meta() & 4, 0);
    }

    #[test]
    fn slabs_pick_a_half_and_merge_into_double_slabs() {
        let mut w = world();
        let mut v = view(0.0);
        let (first, _) = placed(put(&w, 44, 3, top(), 1, &v));
        assert_eq!(first.1, BlockState::new(44, 3));
        v.cursor[1] = 0.75;
        let (first, _) = placed(put(&w, 44, 3, post(), 4, &v));
        assert_eq!(first, ([4, FLOOR + 1, 5], BlockState::new(44, 3 | 8)));
        w.set_block(2, FLOOR + 1, 2, BlockState::new(44, 3));
        let (first, _) = placed(put(&w, 44, 3, [2, FLOOR + 1, 2], 1, &v));
        assert_eq!(first, ([2, FLOOR + 1, 2], BlockState::new(43, 3)));
        let (first, _) = placed(put(&w, 44, 4, [2, FLOOR + 1, 2], 1, &v));
        assert_eq!(first.0, [2, FLOOR + 2, 2]);
        assert_eq!(first.1.id(), 44);
        let (first, _) = placed(put(&w, 126, 1, [2, FLOOR + 1, 2], 4, &v));
        assert_eq!(first.0, [1, FLOOR + 1, 2]);
        w.set_block(1, FLOOR + 1, 2, BlockState::new(126, 1));
        let (first, _) = placed(put(&w, 126, 1, [2, FLOOR + 1, 2], 4, &v));
        assert_eq!(first, ([1, FLOOR + 1, 2], BlockState::new(125, 1)));
    }

    #[test]
    fn logs_follow_the_clicked_face() {
        let w = world();
        let v = view(0.0);
        for (face, meta) in [(1, 2), (0, 2), (2, 10), (3, 10), (4, 6), (5, 6)] {
            let block = if face < 2 { top() } else { post() };
            let (first, _) = placed(put(&w, 17, 2, block, face, &v));
            assert_eq!(first.1, BlockState::new(17, meta), "face {face}");
        }
        let (first, _) = placed(put(&w, 162, 1, post(), 5, &v));
        assert_eq!(first.1, BlockState::new(162, 5));
    }

    #[test]
    fn torches_use_the_side_or_fall_back() {
        let mut w = world();
        let v = view(0.0);
        let (first, _) = placed(put(&w, 50, 0, top(), 1, &v));
        assert_eq!(first, ([2, FLOOR + 1, 2], BlockState::new(50, 5)));
        w.set_block(3, FLOOR + 1, 2, BlockState::new(STONE, 0));
        let (first, _) = placed(put(&w, 50, 0, [3, FLOOR + 1, 2], 4, &v));
        assert_eq!(first, ([2, FLOOR + 1, 2], BlockState::new(50, 2)));
        let (first, _) = placed(put(&w, 76, 0, [3, FLOOR + 1, 2], 5, &v));
        assert_eq!(first.1.id(), 76);
        assert_eq!(put(&w, 50, 0, [5, FLOOR + 3, 5], 1, &v), Placement::Refused);
        assert_eq!(put(&w, 50, 0, [5, FLOOR + 3, 5], 2, &v), Placement::Refused);
    }

    #[test]
    fn ladders_need_a_wall_and_face_away_from_it() {
        let mut w = world();
        let v = view(0.0);
        assert_eq!(put(&w, 65, 0, top(), 1, &v), Placement::Refused);
        w.set_block(2, FLOOR + 1, 2, BlockState::new(STONE, 0));
        let (first, _) = placed(put(&w, 65, 0, [2, FLOOR + 1, 2], 3, &v));
        assert_eq!(first, ([2, FLOOR + 1, 3], BlockState::new(65, 3)));
        w.set_block(3, FLOOR + 2, 2, BlockState::new(STONE, 0));
        let (first, _) = placed(put(&w, 65, 0, [2, FLOOR + 1, 2], 1, &v));
        assert_eq!(first, ([2, FLOOR + 2, 2], BlockState::new(65, 4)));
    }

    #[test]
    fn furnaces_chests_and_pistons_face_the_player() {
        let w = world();
        for (yaw, meta) in [(0.0, 2), (90.0, 5), (180.0, 3), (-90.0, 4)] {
            for item in [61, 54, 146, 130] {
                let (first, _) = placed(put(&w, item, 0, top(), 1, &view(yaw)));
                assert_eq!(first.1, BlockState::new(item, meta));
            }
            let (first, _) = placed(put(&w, 29, 0, top(), 1, &view(yaw)));
            assert_eq!(first.1, BlockState::new(29, meta));
        }
        let mut above = view(0.0);
        above.eye = [2.5, 66.0, 2.5];
        let (first, _) = placed(put(&w, 33, 0, top(), 1, &above));
        assert_eq!(first.1, BlockState::new(33, 1));
        above.eye = [2.5, 55.0, 2.5];
        let (first, _) = placed(put(&w, 23, 0, top(), 1, &above));
        assert_eq!(first.1, BlockState::new(23, 0));
        above.eye = [9.5, 66.0, 2.5];
        let (first, _) = placed(put(&w, 158, 0, top(), 1, &above));
        assert_eq!(first.1, BlockState::new(158, 2));
    }

    #[test]
    fn chests_refuse_a_third_neighbour() {
        let mut w = world();
        let v = view(0.0);
        w.set_block(1, FLOOR + 1, 2, BlockState::new(54, 2));
        let (first, _) = placed(put(&w, 54, 0, top(), 1, &v));
        assert_eq!(first.0, [2, FLOOR + 1, 2]);
        w.set_block(3, FLOOR + 1, 2, BlockState::new(54, 2));
        assert_eq!(put(&w, 54, 0, top(), 1, &v), Placement::Refused);
        let mut w = world();
        w.set_block(1, FLOOR + 1, 2, BlockState::new(54, 2));
        w.set_block(0, FLOOR + 1, 2, BlockState::new(54, 2));
        assert_eq!(put(&w, 54, 0, top(), 1, &v), Placement::Refused);
    }

    #[test]
    fn doors_need_the_top_face_and_pick_a_hinge() {
        let mut w = world();
        let v = view(0.0);
        let (first, second) = placed(put(&w, 324, 0, top(), 1, &v));
        assert_eq!(first, ([2, FLOOR + 1, 2], BlockState::new(64, 1)));
        assert_eq!(second, Some(([2, FLOOR + 2, 2], BlockState::new(64, 8))));
        assert_eq!(put(&w, 324, 0, top(), 2, &v), Placement::Declined);
        w.set_block(1, FLOOR + 1, 2, BlockState::new(STONE, 0));
        w.set_block(1, FLOOR + 2, 2, BlockState::new(STONE, 0));
        let (_, second) = placed(put(&w, 324, 0, top(), 1, &v));
        assert_eq!(second.map(|s| s.1.meta()), Some(9));
        let (first, _) = placed(put(&w, 330, 0, top(), 1, &view(-90.0)));
        assert_eq!(first.1, BlockState::new(71, 0));
        let (first, _) = placed(put(&w, 431, 0, top(), 1, &view(180.0)));
        assert_eq!(first.1, BlockState::new(197, 3));
        assert_eq!(put(&w, 324, 0, [2, 255, 2], 1, &v), Placement::Declined);
    }

    #[test]
    fn seeds_go_on_their_soil_only() {
        let mut w = world();
        let v = view(0.0);
        assert_eq!(put(&w, 295, 0, top(), 1, &v), Placement::Declined);
        w.set_block(2, FLOOR, 2, BlockState::new(FARMLAND, 7));
        let (first, _) = placed(put(&w, 295, 0, top(), 1, &v));
        assert_eq!(first, ([2, FLOOR + 1, 2], BlockState::new(59, 0)));
        assert_eq!(put(&w, 295, 0, top(), 2, &v), Placement::Declined);
        assert_eq!(put(&w, 372, 0, top(), 1, &v), Placement::Declined);
        w.set_block(2, FLOOR, 2, BlockState::new(SOUL_SAND, 0));
        let (first, _) = placed(put(&w, 372, 0, top(), 1, &v));
        assert_eq!(first.1.id(), 115);
    }

    #[test]
    fn signs_and_beds_only_swing_on_the_client() {
        let w = world();
        let v = view(0.0);
        assert_eq!(put(&w, 323, 0, top(), 1, &v), Placement::Swing);
        assert_eq!(put(&w, 323, 0, top(), 0, &v), Placement::Declined);
        assert_eq!(put(&w, 355, 0, top(), 2, &v), Placement::Swing);
        assert_eq!(put(&w, 383, 90, top(), 1, &v), Placement::Swing);
        assert_eq!(put(&w, 397, 0, top(), 1, &v), Placement::Swing);
        assert_eq!(put(&w, 397, 0, top(), 0, &v), Placement::Declined);
        let mut blocked = world();
        blocked.set_block(2, FLOOR + 1, 2, BlockState::new(STONE, 0));
        assert_eq!(put(&blocked, 397, 0, top(), 1, &v), Placement::Declined);
    }

    #[test]
    fn flint_and_steel_lights_the_cell_next_to_the_face() {
        let w = world();
        let v = view(0.0);
        assert_eq!(
            put(&w, 259, 0, top(), 1, &v),
            Placement::Ignite {
                at: [2, FLOOR + 1, 2]
            }
        );
        let mut adventure = view(0.0);
        adventure.adventure = true;
        assert_eq!(put(&w, 259, 0, top(), 1, &adventure), Placement::Declined);
    }

    #[test]
    fn redstone_dust_needs_a_solid_top() {
        let w = world();
        let v = view(0.0);
        let (first, _) = placed(put(&w, 331, 0, top(), 1, &v));
        assert_eq!(first, ([2, FLOOR + 1, 2], BlockState::new(55, 0)));
        assert_eq!(
            put(&w, 331, 0, [2, FLOOR + 5, 2], 1, &v),
            Placement::Declined
        );
    }

    #[test]
    fn reed_items_swing_when_they_cannot_stand() {
        let mut w = world();
        let v = view(180.0);
        let (first, _) = placed(put(&w, 356, 0, top(), 1, &v));
        assert_eq!(first, ([2, FLOOR + 1, 2], BlockState::new(93, 0)));
        let (first, _) = placed(put(&w, 354, 0, top(), 1, &v));
        assert_eq!(first.1, BlockState::new(92, 0));
        let (first, _) = placed(put(&w, 410, 0, post(), 5, &v));
        assert_eq!(first, ([6, FLOOR + 1, 5], BlockState::new(154, 4)));
        let (first, _) = placed(put(&w, 410, 0, post(), 1, &v));
        assert_eq!(first.1, BlockState::new(154, 0));
        assert_eq!(put(&w, 338, 0, top(), 1, &v), Placement::Swing);
        w.set_block(3, FLOOR, 2, BlockState::new(9, 0));
        w.set_block(2, FLOOR, 2, BlockState::new(12, 0));
        let (first, _) = placed(put(&w, 338, 0, top(), 1, &v));
        assert_eq!(first.1.id(), 83);
    }

    #[test]
    fn entities_block_solid_blocks_but_not_torches() {
        let w = world();
        let v = view(0.0);
        let stack = ItemStack::new(STONE, 3, 0);
        let cell = Aabb::new(2.2, 61.0, 2.2, 2.8, 62.8, 2.8);
        let blocked = place(&w, &stack, top(), 1, &v, &cell, &[]);
        assert_eq!(blocked, Placement::Refused);
        let stack = ItemStack::new(50, 3, 0);
        assert!(matches!(
            place(&w, &stack, top(), 1, &v, &cell, &[]),
            Placement::Placed { .. }
        ));
        let boat = Aabb::new(1.5, 61.0, 1.5, 3.0, 61.6, 3.0);
        let stack = ItemStack::new(STONE, 3, 0);
        assert_eq!(
            place(
                &w,
                &stack,
                top(),
                1,
                &v,
                &Aabb::new(50.0, 70.0, 50.0, 51.0, 72.0, 51.0),
                &[boat]
            ),
            Placement::Refused
        );
    }

    #[test]
    fn adventure_mode_declines_after_the_check() {
        let w = world();
        let mut v = view(0.0);
        v.adventure = true;
        assert_eq!(put(&w, STONE, 0, top(), 1, &v), Placement::Declined);
        assert_eq!(put(&w, 44, 0, top(), 1, &v), Placement::Declined);
        assert_eq!(put(&w, 50, 0, [5, FLOOR + 3, 5], 1, &v), Placement::Refused);
    }

    #[test]
    fn height_limit_allows_the_swing_without_placing_above_the_world() {
        let mut w = world();
        w.set_block(2, 255, 2, BlockState::new(STONE, 0));
        let v = view(0.0);
        assert_eq!(put(&w, STONE, 0, [2, 255, 2], 1, &v), Placement::Swing);
        assert!(matches!(
            put(&w, STONE, 0, [2, 254, 2], 1, &v),
            Placement::Placed { .. }
        ));
    }

    #[test]
    fn levers_and_buttons_need_a_support_and_pick_the_orientation() {
        let mut w = world();
        let v = view(0.0);
        let (first, _) = placed(put(&w, 69, 0, top(), 1, &v));
        assert_eq!(first, ([2, FLOOR + 1, 2], BlockState::new(69, 5)));
        let (first, _) = placed(put(&w, 69, 0, top(), 1, &view(90.0)));
        assert_eq!(first.1, BlockState::new(69, 6));
        w.set_block(2, FLOOR + 2, 2, BlockState::new(STONE, 0));
        let (first, _) = placed(put(&w, 69, 0, [2, FLOOR + 2, 2], 0, &view(90.0)));
        assert_eq!(first.1, BlockState::new(69, 0));
        let (first, _) = placed(put(&w, 77, 0, [2, FLOOR + 2, 2], 4, &v));
        assert_eq!(first, ([1, FLOOR + 2, 2], BlockState::new(77, 2)));
        assert_eq!(put(&w, 77, 0, [5, FLOOR + 3, 5], 2, &v), Placement::Refused);
    }
}
