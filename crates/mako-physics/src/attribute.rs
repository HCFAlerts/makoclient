pub const OP_ADD: u8 = 0;
pub const OP_ADD_BASE: u8 = 1;
pub const OP_MULTIPLY: u8 = 2;

pub const MOVEMENT_SPEED_KEY: &str = "generic.movementSpeed";
pub const MAX_HEALTH_KEY: &str = "generic.maxHealth";

pub const SPRINT_UUID: u128 = 0x662a6b8d_da3e_4c1c_8813_96ea6097278d;
pub const SPEED_POTION_UUID: u128 = 0x91aeaa56_376b_4498_935b_2f7f68070635;
pub const SLOWNESS_POTION_UUID: u128 = 0x7107de5e_7ce8_4030_940e_514c1f160890;

const PLAYER_MOVEMENT_SPEED: f64 = 0.10000000149011612;
const DEFAULT_MAX_HEALTH: f64 = 20.0;
const MAX_HEALTH_LIMIT: f64 = 1024.0;
const JAVA_SET_CAPACITY: usize = 16;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Modifier {
    pub uuid: u128,
    pub amount: f64,
    pub operation: u8,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Attribute {
    pub base: f64,
    min: f64,
    max: f64,
    modifiers: Vec<Modifier>,
}

fn java_hash(uuid: u128) -> u32 {
    let most = (uuid >> 64) as u64;
    let least = uuid as u64;
    let hilo = most ^ least;
    let h = ((hilo >> 32) as u32) ^ (hilo as u32);
    h ^ (h >> 16)
}

fn grown_capacity(len: usize) -> usize {
    let mut capacity = JAVA_SET_CAPACITY;
    while len * 4 > capacity * 3 {
        capacity *= 2;
    }
    capacity
}

fn copy_capacity(len: usize) -> usize {
    let wanted = ((len as f32 / 0.75f32) as usize + 1).max(JAVA_SET_CAPACITY);
    wanted.next_power_of_two()
}

fn sort_by_bucket(modifiers: &mut [Modifier], capacity: usize) {
    let mask = (capacity - 1) as u32;
    modifiers.sort_by_key(|m| java_hash(m.uuid) & mask);
}

impl Attribute {
    pub fn new(base: f64, min: f64, max: f64) -> Self {
        Self {
            base,
            min,
            max,
            modifiers: Vec::new(),
        }
    }

    pub fn movement_speed() -> Self {
        Self::new(PLAYER_MOVEMENT_SPEED, 0.0, f64::MAX)
    }

    pub fn max_health() -> Self {
        Self::new(DEFAULT_MAX_HEALTH, 0.0, MAX_HEALTH_LIMIT)
    }

    pub fn get(&self, uuid: u128) -> Option<&Modifier> {
        self.modifiers.iter().find(|m| m.uuid == uuid)
    }

    pub fn remove(&mut self, uuid: u128) {
        self.modifiers.retain(|m| m.uuid != uuid);
    }

    pub fn apply(&mut self, modifier: Modifier) {
        self.remove(modifier.uuid);
        self.modifiers.push(modifier);
    }

    pub fn replace(&mut self, base: f64, modifiers: impl IntoIterator<Item = Modifier>) {
        self.base = base;
        self.modifiers.clear();
        for modifier in modifiers {
            if self.get(modifier.uuid).is_none() {
                self.modifiers.push(modifier);
            }
        }
    }

    fn by_operation(&self, operation: u8, keep: &impl Fn(u128) -> bool) -> Vec<Modifier> {
        let mut picked: Vec<Modifier> = self
            .modifiers
            .iter()
            .filter(|m| m.operation == operation && keep(m.uuid))
            .copied()
            .collect();
        let len = picked.len();
        if len > 1 {
            sort_by_bucket(&mut picked, grown_capacity(len));
            sort_by_bucket(&mut picked, copy_capacity(len));
        }
        picked
    }

    pub fn value(&self) -> f64 {
        self.value_where(|_| true)
    }

    pub fn value_where(&self, keep: impl Fn(u128) -> bool) -> f64 {
        let mut base = self.base;
        for m in self.by_operation(OP_ADD, &keep) {
            base += m.amount;
        }
        let mut value = base;
        for m in self.by_operation(OP_ADD_BASE, &keep) {
            value += base * m.amount;
        }
        for m in self.by_operation(OP_MULTIPLY, &keep) {
            value *= 1.0 + m.amount;
        }
        value.clamp(self.min, self.max)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn multiply(uuid: u128, amount: f64) -> Modifier {
        Modifier {
            uuid,
            amount,
            operation: OP_MULTIPLY,
        }
    }

    #[test]
    fn uuid_hash_matches_java() {
        assert_eq!(java_hash(SPRINT_UUID) & 15, 6);
        assert_eq!(java_hash(SPEED_POTION_UUID) & 15, 13);
        assert_eq!(java_hash(SLOWNESS_POTION_UUID) & 15, 5);
        assert_eq!(java_hash(1), 1);
        assert_eq!(java_hash(1 << 64), 1);
        assert_eq!(java_hash(1 << 32), 1);
        assert_eq!(java_hash(1 << 16), 0x0001_0001);
    }

    #[test]
    fn operations_apply_in_vanilla_order() {
        let mut attribute = Attribute::new(0.1, 0.0, f64::MAX);
        attribute.apply(multiply(3, 0.5));
        attribute.apply(Modifier {
            uuid: 2,
            amount: 0.2,
            operation: OP_ADD_BASE,
        });
        attribute.apply(Modifier {
            uuid: 1,
            amount: 0.05,
            operation: OP_ADD,
        });
        attribute.apply(Modifier {
            uuid: 4,
            amount: 1.0,
            operation: OP_ADD_BASE,
        });
        let base = 0.1 + 0.05;
        let mut expected = base;
        expected += base * 0.2;
        expected += base * 1.0;
        expected *= 1.0 + 0.5;
        assert_eq!(attribute.value(), expected);
    }

    #[test]
    fn multipliers_follow_the_java_hash_set_order() {
        let mut attribute = Attribute::movement_speed();
        attribute.apply(multiply(SPEED_POTION_UUID, 0.20000000298023224 * 2.0));
        attribute.apply(multiply(SPRINT_UUID, 0.30000001192092896));
        attribute.apply(multiply(SLOWNESS_POTION_UUID, -0.15000000596046448 * 3.0));
        let order: Vec<u128> = attribute
            .by_operation(OP_MULTIPLY, &|_| true)
            .iter()
            .map(|m| m.uuid)
            .collect();
        assert_eq!(
            order,
            vec![SLOWNESS_POTION_UUID, SPRINT_UUID, SPEED_POTION_UUID]
        );
        let mut expected = 0.10000000149011612;
        expected *= 1.0 + -0.15000000596046448 * 3.0;
        expected *= 1.0 + 0.30000001192092896;
        expected *= 1.0 + 0.20000000298023224 * 2.0;
        assert_eq!(attribute.value(), expected);
    }

    #[test]
    fn colliding_buckets_keep_insertion_order() {
        let mut attribute = Attribute::new(1.0, 0.0, f64::MAX);
        attribute.apply(multiply(17, 0.1));
        attribute.apply(multiply(1, 0.2));
        attribute.apply(multiply(2, 0.3));
        let order: Vec<u128> = attribute
            .by_operation(OP_MULTIPLY, &|_| true)
            .iter()
            .map(|m| m.uuid)
            .collect();
        assert_eq!(order, vec![17, 1, 2]);
    }

    #[test]
    fn large_sets_use_the_grown_table() {
        assert_eq!(grown_capacity(12), 16);
        assert_eq!(grown_capacity(13), 32);
        assert_eq!(copy_capacity(11), 16);
        assert_eq!(copy_capacity(12), 32);
        let mut attribute = Attribute::new(1.0, 0.0, f64::MAX);
        for uuid in [16u128, 0, 17, 1] {
            attribute.apply(multiply(uuid, 0.0));
        }
        for uuid in 100..110u128 {
            attribute.apply(multiply(uuid, 0.0));
        }
        let order: Vec<u128> = attribute
            .by_operation(OP_MULTIPLY, &|_| true)
            .iter()
            .map(|m| m.uuid)
            .collect();
        let mut expected = vec![0, 1];
        expected.extend(100..110u128);
        expected.extend([16, 17]);
        assert_eq!(order, expected);
    }

    #[test]
    fn replace_keeps_the_first_duplicate_and_clamps() {
        let mut health = Attribute::max_health();
        assert_eq!(health.value(), 20.0);
        health.replace(
            30.0,
            [
                Modifier {
                    uuid: 9,
                    amount: 2000.0,
                    operation: OP_ADD,
                },
                Modifier {
                    uuid: 9,
                    amount: 1.0,
                    operation: OP_ADD,
                },
            ],
        );
        assert_eq!(health.modifiers.len(), 1);
        assert_eq!(health.value(), 1024.0);
        health.replace(-5.0, []);
        assert_eq!(health.value(), 0.0);
    }

    #[test]
    fn apply_replaces_and_remove_drops_by_uuid() {
        let mut speed = Attribute::movement_speed();
        speed.apply(multiply(SPRINT_UUID, 0.30000001192092896));
        speed.apply(multiply(SPRINT_UUID, 0.30000001192092896));
        assert_eq!(speed.modifiers.len(), 1);
        assert_eq!(
            speed.value(),
            0.10000000149011612 * (1.0 + 0.30000001192092896)
        );
        speed.remove(SPRINT_UUID);
        assert_eq!(speed.value(), 0.10000000149011612);
    }
}
