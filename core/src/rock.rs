//! Pickupable & throwable rocks ("짱돌") that stun monsters for 2.0 seconds on impact.
//!
//! Zero-copy rock buffer format (stride 4): `[id, x, y, state]`
//! where `state`: `0=ground, 1=carried, 2=thrown`.

use crate::combat::HitFxEvent;
use crate::config::GameConfig;
use crate::entity::{Entity, EntityKind, ANIM_HURT};
use crate::map::{MapLayout, WALL_THICKNESS};
use crate::noise::NoiseSystem;

pub const ROCK_RECORD_STRIDE: usize = 4;

pub const ROCK_STATE_GROUND: u32 = 0;
pub const ROCK_STATE_CARRIED: u32 = 1;
pub const ROCK_STATE_THROWN: u32 = 2;

pub const MAX_CARRY_ROCKS: usize = 3;
pub const ROCK_STUN_SEC: f32 = 2.0;
const ROCK_THROW_SPEED: f32 = 340.0;
const ROCK_FLIGHT_SEC: f32 = 0.58;
const ROCK_HIT_RADIUS: f32 = 22.0;
const ROCK_BOSS_HIT_RADIUS: f32 = 30.0;
const ROCK_WALL_RADIUS: f32 = 5.0;

#[derive(Debug, Clone)]
pub struct RockItem {
    pub id: u32,
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub flight_timer: f32,
    pub state: u32,
    pub carrier_id: u32,
}

#[derive(Debug, Clone, Default)]
pub struct RockSystem {
    pub rocks: Vec<RockItem>,
    pub next_rock_id: u32,
}

impl RockSystem {
    /// Spawns rocks in the safe area/corridor and inside each room.
    pub fn spawn_for_map(map: &MapLayout, next_rand: &mut impl FnMut() -> f32) -> Self {
        let mut sys = Self {
            rocks: Vec::with_capacity(24),
            next_rock_id: 1,
        };

        let cy = map.height * 0.5;
        let starter_spots = [
            (map.width * 0.14, cy - 36.0),
            (map.width * 0.14, cy + 36.0),
            (map.width * 0.24, cy - 18.0),
            (map.width * 0.34, cy + 16.0),
            (map.width * 0.52, cy),
            (map.width * 0.72, cy - 14.0),
        ];
        for (rx, ry) in starter_spots {
            sys.spawn_at(rx, ry);
        }

        let pad = WALL_THICKNESS + 26.0;
        for (_, room) in map.monster_rooms() {
            let inner_w = (room.w - pad * 2.0).max(16.0);
            let inner_h = (room.h - pad * 2.0).max(16.0);
            for _ in 0..2 {
                let rx = room.x + pad + next_rand() * inner_w;
                let ry = room.y + pad + next_rand() * inner_h;
                sys.spawn_at(rx, ry);
            }
        }

        sys
    }

    pub fn spawn_at(&mut self, x: f32, y: f32) -> u32 {
        let id = self.next_rock_id.max(1);
        self.next_rock_id = id + 1;
        self.rocks.push(RockItem {
            id,
            x,
            y,
            vx: 0.0,
            vy: 0.0,
            flight_timer: 0.0,
            state: ROCK_STATE_GROUND,
            carrier_id: 0,
        });
        id
    }

    pub fn carried_count(&self, entity_id: u32) -> usize {
        self.rocks
            .iter()
            .filter(|r| r.state == ROCK_STATE_CARRIED && r.carrier_id == entity_id)
            .count()
    }

    pub fn pickup_nearest(
        &mut self,
        carrier_id: u32,
        x: f32,
        y: f32,
        pickup_range: f32,
    ) -> bool {
        if self.carried_count(carrier_id) >= MAX_CARRY_ROCKS {
            return false;
        }
        let max_sq = pickup_range * pickup_range;
        let mut best_idx = None;
        let mut best_sq = max_sq;
        for (idx, rock) in self.rocks.iter().enumerate() {
            if rock.state != ROCK_STATE_GROUND {
                continue;
            }
            let dx = rock.x - x;
            let dy = rock.y - y;
            let d_sq = dx * dx + dy * dy;
            if d_sq <= best_sq {
                best_sq = d_sq;
                best_idx = Some(idx);
            }
        }
        if let Some(idx) = best_idx {
            self.rocks[idx].state = ROCK_STATE_CARRIED;
            self.rocks[idx].carrier_id = carrier_id;
            self.rocks[idx].x = x;
            self.rocks[idx].y = y;
            true
        } else {
            false
        }
    }

    pub fn throw_one(&mut self, carrier_id: u32, x: f32, y: f32, aim_angle: f32) -> bool {
        let Some(rock) = self
            .rocks
            .iter_mut()
            .find(|r| r.state == ROCK_STATE_CARRIED && r.carrier_id == carrier_id)
        else {
            return false;
        };
        rock.state = ROCK_STATE_THROWN;
        rock.carrier_id = 0;
        rock.x = x + aim_angle.cos() * 12.0;
        rock.y = y + aim_angle.sin() * 12.0;
        rock.vx = aim_angle.cos() * ROCK_THROW_SPEED;
        rock.vy = aim_angle.sin() * ROCK_THROW_SPEED;
        rock.flight_timer = ROCK_FLIGHT_SEC;
        true
    }

    /// Updates rock flight, wall collisions, and monster stun impacts.
    /// Returns `(hitstop, camera_shake)` if a rock stunned a monster this tick.
    pub fn tick(
        &mut self,
        dt: f32,
        config: &GameConfig,
        map: &MapLayout,
        entities: &mut [Entity],
        noise: &mut NoiseSystem,
        last_hit_fx: &mut HitFxEvent,
    ) -> Option<(f32, f32)> {
        let margin = 16.0;
        let max_x = (config.world_width - margin).max(margin);
        let max_y = (config.world_height - margin).max(margin);
        let mut stun_impact: Option<(f32, f32)> = None;

        for rock in &mut self.rocks {
            match rock.state {
                ROCK_STATE_CARRIED => {
                    if let Some(carrier) = entities.iter().find(|e| e.id == rock.carrier_id) {
                        rock.x = carrier.x;
                        rock.y = carrier.y;
                    } else {
                        rock.state = ROCK_STATE_GROUND;
                        rock.carrier_id = 0;
                    }
                }
                ROCK_STATE_THROWN => {
                    rock.x = (rock.x + rock.vx * dt).clamp(margin, max_x);
                    rock.y = (rock.y + rock.vy * dt).clamp(margin, max_y);
                    rock.flight_timer = (rock.flight_timer - dt).max(0.0);

                    // Check monster impact -> 2.0s stun (no HP damage)
                    let mut hit_monster = false;
                    for target in entities.iter_mut() {
                        if target.kind != EntityKind::Monster || target.hp <= 0.0 {
                            continue;
                        }
                        let hit_r = if target.is_mid_boss() {
                            ROCK_BOSS_HIT_RADIUS
                        } else {
                            ROCK_HIT_RADIUS
                        };
                        let dx = target.x - rock.x;
                        let dy = target.y - rock.y;
                        if dx * dx + dy * dy <= hit_r * hit_r {
                            target.stun_timer = ROCK_STUN_SEC;
                            target.hit_flash_timer = 0.16;
                            target.hurt_timer = 0.28;
                            target.vx = 0.0;
                            target.vy = 0.0;
                            let speed = rock.vx.hypot(rock.vy).max(1.0);
                            let kb = if target.is_mid_boss() { 55.0 } else { 115.0 };
                            target.knockback_vx = (rock.vx / speed) * kb;
                            target.knockback_vy = (rock.vy / speed) * kb;
                            target.set_anim(ANIM_HURT);

                            last_hit_fx.seq = last_hit_fx.seq.wrapping_add(1);
                            last_hit_fx.x = target.x;
                            last_hit_fx.y = target.y - 8.0;
                            last_hit_fx.combo_step = 1;
                            last_hit_fx.damage = 0.0;
                            stun_impact = Some((0.04, 5.5));
                            hit_monster = true;
                            break;
                        }
                    }

                    let hit_wall = !hit_monster
                        && map.resolve_circle_collision(&mut rock.x, &mut rock.y, ROCK_WALL_RADIUS);

                    if hit_monster || hit_wall || rock.flight_timer <= 0.0 {
                        rock.state = ROCK_STATE_GROUND;
                        rock.vx = 0.0;
                        rock.vy = 0.0;
                        rock.flight_timer = 0.0;
                        noise.emit(rock.x, rock.y, config.throw_radius * 0.75);
                    }
                }
                _ => {}
            }
        }

        stun_impact
    }

    /// Writes zero-copy rock records `[id, x, y, state]` into `out`.
    pub fn write_buffer(&self, out: &mut Vec<f32>) {
        out.clear();
        out.reserve(self.rocks.len() * ROCK_RECORD_STRIDE);
        for rock in &self.rocks {
            out.push(rock.id as f32);
            out.push(rock.x);
            out.push(rock.y);
            out.push(rock.state as f32);
        }
    }
}
