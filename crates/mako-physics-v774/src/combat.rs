use crate::aabb::Aabb;
use crate::math::{cos, sin};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WeaponKind {
    Unarmed,
    Sword,
    Axe,
    Mace,
    Spear,
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AttackCooldown {
    pub ticks_since_attack: u32,
    pub attack_speed: f64,
}

impl Default for AttackCooldown {
    fn default() -> Self {
        Self {
            ticks_since_attack: 100,
            attack_speed: 4.0,
        }
    }
}

impl AttackCooldown {
    pub fn tick(&mut self) {
        self.ticks_since_attack = self.ticks_since_attack.saturating_add(1);
    }

    pub fn reset(&mut self) {
        self.ticks_since_attack = 0;
    }

    pub fn period_ticks(&self) -> f32 {
        (1.0 / self.attack_speed.max(0.05) * 20.0) as f32
    }

    pub fn strength_scale(&self, partial_ticks: f32) -> f32 {
        ((self.ticks_since_attack as f32 + partial_ticks) / self.period_ticks()).clamp(0.0, 1.0)
    }

    pub fn damage_multiplier(scale: f32) -> f32 {
        0.2 + scale * scale * 0.8
    }

    pub fn is_full_charge(scale: f32) -> bool {
        scale > 0.9
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AttackInput {
    pub weapon: WeaponKind,
    pub base_damage: f32,
    pub enchant_damage: f32,
    pub sweeping_damage_ratio: f32,
    pub density_level: u8,
    pub strength_scale: f32,
    pub on_ground: bool,
    pub sprinting: bool,
    pub velocity_y: f64,
    pub horizontal_speed: f64,
    pub fall_distance: f32,
    pub fall_flying: bool,
    pub in_water: bool,
    pub on_climbable: bool,
    pub blind: bool,
    pub riding: bool,
    pub closing_speed: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AttackOutcome {
    pub base_damage: f32,
    pub final_damage: f32,
    pub critical: bool,
    pub sprint_knockback: bool,
    pub sweep: bool,
    pub sweep_damage: f32,
    pub mace_smash: bool,
    pub spear_kinetic_bonus: f32,
    pub disables_shield: bool,
}

pub fn axe_disables_shield(weapon: WeaponKind) -> bool {
    weapon == WeaponKind::Axe
}

pub fn mace_smash_bonus(fall_distance: f32, density_level: u8, fall_flying: bool) -> f32 {
    if fall_flying || fall_distance <= 1.5 {
        return 0.0;
    }
    let tier1 = fall_distance.min(3.0);
    let tier2 = (fall_distance - 3.0).clamp(0.0, 5.0);
    let tier3 = (fall_distance - 8.0).max(0.0);
    let base = 4.0 * tier1 + 2.0 * tier2 + tier3;
    let density = 0.5 * f32::from(density_level) * fall_distance;
    base + density
}

pub fn spear_kinetic_bonus(weapon: WeaponKind, closing_speed: f64, scale: f32) -> f32 {
    if weapon != WeaponKind::Spear || !AttackCooldown::is_full_charge(scale) {
        return 0.0;
    }
    let excess = closing_speed - 0.15;
    if excess <= 0.0 {
        0.0
    } else {
        (excess * 6.0) as f32
    }
}

pub fn evaluate_attack(input: &AttackInput) -> AttackOutcome {
    let scale = input.strength_scale.clamp(0.0, 1.0);
    let full = AttackCooldown::is_full_charge(scale);

    let mace_bonus = if input.weapon == WeaponKind::Mace {
        mace_smash_bonus(input.fall_distance, input.density_level, input.fall_flying)
    } else {
        0.0
    };
    let mace_smash = mace_bonus > 0.0;
    let spear_bonus = spear_kinetic_bonus(input.weapon, input.closing_speed, scale);

    let sprint_knockback = input.sprinting && full;
    let critical = full
        && !sprint_knockback
        && input.velocity_y < 0.0
        && input.fall_distance > 0.0
        && !input.on_ground
        && !input.on_climbable
        && !input.in_water
        && !input.blind
        && !input.riding;

    let mut damage =
        (input.base_damage + mace_bonus + spear_bonus) * AttackCooldown::damage_multiplier(scale);
    if critical {
        damage *= 1.5;
    }
    damage += input.enchant_damage * scale;

    let sweep = input.weapon == WeaponKind::Sword
        && full
        && input.on_ground
        && !critical
        && !sprint_knockback
        && input.horizontal_speed < 0.1;
    let sweep_damage = if sweep {
        1.0 + input.sweeping_damage_ratio * input.base_damage
    } else {
        0.0
    };

    AttackOutcome {
        base_damage: input.base_damage,
        final_damage: damage,
        critical,
        sprint_knockback,
        sweep,
        sweep_damage,
        mace_smash,
        spear_kinetic_bonus: spear_bonus,
        disables_shield: axe_disables_shield(input.weapon),
    }
}

pub fn shield_blocks(
    defender_pos: [f64; 3],
    defender_yaw_deg: f32,
    attacker_pos: [f64; 3],
) -> bool {
    let rad = defender_yaw_deg * (std::f32::consts::PI / 180.0);
    let look_x = -f64::from(sin(rad));
    let look_z = f64::from(cos(rad));
    let dx = attacker_pos[0] - defender_pos[0];
    let dz = attacker_pos[2] - defender_pos[2];
    dx * look_x + dz * look_z > 0.0
}

pub fn entity_reach_distance(eye_pos: [f64; 3], target: &Aabb) -> f64 {
    target
        .distance_to_point_sq(eye_pos[0], eye_pos[1], eye_pos[2])
        .sqrt()
}

pub fn can_reach_entity(eye_pos: [f64; 3], target: &Aabb, range: f64) -> bool {
    target.distance_to_point_sq(eye_pos[0], eye_pos[1], eye_pos[2]) <= range * range
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base_input(weapon: WeaponKind) -> AttackInput {
        AttackInput {
            weapon,
            base_damage: 7.0,
            enchant_damage: 0.0,
            sweeping_damage_ratio: 0.5,
            density_level: 0,
            strength_scale: 1.0,
            on_ground: true,
            sprinting: false,
            velocity_y: 0.0,
            horizontal_speed: 0.0,
            fall_distance: 0.0,
            fall_flying: false,
            in_water: false,
            on_climbable: false,
            blind: false,
            riding: false,
            closing_speed: 0.0,
        }
    }

    #[test]
    fn attack_cooldown_curve_and_charge() {
        let mut cd = AttackCooldown {
            ticks_since_attack: 0,
            attack_speed: 4.0,
        };
        assert!((cd.period_ticks() - 5.0).abs() < 1e-6);
        assert_eq!(cd.strength_scale(0.0), 0.0);
        assert!(!AttackCooldown::is_full_charge(0.5));
        assert_eq!(AttackCooldown::damage_multiplier(0.0), 0.2);

        for _ in 0..5 {
            cd.tick();
        }
        let scale = cd.strength_scale(0.0);
        assert_eq!(scale, 1.0);
        assert!(AttackCooldown::is_full_charge(scale));
        assert_eq!(AttackCooldown::damage_multiplier(scale), 1.0);
    }

    #[test]
    fn crit_sprint_sweep_mace_and_spear_rules() {
        let mut crit = base_input(WeaponKind::Sword);
        crit.on_ground = false;
        crit.velocity_y = -0.2;
        crit.fall_distance = 1.0;
        let out_crit = evaluate_attack(&crit);
        assert!(out_crit.critical);
        assert!(!out_crit.sweep);
        assert!((out_crit.final_damage - 10.5).abs() < 1e-5);

        let mut sprint = crit;
        sprint.sprinting = true;
        let out_sprint = evaluate_attack(&sprint);
        assert!(out_sprint.sprint_knockback);
        assert!(!out_sprint.critical);

        let sweep = evaluate_attack(&base_input(WeaponKind::Sword));
        assert!(sweep.sweep);
        assert!((sweep.sweep_damage - 4.5).abs() < 1e-5);

        assert_eq!(mace_smash_bonus(1.0, 2, false), 0.0);
        assert!((mace_smash_bonus(2.0, 0, false) - 8.0).abs() < 1e-5);
        assert!((mace_smash_bonus(5.0, 0, false) - 16.0).abs() < 1e-5);
        assert!((mace_smash_bonus(12.0, 2, false) - 38.0).abs() < 1e-5);

        let mut spear = base_input(WeaponKind::Spear);
        spear.closing_speed = 0.65;
        let out_spear = evaluate_attack(&spear);
        assert!((out_spear.spear_kinetic_bonus - 3.0).abs() < 1e-5);
        assert!((out_spear.final_damage - 10.0).abs() < 1e-5);
    }

    #[test]
    fn shield_cone_axe_disable_and_reach_boundaries() {
        assert!(shield_blocks([0.0, 0.0, 0.0], 0.0, [0.0, 0.0, 2.0]));
        assert!(!shield_blocks([0.0, 0.0, 0.0], 0.0, [0.0, 0.0, -2.0]));
        assert!(axe_disables_shield(WeaponKind::Axe));
        assert!(!axe_disables_shield(WeaponKind::Sword));

        let target = Aabb::from_feet(0.0, 0.0, 3.3, 0.6, 1.8);
        let eye = [0.0, 1.62, 0.0];
        let half = f64::from(0.6f32) / 2.0;
        assert!((entity_reach_distance(eye, &target) - (3.3 - half)).abs() < 1e-9);
        assert!(can_reach_entity(eye, &target, 3.0));
        assert!(!can_reach_entity(eye, &target, 2.99));
    }
}
