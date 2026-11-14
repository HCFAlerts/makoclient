#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EntitySize {
    pub width: f32,
    pub height: f32,
    pub border: f32,
    pub targetable: bool,
    pub fixed: bool,
}

const BORDER: f32 = 0.1;

const fn solid(width: f32, height: f32, fixed: bool) -> Option<EntitySize> {
    Some(EntitySize {
        width,
        height,
        border: BORDER,
        targetable: true,
        fixed,
    })
}

const fn passive(width: f32, height: f32) -> Option<EntitySize> {
    Some(EntitySize {
        width,
        height,
        border: BORDER,
        targetable: false,
        fixed: true,
    })
}

const fn inert(width: f32, border: f32) -> Option<EntitySize> {
    Some(EntitySize {
        width,
        height: width,
        border,
        targetable: false,
        fixed: true,
    })
}

const fn fireball(width: f32) -> Option<EntitySize> {
    Some(EntitySize {
        width,
        height: width,
        border: 1.0,
        targetable: true,
        fixed: true,
    })
}

const fn build_mobs() -> [Option<EntitySize>; 256] {
    let mut t = [None; 256];
    t[50] = solid(0.6, 1.8, true);
    t[51] = solid(0.6, 1.8, false);
    t[52] = solid(1.4, 0.9, true);
    t[53] = solid(0.6f32 * 6.0, 1.8f32 * 6.0, true);
    t[54] = solid(0.6, 1.95, false);
    t[56] = solid(4.0, 4.0, true);
    t[57] = solid(0.6, 1.95, false);
    t[58] = solid(0.6, 2.9, true);
    t[59] = solid(0.7, 0.5, true);
    t[60] = solid(0.4, 0.3, true);
    t[61] = solid(0.6, 1.8, true);
    t[64] = solid(0.9, 3.5, true);
    t[65] = solid(0.5, 0.9, true);
    t[66] = solid(0.6, 1.95, true);
    t[67] = solid(0.4, 0.3, true);
    t[68] = solid(0.85, 0.85, false);
    t[90] = solid(0.9, 0.9, false);
    t[91] = solid(0.9, 1.3, false);
    t[92] = solid(0.9, 1.3, false);
    t[93] = solid(0.4, 0.7, false);
    t[94] = solid(0.95, 0.95, true);
    t[95] = solid(0.6, 0.8, false);
    t[96] = solid(0.9, 1.3, false);
    t[97] = solid(0.7, 1.9, true);
    t[98] = solid(0.6, 0.7, false);
    t[99] = solid(1.4, 2.9, true);
    t[100] = solid(1.4, 1.6, false);
    t[101] = solid(0.6, 0.7, false);
    t[120] = solid(0.6, 1.8, false);
    t
}

const fn build_objects() -> [Option<EntitySize>; 256] {
    let mut t = [None; 256];
    t[1] = solid(1.5, 0.6, true);
    t[10] = solid(0.98, 0.7, true);
    t[50] = passive(0.98, 0.98);
    t[51] = solid(2.0, 2.0, true);
    t[60] = passive(0.5, 0.5);
    t[61] = passive(0.25, 0.25);
    t[62] = passive(0.25, 0.25);
    t[63] = fireball(1.0);
    t[64] = inert(0.3125, 1.0);
    t[65] = passive(0.25, 0.25);
    t[66] = inert(0.3125, 1.0);
    t[75] = passive(0.25, 0.25);
    t[78] = solid(0.5, 1.975, false);
    t
}

static MOBS: [Option<EntitySize>; 256] = build_mobs();
static OBJECTS: [Option<EntitySize>; 256] = build_objects();

pub fn mob_size(kind: u8) -> Option<EntitySize> {
    MOBS[usize::from(kind)]
}

pub fn object_size(kind: u8) -> Option<EntitySize> {
    OBJECTS[usize::from(kind)]
}

impl crate::EntityKind {
    pub fn target_size(&self) -> Option<EntitySize> {
        let size = match *self {
            Self::Player { .. } | Self::Painting { .. } | Self::XpOrb { .. } => return None,
            Self::Mob { kind } => mob_size(kind),
            Self::Object { kind, .. } => object_size(kind),
        };
        size.filter(|s| s.targetable && s.fixed)
    }
}

#[cfg(test)]
mod tests {
    use crate::EntityKind;

    #[test]
    fn only_fixed_size_collidable_kinds_are_targets() {
        assert!(EntityKind::Mob { kind: 99 }.target_size().is_some());
        assert!(
            EntityKind::Object { kind: 1, data: 0 }
                .target_size()
                .is_some()
        );
        assert!(EntityKind::Mob { kind: 54 }.target_size().is_none());
        assert!(
            EntityKind::Object { kind: 2, data: 0 }
                .target_size()
                .is_none()
        );
        assert!(
            EntityKind::Object { kind: 60, data: 0 }
                .target_size()
                .is_none()
        );
        assert!(
            EntityKind::Object { kind: 50, data: 0 }
                .target_size()
                .is_none()
        );
        assert!(EntityKind::Mob { kind: 255 }.target_size().is_none());
        assert!(EntityKind::Player { uuid: 1 }.target_size().is_none());
    }
}
