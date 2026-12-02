import { HitFxManager } from "./fx.js";
import { AssetResolver, CanvasRenderer, SpriteSheet } from "./renderer.js";

const WASM_URL = "./pkg/rust_2d_game_core.wasm";
const CONFIG_URL = "./data/config.json";
const HERO_META_PATH = "hero.json";
const MONSTER_META_PATH = "monster.json";

async function loadWasm(url) {
  if (WebAssembly.instantiateStreaming) {
    try {
      const { instance } = await WebAssembly.instantiateStreaming(fetch(url));
      return instance.exports;
    } catch {
      // Fallback if server doesn't serve application/wasm MIME type
    }
  }
  const resp = await fetch(url);
  if (!resp.ok) {
    throw new Error(`WASM load failed (${resp.status}). Run ./scripts/build.sh first.`);
  }
  const bytes = await resp.arrayBuffer();
  const { instance } = await WebAssembly.instantiate(bytes);
  return instance.exports;
}

function setupInput(onInteract) {
  const keys = new Set();
  const touchDirs = { up: false, down: false, left: false, right: false };
  let attackQueued = false;

  window.addEventListener("keydown", (e) => {
    onInteract();
    keys.add(e.code);
    if (e.code === "Space" && !e.repeat) {
      attackQueued = true;
      e.preventDefault();
    }
  });

  window.addEventListener("keyup", (e) => {
    keys.delete(e.code);
  });

  document.querySelectorAll("[data-dir]").forEach((btn) => {
    const dir = btn.dataset.dir;
    const press = (ev) => {
      ev.preventDefault();
      onInteract();
      touchDirs[dir] = true;
      btn.classList.add("active");
    };
    const release = (ev) => {
      ev.preventDefault();
      touchDirs[dir] = false;
      btn.classList.remove("active");
    };
    btn.addEventListener("pointerdown", press);
    btn.addEventListener("pointerup", release);
    btn.addEventListener("pointercancel", release);
    btn.addEventListener("pointerleave", release);
  });

  const attackBtn = document.querySelector('[data-action="attack"]');
  if (attackBtn) {
    attackBtn.addEventListener("pointerdown", (ev) => {
      ev.preventDefault();
      onInteract();
      attackQueued = true;
      attackBtn.classList.add("active");
    });
    const clearActive = () => attackBtn.classList.remove("active");
    attackBtn.addEventListener("pointerup", clearActive);
    attackBtn.addEventListener("pointercancel", clearActive);
  }

  return {
    sample() {
      let mx = 0;
      let my = 0;
      if (keys.has("ArrowLeft") || keys.has("KeyA") || touchDirs.left) mx -= 1;
      if (keys.has("ArrowRight") || keys.has("KeyD") || touchDirs.right) mx += 1;
      if (keys.has("ArrowUp") || keys.has("KeyW") || touchDirs.up) my -= 1;
      if (keys.has("ArrowDown") || keys.has("KeyS") || touchDirs.down) my += 1;

      const attack = attackQueued ? 1 : 0;
      attackQueued = false;
      return { mx, my, attack };
    },
  };
}

async function bootstrap() {
  const hud = document.getElementById("hud");
  try {
    const [config, wasm, assetResolver] = await Promise.all([
      fetch(CONFIG_URL).then((r) => r.json()),
      loadWasm(WASM_URL),
      AssetResolver.load(),
    ]);
    const [heroSheet, monsterSheet] = await Promise.all([
      SpriteSheet.load(HERO_META_PATH, assetResolver),
      SpriteSheet.load(MONSTER_META_PATH, assetResolver),
    ]);

    const worldW = config.world.width;
    const worldH = config.world.height;

    wasm.init(worldW, worldH);

    const canvas = document.getElementById("game-canvas");
    const renderer = new CanvasRenderer(canvas, worldW, worldH);
    renderer.registerSheet(0, heroSheet);
    renderer.registerSheet(1, monsterSheet);

    const fx = new HitFxManager();
    const input = setupInput(() => fx.unlockAudio());
    const stride = wasm.render_record_stride();

    let lastHitSeq = wasm.hit_fx_seq();
    let lastTime = performance.now();

    function frame(now) {
      const dtSec = Math.min((now - lastTime) * 0.001, 0.1);
      lastTime = now;

      const { mx, my, attack } = input.sample();
      wasm.set_input(mx, my, attack);
      wasm.tick(dtSec);

      const seq = wasm.hit_fx_seq();
      if (seq !== lastHitSeq) {
        lastHitSeq = seq;
        fx.spawnHit(
          wasm.hit_fx_x(),
          wasm.hit_fx_y(),
          wasm.hit_fx_combo(),
          wasm.hit_fx_damage()
        );
      }
      fx.update(dtSec);

      // Zero-copy view directly over WASM linear memory
      const ptr = wasm.render_buffer_ptr();
      const len = wasm.render_buffer_len();
      const renderBuffer = new Float32Array(wasm.memory.buffer, ptr, len);

      const combo = {
        count: wasm.combo_count(),
        max: wasm.combo_max(),
        ratio: wasm.combo_timer_ratio(),
      };

      renderer.render(renderBuffer, stride, wasm.camera_shake(), fx, combo);
      requestAnimationFrame(frame);
    }

    requestAnimationFrame(frame);
  } catch (err) {
    console.error(err);
    if (hud) {
      hud.textContent = `초기화 오류: ${err.message}`;
    }
  }
}

bootstrap();
