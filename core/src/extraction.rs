//! Loot spawning, carry/throw mechanics, extraction zone banking, and round timer.
//!
//! Zero-copy loot buffer format (stride 5): `[id, x, y, value, state]`
//! where `state`: `0=ground, 1=carried, 2=banked, 3=thrown`.

use crate::config::GameConfig;
use crate::game::Entity;
use crate::noise::NoiseSystem;

pub const LOOT_RECORD_STRIDE: usize = 5;

pub const LOOT_STATE_GROUND: u32 = 0;
pub const LOOT_STATE_CARRIED: u32 = 1;
pub const LOOT_STATE_BANKED: u32 = 2;
pub const LOOT_STATE_THROWN: u32 = 3;

pub const ROUND_PLAYING: u32 = 0;
pub const ROUND_WON: u32 = 1;
pub const ROUND_LOST: u32 = 2;

const THROW_SPEED: f32 = 260.0;
const THROW_FLIGHT_SEC: f32 = 0.42;

#[derive(Debug, Clone)]
pub struct LootItem {
    pub id: u32,
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub flight_timer: f32,
    pub value: f32,
    pub state: u32,
    pub carrier_id: u32,
}

#[derive(Debug, Clone)]
pub struct ExtractionState {
    pub round: u32,
    pub time_left: f32,
    pub banked_value: f32,
    pub round_status: u32,
    pub items: Vec<LootItem>,
    pub next_loot_id: u32,
    rng_state: u32,
}

impl ExtractionState {
    pub fn new(config: &GameConfig, round: u32) -> Self {
        let mut state = Self {
            round: round.max(1),
            time_left: config.round_duration_sec,
            banked_value: 0.0,
            round_status: ROUND_PLAYING,
            items: Vec::with_capacity(config.loot_count + 4),
            next_loot_id: 1,
            rng_state: 0x9E37_79B9 ^ round.wrapping_mul(0x85EB_CA6B),
        };
        state.spawn_initial_loot(config);
        state
    }

    pub fn next_rand_f32(&mut self) -> f32 {
        let mut x = self.rng_state;
        if x == 0 {
            x = 0x6D2B_79F5;
        }
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.rng_state = x;
        (x as f32) / (u32::MAX as f32)
    }

    pub fn spawn_initial_loot(&mut self, config: &GameConfig) {
        self.items.clear();
        self.next_loot_id = 1;
        for _ in 0..config.loot_count {
            self.spawn_extra_loot(config);
        }
    }

    pub fn spawn_loot_in_rooms(&mut self, config: &GameConfig, map: &crate::map::MapLayout) {
        self.items.clear();
        self.next_loot_id = 1;
        let rooms: Vec<&crate::map::Room> = map.monster_rooms().map(|(_, r)| r).collect();
        if rooms.is_empty() {
            self.spawn_initial_loot(config);
            return;
        }
        let pad = crate::map::WALL_THICKNESS + 24.0;
        for i in 0..config.loot_count {
            let room = rooms[i % rooms.len()];
            let inner_w = (room.w - pad * 2.0).max(16.0);
            let inner_h = (room.h - pad * 2.0).max(16.0);
            let x = room.x + pad + self.next_rand_f32() * inner_w;
            let y = room.y + pad + self.next_rand_f32() * inner_h;
            let mult = 0.8 + self.next_rand_f32() * 0.6;
            let value = ((config.loot_base_value * mult) / 5.0).round().max(1.0) * 5.0;
            let id = self.next_loot_id;
            self.next_loot_id += 1;
            self.items.push(LootItem {
                id,
                x,
                y,
                vx: 0.0,
                vy: 0.0,
                flight_timer: 0.0,
                value,
                state: LOOT_STATE_GROUND,
                carrier_id: 0,
            });
        }
    }

    pub fn spawn_extra_loot(&mut self, config: &GameConfig) -> u32 {
        let margin = 32.0;
        let min_x = (config.zone_x + config.zone_radius + 36.0).min(config.world_width * 0.45);
        let max_x = (config.world_width - margin).max(min_x + 10.0);
        let max_y = (config.world_height - margin).max(margin + 10.0);

        let mut x = min_x + self.next_rand_f32() * (max_x - min_x);
        let mut y = margin + self.next_rand_f32() * (max_y - margin);
        for _ in 0..6 {
            if !Self::in_extraction_zone(x, y, config) {
                break;
            }
            x = min_x + self.next_rand_f32() * (max_x - min_x);
            y = margin + self.next_rand_f32() * (max_y - margin);
        }

        let mult = 0.8 + self.next_rand_f32() * 0.6;
        let value = ((config.loot_base_value * mult) / 5.0).round().max(1.0) * 5.0;
        let id = self.next_loot_id;
        self.next_loot_id += 1;
        self.items.push(LootItem {
            id,
            x,
            y,
            vx: 0.0,
            vy: 0.0,
            flight_timer: 0.0,
            value,
            state: LOOT_STATE_GROUND,
            carrier_id: 0,
        });
        id
    }

    pub fn in_extraction_zone(x: f32, y: f32, config: &GameConfig) -> bool {
        let dx = x - config.zone_x;
        let dy = y - config.zone_y;
        dx * dx + dy * dy <= config.zone_radius * config.zone_radius
    }

    pub fn carried_by(&self, entity_id: u32) -> (usize, f32) {
        let mut count = 0usize;
        let mut total = 0.0f32;
        for item in &self.items {
            if item.state == LOOT_STATE_CARRIED && item.carrier_id == entity_id {
                count += 1;
                total += item.value;
            }
        }
        (count, total)
    }

    pub fn pickup_nearest(
        &mut self,
        carrier_id: u32,
        x: f32,
        y: f32,
        pickup_range: f32,
        max_carry: usize,
    ) -> bool {
        let (carried, _) = self.carried_by(carrier_id);
        if carried >= max_carry {
            return false;
        }
        let max_sq = pickup_range * pickup_range;
        let mut best_idx = None;
        let mut best_sq = max_sq;
        for (idx, item) in self.items.iter().enumerate() {
            if item.state != LOOT_STATE_GROUND {
                continue;
            }
            let dx = item.x - x;
            let dy = item.y - y;
            let d_sq = dx * dx + dy * dy;
            if d_sq <= best_sq {
                best_sq = d_sq;
                best_idx = Some(idx);
            }
        }
        if let Some(idx) = best_idx {
            self.items[idx].state = LOOT_STATE_CARRIED;
            self.items[idx].carrier_id = carrier_id;
            self.items[idx].x = x;
            self.items[idx].y = y;
            true
        } else {
            false
        }
    }

    pub fn bank_carried(&mut self, carrier_id: u32) -> (usize, f32) {
        let mut count = 0usize;
        let mut value = 0.0f32;
        for item in &mut self.items {
            if item.state == LOOT_STATE_CARRIED && item.carrier_id == carrier_id {
                item.state = LOOT_STATE_BANKED;
                item.carrier_id = 0;
                count += 1;
                value += item.value;
            }
        }
        self.banked_value += value;
        (count, value)
    }

    pub fn throw_one(&mut self, carrier_id: u32, x: f32, y: f32, aim_angle: f32) -> bool {
        let Some(item) = self
            .items
            .iter_mut()
            .find(|i| i.state == LOOT_STATE_CARRIED && i.carrier_id == carrier_id)
        else {
            return false;
        };
        item.state = LOOT_STATE_THROWN;
        item.carrier_id = 0;
        item.x = x;
        item.y = y;
        item.vx = aim_angle.cos() * THROW_SPEED;
        item.vy = aim_angle.sin() * THROW_SPEED;
        item.flight_timer = THROW_FLIGHT_SEC;
        true
    }

    pub fn nearest_ground_loot(&self, x: f32, y: f32) -> Option<(f32, f32)> {
        let mut best: Option<(f32, f32, f32)> = None;
        for item in &self.items {
            if item.state != LOOT_STATE_GROUND {
                continue;
            }
            let d_sq = (item.x - x).powi(2) + (item.y - y).powi(2);
            if best.map_or(true, |(_, _, b)| d_sq < b) {
                best = Some((item.x, item.y, d_sq));
            }
        }
        best.map(|(lx, ly, _)| (lx, ly))
    }

    pub fn tick(
        &mut self,
        dt: f32,
        config: &GameConfig,
        entities: &[Entity],
        noise: &mut NoiseSystem,
    ) {
        if self.round_status == ROUND_PLAYING {
            self.time_left = (self.time_left - dt).max(0.0);
        }

        let margin = 20.0;
        let max_x = (config.world_width - margin).max(margin);
        let max_y = (config.world_height - margin).max(margin);

        for item in &mut self.items {
            match item.state {
                LOOT_STATE_CARRIED => {
                    if let Some(carrier) = entities.iter().find(|e| e.id == item.carrier_id) {
                        item.x = carrier.x;
                        item.y = carrier.y;
                    } else {
                        item.state = LOOT_STATE_GROUND;
                        item.carrier_id = 0;
                    }
                }
                LOOT_STATE_THROWN => {
                    item.x = (item.x + item.vx * dt).clamp(margin, max_x);
                    item.y = (item.y + item.vy * dt).clamp(margin, max_y);
                    item.flight_timer = (item.flight_timer - dt).max(0.0);
                    if item.flight_timer <= 0.0 {
                        item.state = LOOT_STATE_GROUND;
                        item.vx = 0.0;
                        item.vy = 0.0;
                        noise.emit(item.x, item.y, config.throw_radius);
                    }
                }
                _ => {}
            }
        }
    }

    /// Writes zero-copy loot records `[id, x, y, value, state]` into `out`.
    pub fn write_buffer(&self, out: &mut Vec<f32>) {
        out.clear();
        out.reserve(self.items.len() * LOOT_RECORD_STRIDE);
        for item in &self.items {
            out.push(item.id as f32);
            out.push(item.x);
            out.push(item.y);
            out.push(item.value);
            out.push(item.state as f32);
        }
    }
}
