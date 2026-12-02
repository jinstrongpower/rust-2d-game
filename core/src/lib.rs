//! WASM entry point & Zero-Copy Float32Array render buffer exposure.
//!
//! JS reads the linear memory directly without per-frame JSON serialization:
//! `new Float32Array(wasm.exports.memory.buffer, ptr, len)`

pub mod ai;
pub mod combat;
pub mod dummy_server;
pub mod game;

use std::sync::{Mutex, OnceLock};

use dummy_server::{DummyServer, Transport};
use game::{GameConfig, PlayerInput, RENDER_RECORD_STRIDE};

struct Engine {
    server: DummyServer,
    render_buffer: Vec<f32>,
}

impl Engine {
    fn new(world_width: f32, world_height: f32) -> Self {
        let mut config = GameConfig::default();
        if world_width > 0.0 {
            config.world_width = world_width;
        }
        if world_height > 0.0 {
            config.world_height = world_height;
        }
        let server = DummyServer::new(config, 0.0);
        let mut render_buffer = Vec::new();
        server.state.write_render_buffer(&mut render_buffer);
        Self {
            server,
            render_buffer,
        }
    }
}

static ENGINE: OnceLock<Mutex<Engine>> = OnceLock::new();

fn engine() -> &'static Mutex<Engine> {
    ENGINE.get_or_init(|| Mutex::new(Engine::new(640.0, 360.0)))
}

#[no_mangle]
pub extern "C" fn init(world_width: f32, world_height: f32) {
    let mut guard = engine().lock().expect("engine mutex poisoned");
    *guard = Engine::new(world_width, world_height);
}

#[no_mangle]
pub extern "C" fn set_input(move_x: f32, move_y: f32, attack: u32) {
    let mut guard = engine().lock().expect("engine mutex poisoned");
    guard.server.send_client_input(
        1,
        PlayerInput {
            move_x,
            move_y,
            attack: attack != 0,
        },
    );
}

#[no_mangle]
pub extern "C" fn tick(dt_sec: f32) {
    let mut guard = engine().lock().expect("engine mutex poisoned");
    guard.server.tick(dt_sec);
    let _ = guard.server.transport.poll_incoming();
    let Engine {
        server,
        render_buffer,
    } = &mut *guard;
    server.state.write_render_buffer(render_buffer);
}

#[no_mangle]
pub extern "C" fn render_buffer_ptr() -> *const f32 {
    let guard = engine().lock().expect("engine mutex poisoned");
    guard.render_buffer.as_ptr()
}

#[no_mangle]
pub extern "C" fn render_buffer_len() -> usize {
    let guard = engine().lock().expect("engine mutex poisoned");
    guard.render_buffer.len()
}

#[no_mangle]
pub extern "C" fn render_record_stride() -> usize {
    RENDER_RECORD_STRIDE
}

#[no_mangle]
pub extern "C" fn camera_shake() -> f32 {
    let guard = engine().lock().expect("engine mutex poisoned");
    guard.server.state.camera_shake
}

#[no_mangle]
pub extern "C" fn hit_fx_seq() -> u32 {
    let guard = engine().lock().expect("engine mutex poisoned");
    guard.server.state.last_hit_fx.seq
}

#[no_mangle]
pub extern "C" fn hit_fx_x() -> f32 {
    let guard = engine().lock().expect("engine mutex poisoned");
    guard.server.state.last_hit_fx.x
}

#[no_mangle]
pub extern "C" fn hit_fx_y() -> f32 {
    let guard = engine().lock().expect("engine mutex poisoned");
    guard.server.state.last_hit_fx.y
}

#[no_mangle]
pub extern "C" fn hit_fx_combo() -> u32 {
    let guard = engine().lock().expect("engine mutex poisoned");
    guard.server.state.last_hit_fx.combo_step
}

#[no_mangle]
pub extern "C" fn hit_fx_damage() -> f32 {
    let guard = engine().lock().expect("engine mutex poisoned");
    guard.server.state.last_hit_fx.damage
}

#[no_mangle]
pub extern "C" fn combo_count() -> u32 {
    let guard = engine().lock().expect("engine mutex poisoned");
    guard.server.state.combo.count
}

#[no_mangle]
pub extern "C" fn combo_max() -> u32 {
    let guard = engine().lock().expect("engine mutex poisoned");
    guard.server.state.combo.max_count
}

#[no_mangle]
pub extern "C" fn combo_timer_ratio() -> f32 {
    let guard = engine().lock().expect("engine mutex poisoned");
    guard.server.state.combo.timer_ratio()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wasm_ffi_exposes_hero_and_monster_render_buffer() {
        init(640.0, 360.0);
        set_input(1.0, 0.0, 0);
        tick(0.05);

        assert_eq!(render_record_stride(), 8);
        let expected_entities = 1 + game::MONSTER_COUNT + game::MID_BOSS_COUNT;
        let len = render_buffer_len();
        assert_eq!(len, expected_entities * 8);

        let ptr = render_buffer_ptr();
        assert!(!ptr.is_null());

        let slice = unsafe { std::slice::from_raw_parts(ptr, len) };
        assert_eq!(slice[0], 0.0); // sprite_id = HERO
        assert_eq!(slice[1], 1.0); // anim_id = WALK
        assert_eq!(slice[8], 1.0); // sprite_id = MONSTER
        assert_eq!(slice[(expected_entities - 1) * 8], 2.0); // sprite_id = MID_BOSS
    }
}
