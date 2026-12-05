//! Headless 2D Horror Co-op Extraction `GameState` simulation & zero-copy buffers.
//!
//! Absolute rule: Never handle images, PNGs, or pixels here.
//! Only manage simulation state and numeric IDs (`sprite_id`, `anim_id`, `frame_idx`).

pub use crate::config::GameConfig;
pub use crate::entity::*;

use std::f32::consts::PI;

use crate::ai::{update_ally_ai, update_monster_ai, REVIVE_RANGE};
use crate::combat::{start_attack, ComboTracker, HitFxEvent};
use crate::extraction::{ExtractionState, ROUND_LOST, ROUND_PLAYING, ROUND_WON};
use crate::map::{MapLayout, WALL_THICKNESS};
use crate::noise::NoiseSystem;
use crate::rock::RockSystem;

const HERO_PICKUP_RANGE: f32 = 44.0;
const PING_DURATION_SEC: f32 = 4.0;
const ENTITY_WALL_RADIUS: f32 = 12.0;

#[derive(Debug, Clone)]
pub struct GameState {
    pub config: GameConfig,
    pub map: MapLayout,
    pub entities: Vec<Entity>,
    pub noise: NoiseSystem,
    pub extraction: ExtractionState,
    pub rocks: RockSystem,
    pub ping: Option<PingState>,
    pub next_entity_id: u32,
    pub tick_count: u64,
    pub hitstop_timer: f32,
    pub camera_shake: f32,
    pub combo: ComboTracker,
    pub last_hit_fx: HitFxEvent,
}

impl GameState {
    pub fn new(config: GameConfig) -> Self {
        let map = MapLayout::generate(config.world_width, config.world_height);
        let mut state = Self {
            config,
            map,
            entities: Vec::new(),
            noise: NoiseSystem::default(),
            extraction: ExtractionState::new(&config, 1),
            rocks: RockSystem::default(),
            ping: None,
            next_entity_id: 2,
            tick_count: 0,
            hitstop_timer: 0.0,
            camera_shake: 0.0,
            combo: ComboTracker::default(),
            last_hit_fx: HitFxEvent::default(),
        };
        state.populate_round(1);
        state
    }

    fn populate_round(&mut self, round: u32) {
        self.entities.clear();
        self.noise.clear();
        self.ping = None;
        self.hitstop_timer = 0.0;
        self.camera_shake = 0.0;
        self.combo = ComboTracker::default();
        self.map = MapLayout::generate(self.config.world_width, self.config.world_height);
        self.extraction = ExtractionState::new(&self.config, round);
        self.extraction.spawn_loot_in_rooms(&self.config, &self.map);
        {
            let map = &self.map;
            let extraction = &mut self.extraction;
            self.rocks = RockSystem::spawn_for_map(map, &mut || extraction.next_rand_f32());
        }

        let hx = self.config.zone_x.clamp(28.0, self.config.world_width - 28.0);
        let hy = self.config.zone_y.clamp(28.0, self.config.world_height - 28.0);
        let mut hero = Entity::new_hero(1, hx, hy);
        hero.max_shield = self.config.max_shield.max(0.0);
        hero.shield = hero.max_shield;
        self.entities.push(hero);
        self.next_entity_id = 2;

        for i in 0..self.config.ally_bot_count {
            let offset_y = if i % 2 == 0 { -22.0 } else { 22.0 } * ((i / 2) as f32 + 1.0);
            let ax = (hx + 22.0).clamp(24.0, self.config.world_width - 24.0);
            let ay = (hy + offset_y).clamp(24.0, self.config.world_height - 24.0);
            let id = self.alloc_entity_id();
            self.entities.push(Entity::new_ally(id, ax, ay));
        }

        // Spawn monsters inside each room with count varying by room size
        if self.config.monster_count > 0 {
            let room_specs: Vec<(usize, f32, f32, f32, f32, usize)> = self
                .map
                .monster_rooms()
                .map(|(idx, r)| (idx, r.x, r.y, r.w, r.h, r.monster_quota))
                .collect();
            for (room_idx, rx, ry, rw, rh, quota) in room_specs {
                for _ in 0..quota {
                    self.spawn_monster_in_room(room_idx, rx, ry, rw, rh, false);
                }
            }
        }
        if self.config.include_mid_boss {
            if let Some((room_idx, room)) = self.map.largest_monster_room() {
                let (rx, ry, rw, rh) = (room.x, room.y, room.w, room.h);
                self.spawn_monster_in_room(room_idx, rx, ry, rw, rh, true);
            } else {
                self.spawn_monster_internal(true);
            }
        }
    }

    fn alloc_entity_id(&mut self) -> u32 {
        let id = self.next_entity_id;
        self.next_entity_id = self.next_entity_id.wrapping_add(1).max(2);
        id
    }

    fn spawn_monster_in_room(
        &mut self,
        room_idx: usize,
        rx: f32,
        ry: f32,
        rw: f32,
        rh: f32,
        is_boss: bool,
    ) {
        let pad = WALL_THICKNESS + 28.0;
        let inner_w = (rw - pad * 2.0).max(12.0);
        let inner_h = (rh - pad * 2.0).max(12.0);
        let x = if is_boss {
            rx + rw * 0.5
        } else {
            rx + pad + self.extraction.next_rand_f32() * inner_w
        };
        let y = if is_boss {
            ry + rh * 0.5
        } else {
            ry + pad + self.extraction.next_rand_f32() * inner_h
        };
        let id = self.alloc_entity_id();
        let mut entity = if is_boss {
            Entity::new_mid_boss(id, x, y)
        } else {
            Entity::new_monster(id, x, y)
        };
        entity.home_room_id = room_idx as i32;
        entity.wander_angle = self.extraction.next_rand_f32() * 2.0 * PI;
        entity.wander_timer = 0.4 + self.extraction.next_rand_f32() * 1.6;
        self.entities.push(entity);
    }

    fn spawn_monster_internal(&mut self, is_boss: bool) {
        let rooms: Vec<(usize, f32, f32, f32, f32)> = self
            .map
            .monster_rooms()
            .map(|(idx, r)| (idx, r.x, r.y, r.w, r.h))
            .collect();
        if !rooms.is_empty() {
            let pick = if is_boss {
                rooms.len() - 1
            } else {
                ((self.extraction.next_rand_f32() * rooms.len() as f32) as usize)
                    .min(rooms.len() - 1)
            };
            let (idx, rx, ry, rw, rh) = rooms[pick];
            self.spawn_monster_in_room(idx, rx, ry, rw, rh, is_boss);
            return;
        }
        let margin = 28.0;
        let min_x = (self.config.zone_x + self.config.zone_radius + 95.0)
            .min(self.config.world_width * 0.55);
        let max_x = (self.config.world_width - margin).max(min_x + 10.0);
        let max_y = (self.config.world_height - margin).max(margin + 10.0);
        let x = min_x + self.extraction.next_rand_f32() * (max_x - min_x);
        let y = margin + self.extraction.next_rand_f32() * (max_y - margin);
        let id = self.alloc_entity_id();
        let entity = if is_boss {
            Entity::new_mid_boss(id, x, y)
        } else {
            Entity::new_monster(id, x, y)
        };
        self.entities.push(entity);
    }

    pub fn reset_round(&mut self) {
        let next_round = if self.extraction.round_status == ROUND_WON {
            self.extraction.round + 1
        } else {
            1
        };
        self.populate_round(next_round);
    }

    pub fn update_config_json(&mut self, json: &str) -> bool {
        if !self.config.apply_json(json) {
            return false;
        }
        if self.extraction.time_left > self.config.round_duration_sec {
            self.extraction.time_left = self.config.round_duration_sec;
        }
        if let Some(hero) = self.entities.iter_mut().find(|e| e.kind == EntityKind::Hero) {
            let new_max = self.config.max_shield.max(0.0);
            if (hero.max_shield - new_max).abs() > f32::EPSILON {
                let was_empty = hero.max_shield <= 0.0;
                hero.max_shield = new_max;
                hero.shield = if was_empty {
                    new_max
                } else {
                    hero.shield.min(new_max)
                };
            }
            if self.config.god_mode && hero.downed {
                hero.downed = false;
                hero.hp = hero.max_hp;
                hero.revive_progress = 0.0;
            }
        }
        self.sync_live_entity_counts();
        true
    }

    fn sync_live_entity_counts(&mut self) {
        let cur_allies = self.entities.iter().filter(|e| e.kind == EntityKind::AllyBot).count();
        if cur_allies < self.config.ally_bot_count {
            let (hx, hy) = self
                .entities
                .iter()
                .find(|e| e.kind == EntityKind::Hero)
                .map(|e| (e.x, e.y))
                .unwrap_or((self.config.zone_x, self.config.zone_y));
            for _ in cur_allies..self.config.ally_bot_count {
                let id = self.alloc_entity_id();
                self.entities.push(Entity::new_ally(id, hx + 18.0, hy));
            }
        } else if cur_allies > self.config.ally_bot_count {
            let mut drop = cur_allies - self.config.ally_bot_count;
            let mut i = self.entities.len();
            while i > 0 && drop > 0 {
                i -= 1;
                if self.entities[i].kind == EntityKind::AllyBot {
                    self.entities.remove(i);
                    drop -= 1;
                }
            }
        }

        let cur_mobs = self
            .entities
            .iter()
            .filter(|e| e.kind == EntityKind::Monster && !e.is_mid_boss())
            .count();
        if cur_mobs < self.config.monster_count {
            for _ in cur_mobs..self.config.monster_count {
                self.spawn_monster_internal(false);
            }
        } else if cur_mobs > self.config.monster_count {
            let mut drop = cur_mobs - self.config.monster_count;
            let mut i = self.entities.len();
            while i > 0 && drop > 0 {
                i -= 1;
                if self.entities[i].kind == EntityKind::Monster && !self.entities[i].is_mid_boss() {
                    self.entities.remove(i);
                    drop -= 1;
                }
            }
        }

        let has_boss = self.entities.iter().any(|e| e.is_mid_boss());
        if self.config.include_mid_boss && !has_boss {
            self.spawn_monster_internal(true);
        } else if !self.config.include_mid_boss && has_boss {
            self.entities.retain(|e| !e.is_mid_boss());
        }
    }

    pub fn spawn_loot_now(&mut self) {
        self.extraction.spawn_extra_loot(&self.config);
    }

    pub fn spawn_monster_now(&mut self) {
        self.spawn_monster_internal(false);
    }

    pub fn clear_monsters(&mut self) {
        self.entities.retain(|e| e.kind != EntityKind::Monster);
    }

    pub fn set_sprint(&mut self, sprinting: bool) {
        if let Some(hero) = self.entities.iter_mut().find(|e| e.kind == EntityKind::Hero) {
            hero.sprinting = sprinting;
        }
    }

    pub fn set_flashlight(&mut self, enabled: bool) {
        if let Some(hero) = self.entities.iter_mut().find(|e| e.kind == EntityKind::Hero) {
            hero.flashlight_on = enabled;
        }
    }

    pub fn set_player_aim(&mut self, angle: f32) {
        if !angle.is_finite() {
            return;
        }
        if let Some(hero) = self.entities.iter_mut().find(|e| e.kind == EntityKind::Hero) {
            hero.aim_angle = angle;
        }
    }

    pub fn player_interact(&mut self) -> bool {
        let Some((hx, hy, downed)) = self
            .entities
            .iter()
            .find(|e| e.kind == EntityKind::Hero)
            .map(|e| (e.x, e.y, e.downed))
        else {
            return false;
        };
        if downed {
            return false;
        }

        // 1. Revive downed ally in range
        if let Some(ally) = self.entities.iter_mut().find(|e| {
            e.kind == EntityKind::AllyBot
                && e.downed
                && (e.x - hx).hypot(e.y - hy) <= REVIVE_RANGE
        }) {
            let ally_id = ally.id;
            ally.revive_progress += 0.5;
            if ally.revive_progress >= self.config.revive_sec {
                ally.downed = false;
                ally.hp = (ally.max_hp * 0.5).max(1.0);
                ally.revive_progress = 0.0;
            }
            if let Some(hero) = self.entities.iter_mut().find(|e| e.kind == EntityKind::Hero) {
                hero.revive_target_id = ally_id;
            }
            return true;
        }

        // 2. Bank carried loot inside extraction zone
        if ExtractionState::in_extraction_zone(hx, hy, &self.config) {
            let (count, _) = self.extraction.bank_carried(1);
            if count > 0 {
                return true;
            }
        }

        // 3. Pick up nearest ground rock or loot (prefer whichever is closer)
        let nearest_loot_sq = self
            .extraction
            .nearest_ground_loot(hx, hy)
            .map(|(lx, ly)| (lx - hx).powi(2) + (ly - hy).powi(2));
        let nearest_rock_sq = self
            .rocks
            .rocks
            .iter()
            .filter(|r| r.state == crate::rock::ROCK_STATE_GROUND)
            .map(|r| (r.x - hx).powi(2) + (r.y - hy).powi(2))
            .min_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));

        let rock_closer = match (nearest_rock_sq, nearest_loot_sq) {
            (Some(rsq), Some(lsq)) => rsq <= lsq,
            (Some(_), None) => true,
            _ => false,
        };

        if rock_closer {
            if self.rocks.pickup_nearest(1, hx, hy, HERO_PICKUP_RANGE) {
                return true;
            }
            return self.extraction.pickup_nearest(
                1,
                hx,
                hy,
                HERO_PICKUP_RANGE,
                self.config.max_carry,
            );
        }

        if self
            .extraction
            .pickup_nearest(1, hx, hy, HERO_PICKUP_RANGE, self.config.max_carry)
        {
            return true;
        }
        self.rocks.pickup_nearest(1, hx, hy, HERO_PICKUP_RANGE)
    }

    pub fn player_throw_rock(&mut self) -> bool {
        let Some((hx, hy, aim, downed)) = self
            .entities
            .iter()
            .find(|e| e.kind == EntityKind::Hero)
            .map(|e| (e.x, e.y, e.aim_angle, e.downed))
        else {
            return false;
        };
        if downed {
            return false;
        }
        if self.rocks.throw_one(1, hx, hy, aim) {
            if let Some(hero) = self.entities.iter_mut().find(|e| e.kind == EntityKind::Hero) {
                if hero.attack_timer <= 0.0 {
                    start_attack(hero);
                }
            }
            self.noise.emit(hx, hy, self.config.attack_radius * 0.65);
            true
        } else {
            false
        }
    }

    pub fn player_throw_loot(&mut self) -> bool {
        let Some((hx, hy, aim, downed)) = self
            .entities
            .iter()
            .find(|e| e.kind == EntityKind::Hero)
            .map(|e| (e.x, e.y, e.aim_angle, e.downed))
        else {
            return false;
        };
        if downed {
            return false;
        }
        if self.extraction.throw_one(1, hx, hy, aim) {
            return true;
        }
        self.player_throw_rock()
    }

    pub fn player_ping(&mut self, kind: u32) {
        if let Some(hero) = self.entities.iter_mut().find(|e| e.kind == EntityKind::Hero) {
            hero.ping_timer = PING_DURATION_SEC;
            self.ping = Some(PingState {
                x: hero.x,
                y: hero.y,
                kind: kind.min(3),
                timer: PING_DURATION_SEC,
            });
        }
    }

    pub fn apply_input(&mut self, entity_id: u32, input: PlayerInput) {
        let (carried_count, _) = self.extraction.carried_by(entity_id);
        let mut throw_rock_req = None;
        {
            let Some(entity) = self.entities.iter_mut().find(|e| e.id == entity_id) else {
                return;
            };
            if entity.downed {
                entity.vx = 0.0;
                entity.vy = 0.0;
                return;
            }

            let mut dx = input.move_x.clamp(-1.0, 1.0);
            let mut dy = input.move_y.clamp(-1.0, 1.0);
            let len_sq = dx * dx + dy * dy;
            if len_sq > 1.0 {
                let inv_len = len_sq.sqrt().recip();
                dx *= inv_len;
                dy *= inv_len;
            }

            let sprint_mult = if entity.sprinting { self.config.sprint_multiplier } else { 1.0 };
            let weight_mult = (1.0 - carried_count as f32 * self.config.carry_slow_per_item).max(0.35);
            let attack_mult = if entity.attack_timer > 0.0 { 0.45 } else { 1.0 };
            let speed = self.config.player_speed * sprint_mult * weight_mult * attack_mult;
            entity.vx = dx * speed;
            entity.vy = dy * speed;

            if entity.attack_timer <= 0.0 && (dx.abs() > 0.01 || dy.abs() > 0.01) {
                if dy.abs() > dx.abs() {
                    entity.facing = if dy < 0.0 { Facing::Up } else { Facing::Down };
                } else {
                    entity.facing = Facing::Side;
                    if dx < -0.01 { entity.flip_x = true; } else if dx > 0.01 { entity.flip_x = false; }
                }
            }

            // Attack button throws a picked-up rock instead of dealing continuous melee damage
            if input.attack && entity.attack_timer <= 0.0 {
                throw_rock_req = Some((entity.x, entity.y, entity.aim_angle));
            }
        }

        if let Some((hx, hy, aim)) = throw_rock_req {
            if self.rocks.throw_one(entity_id, hx, hy, aim) {
                if let Some(entity) = self.entities.iter_mut().find(|e| e.id == entity_id) {
                    start_attack(entity);
                }
                self.noise.emit(hx, hy, self.config.attack_radius * 0.65);
            }
        }
    }

    pub fn tick(&mut self, dt_sec: f32) {
        let dt = dt_sec.clamp(0.0, 0.1);
        self.tick_count = self.tick_count.wrapping_add(1);
        self.camera_shake = (self.camera_shake - dt * 42.0).max(0.0);

        if self.hitstop_timer > 0.0 {
            self.hitstop_timer = (self.hitstop_timer - dt).max(0.0);
            return;
        }

        if let Some(p) = &mut self.ping {
            p.timer = (p.timer - dt).max(0.0);
            if p.timer <= 0.0 {
                self.ping = None;
            }
        }

        self.noise.tick(dt, self.config.noise_decay_per_sec);
        update_monster_ai(
            &mut self.entities,
            &self.config,
            &self.map,
            &self.noise,
            self.tick_count,
            dt,
        );
        update_ally_ai(&mut self.entities, &mut self.extraction, &self.config, self.ping, dt);
        self.tick_hero_revive_channel(dt);

        let margin = 20.0;
        let max_x = (self.config.world_width - margin).max(margin);
        let max_y = (self.config.world_height - margin).max(margin);
        let config = self.config;
        let mut emitted_noise: Vec<(f32, f32, f32)> = Vec::new();

        for entity in &mut self.entities {
            entity.hit_flash_timer = (entity.hit_flash_timer - dt).max(0.0);
            entity.ping_timer = (entity.ping_timer - dt).max(0.0);

            if !entity.downed {
                entity.x = (entity.x + (entity.vx + entity.knockback_vx) * dt).clamp(margin, max_x);
                entity.y = (entity.y + (entity.vy + entity.knockback_vy) * dt).clamp(margin, max_y);
                let radius = if entity.is_mid_boss() { 16.0 } else { ENTITY_WALL_RADIUS };
                self.map.resolve_circle_collision(&mut entity.x, &mut entity.y, radius);
            }
            let damp = (1.0 - dt * 11.0).max(0.0);
            entity.knockback_vx *= damp;
            entity.knockback_vy *= damp;

            match entity.kind {
                EntityKind::Hero => update_hero_anim(config, entity, dt, &mut emitted_noise),
                EntityKind::AllyBot => update_ally_anim(config, entity, dt),
                EntityKind::Monster => update_monster_anim(entity, dt),
            }
        }

        for (nx, ny, r) in emitted_noise {
            self.noise.emit(nx, ny, r);
        }
        self.extraction.tick(dt, &self.config, &self.entities, &mut self.noise);
        self.combo.tick(dt);

        // Thrown rocks stun monsters for 2.0s on impact (no continuous melee damage)
        if let Some((hitstop, shake)) = self.rocks.tick(
            dt,
            &self.config,
            &self.map,
            &mut self.entities,
            &mut self.noise,
            &mut self.last_hit_fx,
        ) {
            self.hitstop_timer = hitstop;
            self.camera_shake = self.camera_shake.max(shake);
        }
        self.evaluate_round_status();
    }

    fn tick_hero_revive_channel(&mut self, dt: f32) {
        let Some((hx, hy, downed, target_id)) = self
            .entities
            .iter()
            .find(|e| e.kind == EntityKind::Hero)
            .map(|e| (e.x, e.y, e.downed, e.revive_target_id))
        else {
            return;
        };
        if downed || target_id == 0 {
            return;
        }
        let mut keep = false;
        if let Some(ally) = self.entities.iter_mut().find(|e| e.id == target_id && e.downed) {
            if (ally.x - hx).hypot(ally.y - hy) <= REVIVE_RANGE {
                ally.revive_progress += dt;
                if ally.revive_progress >= self.config.revive_sec {
                    ally.downed = false;
                    ally.hp = (ally.max_hp * 0.5).max(1.0);
                    ally.revive_progress = 0.0;
                } else {
                    keep = true;
                }
            }
        }
        if !keep {
            if let Some(hero) = self.entities.iter_mut().find(|e| e.kind == EntityKind::Hero) {
                hero.revive_target_id = 0;
            }
        }
    }

    fn evaluate_round_status(&mut self) {
        if self.extraction.round_status != ROUND_PLAYING {
            return;
        }
        let hero = self.entities.iter().find(|e| e.kind == EntityKind::Hero);
        let hero_in_zone = hero.map_or(false, |h| {
            !h.downed && ExtractionState::in_extraction_zone(h.x, h.y, &self.config)
        });
        if self.extraction.banked_value >= self.config.quota_target && hero_in_zone {
            self.extraction.round_status = ROUND_WON;
            return;
        }
        if self.extraction.time_left <= 0.0 {
            self.extraction.round_status = if self.extraction.banked_value >= self.config.quota_target {
                ROUND_WON
            } else {
                ROUND_LOST
            };
            return;
        }
        if !self.config.god_mode {
            let any_alive = self
                .entities
                .iter()
                .any(|e| matches!(e.kind, EntityKind::Hero | EntityKind::AllyBot) && !e.downed);
            if !any_alive {
                self.extraction.round_status = ROUND_LOST;
            }
        }
    }

    /// Writes zero-copy render records (stride 10):
    /// `[sprite_id, anim_id, frame_idx, x, y, flip_x, hit_flash, hp_ratio, aim_angle, flags]`
    pub fn write_render_buffer(&self, out: &mut Vec<f32>) {
        out.clear();
        out.reserve(self.entities.len() * RENDER_RECORD_STRIDE);
        for entity in &self.entities {
            let hit_flash = (entity.hit_flash_timer / 0.16).clamp(0.0, 1.0);
            let hp_ratio = if entity.max_hp > 0.0 {
                (entity.hp / entity.max_hp).clamp(0.0, 1.0)
            } else {
                1.0
            };
            let mut flags = 0u32;
            if entity.downed { flags |= FLAG_DOWNED; }
            if entity.sprinting { flags |= FLAG_SPRINTING; }
            if entity.flashlight_on { flags |= FLAG_FLASHLIGHT_ON; }
            if entity.frozen_by_light { flags |= FLAG_FROZEN_BY_LIGHT; }
            if self.extraction.carried_by(entity.id).0 > 0 { flags |= FLAG_CARRYING_LOOT; }
            if entity.ping_timer > 0.0 { flags |= FLAG_PING_ACTIVE; }
            if entity.stun_timer > 0.0 { flags |= FLAG_STUNNED; }
            if entity.shield > 0.0 { flags |= FLAG_HAS_SHIELD; }

            out.push(entity.sprite_id as f32);
            out.push(entity.anim_id as f32);
            out.push(entity.frame_idx as f32);
            out.push(entity.x);
            out.push(entity.y);
            out.push(if entity.flip_x { 1.0 } else { 0.0 });
            out.push(hit_flash);
            out.push(hp_ratio);
            out.push(entity.aim_angle);
            out.push(flags as f32);
        }
    }

    /// Writes fixed 19-float HUD buffer:
    /// indices 0..14 (round/quota/zone/danger/allies/rocks) +
    /// 15: hero_hp, 16: hero_max_hp, 17: hero_shield, 18: hero_max_shield.
    pub fn write_hud_buffer(&self, out: &mut [f32; HUD_BUFFER_LEN]) {
        let hero = self.entities.iter().find(|e| e.kind == EntityKind::Hero);
        let (hx, hy) = hero.map(|h| (h.x, h.y)).unwrap_or((0.0, 0.0));
        let (carried_count, carried_value) = self.extraction.carried_by(1);

        let nearest_monster_dist = self
            .entities
            .iter()
            .filter(|e| e.kind == EntityKind::Monster && e.hp > 0.0)
            .map(|m| (m.x - hx).hypot(m.y - hy))
            .fold(9999.0f32, f32::min);

        let player_state = if self.extraction.round_status == ROUND_WON {
            2.0
        } else if hero.map_or(true, |h| h.downed) {
            1.0
        } else {
            0.0
        };

        let mut ally_total = 0u32;
        let mut ally_alive = 0u32;
        for e in &self.entities {
            if e.kind == EntityKind::AllyBot {
                ally_total += 1;
                if !e.downed { ally_alive += 1; }
            }
        }

        out[0] = self.extraction.round as f32;
        out[1] = self.extraction.time_left;
        out[2] = self.extraction.banked_value;
        out[3] = self.config.quota_target;
        out[4] = carried_count as f32;
        out[5] = carried_value;
        out[6] = self.config.zone_x;
        out[7] = self.config.zone_y;
        out[8] = self.config.zone_radius;
        out[9] = nearest_monster_dist;
        out[10] = player_state;
        out[11] = self.extraction.round_status as f32;
        out[12] = ally_alive as f32;
        out[13] = ally_total as f32;
        out[14] = self.rocks.carried_count(1) as f32;
        out[15] = hero.map_or(0.0, |h| h.hp);
        out[16] = hero.map_or(100.0, |h| h.max_hp);
        out[17] = hero.map_or(0.0, |h| h.shield);
        out[18] = hero.map_or(0.0, |h| h.max_shield);
    }
}
