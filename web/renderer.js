/**
 * HTML5 Canvas Sprite Sheet Renderer.
 *
 * - Pre-decodes sprite sheets using `createImageBitmap()`
 * - Disables smoothing (`imageSmoothingEnabled = false`) for crisp pixel art
 * - Scales canvas backing store by `window.devicePixelRatio`
 * - Handles horizontal flip via `ctx.scale(-1, 1)` without duplicate images
 * - Reads Zero-Copy `Float32Array` records:
 *   `[sprite_id, anim_id, frame_idx, x, y, flip_x]`
 */

export class AssetResolver {
  constructor(overrides = []) {
    this.overrides = new Set(overrides);
  }

  static async load(manifestUrl = "./pkg/assets-manifest.json") {
    try {
      const resp = await fetch(manifestUrl);
      if (!resp.ok) {
        return new AssetResolver([]);
      }
      const data = await resp.json();
      return new AssetResolver(Array.isArray(data.overrides) ? data.overrides : []);
    } catch {
      return new AssetResolver([]);
    }
  }

  resolve(relativePath) {
    const clean = relativePath.replace(/^\.?\//, "");
    const base = this.overrides.has(clean) ? "./assets-private/" : "./assets/";
    return base + clean;
  }
}

export class SpriteSheet {
  constructor(bitmap, meta) {
    this.bitmap = bitmap;
    this.cellWidth = meta.cellWidth;
    this.cellHeight = meta.cellHeight;
    this.drawWidth = meta.drawWidth || (meta.cellWidth <= 32 ? meta.cellWidth * 2 : meta.cellWidth);
    this.drawHeight = meta.drawHeight || (meta.cellHeight <= 32 ? meta.cellHeight * 2 : meta.cellHeight);
    this.frameCount = Math.max(1, Math.floor(bitmap.width / meta.cellWidth));
    this.rowCount = Math.max(1, Math.floor(bitmap.height / meta.cellHeight));
    this.animations = meta.animations;
  }

  static async load(metaPath, resolver = new AssetResolver()) {
    const metaUrl = resolver.resolve(metaPath);
    const metaResp = await fetch(metaUrl);
    if (!metaResp.ok) {
      throw new Error(`Failed to load sprite metadata: ${metaUrl}`);
    }
    const meta = await metaResp.json();

    const metaDir = metaPath.includes("/")
      ? metaPath.slice(0, metaPath.lastIndexOf("/") + 1)
      : "";
    const imageUrl = resolver.resolve(metaDir + meta.image);
    const imgResp = await fetch(imageUrl);
    if (!imgResp.ok) {
      throw new Error(`Failed to load sprite image: ${imageUrl}`);
    }
    const blob = await imgResp.blob();
    const bitmap = await createImageBitmap(blob);
    return new SpriteSheet(bitmap, meta);
  }
}

const FLAG_DOWNED = 1;
const FLAG_FLASHLIGHT_ON = 4;
const FLAG_FROZEN_BY_LIGHT = 8;
const FLAG_CARRYING_LOOT = 16;
const FLAG_PING_ACTIVE = 32;
const FLAG_STUNNED = 64;
const FLAG_HAS_SHIELD = 128;

export class CanvasRenderer {
  constructor(canvas, worldWidth, worldHeight, lightingLayer = null) {
    this.canvas = canvas;
    this.ctx = canvas.getContext("2d", { alpha: false });
    this.worldWidth = worldWidth;
    this.worldHeight = worldHeight;
    this.viewWidth = Math.min(640, worldWidth);
    this.viewHeight = Math.min(360, worldHeight);
    this.camX = 0;
    this.camY = 0;
    this.sheets = new Map();
    this.lightingLayer = lightingLayer;

    this.resize();
    window.addEventListener("resize", () => this.resize());
  }

  setLightingLayer(layer) {
    this.lightingLayer = layer;
  }

  registerSheet(spriteId, sheet) {
    this.sheets.set(spriteId, sheet);
  }

  resize() {
    const dpr = window.devicePixelRatio || 1;
    const rect = this.canvas.getBoundingClientRect();
    const displayW = Math.max(1, Math.floor(rect.width * dpr));
    const displayH = Math.max(1, Math.floor(rect.height * dpr));

    if (this.canvas.width !== displayW || this.canvas.height !== displayH) {
      this.canvas.width = displayW;
      this.canvas.height = displayH;
    }

    this.ctx.imageSmoothingEnabled = false;
  }

  _drawFloor(ctx) {
    ctx.fillStyle = "#0b111c";
    ctx.fillRect(-16, -16, this.worldWidth + 32, this.worldHeight + 32);
    ctx.strokeStyle = "rgba(148, 163, 184, 0.08)";
    ctx.lineWidth = 1;
    for (let gx = 0; gx <= this.worldWidth; gx += 32) {
      ctx.beginPath();
      ctx.moveTo(gx, 0);
      ctx.lineTo(gx, this.worldHeight);
      ctx.stroke();
    }
    for (let gy = 0; gy <= this.worldHeight; gy += 32) {
      ctx.beginPath();
      ctx.moveTo(0, gy);
      ctx.lineTo(this.worldWidth, gy);
      ctx.stroke();
    }
  }

  _drawRooms(ctx, rooms, roomStride) {
    if (!rooms || roomStride < 6) return;
    ctx.save();
    ctx.textAlign = "center";
    ctx.font = "700 9px system-ui, sans-serif";
    for (let i = 0; i + roomStride <= rooms.length; i += roomStride) {
      const id = rooms[i] | 0;
      const rx = rooms[i + 1];
      const ry = rooms[i + 2];
      const rw = rooms[i + 3];
      const rh = rooms[i + 4];
      const quota = Math.round(rooms[i + 5]);
      const isSafe = quota === 0;

      ctx.fillStyle = isSafe ? "rgba(22, 101, 52, 0.16)" : "rgba(30, 41, 59, 0.42)";
      ctx.fillRect(rx, ry, rw, rh);

      ctx.fillStyle = isSafe ? "rgba(134, 239, 172, 0.35)" : "rgba(148, 163, 184, 0.28)";
      const label = isSafe ? "SAFE ROOM" : `ROOM ${id} (${quota})`;
      ctx.fillText(label, rx + rw * 0.5, ry + 22);
    }
    ctx.restore();
  }

  _drawWalls(ctx, walls, wallStride) {
    if (!walls || wallStride < 4) return;
    ctx.save();
    for (let i = 0; i + wallStride <= walls.length; i += wallStride) {
      const wx = walls[i];
      const wy = walls[i + 1];
      const ww = walls[i + 2];
      const wh = walls[i + 3];

      ctx.fillStyle = "#334155";
      ctx.fillRect(wx, wy, ww, wh);
      ctx.fillStyle = "rgba(203, 213, 225, 0.18)";
      ctx.fillRect(wx, wy, ww, Math.min(3, wh));
      ctx.strokeStyle = "#0f172a";
      ctx.lineWidth = 1;
      ctx.strokeRect(wx + 0.5, wy + 0.5, ww - 1, wh - 1);
    }
    ctx.restore();
  }

  _drawRocks(ctx, rocks, rockStride, timeSec) {
    if (!rocks || rockStride < 4) return;
    ctx.save();
    ctx.textAlign = "center";
    for (let i = 0; i + rockStride <= rocks.length; i += rockStride) {
      const id = rocks[i];
      const x = rocks[i + 1];
      const y = rocks[i + 2];
      const state = rocks[i + 3] | 0;
      if (state !== 0 && state !== 2) continue; // 0=ground, 2=thrown

      const isThrown = state === 2;
      const rx = Math.round(x);
      const ry = Math.round(y + (isThrown ? -4 : Math.sin(timeSec * 3 + id) * 0.8));

      if (isThrown) {
        ctx.fillStyle = "rgba(250, 204, 21, 0.32)";
        ctx.beginPath();
        ctx.arc(rx, ry, 9, 0, Math.PI * 2);
        ctx.fill();
      } else {
        ctx.fillStyle = "rgba(148, 163, 184, 0.20)";
        ctx.beginPath();
        ctx.arc(rx, ry, 7, 0, Math.PI * 2);
        ctx.fill();
      }

      // Jagged rock polygon
      ctx.fillStyle = isThrown ? "#e2e8f0" : "#94a3b8";
      ctx.strokeStyle = "#1e293b";
      ctx.lineWidth = 1.2;
      ctx.beginPath();
      ctx.moveTo(rx - 5, ry + 1);
      ctx.lineTo(rx - 3, ry - 4);
      ctx.lineTo(rx + 2, ry - 5);
      ctx.lineTo(rx + 5, ry - 1);
      ctx.lineTo(rx + 3, ry + 4);
      ctx.lineTo(rx - 3, ry + 4);
      ctx.closePath();
      ctx.fill();
      ctx.stroke();

      if (!isThrown) {
        ctx.fillStyle = "#cbd5e1";
        ctx.font = "700 7px system-ui, sans-serif";
        ctx.fillText("돌", rx, ry - 7);
      }
    }
    ctx.restore();
  }

  _drawMinimap(ctx, rooms, roomStride, renderBuffer, stride, hud) {
    if (!rooms || roomStride < 6) return;
    const mapW = 120;
    const mapH = Math.round(mapW * (this.worldHeight / this.worldWidth));
    const pad = 8;
    const ox = this.viewWidth - mapW - pad;
    const oy = pad;
    const sx = mapW / this.worldWidth;
    const sy = mapH / this.worldHeight;

    ctx.save();
    ctx.fillStyle = "rgba(2, 6, 23, 0.72)";
    ctx.strokeStyle = "rgba(148, 163, 184, 0.4)";
    ctx.lineWidth = 1;
    ctx.fillRect(ox, oy, mapW, mapH);
    ctx.strokeRect(ox, oy, mapW, mapH);

    // Rooms
    for (let i = 0; i + roomStride <= rooms.length; i += roomStride) {
      const rx = ox + rooms[i + 1] * sx;
      const ry = oy + rooms[i + 2] * sy;
      const rw = rooms[i + 3] * sx;
      const rh = rooms[i + 4] * sy;
      const isSafe = Math.round(rooms[i + 5]) === 0;
      ctx.fillStyle = isSafe ? "rgba(34, 197, 94, 0.25)" : "rgba(100, 116, 139, 0.28)";
      ctx.strokeStyle = isSafe ? "rgba(74, 222, 128, 0.55)" : "rgba(148, 163, 184, 0.45)";
      ctx.fillRect(rx, ry, rw, rh);
      ctx.strokeRect(rx, ry, rw, rh);
    }

    // Extraction zone dot
    if (hud && hud.length >= 9 && hud[8] > 0) {
      ctx.fillStyle = "#facc15";
      ctx.beginPath();
      ctx.arc(ox + hud[6] * sx, oy + hud[7] * sy, 2.2, 0, Math.PI * 2);
      ctx.fill();
    }

    // Hero & Allies
    if (renderBuffer && stride >= 10) {
      for (let i = 0; i + stride <= renderBuffer.length; i += stride) {
        const spriteId = renderBuffer[i] | 0;
        if (spriteId !== 0 && spriteId !== 3) continue;
        ctx.fillStyle = spriteId === 0 ? "#38bdf8" : "#22d3ee";
        ctx.beginPath();
        ctx.arc(ox + renderBuffer[i + 3] * sx, oy + renderBuffer[i + 4] * sy, spriteId === 0 ? 2.5 : 1.8, 0, Math.PI * 2);
        ctx.fill();
      }
    }

    // Camera viewport box
    ctx.strokeStyle = "rgba(56, 189, 248, 0.65)";
    ctx.strokeRect(ox + this.camX * sx, oy + this.camY * sy, this.viewWidth * sx, this.viewHeight * sy);
    ctx.restore();
  }

  _drawExtractionZone(ctx, hud, timeSec) {
    if (!hud || hud.length < 9 || hud[8] <= 0) return;
    const zx = hud[6];
    const zy = hud[7];
    const zr = hud[8];
    const quotaMet = hud[2] >= hud[3] && hud[3] > 0;
    const pulse = 0.94 + 0.06 * Math.sin(timeSec * 3.5);
    const stroke = quotaMet ? "#22c55e" : "#f59e0b";
    const fill = quotaMet ? "rgba(34, 197, 94, 0.14)" : "rgba(245, 158, 11, 0.11)";

    ctx.save();
    ctx.fillStyle = fill;
    ctx.beginPath();
    ctx.arc(zx, zy, zr * pulse, 0, Math.PI * 2);
    ctx.fill();

    ctx.strokeStyle = stroke;
    ctx.lineWidth = 2;
    ctx.setLineDash([7, 5]);
    ctx.lineDashOffset = -timeSec * 18;
    ctx.beginPath();
    ctx.arc(zx, zy, zr, 0, Math.PI * 2);
    ctx.stroke();
    ctx.setLineDash([]);

    ctx.strokeStyle = quotaMet ? "rgba(74, 222, 128, 0.45)" : "rgba(251, 191, 36, 0.35)";
    ctx.lineWidth = 1;
    ctx.beginPath();
    ctx.arc(zx, zy, zr * 0.55 * pulse, 0, Math.PI * 2);
    ctx.stroke();

    ctx.fillStyle = quotaMet ? "#86efac" : "#fde68a";
    ctx.font = "800 9px system-ui, sans-serif";
    ctx.textAlign = "center";
    ctx.fillText(quotaMet ? "EXTRACT READY" : "EXTRACT ZONE", zx, zy - zr - 5);
    ctx.restore();
  }

  _drawNoiseWaves(ctx, noise, noiseStride) {
    if (!noise || noiseStride < 4) return;
    ctx.save();
    for (let i = 0; i + noiseStride <= noise.length; i += noiseStride) {
      const x = noise[i];
      const y = noise[i + 1];
      const r = noise[i + 2];
      const alpha = noise[i + 3];
      if (r <= 1 || alpha <= 0.02) continue;

      ctx.globalAlpha = Math.min(0.7, alpha * 0.65);
      ctx.strokeStyle = r > 120 ? "#fb7185" : "#94a3b8";
      ctx.lineWidth = r > 120 ? 1.8 : 1.2;
      ctx.beginPath();
      ctx.arc(x, y, r, 0, Math.PI * 2);
      ctx.stroke();
    }
    ctx.restore();
  }

  _drawLoot(ctx, loot, lootStride, timeSec) {
    if (!loot || lootStride < 5) return;
    ctx.save();
    ctx.textAlign = "center";
    for (let i = 0; i + lootStride <= loot.length; i += lootStride) {
      const id = loot[i];
      const x = loot[i + 1];
      const y = loot[i + 2];
      const value = Math.round(loot[i + 3]);
      const state = loot[i + 4] | 0;
      if (state !== 0 && state !== 3) continue; // 0=ground, 3=thrown

      const isThrown = state === 3;
      const bob = isThrown ? -4 : Math.sin(timeSec * 4 + id) * 1.6;
      const rx = Math.round(x);
      const ry = Math.round(y + bob);

      // Glow halo
      ctx.fillStyle = isThrown ? "rgba(251, 146, 60, 0.35)" : "rgba(250, 204, 21, 0.24)";
      ctx.beginPath();
      ctx.arc(rx, ry, isThrown ? 10 : 8, 0, Math.PI * 2);
      ctx.fill();

      // Scrap crate / relic diamond
      ctx.fillStyle = isThrown ? "#fb923c" : "#facc15";
      ctx.strokeStyle = "#fef9c3";
      ctx.lineWidth = 1.2;
      ctx.beginPath();
      ctx.moveTo(rx, ry - 5);
      ctx.lineTo(rx + 5, ry);
      ctx.lineTo(rx, ry + 5);
      ctx.lineTo(rx - 5, ry);
      ctx.closePath();
      ctx.fill();
      ctx.stroke();

      ctx.fillStyle = "#fef08a";
      ctx.font = "700 8px system-ui, sans-serif";
      ctx.fillText(`$${value}`, rx, ry - 8);
    }
    ctx.restore();
  }

  _drawPostLightOverlays(ctx, renderBuffer, stride, hud, pings, timeSec) {
    // Crisp SOS indicator for downed hero/allies visible through darkness
    if (renderBuffer && stride >= 10) {
      const blink = 0.55 + 0.45 * Math.sin(timeSec * 8);
      ctx.save();
      ctx.textAlign = "center";
      for (let i = 0; i + stride <= renderBuffer.length; i += stride) {
        const spriteId = renderBuffer[i] | 0;
        if (spriteId !== 0 && spriteId !== 3) continue;
        const flags = renderBuffer[i + 9] | 0;
        if ((flags & FLAG_DOWNED) === 0) continue;

        const x = Math.round(renderBuffer[i + 3]);
        const y = Math.round(renderBuffer[i + 4]);
        ctx.globalAlpha = blink;
        ctx.strokeStyle = "#ef4444";
        ctx.lineWidth = 2;
        ctx.beginPath();
        ctx.arc(x, y, 16 + Math.sin(timeSec * 6) * 2, 0, Math.PI * 2);
        ctx.stroke();

        ctx.fillStyle = "#fecaca";
        ctx.font = "900 9px system-ui, sans-serif";
        ctx.fillText("DOWNED [E]", x, y - 20);
      }
      ctx.restore();
    }

    // Subtle extraction beacon indicator above darkness
    if (hud && hud.length >= 9 && hud[8] > 0) {
      const quotaMet = hud[2] >= hud[3] && hud[3] > 0;
      ctx.save();
      ctx.textAlign = "center";
      ctx.globalAlpha = 0.85;
      ctx.fillStyle = quotaMet ? "#4ade80" : "#fbbf24";
      ctx.font = "800 9px system-ui, sans-serif";
      ctx.fillText(
        quotaMet ? "▲ EXTRACT NOW" : "◆ DROP ZONE",
        Math.round(hud[6]),
        Math.round(hud[7] - hud[8] - 5)
      );
      ctx.restore();
    }

    // Quick Ping floating callouts
    if (pings && pings.length > 0) {
      ctx.save();
      ctx.textAlign = "center";
      ctx.textBaseline = "middle";
      for (const p of pings) {
        const ratio = Math.max(0, p.life / p.maxLife);
        const rise = (1 - ratio) * 14;
        const px = Math.round(p.x);
        const py = Math.round(p.y - 26 - rise);

        ctx.globalAlpha = Math.min(1, ratio * 2);
        ctx.strokeStyle = p.color;
        ctx.lineWidth = 1.5;
        ctx.beginPath();
        ctx.arc(p.x, p.y, 10 + (1 - ratio) * 22, 0, Math.PI * 2);
        ctx.stroke();

        ctx.font = "900 10px system-ui, sans-serif";
        ctx.strokeStyle = "#020617";
        ctx.lineWidth = 3;
        ctx.strokeText(p.label, px, py);
        ctx.fillStyle = p.color;
        ctx.fillText(p.label, px, py);
      }
      ctx.restore();
    }
  }

  render(renderBuffer, stride, cameraShake = 0, fx = null, combo = null, extras = null) {
    const ctx = this.ctx;
    const scaleX = this.canvas.width / this.viewWidth;
    const scaleY = this.canvas.height / this.viewHeight;
    const timeSec = extras && Number.isFinite(extras.timeSec) ? extras.timeSec : performance.now() * 0.001;
    const hud = extras ? extras.hud : null;

    // Center 640x360 camera viewport on hero and clamp to world bounds
    let focusX = this.worldWidth * 0.5;
    let focusY = this.worldHeight * 0.5;
    for (let i = 0; i + stride <= renderBuffer.length; i += stride) {
      if ((renderBuffer[i] | 0) === 0) {
        focusX = renderBuffer[i + 3];
        focusY = renderBuffer[i + 4];
        break;
      }
    }
    const maxCamX = Math.max(0, this.worldWidth - this.viewWidth);
    const maxCamY = Math.max(0, this.worldHeight - this.viewHeight);
    this.camX = Math.max(0, Math.min(maxCamX, focusX - this.viewWidth * 0.5));
    this.camY = Math.max(0, Math.min(maxCamY, focusY - this.viewHeight * 0.5));

    ctx.save();
    ctx.imageSmoothingEnabled = false;
    ctx.scale(scaleX, scaleY);

    ctx.save();
    ctx.translate(-this.camX, -this.camY);

    let shakeX = 0;
    let shakeY = 0;
    if (cameraShake > 0.01) {
      shakeX = (Math.random() - 0.5) * 2 * cameraShake;
      shakeY = (Math.random() - 0.5) * 2 * cameraShake;
      ctx.translate(shakeX, shakeY);
    }

    this._drawFloor(ctx);
    if (extras) {
      this._drawRooms(ctx, extras.rooms, extras.roomStride || 6);
    }
    this._drawExtractionZone(ctx, hud, timeSec);
    if (extras) {
      this._drawNoiseWaves(ctx, extras.noise, extras.noiseStride || 4);
      this._drawLoot(ctx, extras.loot, extras.lootStride || 5, timeSec);
      this._drawRocks(ctx, extras.rocks, extras.rockStride || 4, timeSec);
      this._drawWalls(ctx, extras.walls, extras.wallStride || 4);
    }

    // Zero-copy entity rendering loop (Y-sorted by record offset)
    // Stride 10: [sprite_id, anim_id, frame_idx, x, y, flip_x, hit_flash, hp_ratio, aim_angle, flags]
    const offsets = [];
    for (let i = 0; i + stride <= renderBuffer.length; i += stride) {
      offsets.push(i);
    }
    offsets.sort((a, b) => renderBuffer[a + 4] - renderBuffer[b + 4]);

    for (const i of offsets) {
      const spriteId = renderBuffer[i] | 0;
      const animId = renderBuffer[i + 1] | 0;
      const frameIdx = renderBuffer[i + 2] | 0;
      const x = renderBuffer[i + 3];
      const y = renderBuffer[i + 4];
      const flipX = renderBuffer[i + 5] >= 0.5;
      const hitFlash = stride >= 7 ? renderBuffer[i + 6] : 0;
      const hpRatio = stride >= 8 ? renderBuffer[i + 7] : 1;
      const aimAngle = stride >= 9 ? renderBuffer[i + 8] : 0;
      const flags = stride >= 10 ? (renderBuffer[i + 9] | 0) : 0;

      const isBoss = spriteId === 2;
      const isAlly = spriteId === 3;
      const isDowned = (flags & FLAG_DOWNED) !== 0;
      const lightOn = (flags & FLAG_FLASHLIGHT_ON) !== 0;
      const frozenByLight = (flags & FLAG_FROZEN_BY_LIGHT) !== 0;
      const carryingLoot = (flags & FLAG_CARRYING_LOOT) !== 0;
      const pingActive = (flags & FLAG_PING_ACTIVE) !== 0;
      const isStunned = (flags & FLAG_STUNNED) !== 0;
      const hasShield = (flags & FLAG_HAS_SHIELD) !== 0;

      const sheet = this.sheets.get(spriteId) || (isAlly ? this.sheets.get(0) : null);
      if (!sheet) continue;

      const scale = isBoss ? 1.55 : 1;
      const col = frameIdx % sheet.frameCount;
      let row = animId;
      if (row >= sheet.rowCount) {
        if (row === 5 || row === 6) {
          row = 1;
        } else if (row >= 7 && row <= 9) {
          row = row - 5;
        } else if (row >= 10 && row <= 12) {
          row = row - 8;
        } else {
          row = 0;
        }
      }
      const sx = col * sheet.cellWidth;
      const sy = row * sheet.cellHeight;
      const dw = sheet.drawWidth * scale;
      const dh = sheet.drawHeight * scale;

      if (hasShield && !isDowned) {
        ctx.save();
        const pulse = 0.75 + 0.25 * Math.sin(timeSec * 5.0);
        const radius = Math.max(dw, dh) * 0.44;
        ctx.fillStyle = `rgba(56, 189, 248, ${(0.12 * pulse).toFixed(3)})`;
        ctx.strokeStyle = `rgba(125, 211, 252, ${(0.75 * pulse).toFixed(3)})`;
        ctx.lineWidth = 1.6;
        ctx.beginPath();
        ctx.arc(Math.round(x), Math.round(y), radius, 0, Math.PI * 2);
        ctx.fill();
        ctx.stroke();
        ctx.restore();
      }

      if (isBoss) {
        ctx.save();
        ctx.fillStyle = "rgba(220, 38, 38, 0.22)";
        ctx.strokeStyle = "rgba(251, 191, 36, 0.7)";
        ctx.lineWidth = 1.5;
        ctx.beginPath();
        ctx.ellipse(Math.round(x), Math.round(y + dh * 0.34), dw * 0.42, dh * 0.14, 0, 0, Math.PI * 2);
        ctx.fill();
        ctx.stroke();
        ctx.restore();
      }

      if (pingActive) {
        ctx.save();
        ctx.strokeStyle = "rgba(56, 189, 248, 0.8)";
        ctx.lineWidth = 1.5;
        ctx.beginPath();
        ctx.arc(x, y, 18 + Math.sin(timeSec * 10) * 3, 0, Math.PI * 2);
        ctx.stroke();
        ctx.restore();
      }

      ctx.save();
      ctx.translate(Math.round(x), Math.round(y));
      if (isDowned) {
        ctx.rotate(Math.PI * 0.5);
        ctx.globalAlpha = 0.65;
      } else if (flipX) {
        ctx.scale(-1, 1);
      }
      const filters = [];
      if (isBoss) filters.push("hue-rotate(-35deg) saturate(1.45)");
      if (isAlly) filters.push("hue-rotate(155deg) saturate(1.35)");
      if (frozenByLight) filters.push("hue-rotate(180deg) brightness(1.35)");
      if (isStunned) filters.push("sepia(0.85) saturate(2.2) brightness(1.2)");
      if (hitFlash > 0.05) filters.push(`brightness(${1 + hitFlash * 3.5})`);
      if (filters.length > 0) ctx.filter = filters.join(" ");

      ctx.drawImage(sheet.bitmap, sx, sy, sheet.cellWidth, sheet.cellHeight, -dw * 0.5, -dh * 0.5, dw, dh);
      ctx.restore();

      // Orbiting stun stars & STUN badge on stunned monsters
      if (isStunned && (spriteId === 1 || isBoss)) {
        ctx.save();
        const headY = y - dh * 0.5 - 6;
        for (let s = 0; s < 3; s++) {
          const a = timeSec * 7 + (s * Math.PI * 2) / 3;
          const sxp = x + Math.cos(a) * 12;
          const syp = headY + Math.sin(a) * 4;
          ctx.fillStyle = "#facc15";
          ctx.beginPath();
          ctx.arc(sxp, syp, 2.2, 0, Math.PI * 2);
          ctx.fill();
        }
        ctx.fillStyle = "#fef08a";
        ctx.font = "900 8px system-ui, sans-serif";
        ctx.textAlign = "center";
        ctx.fillText("STUNNED", Math.round(x), Math.round(headY - 8));
        ctx.restore();
      }

      // Flashlight emitter dot
      if (lightOn && !isDowned && (spriteId === 0 || isAlly)) {
        const lx = x + Math.cos(aimAngle) * 10;
        const ly = y + Math.sin(aimAngle) * 10;
        ctx.fillStyle = isAlly ? "#67e8f9" : "#fef08a";
        ctx.beginPath();
        ctx.arc(lx, ly, 2, 0, Math.PI * 2);
        ctx.fill();
      }

      // Carrying loot sack badge
      if (carryingLoot && !isDowned) {
        ctx.fillStyle = "#facc15";
        ctx.strokeStyle = "#0f172a";
        ctx.lineWidth = 1;
        ctx.fillRect(Math.round(x + 8), Math.round(y - 6), 6, 6);
        ctx.strokeRect(Math.round(x + 8), Math.round(y - 6), 6, 6);
      }

      // Ally badge
      if (isAlly) {
        ctx.save();
        ctx.textAlign = "center";
        ctx.fillStyle = isDowned ? "#f87171" : "#22d3ee";
        ctx.font = "800 8px system-ui, sans-serif";
        ctx.fillText(isDowned ? "ALLY SOS" : "ALLY", Math.round(x), Math.round(y - dh * 0.5 - 4));
        ctx.restore();
      }

      // Monster / Mid-Boss HP bar
      if (spriteId === 1 || isBoss) {
        const barW = isBoss ? 72 : 40;
        const barH = isBoss ? 7 : 5;
        const bx = Math.round(x - barW * 0.5);
        const by = Math.round(y - dh * 0.5 - (isBoss ? 12 : 8));
        ctx.fillStyle = "rgba(15, 23, 42, 0.88)";
        ctx.fillRect(bx - 1, by - 1, barW + 2, barH + 2);
        if (isBoss) {
          ctx.strokeStyle = "#f59e0b";
          ctx.lineWidth = 1;
          ctx.strokeRect(bx - 1.5, by - 1.5, barW + 3, barH + 3);
          ctx.fillStyle = isStunned ? "#facc15" : hpRatio > 0.35 ? "#a855f7" : "#ef4444";
        } else {
          ctx.fillStyle = isStunned ? "#facc15" : hpRatio > 0.35 ? "#22c55e" : "#ef4444";
        }
        ctx.fillRect(bx, by, Math.round(barW * hpRatio), barH);

        if (isBoss) {
          ctx.fillStyle = "#fde68a";
          ctx.font = "bold 9px sans-serif";
          ctx.textAlign = "center";
          ctx.fillText("MID BOSS", Math.round(x), by - 4);
        }
      }
    }

    // Dynamic darkness & flashlight pass over camera viewport
    if (this.lightingLayer) {
      const heroSheet = this.sheets.get(0);
      const heroRadius = heroSheet ? heroSheet.drawHeight : 64;
      this.lightingLayer.render(
        ctx,
        this.viewWidth,
        this.viewHeight,
        renderBuffer,
        stride,
        hud,
        timeSec,
        this.camX,
        this.camY,
        { heroRadius, shakeX, shakeY }
      );
    }

    // Crisp post-darkness overlays in world space (SOS, beacons, pings, hit FX)
    this._drawPostLightOverlays(ctx, renderBuffer, stride, hud, extras ? extras.pings : null, timeSec);
    if (fx) {
      fx.render(ctx, this.worldWidth, combo);
    }

    ctx.restore();

    // Viewport-space minimap in top-right corner
    if (extras && extras.rooms) {
      this._drawMinimap(ctx, extras.rooms, extras.roomStride || 6, renderBuffer, stride, hud);
    }

    ctx.restore();
  }
}

