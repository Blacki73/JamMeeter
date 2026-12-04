//! Upmix of a bus: spreads a stereo signal (the bus's pre-sum of all sources
//! with fewer channels than the bus) over the bus's layout.
//!
//! | method  | FL/FR | FC                        | LFE / LFE2           | RL/RR, SL/SR                           |
//! |---------|-------|---------------------------|----------------------|----------------------------------------|
//! | Off     | L, R  | –                         | –                    | –                                      |
//! | Copy    | L, R  | –                         | –                    | L, R · surround                        |
//! | Simple  | L, R  | (L+R)/2 · centre          | LP(L+R)/2 · lfe      | L, R · surround                        |
//! | Psd     | L, R  | LP_fc((L+R)/2) · centre   | LP(L+R)/2 · lfe      | ±LP_7k((L−R)/2) · surround, delayed    |
//!
//! Methods and defaults follow PipeWire's `channelmix.upmix-method`
//! (`simple`, `psd`), its `lfe-cutoff`, `fc-cutoff` and `rear-delay`.
//! PSD (passive surround decoding) sends what is common to L and R to the
//! centre and what differs to the surrounds: mono content stays in front,
//! out-of-phase content (reverb, ambience, matrix-encoded surround) goes back.
//!
//! The derived parts glide to new levels (switching methods never clicks);
//! a part whose level is and stays 0 costs nothing. A mono bus gets
//! `(L + R) / 2`, nothing else.

use lm_protocol::{Channel, ChannelLayout, UpmixMethod, UpmixParams, UPMIX_MAX_REAR_DELAY_MS};

use crate::{db_to_lin, flush, time_coef, MAX_RATE};

/// Upper limit of the PSD surrounds (Hz).
pub const PSD_REAR_CUTOFF_HZ: f32 = 7_000.0;
/// Level changes glide with this time constant.
const GLIDE_MS: f32 = 20.0;
/// Delay line: the longest surround delay at [`MAX_RATE`].
const DELAY_CAP: usize = (UPMIX_MAX_REAR_DELAY_MS as usize * MAX_RATE as usize) / 1000 + 1;

/// Second-order Butterworth low-pass (TPT state variable filter).
#[derive(Debug, Clone, Copy, Default)]
struct Lowpass {
    a1: f32,
    a2: f32,
    a3: f32,
    ic1: f32,
    ic2: f32,
}

impl Lowpass {
    fn set(&mut self, hz: f32, rate: f32) {
        let hz = hz.clamp(10.0, rate * 0.45);
        let g = (std::f32::consts::PI * hz / rate).tan();
        let k = std::f32::consts::SQRT_2;
        self.a1 = 1.0 / (1.0 + g * (g + k));
        self.a2 = g * self.a1;
        self.a3 = g * self.a2;
    }

    #[inline]
    fn tick(&mut self, v0: f32) -> f32 {
        let v3 = v0 - self.ic2;
        let v1 = self.a1 * self.ic1 + self.a2 * v3;
        let v2 = self.ic2 + self.a2 * self.ic1 + self.a3 * v3;
        self.ic1 = 2.0 * v1 - self.ic1;
        self.ic2 = 2.0 * v2 - self.ic2;
        v2
    }

    fn clear(&mut self) {
        self.ic1 = 0.0;
        self.ic2 = 0.0;
    }

    fn flush(&mut self) {
        self.ic1 = flush(self.ic1);
        self.ic2 = flush(self.ic2);
    }
}

/// Levels of the derived parts (linear), current or target.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct Parts {
    /// Centre from (L+R)/2, full band (Simple).
    center: f32,
    /// Centre from (L+R)/2, low-passed at `fc_cutoff` (Psd).
    center_lp: f32,
    /// LFE from low-passed (L+R)/2.
    lfe: f32,
    /// Surrounds = copies of L and R.
    rear_copy: f32,
    /// Surrounds = ±(L−R)/2, low-passed and delayed (Psd).
    rear_diff: f32,
}

impl Parts {
    fn of(p: &UpmixParams) -> Self {
        let c = db_to_lin(p.center_db);
        let s = db_to_lin(p.surround_db);
        let l = db_to_lin(p.lfe_db);
        match p.method {
            UpmixMethod::Off => Parts::default(),
            UpmixMethod::Copy => Parts { rear_copy: s, ..Parts::default() },
            UpmixMethod::Simple => Parts { center: c, lfe: l, rear_copy: s, ..Parts::default() },
            UpmixMethod::Psd => Parts { center_lp: c, lfe: l, rear_diff: s, ..Parts::default() },
        }
    }

    fn as_array(&mut self) -> [&mut f32; 5] {
        [&mut self.center, &mut self.center_lp, &mut self.lfe, &mut self.rear_copy, &mut self.rear_diff]
    }
}

pub struct Upmixer {
    rate: f32,
    params: UpmixParams,
    cur: Parts,
    target: Parts,
    glide: f32,
    center_lp: Lowpass,
    /// Two cascaded Butterworth stages: −6 dB at the cutoff, 24 dB/octave.
    lfe_lp: [Lowpass; 2],
    rear_lp: Lowpass,
    delay: Vec<f32>,
    dpos: usize,
    dlen: usize,
    /// The delay line holds audio (cleared once when the PSD part stops).
    delay_used: bool,
}

impl Upmixer {
    pub fn new(rate: u32) -> Self {
        let mut u = Self {
            rate: rate as f32,
            params: UpmixParams::default(),
            cur: Parts::default(),
            target: Parts::default(),
            glide: 0.0,
            center_lp: Lowpass::default(),
            lfe_lp: [Lowpass::default(); 2],
            rear_lp: Lowpass::default(),
            delay: vec![0.0; DELAY_CAP],
            dpos: 0,
            dlen: 0,
            delay_used: false,
        };
        u.update();
        u
    }

    /// New values; levels glide, filters and the delay change at once. Does
    /// not allocate.
    pub fn set_params(&mut self, p: &UpmixParams) {
        self.params = *p;
        self.update();
    }

    pub fn set_rate(&mut self, rate: u32) {
        self.rate = rate as f32;
        self.update();
        self.reset();
    }

    /// Clear all state and jump to the target levels.
    pub fn reset(&mut self) {
        self.center_lp.clear();
        for f in &mut self.lfe_lp {
            f.clear();
        }
        self.rear_lp.clear();
        self.delay.fill(0.0);
        self.delay_used = false;
        self.dpos = 0;
        self.cur = self.target;
    }

    /// Delay of the PSD surrounds (samples).
    pub fn rear_delay(&self) -> usize {
        self.dlen
    }

    fn update(&mut self) {
        let p = self.params;
        self.target = Parts::of(&p);
        self.glide = time_coef(GLIDE_MS, self.rate);
        self.center_lp.set(p.fc_cutoff_hz, self.rate);
        for f in &mut self.lfe_lp {
            f.set(p.lfe_cutoff_hz, self.rate);
        }
        self.rear_lp.set(PSD_REAR_CUTOFF_HZ, self.rate);
        let ms = p.rear_delay_ms.clamp(0.0, UPMIX_MAX_REAR_DELAY_MS);
        self.dlen = ((ms * 0.001 * self.rate).round() as usize).min(DELAY_CAP - 1);
    }

    /// Adds the upmix of `l`/`r` to `out`, whose channels are `layout`'s
    /// positions in order (`out.len()` = `layout.channels()`; missing
    /// channels are skipped). RT-safe.
    pub fn process(&mut self, l: &[f32], r: &[f32], layout: ChannelLayout, out: &mut [&mut [f32]]) {
        let n = l.len().min(r.len()).min(out.iter().map(|c| c.len()).min().unwrap_or(0));
        let idx = |c: Channel| layout.index_of(c).filter(|&i| i < out.len());
        let [fl, fr, mono, fc] = [Channel::FL, Channel::FR, Channel::Mono, Channel::FC].map(idx);
        let lfes = [idx(Channel::LFE), idx(Channel::LFE2)];
        let lefts = [idx(Channel::RL), idx(Channel::SL)];
        let rights = [idx(Channel::RR), idx(Channel::SR)];
        let has_lfe = lfes.iter().any(Option::is_some);
        let has_rear = lefts.iter().chain(rights.iter()).any(Option::is_some);

        // Parts that are (and stay) silent or have nowhere to go are skipped;
        // their filters restart from rest when they come back.
        let live = |cur: f32, target: f32| cur != 0.0 || target != 0.0;
        let do_center = fc.is_some() && live(self.cur.center, self.target.center);
        let do_center_lp = fc.is_some() && live(self.cur.center_lp, self.target.center_lp);
        let do_lfe = has_lfe && live(self.cur.lfe, self.target.lfe);
        let do_copy = has_rear && live(self.cur.rear_copy, self.target.rear_copy);
        let do_diff = has_rear && live(self.cur.rear_diff, self.target.rear_diff);
        if !do_center_lp {
            self.center_lp.clear();
        }
        if !do_lfe {
            self.lfe_lp.iter_mut().for_each(Lowpass::clear);
        }
        if !do_diff && self.delay_used {
            self.rear_lp.clear();
            self.delay.fill(0.0);
            self.delay_used = false;
        }
        self.delay_used |= do_diff;

        let gliding = self.cur != self.target;
        for i in 0..n {
            let (a, b) = (l[i], r[i]);
            if gliding {
                let t = self.target;
                let tv = [t.center, t.center_lp, t.lfe, t.rear_copy, t.rear_diff];
                for (c, t) in self.cur.as_array().into_iter().zip(tv) {
                    let next = t + (*c - t) * self.glide;
                    // Near the target the step drops below f32 resolution and
                    // the value would stall short of it: land instead.
                    *c = if next == *c || (next - t).abs() < 1e-5 { t } else { next };
                }
            }
            let cur = self.cur;
            if let Some(o) = fl {
                out[o][i] += a;
            }
            if let Some(o) = fr {
                out[o][i] += b;
            }
            if let Some(o) = mono {
                out[o][i] += 0.5 * (a + b);
            }
            let mid = 0.5 * (a + b);
            if let Some(o) = fc {
                let mut v = 0.0;
                if do_center {
                    v += cur.center * mid;
                }
                if do_center_lp {
                    v += cur.center_lp * self.center_lp.tick(mid);
                }
                out[o][i] += v;
            }
            if do_lfe {
                let low = self.lfe_lp[0].tick(mid);
                let v = cur.lfe * self.lfe_lp[1].tick(low);
                for o in lfes.into_iter().flatten() {
                    out[o][i] += v;
                }
            }
            if do_copy || do_diff {
                let (mut sl, mut sr) = (0.0, 0.0);
                if do_copy {
                    sl += cur.rear_copy * a;
                    sr += cur.rear_copy * b;
                }
                if do_diff {
                    let side = self.rear_lp.tick(0.5 * (a - b));
                    let d = if self.dlen == 0 {
                        side
                    } else {
                        let rd = (self.dpos + DELAY_CAP - self.dlen) % DELAY_CAP;
                        self.delay[self.dpos] = side;
                        self.delay[rd]
                    };
                    self.dpos = (self.dpos + 1) % DELAY_CAP;
                    sl += cur.rear_diff * d;
                    sr -= cur.rear_diff * d;
                }
                for o in lefts.into_iter().flatten() {
                    out[o][i] += sl;
                }
                for o in rights.into_iter().flatten() {
                    out[o][i] += sr;
                }
            }
        }
        self.center_lp.flush();
        self.lfe_lp.iter_mut().for_each(Lowpass::flush);
        self.rear_lp.flush();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::*;
    use ChannelLayout as L;

    fn params(method: UpmixMethod) -> UpmixParams {
        UpmixParams { method, ..UpmixParams::default() }
    }

    /// Run `l`/`r` (both `n` long) through a fresh upmixer into `layout`,
    /// in blocks of 256; returns one buffer per channel.
    fn run(p: &UpmixParams, layout: L, l: &[f32], r: &[f32]) -> Vec<Vec<f32>> {
        let mut u = Upmixer::new(RATE);
        u.set_params(p);
        u.reset();
        let mut out: Vec<Vec<f32>> = vec![vec![0.0; l.len()]; layout.channels()];
        let mut i = 0;
        while i < l.len() {
            let n = 256.min(l.len() - i);
            let mut refs: Vec<&mut [f32]> = out.iter_mut().map(|c| &mut c[i..i + n]).collect();
            u.process(&l[i..i + n], &r[i..i + n], layout, &mut refs);
            i += n;
        }
        out
    }

    fn ch(out: &[Vec<f32>], layout: L, c: Channel) -> &[f32] {
        &out[layout.index_of(c).unwrap()]
    }

    /// Peak (dB) of the last half second.
    fn tail_db(v: &[f32]) -> f32 {
        peak_db(&v[v.len() - RATE as usize / 2..])
    }

    #[test]
    fn off_only_copies_the_fronts() {
        let (l, _) = sine(1000.0, 0.5, RATE as usize, RATE);
        let (r, _) = sine(2000.0, 0.3, RATE as usize, RATE);
        for layout in [L::Stereo, L::S5_1, L::S7_2] {
            let out = run(&params(UpmixMethod::Off), layout, &l, &r);
            assert_eq!(ch(&out, layout, Channel::FL), &l[..]);
            assert_eq!(ch(&out, layout, Channel::FR), &r[..]);
            for c in &out[2..] {
                assert_eq!(peak(c), 0.0, "{layout:?}");
            }
        }
    }

    /// Mono content (L = R): in front and in the centre, never behind.
    #[test]
    fn psd_keeps_mono_content_in_front() {
        let (l, r) = sine(1000.0, 0.5, RATE as usize, RATE);
        let out = run(&params(UpmixMethod::Psd), L::S5_1, &l, &r);
        let c = tail_db(ch(&out, L::S5_1, Channel::FC));
        assert!((c - (-6.02 - 3.0)).abs() < 0.2, "centre {c:.2}");
        assert_eq!(peak(ch(&out, L::S5_1, Channel::RL)), 0.0);
        assert_eq!(peak(ch(&out, L::S5_1, Channel::RR)), 0.0);
    }

    /// Out-of-phase content (L = −R): behind, in opposite polarity, no centre.
    #[test]
    fn psd_sends_out_of_phase_content_back() {
        let (l, _) = sine(1000.0, 0.5, RATE as usize, RATE);
        let r: Vec<f32> = l.iter().map(|v| -v).collect();
        let out = run(&params(UpmixMethod::Psd), L::S5_1, &l, &r);
        assert_eq!(peak(ch(&out, L::S5_1, Channel::FC)), 0.0);
        let rl = ch(&out, L::S5_1, Channel::RL);
        let rr = ch(&out, L::S5_1, Channel::RR);
        let db = tail_db(rl);
        assert!((db - (-6.02 - 3.0)).abs() < 0.3, "rear {db:.2}");
        assert!(rl.iter().zip(rr).all(|(a, b)| a == &-b));
    }

    /// LFE: the cutoff (150 Hz) passes 50 Hz and blocks 1 kHz.
    #[test]
    fn lfe_carries_only_the_lows() {
        for (freq, lo, hi) in [(50.0, -0.5, 0.1), (1000.0, -200.0, -60.0)] {
            let (l, r) = sine(freq, 0.5, RATE as usize, RATE);
            let out = run(&params(UpmixMethod::Simple), L::S5_1, &l, &r);
            let db = tail_db(ch(&out, L::S5_1, Channel::LFE)) - (-6.02);
            assert!(db > lo && db < hi, "{freq} Hz: {db:.2} dB");
        }
        // −6 dB at the cutoff (two Butterworth stages).
        let (l, r) = sine(150.0, 0.5, RATE as usize, RATE);
        let out = run(&params(UpmixMethod::Psd), L::S7_2, &l, &r);
        let db = tail_db(ch(&out, L::S7_2, Channel::LFE)) - (-6.02);
        assert!((db + 6.02).abs() < 0.3, "at cutoff {db:.2}");
        assert_eq!(ch(&out, L::S7_2, Channel::LFE), ch(&out, L::S7_2, Channel::LFE2));
    }

    /// The PSD surrounds start exactly `rear_delay_ms` late.
    #[test]
    fn rear_delay_is_sample_exact() {
        for ms in [0.0, 12.0, 20.0] {
            let p = UpmixParams { rear_delay_ms: ms, ..params(UpmixMethod::Psd) };
            let n = 4096;
            let mut l = vec![0.0f32; n];
            l[100] = 1.0;
            let r = vec![0.0f32; n];
            let out = run(&p, L::S5_1, &l, &r);
            let rl = ch(&out, L::S5_1, Channel::RL);
            let first = rl.iter().position(|v| *v != 0.0).unwrap();
            assert_eq!(first, 100 + (ms * 48.0) as usize, "{ms} ms");
        }
    }

    #[test]
    fn copy_and_simple_send_left_and_right_back() {
        let (l, _) = sine(1000.0, 0.5, RATE as usize, RATE);
        let (r, _) = sine(2000.0, 0.5, RATE as usize, RATE);
        for m in [UpmixMethod::Copy, UpmixMethod::Simple] {
            let p = UpmixParams { surround_db: -6.0, ..params(m) };
            let out = run(&p, L::S7_1, &l, &r);
            let rl = ch(&out, L::S7_1, Channel::RL);
            // After the glide: exactly L at −6 dB; the sides get the same.
            let g = db_to_lin(-6.0);
            assert!(rl[RATE as usize / 2..].iter().zip(&l[RATE as usize / 2..]).all(|(a, b)| (a - g * b).abs() < 1e-6));
            assert_eq!(rl, ch(&out, L::S7_1, Channel::SL));
            assert_eq!(peak(ch(&out, L::S7_1, Channel::FC)) == 0.0, m == UpmixMethod::Copy);
        }
    }

    #[test]
    fn layouts_without_centre_or_lfe_get_only_what_they_have() {
        let (l, r) = sine(1000.0, 0.5, RATE as usize, RATE);
        let out = run(&params(UpmixMethod::Simple), L::Quad, &l, &r);
        assert_eq!(out.len(), 4);
        assert!(tail_db(ch(&out, L::Quad, Channel::RL)) > -10.0);
        let out = run(&params(UpmixMethod::Psd), L::Mono, &l, &r);
        assert_eq!(out[0], l.iter().zip(&r).map(|(a, b)| 0.5 * (a + b)).collect::<Vec<_>>());
    }

    /// Without a reset the levels glide in and land exactly on the target
    /// (once stalled at 0.99997: the last steps were below f32 resolution).
    #[test]
    fn glide_lands_exactly_on_the_target() {
        for rate in [44_100, 48_000, 192_000] {
            let mut u = Upmixer::new(rate);
            u.set_params(&UpmixParams { method: UpmixMethod::Copy, surround_db: 0.0, ..UpmixParams::default() });
            let l = vec![0.25f32; rate as usize / 2];
            let mut out = vec![vec![0.0f32; l.len()]; 6];
            for _ in 0..2 {
                out.iter_mut().for_each(|c| c.fill(0.0));
                let mut refs: Vec<&mut [f32]> = out.iter_mut().map(|c| c.as_mut_slice()).collect();
                u.process(&l, &l, L::S5_1, &mut refs);
            }
            assert_eq!(u.cur, u.target, "{rate} Hz");
            assert_eq!(*out[4].last().unwrap(), 0.25);
        }
    }

    /// Switching the method on a running signal glides (no click).
    #[test]
    fn switching_methods_glides() {
        let n = 256 * 180;
        let (l, _) = sine(200.0, 0.5, n, RATE);
        let (r, _) = sine(300.0, 0.5, n, RATE);
        let mut u = Upmixer::new(RATE);
        let mut out: Vec<Vec<f32>> = vec![vec![0.0; n]; 6];
        let mut i = 0;
        let mut k = 0;
        while i < n {
            let m = [UpmixMethod::Off, UpmixMethod::Psd, UpmixMethod::Simple, UpmixMethod::Copy][k / 20 % 4];
            u.set_params(&params(m));
            let mut refs: Vec<&mut [f32]> = out.iter_mut().map(|c| &mut c[i..i + 256]).collect();
            u.process(&l[i..i + 256], &r[i..i + 256], L::S5_1, &mut refs);
            i += 256;
            k += 1;
        }
        // A 300 Hz sine at 0.5 moves at most 0.02 per sample; a jump would be far more.
        for (c, v) in out.iter().enumerate() {
            assert!(max_step(v) < 0.03, "channel {c}: {}", max_step(v));
        }
    }

    #[test]
    fn silence_stays_silent_and_nothing_goes_non_finite() {
        let z = vec![0.0f32; 4800];
        for m in [UpmixMethod::Copy, UpmixMethod::Simple, UpmixMethod::Psd] {
            let out = run(&params(m), L::S7_2, &z, &z);
            assert!(out.iter().all(|c| peak(c) == 0.0));
        }
        let wild = UpmixParams {
            method: UpmixMethod::Psd,
            center_db: 12.0,
            lfe_cutoff_hz: 0.0,
            fc_cutoff_hz: 1e9,
            rear_delay_ms: 1e6,
            ..UpmixParams::default()
        };
        let (l, r) = sine(5000.0, 1.0, 9600, RATE);
        let out = run(&wild, L::S7_2, &l, &r);
        assert!(out.iter().flatten().all(|v| v.is_finite()));
        let mut u = Upmixer::new(MAX_RATE);
        u.set_params(&wild);
        assert_eq!(u.rear_delay(), DELAY_CAP - 1);
    }
}
