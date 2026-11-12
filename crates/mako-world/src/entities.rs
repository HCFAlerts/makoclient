use rustc_hash::FxHashMap;

pub const MAX_ENTITIES: usize = 1 << 16;
pub const FLAG_SNEAKING: u8 = 0x02;
pub const FLAG_INVISIBLE: u8 = 0x20;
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
pub struct Entity {
    pub kind: EntityKind,
    pub pos: FixedPos,
    pub yaw: i8,
    pub pitch: i8,
    pub head_yaw: i8,
    pub on_ground: bool,
    pub flags: u8,
    pub skin_parts: u8,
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
        }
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
        }
    }

    pub fn look(&mut self, id: i32, yaw: i8, pitch: i8, on_ground: bool) {
        if let Some(e) = self.by_id.get_mut(&id) {
            e.yaw = yaw;
            e.pitch = pitch;
            e.on_ground = on_ground;
        }
    }

    pub fn teleport(&mut self, id: i32, pos: FixedPos, yaw: i8, pitch: i8, on_ground: bool) {
        if let Some(e) = self.by_id.get_mut(&id) {
            e.pos = pos;
            e.yaw = yaw;
            e.pitch = pitch;
            e.on_ground = on_ground;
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
