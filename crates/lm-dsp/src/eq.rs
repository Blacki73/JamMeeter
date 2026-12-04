//! Parametric EQ: up to [`EQ_BAND_COUNT`] bands (low shelf, peak, high shelf)
//! plus a preamp.
//!
//! Each band is a linear trapezoidal state-variable filter (Andrew Simper,
//! "Solving the continuous SVF equations using trapezoidal integration",
//! 2013). Its magnitude response equals the RBJ cookbook biquad of the same
//! shape ([`response_db`], what the EQ window draws), but unlike a biquad it
//! stays well-behaved while coefficients move. Changes glide over
//! [`GLIDE_MS`], so dragging a band never clicks.

use lm_protocol::{EqBand, EqBandKind, EqParams, EQ_BAND_COUNT, EQ_PREAMP_MAX_DB, EQ_PREAMP_MIN_DB};

use crate::{db_to_lin, flush, frames, MAX_CHANNELS};

/// Coefficient glide after a change (and when switching on/off).
pub const GLIDE_MS: f32 = 5.0;

// ---- curve for the GUI (RBJ cookbook) -------------------------------------

/// Magnitude (dB) of one band at `freq` for sample rate `rate`.
pub fn band_response_db(band: &EqBand, freq: f32, rate: f32) -> f32 {
    let a = 10f32.powf(band.gain_db / 40.0);
    let w0 = 2.0 * std::f32::consts::PI * band.freq_hz.min(rate / 2.0 - 1.0) / rate;
    let (sin, cos) = w0.sin_cos();
    let alpha = sin / (2.0 * band.q.max(0.1));
    let sq_a = a.sqrt();
    let (b0, b1, b2, a0, a1, a2) = match band.kind {
        EqBandKind::Peak => (1.0 + alpha * a, -2.0 * cos, 1.0 - alpha * a, 1.0 + alpha / a, -2.0 * cos, 1.0 - alpha / a),
        EqBandKind::LowShelf => (
            a * (a + 1.0 - (a - 1.0) * cos + 2.0 * sq_a * alpha),
            2.0 * a * (a - 1.0 - (a + 1.0) * cos),
            a * (a + 1.0 - (a - 1.0) * cos - 2.0 * sq_a * alpha),
            a + 1.0 + (a - 1.0) * cos + 2.0 * sq_a * alpha,
            -2.0 * (a - 1.0 + (a + 1.0) * cos),
            a + 1.0 + (a - 1.0) * cos - 2.0 * sq_a * alpha,
        ),
        EqBandKind::HighShelf => (
            a * (a + 1.0 + (a - 1.0) * cos + 2.0 * sq_a * alpha),
            -2.0 * a * (a - 1.0 + (a + 1.0) * cos),
            a * (a + 1.0 + (a - 1.0) * cos - 2.0 * sq_a * alpha),
            a + 1.0 - (a - 1.0) * cos + 2.0 * sq_a * alpha,
            2.0 * (a - 1.0 - (a + 1.0) * cos),
            a + 1.0 - (a - 1.0) * cos - 2.0 * sq_a * alpha,
        ),
    };
    let w = 2.0 * std::f32::consts::PI * freq / rate;
    let (sw, cw) = w.sin_cos();
    let (s2w, c2w) = (2.0 * w).sin_cos();
    let nr = b0 + b1 * cw + b2 * c2w;
    let ni = -(b1 * sw + b2 * s2w);
    let dr = a0 + a1 * cw + a2 * c2w;
    let di = -(a1 * sw + a2 * s2w);
    let mag = ((nr * nr + ni * ni) / (dr * dr + di * di)).sqrt();
    20.0 * mag.max(1e-6).log10()
}

/// Summed magnitude (dB) of all bands at `freq` (without preamp).
pub fn response_db(bands: &[EqBand], freq: f32, rate: f32) -> f32 {
    bands.iter().map(|b| band_response_db(b, freq, rate)).sum()
}

// ---- the filter ------------------------------------------------------------

/// SVF coefficients of one band: `g`, `k` (filter) and the output mix.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Coef {
    g: f32,
    k: f32,
    m0: f32,
    m1: f32,
    m2: f32,
}

impl Coef {
    fn new(band: &EqBand, gain_db: f32, rate: f32) -> Self {
        let f = band.freq_hz.clamp(10.0, 0.45 * rate);
        let w = (std::f32::consts::PI * f / rate).tan();
        let q = band.q.max(0.1);
        let a = 10f32.powf(gain_db / 40.0);
        match band.kind {
            EqBandKind::Peak => {
                let k = 1.0 / (q * a);
                Coef { g: w, k, m0: 1.0, m1: k * (a * a - 1.0), m2: 0.0 }
            }
            EqBandKind::LowShelf => {
                let k = 1.0 / q;
                Coef { g: w / a.sqrt(), k, m0: 1.0, m1: k * (a - 1.0), m2: a * a - 1.0 }
            }
            EqBandKind::HighShelf => {
                let k = 1.0 / q;
                Coef { g: w * a.sqrt(), k, m0: a * a, m1: k * (1.0 - a) * a, m2: 1.0 - a * a }
            }
        }
    }

    /// Output equals input whatever the state (gain 0 dB).
    fn is_identity(&self) -> bool {
        self.m0 == 1.0 && self.m1 == 0.0 && self.m2 == 0.0
    }

    fn lerp(&self, to: &Coef, t: f32) -> Coef {
        let l = |a: f32, b: f32| a + (b - a) * t;
        Coef { g: l(self.g, to.g), k: l(self.k, to.k), m0: l(self.m0, to.m0), m1: l(self.m1, to.m1), m2: l(self.m2, to.m2) }
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct Svf {
    ic1: f32,
    ic2: f32,
}

impl Svf {
    #[inline]
    fn tick(&mut self, v0: f32, a1: f32, a2: f32, a3: f32, c: &Coef) -> f32 {
        let v3 = v0 - self.ic2;
        let v1 = a1 * self.ic1 + a2 * v3;
        let v2 = self.ic2 + a2 * self.ic1 + a3 * v3;
        self.ic1 = 2.0 * v1 - self.ic1;
        self.ic2 = 2.0 * v2 - self.ic2;
        c.m0 * v0 + c.m1 * v1 + c.m2 * v2
    }

    fn flush(&mut self) {
        self.ic1 = flush(self.ic1);
        self.ic2 = flush(self.ic2);
    }
}

#[derive(Debug, Clone, Copy)]
struct Band {
    from: Coef,
    to: Coef,
    cur: Coef,
    a: (f32, f32, f32),
    /// Filter state per channel.
    state: [Svf; MAX_CHANNELS],
}

impl Band {
    fn flat() -> Self {
        let c = Coef { g: 0.1, k: 1.0, m0: 1.0, m1: 0.0, m2: 0.0 };
        let mut b = Band { from: c, to: c, cur: c, a: (0.0, 0.0, 0.0), state: [Svf::default(); MAX_CHANNELS] };
        b.derive();
        b
    }

    fn derive(&mut self) {
        let Coef { g, k, .. } = self.cur;
        let a1 = 1.0 / (1.0 + g * (g + k));
        let a2 = g * a1;
        self.a = (a1, a2, g * a2);
    }
}

pub struct Equalizer {
    rate: f32,
    /// Copy of the params without the Vec (set_params must not allocate).
    enabled: bool,
    preamp_db: f32,
    settings: [Option<EqBand>; EQ_BAND_COUNT],
    bands: [Band; EQ_BAND_COUNT],
    used: usize,
    pre_from: f32,
    pre_to: f32,
    pre: f32,
    glide_len: u32,
    glide_left: u32,
    /// Processing at all (false = switched off and settled).
    active: bool,
}

impl Equalizer {
    pub fn new(rate: u32) -> Self {
        let mut e = Self {
            rate: rate as f32,
            enabled: false,
            preamp_db: 0.0,
            settings: [None; EQ_BAND_COUNT],
            bands: [Band::flat(); EQ_BAND_COUNT],
            used: 0,
            pre_from: 1.0,
            pre_to: 1.0,
            pre: 1.0,
            glide_len: 1,
            glide_left: 0,
            active: false,
        };
        e.update(false);
        e
    }

    /// New values; the audible change glides over [`GLIDE_MS`]. Bands beyond
    /// [`EQ_BAND_COUNT`] are ignored. Does not allocate.
    pub fn set_params(&mut self, p: &EqParams) {
        self.set_bands(p.enabled, p.preamp_db, &p.bands);
    }

    /// Like [`Equalizer::set_params`] from plain values (the RT side keeps
    /// the bands in a fixed array, not in an `EqParams` with its `Vec`).
    pub fn set_bands(&mut self, enabled: bool, preamp_db: f32, bands: &[EqBand]) {
        self.enabled = enabled;
        self.preamp_db = preamp_db;
        for (i, slot) in self.settings.iter_mut().enumerate() {
            *slot = bands.get(i).copied();
        }
        if enabled && !self.active {
            // Coming out of bypass: start from flat with fresh state.
            for b in &mut self.bands {
                b.state = [Svf::default(); MAX_CHANNELS];
                b.cur = Coef { m0: 1.0, m1: 0.0, m2: 0.0, ..b.cur };
            }
            self.pre = 1.0;
            self.active = true;
        }
        self.update(true);
    }

    pub fn set_rate(&mut self, rate: u32) {
        self.rate = rate as f32;
        self.reset();
    }

    /// Clear the filter state and jump to the current values (no glide).
    pub fn reset(&mut self) {
        for b in &mut self.bands {
            b.state = [Svf::default(); MAX_CHANNELS];
        }
        self.update(false);
    }

    /// Targets from the params; `glide` = move there over GLIDE_MS.
    fn update(&mut self, glide: bool) {
        let on = self.enabled;
        self.used = self.settings.iter().rposition(Option::is_some).map_or(0, |i| i + 1);
        for (i, b) in self.bands.iter_mut().enumerate() {
            let target = match &self.settings[i] {
                Some(band) => Coef::new(band, if on { band.gain_db } else { 0.0 }, self.rate),
                None => Coef { m0: 1.0, m1: 0.0, m2: 0.0, ..b.cur },
            };
            if b.cur.is_identity() && !target.is_identity() {
                // A flat band's state was not kept up to date.
                b.state = [Svf::default(); MAX_CHANNELS];
                b.cur = Coef { m0: 1.0, m1: 0.0, m2: 0.0, ..target };
            }
            b.from = b.cur;
            b.to = target;
            if !glide {
                b.cur = target;
                b.from = target;
            }
            b.derive();
        }
        let pre = if on { db_to_lin(self.preamp_db.clamp(EQ_PREAMP_MIN_DB, EQ_PREAMP_MAX_DB)) } else { 1.0 };
        self.pre_from = self.pre;
        self.pre_to = pre;
        if !glide {
            self.pre = pre;
            self.pre_from = pre;
        }
        self.glide_len = ((GLIDE_MS * 0.001 * self.rate) as u32).max(1);
        self.glide_left = if glide { self.glide_len } else { 0 };
        if !glide {
            self.active = on;
        }
    }

    /// In place on one stereo block. RT-safe.
    pub fn process(&mut self, l: &mut [f32], r: &mut [f32]) {
        self.process_multi(&mut [l, r]);
    }

    /// In place on one block of up to [`MAX_CHANNELS`] channels (more are
    /// left untouched), the same curve on every channel. RT-safe.
    pub fn process_multi(&mut self, ch: &mut [&mut [f32]]) {
        if !self.active {
            return;
        }
        let used = self.used;
        let nch = ch.len().min(MAX_CHANNELS);
        for i in 0..frames(ch) {
            if self.glide_left > 0 {
                self.glide_left -= 1;
                let t = 1.0 - self.glide_left as f32 / self.glide_len as f32;
                for b in &mut self.bands[..used] {
                    if b.from != b.to {
                        b.cur = b.from.lerp(&b.to, t);
                        b.derive();
                    }
                }
                self.pre = self.pre_from + (self.pre_to - self.pre_from) * t;
                if self.glide_left == 0 {
                    for b in &mut self.bands[..used] {
                        b.cur = b.to;
                        b.from = b.to;
                        b.derive();
                    }
                    self.pre = self.pre_to;
                    if !self.enabled {
                        self.active = false;
                    }
                }
            }
            let mut v = [0.0f32; MAX_CHANNELS];
            for (v, x) in v.iter_mut().zip(ch.iter()) {
                *v = x[i] * self.pre;
            }
            for b in &mut self.bands[..used] {
                if b.cur.is_identity() {
                    continue;
                }
                let (a1, a2, a3) = b.a;
                for (v, s) in v[..nch].iter_mut().zip(b.state.iter_mut()) {
                    *v = s.tick(*v, a1, a2, a3, &b.cur);
                }
            }
            for (x, v) in ch.iter_mut().zip(v) {
                x[i] = v;
            }
        }
        for b in &mut self.bands[..used] {
            for s in &mut b.state[..nch] {
                s.flush();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::*;

    fn flat() -> EqParams {
        EqParams { enabled: true, ..EqParams::default() }
    }

    fn with_band(i: usize, band: EqBand) -> EqParams {
        let mut p = flat();
        p.bands[i] = band;
        p
    }

    /// Gain (dB) a steady sine at `freq` gets through the EQ: RMS ratio over
    /// the last 100 ms (whole periods for every test frequency). Sample peaks
    /// would be off by up to 1.25 dB at 8 kHz (6 samples per period).
    fn measure(eq: &mut Equalizer, freq: f32) -> f32 {
        let (mut l, mut r) = sine(freq, 0.25, RATE as usize / 2, RATE);
        let input = l.clone();
        blocks(&mut l, &mut r, 256, |a, b| eq.process(a, b));
        let rms = |v: &[f32]| (v.iter().map(|x| x * x).sum::<f32>() / v.len() as f32).sqrt();
        let w = l.len() - 4800..;
        crate::lin_to_db(rms(&l[w.clone()]) / rms(&input[w]))
    }

    #[test]
    fn a_peak_band_adds_its_gain_at_its_frequency() {
        let mut eq = Equalizer::new(RATE);
        eq.set_params(&with_band(1, EqBand { kind: EqBandKind::Peak, freq_hz: 1000.0, gain_db: 6.0, q: 1.0 }));
        assert!((measure(&mut eq, 1000.0) - 6.0).abs() < 0.2);
        assert!(measure(&mut eq, 100.0).abs() < 0.5, "far away: almost unchanged");
    }

    /// The filter must sound like the curve the EQ window draws (RBJ), for
    /// every band shape, boost and cut, wide and narrow.
    #[test]
    fn measured_response_matches_the_drawn_curve() {
        let shapes = [
            EqBand { kind: EqBandKind::Peak, freq_hz: 1000.0, gain_db: 9.0, q: 2.0 },
            EqBand { kind: EqBandKind::Peak, freq_hz: 300.0, gain_db: -12.0, q: 0.5 },
            EqBand { kind: EqBandKind::LowShelf, freq_hz: 200.0, gain_db: 6.0, q: 0.7 },
            EqBand { kind: EqBandKind::LowShelf, freq_hz: 500.0, gain_db: -8.0, q: 1.0 },
            EqBand { kind: EqBandKind::HighShelf, freq_hz: 4000.0, gain_db: 6.0, q: 0.7 },
            EqBand { kind: EqBandKind::HighShelf, freq_hz: 8000.0, gain_db: -10.0, q: 1.2 },
        ];
        for band in shapes {
            let mut eq = Equalizer::new(RATE);
            eq.set_params(&with_band(0, band));
            for f in [60.0, 200.0, 700.0, 1000.0, 3000.0, 8000.0, 15000.0] {
                let got = measure(&mut eq, f);
                let want = band_response_db(&band, f, RATE as f32);
                assert!((got - want).abs() < 0.3, "{band:?} @ {f} Hz: measured {got:.2}, curve {want:.2}");
            }
        }
    }

    #[test]
    fn preamp_moves_everything() {
        let mut eq = Equalizer::new(RATE);
        eq.set_params(&EqParams { preamp_db: -6.0, ..flat() });
        assert!((measure(&mut eq, 1000.0) - -6.0).abs() < 0.05);
    }

    #[test]
    fn switched_off_is_bit_exact_bypass() {
        let mut eq = Equalizer::new(RATE);
        let p = with_band(1, EqBand { kind: EqBandKind::Peak, freq_hz: 1000.0, gain_db: 12.0, q: 1.0 });
        eq.set_params(&EqParams { enabled: false, ..p });
        let (mut l, mut r) = sine(1000.0, 0.25, 4800, RATE);
        let orig = l.clone();
        eq.process(&mut l, &mut r);
        assert_eq!(l, orig);
    }

    #[test]
    fn changes_and_switching_glide_without_clicks() {
        let band = |g| EqBand { kind: EqBandKind::Peak, freq_hz: 1000.0, gain_db: g, q: 1.0 };
        let mut eq = Equalizer::new(RATE);
        eq.set_params(&with_band(1, band(0.0)));
        let (mut l, mut r) = sine(1000.0, 0.25, RATE as usize, RATE);
        let quarter = RATE as usize / 4;
        let mut i = 0;
        blocks(&mut l, &mut r, 256, |a, b| {
            match i {
                n if n == quarter / 256 => eq.set_params(&with_band(1, band(12.0))),
                n if n == 2 * quarter / 256 => eq.set_params(&EqParams { enabled: false, ..with_band(1, band(12.0)) }),
                n if n == 3 * quarter / 256 => eq.set_params(&with_band(1, band(-12.0))),
                _ => {}
            }
            i += 1;
            eq.process(a, b)
        });
        // A 1 kHz sine at +12 dB (amplitude 1.0) steps up to 0.131 per sample.
        assert!(max_step(&l) < 0.15, "largest step {:.3}", max_step(&l));
        assert!(l.iter().all(|x| x.is_finite()));
    }

    #[test]
    fn silence_stays_silence_and_state_flushes() {
        let mut eq = Equalizer::new(RATE);
        eq.set_params(&with_band(0, EqBand { kind: EqBandKind::LowShelf, freq_hz: 100.0, gain_db: 12.0, q: 0.7 }));
        let (mut l, mut r) = sine(50.0, 0.5, 4800, RATE);
        eq.process(&mut l, &mut r);
        let mut z = vec![0.0; RATE as usize * 2];
        let mut z2 = z.clone();
        blocks(&mut z, &mut z2, 256, |a, b| eq.process(a, b));
        assert!(z[z.len() - 256..].iter().all(|x| *x == 0.0), "decays to exact zero, no denormals");
    }

    #[test]
    fn the_gui_curve_sums_the_bands() {
        let a = EqBand { kind: EqBandKind::Peak, freq_hz: 1000.0, gain_db: 6.0, q: 1.0 };
        let b = EqBand { kind: EqBandKind::Peak, freq_hz: 1000.0, gain_db: 3.0, q: 1.0 };
        let sum = response_db(&[a, b], 1000.0, 48_000.0);
        assert!((sum - 9.0).abs() < 0.01);
    }
}
