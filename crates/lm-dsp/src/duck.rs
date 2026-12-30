//! Ducking (BUG-047): a strip's own level lowers other strips.
//!
//! The source strip runs [`Ducker::detect`] on its signal (after its effects,
//! before the fader); the mixing core multiplies every target strip by the
//! returned gain. A peak follower (fast rise, 50 ms fall, so a waveform's zero
//! crossings do not flutter) is compared with the threshold; above it the gain
//! glides to the depth with the attack time, below it back to 1 with the
//! release time. RT-safe: `set_params` and `detect` never allocate.

use lm_protocol::DuckParams;

/// Fall time of the level follower.
const FOLLOW_SECONDS: f32 = 0.05;

pub struct Ducker {
    rate: f32,
    params: DuckParams,
    threshold: f32,
    depth: f32,
    attack: f32,
    release: f32,
    follow: f32,
    level: f32,
    gain: f32,
}

/// Per-sample coefficient of a one-pole glide with time constant `seconds`.
fn coef(rate: f32, seconds: f32) -> f32 {
    1.0 - (-1.0 / (rate * seconds.max(1e-4))).exp()
}

fn db_to_lin(db: f32) -> f32 {
    10f32.powf(db / 20.0)
}

impl Ducker {
    pub fn new(rate: u32) -> Self {
        let mut d = Self {
            rate: rate.max(1) as f32,
            params: DuckParams::default(),
            threshold: 0.0,
            depth: 1.0,
            attack: 0.0,
            release: 0.0,
            follow: 0.0,
            level: 0.0,
            gain: 1.0,
        };
        d.recompute();
        d
    }

    pub fn set_rate(&mut self, rate: u32) {
        self.rate = rate.max(1) as f32;
        self.recompute();
    }

    /// New parameters (targets are the core's business, not used here).
    pub fn set_params(&mut self, p: &DuckParams) {
        self.params = DuckParams { targets: Vec::new(), ..*p };
        self.recompute();
    }

    pub fn enabled(&self) -> bool {
        self.params.enabled
    }

    fn recompute(&mut self) {
        let p = &self.params;
        self.threshold = db_to_lin(p.threshold_db);
        self.depth = db_to_lin(p.depth_db.min(0.0));
        self.attack = coef(self.rate, p.attack_ms / 1000.0);
        self.release = coef(self.rate, p.release_ms / 1000.0);
        self.follow = 1.0 - coef(self.rate, FOLLOW_SECONDS);
    }

    /// Follows the level of `ch` (all channels linked) and returns the gain
    /// the targets get at the end of the block (1.0 = not lowered). `active`
    /// false (source off or muted) counts as silence; disabled always
    /// returns towards 1.0.
    pub fn detect(&mut self, ch: &[&mut [f32]], active: bool) -> f32 {
        let n = ch.first().map_or(0, |c| c.len());
        let on = self.params.enabled && active;
        for i in 0..n {
            let peak = if on { ch.iter().fold(0.0f32, |m, c| m.max(c[i].abs())) } else { 0.0 };
            self.level = peak.max(self.level * self.follow);
            let target = if on && self.level > self.threshold { self.depth } else { 1.0 };
            let k = if target < self.gain { self.attack } else { self.release };
            self.gain += (target - self.gain) * k;
        }
        self.gain
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(amp: f32, n: usize) -> Vec<f32> {
        (0..n).map(|i| amp * (2.0 * std::f32::consts::PI * 440.0 * i as f32 / 48_000.0).sin()).collect()
    }

    fn params() -> DuckParams {
        DuckParams { enabled: true, threshold_db: -30.0, depth_db: -12.0, attack_ms: 10.0, release_ms: 200.0, targets: Vec::new() }
    }

    /// Loud source: the gain reaches the depth after a few attack times and
    /// stays there through the zero crossings; silence releases it.
    #[test]
    fn lowers_to_the_depth_and_releases() {
        let mut d = Ducker::new(48_000);
        d.set_params(&params());
        let mut loud = tone(0.3, 4800); // −10.5 dBFS, 100 ms
        let g = d.detect(&[&mut loud[..]], true);
        assert!((20.0 * g.log10() + 12.0).abs() < 0.2, "after 100 ms: {} dB", 20.0 * g.log10());
        let mut quiet = vec![0.0; 48_000]; // 1 s
        let g = d.detect(&[&mut quiet[..]], true);
        assert!(g > 0.99, "released: {g}");
    }

    /// Below the threshold, muted or switched off: nothing is lowered.
    #[test]
    fn quiet_muted_or_off_leaves_the_targets_alone() {
        let mut d = Ducker::new(48_000);
        d.set_params(&params());
        let mut soft = tone(0.01, 4800); // −40 dBFS
        assert_eq!(d.detect(&[&mut soft[..]], true), 1.0);
        let mut loud = tone(0.3, 4800);
        assert_eq!(d.detect(&[&mut loud[..]], false), 1.0, "muted source");
        d.set_params(&DuckParams { enabled: false, ..params() });
        assert_eq!(d.detect(&[&mut loud[..]], true), 1.0, "off");
    }
}
