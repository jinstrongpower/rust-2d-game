//! Noise wave propagation & hearing queries (headless).
//!
//! Zero-copy buffer format (stride 4): `[x, y, radius, alpha]`.

pub const NOISE_RECORD_STRIDE: usize = 4;
const MAX_ACTIVE_WAVES: usize = 64;

#[derive(Debug, Clone, Copy)]
pub struct NoiseWave {
    pub x: f32,
    pub y: f32,
    pub radius: f32,
    pub max_radius: f32,
    pub alpha: f32,
}

#[derive(Debug, Clone, Default)]
pub struct NoiseSystem {
    pub waves: Vec<NoiseWave>,
}

impl NoiseSystem {
    pub fn emit(&mut self, x: f32, y: f32, max_radius: f32) {
        if max_radius <= 1.0 {
            return;
        }
        if self.waves.len() >= MAX_ACTIVE_WAVES {
            self.waves.remove(0);
        }
        self.waves.push(NoiseWave {
            x,
            y,
            radius: max_radius * 0.2,
            max_radius,
            alpha: 1.0,
        });
    }

    pub fn tick(&mut self, dt: f32, decay_per_sec: f32) {
        if dt <= 0.0 {
            return;
        }
        let expand_rate = decay_per_sec.max(20.0) * 1.4;
        for wave in &mut self.waves {
            wave.radius = (wave.radius + expand_rate * dt).min(wave.max_radius);
            let fade_rate = decay_per_sec.max(10.0) / wave.max_radius.max(24.0);
            wave.alpha = (wave.alpha - fade_rate * dt).max(0.0);
        }
        self.waves.retain(|w| w.alpha > 0.01);
    }

    pub fn clear(&mut self) {
        self.waves.clear();
    }

    /// Returns `(x, y, strength)` of the strongest audible noise wave for a listener.
    pub fn strongest_near(
        &self,
        listener_x: f32,
        listener_y: f32,
        hearing_sensitivity: f32,
    ) -> Option<(f32, f32, f32)> {
        if hearing_sensitivity <= 0.0 {
            return None;
        }
        let mut best: Option<(f32, f32, f32)> = None;
        for wave in &self.waves {
            if wave.alpha <= 0.05 {
                continue;
            }
            let effective_r = wave.max_radius * hearing_sensitivity;
            let dx = wave.x - listener_x;
            let dy = wave.y - listener_y;
            let dist_sq = dx * dx + dy * dy;
            if dist_sq <= effective_r * effective_r {
                let dist = dist_sq.sqrt();
                let proximity = 1.0 - (dist / effective_r.max(1.0));
                let score = wave.alpha * (0.35 + 0.65 * proximity) * wave.max_radius;
                if best.map_or(true, |(_, _, s)| score > s) {
                    best = Some((wave.x, wave.y, score));
                }
            }
        }
        best
    }

    /// Writes zero-copy noise records `[x, y, radius, alpha]` into `out`.
    pub fn write_buffer(&self, out: &mut Vec<f32>) {
        out.clear();
        out.reserve(self.waves.len() * NOISE_RECORD_STRIDE);
        for wave in &self.waves {
            out.push(wave.x);
            out.push(wave.y);
            out.push(wave.radius);
            out.push(wave.alpha);
        }
    }
}
