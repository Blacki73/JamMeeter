//! Noise gate: opens when the stereo peak reaches the threshold, closes
//! [`HYSTERESIS_DB`] below it once the hold time has run out, and then lowers
//! the signal by `range_db` (−90 dB = silent).

use lm_protocol::{GateParams, GATE_RANGE_MIN_DB};

use crate::{db_to_lin, flush, frames, peak_at, scale_at, time_coef};

/// The gate closes this far below the threshold (no chatter around it).
pub const HYSTERESIS_DB: f32 = 3.0;
/// Release of the peak detector: low frequencies must not close the gate
/// between their own peaks (hold covers the rest).
const DETECTOR_RELEASE_MS: f32 = 20.0;

/// Static curve for the GUI: output level for a steady input level (dB).
pub fn transfer(g: &GateParams, input_db: f32) -> f32 {
    if input_db < g.threshold_db {
        input_db + range(g)
    } else {
        input_db
    }
}

fn range(g: &GateParams) -> f32 {
    g.range_db.clamp(GATE_RANGE_MIN_DB, 0.0)
}

pub struct Gate {
    rate: f32,
    params: GateParams,
    thr_open: f32,
    thr_close: f32,
    det_rel: f32,
    att: f32,
    rel: f32,
    hold_samples: u32,
    env: f32,
    open: bool,
    hold_left: u32,
    /// Applied gain (dB) and its linear value.
    gain_db: f32,
    gain_lin: f32,
}

impl Gate {
    pub fn new(rate: u32) -> Self {
        let mut g = Self {
            rate: rate as f32,
            params: GateParams::default(),
            thr_open: 0.0,
            thr_close: 0.0,
            det_rel: 0.0,
            att: 0.0,
            rel: 0.0,
            hold_samples: 0,
            env: 0.0,
            open: true,
            hold_left: 0,
            gain_db: 0.0,
            gain_lin: 1.0,
        };
        g.update();
        g
    }

    pub fn set_params(&mut self, p: &GateParams) {
        self.params = *p;
        self.update();
    }

    pub fn set_rate(&mut self, rate: u32) {
        self.rate = rate as f32;
        self.update();
    }

    pub fn reset(&mut self) {
        self.env = 0.0;
        self.open = true;
        self.hold_left = 0;
        self.gain_db = 0.0;
        self.gain_lin = 1.0;
    }

    /// Gain the gate applies right now (dB, ≤ 0).
    pub fn gain_db(&self) -> f32 {
        self.gain_db
    }

    fn update(&mut self) {
        let p = &self.params;
        self.thr_open = db_to_lin(p.threshold_db);
        self.thr_close = db_to_lin(p.threshold_db - HYSTERESIS_DB);
        self.det_rel = time_coef(DETECTOR_RELEASE_MS, self.rate);
        self.att = time_coef(p.attack_ms.max(0.0), self.rate);
        self.rel = time_coef(p.release_ms.max(0.0), self.rate);
        self.hold_samples = (p.hold_ms.max(0.0) * 0.001 * self.rate) as u32;
    }

    /// In place on one stereo block. RT-safe.
    pub fn process(&mut self, l: &mut [f32], r: &mut [f32]) {
        self.process_multi(&mut [l, r]);
    }

    /// In place on one block of any number of channels, linked: the loudest
    /// channel opens the gate for all of them. RT-safe.
    pub fn process_multi(&mut self, ch: &mut [&mut [f32]]) {
        let enabled = self.params.enabled;
        if !enabled && self.gain_db == 0.0 {
            // Off and settled: nothing to do. Start closed-detection afresh.
            self.env = 0.0;
            self.open = true;
            return;
        }
        let closed_db = range(&self.params);
        let silent = closed_db <= GATE_RANGE_MIN_DB;
        for i in 0..frames(ch) {
            let x = peak_at(ch, i);
            self.env = if x > self.env { x } else { self.env * self.det_rel };
            let target = if enabled {
                if self.env >= self.thr_open {
                    self.open = true;
                    self.hold_left = self.hold_samples;
                } else if self.env < self.thr_close {
                    if self.hold_left > 0 {
                        self.hold_left -= 1;
                    } else {
                        self.open = false;
                    }
                } else if self.open {
                    // Between the two thresholds: stays open, hold restarts.
                    self.hold_left = self.hold_samples;
                }
                if self.open { 0.0 } else { closed_db }
            } else {
                0.0
            };
            if self.gain_db != target {
                let coef = if target > self.gain_db { self.att } else { self.rel };
                self.gain_db = target + (self.gain_db - target) * coef;
                if (self.gain_db - target).abs() < 1e-3 {
                    self.gain_db = target;
                }
                self.gain_lin = if self.gain_db == target && silent && target == closed_db {
                    0.0
                } else {
                    db_to_lin(self.gain_db)
                };
            }
            scale_at(ch, i, self.gain_lin);
        }
        self.env = flush(self.env);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::*;

    fn params(threshold_db: f32, range_db: f32) -> GateParams {
        GateParams { enabled: true, threshold_db, attack_ms: 1.0, release_ms: 5.0, hold_ms: 10.0, range_db }
    }

    /// Steady 1 kHz sine at `amp` through the gate; peak (dB) of the last 100 ms.
    fn settle(gate: &mut Gate, amp: f32) -> f32 {
        let (mut l, mut r) = sine(1000.0, amp, RATE as usize, RATE);
        blocks(&mut l, &mut r, 256, |a, b| gate.process(a, b));
        peak_db(&l[l.len() - 4800..])
    }

    #[test]
    fn below_the_threshold_lowers_by_the_range() {
        for range_db in [-24.0, -60.0] {
            let mut g = Gate::new(RATE);
            g.set_params(&params(-20.0, range_db));
            let out = settle(&mut g, 0.05); // −26 dBFS < −20
            assert!((out - (-26.02 + range_db)).abs() < 0.3, "range {range_db}: {out:.2}");
        }
    }

    #[test]
    fn deepest_range_is_silence() {
        let mut g = Gate::new(RATE);
        g.set_params(&params(-20.0, GATE_RANGE_MIN_DB));
        assert!(settle(&mut g, 0.05) < -150.0);
    }

    #[test]
    fn above_the_threshold_passes_unchanged() {
        let mut g = Gate::new(RATE);
        g.set_params(&params(-20.0, -24.0));
        assert!((settle(&mut g, 0.5) - -6.02).abs() < 0.05);
    }

    #[test]
    fn hold_delays_closing() {
        // Signal stops. The detector falls below the close threshold (−43 dB)
        // after ~85 ms (20 ms release from −6 dB), then 200 ms hold: still
        // open at 150 ms, closed (release 5 ms) by 350 ms.
        let mut g = Gate::new(RATE);
        g.set_params(&GateParams { hold_ms: 200.0, ..params(-40.0, -60.0) });
        let (mut l, mut r) = sine(1000.0, 0.5, 4800, RATE);
        g.process(&mut l, &mut r);
        let gain_at = |g: &mut Gate, ms: usize| {
            let mut z = vec![0.0; RATE as usize * ms / 1000];
            let mut z2 = z.clone();
            g.process(&mut z, &mut z2);
            g.gain_db()
        };
        assert_eq!(gain_at(&mut g, 150), 0.0, "still held open");
        assert!(gain_at(&mut g, 200) < -50.0, "closed after hold + release");
    }

    #[test]
    fn hysteresis_keeps_it_open_just_below_the_threshold() {
        let mut g = Gate::new(RATE);
        g.set_params(&params(-20.0, -60.0));
        settle(&mut g, 0.5); // open
        // −21.5 dBFS: below the open threshold, above the close threshold (−23).
        assert!((settle(&mut g, db_to_lin(-21.5)) - -21.5).abs() < 0.1);
    }

    #[test]
    fn switching_off_glides_back_without_clicks() {
        let mut g = Gate::new(RATE);
        g.set_params(&params(-20.0, -60.0));
        settle(&mut g, 0.05); // closed, −60
        g.set_params(&GateParams { enabled: false, attack_ms: 10.0, ..params(-20.0, -60.0) });
        let (mut l, mut r) = sine(1000.0, 0.05, RATE as usize / 2, RATE);
        g.process(&mut l, &mut r);
        assert_eq!(g.gain_db(), 0.0, "back to unity");
        assert!(max_step(&l) < 0.05 * 0.14, "no step larger than a 1 kHz sine's own slope");
    }

    #[test]
    fn static_curve_matches_what_the_gui_draws() {
        let p = params(-40.0, -30.0);
        assert_eq!(transfer(&p, -50.0), -80.0);
        assert_eq!(transfer(&p, -30.0), -30.0);
        let deep = GateParams { range_db: -200.0, ..p };
        assert_eq!(transfer(&deep, -50.0), -50.0 + GATE_RANGE_MIN_DB);
    }
}
