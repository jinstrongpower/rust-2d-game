//! Monster chase & separation AI (headless).
//!
//! Moves living monsters toward the hero up to their melee attack range,
//! while applying gentle separation so crowds surround the hero instead of
//! collapsing onto a single pixel.

use crate::game::{Entity, EntityKind};

pub const MONSTER_CHASE_SPEED: f32 = 52.0;
pub const MID_BOSS_CHASE_SPEED: f32 = 38.0;

pub const MONSTER_ATTACK_RANGE: f32 = 32.0;
pub const MID_BOSS_ATTACK_RANGE: f32 = 46.0;

const MONSTER_SEPARATION_RADIUS: f32 = 24.0;
const BOSS_SEPARATION_RADIUS: f32 = 36.0;
const SEPARATION_STRENGTH: f32 = 65.0;

/// Updates monster `vx`, `vy`, and `flip_x` so they approach the hero to attack.
pub fn update_monster_ai(entities: &mut [Entity]) {
    let Some(hero) = entities.iter().find(|e| e.kind == EntityKind::Hero) else {
        return;
    };
    let hero_x = hero.x;
    let hero_y = hero.y;

    // Snapshot positions of living monsters for crowd separation without borrow conflicts
    let positions: Vec<(usize, f32, f32, bool)> = entities
        .iter()
        .enumerate()
        .filter(|(_, e)| e.kind == EntityKind::Monster && e.hp > 0.0)
        .map(|(i, e)| (i, e.x, e.y, e.is_mid_boss()))
        .collect();

    for (idx, entity) in entities.iter_mut().enumerate() {
        if entity.kind != EntityKind::Monster {
            continue;
        }
        if entity.hp <= 0.0 || entity.hurt_timer > 0.0 {
            entity.vx = 0.0;
            entity.vy = 0.0;
            continue;
        }

        let is_boss = entity.is_mid_boss();
        let dx = hero_x - entity.x;
        let dy = hero_y - entity.y;
        let dist = (dx * dx + dy * dy).sqrt();

        if dx.abs() > 1.0 {
            entity.flip_x = dx < 0.0;
        }

        let speed = if is_boss {
            MID_BOSS_CHASE_SPEED
        } else {
            MONSTER_CHASE_SPEED
        };
        let stop_range = if is_boss {
            MID_BOSS_ATTACK_RANGE
        } else {
            MONSTER_ATTACK_RANGE
        };

        let (mut vx, mut vy) = if dist > stop_range && dist > 0.001 {
            let inv = 1.0 / dist;
            (dx * inv * speed, dy * inv * speed)
        } else {
            (0.0, 0.0)
        };

        // Soft separation from nearby monsters so the pack spreads out naturally
        let mut sep_x = 0.0f32;
        let mut sep_y = 0.0f32;
        for &(other_idx, ox, oy, other_boss) in &positions {
            if other_idx == idx {
                continue;
            }
            let min_dist = if is_boss || other_boss {
                BOSS_SEPARATION_RADIUS
            } else {
                MONSTER_SEPARATION_RADIUS
            };
            let sx = entity.x - ox;
            let sy = entity.y - oy;
            let d_sq = sx * sx + sy * sy;
            if d_sq > 0.0001 && d_sq < min_dist * min_dist {
                let d = d_sq.sqrt();
                let weight = (min_dist - d) / min_dist;
                sep_x += (sx / d) * weight;
                sep_y += (sy / d) * weight;
            }
        }

        vx += sep_x * SEPARATION_STRENGTH;
        vy += sep_y * SEPARATION_STRENGTH;

        // Clamp combined velocity to avoid sudden spikes when tightly packed
        let max_speed = speed * 1.35;
        let v_sq = vx * vx + vy * vy;
        if v_sq > max_speed * max_speed {
            let scale = max_speed / v_sq.sqrt();
            vx *= scale;
            vy *= scale;
        }

        entity.vx = vx;
        entity.vy = vy;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::{GameConfig, GameState};

    #[test]
    fn monsters_and_mid_boss_approach_hero_until_attack_range() {
        let mut state = GameState::new(GameConfig::default());
        let hero_x = state.entities[0].x;
        let hero_y = state.entities[0].y;

        let initial_dist = |e: &Entity| ((e.x - hero_x).powi(2) + (e.y - hero_y).powi(2)).sqrt();
        let monster_start = initial_dist(&state.entities[1]);
        let boss_idx = state.entities.len() - 1;
        let boss_start = initial_dist(&state.entities[boss_idx]);

        for _ in 0..20 {
            state.tick(0.05);
        }

        let monster_after = initial_dist(&state.entities[1]);
        let boss_after = initial_dist(&state.entities[boss_idx]);

        assert!(monster_after < monster_start);
        assert!(boss_after < boss_start);
        assert!(state.entities[1].flip_x);
        assert!(state.entities[boss_idx].flip_x);
    }

    #[test]
    fn monster_stops_when_inside_attack_range() {
        let mut entities = vec![
            Entity::new_hero(1, 100.0, 100.0),
            Entity::new_monster(2, 120.0, 100.0),
        ];

        update_monster_ai(&mut entities);

        assert_eq!(entities[1].vx, 0.0);
        assert_eq!(entities[1].vy, 0.0);
        assert!(entities[1].flip_x);
    }
}
