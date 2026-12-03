//! Built-in effects of the LinuxMeeter mixer: gate, compressor, EQ (15 bands
//! + preamp) and the bus limiter. Plain Rust, no plugins, no PipeWire, so the
//! mixer is fully usable without any LV2 plugin installed.
//!
//! Every effect follows the same scheme:
//! - `new(rate)` allocates everything it will ever need (also for 192 kHz);
//! - `set_params(&…)` only recomputes coefficients (no allocation), so the
//!   RT thread may call it when the engine published new values;
//! - `process(l, r)` works in place on one stereo block, RT-safe;
//! - `set_rate(rate)` follows a graph rate change, `reset()` clears state.
//!
//! Switching an effect off does not cut it out abruptly: it glides to neutral
//! and only then stops processing, so toggling never clicks.
//!
//! The static curves the GUI draws come from here too ([`comp::transfer`],
//! [`gate::transfer`], [`eq::response_db`]), so what is drawn is what is heard.

pub mod comp;
pub mod eq;
pub mod gate;
pub mod limiter;

pub use comp::Compressor;
pub use eq::Equalizer;
pub use gate::Gate;
pub use limiter::Limiter;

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
    }
}
