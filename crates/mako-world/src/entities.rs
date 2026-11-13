use rustc_hash::FxHashMap;

use crate::inventory::ItemStack;

pub const MAX_ENTITIES: usize = 1 << 16;
pub const FLAG_SNEAKING: u8 = 0x02;
pub const FLAG_USING_ITEM: u8 = 0x10;
pub const FLAG_INVISIBLE: u8 = 0x20;
pub const EQUIPMENT_SLOTS: usize = 5;
pub const SLOT_HELD: usize = 0;
pub const SLOT_BOOTS: usize = 1;
pub const SLOT_LEGGINGS: usize = 2;
pub const SLOT_CHESTPLATE: usize = 3;
pub const SLOT_HELMET: usize = 4;
pub const SKIN_PART_CAPE: u8 = 0x01;
pub const SKIN_PARTS_ALL: u8 = 0x7f;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntityKind {
    Player { uuid: u128 },
    Object { kind: u8, data: i32 },
    Mob { kind: u8 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FixedPos {
    pub x: i32,
    pub y: i32,
    pub z: i32,
}

impl FixedPos {
    pub fn to_blocks(self) -> (f64, f64, f64) {
        (
            f64::from(self.x) / 32.0,
            f64::from(self.y) / 32.0,
            f64::from(self.z) / 32.0,
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Worn {
    pub item: u16,
    pub damage: i16,
    pub dye: Option<u32>,
    pub enchanted: bool,
}

impl Worn {
    pub fn from_stack(stack: &ItemStack) -> Self {
        Self {
            item: stack.item,
            damage: stack.damage,
            dye: stack.dye,
            enchanted: !stack.enchantments.is_empty(),
        }
    }

    pub fn plain(item: u16) -> Self {
        Self {
            item,
            damage: 0,
            dye: None,
            enchanted: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Entity {
    pub kind: EntityKind,
    pub pos: FixedPos,
    pub yaw: i8,
    pub pitch: i8,
    pub head_yaw: i8,
    pub on_ground: bool,
    pub flags: u8,
    pub skin_parts: u8,
    pub equipment: [Option<Worn>; EQUIPMENT_SLOTS],
    pub velocity: [i16; 3],
    pub velocity_updates: u8,
    pub moves: u8,
    pub looks: u8,
    pub teleports: u8,
}

impl Entity {
    pub fn new(kind: EntityKind, pos: FixedPos, yaw: i8, pitch: i8) -> Self {
        Self {
            kind,
            pos,
            yaw,
            pitch,
            head_yaw: yaw,
            on_ground: false,
            flags: 0,
            skin_parts: 0,
            equipment: [None; EQUIPMENT_SLOTS],
            velocity: [0; 3],
            velocity_updates: 0,
            moves: 0,
            looks: 0,
            teleports: 0,
        }
    }

    pub fn is_using_item(&self) -> bool {
        self.flags & FLAG_USING_ITEM != 0
    }

    pub fn yaw_degrees(&self) -> f32 {
        angle_degrees(self.yaw)
    }

    pub fn pitch_degrees(&self) -> f32 {
        angle_degrees(self.pitch)
    }

    pub fn head_yaw_degrees(&self) -> f32 {
        angle_degrees(self.head_yaw)
    }

    pub fn is_sneaking(&self) -> bool {
        self.flags & FLAG_SNEAKING != 0
    }

    pub fn is_invisible(&self) -> bool {
        self.flags & FLAG_INVISIBLE != 0
    }
}

pub fn angle_degrees(angle: i8) -> f32 {
    f32::from(angle) * 360.0 / 256.0
}

#[derive(Debug, Default)]
pub struct Entities {
    by_id: FxHashMap<i32, Entity>,
}

impl Entities {
    pub fn spawn(&mut self, id: i32, entity: Entity) -> bool {
        if self.by_id.len() >= MAX_ENTITIES && !self.by_id.contains_key(&id) {
            return false;
        }
        self.by_id.insert(id, entity);
        true
    }

    pub fn remove(&mut self, id: i32) -> Option<Entity> {
        self.by_id.remove(&id)
    }

    pub fn clear(&mut self) {
        self.by_id.clear();
    }

    pub fn get(&self, id: i32) -> Option<&Entity> {
        self.by_id.get(&id)
    }

    pub fn iter(&self) -> impl Iterator<Item = (&i32, &Entity)> {
        self.by_id.iter()
    }

    pub fn len(&self) -> usize {
        self.by_id.len()
    }

    pub fn is_empty(&self) -> bool {
        self.by_id.is_empty()
    }

    pub fn move_relative(&mut self, id: i32, delta: [i8; 3], on_ground: bool) {
        if let Some(e) = self.by_id.get_mut(&id) {
            e.pos.x = e.pos.x.wrapping_add(i32::from(delta[0]));
            e.pos.y = e.pos.y.wrapping_add(i32::from(delta[1]));
            e.pos.z = e.pos.z.wrapping_add(i32::from(delta[2]));
            e.on_ground = on_ground;
            e.moves = e.moves.wrapping_add(1);
        }
    }

    pub fn look(&mut self, id: i32, yaw: i8, pitch: i8, on_ground: bool) {
        if let Some(e) = self.by_id.get_mut(&id) {
            e.yaw = yaw;
            e.pitch = pitch;
            e.on_ground = on_ground;
            e.looks = e.looks.wrapping_add(1);
        }
    }

    pub fn teleport(&mut self, id: i32, pos: FixedPos, yaw: i8, pitch: i8, on_ground: bool) {
        if let Some(e) = self.by_id.get_mut(&id) {
            e.pos = pos;
            e.yaw = yaw;
            e.pitch = pitch;
            e.on_ground = on_ground;
            e.teleports = e.teleports.wrapping_add(1);
        }
    }

    pub fn head_look(&mut self, id: i32, head_yaw: i8) {
        if let Some(e) = self.by_id.get_mut(&id) {
            e.head_yaw = head_yaw;
        }
    }

    pub fn set_flags(&mut self, id: i32, flags: u8) {
        if let Some(e) = self.by_id.get_mut(&id) {
            e.flags = flags;
        }
    }

    pub fn set_skin_parts(&mut self, id: i32, parts: u8) {
        if let Some(e) = self.by_id.get_mut(&id) {
            e.skin_parts = parts;
        }
    }

    pub fn set_velocity(&mut self, id: i32, velocity: [i16; 3]) {
        if let Some(e) = self.by_id.get_mut(&id) {
            e.velocity = velocity;
            e.velocity_updates = e.velocity_updates.wrapping_add(1);
        }
    }

    pub fn set_equipment(&mut self, id: i32, slot: i16, worn: Option<Worn>) -> bool {
        let Ok(slot) = usize::try_from(slot) else {
            return false;
        };
        match self
            .by_id
            .get_mut(&id)
            .and_then(|e| e.equipment.get_mut(slot))
        {
            Some(place) => {
                *place = worn;
                true
            }
            None => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn zombie_at(x: i32, y: i32, z: i32) -> Entity {
        Entity::new(EntityKind::Mob { kind: 54 }, FixedPos { x, y, z }, 64, -32)
    }

    #[test]
    fn fixed_point_positions_are_thirty_seconds() {
        let pos = FixedPos {
            x: 48,
            y: -16,
            z: 2048,
        };
        assert_eq!(pos.to_blocks(), (1.5, -0.5, 64.0));
    }

    #[test]
    fn byte_angles_map_to_degrees() {
        assert_eq!(angle_degrees(64), 90.0);
        assert_eq!(angle_degrees(-128), -180.0);
        let e = zombie_at(0, 0, 0);
        assert_eq!((e.yaw_degrees(), e.pitch_degrees()), (90.0, -45.0));
        assert_eq!(e.head_yaw_degrees(), 90.0);
    }

    #[test]
    fn moves_look_teleport_and_remove() {
        let mut entities = Entities::default();
        assert!(entities.spawn(7, zombie_at(32, 64 * 32, -32)));
        entities.move_relative(7, [16, -32, 127], true);
        let e = entities.get(7).unwrap();
        assert_eq!(
            e.pos,
            FixedPos {
                x: 48,
                y: 2016,
                z: 95
            }
        );
        assert!(e.on_ground);

        entities.look(7, -64, 10, false);
        entities.head_look(7, 5);
        let e = entities.get(7).unwrap();
        assert_eq!(
            (e.yaw, e.pitch, e.head_yaw, e.on_ground),
            (-64, 10, 5, false)
        );

        entities.set_flags(7, FLAG_SNEAKING);
        assert!(entities.get(7).unwrap().is_sneaking());
        entities.set_flags(7, FLAG_INVISIBLE);
        let e = entities.get(7).unwrap();
        assert!(e.is_invisible() && !e.is_sneaking());

        entities.teleport(7, FixedPos { x: 1, y: 2, z: 3 }, 0, 0, true);
        assert_eq!(entities.get(7).unwrap().pos, FixedPos { x: 1, y: 2, z: 3 });

        entities.move_relative(99, [1, 1, 1], true);
        assert!(entities.get(99).is_none());
        assert_eq!(entities.len(), 1);
        assert!(entities.remove(7).is_some());
        assert!(entities.is_empty());
    }

    #[test]
    fn equipment_is_stored_per_slot_and_rejects_bad_slots() {
        let mut entities = Entities::default();
        entities.spawn(3, zombie_at(0, 0, 0));
        let mut stack = ItemStack::new(298, 1, 0);
        stack.dye = Some(0x112233);
        assert!(entities.set_equipment(3, SLOT_HELMET as i16, Some(Worn::from_stack(&stack))));
        assert!(entities.set_equipment(3, SLOT_HELD as i16, Some(Worn::plain(276))));
        let e = entities.get(3).unwrap();
        assert_eq!(e.equipment[SLOT_HELMET].unwrap().dye, Some(0x112233));
        assert_eq!(e.equipment[SLOT_HELD].unwrap().item, 276);
        assert!(e.equipment[SLOT_BOOTS].is_none());
        assert!(entities.set_equipment(3, SLOT_HELD as i16, None));
        assert!(entities.get(3).unwrap().equipment[SLOT_HELD].is_none());
        assert!(!entities.set_equipment(3, 5, None));
        assert!(!entities.set_equipment(3, -1, None));
        assert!(!entities.set_equipment(9, 0, None));
    }

    #[test]
    fn the_using_item_flag_is_bit_four() {
        let mut entities = Entities::default();
        entities.spawn(1, zombie_at(0, 0, 0));
        entities.set_flags(1, FLAG_USING_ITEM);
        assert!(entities.get(1).unwrap().is_using_item());
        entities.set_flags(1, FLAG_SNEAKING);
        assert!(!entities.get(1).unwrap().is_using_item());
    }

    #[test]
    fn velocity_updates_are_counted_even_when_unchanged() {
        let mut entities = Entities::default();
        entities.spawn(4, zombie_at(0, 0, 0));
        entities.set_velocity(4, [800, -400, 0]);
        entities.set_velocity(4, [800, -400, 0]);
        let e = entities.get(4).unwrap();
        assert_eq!((e.velocity, e.velocity_updates), ([800, -400, 0], 2));
        entities.set_velocity(9, [1, 1, 1]);
        assert!(entities.get(9).is_none());
    }

    #[test]
    fn moves_looks_and_teleports_are_counted() {
        let mut entities = Entities::default();
        entities.spawn(4, zombie_at(0, 0, 0));
        entities.move_relative(4, [0, 0, 0], false);
        entities.look(4, 1, 2, false);
        entities.look(4, 1, 2, false);
        entities.teleport(4, FixedPos { x: 1, y: 2, z: 3 }, 0, 0, true);
        let e = entities.get(4).unwrap();
        assert_eq!((e.moves, e.looks, e.teleports), (1, 2, 1));
    }

    #[test]
    fn respawning_an_id_replaces_the_entity() {
        let mut entities = Entities::default();
        entities.spawn(1, zombie_at(0, 0, 0));
        entities.spawn(1, zombie_at(32, 32, 32));
        assert_eq!(entities.len(), 1);
        assert_eq!(entities.get(1).unwrap().pos.x, 32);
    }

    #[test]
    fn store_is_bounded() {
        let mut entities = Entities::default();
        for id in 0..MAX_ENTITIES as i32 {
            assert!(entities.spawn(id, zombie_at(0, 0, 0)));
        }
        assert!(!entities.spawn(-1, zombie_at(0, 0, 0)));
        assert!(entities.spawn(0, zombie_at(32, 0, 0)));
        assert_eq!(entities.len(), MAX_ENTITIES);
    }
}
