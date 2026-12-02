/**
 * Procedural Web Audio API horror sound engine.
 * Zero external audio files; unlocks safely on first user gesture.
 */

export class HorrorAudio {
  constructor(lightingCfg = {}) {
    this.ctx = null;
    this.muted = false;
    this.heartbeatDistance = 150;
    this.hbTimer = 0;
    this.stepTimer = 0;
    this.noiseBuffer = null;
    this.updateConfig(lightingCfg);
  }

  unlock() {
    if (!this.ctx && (window.AudioContext || window.webkitAudioContext)) {
      const Ctx = window.AudioContext || window.webkitAudioContext;
      this.ctx = new Ctx();
      this._initNoiseBuffer();
    }
    if (this.ctx && this.ctx.state === "suspended") {
      this.ctx.resume().catch(() => {});
    }
  }

  _initNoiseBuffer() {
    if (!this.ctx) return;
    const len = Math.floor(this.ctx.sampleRate * 0.25);
    const buf = this.ctx.createBuffer(1, len, this.ctx.sampleRate);
    const data = buf.getChannelData(0);
    for (let i = 0; i < len; i++) {
      data[i] = Math.random() * 2 - 1;
    }
    this.noiseBuffer = buf;
  }

  setMuted(muted) {
    this.muted = Boolean(muted);
  }

  toggleMute() {
    this.muted = !this.muted;
    return this.muted;
  }

  updateConfig(lightingCfg = {}) {
    if (lightingCfg && Number.isFinite(lightingCfg.heartbeatDistance)) {
      this.heartbeatDistance = Math.max(10, lightingCfg.heartbeatDistance);
    }
  }

  _ready() {
    return !this.muted && this.ctx && this.ctx.state === "running";
  }

  tick(dt, hud, isMoving, isSprinting) {
    if (!this._ready()) return;
    const roundStatus = hud && hud.length > 11 ? (hud[11] | 0) : 0;
    if (roundStatus !== 0) return;

    // Proximity heartbeat
    const nearestDist = hud && hud.length > 9 ? hud[9] : 9999;
    if (nearestDist < this.heartbeatDistance && this.heartbeatDistance > 1) {
      const intensity = Math.max(0, Math.min(1, 1 - nearestDist / this.heartbeatDistance));
      const interval = 1.05 - intensity * 0.72;
      this.hbTimer -= dt;
      if (this.hbTimer <= 0) {
        this.hbTimer = interval;
        this._playHeartbeat(intensity);
      }
    } else {
      this.hbTimer = Math.min(this.hbTimer, 0.15);
    }

    // Footsteps
    if (isMoving) {
      const stepInterval = isSprinting ? 0.24 : 0.42;
      this.stepTimer -= dt;
      if (this.stepTimer <= 0) {
        this.stepTimer = stepInterval;
        this._playFootstep(isSprinting);
      }
    } else {
      this.stepTimer = Math.min(this.stepTimer, 0.08);
    }
  }

  _playTone(freqStart, freqEnd, dur, vol, type = "sine", delay = 0) {
    if (!this._ready()) return;
    const now = this.ctx.currentTime + delay;
    const osc = this.ctx.createOscillator();
    const gain = this.ctx.createGain();
    osc.type = type;
    osc.frequency.setValueAtTime(freqStart, now);
    osc.frequency.exponentialRampToValueAtTime(Math.max(20, freqEnd), now + dur);

    gain.gain.setValueAtTime(Math.max(0.0001, vol), now);
    gain.gain.exponentialRampToValueAtTime(0.0001, now + dur);

    osc.connect(gain);
    gain.connect(this.ctx.destination);
    osc.start(now);
    osc.stop(now + dur + 0.01);
  }

  _playHeartbeat(intensity) {
    const vol = 0.07 + intensity * 0.24;
    this._playTone(62, 30, 0.11, vol, "sine", 0);
    this._playTone(54, 26, 0.12, vol * 0.78, "sine", 0.14);
  }

  _playFootstep(isSprinting) {
    if (!this._ready() || !this.noiseBuffer) return;
    const now = this.ctx.currentTime;
    const src = this.ctx.createBufferSource();
    src.buffer = this.noiseBuffer;

    const filter = this.ctx.createBiquadFilter();
    filter.type = "bandpass";
    filter.frequency.setValueAtTime(isSprinting ? 780 : 480, now);
    filter.Q.setValueAtTime(1.8, now);

    const gain = this.ctx.createGain();
    const vol = isSprinting ? 0.085 : 0.045;
    gain.gain.setValueAtTime(vol, now);
    gain.gain.exponentialRampToValueAtTime(0.0001, now + 0.055);

    src.connect(filter);
    filter.connect(gain);
    gain.connect(this.ctx.destination);
    src.start(now);
    src.stop(now + 0.06);
  }

  playPickup() {
    this._playTone(520, 660, 0.07, 0.11, "triangle", 0);
    this._playTone(780, 960, 0.09, 0.1, "triangle", 0.06);
  }

  playBank() {
    this._playTone(440, 440, 0.12, 0.12, "triangle", 0);
    this._playTone(660, 660, 0.14, 0.12, "triangle", 0.07);
    this._playTone(880, 920, 0.2, 0.14, "sine", 0.14);
  }

  playThrow() {
    if (!this._ready() || !this.noiseBuffer) return;
    const now = this.ctx.currentTime;
    const src = this.ctx.createBufferSource();
    src.buffer = this.noiseBuffer;

    const filter = this.ctx.createBiquadFilter();
    filter.type = "bandpass";
    filter.frequency.setValueAtTime(1200, now);
    filter.frequency.exponentialRampToValueAtTime(260, now + 0.16);
    filter.Q.setValueAtTime(1.2, now);

    const gain = this.ctx.createGain();
    gain.gain.setValueAtTime(0.14, now);
    gain.gain.exponentialRampToValueAtTime(0.0001, now + 0.17);

    src.connect(filter);
    filter.connect(gain);
    gain.connect(this.ctx.destination);
    src.start(now);
    src.stop(now + 0.18);
  }

  playPing(kind = 1) {
    if (kind === 0) {
      // Help
      this._playTone(460, 640, 0.1, 0.12, "square", 0);
      this._playTone(640, 460, 0.12, 0.1, "square", 0.11);
    } else if (kind === 2) {
      // Danger / Run!
      this._playTone(320, 210, 0.11, 0.14, "sawtooth", 0);
      this._playTone(280, 180, 0.13, 0.13, "sawtooth", 0.11);
    } else if (kind === 3) {
      // Extract
      this._playTone(660, 880, 0.14, 0.12, "sine", 0);
    } else {
      // Loot
      this._playTone(760, 1020, 0.1, 0.11, "sine", 0);
    }
  }

  playWin() {
    this._playTone(392, 392, 0.18, 0.14, "triangle", 0);
    this._playTone(493.88, 493.88, 0.18, 0.14, "triangle", 0.12);
    this._playTone(587.33, 587.33, 0.22, 0.15, "triangle", 0.24);
    this._playTone(783.99, 783.99, 0.42, 0.16, "sine", 0.36);
  }

  playLose() {
    this._playTone(165, 92, 0.38, 0.2, "sawtooth", 0);
    this._playTone(110, 48, 0.55, 0.22, "triangle", 0.15);
  }
}
