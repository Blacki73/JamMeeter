//! Built-in effects of the JAMMeeter mixer: gate, compressor, EQ (15 bands
//! + preamp) and the bus limiter. Plain Rust, no plugins, no PipeWire, so the
//! mixer is fully usable without any LV2 plugin installed.
//!
//! Every effect follows the same scheme:
//! - `new(rate)` allocates everything it will ever need (also for 192 kHz);
//! - `set_params(&…)` only recomputes coefficients (no allocation), so the
//!   RT thread may call it when the engine published new values;
//! - `process(l, r)` works in place on one stereo block, RT-safe;
//!   `process_multi(&mut [..])` on any number of channels up to
//!   [`MAX_CHANNELS`] (surround), linked: one detector over all channels,
//!   so the image never wanders. `process(l, r)` is `process_multi([l, r])`;
//! - `set_rate(rate)` follows a graph rate change, `reset()` clears state.
//!
//! Switching an effect off does not cut it out abruptly: it glides to neutral
//! and only then stops processing, so toggling never clicks.
//!
//! The static curves the GUI draws come from here too ([`comp::transfer`],
//! [`gate::transfer`], [`eq::response_db`]), so what is drawn is what is heard.

pub mod comp;
pub mod downmix;
pub mod duck;
pub mod eq;
pub mod gate;
pub mod limiter;
pub mod upmix;

pub use comp::Compressor;
pub use duck::Ducker;
pub use eq::Equalizer;
pub use gate::Gate;
pub use limiter::Limiter;
pub use lm_protocol::MAX_CHANNELS;
pub use upmix::Upmixer;

/// Highest sample rate the preallocated buffers are sized for.
pub const MAX_RATE: u32 = 192_000;

/// dB → linear amplitude.
#[inline]
pub fn db_to_lin(db: f32) -> f32 {
    10f32.powf(db / 20.0)
}

/// Linear amplitude → dB; silence maps to −200 dB instead of −∞.
#[inline]
pub fn lin_to_db(lin: f32) -> f32 {
    if lin <= 1e-10 {
        -200.0
    } else {
        20.0 * lin.log10()
    }
}

/// One-pole smoothing coefficient: the remaining distance shrinks to 1/e
/// after `ms` milliseconds. `ms ≤ 0` means "jump immediately".
#[inline]
pub fn time_coef(ms: f32, rate: f32) -> f32 {
    if ms <= 0.0 || rate <= 0.0 {
        0.0
    } else {
        (-1.0 / (ms * 0.001 * rate)).exp()
    }
}

/// Values this small are flushed to zero in feedback state; denormals would
/// otherwise slow the RT thread down on silence.
#[inline]
pub(crate) fn flush(x: f32) -> f32 {
    if x.abs() < 1e-20 {
        0.0
    } else {
        x
    }
}

/// Frames in a block: the shortest channel (all are the same length in practice).
#[inline]
pub(crate) fn frames(ch: &[&mut [f32]]) -> usize {
    ch.iter().map(|c| c.len()).min().unwrap_or(0)
}

/// Largest magnitude over all channels at frame `i`.
#[inline]
pub(crate) fn peak_at(ch: &[&mut [f32]], i: usize) -> f32 {
    ch.iter().fold(0.0f32, |m, c| m.max(c[i].abs()))
}

/// Multiply frame `i` of every channel by `g`.
#[inline]
pub(crate) fn scale_at(ch: &mut [&mut [f32]], i: usize, g: f32) {
    for c in ch.iter_mut() {
        c[i] *= g;
    }
}

#[cfg(test)]
pub(crate) mod testutil {
    pub const RATE: u32 = 48_000;

    /// Stereo sine, both channels identical.
    pub fn sine(freq: f32, amp: f32, n: usize, rate: u32) -> (Vec<f32>, Vec<f32>) {
        let v: Vec<f32> = (0..n)
            .map(|i| amp * (2.0 * std::f32::consts::PI * freq * i as f32 / rate as f32).sin())
            .collect();
        (v.clone(), v)
    }

    pub fn peak(v: &[f32]) -> f32 {
        v.iter().fold(0.0f32, |m, x| m.max(x.abs()))
    }

    pub fn peak_db(v: &[f32]) -> f32 {
        super::lin_to_db(peak(v))
    }

    /// Run `f` over `l`/`r` in blocks of `block` samples (like the RT thread).
    pub fn blocks(l: &mut [f32], r: &mut [f32], block: usize, mut f: impl FnMut(&mut [f32], &mut [f32])) {
        let mut i = 0;
        while i < l.len() {
            let n = block.min(l.len() - i);
            f(&mut l[i..i + n], &mut r[i..i + n]);
            i += n;
        }
    }

    /// Largest sample-to-sample step, as a fraction of `amp` (click detector).
    pub fn max_step(v: &[f32]) -> f32 {
        v.windows(2).fold(0.0f32, |m, w| m.max((w[1] - w[0]).abs()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn db_conversions_round_trip() {
        for db in [-90.0, -24.0, -6.02, 0.0, 6.0, 12.0] {
            assert!((lin_to_db(db_to_lin(db)) - db).abs() < 1e-3);
        }
        assert_eq!(lin_to_db(0.0), -200.0);
    }

    #[test]
    fn time_coef_reaches_one_over_e_after_the_time() {
        let c = time_coef(10.0, 48_000.0);
        let mut x = 1.0f32;
        for _ in 0..480 {
            x *= c;
        }
        assert!((x - (-1.0f32).exp()).abs() < 1e-3);
        assert_eq!(time_coef(0.0, 48_000.0), 0.0);
    }
}

/// The effects on more than two channels: linked detection, the same curve
/// on every channel, and extra silent channels never change the stereo pair.
#[cfg(test)]
mod multichannel {
    use super::testutil::*;
    use super::*;
    use lm_protocol::{CompParams, EqBand, EqParams, GateParams, LimiterParams};

    /// Run `f` over `chans` in blocks of 256.
    fn blocks_n(chans: &mut [Vec<f32>], mut f: impl FnMut(&mut [&mut [f32]])) {
        let n = chans[0].len();
        let mut i = 0;
        while i < n {
            let k = 256.min(n - i);
            let mut refs: Vec<&mut [f32]> = chans.iter_mut().map(|c| &mut c[i..i + k]).collect();
            f(&mut refs);
            i += k;
        }
    }

    fn eight(signal: &[f32], loud: usize) -> Vec<Vec<f32>> {
        (0..8).map(|c| if c == loud { signal.to_vec() } else { signal.iter().map(|v| v * 0.01).collect() }).collect()
    }

    /// A loud surround channel opens the gate and drives the compressor for
    /// all channels alike: the quiet ones keep their 40 dB distance.
    #[test]
    fn dynamics_are_linked_over_all_channels() {
        let (s, _) = sine(1000.0, 0.5, RATE as usize, RATE);
        let mut gate = Gate::new(RATE);
        gate.set_params(&GateParams { enabled: true, threshold_db: -20.0, ..Default::default() });
        let mut ch = eight(&s, 6);
        blocks_n(&mut ch, |c| gate.process_multi(c));
        // −46 dBFS on channel 0 stays as it is: the loud RL holds the gate open.
        assert!((peak_db(&ch[0][24_000..]) - (-46.02)).abs() < 0.1);

        let mut comp = Compressor::new(RATE);
        comp.set_params(&CompParams { enabled: true, threshold_db: -20.0, ratio: 4.0, makeup_db: 0.0, ..Default::default() });
        let mut ch = eight(&s, 6);
        blocks_n(&mut ch, |c| comp.process_multi(c));
        let loud = peak_db(&ch[6][24_000..]);
        assert!(loud < -15.0, "loud channel compressed: {loud:.2}");
        assert!((peak_db(&ch[0][24_000..]) - (loud - 40.0)).abs() < 0.1);
    }

    #[test]
    fn eq_applies_the_same_curve_to_every_channel() {
        let mut eq = Equalizer::new(RATE);
        let mut p = EqParams { enabled: true, ..EqParams::default() };
        p.bands[5] = EqBand { gain_db: 6.0, freq_hz: 1000.0, ..p.bands[5] };
        eq.set_params(&p);
        let (s, _) = sine(1000.0, 0.25, RATE as usize, RATE);
        let mut ch: Vec<Vec<f32>> = vec![s.clone(); MAX_CHANNELS];
        blocks_n(&mut ch, |c| eq.process_multi(c));
        let want = peak_db(&s) + 6.0;
        for (i, c) in ch.iter().enumerate() {
            assert!((peak_db(&c[24_000..]) - want).abs() < 0.2, "channel {i}");
            assert_eq!(c, &ch[0]);
        }
    }

    #[test]
    fn limiter_holds_the_ceiling_on_every_channel() {
        let mut lim = Limiter::new(RATE);
        lim.set_params(&LimiterParams { enabled: true, threshold_db: -6.0, release_ms: 50.0 });
        let mut ch: Vec<Vec<f32>> =
            (0..MAX_CHANNELS).map(|c| sine(200.0 + 100.0 * c as f32, 2.0, RATE as usize, RATE).0).collect();
        blocks_n(&mut ch, |c| lim.process_multi(c));
        let ceil = db_to_lin(-6.0);
        assert!(ch.iter().all(|c| peak(c) <= ceil + 1e-6));
    }

    /// `process(l, r)` == `process_multi([l, r, silence…])` for every effect.
    #[test]
    fn silent_extra_channels_do_not_change_the_stereo_pair() {
        let (l, _) = sine(700.0, 0.6, RATE as usize, RATE);
        let (r, _) = sine(1300.0, 0.3, RATE as usize, RATE);
        let run = |extra: usize| {
            let (mut g, mut c, mut e, mut li) = (Gate::new(RATE), Compressor::new(RATE), Equalizer::new(RATE), Limiter::new(RATE));
            g.set_params(&GateParams { enabled: true, threshold_db: -30.0, ..Default::default() });
            c.set_params(&CompParams { enabled: true, threshold_db: -20.0, ratio: 3.0, ..Default::default() });
            let mut p = EqParams { enabled: true, ..EqParams::default() };
            p.bands[2].gain_db = -4.0;
            e.set_params(&p);
            li.set_params(&LimiterParams { enabled: true, threshold_db: -8.0, release_ms: 50.0 });
            let mut ch = vec![l.clone(), r.clone()];
            ch.extend(std::iter::repeat_n(vec![0.0f32; l.len()], extra));
            blocks_n(&mut ch, |x| {
                g.process_multi(x);
                c.process_multi(x);
                e.process_multi(x);
                li.process_multi(x);
            });
            assert!(ch[2..].iter().all(|c| peak(c) == 0.0));
            ch.truncate(2);
            ch
        };
        assert_eq!(run(0), run(6));
    }
}

/// Rough CPU cost of one full strip (gate → comp → 15-band EQ) plus one bus
/// limiter. `cargo test -p lm-dsp --release -- --ignored --nocapture cost`
#[cfg(test)]
mod cost {
    use super::*;
    use lm_protocol::{CompParams, EqParams, GateParams, LimiterParams};

    #[test]
    #[ignore = "timing, run by hand in release mode"]
    fn cost_of_one_strip_and_one_bus() {
        let rate = 48_000;
        let (mut gate, mut comp, mut eq, mut lim) =
            (Gate::new(rate), Compressor::new(rate), Equalizer::new(rate), Limiter::new(rate));
        gate.set_params(&GateParams { enabled: true, ..Default::default() });
        comp.set_params(&CompParams { enabled: true, ..Default::default() });
        let mut p = EqParams { enabled: true, ..Default::default() };
        for (i, b) in p.bands.iter_mut().enumerate() {
            b.gain_db = if i % 2 == 0 { 3.0 } else { -3.0 };
        }
        eq.set_params(&p);
        lim.set_params(&LimiterParams::default());
        let (mut l, mut r) = testutil::sine(440.0, 0.5, rate as usize * 10, rate);
        let t = std::time::Instant::now();
        testutil::blocks(&mut l, &mut r, 256, |a, b| {
            gate.process(a, b);
            comp.process(a, b);
            eq.process(a, b);
            lim.process(a, b);
        });
        let s = t.elapsed().as_secs_f64();
        println!("10 s audio in {:.1} ms → {:.2} % of one core", s * 1000.0, s / 10.0 * 100.0);

        // The same in 7.1, plus a 7.1 bus upmixing a stereo pre-sum (PSD).
        let mut ch: Vec<Vec<f32>> = vec![testutil::sine(440.0, 0.5, rate as usize * 10, rate).0; 8];
        let mut bus: Vec<Vec<f32>> = vec![vec![0.0; rate as usize * 10]; 8];
        let mut up = Upmixer::new(rate);
        up.set_params(&lm_protocol::UpmixParams { method: lm_protocol::UpmixMethod::Psd, ..Default::default() });
        let t = std::time::Instant::now();
        let n = ch[0].len();
        let mut i = 0;
        while i < n {
            let k = 256.min(n - i);
            let mut refs: Vec<&mut [f32]> = ch.iter_mut().map(|c| &mut c[i..i + k]).collect();
            gate.process_multi(&mut refs);
            comp.process_multi(&mut refs);
            eq.process_multi(&mut refs);
            let mut out: Vec<&mut [f32]> = bus.iter_mut().map(|c| &mut c[i..i + k]).collect();
            up.process(&refs[0][..], &refs[1][..], lm_protocol::ChannelLayout::S7_1, &mut out);
            lim.process_multi(&mut out);
            i += k;
        }
        let s = t.elapsed().as_secs_f64();
        println!("7.1: 10 s audio in {:.1} ms → {:.2} % of one core", s * 1000.0, s / 10.0 * 100.0);
    }
}
