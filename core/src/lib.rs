//! WASM entry point & Zero-Copy Float32Array buffer exposure.
//!
//! JS reads linear memory directly without per-frame JSON serialization:
//! `new Float32Array(wasm.exports.memory.buffer, ptr, len)`

pub mod ai;
pub mod combat;
pub mod config;
pub mod dummy_server;
pub mod entity;
pub mod extraction;
pub mod game;
pub mod map;
pub mod noise;
pub mod rock;

#[cfg(test)]
mod tests;

use std::alloc::{alloc as std_alloc, dealloc as std_dealloc, Layout};
use std::sync::{Mutex, OnceLock};

use dummy_server::{DummyServer, Transport};
use extraction::LOOT_RECORD_STRIDE;
use game::{GameConfig, PlayerInput, HUD_BUFFER_LEN, RENDER_RECORD_STRIDE};
use map::{ROOM_RECORD_STRIDE, WALL_RECORD_STRIDE};
use noise::NOISE_RECORD_STRIDE;
use rock::ROCK_RECORD_STRIDE;

struct Engine {
    server: DummyServer,
    render_buffer: Vec<f32>,
    loot_buffer: Vec<f32>,
    rock_buffer: Vec<f32>,
    room_buffer: Vec<f32>,
    wall_buffer: Vec<f32>,
    noise_buffer: Vec<f32>,
    hud_buffer: [f32; HUD_BUFFER_LEN],
}

impl Engine {
    fn new(world_width: f32, world_height: f32) -> Self {
        let mut cfg = GameConfig::default();
        if world_width > 0.0 {
            cfg.world_width = world_width;
        }
        if world_height > 0.0 {
            cfg.world_height = world_height;
        }
        let server = DummyServer::new(cfg, cfg.simulated_latency_ms);
        let mut engine = Self {
            server,
            render_buffer: Vec::new(),
            loot_buffer: Vec::new(),
            rock_buffer: Vec::new(),
            room_buffer: Vec::new(),
            wall_buffer: Vec::new(),
            noise_buffer: Vec::new(),
            hud_buffer: [0.0; HUD_BUFFER_LEN],
        };
        engine.sync_buffers();
        engine
    }

    fn sync_buffers(&mut self) {
        self.server.state.write_render_buffer(&mut self.render_buffer);
        self.server.state.extraction.write_buffer(&mut self.loot_buffer);
        self.server.state.rocks.write_buffer(&mut self.rock_buffer);
        self.server.state.map.write_room_buffer(&mut self.room_buffer);
        self.server.state.map.write_wall_buffer(&mut self.wall_buffer);
        self.server.state.noise.write_buffer(&mut self.noise_buffer);
        self.server.state.write_hud_buffer(&mut self.hud_buffer);
    }
}

static ENGINE: OnceLock<Mutex<Engine>> = OnceLock::new();

fn engine() -> &'static Mutex<Engine> {
    ENGINE.get_or_init(|| Mutex::new(Engine::new(1280.0, 720.0)))
}

// --- Memory & Config Hot-Reload ---

#[no_mangle]
pub extern "C" fn alloc(len: usize) -> *mut u8 {
    if len == 0 {
        return std::ptr::null_mut();
    }
    let Ok(layout) = Layout::from_size_align(len, 1) else {
        return std::ptr::null_mut();
    };
    unsafe { std_alloc(layout) }
}

#[no_mangle]
pub extern "C" fn dealloc(ptr: *mut u8, len: usize) {
    if ptr.is_null() || len == 0 {
        return;
    }
    if let Ok(layout) = Layout::from_size_align(len, 1) {
        unsafe { std_dealloc(ptr, layout) };
    }
}

#[no_mangle]
pub extern "C" fn update_config_json(ptr: *const u8, len: usize) -> u32 {
    if ptr.is_null() || len == 0 {
        return 0;
    }
    let bytes = unsafe { std::slice::from_raw_parts(ptr, len) };
    let Ok(json) = std::str::from_utf8(bytes) else {
        return 0;
    };
    let mut guard = engine().lock().expect("engine mutex poisoned");
    let ok = guard.server.state.update_config_json(json);
    if ok {
        guard.sync_buffers();
        1
    } else {
        0
    }
}

// --- Core Lifecycle & Inputs ---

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
pub extern "C" fn set_sprint(sprinting: u32) {
    let mut guard = engine().lock().expect("engine mutex poisoned");
    guard.server.state.set_sprint(sprinting != 0);
}

#[no_mangle]
pub extern "C" fn set_flashlight(enabled: u32) {
    let mut guard = engine().lock().expect("engine mutex poisoned");
    guard.server.state.set_flashlight(enabled != 0);
}

#[no_mangle]
pub extern "C" fn set_player_aim(angle: f32) {
    let mut guard = engine().lock().expect("engine mutex poisoned");
    guard.server.state.set_player_aim(angle);
}

#[no_mangle]
pub extern "C" fn player_interact() -> u32 {
    let mut guard = engine().lock().expect("engine mutex poisoned");
    let acted = guard.server.state.player_interact();
    guard.sync_buffers();
    u32::from(acted)
}

#[no_mangle]
pub extern "C" fn player_throw_loot() -> u32 {
    let mut guard = engine().lock().expect("engine mutex poisoned");
    let thrown = guard.server.state.player_throw_loot();
    guard.sync_buffers();
    u32::from(thrown)
}

#[no_mangle]
pub extern "C" fn player_throw_rock() -> u32 {
    let mut guard = engine().lock().expect("engine mutex poisoned");
    let thrown = guard.server.state.player_throw_rock();
    guard.sync_buffers();
    u32::from(thrown)
}

#[no_mangle]
pub extern "C" fn player_ping(kind: u32) {
    let mut guard = engine().lock().expect("engine mutex poisoned");
    guard.server.state.player_ping(kind);
    guard.sync_buffers();
}

#[no_mangle]
pub extern "C" fn tick(dt_sec: f32) {
    let mut guard = engine().lock().expect("engine mutex poisoned");
    guard.server.tick(dt_sec);
    let _ = guard.server.transport.poll_incoming();
    guard.sync_buffers();
}

// --- Admin / QA Helpers ---

#[no_mangle]
pub extern "C" fn reset_round() {
    let mut guard = engine().lock().expect("engine mutex poisoned");
    guard.server.state.reset_round();
    guard.sync_buffers();
}

#[no_mangle]
pub extern "C" fn spawn_loot_now() {
    let mut guard = engine().lock().expect("engine mutex poisoned");
    guard.server.state.spawn_loot_now();
    guard.sync_buffers();
}

#[no_mangle]
pub extern "C" fn spawn_monster_now() {
    let mut guard = engine().lock().expect("engine mutex poisoned");
    guard.server.state.spawn_monster_now();
    guard.sync_buffers();
}

#[no_mangle]
pub extern "C" fn clear_monsters() {
    let mut guard = engine().lock().expect("engine mutex poisoned");
    guard.server.state.clear_monsters();
    guard.sync_buffers();
}

// --- Zero-Copy Float32Array Buffers ---

#[no_mangle]
pub extern "C" fn render_buffer_ptr() -> *const f32 {
    engine().lock().expect("engine mutex poisoned").render_buffer.as_ptr()
}

#[no_mangle]
pub extern "C" fn render_buffer_len() -> usize {
    engine().lock().expect("engine mutex poisoned").render_buffer.len()
}

#[no_mangle]
pub extern "C" fn render_record_stride() -> usize {
    RENDER_RECORD_STRIDE
}

#[no_mangle]
pub extern "C" fn loot_buffer_ptr() -> *const f32 {
    engine().lock().expect("engine mutex poisoned").loot_buffer.as_ptr()
}

#[no_mangle]
pub extern "C" fn loot_buffer_len() -> usize {
    engine().lock().expect("engine mutex poisoned").loot_buffer.len()
}

#[no_mangle]
pub extern "C" fn loot_record_stride() -> usize {
    LOOT_RECORD_STRIDE
}

#[no_mangle]
pub extern "C" fn rock_buffer_ptr() -> *const f32 {
    engine().lock().expect("engine mutex poisoned").rock_buffer.as_ptr()
}

#[no_mangle]
pub extern "C" fn rock_buffer_len() -> usize {
    engine().lock().expect("engine mutex poisoned").rock_buffer.len()
}

#[no_mangle]
pub extern "C" fn rock_record_stride() -> usize {
    ROCK_RECORD_STRIDE
}

#[no_mangle]
pub extern "C" fn room_buffer_ptr() -> *const f32 {
    engine().lock().expect("engine mutex poisoned").room_buffer.as_ptr()
}

#[no_mangle]
pub extern "C" fn room_buffer_len() -> usize {
    engine().lock().expect("engine mutex poisoned").room_buffer.len()
}

#[no_mangle]
pub extern "C" fn room_record_stride() -> usize {
    ROOM_RECORD_STRIDE
}

#[no_mangle]
pub extern "C" fn wall_buffer_ptr() -> *const f32 {
    engine().lock().expect("engine mutex poisoned").wall_buffer.as_ptr()
}

#[no_mangle]
pub extern "C" fn wall_buffer_len() -> usize {
    engine().lock().expect("engine mutex poisoned").wall_buffer.len()
}

#[no_mangle]
pub extern "C" fn wall_record_stride() -> usize {
    WALL_RECORD_STRIDE
}

#[no_mangle]
pub extern "C" fn noise_buffer_ptr() -> *const f32 {
    engine().lock().expect("engine mutex poisoned").noise_buffer.as_ptr()
}

#[no_mangle]
pub extern "C" fn noise_buffer_len() -> usize {
    engine().lock().expect("engine mutex poisoned").noise_buffer.len()
}

#[no_mangle]
pub extern "C" fn noise_record_stride() -> usize {
    NOISE_RECORD_STRIDE
}

#[no_mangle]
pub extern "C" fn hud_buffer_ptr() -> *const f32 {
    engine().lock().expect("engine mutex poisoned").hud_buffer.as_ptr()
}

#[no_mangle]
pub extern "C" fn hud_buffer_len() -> usize {
    HUD_BUFFER_LEN
}

// --- Combat FX & Combo Exports (preserved) ---

#[no_mangle]
pub extern "C" fn camera_shake() -> f32 {
    engine().lock().expect("engine mutex poisoned").server.state.camera_shake
}

#[no_mangle]
pub extern "C" fn hit_fx_seq() -> u32 {
    engine().lock().expect("engine mutex poisoned").server.state.last_hit_fx.seq
}

#[no_mangle]
pub extern "C" fn hit_fx_x() -> f32 {
    engine().lock().expect("engine mutex poisoned").server.state.last_hit_fx.x
}

#[no_mangle]
pub extern "C" fn hit_fx_y() -> f32 {
    engine().lock().expect("engine mutex poisoned").server.state.last_hit_fx.y
}

#[no_mangle]
pub extern "C" fn hit_fx_combo() -> u32 {
    engine().lock().expect("engine mutex poisoned").server.state.last_hit_fx.combo_step
}

#[no_mangle]
pub extern "C" fn hit_fx_damage() -> f32 {
    engine().lock().expect("engine mutex poisoned").server.state.last_hit_fx.damage
}

#[no_mangle]
pub extern "C" fn combo_count() -> u32 {
    engine().lock().expect("engine mutex poisoned").server.state.combo.count
}

#[no_mangle]
pub extern "C" fn combo_max() -> u32 {
    engine().lock().expect("engine mutex poisoned").server.state.combo.max_count
}

#[no_mangle]
pub extern "C" fn combo_timer_ratio() -> f32 {
    engine().lock().expect("engine mutex poisoned").server.state.combo.timer_ratio()
}
