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

export class CanvasRenderer {
  constructor(canvas, worldWidth, worldHeight) {
    this.canvas = canvas;
    this.ctx = canvas.getContext("2d", { alpha: false });
    this.worldWidth = worldWidth;
    this.worldHeight = worldHeight;
    this.sheets = new Map();

    this.resize();
    window.addEventListener("resize", () => this.resize());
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

  render(renderBuffer, stride, cameraShake = 0, fx = null, combo = null) {
    const ctx = this.ctx;
    const scaleX = this.canvas.width / this.worldWidth;
    const scaleY = this.canvas.height / this.worldHeight;

    ctx.save();
    ctx.imageSmoothingEnabled = false;
    ctx.scale(scaleX, scaleY);

    if (cameraShake > 0.01) {
      const ox = (Math.random() - 0.5) * 2 * cameraShake;
      const oy = (Math.random() - 0.5) * 2 * cameraShake;
      ctx.translate(ox, oy);
    }

    // Background grid
    ctx.fillStyle = "#1e293b";
    ctx.fillRect(-16, -16, this.worldWidth + 32, this.worldHeight + 32);
    ctx.strokeStyle = "rgba(148, 163, 184, 0.12)";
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

    // Zero-copy entity rendering loop (Y-sorted by record offset)
    // Record: [sprite_id, anim_id, frame_idx, x, y, flip_x, hit_flash, hp_ratio]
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

      const sheet = this.sheets.get(spriteId);
      if (!sheet) {
        continue;
      }

      const isBoss = spriteId === 2;
      const scale = isBoss ? 1.55 : 1;
      const col = frameIdx % sheet.frameCount;
      let row = animId;
      if (row >= sheet.rowCount) {
        if (row === 5 || row === 6) {
          row = 1; // walk_up / walk_down -> walk
        } else if (row >= 7 && row <= 9) {
          row = row - 5; // attack1..3_side -> attack1..3
        } else if (row >= 10 && row <= 12) {
          row = row - 8; // attack1..3_up -> attack1..3
        } else {
          row = 0;
        }
      }
      const sx = col * sheet.cellWidth;
      const sy = row * sheet.cellHeight;
      const dw = sheet.drawWidth * scale;
      const dh = sheet.drawHeight * scale;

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

      ctx.save();
      ctx.translate(Math.round(x), Math.round(y));
      if (flipX) {
        ctx.scale(-1, 1);
      }
      const filters = [];
      if (isBoss) {
        filters.push("hue-rotate(-35deg) saturate(1.45)");
      }
      if (hitFlash > 0.05) {
        filters.push(`brightness(${1 + hitFlash * 3.5})`);
      }
      if (filters.length > 0) {
        ctx.filter = filters.join(" ");
      }
      ctx.drawImage(
        sheet.bitmap,
        sx,
        sy,
        sheet.cellWidth,
        sheet.cellHeight,
        -dw * 0.5,
        -dh * 0.5,
        dw,
        dh
      );
      ctx.restore();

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
          ctx.fillStyle = hpRatio > 0.35 ? "#a855f7" : "#ef4444";
        } else {
          ctx.fillStyle = hpRatio > 0.35 ? "#22c55e" : "#ef4444";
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

    if (fx) {
      fx.render(ctx, this.worldWidth, combo);
    }

    ctx.restore();
  }
}
