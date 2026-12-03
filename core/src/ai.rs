//! Horror Co-op AI: noise-driven monster hearing, flashlight cone freeze/flee,
//! melee attacks, and cooperative AllyBot (collect, bank, evade, revive).

use std::f32::consts::PI;

use crate::config::GameConfig;
use crate::extraction::ExtractionState;
use crate::game::{Entity, EntityKind, Facing, PingState};
use crate::map::{MapLayout, WALL_THICKNESS};
use crate::noise::NoiseSystem;

pub const MONSTER_CHASE_SPEED: f32 = 78.0;
pub const MID_BOSS_CHASE_SPEED: f32 = 62.0;

pub const MONSTER_ATTACK_RANGE: f32 = 32.0;
pub const MID_BOSS_ATTACK_RANGE: f32 = 46.0;

pub const REVIVE_RANGE: f32 = 46.0;
const ALLY_PICKUP_RANGE: f32 = 36.0;
const ALLY_EVADE_DIST: f32 = 62.0;
const MONSTER_MELEE_COOLDOWN: f32 = 1.0;
const MONSTER_DAMAGE: f32 = 34.0;
const MID_BOSS_DAMAGE: f32 = 50.0;

const MONSTER_SEPARATION_RADIUS: f32 = 24.0;
const BOSS_SEPARATION_RADIUS: f32 = 36.0;
const SEPARATION_STRENGTH: f32 = 65.0;
const WANDER_SPEED_RATIO: f32 = 0.55;

fn hash_unit(seed: u64) -> f32 {
    let mut x = seed ^ 0x9E37_79B9_7F4A_7C15;
    x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x ^= x >> 31;
    x = x.wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^= x >> 32;
    ((x & 0xFFFF_FFFF) as f32) / (u32::MAX as f32)
}

fn wrap_angle(mut a: f32) -> f32 {
    while a > PI {
        a -= 2.0 * PI;
    }
    while a < -PI {
        a += 2.0 * PI;
    }
    a
}

/// Returns true if `(tx, ty)` lies inside a flashlight cone from `(sx, sy)`.
pub fn is_in_flashlight_cone(
    tx: f32,
    ty: f32,
    sx: f32,
    sy: f32,
    aim_angle: f32,
    radius: f32,
    half_angle_rad: f32,
) -> bool {
    let dx = tx - sx;
    let dy = ty - sy;
    let dist_sq = dx * dx + dy * dy;
    if dist_sq < 1e-4 || dist_sq > radius * radius {
        return false;
    }
    let angle = dy.atan2(dx);
    wrap_angle(angle - aim_angle).abs() <= half_angle_rad
}

/// Updates monster AI: rock stun lock, flashlight cone freeze/flee, noise hearing aggro,
/// close pursuit/melee, and random in-room wandering.
pub fn update_monster_ai(
    entities: &mut [Entity],
    config: &GameConfig,
    map: &MapLayout,
    noise: &NoiseSystem,
    tick_count: u64,
    dt: f32,
) {
    let half_cone = (config.flashlight_angle_deg * 0.5).to_radians();

    let lights: Vec<(f32, f32, f32)> = entities
        .iter()
        .filter(|e| {
            matches!(e.kind, EntityKind::Hero | EntityKind::AllyBot)
                && !e.downed
                && e.hp > 0.0
                && e.flashlight_on
        })
        .map(|e| (e.x, e.y, e.aim_angle))
        .collect();

    let targets: Vec<(usize, f32, f32)> = entities
        .iter()
        .enumerate()
        .filter(|(_, e)| {
            matches!(e.kind, EntityKind::Hero | EntityKind::AllyBot) && !e.downed && e.hp > 0.0
        })
        .map(|(i, e)| (i, e.x, e.y))
        .collect();

    let monster_positions: Vec<(usize, f32, f32, bool)> = entities
        .iter()
        .enumerate()
        .filter(|(_, e)| e.kind == EntityKind::Monster && e.hp > 0.0)
        .map(|(i, e)| (i, e.x, e.y, e.is_mid_boss()))
        .collect();

    let close_aggro_range = (config.ambient_radius * 2.0).max(88.0);
    let mut pending_hits: Vec<(usize, f32)> = Vec::new();

    for (idx, entity) in entities.iter_mut().enumerate() {
        if entity.kind != EntityKind::Monster {
            continue;
        }
        entity.melee_cooldown = (entity.melee_cooldown - dt).max(0.0);
        if entity.stun_timer > 0.0 {
            entity.stun_timer = (entity.stun_timer - dt).max(0.0);
            entity.vx = 0.0;
            entity.vy = 0.0;
            entity.frozen_by_light = false;
            continue;
        }
        if entity.hp <= 0.0 || entity.hurt_timer > 0.0 {
            entity.vx = 0.0;
            entity.vy = 0.0;
            entity.frozen_by_light = false;
            continue;
        }

        let is_boss = entity.is_mid_boss();
        let speed = if is_boss {
            config.boss_speed
        } else {
            config.monster_speed
        };
        let stop_range = if is_boss {
            MID_BOSS_ATTACK_RANGE
        } else {
            MONSTER_ATTACK_RANGE
        };

        // 1. Flashlight cone reaction (freeze or flee)
        let lit_by = lights.iter().find(|&&(lx, ly, aim)| {
            is_in_flashlight_cone(
                entity.x,
                entity.y,
                lx,
                ly,
                aim,
                config.flashlight_radius,
                half_cone,
            )
        });

        if let Some(&(lx, ly, _)) = lit_by {
            if config.freeze_on_light {
                entity.frozen_by_light = true;
                entity.vx = 0.0;
                entity.vy = 0.0;
                continue;
            } else if config.flee_on_light {
                entity.frozen_by_light = true;
                let dx = entity.x - lx;
                let dy = entity.y - ly;
                let dist = (dx * dx + dy * dy).sqrt().max(0.001);
                let flee_speed = speed * 1.15;
                entity.vx = (dx / dist) * flee_speed;
                entity.vy = (dy / dist) * flee_speed;
                entity.aim_angle = dy.atan2(dx);
                if dx.abs() > 1.0 {
                    entity.flip_x = dx < 0.0;
                }
                continue;
            }
        }
        entity.frozen_by_light = false;

        // 2. Hearing aggro from noise waves
        if let Some((nx, ny, _)) =
            noise.strongest_near(entity.x, entity.y, config.hearing_sensitivity)
        {
            entity.investigate_x = nx;
            entity.investigate_y = ny;
            entity.investigate_timer = 3.5;
        }

        // 3. Closest alive survivor check (close visual aggro & melee)
        let closest_target = targets
            .iter()
            .map(|&(ti, tx, ty)| {
                let d_sq = (tx - entity.x).powi(2) + (ty - entity.y).powi(2);
                (ti, tx, ty, d_sq)
            })
            .min_by(|a, b| a.3.partial_cmp(&b.3).unwrap_or(std::cmp::Ordering::Equal));

        let mut desired_vx = 0.0f32;
        let mut desired_vy = 0.0f32;
        let mut engaged = false;

        if let Some((ti, tx, ty, d_sq)) = closest_target {
            let dist = d_sq.sqrt();
            if dist <= close_aggro_range {
                engaged = true;
                let dx = tx - entity.x;
                let dy = ty - entity.y;
                if dx.abs() > 1.0 {
                    entity.flip_x = dx < 0.0;
                }
                entity.aim_angle = dy.atan2(dx);
                if dist > stop_range && dist > 0.001 {
                    desired_vx = (dx / dist) * speed;
                    desired_vy = (dy / dist) * speed;
                } else if entity.melee_cooldown <= 0.0 {
                    entity.melee_cooldown = MONSTER_MELEE_COOLDOWN;
                    let dmg = if is_boss { MID_BOSS_DAMAGE } else { MONSTER_DAMAGE };
                    pending_hits.push((ti, dmg));
                }
            } else if entity.investigate_timer > 0.0 {
                engaged = true;
                entity.investigate_timer = (entity.investigate_timer - dt).max(0.0);
                let dx = entity.investigate_x - entity.x;
                let dy = entity.investigate_y - entity.y;
                let idist = (dx * dx + dy * dy).sqrt();
                if idist > 12.0 {
                    desired_vx = (dx / idist) * speed;
                    desired_vy = (dy / idist) * speed;
                    entity.aim_angle = dy.atan2(dx);
                    if dx.abs() > 1.0 {
                        entity.flip_x = dx < 0.0;
                    }
                } else {
                    entity.investigate_timer = 0.0;
                }
            }
        }

        // 3b. Random in-room wandering when not chasing or investigating
        if !engaged {
            entity.wander_timer -= dt;
            let room_opt = if entity.home_room_id >= 0 {
                map.rooms.get(entity.home_room_id as usize)
            } else {
                None
            };
            let seed_base = tick_count
                .wrapping_mul(31)
                .wrapping_add((entity.id as u64).wrapping_mul(1_000_003));

            if let Some(room) = room_opt {
                let pad = WALL_THICKNESS + 24.0;
                if !room.contains_padded(entity.x, entity.y, pad) {
                    // Steer back toward room interior with slight random jitter
                    let (cx, cy) = room.center();
                    let jitter = (hash_unit(seed_base) - 0.5) * 0.9;
                    entity.wander_angle = (cy - entity.y).atan2(cx - entity.x) + jitter;
                    entity.wander_timer = 1.0 + hash_unit(seed_base.wrapping_add(7)) * 1.2;
                } else if entity.wander_timer <= 0.0 {
                    entity.wander_angle = hash_unit(seed_base) * 2.0 * PI;
                    entity.wander_timer = 1.2 + hash_unit(seed_base.wrapping_add(13)) * 1.8;
                }
            } else if entity.wander_timer <= 0.0 {
                entity.wander_angle = hash_unit(seed_base) * 2.0 * PI;
                entity.wander_timer = 1.2 + hash_unit(seed_base.wrapping_add(13)) * 1.8;
            }

            let wander_speed = speed * WANDER_SPEED_RATIO;
            desired_vx = entity.wander_angle.cos() * wander_speed;
            desired_vy = entity.wander_angle.sin() * wander_speed;
            entity.aim_angle = entity.wander_angle;
            if desired_vx.abs() > 1.0 {
                entity.flip_x = desired_vx < 0.0;
            }
        }

        // 4. Soft crowd separation
        let mut sep_x = 0.0f32;
        let mut sep_y = 0.0f32;
        for &(other_idx, ox, oy, other_boss) in &monster_positions {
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
                let w = (min_dist - d) / min_dist;
                sep_x += (sx / d) * w;
                sep_y += (sy / d) * w;
            }
        }

        let mut vx = desired_vx + sep_x * SEPARATION_STRENGTH;
        let mut vy = desired_vy + sep_y * SEPARATION_STRENGTH;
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

    // Apply monster melee hits to hero / allies
    for (target_idx, dmg) in pending_hits {
        if let Some(target) = entities.get_mut(target_idx) {
            if target.kind == EntityKind::Hero && config.god_mode {
                continue;
            }
            if target.downed {
                continue;
            }
            target.hp = (target.hp - dmg).max(0.0);
            target.hit_flash_timer = 0.16;
            if target.hp <= 0.0 {
                target.downed = true;
                target.revive_progress = 0.0;
                target.vx = 0.0;
                target.vy = 0.0;
            }
        }
    }
}

/// Updates cooperative AllyBot AI: revive downed teammates, evade monsters,
/// collect & bank loot, and respond to player pings.
pub fn update_ally_ai(
    entities: &mut [Entity],
    extraction: &mut ExtractionState,
    config: &GameConfig,
    ping: Option<PingState>,
    dt: f32,
) {
    let hero_pos = entities
        .iter()
        .find(|e| e.kind == EntityKind::Hero)
        .map(|e| (e.x, e.y));

    let monsters: Vec<(f32, f32)> = entities
        .iter()
        .filter(|e| e.kind == EntityKind::Monster && e.hp > 0.0)
        .map(|e| (e.x, e.y))
        .collect();

    let downed_allies: Vec<(u32, f32, f32)> = entities
        .iter()
        .filter(|e| matches!(e.kind, EntityKind::Hero | EntityKind::AllyBot) && e.downed)
        .map(|e| (e.id, e.x, e.y))
        .collect();

    let mut revive_ticks: Vec<(u32, f32)> = Vec::new();
    let ally_base_speed = config.player_speed * 0.88;

    for ally in entities.iter_mut() {
        if ally.kind != EntityKind::AllyBot {
            continue;
        }
        if ally.downed || ally.hp <= 0.0 {
            ally.vx = 0.0;
            ally.vy = 0.0;
            continue;
        }

        let (carried_count, carried_val) = extraction.carried_by(ally.id);
        let weight_mult = (1.0 - carried_count as f32 * config.carry_slow_per_item).max(0.4);
        let speed = ally_base_speed * weight_mult;

        // 1. Revive downed hero or ally
        if let Some(&(tid, tx, ty)) = downed_allies.iter().filter(|&&(id, _, _)| id != ally.id).min_by(|a, b| {
            let da = (a.1 - ally.x).powi(2) + (a.2 - ally.y).powi(2);
            let db = (b.1 - ally.x).powi(2) + (b.2 - ally.y).powi(2);
            da.partial_cmp(&db).unwrap_or(std::cmp::Ordering::Equal)
        }) {
            let dx = tx - ally.x;
            let dy = ty - ally.y;
            let dist = (dx * dx + dy * dy).sqrt();
            if dist <= REVIVE_RANGE {
                ally.vx = 0.0;
                ally.vy = 0.0;
                revive_ticks.push((tid, dt));
            } else {
                steer_ally(ally, dx, dy, dist, speed);
            }
            continue;
        }

        // 2. Evade dangerously close monster (and shine flashlight at it)
        if let Some(&(mx, my)) = monsters.iter().min_by(|a, b| {
            let da = (a.0 - ally.x).powi(2) + (a.1 - ally.y).powi(2);
            let db = (b.0 - ally.x).powi(2) + (b.1 - ally.y).powi(2);
            da.partial_cmp(&db).unwrap_or(std::cmp::Ordering::Equal)
        }) {
            let dx = ally.x - mx;
            let dy = ally.y - my;
            let dist = (dx * dx + dy * dy).sqrt();
            if dist < ALLY_EVADE_DIST && dist > 0.001 {
                steer_ally(ally, dx, dy, dist, speed);
                ally.aim_angle = (my - ally.y).atan2(mx - ally.x);
                continue;
            }
        }

        // 3. Bank carried loot when full, quota reachable, no ground loot, or extract ping
        let extract_ping = ping.map_or(false, |p| p.kind == 3);
        let should_bank = carried_count > 0
            && (carried_count >= config.max_carry
                || extract_ping
                || extraction.banked_value + carried_val >= config.quota_target
                || extraction.nearest_ground_loot(ally.x, ally.y).is_none());

        if should_bank {
            if ExtractionState::in_extraction_zone(ally.x, ally.y, config) {
                extraction.bank_carried(ally.id);
                ally.vx = 0.0;
                ally.vy = 0.0;
            } else {
                let dx = config.zone_x - ally.x;
                let dy = config.zone_y - ally.y;
                let dist = (dx * dx + dy * dy).sqrt().max(0.001);
                steer_ally(ally, dx, dy, dist, speed);
            }
            continue;
        }

        // 4. Follow help/extract ping
        if let Some(p) = ping {
            if p.kind == 0 || p.kind == 3 {
                let (tx, ty) = if p.kind == 3 {
                    (config.zone_x, config.zone_y)
                } else {
                    (p.x, p.y)
                };
                let dx = tx - ally.x;
                let dy = ty - ally.y;
                let dist = (dx * dx + dy * dy).sqrt();
                if dist > 36.0 {
                    steer_ally(ally, dx, dy, dist, speed);
                    continue;
                }
            }
        }

        // 5. Collect nearest ground loot
        if carried_count < config.max_carry {
            if let Some((lx, ly)) = extraction.nearest_ground_loot(ally.x, ally.y) {
                let dx = lx - ally.x;
                let dy = ly - ally.y;
                let dist = (dx * dx + dy * dy).sqrt();
                if dist <= ALLY_PICKUP_RANGE {
                    extraction.pickup_nearest(
                        ally.id,
                        ally.x,
                        ally.y,
                        ALLY_PICKUP_RANGE,
                        config.max_carry,
                    );
                    ally.vx = 0.0;
                    ally.vy = 0.0;
                } else {
                    steer_ally(ally, dx, dy, dist, speed);
                }
                continue;
            }
        }

        // 6. Follow hero at comfortable spacing
        if let Some((hx, hy)) = hero_pos {
            let dx = hx - ally.x;
            let dy = hy - ally.y;
            let dist = (dx * dx + dy * dy).sqrt();
            if dist > 56.0 {
                steer_ally(ally, dx, dy, dist, speed * 0.85);
            } else {
                ally.vx = 0.0;
                ally.vy = 0.0;
            }
        }
    }

    // Apply ally revive progress
    for (target_id, step_dt) in revive_ticks {
        if let Some(target) = entities.iter_mut().find(|e| e.id == target_id && e.downed) {
            target.revive_progress += step_dt;
            if target.revive_progress >= config.revive_sec {
                target.downed = false;
                target.hp = (target.max_hp * 0.5).max(1.0);
                target.revive_progress = 0.0;
            }
        }
    }
}

fn steer_ally(ally: &mut Entity, dx: f32, dy: f32, dist: f32, speed: f32) {
    let inv = 1.0 / dist.max(0.001);
    ally.vx = dx * inv * speed;
    ally.vy = dy * inv * speed;
    ally.aim_angle = dy.atan2(dx);
    if dy.abs() > dx.abs() {
        ally.facing = if dy < 0.0 { Facing::Up } else { Facing::Down };
    } else {
        ally.facing = Facing::Side;
        if dx.abs() > 1.0 {
            ally.flip_x = dx < 0.0;
        }
    }
}
