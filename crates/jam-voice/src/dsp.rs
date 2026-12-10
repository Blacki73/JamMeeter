//! Building blocks of the voice changer. Mono, per sample, real-time safe:
//! every buffer is allocated in `new`, `set_*` and `process` never allocate.

use std::f32::consts::PI;

/// Q of a second-order Butterworth filter.
pub const BUTTERWORTH: f32 = std::f32::consts::FRAC_1_SQRT_2;

/// Biquad, transposed direct form II (coefficients after RBJ's cookbook).
#[derive(Clone, Copy, Debug, Default)]
pub struct Biquad {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    z1: f32,
    z2: f32,
}

impl Biquad {
    /// Passes everything unchanged.
    pub fn flat() -> Self {
        Self {
            b0: 1.0,
            ..Self::default()
        }
    }

    fn norm(b: [f32; 3], a: [f32; 3]) -> Self {
        Self {
            b0: b[0] / a[0],
            b1: b[1] / a[0],
            b2: b[2] / a[0],
            a1: a[1] / a[0],
            a2: a[2] / a[0],
            z1: 0.0,
            z2: 0.0,
        }
    }

    fn w(sr: f32, f: f32) -> (f32, f32) {
        let w = 2.0 * PI * (f / sr).clamp(1e-5, 0.49);
        (w.cos(), w.sin())
    }

    pub fn lowpass(sr: f32, f: f32, q: f32) -> Self {
        let (c, s) = Self::w(sr, f);
        let a = s / (2.0 * q);
        Self::norm(
            [(1.0 - c) / 2.0, 1.0 - c, (1.0 - c) / 2.0],
            [1.0 + a, -2.0 * c, 1.0 - a],
        )
    }

    pub fn highpass(sr: f32, f: f32, q: f32) -> Self {
        let (c, s) = Self::w(sr, f);
        let a = s / (2.0 * q);
        Self::norm(
            [(1.0 + c) / 2.0, -(1.0 + c), (1.0 + c) / 2.0],
            [1.0 + a, -2.0 * c, 1.0 - a],
        )
    }

    pub fn peak(sr: f32, f: f32, q: f32, db: f32) -> Self {
        let (c, s) = Self::w(sr, f);
        let a = s / (2.0 * q);
        let g = 10f32.powf(db / 40.0);
        Self::norm(
            [1.0 + a * g, -2.0 * c, 1.0 - a * g],
            [1.0 + a / g, -2.0 * c, 1.0 - a / g],
        )
    }

    fn shelf(sr: f32, f: f32, db: f32, high: bool) -> Self {
        let (c, s) = Self::w(sr, f);
        let g = 10f32.powf(db / 40.0);
        let a = s / 2.0 * 2f32.sqrt(); // shelf slope 1
        let r = 2.0 * g.sqrt() * a;
        let sg = if high { -1.0 } else { 1.0 };
        let b0 = g * ((g + 1.0) - sg * (g - 1.0) * c + r);
        let b1 = sg * 2.0 * g * ((g - 1.0) - sg * (g + 1.0) * c);
        let b2 = g * ((g + 1.0) - sg * (g - 1.0) * c - r);
        let a0 = (g + 1.0) + sg * (g - 1.0) * c + r;
        let a1 = -sg * 2.0 * ((g - 1.0) + sg * (g + 1.0) * c);
        let a2 = (g + 1.0) + sg * (g - 1.0) * c - r;
        Self::norm([b0, b1, b2], [a0, a1, a2])
    }

    pub fn low_shelf(sr: f32, f: f32, db: f32) -> Self {
        Self::shelf(sr, f, db, false)
    }

    pub fn high_shelf(sr: f32, f: f32, db: f32) -> Self {
        Self::shelf(sr, f, db, true)
    }

    #[inline]
    pub fn process(&mut self, x: f32) -> f32 {
        let y = self.b0 * x + self.z1;
        self.z1 = self.b1 * x - self.a1 * y + self.z2;
        self.z2 = self.b2 * x - self.a2 * y;
        y
    }

    pub fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    /// Magnitude response in dB at `f` (tests).
    pub fn response_db(&self, sr: f32, f: f32) -> f32 {
        let w = 2.0 * PI * f / sr;
        let (c1, s1, c2, s2) = (w.cos(), w.sin(), (2.0 * w).cos(), (2.0 * w).sin());
        let nr = self.b0 + self.b1 * c1 + self.b2 * c2;
        let ni = -(self.b1 * s1 + self.b2 * s2);
        let dr = 1.0 + self.a1 * c1 + self.a2 * c2;
        let di = -(self.a1 * s1 + self.a2 * s2);
        10.0 * ((nr * nr + ni * ni) / (dr * dr + di * di)).log10()
    }
}

/// Delay line with a power-of-two buffer and linear interpolation.
pub struct Delay {
    buf: Vec<f32>,
    mask: usize,
    w: usize,
}

impl Delay {
    /// Holds at least `max` samples of delay.
    pub fn new(max: usize) -> Self {
        let len = (max + 4).next_power_of_two();
        Self {
            buf: vec![0.0; len],
            mask: len - 1,
            w: 0,
        }
    }

    pub fn max(&self) -> usize {
        self.buf.len() - 4
    }

    #[inline]
    pub fn push(&mut self, x: f32) {
        self.w = (self.w + 1) & self.mask;
        self.buf[self.w] = x;
    }

    /// The sample written `d` samples ago (0 = the last one).
    #[inline]
    pub fn tap(&self, d: usize) -> f32 {
        self.buf[(self.w.wrapping_sub(d)) & self.mask]
    }

    /// Fractional delay, linear interpolation.
    #[inline]
    pub fn read(&self, d: f32) -> f32 {
        let d = d.clamp(0.0, self.max() as f32);
        let i = d as usize;
        let f = d - i as f32;
        let a = self.tap(i);
        let b = self.tap(i + 1);
        a + (b - a) * f
    }

    pub fn reset(&mut self) {
        self.buf.iter_mut().for_each(|s| *s = 0.0);
    }
}

/// Pitch shifter with two overlapping read heads on a delay line
/// (granular, Hann crossfade, 50 % overlap). Each head lives for one grain;
/// when one starts, it searches the start delay whose input lines up best
/// with the running head (normalized cross-correlation), so the two are in
/// phase while they crossfade. Without the search a sine comes out with
/// strong sidebands at the grain rate and slightly detuned, a voice sounds
/// phasey. The search is symmetric around the nominal delay, so the mean
/// delay is [`Self::latency`] for every ratio and the plugin's latency never
/// changes.
pub struct PitchShifter {
    delay: Delay,
    grain: usize,
    search: usize,
    span: usize,
    latency: f32,
    /// Per head: current delay and age in samples.
    heads: [(f32, usize); 2],
    ratio: f32,
}

impl PitchShifter {
    /// Grain 32 ms, search ±6.25 ms (a period of an 80 Hz voice), compared
    /// over 5.3 ms; scaled to the sample rate.
    pub fn new(sr: f32) -> Self {
        let k = sr / 48000.0;
        let grain = ((1536.0 * k) as usize).max(64) & !1;
        let search = (300.0 * k) as usize;
        let span = ((256.0 * k) as usize).max(16);
        // Room for the widest sweep (±1 octave: (2 − 1) × grain / 2 either side).
        let latency = (grain / 2 + search + span + 2) as f32;
        let delay = Delay::new(2 * latency as usize + 8);
        let mut ps = Self {
            delay,
            grain,
            search,
            span,
            latency,
            heads: [(latency, 0), (latency, grain / 2)],
            ratio: 1.0,
        };
        ps.reset();
        ps
    }

    /// Mean delay of the shifted signal, in samples.
    pub fn latency(&self) -> f32 {
        self.latency
    }

    /// Normalized correlation of the input `span` samples from delay `a`
    /// on with the same length from delay `b` on.
    fn similarity(&self, a: usize, b: usize) -> f32 {
        let (mut xy, mut yy) = (0.0f32, 0.0f32);
        for j in 0..self.span {
            let x = self.delay.tap(a - j);
            let y = self.delay.tap(b - j);
            xy += x * y;
            yy += y * y;
        }
        xy / yy.sqrt().max(1e-9)
    }

    fn start_head(&mut self, k: usize) {
        let sweep = (self.ratio - 1.0) * self.grain as f32;
        let nominal = self.latency + sweep / 2.0;
        let other = self.heads[1 - k].0.round() as usize;
        let lo = (nominal as usize)
            .saturating_sub(self.search)
            .max(self.span + 2);
        let hi = (nominal as usize + self.search).min(self.delay.max() - 2);
        let mut best = (f32::MIN, nominal as usize);
        // Step 2, then refine: halves the work, a period is never shorter than 2.
        for d in (lo..=hi).step_by(2) {
            let c = self.similarity(other, d);
            if c > best.0 {
                best = (c, d);
            }
        }
        for d in [best.1.saturating_sub(1), best.1 + 1] {
            if (lo..=hi).contains(&d) {
                let c = self.similarity(other, d);
                if c > best.0 {
                    best = (c, d);
                }
            }
        }
        // Keep the fraction of the running head, so they stay in phase.
        let frac = self.heads[1 - k].0 - self.heads[1 - k].0.round();
        self.heads[k] = (best.1 as f32 + frac, 0);
    }

    /// One sample, shifted by `ratio` (2.0 = an octave up, at most ±1 octave).
    /// A ratio of one is a plain delay of [`Self::latency`].
    #[inline]
    pub fn process(&mut self, x: f32, ratio: f32) -> f32 {
        self.delay.push(x);
        self.ratio = ratio.clamp(0.5, 2.0);
        if (self.ratio - 1.0).abs() < 1e-4 {
            return self.delay.read(self.latency);
        }
        let mut y = 0.0;
        for k in 0..2 {
            if self.heads[k].1 >= self.grain {
                self.start_head(k);
            }
            let (d, age) = self.heads[k];
            let p = age as f32 / self.grain as f32;
            y += (0.5 - 0.5 * (2.0 * PI * p).cos()) * self.delay.read(d);
            // Reading at rate `ratio`: the delay shrinks by (ratio − 1) per sample.
            self.heads[k] = (d - (self.ratio - 1.0), age + 1);
        }
        y
    }

    pub fn reset(&mut self) {
        self.delay.reset();
        self.heads = [(self.latency, 0), (self.latency, self.grain / 2)];
    }
}

/// Pitch of the input (monophonic voice): normalized autocorrelation on a
/// copy decimated to about 12 kHz, every `hop` samples over 21 ms. Gives
/// the estimate as it was `delay` samples ago, so it lines up with a signal
/// that is itself delayed (the pitch shifter's output).
pub struct PitchTracker {
    lp: [Biquad; 2],
    factor: usize,
    phase: usize,
    dsr: f32,
    buf: Vec<f32>,
    w: usize,
    since: usize,
    hop: usize,
    window: usize,
    lags: (usize, usize),
    /// Recent estimates (Hz, 0 = unvoiced), newest at `est_w`.
    est: [f32; 16],
    est_w: usize,
    back: usize,
}

impl PitchTracker {
    /// `delay`: samples (at `sr`) the estimate is held back.
    pub fn new(sr: f32, delay: f32) -> Self {
        let factor = ((sr / 12000.0).round() as usize).max(1);
        let dsr = sr / factor as f32;
        let window = (0.021 * dsr) as usize;
        let lags = ((dsr / 450.0) as usize, (dsr / 65.0) as usize + 1);
        let hop = ((0.005 * dsr) as usize).max(1);
        let len = (window + lags.1 + 2).next_power_of_two();
        // The estimate describes the middle of its window.
        let centre = window as f32 / 2.0 * factor as f32;
        let back = (((delay - centre) / (hop * factor) as f32).round().max(0.0) as usize).min(15);
        Self {
            lp: [Biquad::lowpass(sr, 1500.0, BUTTERWORTH); 2],
            factor,
            phase: 0,
            dsr,
            buf: vec![0.0; len],
            w: 0,
            since: 0,
            hop,
            window,
            lags,
            est: [0.0; 16],
            est_w: 0,
            back,
        }
    }

    /// Feeds one sample; returns the (held back) estimate in Hz, 0 when the
    /// signal is not a clear tone.
    #[inline]
    pub fn process(&mut self, x: f32) -> f32 {
        let y = self.lp[0].process(x);
        let y = self.lp[1].process(y);
        self.phase += 1;
        if self.phase >= self.factor {
            self.phase = 0;
            let mask = self.buf.len() - 1;
            self.w = (self.w + 1) & mask;
            self.buf[self.w] = y;
            self.since += 1;
            if self.since >= self.hop {
                self.since = 0;
                let f = self.estimate();
                self.est_w = (self.est_w + 1) & 15;
                self.est[self.est_w] = f;
            }
        }
        self.est[(self.est_w + 16 - self.back) & 15]
    }

    fn estimate(&self) -> f32 {
        let mask = self.buf.len() - 1;
        let at = |i: usize| self.buf[(self.w + self.buf.len() - i) & mask];
        let energy: f32 = (0..self.window).map(|i| at(i) * at(i)).sum();
        if energy / (self.window as f32) < 1e-6 {
            return 0.0;
        }
        let (lo, hi) = self.lags;
        let mut corr = [0.0f32; 256];
        let n = (hi - lo + 1).min(corr.len());
        for (k, c) in corr.iter_mut().enumerate().take(n) {
            let lag = lo + k;
            let (mut xy, mut yy) = (0.0f32, 0.0f32);
            for i in 0..self.window {
                let b = at(i + lag);
                xy += at(i) * b;
                yy += b * b;
            }
            *c = xy / (energy * yy).sqrt().max(1e-12);
        }
        let best = corr[..n].iter().cloned().fold(f32::MIN, f32::max);
        if best < 0.6 {
            return 0.0;
        }
        // The first lag close to the best one: no octave-down errors.
        let mut k = corr[..n]
            .iter()
            .position(|&c| c >= best - 0.05)
            .unwrap_or(0);
        // Up to the top of that peak (a low tone's peak is broad).
        while k + 1 < n && corr[k + 1] > corr[k] {
            k += 1;
        }
        let frac = if k > 0 && k + 1 < n {
            let (a, b, c) = (corr[k - 1], corr[k], corr[k + 1]);
            let d = a - 2.0 * b + c;
            if d.abs() > 1e-9 {
                (0.5 * (a - c) / d).clamp(-0.5, 0.5)
            } else {
                0.0
            }
        } else {
            0.0
        };
        self.dsr / ((lo + k) as f32 + frac)
    }

    pub fn reset(&mut self) {
        self.buf.iter_mut().for_each(|s| *s = 0.0);
        self.est = [0.0; 16];
        self.lp.iter_mut().for_each(Biquad::reset);
    }
}

/// Delay line modulated by a sine: tape wow (mix 1, no feedback), chorus
/// (long base, no feedback) or flanger (short base, feedback).
pub struct ModDelay {
    delay: Delay,
    base: f32,
    depth: f32,
    rate: f32,
    feedback: f32,
    mix: f32,
    osc: Osc,
    sr: f32,
}

impl ModDelay {
    pub fn new(sr: f32) -> Self {
        Self {
            delay: Delay::new((0.05 * sr) as usize),
            base: 1.0,
            depth: 0.0,
            rate: 0.0,
            feedback: 0.0,
            mix: 0.0,
            osc: Osc::default(),
            sr,
        }
    }

    /// Base and depth in ms, rate in Hz.
    pub fn set(&mut self, base_ms: f32, depth_ms: f32, rate: f32, feedback: f32, mix: f32) {
        let ms = 0.001 * self.sr;
        let max = self.delay.max() as f32 - 2.0;
        self.base = (base_ms * ms).clamp(1.0, max);
        self.depth = (depth_ms * ms).clamp(0.0, max - self.base);
        self.rate = rate;
        self.feedback = feedback.clamp(-0.9, 0.9);
        self.mix = mix.clamp(0.0, 1.0);
    }

    #[inline]
    pub fn process(&mut self, x: f32) -> f32 {
        let m = 0.5 + 0.5 * self.osc.next(self.sr, self.rate);
        let wet = self.delay.read(self.base + self.depth * m - 1.0);
        self.delay.push(x + wet * self.feedback);
        x * (1.0 - self.mix) + wet * self.mix
    }

    pub fn reset(&mut self) {
        self.delay.reset();
    }
}

/// Feedback comb: short resonances (a helmet, metal).
pub struct Comb {
    delay: Delay,
    d: f32,
    feedback: f32,
    damp: f32,
    lp: f32,
}

impl Comb {
    pub fn new(max: usize) -> Self {
        Self {
            delay: Delay::new(max),
            d: 1.0,
            feedback: 0.0,
            damp: 0.0,
            lp: 0.0,
        }
    }

    pub fn set(&mut self, samples: f32, feedback: f32, damp: f32) {
        self.d = samples.clamp(1.0, self.delay.max() as f32);
        self.feedback = feedback.clamp(-0.95, 0.95);
        self.damp = damp.clamp(0.0, 0.99);
    }

    #[inline]
    pub fn process(&mut self, x: f32) -> f32 {
        let back = self.delay.read(self.d - 1.0);
        self.lp = back * (1.0 - self.damp) + self.lp * self.damp;
        let y = x + self.lp * self.feedback;
        self.delay.push(y);
        y
    }

    pub fn reset(&mut self) {
        self.delay.reset();
        self.lp = 0.0;
    }
}

/// Schroeder all-pass (reverb diffusion).
struct AllPass {
    delay: Delay,
    d: usize,
}

impl AllPass {
    fn new(d: usize) -> Self {
        Self {
            delay: Delay::new(d),
            d,
        }
    }

    #[inline]
    fn process(&mut self, x: f32) -> f32 {
        let b = self.delay.tap(self.d - 1);
        let y = -x + b;
        self.delay.push(x + b * 0.5);
        y
    }

    fn reset(&mut self) {
        self.delay.reset();
    }
}

/// Small mono reverb (four combs, two all-passes, after Freeverb).
pub struct Reverb {
    combs: [Comb; 4],
    lens: [f32; 4],
    alls: [AllPass; 2],
}

impl Reverb {
    pub fn new(sr: f32) -> Self {
        let k = sr / 44100.0;
        let lens = [1116.0 * k, 1188.0 * k, 1277.0 * k, 1356.0 * k];
        let combs = lens.map(|l| Comb::new(l as usize + 2));
        let alls = [
            AllPass::new((556.0 * k) as usize + 1),
            AllPass::new((441.0 * k) as usize + 1),
        ];
        let mut r = Self { combs, lens, alls };
        r.set(0.5);
        r
    }

    /// Room size 0 … 1 (feedback of the combs).
    pub fn set(&mut self, size: f32) {
        let fb = 0.7 + 0.28 * size.clamp(0.0, 1.0);
        for (c, l) in self.combs.iter_mut().zip(self.lens) {
            c.set(l, fb, 0.3);
        }
    }

    #[inline]
    pub fn process(&mut self, x: f32) -> f32 {
        let mut y = 0.0;
        for c in &mut self.combs {
            y += c.process(x * 0.25);
        }
        for a in &mut self.alls {
            y = a.process(y);
        }
        y * 0.5
    }

    pub fn reset(&mut self) {
        self.combs.iter_mut().for_each(Comb::reset);
        self.alls.iter_mut().for_each(AllPass::reset);
    }
}

/// Echo with low-passed feedback.
pub struct Echo {
    delay: Delay,
    d: f32,
    feedback: f32,
    lp: f32,
}

impl Echo {
    pub fn new(max: usize) -> Self {
        Self {
            delay: Delay::new(max),
            d: 1.0,
            feedback: 0.0,
            lp: 0.0,
        }
    }

    pub fn set(&mut self, samples: f32, feedback: f32) {
        self.d = samples.clamp(1.0, self.delay.max() as f32);
        self.feedback = feedback.clamp(0.0, 0.9);
    }

    /// The wet signal only.
    #[inline]
    pub fn process(&mut self, x: f32) -> f32 {
        let wet = self.delay.read(self.d - 1.0);
        self.lp += (wet - self.lp) * 0.4;
        self.delay.push(x + self.lp * self.feedback);
        wet
    }

    pub fn reset(&mut self) {
        self.delay.reset();
        self.lp = 0.0;
    }
}

/// Peak envelope with separate attack and release (seconds).
#[derive(Clone, Copy)]
pub struct Envelope {
    att: f32,
    rel: f32,
    pub value: f32,
}

impl Envelope {
    pub fn new(sr: f32, attack: f32, release: f32) -> Self {
        let k = |t: f32| (-1.0 / (t * sr)).exp();
        Self {
            att: k(attack),
            rel: k(release),
            value: 0.0,
        }
    }

    #[inline]
    pub fn process(&mut self, x: f32) -> f32 {
        let a = x.abs();
        let k = if a > self.value { self.att } else { self.rel };
        self.value = a + (self.value - a) * k;
        self.value
    }
}

/// Downward compressor with makeup gain.
pub struct Compressor {
    env: Envelope,
    threshold: f32,
    ratio: f32,
    makeup: f32,
}

impl Compressor {
    pub fn new(sr: f32) -> Self {
        Self {
            env: Envelope::new(sr, 0.003, 0.12),
            threshold: 1.0,
            ratio: 1.0,
            makeup: 1.0,
        }
    }

    pub fn set(&mut self, threshold_db: f32, ratio: f32, makeup_db: f32) {
        self.threshold = db_to_gain(threshold_db);
        self.ratio = ratio.max(1.0);
        self.makeup = db_to_gain(makeup_db);
    }

    #[inline]
    pub fn process(&mut self, x: f32) -> f32 {
        let e = self.env.process(x);
        let g = if e > self.threshold {
            (self.threshold / e).powf(1.0 - 1.0 / self.ratio)
        } else {
            1.0
        };
        x * g * self.makeup
    }

    pub fn reset(&mut self) {
        self.env.value = 0.0;
    }
}

/// Soft saturation, unity gain for small signals.
#[inline]
pub fn drive(x: f32, amount: f32) -> f32 {
    if amount <= 1.0 {
        return x;
    }
    (x * amount).tanh() / amount.tanh()
}

/// Fewer bits and a lower sample rate (sample and hold).
pub struct Crusher {
    step: f32,
    hold: f32,
    phase: f32,
    held: f32,
}

impl Crusher {
    pub fn new() -> Self {
        Self {
            step: 0.0,
            hold: 1.0,
            phase: 0.0,
            held: 0.0,
        }
    }

    /// `bits` 0 = off; `rate_ratio` 1 = no rate reduction.
    pub fn set(&mut self, bits: u32, rate_ratio: f32) {
        self.step = if bits == 0 {
            0.0
        } else {
            2.0 / (1u32 << bits.min(24)) as f32
        };
        self.hold = rate_ratio.clamp(0.01, 1.0);
    }

    #[inline]
    pub fn process(&mut self, x: f32) -> f32 {
        self.phase += self.hold;
        if self.phase >= 1.0 {
            self.phase -= 1.0;
            self.held = if self.step > 0.0 {
                (x / self.step).round() * self.step
            } else {
                x
            };
        }
        if self.hold >= 1.0 {
            return if self.step > 0.0 {
                (x / self.step).round() * self.step
            } else {
                x
            };
        }
        self.held
    }

    pub fn reset(&mut self) {
        self.phase = 0.0;
        self.held = 0.0;
    }
}

impl Default for Crusher {
    fn default() -> Self {
        Self::new()
    }
}

/// Sine oscillator.
#[derive(Clone, Copy, Default)]
pub struct Osc {
    phase: f32,
}

impl Osc {
    #[inline]
    pub fn next(&mut self, sr: f32, f: f32) -> f32 {
        self.phase = (self.phase + f / sr).fract();
        (2.0 * PI * self.phase).sin()
    }
}

/// White noise, −1 … 1 (xorshift32).
pub struct Noise(u32);

impl Noise {
    pub fn new(seed: u32) -> Self {
        Self(seed.max(1))
    }

    #[inline]
    pub fn sample(&mut self) -> f32 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.0 = x;
        (x as f32 / u32::MAX as f32) * 2.0 - 1.0
    }
}

pub fn db_to_gain(db: f32) -> f32 {
    10f32.powf(db / 20.0)
}

pub fn semitones(st: f32) -> f32 {
    2f32.powf(st / 12.0)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub const SR: f32 = 48000.0;

    pub fn sine(f: f32, amp: f32, n: usize) -> Vec<f32> {
        (0..n)
            .map(|i| amp * (2.0 * PI * f * i as f32 / SR).sin())
            .collect()
    }

    pub fn rms(x: &[f32]) -> f32 {
        (x.iter().map(|s| s * s).sum::<f32>() / x.len() as f32).sqrt()
    }

    /// Perceived pitch (60 Hz … 1 kHz): normalized autocorrelation per
    /// 2048-sample frame, the first lag within 3 % of the best one (no octave
    /// errors on a sine), median over the frames. A spectral peak is the wrong
    /// measure for a granular shifter: its crossfades put sidebands at the
    /// grain rate around the tone, which can outweigh the tone itself.
    pub fn pitch(x: &[f32]) -> f32 {
        const N: usize = 2048;
        let (lo, hi) = ((SR / 1000.0) as usize, (SR / 60.0) as usize);
        let mut found = Vec::new();
        let mut start = 0;
        while start + N + hi < x.len() {
            let f = &x[start..start + N + hi];
            let corr: Vec<f32> = (lo..=hi)
                .map(|lag| {
                    let (mut xy, mut xx, mut yy) = (0.0f32, 0.0f32, 0.0f32);
                    for i in 0..N {
                        xy += f[i] * f[i + lag];
                        xx += f[i] * f[i];
                        yy += f[i + lag] * f[i + lag];
                    }
                    xy / (xx * yy).sqrt().max(1e-12)
                })
                .collect();
            let best = corr.iter().cloned().fold(f32::MIN, f32::max);
            let k = corr.iter().position(|&c| c >= best - 0.03).unwrap();
            // Parabolic interpolation around the chosen lag.
            let frac = if k > 0 && k + 1 < corr.len() {
                let (a, b, c) = (corr[k - 1], corr[k], corr[k + 1]);
                let d = a - 2.0 * b + c;
                if d.abs() > 1e-9 {
                    0.5 * (a - c) / d
                } else {
                    0.0
                }
            } else {
                0.0
            };
            found.push(SR / ((lo + k) as f32 + frac));
            start += N;
        }
        found.sort_by(f32::total_cmp);
        found[found.len() / 2]
    }

    #[test]
    fn filters_have_their_textbook_responses() {
        let lp = Biquad::lowpass(SR, 1000.0, BUTTERWORTH);
        assert!(lp.response_db(SR, 100.0).abs() < 0.1);
        assert!((lp.response_db(SR, 1000.0) + 3.01).abs() < 0.1);
        assert!(lp.response_db(SR, 8000.0) < -30.0);
        let hp = Biquad::highpass(SR, 400.0, BUTTERWORTH);
        assert!(hp.response_db(SR, 100.0) < -20.0 && hp.response_db(SR, 4000.0).abs() < 0.1);
        let pk = Biquad::peak(SR, 2000.0, 1.0, 6.0);
        assert!(
            (pk.response_db(SR, 2000.0) - 6.0).abs() < 0.05 && pk.response_db(SR, 50.0).abs() < 0.1
        );
        let ls = Biquad::low_shelf(SR, 150.0, 4.0);
        assert!(
            (ls.response_db(SR, 20.0) - 4.0).abs() < 0.3 && ls.response_db(SR, 5000.0).abs() < 0.1
        );
        let hs = Biquad::high_shelf(SR, 3000.0, 3.0);
        assert!(
            (hs.response_db(SR, 15000.0) - 3.0).abs() < 0.3
                && hs.response_db(SR, 100.0).abs() < 0.1
        );
    }

    #[test]
    fn the_pitch_shifter_moves_a_tone_and_keeps_its_latency() {
        for st in [8.0, -4.0, -12.0, 5.0] {
            let mut ps = PitchShifter::new(SR);
            let input = sine(220.0, 0.5, 48000);
            let out: Vec<f32> = input
                .iter()
                .map(|&x| ps.process(x, semitones(st)))
                .collect();
            let f = pitch(&out[9600..]);
            let want = 220.0 * semitones(st);
            assert!(
                (f - want).abs() < want * 0.01,
                "{st} st: {f} Hz, want {want}"
            );
            let level = rms(&out[9600..]) / rms(&input[9600..]);
            assert!((0.7..1.2).contains(&level), "{st} st: level {level}");
        }
        // Ratio one: a clean delay of exactly the latency.
        let mut ps = PitchShifter::new(SR);
        let mut out = Vec::new();
        for i in 0..3000 {
            out.push(ps.process(if i == 0 { 1.0 } else { 0.0 }, 1.0));
        }
        let at = out.iter().position(|&s| s > 0.5).unwrap();
        assert_eq!(at as f32, ps.latency());
        assert!(
            ps.latency() / SR < 0.03,
            "latency {} ms",
            ps.latency() / SR * 1000.0
        );
    }

    /// A voice-like tone (150 Hz, falling harmonics): the pitch moves, the
    /// level stays, no clicks (no sample-to-sample jump beyond the input's).
    #[test]
    fn the_pitch_shifter_handles_a_harmonic_tone() {
        let input: Vec<f32> = (0..48000)
            .map(|i| {
                (1..12)
                    .map(|h| 0.3 / h as f32 * (2.0 * PI * 150.0 * h as f32 * i as f32 / SR).sin())
                    .sum()
            })
            .collect();
        let max_step_in = input
            .windows(2)
            .map(|w| (w[1] - w[0]).abs())
            .fold(0.0, f32::max);
        for st in [7.0f32, -7.0, 12.0, -12.0] {
            let mut ps = PitchShifter::new(SR);
            let out: Vec<f32> = input
                .iter()
                .map(|&x| ps.process(x, semitones(st)))
                .collect();
            let f = pitch(&out[9600..]);
            let want = 150.0 * semitones(st);
            assert!(
                (f - want).abs() < want * 0.01,
                "{st} st: {f} Hz, want {want}"
            );
            let level = rms(&out[9600..]) / rms(&input[9600..]);
            assert!((0.75..1.25).contains(&level), "{st} st: level {level}");
            let max_step = out
                .windows(2)
                .map(|w| (w[1] - w[0]).abs())
                .fold(0.0, f32::max);
            assert!(
                max_step < 2.5 * max_step_in * semitones(st).max(1.0),
                "{st} st: step {max_step}"
            );
        }
    }

    #[test]
    fn the_pitch_tracker_follows_a_voice_like_tone() {
        for f0 in [80.0f32, 110.0, 220.0, 400.0] {
            let mut t = PitchTracker::new(SR, 0.0);
            let mut last = 0.0;
            for i in 0..24000 {
                let x: f32 = (1..10)
                    .map(|h| 0.1 / h as f32 * (2.0 * PI * f0 * h as f32 * i as f32 / SR).sin())
                    .sum();
                last = t.process(x);
            }
            assert!((last - f0).abs() < f0 * 0.01, "{f0} Hz: {last}");
        }
        let mut t = PitchTracker::new(SR, 0.0);
        let mut noise = Noise::new(7);
        let mut voiced = 0;
        for _ in 0..24000 {
            if t.process(0.3 * noise.sample()) > 0.0 {
                voiced += 1;
            }
        }
        assert!(voiced < 2400, "noise taken as a tone {voiced} times");
        // Held back: a jump in pitch shows up `delay` samples later.
        let delay = 1326.0;
        let mut t = PitchTracker::new(SR, delay);
        let mut seen = None;
        for i in 0..24000 {
            let f0 = if i < 12000 { 110.0 } else { 220.0 };
            let x = 0.3 * (2.0 * PI * f0 * i as f32 / SR).sin();
            if t.process(x) > 165.0 && seen.is_none() {
                seen = Some(i - 12000);
            }
        }
        let seen = seen.unwrap() as f32;
        assert!(
            (seen - delay).abs() < 0.008 * SR,
            "jump after {seen} samples, want ~{delay}"
        );
    }

    #[test]
    fn the_mod_delay_wobbles_the_pitch_a_little() {
        let mut m = ModDelay::new(SR);
        m.set(4.0, 1.2, 0.6, 0.0, 1.0);
        let input = sine(440.0, 0.5, 96000);
        let out: Vec<f32> = input.iter().map(|&x| m.process(x)).collect();
        // Level kept, pitch on average unchanged.
        assert!((rms(&out[4800..]) / rms(&input[4800..]) - 1.0).abs() < 0.05);
        let f = pitch(&out[4800..]);
        assert!((f - 440.0).abs() < 440.0 * 0.01, "{f}");
    }

    #[test]
    fn crusher_and_drive_stay_in_range() {
        let mut c = Crusher::new();
        c.set(4, 0.5);
        for x in sine(440.0, 0.9, 2000) {
            let y = c.process(x);
            assert!(y.abs() <= 1.0);
            assert!(
                ((y / (2.0 / 16.0)).round() - y / (2.0 / 16.0)).abs() < 1e-4,
                "quantized: {y}"
            );
        }
        for x in [-4.0f32, -1.0, 0.0, 0.01, 1.0, 4.0] {
            assert!(drive(x, 3.0).abs() <= 1.0 / 3f32.tanh() + 1e-6);
        }
        assert!((drive(0.001, 3.0) - 0.001 * 3.0 / 3f32.tanh()).abs() < 1e-6);
    }

    #[test]
    fn reverb_and_echo_decay() {
        let mut r = Reverb::new(SR);
        r.set(1.0);
        let mut e = Echo::new(48000);
        e.set(9600.0, 0.5);
        let mut last_r = 0.0f32;
        let mut last_e = 0.0f32;
        for i in 0..(10 * 48000) {
            let x = if i == 0 { 1.0 } else { 0.0 };
            last_r = r.process(x);
            last_e = e.process(x);
            assert!(last_r.is_finite() && last_r.abs() < 1.0);
        }
        assert!(
            last_r.abs() < 1e-3 && last_e.abs() < 1e-3,
            "{last_r} {last_e}"
        );
    }
}
