//! Spectrum analysis for the EQ panel: Hann-windowed FFT of the analyzer
//! tap, reduced to [`SPECTRUM_POINTS`] log-spaced points in dBFS. Runs on the
//! engine thread (not RT), ~30 times per second for one strip.

use lm_protocol::{spectrum_freq, SPECTRUM_POINTS};

/// FFT size: 4096 samples ≈ 85 ms at 48 kHz, 11.7 Hz per bin.
pub const FFT_SIZE: usize = 4096;
/// Floor for silence, dBFS.
pub const FLOOR_DB: f32 = -120.0;

/// Reusable buffers so the 30 Hz tick does not allocate.
pub struct Analyzer {
    window: Vec<f32>,
    re: Vec<f32>,
    im: Vec<f32>,
    mag: Vec<f32>,
}

impl Default for Analyzer {
    fn default() -> Self {
        let window = (0..FFT_SIZE)
            .map(|i| 0.5 - 0.5 * (2.0 * std::f32::consts::PI * i as f32 / FFT_SIZE as f32).cos())
            .collect();
        Self { window, re: vec![0.0; FFT_SIZE], im: vec![0.0; FFT_SIZE], mag: vec![0.0; FFT_SIZE / 2 + 1] }
    }
}

impl Analyzer {
    /// Spectrum of the last [`FFT_SIZE`] samples at `rate` Hz.
    pub fn spectrum(&mut self, samples: &[f32], rate: u32) -> Vec<f32> {
        let n = FFT_SIZE;
        let tail = &samples[samples.len().saturating_sub(n)..];
        self.re.fill(0.0);
        self.im.fill(0.0);
        let off = n - tail.len();
        for (i, &x) in tail.iter().enumerate() {
            self.re[off + i] = x * self.window[off + i];
        }
        fft(&mut self.re, &mut self.im);
        // Hann coherent gain 0.5, one-sided ×2: a sine of amplitude A peaks at A.
        let scale = 2.0 / (n as f32 * 0.5);
        for k in 0..self.mag.len() {
            self.mag[k] = (self.re[k] * self.re[k] + self.im[k] * self.im[k]).sqrt() * scale;
        }
        let bin_hz = rate.max(1) as f32 / n as f32;
        let last = self.mag.len() - 1;
        (0..SPECTRUM_POINTS)
            .map(|i| {
                let f = spectrum_freq(i);
                // Band of this point: halfway (geometrically) to its neighbours.
                let step = spectrum_freq(1) / spectrum_freq(0);
                let (lo, hi) = (f / step.sqrt(), f * step.sqrt());
                let (k0, k1) = ((lo / bin_hz).ceil() as usize, (hi / bin_hz).floor() as usize);
                let m = if k0 <= k1 && k0 <= last {
                    self.mag[k0..=k1.min(last)].iter().copied().fold(0.0, f32::max)
                } else {
                    // Fewer bins than points (low end): interpolate.
                    let x = f / bin_hz;
                    let k = (x.floor() as usize).min(last);
                    let t = x - k as f32;
                    self.mag[k] * (1.0 - t) + self.mag[(k + 1).min(last)] * t
                };
                if m > 0.0 { (20.0 * m.log10()).max(FLOOR_DB) } else { FLOOR_DB }
            })
            .collect()
    }
}

/// In-place iterative radix-2 FFT (`re.len()` a power of two).
pub fn fft(re: &mut [f32], im: &mut [f32]) {
    let n = re.len();
    debug_assert!(n.is_power_of_two() && im.len() == n);
    let mut j = 0;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j |= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut len = 2;
    while len <= n {
        let ang = -2.0 * std::f64::consts::PI / len as f64;
        let (wr, wi) = (ang.cos() as f32, ang.sin() as f32);
        for start in (0..n).step_by(len) {
            let (mut cr, mut ci) = (1.0f32, 0.0f32);
            for k in 0..len / 2 {
                let (a, b) = (start + k, start + k + len / 2);
                let tr = re[b] * cr - im[b] * ci;
                let ti = re[b] * ci + im[b] * cr;
                re[b] = re[a] - tr;
                im[b] = im[a] - ti;
                re[a] += tr;
                im[a] += ti;
                let nr = cr * wr - ci * wi;
                ci = cr * wi + ci * wr;
                cr = nr;
            }
        }
        len <<= 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sine(freq: f32, amp: f32, rate: u32) -> Vec<f32> {
        (0..FFT_SIZE).map(|i| amp * (2.0 * std::f32::consts::PI * freq * i as f32 / rate as f32).sin()).collect()
    }

    fn point_near(f: f32) -> usize {
        (0..SPECTRUM_POINTS).min_by(|&a, &b| (spectrum_freq(a) / f).ln().abs().total_cmp(&(spectrum_freq(b) / f).ln().abs())).unwrap()
    }

    #[test]
    fn fft_of_an_impulse_is_flat() {
        let mut re = vec![0.0; 16];
        let mut im = vec![0.0; 16];
        re[0] = 1.0;
        fft(&mut re, &mut im);
        assert!(re.iter().all(|&x| (x - 1.0).abs() < 1e-6) && im.iter().all(|&x| x.abs() < 1e-6));
    }

    #[test]
    fn a_half_scale_sine_reads_minus_six_dbfs_at_its_frequency() {
        let mut a = Analyzer::default();
        let s = a.spectrum(&sine(1000.0, 0.5, 48_000), 48_000);
        let peak = s[point_near(1000.0)];
        // −6.02 dB, minus at most the Hann scalloping loss (1.42 dB).
        assert!((-7.5..=-5.9).contains(&peak), "peak {peak}");
        assert!(s[point_near(100.0)] < -60.0, "far away: {}", s[point_near(100.0)]);
        assert!(s[point_near(10_000.0)] < -60.0);
    }

    #[test]
    fn low_frequencies_are_resolved_and_silence_hits_the_floor() {
        let mut a = Analyzer::default();
        let s = a.spectrum(&sine(50.0, 1.0, 48_000), 48_000);
        let i = point_near(50.0);
        assert!(s[i] > -4.0, "50 Hz {}", s[i]);
        assert!(s[i] > s[point_near(500.0)] + 40.0);
        let silent = a.spectrum(&[0.0; FFT_SIZE], 48_000);
        assert!(silent.iter().all(|&x| x == FLOOR_DB));
    }
}
