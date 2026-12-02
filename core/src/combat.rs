//! 3-hit combo state, hitbox checks, knockback, hitstop, and hit-FX metadata.
//! Headless only: no pixels, images, or rendering code.

use crate::game::{
    Entity, EntityKind, Facing, ANIM_ATTACK_1, ANIM_ATTACK_1_SIDE, ANIM_ATTACK_1_UP,
    ANIM_ATTACK_2, ANIM_ATTACK_2_SIDE, ANIM_ATTACK_2_UP, ANIM_ATTACK_3, ANIM_ATTACK_3_SIDE,
    ANIM_ATTACK_3_UP, ANIM_HURT,
};

#[derive(Debug, Clone, Copy, Default)]
pub struct HitFxEvent {
    pub seq: u32,
    pub x: f32,
    pub y: f32,
    pub combo_step: u32,
    pub damage: f32,
}

#[derive(Debug, Clone, Copy)]
pub struct ComboTracker {
    pub count: u32,
    pub max_count: u32,
    pub timer: f32,
    pub max_timer: f32,
}

impl Default for ComboTracker {
    fn default() -> Self {
        Self {
            count: 0,
            max_count: 0,
            timer: 0.0,
            max_timer: 3.0,
        }
    }
}

impl ComboTracker {
    /// Registers a landed hit, refreshes combo decay timer, and returns the damage multiplier.
    pub fn register_hit(&mut self, is_finisher: bool) -> f32 {
        self.count = self.count.saturating_add(1);
        if self.count > self.max_count {
            self.max_count = self.count;
        }
        self.timer = if is_finisher {
            self.max_timer
        } else {
            (self.max_timer * 0.9).max(self.timer)
        };
        self.damage_multiplier()
    }

    /// +5% damage per combo hit, capped at +100% (2.0x).
    pub fn damage_multiplier(&self) -> f32 {
        let bonus = (self.count.saturating_sub(1) as f32 * 0.05).min(1.0);
        1.0 + bonus
    }

    pub fn tick(&mut self, dt: f32) {
        if self.count > 0 {
            self.timer = (self.timer - dt).max(0.0);
            if self.timer <= 0.0 {
                self.count = 0;
            }
        }
    }

    pub fn timer_ratio(&self) -> f32 {
        if self.count == 0 || self.max_timer <= 0.0 {
            0.0
        } else {
            (self.timer / self.max_timer).clamp(0.0, 1.0)
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct ComboSpec {
    pub anim_id: u32,
    pub duration: f32,
    pub hit_time: f32,
    pub range_x: f32,
    pub range_y: f32,
    pub damage: f32,
    pub knockback: f32,
    pub hitstop: f32,
    pub shake: f32,
    pub lunge_speed: f32,
}

pub fn combo_spec(step: u32) -> ComboSpec {
    match step {
        1 => ComboSpec {
            anim_id: ANIM_ATTACK_1,
            duration: 0.28,
            hit_time: 0.10,
            range_x: 56.0,
            range_y: 34.0,
            damage: 12.0,
            knockback: 180.0,
            hitstop: 0.045,
            shake: 4.5,
            lunge_speed: 65.0,
        },
        2 => ComboSpec {
            anim_id: ANIM_ATTACK_2,
            duration: 0.30,
            hit_time: 0.11,
            range_x: 62.0,
            range_y: 38.0,
            damage: 16.0,
            knockback: 230.0,
            hitstop: 0.055,
            shake: 6.5,
            lunge_speed: 85.0,
        },
        _ => ComboSpec {
            anim_id: ANIM_ATTACK_3,
            duration: 0.40,
            hit_time: 0.16,
            range_x: 74.0,
            range_y: 44.0,
            damage: 30.0,
            knockback: 390.0,
            hitstop: 0.095,
            shake: 12.0,
            lunge_speed: 120.0,
        },
    }
}

pub const COMBO_RESET_WINDOW: f32 = 0.55;
pub const MONSTER_RESPAWN_DELAY: f32 = 1.2;

pub fn attack_anim_for(combo_step: u32, facing: Facing) -> u32 {
    match (facing, combo_step) {
        (Facing::Side, 1) => ANIM_ATTACK_1_SIDE,
        (Facing::Side, 2) => ANIM_ATTACK_2_SIDE,
        (Facing::Side, _) => ANIM_ATTACK_3_SIDE,
        (Facing::Up, 1) => ANIM_ATTACK_1_UP,
        (Facing::Up, 2) => ANIM_ATTACK_2_UP,
        (Facing::Up, _) => ANIM_ATTACK_3_UP,
        (Facing::Down, 1) => ANIM_ATTACK_1,
        (Facing::Down, 2) => ANIM_ATTACK_2,
        (Facing::Down, _) => ANIM_ATTACK_3,
    }
}

pub fn start_attack(attacker: &mut Entity) {
    let next_step = if attacker.combo_step == 0 || attacker.combo_step >= 3 {
        1
    } else {
        attacker.combo_step + 1
    };
    let spec = combo_spec(next_step);
    attacker.combo_step = next_step;
    attacker.attack_timer = spec.duration;
    attacker.attack_elapsed = 0.0;
    attacker.attack_has_hit = false;
    attacker.combo_window_timer = COMBO_RESET_WINDOW;
    attacker.queued_attack = false;
    attacker.set_anim(attack_anim_for(next_step, attacker.facing));

    // Slight forward lunge along facing direction for snappy melee feel
    match attacker.facing {
        Facing::Side => {
            let dir = if attacker.flip_x { -1.0 } else { 1.0 };
            attacker.knockback_vx = dir * spec.lunge_speed;
        }
        Facing::Up => {
            attacker.knockback_vy = -spec.lunge_speed;
        }
        Facing::Down => {
            attacker.knockback_vy = spec.lunge_speed;
        }
    }
}

/// Checks whether an active hero attack lands on any living monster.
/// Returns `(hitstop_sec, camera_shake)` if a hit occurred.
pub fn resolve_melee_hits(
    entities: &mut [Entity],
    combo: &mut ComboTracker,
    last_hit_fx: &mut HitFxEvent,
) -> Option<(f32, f32)> {
    let hero_idx = entities.iter().position(|e| e.kind == EntityKind::Hero)?;
    let hero = &entities[hero_idx];
    if hero.attack_timer <= 0.0 || hero.attack_has_hit || hero.combo_step == 0 {
        return None;
    }

    let spec = combo_spec(hero.combo_step);
    if hero.attack_elapsed < spec.hit_time {
        return None;
    }

    let hero_x = hero.x;
    let hero_y = hero.y;
    let hero_facing = hero.facing;
    let side_dir = if hero.flip_x { -1.0 } else { 1.0 };
    let combo_step = hero.combo_step;

    let mut landed = false;
    let mut final_damage = spec.damage;
    let mut impact_x = hero_x + if hero_facing == Facing::Side { side_dir * 32.0 } else { 0.0 };
    let mut impact_y = hero_y
        + match hero_facing {
            Facing::Up => -32.0,
            Facing::Down => 32.0,
            Facing::Side => 0.0,
        };

    for (idx, target) in entities.iter_mut().enumerate() {
        if idx == hero_idx || target.kind != EntityKind::Monster || target.hp <= 0.0 {
            continue;
        }

        let dx = target.x - hero_x;
        let dy = target.y - hero_y;
        let size_bonus = if target.is_mid_boss() { 14.0 } else { 0.0 };
        let range_x = spec.range_x + size_bonus;
        let range_y = spec.range_y + size_bonus;
        let in_range = match hero_facing {
            Facing::Side => {
                dx * side_dir >= -12.0 - size_bonus
                    && dx * side_dir <= range_x
                    && dy.abs() <= range_y
            }
            Facing::Up => {
                -dy >= -12.0 - size_bonus && -dy <= range_x && dx.abs() <= range_y
            }
            Facing::Down => {
                dy >= -12.0 - size_bonus && dy <= range_x && dx.abs() <= range_y
            }
        };

        if in_range {
            let mult = combo.register_hit(combo_step >= 3);
            let dmg = (spec.damage * mult).round();
            final_damage = dmg;
            target.hp = (target.hp - dmg).max(0.0);
            target.hit_flash_timer = 0.16;
            target.hurt_timer = if combo_step == 3 { 0.32 } else { 0.20 };
            let kb_scale = if target.is_mid_boss() { 0.35 } else { 1.0 };
            let kb = spec.knockback * kb_scale;
            match hero_facing {
                Facing::Side => {
                    target.knockback_vx = side_dir * kb;
                    target.knockback_vy = dy.clamp(-1.0, 1.0) * 45.0 * kb_scale;
                    impact_x = (hero_x + target.x) * 0.5 + side_dir * 8.0;
                    impact_y = target.y - 6.0;
                }
                Facing::Up => {
                    target.knockback_vx = dx.clamp(-1.0, 1.0) * 45.0 * kb_scale;
                    target.knockback_vy = -kb;
                    impact_x = target.x;
                    impact_y = (hero_y + target.y) * 0.5 - 8.0;
                }
                Facing::Down => {
                    target.knockback_vx = dx.clamp(-1.0, 1.0) * 45.0 * kb_scale;
                    target.knockback_vy = kb;
                    impact_x = target.x;
                    impact_y = (hero_y + target.y) * 0.5 + 8.0;
                }
            }
            if target.hp <= 0.0 {
                target.respawn_timer = MONSTER_RESPAWN_DELAY;
            } else {
                target.set_anim(ANIM_HURT);
            }
            landed = true;
        }
    }

    if landed {
        entities[hero_idx].attack_has_hit = true;
        last_hit_fx.seq = last_hit_fx.seq.wrapping_add(1);
        last_hit_fx.x = impact_x;
        last_hit_fx.y = impact_y;
        last_hit_fx.combo_step = combo_step;
        last_hit_fx.damage = final_damage;
        Some((spec.hitstop, spec.shake))
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn combo_tracker_scales_damage_tracks_max_and_resets_on_timeout() {
        let mut combo = ComboTracker::default();
        assert_eq!(combo.count, 0);
        assert_eq!(combo.timer_ratio(), 0.0);

        let m1 = combo.register_hit(false);
        assert_eq!(combo.count, 1);
        assert!((m1 - 1.0).abs() < 1e-5);

        let m2 = combo.register_hit(false);
        assert_eq!(combo.count, 2);
        assert!((m2 - 1.05).abs() < 1e-5);

        let m3 = combo.register_hit(true);
        assert_eq!(combo.count, 3);
        assert_eq!(combo.max_count, 3);
        assert!((m3 - 1.10).abs() < 1e-5);
        assert!((combo.timer_ratio() - 1.0).abs() < 1e-5);

        // Expire combo timer
        for _ in 0..35 {
            combo.tick(0.1);
        }
        assert_eq!(combo.count, 0);
        assert_eq!(combo.max_count, 3);
    }
}
