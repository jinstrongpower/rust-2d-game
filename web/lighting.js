/**
 * Dynamic 2D horror darkness & flashlight compositing layer.
 * Uses an offscreen canvas with `destination-out` cutouts for ambient glow,
 * directional flashlight cones, subtle flicker, and extraction beacon light.
 */

const FLAG_DOWNED = 1;
const FLAG_FLASHLIGHT_ON = 4;

export class LightingLayer {
  constructor(lightingCfg = {}) {
    this.canvas = document.createElement("canvas");
    this.ctx = this.canvas.getContext("2d");
    this.cfg = {
      darknessAlpha: 0.92,
      flashlightRadius: 175,
      flashlightAngleDeg: 52,
      ambientRadius: 44,
      flickerIntensity: 0.15,
    };
    this.updateConfig(lightingCfg);
  }

  updateConfig(lightingCfg = {}) {
    if (!lightingCfg || typeof lightingCfg !== "object") return;
    if (Number.isFinite(lightingCfg.darknessAlpha)) {
      this.cfg.darknessAlpha = Math.max(0, Math.min(0.98, lightingCfg.darknessAlpha));
    }
    if (Number.isFinite(lightingCfg.flashlightRadius)) {
      this.cfg.flashlightRadius = Math.max(16, lightingCfg.flashlightRadius);
    }
    if (Number.isFinite(lightingCfg.flashlightAngleDeg)) {
      this.cfg.flashlightAngleDeg = Math.max(10, Math.min(180, lightingCfg.flashlightAngleDeg));
    }
    if (Number.isFinite(lightingCfg.ambientRadius)) {
      this.cfg.ambientRadius = Math.max(8, lightingCfg.ambientRadius);
    }
    if (Number.isFinite(lightingCfg.flickerIntensity)) {
      this.cfg.flickerIntensity = Math.max(0, Math.min(0.6, lightingCfg.flickerIntensity));
    }
  }

  _ensureSize(width, height) {
    const w = Math.max(1, Math.round(width));
    const h = Math.max(1, Math.round(height));
    if (this.canvas.width !== w || this.canvas.height !== h) {
      this.canvas.width = w;
      this.canvas.height = h;
    }
  }

  _punchRadial(lctx, x, y, radius, innerAlpha = 0.96) {
    if (radius <= 1) return;
    const g = lctx.createRadialGradient(x, y, radius * 0.08, x, y, radius);
    g.addColorStop(0, `rgba(0,0,0,${innerAlpha})`);
    g.addColorStop(0.55, `rgba(0,0,0,${innerAlpha * 0.55})`);
    g.addColorStop(1, "rgba(0,0,0,0)");
    lctx.fillStyle = g;
    lctx.beginPath();
    lctx.arc(x, y, radius, 0, Math.PI * 2);
    lctx.fill();
  }

  _punchCone(lctx, x, y, radius, aimAngle, halfRad) {
    if (radius <= 2) return;
    // Outer soft penumbra + inner bright core
    const passes = [
      { rad: halfRad * 1.25, alpha: 0.48, dist: radius * 1.04 },
      { rad: halfRad, alpha: 0.98, dist: radius },
    ];
    for (const p of passes) {
      const g = lctx.createRadialGradient(x, y, 4, x, y, p.dist);
      g.addColorStop(0, `rgba(0,0,0,${p.alpha})`);
      g.addColorStop(0.65, `rgba(0,0,0,${p.alpha * 0.72})`);
      g.addColorStop(1, "rgba(0,0,0,0)");
      lctx.fillStyle = g;
      lctx.beginPath();
      lctx.moveTo(x, y);
      lctx.arc(x, y, p.dist, aimAngle - p.rad, aimAngle + p.rad);
      lctx.closePath();
      lctx.fill();
    }
  }

  render(ctx, width, height, entities, stride, hud, timeSec = 0, camX = 0, camY = 0) {
    if (this.cfg.darknessAlpha <= 0.01) return;
    this._ensureSize(width, height);
    const lctx = this.ctx;

    const wave =
      Math.sin(timeSec * 19.3) * 0.5 +
      Math.sin(timeSec * 47.1) * 0.35 +
      Math.sin(timeSec * 7.7) * 0.15;
    const dip = Math.sin(timeSec * 3.1) > 0.92 ? 0.14 : 0;
    const flicker = Math.max(
      0.55,
      1 - Math.max(0, wave + dip) * this.cfg.flickerIntensity
    );

    const halfRad = ((this.cfg.flashlightAngleDeg * Math.PI) / 180) * 0.5;
    const flashlights = [];

    lctx.save();
    lctx.globalCompositeOperation = "source-over";
    lctx.clearRect(0, 0, this.canvas.width, this.canvas.height);
    lctx.fillStyle = `rgba(3, 6, 14, ${this.cfg.darknessAlpha})`;
    lctx.fillRect(0, 0, this.canvas.width, this.canvas.height);

    lctx.globalCompositeOperation = "destination-out";

    // Extraction zone beacon cutout
    let zoneX = 0;
    let zoneY = 0;
    let zoneR = 0;
    let quotaMet = false;
    if (hud && hud.length >= 9 && hud[8] > 0) {
      zoneX = hud[6];
      zoneY = hud[7];
      zoneR = hud[8];
      quotaMet = hud[2] >= hud[3] && hud[3] > 0;
      const pulse = 0.94 + 0.06 * Math.sin(timeSec * 3.2);
      this._punchRadial(lctx, zoneX - camX, zoneY - camY, zoneR * 1.45 * pulse, 0.72);
    }

    // Hero (0) & AllyBot (3) ambient + flashlight cutouts
    if (entities && stride >= 10) {
      for (let i = 0; i + stride <= entities.length; i += stride) {
        const spriteId = entities[i] | 0;
        if (spriteId !== 0 && spriteId !== 3) continue;

        const x = entities[i + 3];
        const y = entities[i + 4];
        const lx = x - camX;
        const ly = y - camY;
        const aimAngle = entities[i + 8];
        const flags = entities[i + 9] | 0;
        const isDowned = (flags & FLAG_DOWNED) !== 0;
        const lightOn = (flags & FLAG_FLASHLIGHT_ON) !== 0;

        if (isDowned) {
          this._punchRadial(lctx, lx, ly, this.cfg.ambientRadius * 0.45, 0.45);
          continue;
        }

        const isAlly = spriteId === 3;
        const entityFlicker = isAlly
          ? Math.max(0.6, 1 - Math.max(0, Math.sin(timeSec * 23.7 + i)) * this.cfg.flickerIntensity)
          : flicker;
        const ambR = this.cfg.ambientRadius * (isAlly ? 0.82 : 1.0) * entityFlicker;
        this._punchRadial(lctx, lx, ly, ambR, 0.95);

        if (lightOn) {
          const flR = this.cfg.flashlightRadius * (isAlly ? 0.82 : 1.0) * entityFlicker;
          this._punchCone(lctx, lx, ly, flR, aimAngle, halfRad);
          flashlights.push({ x, y, r: flR, aimAngle, isAlly });
        }
      }
    }
    lctx.restore();

    // Composite darkness mask onto world canvas at camera viewport origin
    ctx.save();
    ctx.drawImage(this.canvas, camX, camY, width, height);

    // Subtle atmospheric beam & beacon glow tints
    ctx.globalCompositeOperation = "lighter";
    if (zoneR > 0) {
      const pulse = 0.92 + 0.08 * Math.sin(timeSec * 3.2);
      const zg = ctx.createRadialGradient(zoneX, zoneY, 2, zoneX, zoneY, zoneR * 1.35 * pulse);
      if (quotaMet) {
        zg.addColorStop(0, "rgba(34, 197, 94, 0.20)");
        zg.addColorStop(1, "rgba(34, 197, 94, 0)");
      } else {
        zg.addColorStop(0, "rgba(245, 158, 11, 0.16)");
        zg.addColorStop(1, "rgba(245, 158, 11, 0)");
      }
      ctx.fillStyle = zg;
      ctx.beginPath();
      ctx.arc(zoneX, zoneY, zoneR * 1.35 * pulse, 0, Math.PI * 2);
      ctx.fill();
    }

    for (const fl of flashlights) {
      const fg = ctx.createRadialGradient(fl.x, fl.y, 4, fl.x, fl.y, fl.r);
      fg.addColorStop(
        0,
        fl.isAlly ? "rgba(103, 232, 249, 0.09)" : "rgba(254, 243, 199, 0.10)"
      );
      fg.addColorStop(1, "rgba(0, 0, 0, 0)");
      ctx.fillStyle = fg;
      ctx.beginPath();
      ctx.moveTo(fl.x, fl.y);
      ctx.arc(fl.x, fl.y, fl.r, fl.aimAngle - halfRad, fl.aimAngle + halfRad);
      ctx.closePath();
      ctx.fill();
    }
    ctx.restore();
  }
}
