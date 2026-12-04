//! Feed-forward compressor, stereo linked, hard knee. Makeup acts on every
//! level, so the static curve is exactly [`transfer`] – the curve the DYN
//! window draws.
//!
//! Detector: instant attack on the stereo peak, decaying with the release
//! time; the gain computer works on that level, and the gain *reduction* is
//! smoothed with the attack time (going back up only by a short glide). A steady tone therefore sits on the
//! static curve independent of its frequency.

use lm_protocol::CompParams;

use crate::{db_to_lin, flush, frames, lin_to_db, peak_at, scale_at, time_coef};

/// Makeup and switching on/off glide over this time (no clicks).
const MAKEUP_GLIDE_MS: f32 = 10.0;

/// Static curve: output level for a steady input level (dB).
pub fn transfer(c: &CompParams, input_db: f32) -> f32 {
    input_db + reduction(c, input_db) + c.makeup_db
}

/// Gain reduction (dB, ≤ 0) of the static curve without makeup.
fn reduction(c: &CompParams, level_db: f32) -> f32 {
    if level_db <= c.threshold_db {
        0.0
    } else {
        let out = c.threshold_db + (level_db - c.threshold_db) / c.ratio.max(1.0);
        out - level_db
    }
}

pub struct Compressor {
    rate: f32,
    params: CompParams,
    att: f32,
    rel: f32,
    glide: f32,
    env: f32,
    /// Smoothed gain reduction (dB, ≤ 0) and makeup (dB).
    gr_db: f32,
    makeup_db: f32,
    last_db: f32,
    gain_lin: f32,
}

impl Compressor {
    pub fn new(rate: u32) -> Self {
        let mut c = Self {
            rate: rate as f32,
            params: CompParams::default(),
            att: 0.0,
            rel: 0.0,
            glide: 0.0,
            env: 0.0,
            gr_db: 0.0,
            makeup_db: 0.0,
            last_db: 0.0,
            gain_lin: 1.0,
        };
        c.update();
        c
    }

    pub fn set_params(&mut self, p: &CompParams) {
        self.params = *p;
        self.update();
    }

    pub fn set_rate(&mut self, rate: u32) {
        self.rate = rate as f32;
        self.update();
    }

    pub fn reset(&mut self) {
        self.env = 0.0;
        self.gr_db = 0.0;
        self.makeup_db = 0.0;
        self.last_db = 0.0;
        self.gain_lin = 1.0;
    }

    /// Gain reduction right now (dB, ≤ 0, without makeup).
    pub fn reduction_db(&self) -> f32 {
        self.gr_db
    }

    fn update(&mut self) {
        self.att = time_coef(self.params.attack_ms.max(0.0), self.rate);
        self.rel = time_coef(self.params.release_ms.max(0.0), self.rate);
        self.glide = time_coef(MAKEUP_GLIDE_MS, self.rate);
    }

    /// In place on one stereo block. RT-safe.
    pub fn process(&mut self, l: &mut [f32], r: &mut [f32]) {
        self.process_multi(&mut [l, r]);
    }

    /// In place on one block of any number of channels, linked (the loudest
    /// channel sets the reduction for all). RT-safe.
    pub fn process_multi(&mut self, ch: &mut [&mut [f32]]) {
        let p = self.params;
        if !p.enabled && self.gr_db == 0.0 && self.makeup_db == 0.0 {
            self.env = 0.0;
            return;
        }
        let makeup_target = if p.enabled { p.makeup_db } else { 0.0 };
        for i in 0..frames(ch) {
            let x = peak_at(ch, i);
            self.env = if x > self.env { x } else { self.env * self.rel };
            let target = if p.enabled { reduction(&p, lin_to_db(self.env)) } else { 0.0 };
            // Down: attack. Up: the detector already releases smoothly; the
            // short glide only catches jumps (switching off, threshold moved).
            let coef = if target < self.gr_db { self.att } else { self.glide };
            self.gr_db = target + (self.gr_db - target) * coef;
            if (self.gr_db - target).abs() < 1e-4 {
                self.gr_db = target;
            }
            if self.makeup_db != makeup_target {
                self.makeup_db = makeup_target + (self.makeup_db - makeup_target) * self.glide;
                if (self.makeup_db - makeup_target).abs() < 1e-3 {
                    self.makeup_db = makeup_target;
                }
            }
            let db = self.gr_db + self.makeup_db;
            if db != self.last_db {
                self.last_db = db;
                self.gain_lin = db_to_lin(db);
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

    fn params(threshold_db: f32, ratio: f32, makeup_db: f32) -> CompParams {
        CompParams { enabled: true, threshold_db, ratio, attack_ms: 5.0, release_ms: 100.0, makeup_db }
    }

    fn settle(c: &mut Compressor, freq: f32, amp: f32) -> f32 {
        let (mut l, mut r) = sine(freq, amp, RATE as usize, RATE);
        blocks(&mut l, &mut r, 256, |a, b| c.process(a, b));
        peak_db(&l[l.len() - 4800..])
    }

    #[test]
    fn steady_tones_sit_on_the_static_curve() {
        let p = params(-30.0, 4.0, 6.0);
        for input_db in [-40.0, -30.0, -20.0, -6.0] {
            for freq in [100.0, 1000.0, 5000.0] {
                let mut c = Compressor::new(RATE);
                c.set_params(&p);
                let out = settle(&mut c, freq, db_to_lin(input_db));
                let want = transfer(&p, input_db);
                assert!((out - want).abs() < 0.5, "{input_db} dB @ {freq} Hz: {out:.2}, curve {want:.2}");
            }
        }
    }

    #[test]
    fn ratio_one_and_no_makeup_is_neutral() {
        let mut c = Compressor::new(RATE);
        c.set_params(&params(-40.0, 1.0, 0.0));
        assert!((settle(&mut c, 1000.0, 0.5) - -6.02).abs() < 0.05);
    }

    #[test]
    fn makeup_lifts_quiet_signals_too() {
        let mut c = Compressor::new(RATE);
        c.set_params(&params(-20.0, 4.0, 6.0));
        assert!((settle(&mut c, 1000.0, db_to_lin(-40.0)) - -34.0).abs() < 0.1);
    }

    #[test]
    fn attack_lets_the_onset_through_briefly() {
        // Jump from silence to 0 dBFS: right after the onset the reduction is
        // still small, 50 ms later it is (almost) full.
        let p = CompParams { attack_ms: 10.0, ..params(-30.0, 10.0, 0.0) };
        let mut c = Compressor::new(RATE);
        c.set_params(&p);
        let (mut l, mut r) = sine(1000.0, 1.0, 2400, RATE);
        c.process(&mut l, &mut r);
        let early = peak_db(&l[..48]);
        let late = peak_db(&l[2400 - 480..]);
        assert!(early > -10.0, "first ms barely reduced: {early:.2}");
        assert!((late - transfer(&p, 0.0)).abs() < 1.0, "after 50 ms on the curve: {late:.2}");
    }

    #[test]
    fn the_gui_curve_is_continuous_and_includes_makeup() {
        let p = params(-20.0, 4.0, 6.0);
        assert_eq!(transfer(&p, -40.0), -34.0);
        assert!((transfer(&p, -20.0 + 1e-4) - transfer(&p, -20.0)).abs() < 1e-3);
        assert_eq!(transfer(&p, 0.0), -20.0 + 20.0 / 4.0 + 6.0);
    }

    #[test]
    fn switching_off_glides_back_without_clicks() {
        let mut c = Compressor::new(RATE);
        c.set_params(&params(-30.0, 8.0, 6.0));
        settle(&mut c, 1000.0, 0.5);
        c.set_params(&CompParams { enabled: false, ..params(-30.0, 8.0, 6.0) });
        let (mut l, mut r) = sine(1000.0, 0.5, RATE as usize / 2, RATE);
        c.process(&mut l, &mut r);
        assert_eq!((c.reduction_db(), c.makeup_db), (0.0, 0.0), "settled to neutral");
        assert!((peak_db(&l[l.len() - 480..]) - -6.02).abs() < 0.05);
    }
}
