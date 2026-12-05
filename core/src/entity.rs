//! Entity data model, sprite/anim/flag constants, and per-entity animation ticks.

use crate::combat::{attack_anim_for, combo_spec, start_attack};
use crate::config::GameConfig;

pub const RENDER_RECORD_STRIDE: usize = 10;
pub const HUD_BUFFER_LEN: usize = 19;

pub const SPRITE_HERO: u32 = 0;
pub const SPRITE_MONSTER: u32 = 1;
pub const SPRITE_MID_BOSS: u32 = 2;
pub const SPRITE_ALLY: u32 = 3;

pub const MONSTER_COUNT: usize = 13;
pub const MID_BOSS_COUNT: usize = 1;
pub const MONSTER_BASE_HP: f32 = 100.0;
pub const MID_BOSS_HP: f32 = MONSTER_BASE_HP * 10.0;

pub const FLAG_DOWNED: u32 = 1;
pub const FLAG_SPRINTING: u32 = 2;
pub const FLAG_FLASHLIGHT_ON: u32 = 4;
pub const FLAG_FROZEN_BY_LIGHT: u32 = 8;
pub const FLAG_CARRYING_LOOT: u32 = 16;
pub const FLAG_PING_ACTIVE: u32 = 32;
pub const FLAG_STUNNED: u32 = 64;
pub const FLAG_HAS_SHIELD: u32 = 128;

// Hero / Ally animation rows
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
    AllyBot,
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
pub struct PingState {
    pub x: f32,
    pub y: f32,
    pub kind: u32,
    pub timer: f32,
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
    pub shield: f32,
    pub max_shield: f32,
    pub attack_timer: f32,
    pub attack_elapsed: f32,
    pub attack_has_hit: bool,
    pub combo_step: u32,
    pub combo_window_timer: f32,
    pub queued_attack: bool,
    pub hit_flash_timer: f32,
    pub hurt_timer: f32,
    pub respawn_timer: f32,
    pub aim_angle: f32,
    pub sprinting: bool,
    pub flashlight_on: bool,
    pub downed: bool,
    pub revive_progress: f32,
    pub revive_target_id: u32,
    pub frozen_by_light: bool,
    pub ping_timer: f32,
    pub investigate_x: f32,
    pub investigate_y: f32,
    pub investigate_timer: f32,
    pub melee_cooldown: f32,
    pub step_noise_timer: f32,
    pub stun_timer: f32,
    pub home_room_id: i32,
    pub wander_angle: f32,
    pub wander_timer: f32,
}

impl Entity {
    fn base(id: u32, kind: EntityKind, sprite_id: u32, x: f32, y: f32, hp: f32) -> Self {
        Self {
            id,
            kind,
            sprite_id,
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
            flip_x: kind == EntityKind::Monster,
            facing: Facing::Side,
            hp,
            max_hp: hp,
            shield: 0.0,
            max_shield: 0.0,
            attack_timer: 0.0,
            attack_elapsed: 0.0,
            attack_has_hit: false,
            combo_step: 0,
            combo_window_timer: 0.0,
            queued_attack: false,
            hit_flash_timer: 0.0,
            hurt_timer: 0.0,
            respawn_timer: 0.0,
            aim_angle: 0.0,
            sprinting: false,
            flashlight_on: matches!(kind, EntityKind::Hero | EntityKind::AllyBot),
            downed: false,
            revive_progress: 0.0,
            revive_target_id: 0,
            frozen_by_light: false,
            ping_timer: 0.0,
            investigate_x: x,
            investigate_y: y,
            investigate_timer: 0.0,
            melee_cooldown: 0.0,
            step_noise_timer: 0.0,
            stun_timer: 0.0,
            home_room_id: -1,
            wander_angle: 0.0,
            wander_timer: 0.0,
        }
    }

    /// Absorbs incoming damage with shield first, then subtracts any remainder from HP.
    pub fn apply_damage(&mut self, dmg: f32) {
        if dmg <= 0.0 {
            return;
        }
        let mut remaining = dmg;
        if self.shield > 0.0 {
            let absorbed = self.shield.min(remaining);
            self.shield = (self.shield - absorbed).max(0.0);
            remaining -= absorbed;
        }
        if remaining > 0.0 {
            self.hp = (self.hp - remaining).max(0.0);
        }
    }

    pub fn new_hero(id: u32, x: f32, y: f32) -> Self {
        Self::base(id, EntityKind::Hero, SPRITE_HERO, x, y, 100.0)
    }

    pub fn new_ally(id: u32, x: f32, y: f32) -> Self {
        Self::base(id, EntityKind::AllyBot, SPRITE_ALLY, x, y, 100.0)
    }

    pub fn new_monster(id: u32, x: f32, y: f32) -> Self {
        Self::base(id, EntityKind::Monster, SPRITE_MONSTER, x, y, MONSTER_BASE_HP)
    }

    pub fn new_mid_boss(id: u32, x: f32, y: f32) -> Self {
        Self::base(id, EntityKind::Monster, SPRITE_MID_BOSS, x, y, MID_BOSS_HP)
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

pub fn update_hero_anim(
    config: GameConfig,
    entity: &mut Entity,
    dt: f32,
    emitted_noise: &mut Vec<(f32, f32, f32)>,
) {
    if entity.downed {
        entity.set_anim(ANIM_IDLE);
        return;
    }
    if entity.attack_timer > 0.0 {
        entity.attack_elapsed += dt;
        entity.attack_timer = (entity.attack_timer - dt).max(0.0);
        if entity.attack_timer <= 0.0 && entity.queued_attack {
            start_attack(entity);
            emitted_noise.push((entity.x, entity.y, config.attack_radius));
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

    let moving = entity.vx.abs() > 0.01 || entity.vy.abs() > 0.01;
    if moving {
        entity.step_noise_timer -= dt;
        if entity.step_noise_timer <= 0.0 {
            let (interval, radius) = if entity.sprinting {
                (0.28, config.sprint_radius)
            } else {
                (0.45, config.walk_radius)
            };
            entity.step_noise_timer = interval;
            emitted_noise.push((entity.x, entity.y, radius));
        }
        let walk_anim = if entity.vy.abs() > entity.vx.abs() {
            if entity.vy < 0.0 { ANIM_WALK_UP } else { ANIM_WALK_DOWN }
        } else {
            ANIM_WALK
        };
        entity.set_anim(walk_anim);
    } else {
        entity.step_noise_timer = 0.0;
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

pub fn update_ally_anim(config: GameConfig, entity: &mut Entity, dt: f32) {
    if entity.downed {
        entity.set_anim(ANIM_IDLE);
        return;
    }
    if entity.vx.abs() > 0.01 || entity.vy.abs() > 0.01 {
        let walk_anim = if entity.vy.abs() > entity.vx.abs() {
            if entity.vy < 0.0 { ANIM_WALK_UP } else { ANIM_WALK_DOWN }
        } else {
            ANIM_WALK
        };
        entity.set_anim(walk_anim);
        advance_loop_anim(entity, dt, config.walk_frames, config.walk_frame_duration);
    } else {
        entity.set_anim(ANIM_IDLE);
        advance_loop_anim(entity, dt, config.idle_frames, config.idle_frame_duration);
    }
}

pub fn update_monster_anim(entity: &mut Entity, dt: f32) {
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
    if entity.stun_timer > 0.0 {
        entity.hurt_timer = (entity.hurt_timer - dt).max(0.0);
        entity.set_anim(ANIM_HURT);
        advance_loop_anim(entity, dt, 4, 0.14);
    } else if entity.hurt_timer > 0.0 {
        entity.hurt_timer = (entity.hurt_timer - dt).max(0.0);
        entity.set_anim(ANIM_HURT);
        advance_loop_anim(entity, dt, 4, 0.08);
    } else {
        entity.set_anim(ANIM_IDLE);
        advance_loop_anim(entity, dt, 4, 0.22);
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
