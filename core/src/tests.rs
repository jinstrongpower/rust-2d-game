//! Unit tests for Horror Co-op Extraction core systems and WASM FFI.

use crate::config::GameConfig;
use crate::extraction::{LOOT_STATE_BANKED, LOOT_STATE_CARRIED, LOOT_STATE_GROUND, LOOT_STATE_THROWN, ROUND_LOST, ROUND_WON};
use crate::game::{Entity, EntityKind, GameState, PlayerInput, FLAG_DOWNED, FLAG_FLASHLIGHT_ON, FLAG_FROZEN_BY_LIGHT, HUD_BUFFER_LEN, RENDER_RECORD_STRIDE, SPRITE_ALLY, SPRITE_HERO, SPRITE_MID_BOSS, SPRITE_MONSTER};
use crate::{
    alloc, clear_monsters, dealloc, hud_buffer_len, hud_buffer_ptr, init, loot_buffer_len,
    loot_record_stride, noise_record_stride, render_buffer_len, render_buffer_ptr,
    render_record_stride, set_input, spawn_loot_now, spawn_monster_now, tick, update_config_json,
};

#[test]
fn config_json_hot_reload_supports_partial_and_rejects_invalid() {
    let mut state = GameState::new(GameConfig::default());
    let hero_start = (state.entities[0].x, state.entities[0].y);

    let ok = state.update_config_json(
        r#"{
            "player": { "speed": 210, "godMode": true },
            "ai": { "monsterSpeed": 99, "allyBotCount": 3, "monsterCount": 2, "includeMidBoss": false },
            "extraction": { "quotaTarget": 750 }
        }"#,
    );
    assert!(ok);
    assert_eq!(state.config.player_speed, 210.0);
    assert!(state.config.god_mode);
    assert_eq!(state.config.monster_speed, 99.0);
    assert_eq!(state.config.quota_target, 750.0);
    // Live entity counts adjusted without resetting hero position
    assert_eq!((state.entities[0].x, state.entities[0].y), hero_start);
    assert_eq!(state.entities.iter().filter(|e| e.kind == EntityKind::AllyBot).count(), 3);
    assert_eq!(state.entities.iter().filter(|e| e.kind == EntityKind::Monster).count(), 2);

    // Invalid JSON returns false and preserves existing config
    assert!(!state.update_config_json("{ invalid json"));
    assert_eq!(state.config.player_speed, 210.0);
}

#[test]
fn noise_emission_attracts_monsters_via_hearing_aggro() {
    let mut cfg = GameConfig::default();
    cfg.ally_bot_count = 0;
    cfg.monster_count = 0;
    cfg.include_mid_boss = false;
    cfg.freeze_on_light = false;
    let mut state = GameState::new(cfg);
    state.entities[0].x = 60.0;
    state.entities[0].y = 180.0;
    state.entities[0].flashlight_on = false;
    state.entities.push(Entity::new_monster(2, 320.0, 180.0));

    // Emit a loud noise wave at (220, 180) within monster hearing range
    state.noise.emit(220.0, 180.0, 160.0);
    let start_x = state.entities[1].x;
    for _ in 0..15 {
        state.tick(0.05);
    }
    assert!(state.entities[1].x < start_x - 10.0, "monster should move toward noise");
}

#[test]
fn flashlight_cone_freezes_or_flees_monster() {
    let mut cfg = GameConfig::default();
    cfg.ally_bot_count = 0;
    cfg.monster_count = 0;
    cfg.include_mid_boss = false;
    cfg.freeze_on_light = true;
    cfg.flee_on_light = false;
    let mut state = GameState::new(cfg);
    state.entities[0].x = 100.0;
    state.entities[0].y = 180.0;
    state.entities[0].flashlight_on = true;
    state.entities[0].aim_angle = 0.0; // aiming +X
    state.entities.push(Entity::new_monster(2, 180.0, 180.0));

    let mx0 = state.entities[1].x;
    state.tick(0.05);
    assert!(state.entities[1].frozen_by_light);
    assert_eq!(state.entities[1].vx, 0.0);
    assert!((state.entities[1].x - mx0).abs() < 0.01);

    // Switch to fleeOnLight mode
    state.config.freeze_on_light = false;
    state.config.flee_on_light = true;
    for _ in 0..6 {
        state.tick(0.05);
    }
    assert!(state.entities[1].x > mx0 + 5.0, "monster should flee away from flashlight");
}

#[test]
fn loot_pickup_throw_bank_and_quota_win() {
    let mut cfg = GameConfig::default();
    cfg.ally_bot_count = 0;
    cfg.monster_count = 0;
    cfg.include_mid_boss = false;
    cfg.quota_target = 100.0;
    cfg.loot_count = 2;
    let mut state = GameState::new(cfg);

    // Place 2 loot items near hero outside extraction zone
    state.entities[0].x = 220.0;
    state.entities[0].y = 180.0;
    state.extraction.items[0].x = 225.0;
    state.extraction.items[0].y = 180.0;
    state.extraction.items[0].value = 120.0;
    state.extraction.items[1].x = 230.0;
    state.extraction.items[1].y = 180.0;
    state.extraction.items[1].value = 50.0;

    // Pick up both items
    assert!(state.player_interact());
    assert!(state.player_interact());
    assert_eq!(state.extraction.carried_by(1).0, 2);
    assert_eq!(state.extraction.items[0].state, LOOT_STATE_CARRIED);

    // Throw 1 item along +X and verify it lands & emits throw noise
    state.set_player_aim(0.0);
    assert!(state.player_throw_loot());
    assert_eq!(state.extraction.items[0].state, LOOT_STATE_THROWN);
    let mut landed = false;
    for _ in 0..20 {
        state.tick(0.05);
        if state.extraction.items[0].state == LOOT_STATE_GROUND {
            landed = true;
            break;
        }
    }
    assert!(landed);
    assert!(!state.noise.waves.is_empty(), "thrown loot should emit distraction noise on landing");

    // Pick up the 120-value item again, move into extraction zone, bank & win
    state.entities[0].x = state.extraction.items[0].x;
    state.entities[0].y = state.extraction.items[0].y;
    assert!(state.player_interact());
    state.entities[0].x = cfg.zone_x;
    state.entities[0].y = cfg.zone_y;
    assert!(state.player_interact());
    assert!(state.extraction.banked_value >= cfg.quota_target);
    assert!(state.extraction.items.iter().any(|i| i.state == LOOT_STATE_BANKED));

    state.tick(0.05);
    assert_eq!(state.extraction.round_status, ROUND_WON);
}

#[test]
fn ally_bot_collects_loot_and_revives_downed_hero() {
    let mut cfg = GameConfig::default();
    cfg.ally_bot_count = 1;
    cfg.monster_count = 0;
    cfg.include_mid_boss = false;
    cfg.revive_sec = 0.6;
    let mut state = GameState::new(cfg);

    // Down the hero right next to the ally
    state.entities[0].downed = true;
    state.entities[0].hp = 0.0;
    state.entities[1].x = state.entities[0].x + 20.0;
    state.entities[1].y = state.entities[0].y;

    for _ in 0..20 {
        state.tick(0.05);
    }
    assert!(!state.entities[0].downed, "ally bot should revive downed hero");
    assert!(state.entities[0].hp > 0.0);

    // Now place a loot item near the ally and let ally collect it
    state.extraction.items[0].x = state.entities[1].x + 18.0;
    state.extraction.items[0].y = state.entities[1].y;
    for _ in 0..10 {
        state.tick(0.05);
    }
    let ally_id = state.entities[1].id;
    let (carried, _) = state.extraction.carried_by(ally_id);
    assert!(carried >= 1 || state.extraction.banked_value > 0.0);
}

#[test]
fn all_survivors_downed_loses_round_unless_god_mode() {
    let mut cfg = GameConfig::default();
    cfg.ally_bot_count = 0;
    cfg.monster_count = 0;
    cfg.include_mid_boss = false;
    let mut state = GameState::new(cfg);
    state.entities[0].downed = true;
    state.entities[0].hp = 0.0;
    state.tick(0.05);
    assert_eq!(state.extraction.round_status, ROUND_LOST);

    // With godMode enabled, hero never takes lethal damage from monsters
    cfg.god_mode = true;
    let mut god_state = GameState::new(cfg);
    god_state.entities[0].flashlight_on = false;
    god_state.entities.push(Entity::new_monster(2, god_state.entities[0].x + 15.0, god_state.entities[0].y));
    for _ in 0..40 {
        god_state.tick(0.05);
    }
    assert!(!god_state.entities[0].downed);
    assert_eq!(god_state.entities[0].hp, 100.0);
}

#[test]
fn wasm_ffi_exposes_all_zero_copy_buffers_and_hot_reload() {
    init(640.0, 360.0);
    assert_eq!(render_record_stride(), RENDER_RECORD_STRIDE);
    assert_eq!(loot_record_stride(), 5);
    assert_eq!(noise_record_stride(), 4);
    assert_eq!(hud_buffer_len(), HUD_BUFFER_LEN);

    set_input(1.0, 0.0, 0);
    tick(0.05);

    let rlen = render_buffer_len();
    let rptr = render_buffer_ptr();
    assert!(!rptr.is_null());
    let rslice = unsafe { std::slice::from_raw_parts(rptr, rlen) };
    assert_eq!(rslice[0], SPRITE_HERO as f32);
    assert_eq!(rslice[9] as u32 & FLAG_FLASHLIGHT_ON, FLAG_FLASHLIGHT_ON);
    assert_eq!(rslice[RENDER_RECORD_STRIDE], SPRITE_ALLY as f32);

    let has_monster = (0..rlen / RENDER_RECORD_STRIDE)
        .any(|i| rslice[i * RENDER_RECORD_STRIDE] == SPRITE_MONSTER as f32);
    let has_boss = (0..rlen / RENDER_RECORD_STRIDE)
        .any(|i| rslice[i * RENDER_RECORD_STRIDE] == SPRITE_MID_BOSS as f32);
    assert!(has_monster && has_boss);

    // Check HUD buffer
    let hslice = unsafe { std::slice::from_raw_parts(hud_buffer_ptr(), hud_buffer_len()) };
    assert_eq!(hslice[0], 1.0); // round 1
    assert!(hslice[1] > 0.0);   // timeLeft
    assert_eq!(hslice[13], 2.0); // allyTotalCount

    // Test alloc + update_config_json + dealloc
    let json = br#"{"extraction":{"quotaTarget":900}}"#;
    let ptr = alloc(json.len());
    unsafe { std::ptr::copy_nonoverlapping(json.as_ptr(), ptr, json.len()) };
    assert_eq!(update_config_json(ptr, json.len()), 1);
    dealloc(ptr, json.len());
    let hslice2 = unsafe { std::slice::from_raw_parts(hud_buffer_ptr(), hud_buffer_len()) };
    assert_eq!(hslice2[3], 900.0);

    // Test cheat helpers
    let loot_before = loot_buffer_len();
    spawn_loot_now();
    assert_eq!(loot_buffer_len(), loot_before + 5);

    clear_monsters();
    let rlen_after_clear = render_buffer_len();
    spawn_monster_now();
    assert_eq!(render_buffer_len(), rlen_after_clear + RENDER_RECORD_STRIDE);

    // Suppress unused import warnings on flag constants
    let _ = (FLAG_DOWNED, FLAG_FROZEN_BY_LIGHT, PlayerInput::default());
}
