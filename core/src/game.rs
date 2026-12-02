//! Headless 2D game state, movement, collision bounds, and gameplay animation timers.
//!
//! Absolute rule: Never handle images, PNGs, or pixels here.
//! Only manage simulation state and numeric IDs (`sprite_id`, `anim_id`, `frame_idx`).

pub const RENDER_RECORD_STRIDE: usize = 6;

pub const SPRITE_HERO: u32 = 0;

pub const ANIM_IDLE: u32 = 0;
pub const ANIM_WALK: u32 = 1;
pub const ANIM_ATTACK: u32 = 2;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlayerInput {
    pub move_x: f32,
    pub move_y: f32,
    pub attack: bool,
}

impl Default for PlayerInput {
    fn default() -> Self {
        Self {
            move_x: 0.0,
            move_y: 0.0,
            attack: false,
        }
    }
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
    pub attack_frame_duration: f32,
}

impl Default for GameConfig {
    fn default() -> Self {
        Self {
            world_width: 640.0,
            world_height: 360.0,
            player_speed: 140.0,
            idle_frames: 4,
            walk_frames: 4,
            attack_frames: 4,
            idle_frame_duration: 0.25,
            walk_frame_duration: 0.12,
            attack_frame_duration: 0.08,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Entity {
    pub id: u32,
    pub sprite_id: u32,
    pub anim_id: u32,
    pub frame_idx: u32,
    pub anim_timer: f32,
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub flip_x: bool,
    pub attack_timer: f32,
}

impl Entity {
    pub fn new_hero(id: u32, x: f32, y: f32) -> Self {
        Self {
            id,
            sprite_id: SPRITE_HERO,
            anim_id: ANIM_IDLE,
            frame_idx: 0,
            anim_timer: 0.0,
            x,
            y,
            vx: 0.0,
            vy: 0.0,
            flip_x: false,
            attack_timer: 0.0,
        }
    }

    fn set_anim(&mut self, next_anim: u32) {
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
}

impl GameState {
    pub fn new(config: GameConfig) -> Self {
        let hero = Entity::new_hero(1, config.world_width * 0.5, config.world_height * 0.5);
        Self {
            config,
            entities: vec![hero],
            tick_count: 0,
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

        entity.vx = dx * self.config.player_speed;
        entity.vy = dy * self.config.player_speed;

        if dx < -0.01 {
            entity.flip_x = true;
        } else if dx > 0.01 {
            entity.flip_x = false;
        }

        if input.attack && entity.attack_timer <= 0.0 {
            entity.attack_timer =
                self.config.attack_frames as f32 * self.config.attack_frame_duration;
            entity.set_anim(ANIM_ATTACK);
        }
    }

    pub fn tick(&mut self, dt_sec: f32) {
        let dt = dt_sec.clamp(0.0, 0.1);
        self.tick_count = self.tick_count.wrapping_add(1);

        let margin = 16.0;
        let max_x = (self.config.world_width - margin).max(margin);
        let max_y = (self.config.world_height - margin).max(margin);

        for entity in &mut self.entities {
            entity.x = (entity.x + entity.vx * dt).clamp(margin, max_x);
            entity.y = (entity.y + entity.vy * dt).clamp(margin, max_y);

            if entity.attack_timer > 0.0 {
                entity.attack_timer = (entity.attack_timer - dt).max(0.0);
                entity.set_anim(ANIM_ATTACK);
            } else if entity.vx.abs() > 0.01 || entity.vy.abs() > 0.01 {
                entity.set_anim(ANIM_WALK);
            } else {
                entity.set_anim(ANIM_IDLE);
            }

            let (frame_count, frame_duration) = match entity.anim_id {
                ANIM_ATTACK => (self.config.attack_frames, self.config.attack_frame_duration),
                ANIM_WALK => (self.config.walk_frames, self.config.walk_frame_duration),
                _ => (self.config.idle_frames, self.config.idle_frame_duration),
            };

            if frame_count > 0 && frame_duration > 0.0 {
                entity.anim_timer += dt;
                while entity.anim_timer >= frame_duration {
                    entity.anim_timer -= frame_duration;
                    entity.frame_idx = (entity.frame_idx + 1) % frame_count;
                }
            }
        }
    }

    /// Writes zero-copy render records into `out`:
    /// `[sprite_id, anim_id, frame_idx, x, y, flip_x]` per entity.
    pub fn write_render_buffer(&self, out: &mut Vec<f32>) {
        out.clear();
        out.reserve(self.entities.len() * RENDER_RECORD_STRIDE);
        for entity in &self.entities {
            out.push(entity.sprite_id as f32);
            out.push(entity.anim_id as f32);
            out.push(entity.frame_idx as f32);
            out.push(entity.x);
            out.push(entity.y);
            out.push(if entity.flip_x { 1.0 } else { 0.0 });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hero_moves_flips_and_animates() {
        let mut state = GameState::new(GameConfig::default());
        let start_x = state.entities[0].x;

        state.apply_input(
            1,
            PlayerInput {
                move_x: -1.0,
                move_y: 0.0,
                attack: false,
            },
        );
        state.tick(0.05);
        state.tick(0.08);

        let hero = &state.entities[0];
        assert!(hero.x < start_x);
        assert!(hero.flip_x);
        assert_eq!(hero.anim_id, ANIM_WALK);
        assert_eq!(hero.frame_idx, 1);
    }

    #[test]
    fn attack_animation_takes_priority_then_returns_to_idle() {
        let config = GameConfig::default();
        let mut state = GameState::new(config);

        state.apply_input(
            1,
            PlayerInput {
                move_x: 0.0,
                move_y: 0.0,
                attack: true,
            },
        );
        state.tick(0.05);
        assert_eq!(state.entities[0].anim_id, ANIM_ATTACK);

        // Advance past total attack duration (4 * 0.08 = 0.32s)
        for _ in 0..4 {
            state.tick(0.1);
        }
        assert_eq!(state.entities[0].anim_id, ANIM_IDLE);
    }

    #[test]
    fn render_buffer_matches_six_float_stride() {
        let state = GameState::new(GameConfig::default());
        let mut buf = Vec::new();
        state.write_render_buffer(&mut buf);

        assert_eq!(buf.len(), RENDER_RECORD_STRIDE);
        assert_eq!(buf[0], SPRITE_HERO as f32);
        assert_eq!(buf[1], ANIM_IDLE as f32);
        assert_eq!(buf[2], 0.0);
        assert_eq!(buf[3], 320.0);
        assert_eq!(buf[4], 180.0);
        assert_eq!(buf[5], 0.0);
    }
}
