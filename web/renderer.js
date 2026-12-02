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

  render(renderBuffer, stride) {
    const ctx = this.ctx;
    const scaleX = this.canvas.width / this.worldWidth;
    const scaleY = this.canvas.height / this.worldHeight;

    ctx.save();
    ctx.imageSmoothingEnabled = false;
    ctx.scale(scaleX, scaleY);

    // Background grid
    ctx.fillStyle = "#1e293b";
    ctx.fillRect(0, 0, this.worldWidth, this.worldHeight);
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

    // Zero-copy entity rendering loop
    for (let i = 0; i + stride <= renderBuffer.length; i += stride) {
      const spriteId = renderBuffer[i] | 0;
      const animId = renderBuffer[i + 1] | 0;
      const frameIdx = renderBuffer[i + 2] | 0;
      const x = renderBuffer[i + 3];
      const y = renderBuffer[i + 4];
      const flipX = renderBuffer[i + 5] >= 0.5;

      const sheet = this.sheets.get(spriteId);
      if (!sheet) {
        continue;
      }

      const sx = frameIdx * sheet.cellWidth;
      const sy = animId * sheet.cellHeight;
      const dw = sheet.cellWidth * 2;
      const dh = sheet.cellHeight * 2;

      ctx.save();
      ctx.translate(Math.round(x), Math.round(y));
      if (flipX) {
        ctx.scale(-1, 1);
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
    }

    ctx.restore();
  }
}
