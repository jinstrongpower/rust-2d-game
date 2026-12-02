import { HitFxManager } from "./fx.js?v=3";
import { AssetResolver, CanvasRenderer, SpriteSheet } from "./renderer.js?v=3";

const BUILD_VER = new URL(import.meta.url).searchParams.get("v") || "3";
const WASM_URL = `./pkg/rust_2d_game_core.wasm?v=${encodeURIComponent(BUILD_VER)}`;
const CONFIG_URL = `./data/config.json?v=${encodeURIComponent(BUILD_VER)}`;
const HERO_META_PATH = "hero.json";
const MONSTER_META_PATH = "monster.json";

async function loadWasm(url) {
  if (WebAssembly.instantiateStreaming) {
    try {
      const { instance } = await WebAssembly.instantiateStreaming(
        fetch(url, { cache: "no-cache" })
      );
      return instance.exports;
    } catch {
      // Fallback if server doesn't serve application/wasm MIME type
    }
  }
  const resp = await fetch(url, { cache: "no-cache" });
  if (!resp.ok) {
    throw new Error(`WASM load failed (${resp.status}). Run ./scripts/build.sh first.`);
  }
  const bytes = await resp.arrayBuffer();
  const { instance } = await WebAssembly.instantiate(bytes);
  return instance.exports;
}

function setupInput(onInteract) {
  const keys = new Set();
  const DIR_VECTORS = {
    "up-left": [-1, -1],
    up: [0, -1],
    "up-right": [1, -1],
    left: [-1, 0],
    right: [1, 0],
    "down-left": [-1, 1],
    down: [0, 1],
    "down-right": [1, 1],
  };
  let padDir = null;
  let padPointerId = null;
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

  const joystick = document.getElementById("joystick");
  const knob = document.getElementById("joystick-knob");
  const SECTORS = [
    "right",
    "down-right",
    "down",
    "down-left",
    "left",
    "up-left",
    "up",
    "up-right",
  ];

  const updateJoystick = (clientX, clientY) => {
    if (!joystick || !knob) return;
    const rect = joystick.getBoundingClientRect();
    const maxRadius = rect.width * 0.3;
    const dx = clientX - (rect.left + rect.width * 0.5);
    const dy = clientY - (rect.top + rect.height * 0.5);
    const dist = Math.hypot(dx, dy);

    if (dist < 10) {
      padDir = null;
      knob.style.transform = "translate3d(0, 0, 0)";
      return;
    }

    const angle = Math.atan2(dy, dx);
    const sector = (Math.round(angle / (Math.PI / 4)) + 8) % 8;
    padDir = SECTORS[sector];

    const clamped = Math.min(dist, maxRadius);
    const kx = Math.cos(angle) * clamped;
    const ky = Math.sin(angle) * clamped;
    knob.style.transform = `translate3d(${kx.toFixed(1)}px, ${ky.toFixed(1)}px, 0)`;
  };

  if (joystick) {
    joystick.addEventListener(
      "touchstart",
      (ev) => {
        ev.preventDefault();
      },
      { passive: false }
    );
    joystick.addEventListener("pointerdown", (ev) => {
      ev.preventDefault();
      onInteract();
      padPointerId = ev.pointerId;
      try {
        joystick.setPointerCapture(ev.pointerId);
      } catch {
        // Fallback: window-level pointer listeners handle dragging
      }
      joystick.classList.add("active");
      updateJoystick(ev.clientX, ev.clientY);
    });
    window.addEventListener("pointermove", (ev) => {
      if (ev.pointerId !== padPointerId) return;
      ev.preventDefault();
      updateJoystick(ev.clientX, ev.clientY);
    });
    const endJoy = (ev) => {
      if (ev.pointerId !== padPointerId) return;
      ev.preventDefault();
      padPointerId = null;
      padDir = null;
      joystick.classList.remove("active");
      if (knob) {
        knob.style.transform = "translate3d(0, 0, 0)";
      }
    };
    window.addEventListener("pointerup", endJoy);
    window.addEventListener("pointercancel", endJoy);
  }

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
      if (keys.has("ArrowLeft") || keys.has("KeyA")) mx -= 1;
      if (keys.has("ArrowRight") || keys.has("KeyD")) mx += 1;
      if (keys.has("ArrowUp") || keys.has("KeyW")) my -= 1;
      if (keys.has("ArrowDown") || keys.has("KeyS")) my += 1;

      if (padDir && DIR_VECTORS[padDir]) {
        mx += DIR_VECTORS[padDir][0];
        my += DIR_VECTORS[padDir][1];
      }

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
    renderer.registerSheet(2, monsterSheet);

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
