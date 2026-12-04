//! Lookahead peak limiter for the buses, linked over all channels. No sample leaves it
//! above the ceiling (`threshold_db`).
//!
//! Per sample the gain needed to keep the incoming peak under the ceiling is
//! computed. The audio is delayed by the lookahead L. The gain is the minimum
//! over the last L+1 required gains, averaged over L samples, so it falls
//! smoothly and in time. Each averaged value is ≤ the requirement of the
//! sample that leaves the delay at that moment. Going back up follows the
//! release time. The latency (L samples) is always applied, also when off,
//! so switching never shifts the timing.

use lm_protocol::LimiterParams;

use crate::{db_to_lin, frames, peak_at, time_coef, MAX_CHANNELS, MAX_RATE};

/// Lookahead in milliseconds.
pub const LOOKAHEAD_MS: f32 = 1.5;
/// Ring capacity: lookahead at [`MAX_RATE`] plus headroom.
const CAP: usize = 512;

fn lookahead(rate: f32) -> usize {
    ((LOOKAHEAD_MS * 0.001 * rate).round() as usize).clamp(1, CAP - 1)
}

pub struct Limiter {
    rate: f32,
    params: LimiterParams,
    ceil: f32,
    rel: f32,
    la: usize,
    /// Audio delay line per channel (all [`MAX_CHANNELS`] preallocated).
    delay: [Vec<f32>; MAX_CHANNELS],
    dpos: usize,
    /// Monotonic queue of (sample index, required gain): sliding minimum.
    q_idx: Vec<u64>,
    q_val: Vec<f32>,
    q_head: usize,
    q_len: usize,
    /// Box filter over the minima.
    boxbuf: Vec<f32>,
    bpos: usize,
    sum: f64,
    gain: f32,
    n: u64,
}

impl Limiter {
    pub fn new(rate: u32) -> Self {
        debug_assert!(lookahead(MAX_RATE as f32) < CAP);
        let mut l = Self {
            rate: rate as f32,
            params: LimiterParams::default(),
            ceil: 1.0,
            rel: 0.0,
            la: 1,
            delay: std::array::from_fn(|_| vec![0.0; CAP]),
            dpos: 0,
            q_idx: vec![0; CAP],
            q_val: vec![1.0; CAP],
            q_head: 0,
            q_len: 0,
            boxbuf: vec![1.0; CAP],
            bpos: 0,
            sum: 0.0,
            gain: 1.0,
            n: 0,
        };
        l.update();
        l.reset();
        l
    }

    pub fn set_params(&mut self, p: &LimiterParams) {
        self.params = *p;
        self.update();
    }

    pub fn set_rate(&mut self, rate: u32) {
        self.rate = rate as f32;
        self.update();
        self.reset();
    }

    pub fn reset(&mut self) {
        self.la = lookahead(self.rate);
        for d in &mut self.delay {
            d.fill(0.0);
        }
        self.dpos = 0;
        self.q_head = 0;
        self.q_len = 0;
        self.boxbuf.fill(1.0);
        self.bpos = 0;
        self.sum = self.la as f64;
        self.gain = 1.0;
        self.n = 0;
    }

    /// Delay the limiter adds (samples), on or off.
    pub fn latency(&self) -> usize {
        self.la
    }

    /// Gain applied right now (linear, ≤ 1).
    pub fn gain(&self) -> f32 {
        self.gain
    }

    fn update(&mut self) {
        self.ceil = db_to_lin(self.params.threshold_db.min(0.0));
        self.rel = time_coef(self.params.release_ms.max(1.0), self.rate);
    }

    #[inline]
    fn push_min(&mut self, req: f32) -> f32 {
        // Drop larger values from the back, then append.
        while self.q_len > 0 {
            let back = (self.q_head + self.q_len - 1) % CAP;
            if self.q_val[back] >= req {
                self.q_len -= 1;
            } else {
                break;
            }
        }
        let tail = (self.q_head + self.q_len) % CAP;
        self.q_idx[tail] = self.n;
        self.q_val[tail] = req;
        self.q_len += 1;
        // Window [n − la, n]: drop what fell out at the front.
        while self.q_idx[self.q_head] + (self.la as u64) < self.n {
            self.q_head = (self.q_head + 1) % CAP;
            self.q_len -= 1;
        }
        self.q_val[self.q_head]
    }

    /// In place on one stereo block. RT-safe.
    pub fn process(&mut self, l: &mut [f32], r: &mut [f32]) {
        self.process_multi(&mut [l, r]);
    }

    /// In place on one block of up to [`MAX_CHANNELS`] channels (more are
    /// left untouched), one gain for all of them. RT-safe.
    pub fn process_multi(&mut self, ch: &mut [&mut [f32]]) {
        let on = self.params.enabled;
        let la = self.la;
        let nch = ch.len().min(MAX_CHANNELS);
        let ch = &mut ch[..nch];
        let n = frames(ch);
        for i in 0..n {
            let peak = peak_at(ch, i);
            let req = if on && peak > self.ceil { self.ceil / peak } else { 1.0 };
            let m = self.push_min(req);
            self.sum += m as f64 - self.boxbuf[self.bpos] as f64;
            self.boxbuf[self.bpos] = m;
            self.bpos = (self.bpos + 1) % la;
            let target = (self.sum / la as f64) as f32;
            self.gain = if target < self.gain { target } else { target + (self.gain - target) * self.rel };

            for (c, x) in ch.iter_mut().enumerate() {
                let d = std::mem::replace(&mut self.delay[c][self.dpos], x[i]);
                x[i] = d * self.gain;
                if on {
                    // Rounding of the running sum must never let a sample through.
                    x[i] = x[i].clamp(-self.ceil, self.ceil);
                }
            }
            self.dpos = (self.dpos + 1) % la;
            self.n += 1;
        }
        // Rebuild the running sum now and then against float drift.
        if self.n % 65_536 < n as u64 {
            self.sum = self.boxbuf[..la].iter().map(|v| *v as f64).sum();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::*;
    use crate::lin_to_db;

    fn params(threshold_db: f32) -> LimiterParams {
        LimiterParams { enabled: true, threshold_db, release_ms: 50.0 }
    }

    /// Deterministic noise in −1..1.
    fn noise(n: usize, amp: f32) -> Vec<f32> {
        let mut x: u32 = 0x1234_5678;
        (0..n)
            .map(|_| {
                x ^= x << 13;
                x ^= x >> 17;
                x ^= x << 5;
                amp * ((x as f32 / u32::MAX as f32) * 2.0 - 1.0)
            })
            .collect()
    }

    #[test]
    fn no_sample_exceeds_the_ceiling_even_at_plus_12_db() {
        for rate in [44_100, 48_000, 96_000, 192_000] {
            let mut lim = Limiter::new(rate);
            lim.set_params(&params(-6.0));
            let mut l = noise(rate as usize, db_to_lin(12.0));
            let mut r: Vec<f32> = l.iter().rev().copied().collect();
            blocks(&mut l, &mut r, 333, |a, b| lim.process(a, b));
            let ceil = db_to_lin(-6.0);
            assert!(peak(&l) <= ceil && peak(&r) <= ceil, "{rate} Hz: {:.3} dB", lin_to_db(peak(&l)));
            // …and the gain did the work, not the safety clamp.
            let clamped = l.iter().filter(|x| x.abs() >= ceil * 0.9999).count();
            assert!(clamped < l.len() / 100, "{rate} Hz: {clamped} samples at the ceiling");
        }
    }

    #[test]
    fn quiet_signals_pass_unchanged_but_delayed() {
        let mut lim = Limiter::new(RATE);
        lim.set_params(&params(-1.0));
        let (mut l, mut r) = sine(1000.0, 0.5, 4800, RATE);
        let orig = l.clone();
        lim.process(&mut l, &mut r);
        let d = lim.latency();
        assert_eq!(d, 72, "1.5 ms at 48 kHz");
        for i in d..l.len() {
            assert!((l[i] - orig[i - d]).abs() < 1e-6);
        }
    }

    #[test]
    fn a_loud_sine_is_held_at_the_ceiling() {
        let mut lim = Limiter::new(RATE);
        lim.set_params(&params(-12.0));
        let (mut l, mut r) = sine(1000.0, 1.0, RATE as usize, RATE);
        blocks(&mut l, &mut r, 256, |a, b| lim.process(a, b));
        let tail = peak_db(&l[l.len() - 4800..]);
        assert!(tail <= -12.0 && tail > -13.0, "{tail:.2}");
    }

    #[test]
    fn switched_off_only_delays() {
        let mut lim = Limiter::new(RATE);
        lim.set_params(&LimiterParams { enabled: false, ..params(-12.0) });
        let (mut l, mut r) = sine(1000.0, 1.0, 4800, RATE);
        lim.process(&mut l, &mut r);
        assert!((peak(&l) - 1.0).abs() < 1e-3);
    }

    #[test]
    fn release_lets_the_gain_recover() {
        let mut lim = Limiter::new(RATE);
        lim.set_params(&params(-12.0));
        let (mut l, mut r) = sine(1000.0, 1.0, 4800, RATE);
        lim.process(&mut l, &mut r);
        assert!(lim.gain() < 0.3);
        let mut z = vec![0.0; RATE as usize / 2];
        let mut z2 = z.clone();
        lim.process(&mut z, &mut z2);
        assert!(lim.gain() > 0.99, "after 10 release times back to unity: {}", lim.gain());
    }
}
