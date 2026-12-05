import { HorrorAudio } from "./audio.js?v=6";
import { HitFxManager } from "./fx.js?v=6";
import { LightingLayer } from "./lighting.js?v=6";
import { AssetResolver, CanvasRenderer, SpriteSheet } from "./renderer.js?v=6";

const BUILD_VER = new URL(import.meta.url).searchParams.get("v") || "6";
const WASM_URL = `./pkg/rust_2d_game_core.wasm?v=${encodeURIComponent(BUILD_VER)}`;
const CONFIG_URL = `./data/config.json?v=${encodeURIComponent(BUILD_VER)}`;
const HERO_META_PATH = "hero.json";
const MONSTER_META_PATH = "monster.json";
const TEXT_ENCODER = new TextEncoder();

const PING_META = {
  0: { label: "HELP!", color: "#f87171" },
  1: { label: "LOOT HERE", color: "#facc15" },
  2: { label: "RUN!", color: "#fb923c" },
  3: { label: "EXTRACT!", color: "#4ade80" },
};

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

function deepMerge(base, override) {
  const out = structuredClone(base);
  if (!override || typeof override !== "object") return out;
  for (const [k, v] of Object.entries(override)) {
    if (v && typeof v === "object" && !Array.isArray(v) && out[k] && typeof out[k] === "object") {
      out[k] = deepMerge(out[k], v);
    } else if (v !== undefined) {
      out[k] = v;
    }
  }
  return out;
}

function decodeTuneParam() {
  try {
    const raw = new URLSearchParams(location.search).get("tune");
    if (!raw) return null;
    const b64 = raw.replace(/-/g, "+").replace(/_/g, "/");
    const pad = b64.length % 4 === 0 ? "" : "=".repeat(4 - (b64.length % 4));
    const bin = atob(b64 + pad);
    const bytes = Uint8Array.from(bin, (c) => c.charCodeAt(0));
    const parsed = JSON.parse(new TextDecoder().decode(bytes));
    return parsed && typeof parsed === "object" ? parsed : null;
  } catch {
    return null;
  }
}

async function maybeLoadAdmin(api) {
  let enabled = location.hostname === "localhost" || location.hostname === "127.0.0.1";
  if (!enabled) {
    try {
      const resp = await fetch(`./pkg/build-flags.json?v=${encodeURIComponent(BUILD_VER)}`, {
        cache: "no-cache",
      });
      if (resp.ok) {
        const flags = await resp.json();
        enabled = flags && flags.adminEnabled === true;
      }
    } catch {
      enabled = false;
    }
  }
  if (!enabled) return;

  try {
    const link = document.createElement("link");
    link.rel = "stylesheet";
    link.href = `./admin.css?v=${encodeURIComponent(BUILD_VER)}`;
    document.head.appendChild(link);
    const { initAdminDashboard } = await import(
      `./admin.js?v=${encodeURIComponent(BUILD_VER)}`
    );
    if (typeof initAdminDashboard === "function") {
      initAdminDashboard(api);
    }
  } catch {
    // Silent fail if admin.js is absent in production
  }
}

function isTypingTarget() {
  const el = document.activeElement;
  if (!el) return false;
  const tag = el.tagName;
  return tag === "INPUT" || tag === "TEXTAREA" || tag === "SELECT" || el.isContentEditable;
}

function setupInput(canvas, worldW, worldH, callbacks) {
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

  let padDir = null;
  let padPointerId = null;
  let attackQueued = false;
  let touchSprint = false;
  let pointerWorld = null;
  let lastMouseTime = 0;

  window.addEventListener("keydown", (e) => {
    if (isTypingTarget()) return;
    callbacks.onGesture();
    keys.add(e.code);

    if (e.repeat) return;
    if (e.code === "Space") {
      attackQueued = true;
      e.preventDefault();
    } else if (e.code === "KeyF") {
      callbacks.onToggleFlashlight();
    } else if (e.code === "KeyE") {
      callbacks.onInteract();
    } else if (e.code === "KeyQ") {
      callbacks.onThrow();
    } else if (e.code === "Digit1") {
      callbacks.onPing(1);
    } else if (e.code === "Digit2") {
      callbacks.onPing(2);
    } else if (e.code === "Digit3") {
      callbacks.onPing(0);
    } else if (e.code === "Digit4") {
      callbacks.onPing(3);
    } else if (e.code === "KeyM") {
      callbacks.onToggleMute();
    }
  });

  window.addEventListener("keyup", (e) => {
    keys.delete(e.code);
  });

  // Mouse aim & click rock throw on canvas
  const updateMouseAim = (ev) => {
    const rect = canvas.getBoundingClientRect();
    if (rect.width <= 0 || rect.height <= 0) return;
    const vp = callbacks.getViewport
      ? callbacks.getViewport()
      : { x: 0, y: 0, w: worldW, h: worldH };
    pointerWorld = {
      x: vp.x + ((ev.clientX - rect.left) / rect.width) * vp.w,
      y: vp.y + ((ev.clientY - rect.top) / rect.height) * vp.h,
    };
    lastMouseTime = performance.now();
  };
  canvas.addEventListener("pointermove", (ev) => {
    if (ev.pointerType === "mouse") updateMouseAim(ev);
  });
  canvas.addEventListener("pointerdown", (ev) => {
    callbacks.onGesture();
    if (ev.pointerType === "mouse" && ev.button === 0) {
      updateMouseAim(ev);
      attackQueued = true;
    }
  });

  // Virtual joystick
  const joystick = document.getElementById("joystick");
  const knob = document.getElementById("joystick-knob");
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
    knob.style.transform = `translate3d(${(Math.cos(angle) * clamped).toFixed(1)}px, ${(Math.sin(angle) * clamped).toFixed(1)}px, 0)`;
  };

  if (joystick) {
    joystick.addEventListener("touchstart", (ev) => ev.preventDefault(), { passive: false });
    joystick.addEventListener("pointerdown", (ev) => {
      ev.preventDefault();
      callbacks.onGesture();
      padPointerId = ev.pointerId;
      try {
        joystick.setPointerCapture(ev.pointerId);
      } catch {}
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
      if (knob) knob.style.transform = "translate3d(0, 0, 0)";
    };
    window.addEventListener("pointerup", endJoy);
    window.addEventListener("pointercancel", endJoy);
  }

  // Mobile action buttons
  const bindTap = (selector, handler) => {
    const btn = document.querySelector(selector);
    if (!btn) return null;
    btn.addEventListener("pointerdown", (ev) => {
      ev.preventDefault();
      callbacks.onGesture();
      btn.classList.add("active");
      handler(btn);
    });
    const clear = () => btn.classList.remove("active");
    btn.addEventListener("pointerup", clear);
    btn.addEventListener("pointercancel", clear);
    return btn;
  };

  bindTap('[data-action="attack"]', () => {
    attackQueued = true;
  });
  bindTap('[data-action="interact"]', () => callbacks.onInteract());
  bindTap('[data-action="throw"]', () => callbacks.onThrow());
  const lightBtn = bindTap('[data-action="flashlight"]', () => callbacks.onToggleFlashlight());

  const sprintBtn = document.querySelector('[data-action="sprint"]');
  if (sprintBtn) {
    sprintBtn.addEventListener("pointerdown", (ev) => {
      ev.preventDefault();
      callbacks.onGesture();
      touchSprint = true;
      sprintBtn.classList.add("active");
    });
    const stopSprint = () => {
      touchSprint = false;
      sprintBtn.classList.remove("active");
    };
    sprintBtn.addEventListener("pointerup", stopSprint);
    sprintBtn.addEventListener("pointercancel", stopSprint);
  }

  document.querySelectorAll("[data-ping]").forEach((btn) => {
    btn.addEventListener("pointerdown", (ev) => {
      ev.preventDefault();
      callbacks.onGesture();
      callbacks.onPing(Number(btn.dataset.ping) || 0);
    });
  });

  return {
    setLightButtonState(on) {
      if (lightBtn) lightBtn.classList.toggle("on", on);
    },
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
      const sprinting = touchSprint || keys.has("ShiftLeft") || keys.has("ShiftRight");
      const attack = attackQueued ? 1 : 0;
      attackQueued = false;
      return { mx, my, attack, sprinting, pointerWorld, lastMouseTime };
    },
  };
}

function formatTime(sec) {
  const s = Math.max(0, Math.ceil(sec));
  const m = Math.floor(s / 60);
  const r = s % 60;
  return `${String(m).padStart(2, "0")}:${String(r).padStart(2, "0")}`;
}

async function bootstrap() {
  const hudHint = document.getElementById("hud");
  try {
    const [defaultConfig, wasm, assetResolver] = await Promise.all([
      fetch(CONFIG_URL).then((r) => r.json()),
      loadWasm(WASM_URL),
      AssetResolver.load(),
    ]);
    const [heroSheet, monsterSheet] = await Promise.all([
      SpriteSheet.load(HERO_META_PATH, assetResolver),
      SpriteSheet.load(MONSTER_META_PATH, assetResolver),
    ]);

    const tuneOverride = decodeTuneParam();
    let runtimeConfig = tuneOverride
      ? deepMerge(defaultConfig, tuneOverride)
      : structuredClone(defaultConfig);

    const worldW = runtimeConfig.world.width;
    const worldH = runtimeConfig.world.height;
    wasm.init(worldW, worldH);

    const lighting = new LightingLayer(runtimeConfig.lighting);
    const audio = new HorrorAudio(runtimeConfig.lighting);
    const fx = new HitFxManager();

    const canvas = document.getElementById("game-canvas");
    const renderer = new CanvasRenderer(canvas, worldW, worldH, lighting);
    renderer.registerSheet(0, heroSheet);
    renderer.registerSheet(1, monsterSheet);
    renderer.registerSheet(2, monsterSheet);
    renderer.registerSheet(3, heroSheet);

    function applyRuntimeConfig(cfg) {
      runtimeConfig = deepMerge(defaultConfig, cfg);
      const bytes = TEXT_ENCODER.encode(JSON.stringify(runtimeConfig));
      let ok = 0;
      if (wasm.alloc && wasm.update_config_json && wasm.dealloc) {
        const ptr = wasm.alloc(bytes.length);
        if (ptr) {
          new Uint8Array(wasm.memory.buffer, ptr, bytes.length).set(bytes);
          ok = wasm.update_config_json(ptr, bytes.length);
          wasm.dealloc(ptr, bytes.length);
        }
      }
      lighting.updateConfig(runtimeConfig.lighting);
      audio.updateConfig(runtimeConfig.lighting);
      return ok === 1;
    }

    // Apply initial config (including any ?tune= override)
    applyRuntimeConfig(runtimeConfig);

    // State & HUD elements
    const elRound = document.getElementById("hud-round");
    const elTimer = document.getElementById("hud-timer");
    const elQuota = document.getElementById("hud-quota");
    const elQuotaFill = document.getElementById("hud-quota-fill");
    const elHpPill = document.getElementById("hud-hp-pill");
    const elHp = document.getElementById("hud-hp");
    const elHpFill = document.getElementById("hud-hp-fill");
    const elShieldPill = document.getElementById("hud-shield-pill");
    const elShield = document.getElementById("hud-shield");
    const elShieldFill = document.getElementById("hud-shield-fill");
    const elCarried = document.getElementById("hud-carried");
    const elRocks = document.getElementById("hud-rocks");
    const elAllies = document.getElementById("hud-allies");
    const elDanger = document.getElementById("hud-danger");
    const btnMute = document.getElementById("btn-mute");
    const overlay = document.getElementById("round-overlay");
    const overlayTitle = document.getElementById("round-title");
    const overlaySub = document.getElementById("round-sub");
    const btnNextRound = document.getElementById("btn-next-round");

    let flashlightOn = true;
    let lastAimAngle = 0;
    let heroPos = { x: worldW * 0.5, y: worldH * 0.5 };
    let lastRoundStatus = 0;
    const pings = [];

    const readHud = () =>
      new Float32Array(wasm.memory.buffer, wasm.hud_buffer_ptr(), wasm.hud_buffer_len());

    const toggleMute = () => {
      const muted = audio.toggleMute();
      if (btnMute) {
        btnMute.textContent = muted ? "SFX OFF" : "SFX ON";
        btnMute.classList.toggle("muted", muted);
      }
    };
    if (btnMute) btnMute.addEventListener("click", toggleMute);

    if (btnNextRound) {
      btnNextRound.addEventListener("click", () => {
        audio.unlock();
        fx.unlockAudio();
        wasm.reset_round();
        lastRoundStatus = 0;
        if (overlay) overlay.classList.remove("show");
      });
    }

    const input = setupInput(canvas, worldW, worldH, {
      getViewport() {
        return {
          x: renderer.camX,
          y: renderer.camY,
          w: renderer.viewWidth,
          h: renderer.viewHeight,
        };
      },
      onGesture() {
        audio.unlock();
        fx.unlockAudio();
      },
      onToggleFlashlight() {
        flashlightOn = !flashlightOn;
        wasm.set_flashlight(flashlightOn ? 1 : 0);
        input.setLightButtonState(flashlightOn);
      },
      onInteract() {
        const before = readHud();
        const prevCarry = before[4];
        const prevBank = before[2];
        const acted = wasm.player_interact();
        if (acted) {
          const after = readHud();
          if (after[2] > prevBank) audio.playBank();
          else if (after[4] > prevCarry) audio.playPickup();
          else audio.playPickup();
        }
      },
      onThrow() {
        if (wasm.player_throw_loot()) {
          audio.playThrow();
        }
      },
      onPing(kind) {
        wasm.player_ping(kind);
        audio.playPing(kind);
        const meta = PING_META[kind] || PING_META[1];
        pings.push({
          x: heroPos.x,
          y: heroPos.y,
          label: meta.label,
          color: meta.color,
          life: 1.8,
          maxLife: 1.8,
        });
      },
      onToggleMute: toggleMute,
    });

    // Method A Admin Hook (dev/localhost or build-flags.json adminEnabled===true only)
    maybeLoadAdmin({
      getConfig: () => runtimeConfig,
      applyRuntimeConfig,
      wasm,
      resetConfig: () => applyRuntimeConfig(structuredClone(defaultConfig)),
    });

    const stride = wasm.render_record_stride();
    const lootStride = wasm.loot_record_stride();
    const rockStride = wasm.rock_record_stride ? wasm.rock_record_stride() : 4;
    const roomStride = wasm.room_record_stride ? wasm.room_record_stride() : 6;
    const wallStride = wasm.wall_record_stride ? wasm.wall_record_stride() : 4;
    const noiseStride = wasm.noise_record_stride();
    let lastHitSeq = wasm.hit_fx_seq();
    let lastRocksCarried = 0;
    let lastTime = performance.now();

    function updateDomHud(hud) {
      const round = Math.max(1, Math.round(hud[0]));
      const timeLeft = hud[1];
      const banked = Math.round(hud[2]);
      const quota = Math.max(1, Math.round(hud[3]));
      const carriedCount = Math.round(hud[4]);
      const carriedVal = Math.round(hud[5]);
      const nearestDist = hud[9];
      const roundStatus = hud[11] | 0;
      const allyAlive = Math.round(hud[12]);
      const allyTotal = Math.round(hud[13]);
      const rocksCarried = hud.length >= 15 ? Math.round(hud[14]) : 0;
      const heroHp = hud.length >= 16 ? Math.max(0, Math.round(hud[15])) : 100;
      const heroMaxHp = hud.length >= 17 ? Math.max(1, Math.round(hud[16])) : 100;
      const heroShield = hud.length >= 18 ? Math.max(0, Math.round(hud[17])) : 0;
      const heroMaxShield = hud.length >= 19 ? Math.max(0, Math.round(hud[18])) : 0;
      const maxCarry = runtimeConfig.player ? runtimeConfig.player.maxCarry : 3;
      const hbDist = runtimeConfig.lighting ? runtimeConfig.lighting.heartbeatDistance : 150;

      if (elRound) elRound.textContent = `R${round}`;
      if (elTimer) {
        elTimer.textContent = formatTime(timeLeft);
        elTimer.classList.toggle("low", timeLeft <= 20 && roundStatus === 0);
      }
      if (elQuota) elQuota.textContent = `$${banked} / $${quota}`;
      if (elQuotaFill) {
        elQuotaFill.style.width = `${Math.min(100, (banked / quota) * 100).toFixed(1)}%`;
        elQuotaFill.classList.toggle("met", banked >= quota);
      }
      const hpPct = Math.min(100, Math.max(0, (heroHp / heroMaxHp) * 100));
      const hpLow = hpPct <= 35;
      if (elHp) elHp.textContent = `HP ${heroHp}/${heroMaxHp}`;
      if (elHpFill) {
        elHpFill.style.width = `${hpPct.toFixed(1)}%`;
        elHpFill.classList.toggle("low", hpLow);
      }
      if (elHpPill) elHpPill.classList.toggle("low", hpLow);

      const hasShield = heroShield > 0;
      const shieldPct =
        heroMaxShield > 0
          ? Math.min(100, Math.max(0, (heroShield / heroMaxShield) * 100))
          : 0;
      if (elShield) {
        if (hasShield) {
          elShield.textContent = `SHD ${heroShield}/${Math.max(heroMaxShield, heroShield)}`;
        } else if (heroMaxShield > 0) {
          elShield.textContent = `SHD 0/${heroMaxShield} (없음)`;
        } else {
          elShield.textContent = `SHD 없음 (0/0)`;
        }
      }
      if (elShieldFill) elShieldFill.style.width = `${shieldPct.toFixed(1)}%`;
      if (elShieldPill) elShieldPill.classList.toggle("none", !hasShield);

      if (elCarried) elCarried.textContent = `BAG ${carriedCount}/${maxCarry} ($${carriedVal})`;
      if (elRocks) elRocks.textContent = `ROCK ${rocksCarried}/3`;
      if (elAllies) elAllies.textContent = `ALLY ${allyAlive}/${allyTotal}`;
      if (elDanger) {
        const hot = roundStatus === 0 && nearestDist < hbDist;
        elDanger.textContent = hot ? `DANGER ${Math.round(nearestDist)}m` : "SAFE";
        elDanger.classList.toggle("hot", hot);
      }

      if (roundStatus !== lastRoundStatus) {
        lastRoundStatus = roundStatus;
        if (roundStatus === 1) {
          audio.playWin();
          if (overlay && overlayTitle && overlaySub) {
            overlayTitle.textContent = "EXTRACTION COMPLETE";
            overlayTitle.className = "win";
            overlaySub.textContent = `Banked $${banked} / $${quota} · Allies ${allyAlive}/${allyTotal}`;
            overlay.classList.add("show");
          }
        } else if (roundStatus === 2) {
          audio.playLose();
          if (overlay && overlayTitle && overlaySub) {
            overlayTitle.textContent = "SIGNAL LOST";
            overlayTitle.className = "lose";
            overlaySub.textContent = `Banked $${banked} / $${quota} · Try again`;
            overlay.classList.add("show");
          }
        } else if (overlay) {
          overlay.classList.remove("show");
        }
      }
    }

    function frame(now) {
      const dtSec = Math.min((now - lastTime) * 0.001, 0.1);
      lastTime = now;

      const { mx, my, attack, sprinting, pointerWorld, lastMouseTime } = input.sample();
      const isMoving = mx !== 0 || my !== 0;

      // Update aim: prefer recent mouse pointer, otherwise movement direction
      if (pointerWorld && now - lastMouseTime < 4000) {
        lastAimAngle = Math.atan2(pointerWorld.y - heroPos.y, pointerWorld.x - heroPos.x);
      } else if (isMoving) {
        lastAimAngle = Math.atan2(my, mx);
      }

      wasm.set_sprint(sprinting ? 1 : 0);
      wasm.set_player_aim(lastAimAngle);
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

      for (let i = pings.length - 1; i >= 0; i--) {
        pings[i].life -= dtSec;
        if (pings[i].life <= 0) pings.splice(i, 1);
      }

      // Zero-copy views directly over WASM linear memory
      const mem = wasm.memory.buffer;
      const renderBuffer = new Float32Array(mem, wasm.render_buffer_ptr(), wasm.render_buffer_len());
      const lootBuffer = new Float32Array(mem, wasm.loot_buffer_ptr(), wasm.loot_buffer_len());
      const rockBuffer = wasm.rock_buffer_ptr
        ? new Float32Array(mem, wasm.rock_buffer_ptr(), wasm.rock_buffer_len())
        : null;
      const roomBuffer = wasm.room_buffer_ptr
        ? new Float32Array(mem, wasm.room_buffer_ptr(), wasm.room_buffer_len())
        : null;
      const wallBuffer = wasm.wall_buffer_ptr
        ? new Float32Array(mem, wasm.wall_buffer_ptr(), wasm.wall_buffer_len())
        : null;
      const noiseBuffer = new Float32Array(mem, wasm.noise_buffer_ptr(), wasm.noise_buffer_len());
      const hudBuffer = new Float32Array(mem, wasm.hud_buffer_ptr(), wasm.hud_buffer_len());

      const curRocks = hudBuffer.length >= 15 ? Math.round(hudBuffer[14]) : 0;
      if (attack && curRocks < lastRocksCarried) {
        audio.playThrow();
      }
      lastRocksCarried = curRocks;

      // Track hero position for aim & pings
      for (let i = 0; i + stride <= renderBuffer.length; i += stride) {
        if ((renderBuffer[i] | 0) === 0) {
          heroPos.x = renderBuffer[i + 3];
          heroPos.y = renderBuffer[i + 4];
          break;
        }
      }

      audio.tick(dtSec, hudBuffer, isMoving, sprinting);
      updateDomHud(hudBuffer);

      const combo = {
        count: wasm.combo_count(),
        max: wasm.combo_max(),
        ratio: wasm.combo_timer_ratio(),
      };

      renderer.render(renderBuffer, stride, wasm.camera_shake(), fx, combo, {
        loot: lootBuffer,
        lootStride,
        rocks: rockBuffer,
        rockStride,
        rooms: roomBuffer,
        roomStride,
        walls: wallBuffer,
        wallStride,
        noise: noiseBuffer,
        noiseStride,
        hud: hudBuffer,
        pings,
        timeSec: now * 0.001,
      });

      requestAnimationFrame(frame);
    }

    requestAnimationFrame(frame);
  } catch (err) {
    console.error(err);
    if (hudHint) {
      hudHint.textContent = `초기화 오류: ${err.message}`;
    }
  }
}

bootstrap();
