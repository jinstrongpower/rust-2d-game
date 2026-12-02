//! Headless 2D game state, movement, collision bounds, and gameplay animation timers.
//!
//! Absolute rule: Never handle images, PNGs, or pixels here.
//! Only manage simulation state and numeric IDs (`sprite_id`, `anim_id`, `frame_idx`).

use crate::combat::{
    attack_anim_for, combo_spec, resolve_melee_hits, start_attack, ComboTracker, HitFxEvent,
};

pub const RENDER_RECORD_STRIDE: usize = 8;

pub const SPRITE_HERO: u32 = 0;
pub const SPRITE_MONSTER: u32 = 1;
pub const SPRITE_MID_BOSS: u32 = 2;

pub const MONSTER_COUNT: usize = 10;
pub const MID_BOSS_COUNT: usize = 1;
pub const MONSTER_BASE_HP: f32 = 100.0;
pub const MID_BOSS_HP: f32 = MONSTER_BASE_HP * 10.0;

// Hero animation rows
pub const ANIM_IDLE: u32 = 0;
pub const ANIM_WALK: u32 = 1;
pub const ANIM_ATTACK_1: u32 = 2;
pub const ANIM_ATTACK_2: u32 = 3;
pub const ANIM_ATTACK_3: u32 = 4;
pub const ANIM_WALK_UP: u32 = 5;
pub const ANIM_WALK_DOWN: u32 = 6;
pub const ANIM_ATTACK_1_SIDE: u32 = 7;
pub const ANIM_ATTACK_2_SIDE: u32 = 8;
pub const ANIM_ATTACK_3_SIDE: u32 = 9;
pub const ANIM_ATTACK_1_UP: u32 = 10;
pub const ANIM_ATTACK_2_UP: u32 = 11;
pub const ANIM_ATTACK_3_UP: u32 = 12;

// Monster animation rows
pub const ANIM_HURT: u32 = 1;
pub const ANIM_DEAD: u32 = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntityKind {
    Hero,
    Monster,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Facing {
    Side,
    Up,
    Down,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct PlayerInput {
    pub move_x: f32,
    pub move_y: f32,
    pub attack: bool,
}

#[derive(Debug, Clone, Copy)]
pub struct GameConfig {
    pub world_width: f32,
    pub world_height: f32,
    pub player_speed: f32,
    pub idle_frames: u32,
    pub walk_frames: u32,
    pub attack_frames: u32,
    pub idle_frame_duration: f32,
    pub walk_frame_duration: f32,
}

impl Default for GameConfig {
    fn default() -> Self {
        Self {
            world_width: 640.0,
            world_height: 360.0,
            player_speed: 145.0,
            idle_frames: 4,
            walk_frames: 8,
            attack_frames: 8,
            idle_frame_duration: 0.25,
            walk_frame_duration: 0.085,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Entity {
    pub id: u32,
    pub kind: EntityKind,
    pub sprite_id: u32,
    pub anim_id: u32,
    pub frame_idx: u32,
    pub anim_timer: f32,
    pub x: f32,
    pub y: f32,
    pub spawn_x: f32,
    pub spawn_y: f32,
    pub vx: f32,
    pub vy: f32,
    pub knockback_vx: f32,
    pub knockback_vy: f32,
    pub flip_x: bool,
    pub facing: Facing,
    pub hp: f32,
    pub max_hp: f32,
    pub attack_timer: f32,
    pub attack_elapsed: f32,
    pub attack_has_hit: bool,
    pub combo_step: u32,
    pub combo_window_timer: f32,
    pub queued_attack: bool,
    pub hit_flash_timer: f32,
    pub hurt_timer: f32,
    pub respawn_timer: f32,
}

impl Entity {
    pub fn new_hero(id: u32, x: f32, y: f32) -> Self {
        Self {
            id,
            kind: EntityKind::Hero,
            sprite_id: SPRITE_HERO,
            anim_id: ANIM_IDLE,
            frame_idx: 0,
            anim_timer: 0.0,
            x,
            y,
            spawn_x: x,
            spawn_y: y,
            vx: 0.0,
            vy: 0.0,
            knockback_vx: 0.0,
            knockback_vy: 0.0,
            flip_x: false,
            facing: Facing::Side,
            hp: 100.0,
            max_hp: 100.0,
            attack_timer: 0.0,
            attack_elapsed: 0.0,
            attack_has_hit: false,
            combo_step: 0,
            combo_window_timer: 0.0,
            queued_attack: false,
            hit_flash_timer: 0.0,
            hurt_timer: 0.0,
            respawn_timer: 0.0,
        }
    }

    pub fn new_monster(id: u32, x: f32, y: f32) -> Self {
        Self {
            id,
            kind: EntityKind::Monster,
            sprite_id: SPRITE_MONSTER,
            anim_id: ANIM_IDLE,
            frame_idx: 0,
            anim_timer: 0.0,
            x,
            y,
            spawn_x: x,
            spawn_y: y,
            vx: 0.0,
            vy: 0.0,
            knockback_vx: 0.0,
            knockback_vy: 0.0,
            flip_x: true,
            facing: Facing::Side,
            hp: MONSTER_BASE_HP,
            max_hp: MONSTER_BASE_HP,
            attack_timer: 0.0,
            attack_elapsed: 0.0,
            attack_has_hit: false,
            combo_step: 0,
            combo_window_timer: 0.0,
            queued_attack: false,
            hit_flash_timer: 0.0,
            hurt_timer: 0.0,
            respawn_timer: 0.0,
        }
    }

    pub fn new_mid_boss(id: u32, x: f32, y: f32) -> Self {
        let mut boss = Self::new_monster(id, x, y);
        boss.sprite_id = SPRITE_MID_BOSS;
        boss.hp = MID_BOSS_HP;
        boss.max_hp = MID_BOSS_HP;
        boss
    }

    pub fn is_mid_boss(&self) -> bool {
        self.sprite_id == SPRITE_MID_BOSS
    }

    pub fn set_anim(&mut self, next_anim: u32) {
        if self.anim_id != next_anim {
            self.anim_id = next_anim;
            self.frame_idx = 0;
            self.anim_timer = 0.0;
        }
    }
}

#[derive(Debug, Clone)]
pub struct GameState {
    pub config: GameConfig,
    pub entities: Vec<Entity>,
    pub tick_count: u64,
    pub hitstop_timer: f32,
    pub camera_shake: f32,
    pub combo: ComboTracker,
    pub last_hit_fx: HitFxEvent,
}

impl GameState {
    pub fn new(config: GameConfig) -> Self {
        let w = config.world_width;
        let h = config.world_height;
        let mut entities = Vec::with_capacity(1 + MONSTER_COUNT + MID_BOSS_COUNT);
        entities.push(Entity::new_hero(1, w * 0.20, h * 0.55));

        const MONSTER_SPAWNS: [(f32, f32); MONSTER_COUNT] = [
            (0.42, 0.24),
            (0.55, 0.20),
            (0.69, 0.24),
            (0.39, 0.48),
            (0.53, 0.44),
            (0.67, 0.45),
            (0.43, 0.72),
            (0.57, 0.70),
            (0.71, 0.76),
            (0.84, 0.30),
        ];

        for (i, (rx, ry)) in MONSTER_SPAWNS.iter().enumerate() {
            entities.push(Entity::new_monster(2 + i as u32, w * rx, h * ry));
        }

        let boss_id = 2 + MONSTER_COUNT as u32;
        entities.push(Entity::new_mid_boss(boss_id, w * 0.84, h * 0.58));

        Self {
            config,
            entities,
            tick_count: 0,
            hitstop_timer: 0.0,
            camera_shake: 0.0,
            combo: ComboTracker::default(),
            last_hit_fx: HitFxEvent::default(),
        }
    }

    pub fn apply_input(&mut self, entity_id: u32, input: PlayerInput) {
        let Some(entity) = self.entities.iter_mut().find(|e| e.id == entity_id) else {
            return;
        };

        let mut dx = input.move_x.clamp(-1.0, 1.0);
        let mut dy = input.move_y.clamp(-1.0, 1.0);
        let len_sq = dx * dx + dy * dy;
        if len_sq > 1.0 {
            let inv_len = len_sq.sqrt().recip();
            dx *= inv_len;
            dy *= inv_len;
        }

        // Slow movement slightly during melee swing so attacks feel grounded
        let move_scale = if entity.attack_timer > 0.0 { 0.3 } else { 1.0 };
        entity.vx = dx * self.config.player_speed * move_scale;
        entity.vy = dy * self.config.player_speed * move_scale;

        if entity.attack_timer <= 0.0 && (dx.abs() > 0.01 || dy.abs() > 0.01) {
            if dy.abs() > dx.abs() {
                entity.facing = if dy < 0.0 { Facing::Up } else { Facing::Down };
            } else {
                entity.facing = Facing::Side;
                if dx < -0.01 {
                    entity.flip_x = true;
                } else if dx > 0.01 {
                    entity.flip_x = false;
                }
            }
        }

        if input.attack {
            if entity.attack_timer <= 0.0 {
                start_attack(entity);
            } else {
                // Buffer next hit in the 1 -> 2 -> 3 combo
                entity.queued_attack = true;
            }
        }
    }

    pub fn tick(&mut self, dt_sec: f32) {
        let dt = dt_sec.clamp(0.0, 0.1);
        self.tick_count = self.tick_count.wrapping_add(1);

        // Camera shake decays even during hitstop for crisp vibration
        self.camera_shake = (self.camera_shake - dt * 42.0).max(0.0);

        if self.hitstop_timer > 0.0 {
            self.hitstop_timer = (self.hitstop_timer - dt).max(0.0);
            return;
        }

        crate::ai::update_monster_ai(&mut self.entities);

        let margin = 24.0;
        let max_x = (self.config.world_width - margin).max(margin);
        let max_y = (self.config.world_height - margin).max(margin);

        let config = self.config;
        for entity in &mut self.entities {
            entity.hit_flash_timer = (entity.hit_flash_timer - dt).max(0.0);

            // Apply velocity + knockback with exponential damping
            entity.x = (entity.x + (entity.vx + entity.knockback_vx) * dt).clamp(margin, max_x);
            entity.y = (entity.y + (entity.vy + entity.knockback_vy) * dt).clamp(margin, max_y);
            let damp = (1.0 - dt * 11.0).max(0.0);
            entity.knockback_vx *= damp;
            entity.knockback_vy *= damp;

            match entity.kind {
                EntityKind::Hero => Self::update_hero(config, entity, dt),
                EntityKind::Monster => Self::update_monster(entity, dt),
            }
        }

        self.combo.tick(dt);

        if let Some((hitstop, shake)) = resolve_melee_hits(
            &mut self.entities,
            &mut self.combo,
            &mut self.last_hit_fx,
        ) {
            self.hitstop_timer = hitstop;
            self.camera_shake = self.camera_shake.max(shake);
        }
    }

    fn update_hero(config: GameConfig, entity: &mut Entity, dt: f32) {
        if entity.attack_timer > 0.0 {
            entity.attack_elapsed += dt;
            entity.attack_timer = (entity.attack_timer - dt).max(0.0);

            if entity.attack_timer <= 0.0 && entity.queued_attack {
                start_attack(entity);
            }
        } else if entity.combo_window_timer > 0.0 {
            entity.combo_window_timer = (entity.combo_window_timer - dt).max(0.0);
            if entity.combo_window_timer <= 0.0 {
                entity.combo_step = 0;
            }
        }

        if entity.attack_timer > 0.0 {
            let spec = combo_spec(entity.combo_step);
            entity.set_anim(attack_anim_for(entity.combo_step, entity.facing));
            let progress = (entity.attack_elapsed / spec.duration).clamp(0.0, 0.999);
            entity.frame_idx = (progress * config.attack_frames as f32) as u32;
            return;
        }

        if entity.vx.abs() > 0.01 || entity.vy.abs() > 0.01 {
            let walk_anim = if entity.vy.abs() > entity.vx.abs() {
                if entity.vy < 0.0 {
                    ANIM_WALK_UP
                } else {
                    ANIM_WALK_DOWN
                }
            } else {
                ANIM_WALK
            };
            entity.set_anim(walk_anim);
        } else {
            entity.set_anim(ANIM_IDLE);
        }

        let (frames, dur) = match entity.anim_id {
            ANIM_WALK | ANIM_WALK_UP | ANIM_WALK_DOWN => {
                (config.walk_frames, config.walk_frame_duration)
            }
            _ => (config.idle_frames, config.idle_frame_duration),
        };
        advance_loop_anim(entity, dt, frames, dur);
    }

    fn update_monster(entity: &mut Entity, dt: f32) {
        if entity.hp <= 0.0 {
            entity.set_anim(ANIM_DEAD);
            entity.respawn_timer = (entity.respawn_timer - dt).max(0.0);
            advance_loop_anim(entity, dt, 4, 0.2);
            if entity.respawn_timer <= 0.0 {
                entity.hp = entity.max_hp;
                entity.x = entity.spawn_x;
                entity.y = entity.spawn_y;
                entity.knockback_vx = 0.0;
                entity.knockback_vy = 0.0;
                entity.set_anim(ANIM_IDLE);
            }
            return;
        }

        if entity.hurt_timer > 0.0 {
            entity.hurt_timer = (entity.hurt_timer - dt).max(0.0);
            entity.set_anim(ANIM_HURT);
            advance_loop_anim(entity, dt, 4, 0.08);
        } else {
            entity.set_anim(ANIM_IDLE);
            advance_loop_anim(entity, dt, 4, 0.22);
        }
    }

    /// Writes zero-copy render records into `out`:
    /// `[sprite_id, anim_id, frame_idx, x, y, flip_x, hit_flash, hp_ratio]` per entity.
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
            out.push(entity.sprite_id as f32);
            out.push(entity.anim_id as f32);
            out.push(entity.frame_idx as f32);
            out.push(entity.x);
            out.push(entity.y);
            out.push(if entity.flip_x { 1.0 } else { 0.0 });
            out.push(hit_flash);
            out.push(hp_ratio);
        }
    }
}

fn advance_loop_anim(entity: &mut Entity, dt: f32, frame_count: u32, frame_duration: f32) {
    if frame_count > 0 && frame_duration > 0.0 {
        entity.anim_timer += dt;
        while entity.anim_timer >= frame_duration {
            entity.anim_timer -= frame_duration;
            entity.frame_idx = (entity.frame_idx + 1) % frame_count;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hero_chains_three_hit_combo() {
        let mut state = GameState::new(GameConfig::default());

        // 1st hit (default Side facing)
        state.apply_input(1, PlayerInput { attack: true, ..Default::default() });
        state.tick(0.05);
        assert_eq!(state.entities[0].anim_id, ANIM_ATTACK_1_SIDE);
        assert_eq!(state.entities[0].combo_step, 1);

        // Buffer 2nd hit while 1st hit finishes
        state.apply_input(1, PlayerInput { attack: true, ..Default::default() });
        for _ in 0..4 {
            state.tick(0.08);
        }
        assert_eq!(state.entities[0].anim_id, ANIM_ATTACK_2_SIDE);
        assert_eq!(state.entities[0].combo_step, 2);

        // Buffer 3rd hit
        state.apply_input(1, PlayerInput { attack: true, ..Default::default() });
        for _ in 0..4 {
            state.tick(0.08);
        }
        assert_eq!(state.entities[0].anim_id, ANIM_ATTACK_3_SIDE);
        assert_eq!(state.entities[0].combo_step, 3);
    }

    #[test]
    fn hero_uses_up_and_down_attack_animations() {
        let mut state = GameState::new(GameConfig::default());

        // Face up and attack
        state.apply_input(1, PlayerInput { move_y: -1.0, attack: true, ..Default::default() });
        state.tick(0.05);
        assert_eq!(state.entities[0].anim_id, ANIM_ATTACK_1_UP);

        // Wait for attack to finish, then face down and attack
        for _ in 0..10 {
            state.tick(0.08);
        }
        state.apply_input(1, PlayerInput { move_y: 1.0, attack: true, ..Default::default() });
        state.tick(0.05);
        assert_eq!(state.entities[0].anim_id, ANIM_ATTACK_1);
    }

    #[test]
    fn melee_hit_triggers_damage_knockback_hitstop_and_shake() {
        let mut state = GameState::new(GameConfig::default());
        // Position hero right next to monster
        state.entities[0].x = state.entities[1].x - 36.0;
        state.entities[0].y = state.entities[1].y;
        let initial_hp = state.entities[1].hp;
        let initial_mx = state.entities[1].x;

        state.apply_input(1, PlayerInput { attack: true, ..Default::default() });
        state.tick(0.06);
        state.tick(0.06);

        assert!(state.entities[1].hp < initial_hp);
        assert!(state.hitstop_timer > 0.0);
        assert!(state.camera_shake > 0.0);
        assert_eq!(state.last_hit_fx.seq, 1);
        assert_eq!(state.last_hit_fx.combo_step, 1);

        // Advance past hitstop so knockback moves the monster
        state.tick(0.06);
        state.tick(0.05);
        assert!(state.entities[1].x > initial_mx);
    }

    #[test]
    fn render_buffer_matches_eight_float_stride_for_all_entities() {
        let state = GameState::new(GameConfig::default());
        let mut buf = Vec::new();
        state.write_render_buffer(&mut buf);

        let expected = 1 + MONSTER_COUNT + MID_BOSS_COUNT;
        assert_eq!(buf.len(), RENDER_RECORD_STRIDE * expected);
        assert_eq!(buf[0], SPRITE_HERO as f32);
        assert_eq!(buf[RENDER_RECORD_STRIDE], SPRITE_MONSTER as f32);
        assert_eq!(
            buf[RENDER_RECORD_STRIDE * (expected - 1)],
            SPRITE_MID_BOSS as f32
        );
    }

    #[test]
    fn spawns_ten_monsters_and_one_ten_x_hp_mid_boss() {
        let state = GameState::new(GameConfig::default());
        let normal_monsters: Vec<&Entity> = state
            .entities
            .iter()
            .filter(|e| e.kind == EntityKind::Monster && !e.is_mid_boss())
            .collect();
        let bosses: Vec<&Entity> = state
            .entities
            .iter()
            .filter(|e| e.is_mid_boss())
            .collect();

        assert_eq!(normal_monsters.len(), 10);
        assert_eq!(bosses.len(), 1);
        assert_eq!(bosses[0].max_hp, normal_monsters[0].max_hp * 10.0);
        assert_eq!(bosses[0].hp, MID_BOSS_HP);
    }
}
