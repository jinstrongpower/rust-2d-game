# Horror Co-op Extraction Spec (Friendslop)

Contracts for Stage 2 (Rust Core), Stage 3 (Canvas Frontend), and Stage 4 (Method A Admin Dashboard).
All per-frame Rust <-> JS transfers use **Zero-Copy `Float32Array`** views into WASM linear memory (no per-frame JSON).

## 1. Config Schema (`web/data/config.json`)

Flat-per-section JSON (backward-compatible with `world`, `player.speed`, `network`):
- `world`: `width`, `height`
- `player`: `speed`, `sprintMultiplier`, `carrySlowPerItem`, `maxCarry`, `reviveSec`, `godMode`
- `lighting`: `darknessAlpha`, `flashlightRadius`, `flashlightAngleDeg`, `ambientRadius`, `flickerIntensity`, `heartbeatDistance`
- `noise`: `walkRadius`, `sprintRadius`, `attackRadius`, `throwRadius`, `decayPerSec`
- `ai`: `hearingSensitivity`, `monsterSpeed`, `bossSpeed`, `freezeOnLight`, `fleeOnLight`, `allyBotCount`, `monsterCount`, `includeMidBoss`
- `extraction`: `roundDurationSec`, `quotaTarget`, `lootCount`, `lootBaseValue`, `zoneX`, `zoneY`, `zoneRadius`
- `network`: `mode`, `simulatedLatencyMs`

## 2. WASM FFI & Hot-Reload API (`core/src/lib.rs`)

Core uses raw `#[no_mangle] pub extern "C" fn` (zero external crates in `core/Cargo.toml`).

### Memory & Config Hot-Reload
- `alloc(len: usize) -> *mut u8` / `dealloc(ptr: *mut u8, len: usize)`: JS copies UTF-8 JSON bytes into WASM memory.
- `update_config_json(ptr: *const u8, len: usize) -> u32`: delegates to Rust `update_config_json(json: &str) -> bool`; returns `1` on valid parse/apply, `0` on error. Applies live tuning immediately (speed, noise, AI, lighting radii, extraction zone/quota, `godMode`) without resetting active positions unless `reset_round()` is called.

### Gameplay Inputs & Co-op Actions
- Existing preserved: `init(w, h)`, `set_input(move_x, move_y, attack)`, `tick(dt_sec)`, `camera_shake()`, `hit_fx_*()`, `combo_*()`.
- `set_sprint(sprinting: u32)` / `set_flashlight(enabled: u32)`
- `set_player_aim(angle: f32)`: radians (`atan2(dy, dx)`), drives flashlight cone & throw direction.
- `player_interact()`: priority order — (1) revive downed ally in range, (2) bank carried loot if in extraction zone, (3) pick up nearest ground loot if `carriedCount < maxCarry`.
- `player_throw_loot()`: throws 1 carried item along `aim` (distraction noise `throwRadius` on landing, state `3=thrown` -> `0=ground`).
- `player_ping(kind: u32)`: `0=help`, `1=loot`, `2=danger`, `3=extract`; attracts/directs ally bots and sets ping flag/event.

### Admin / QA Cheat Helpers
- `reset_round()`: starts fresh round with current `GameConfig` (respawns player, allies, monsters, loot, resets timer/banked).
- `spawn_loot_now()`: spawns 1 extra loot item near world center/random safe point.
- `spawn_monster_now()`: spawns 1 monster at safe distance from extraction zone.
- `clear_monsters()`: removes all active monsters/boss.

## 3. Zero-Copy `Float32Array` Buffers

JS reads each buffer after `tick(dt)` via `new Float32Array(wasm.memory.buffer, ptr(), len())`:

### A. Entity Render Buffer (backward-compatible extension)
- Exports: `render_buffer_ptr()`, `render_buffer_len()`, `render_record_stride()` -> `10` (indices `0..8` unchanged).
- Record (stride 10): `[sprite_id, anim_id, frame_idx, x, y, flip_x, hit_flash, hp_ratio, aim_angle, flags]`
- `sprite_id`: `0=Hero`, `1=Monster`, `2=MidBoss`, `3=AllyBot` (renderer falls back to `hero` sheet with tint if `ally` asset absent).
- `flags` bitmask (`u32` as `f32`): `1=downed`, `2=sprinting`, `4=flashlight_on`, `8=frozen_by_light`, `16=carrying_loot`, `32=ping_active`.

### B. Loot Buffer
- Exports: `loot_buffer_ptr()`, `loot_buffer_len()`, `loot_record_stride()` -> `5`.
- Record (stride 5): `[id, x, y, value, state]` where `state`: `0=ground`, `1=carried`, `2=banked`, `3=thrown`.

### C. Noise Wave Buffer
- Exports: `noise_buffer_ptr()`, `noise_buffer_len()`, `noise_record_stride()` -> `4`.
- Record (stride 4): `[x, y, radius, alpha]` (`alpha` in `0.0..=1.0`, fades as wave expands/decays).

### D. HUD Stats Buffer (Fixed Length = 14)
- Exports: `hud_buffer_ptr()`, `hud_buffer_len()` -> `14`.
- Indices:
  `0: round`, `1: timeLeft`, `2: bankedValue`, `3: quotaTarget`, `4: carriedCount`, `5: carriedValue`, `6: extractionZoneX`, `7: extractionZoneY`, `8: extractionZoneR`, `9: nearestMonsterDist`, `10: playerState` (`0=alive, 1=downed, 2=extracted`), `11: roundStatus` (`0=playing, 1=won, 2=lost`), `12: allyAliveCount`, `13: allyTotalCount`.

## 4. Stage 2 (Rust Core) Behavior Summary

- Split into focused modules (`core/src/config.rs`, `core/src/extraction.rs`, `core/src/ai.rs`) to keep files `< 350` lines.
- **Noise & Monster AI**: movement/attack/throw emit noise waves; monsters investigate loudest wave within `radius * hearingSensitivity`; flashlight cone applies `freezeOnLight` or `fleeOnLight`.
- **Ally Bots**: follow player/pings, pick up & bank loot, revive downed player/allies; can be downed by monsters and revived by player (`reviveSec`).
- **Round Loop**: win when `bankedValue >= quotaTarget` and player is in extraction zone (or timer expires with quota met); lose on timeout below quota or all players+allies downed (unless `godMode`).

## 5. Stage 3 (Frontend) Behavior Summary

- **Lighting Pass**: offscreen darkness canvas filled with `darknessAlpha`, punched out via `destination-out` radial ambient circle (`ambientRadius`) + aimed flashlight cone (`flashlightRadius`, `flashlightAngleDeg`) + subtle flicker (`flickerIntensity`) for player & alive allies.
- **Visuals & Audio**: draw extraction zone ring, loot items, expanding noise ripples, downed/revive progress ring, ping icon, and WebAudio procedural heartbeat/footstep/ping cues scaled by `nearestMonsterDist <= heartbeatDistance`.
- **Controls**: WASD/touch stick move, Shift sprint, Mouse/right-stick aim, `E`/button interact, `Q`/button throw loot, `1-4` or `G` ping, `F` toggle flashlight, Space/click attack.
- **HUD**: reads fixed 14-float HUD buffer only (timer, quota progress, carried count/value, ally status, win/loss overlay with retry).

## 6. Stage 4 (Admin Dashboard — Method A Security Rule)

- `scripts/build.sh` generates `web/pkg/build-flags.json`:
  - Default production build: `{"adminEnabled": false}`
  - Dev/QA build (`WITH_ADMIN=1 ./scripts/build.sh`): `{"adminEnabled": true}`
- `web/main.js` dynamically imports `./admin.js` **ONLY IF**:
  1. `location.hostname === "localhost" || location.hostname === "127.0.0.1"`, **OR**
  2. `web/pkg/build-flags.json` returns `adminEnabled === true`.
- In public production builds (e.g. GitHub Pages), `admin.js` is never loaded or exposed (and `build.sh` may omit/skip copying admin flags).
- When active, `admin.js` binds a collapsible dev panel (`F9` / backtick toggle) with live sliders/toggles synced to `config.json` -> `update_config_json()`, cheat buttons (`reset_round`, `spawn_loot_now`, `spawn_monster_now`, `clear_monsters`, `godMode`), and JSON export/copy.
