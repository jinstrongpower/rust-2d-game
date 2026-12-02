/**
 * Visual-only hit feel effects (Canvas particles, impact rings, damage popups,
 * combo banner, and lightweight procedural Web Audio hit sounds).
 */

export class HitFxManager {
  constructor() {
    this.sparks = [];
    this.rings = [];
    this.popups = [];
    this.comboText = "";
    this.comboTimer = 0;
    this.audioCtx = null;
  }

  unlockAudio() {
    if (!this.audioCtx && (window.AudioContext || window.webkitAudioContext)) {
      const Ctx = window.AudioContext || window.webkitAudioContext;
      this.audioCtx = new Ctx();
    }
    if (this.audioCtx && this.audioCtx.state === "suspended") {
      this.audioCtx.resume().catch(() => {});
    }
  }

  spawnHit(x, y, comboStep, damage) {
    const isFinisher = comboStep >= 3;
    const count = isFinisher ? 18 : 10;
    const palette =
      comboStep === 1
        ? ["#fef08a", "#38bdf8", "#ffffff"]
        : comboStep === 2
        ? ["#fdba74", "#f97316", "#ffffff"]
        : ["#f43f5e", "#facc15", "#ffffff"];

    for (let i = 0; i < count; i++) {
      const angle = Math.random() * Math.PI * 2;
      const speed = (isFinisher ? 120 : 80) + Math.random() * (isFinisher ? 170 : 110);
      this.sparks.push({
        x,
        y,
        vx: Math.cos(angle) * speed,
        vy: Math.sin(angle) * speed - 25,
        size: isFinisher ? 3 + Math.random() * 3 : 2 + Math.random() * 2,
        life: 0.22 + Math.random() * 0.16,
        maxLife: 0.38,
        color: palette[i % palette.length],
      });
    }

    this.rings.push({
      x,
      y,
      radius: 4,
      maxRadius: isFinisher ? 36 : 22,
      life: isFinisher ? 0.24 : 0.16,
      maxLife: isFinisher ? 0.24 : 0.16,
      color: isFinisher ? "#facc15" : "#ffffff",
    });

    this.popups.push({
      x: x + (Math.random() - 0.5) * 14,
      y: y - 16,
      vy: isFinisher ? -65 : -48,
      text: isFinisher ? `${Math.round(damage)}!` : `${Math.round(damage)}`,
      color: isFinisher ? "#facc15" : "#f8fafc",
      scale: isFinisher ? 1.45 : 1.0,
      life: 0.65,
      maxLife: 0.65,
    });

    this.comboText =
      comboStep === 1 ? "1 HIT" : comboStep === 2 ? "2 HIT!" : "3 HIT FINISHER!!";
    this.comboTimer = 0.85;

    this.playHitSound(comboStep);
  }

  playHitSound(comboStep) {
    if (!this.audioCtx || this.audioCtx.state !== "running") return;
    const now = this.audioCtx.currentTime;
    const osc = this.audioCtx.createOscillator();
    const gain = this.audioCtx.createGain();
    osc.type = comboStep >= 3 ? "sawtooth" : "triangle";

    const startFreq = comboStep === 1 ? 260 : comboStep === 2 ? 320 : 190;
    const endFreq = comboStep >= 3 ? 52 : 75;
    const dur = comboStep >= 3 ? 0.16 : 0.09;

    osc.frequency.setValueAtTime(startFreq, now);
    osc.frequency.exponentialRampToValueAtTime(endFreq, now + dur);

    gain.gain.setValueAtTime(comboStep >= 3 ? 0.22 : 0.14, now);
    gain.gain.exponentialRampToValueAtTime(0.001, now + dur);

    osc.connect(gain);
    gain.connect(this.audioCtx.destination);
    osc.start(now);
    osc.stop(now + dur);
  }

  update(dt) {
    for (let i = this.sparks.length - 1; i >= 0; i--) {
      const p = this.sparks[i];
      p.life -= dt;
      if (p.life <= 0) {
        this.sparks.splice(i, 1);
        continue;
      }
      p.x += p.vx * dt;
      p.y += p.vy * dt;
      p.vy += 320 * dt;
      p.vx *= Math.max(0, 1 - dt * 5);
    }

    for (let i = this.rings.length - 1; i >= 0; i--) {
      const r = this.rings[i];
      r.life -= dt;
      if (r.life <= 0) {
        this.rings.splice(i, 1);
        continue;
      }
      const t = 1 - r.life / r.maxLife;
      r.radius = 4 + (r.maxRadius - 4) * t;
    }

    for (let i = this.popups.length - 1; i >= 0; i--) {
      const d = this.popups[i];
      d.life -= dt;
      if (d.life <= 0) {
        this.popups.splice(i, 1);
        continue;
      }
      d.y += d.vy * dt;
      d.vy *= Math.max(0, 1 - dt * 4);
    }

    if (this.comboTimer > 0) {
      this.comboTimer = Math.max(0, this.comboTimer - dt);
    }
  }

  render(ctx, worldWidth) {
    for (const r of this.rings) {
      ctx.save();
      ctx.globalAlpha = Math.max(0, r.life / r.maxLife);
      ctx.strokeStyle = r.color;
      ctx.lineWidth = 2.5;
      ctx.beginPath();
      ctx.arc(r.x, r.y, r.radius, 0, Math.PI * 2);
      ctx.stroke();
      ctx.restore();
    }

    for (const p of this.sparks) {
      ctx.save();
      ctx.globalAlpha = Math.max(0, p.life / p.maxLife);
      ctx.fillStyle = p.color;
      ctx.fillRect(Math.round(p.x), Math.round(p.y), p.size, p.size);
      ctx.restore();
    }

    ctx.save();
    ctx.textAlign = "center";
    ctx.textBaseline = "middle";
    for (const d of this.popups) {
      ctx.globalAlpha = Math.min(1, (d.life / d.maxLife) * 1.5);
      ctx.font = `900 ${Math.round(14 * d.scale)}px system-ui, sans-serif`;
      ctx.strokeStyle = "#0f172a";
      ctx.lineWidth = 3;
      ctx.strokeText(d.text, Math.round(d.x), Math.round(d.y));
      ctx.fillStyle = d.color;
      ctx.fillText(d.text, Math.round(d.x), Math.round(d.y));
    }

    if (this.comboTimer > 0 && this.comboText) {
      ctx.globalAlpha = Math.min(1, this.comboTimer * 2);
      ctx.font = "900 18px system-ui, sans-serif";
      ctx.strokeStyle = "#0f172a";
      ctx.lineWidth = 4;
      const cx = worldWidth * 0.5;
      const cy = 34;
      ctx.strokeText(this.comboText, cx, cy);
      ctx.fillStyle = this.comboText.includes("3") ? "#facc15" : "#38bdf8";
      ctx.fillText(this.comboText, cx, cy);
    }
    ctx.restore();
  }
}
