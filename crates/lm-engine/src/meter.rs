//! Peak/RMS accumulation for the meters.
//!
//! The mixer's RT thread feeds one [`MeterAccum`] per strip and bus (and the
//! DYN panel's taps); peak and sum-of-squares go into atomics, and the 30 Hz
//! engine timer drains them all into one batched frame.

use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};


const SILENT_DB: f32 = -90.0;

/// Lock-free accumulator shared between the process callback and the drain timer.
#[derive(Default)]
pub struct MeterAccum {
    /// Bit-cast f32 peak per channel (reset to 0.0 on drain).
    peak: [AtomicU32; 2],
    /// Sum of squares per channel, f64 bits (f64 loses no precision at meter timescales).
    sum_sq: [AtomicU64; 2],
    samples: [AtomicU64; 2],
}

impl MeterAccum {
    pub(crate) fn accumulate(&self, ch: usize, peak: f32, sum_sq: f64, n: u64) {
        // CAS-max on the peak.
        let _ = self.peak[ch].fetch_update(Ordering::Relaxed, Ordering::Relaxed, |cur| {
            (peak > f32::from_bits(cur)).then(|| peak.to_bits())
        });
        let _ = self.sum_sq[ch].fetch_update(Ordering::Relaxed, Ordering::Relaxed, |cur| {
            Some((f64::from_bits(cur) + sum_sq).to_bits())
        });
        self.samples[ch].fetch_add(n, Ordering::Relaxed);
    }

    /// Read-and-reset; returns [peak_l, peak_r, rms_l, rms_r] in dBFS.
    pub fn drain(&self) -> [f32; 4] {
        let mut out = [SILENT_DB; 4];
        for ch in 0..2 {
            let peak = f32::from_bits(self.peak[ch].swap(0, Ordering::Relaxed));
            let sum_sq = f64::from_bits(self.sum_sq[ch].swap(0, Ordering::Relaxed));
            let n = self.samples[ch].swap(0, Ordering::Relaxed);
            out[ch] = amp_to_db(peak);
            out[2 + ch] = if n > 0 { amp_to_db((sum_sq / n as f64).sqrt() as f32) } else { SILENT_DB };
        }
        out
    }
}

fn amp_to_db(a: f32) -> f32 {
    if a <= 1e-4_f32 {
        SILENT_DB
    } else {
        (20.0 * a.log10()).max(SILENT_DB)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Accumulate one channel's worth of samples the way the process callback
    /// does, so the tests exercise the real arithmetic.
    fn feed(accum: &MeterAccum, ch: usize, samples: &[f32]) {
        let mut peak = 0f32;
        let mut sum_sq = 0f64;
        for s in samples {
            peak = peak.max(s.abs());
            sum_sq += (*s as f64) * (*s as f64);
        }
        accum.accumulate(ch, peak, sum_sq, samples.len() as u64);
    }

    fn sine(amplitude: f32, cycles: usize, per_cycle: usize) -> Vec<f32> {
        (0..cycles * per_cycle)
            .map(|i| amplitude * (2.0 * std::f32::consts::PI * i as f32 / per_cycle as f32).sin())
            .collect()
    }

    #[test]
    fn silence_reads_as_the_floor() {
        let accum = MeterAccum::default();
        assert_eq!(accum.drain(), [SILENT_DB; 4]);
    }

    #[test]
    fn full_scale_peak_is_zero_dbfs() {
        let accum = MeterAccum::default();
        feed(&accum, 0, &[1.0, -1.0, 0.5]);
        let [peak_l, _, _, _] = accum.drain();
        assert!(peak_l.abs() < 0.01, "expected ~0 dBFS, got {peak_l}");
    }

    /// A sine's RMS is its amplitude / sqrt(2) — 3.01 dB below its peak. This
    /// is the number the on-screen meter shows, so it has to be right.
    #[test]
    fn sine_rms_sits_3_db_below_peak() {
        let accum = MeterAccum::default();
        feed(&accum, 0, &sine(1.0, 100, 64));
        let [peak, _, rms, _] = accum.drain();
        assert!((peak - 0.0).abs() < 0.1, "peak {peak}");
        assert!((rms - -3.01).abs() < 0.1, "rms {rms} should be ~-3.01 dBFS");
    }

    #[test]
    fn half_amplitude_reads_6_db_down() {
        let accum = MeterAccum::default();
        feed(&accum, 0, &sine(0.5, 100, 64));
        let [peak, _, rms, _] = accum.drain();
        assert!((peak - -6.02).abs() < 0.1, "peak {peak}");
        assert!((rms - -9.03).abs() < 0.1, "rms {rms}");
    }

    #[test]
    fn channels_are_independent() {
        let accum = MeterAccum::default();
        feed(&accum, 0, &[1.0]);
        feed(&accum, 1, &[0.1]);
        let [peak_l, peak_r, ..] = accum.drain();
        assert!(peak_l.abs() < 0.01, "left {peak_l}");
        assert!((peak_r - -20.0).abs() < 0.1, "right {peak_r}");
    }

    /// The 30 Hz drain must reset, or a single transient would latch the meter
    /// at its peak forever.
    #[test]
    fn drain_resets_the_accumulator() {
        let accum = MeterAccum::default();
        feed(&accum, 0, &[1.0]);
        assert!(accum.drain()[0].abs() < 0.01);
        assert_eq!(accum.drain(), [SILENT_DB; 4], "second drain must be silent");
    }

    /// Several process callbacks land between drains; peak is a max over all
    /// of them, not just the last.
    #[test]
    fn peak_is_the_max_across_callbacks() {
        let accum = MeterAccum::default();
        feed(&accum, 0, &[0.1]);
        feed(&accum, 0, &[1.0]);
        feed(&accum, 0, &[0.1]);
        assert!(accum.drain()[0].abs() < 0.01);
    }

    /// RMS must be energy-weighted across callbacks, not an average of
    /// averages: a loud burst followed by silence is quieter overall.
    #[test]
    fn rms_accumulates_energy_across_callbacks() {
        let accum = MeterAccum::default();
        feed(&accum, 0, &vec![1.0; 100]); // full scale
        feed(&accum, 0, &vec![0.0; 300]); // then silence
        // mean square = (100 * 1.0) / 400 = 0.25 -> rms 0.5 -> -6.02 dBFS
        let rms = accum.drain()[2];
        assert!((rms - -6.02).abs() < 0.1, "rms {rms}");
    }

    #[test]
    fn very_quiet_signals_clamp_to_the_floor() {
        let accum = MeterAccum::default();
        feed(&accum, 0, &[1e-6]);
        let [peak, _, rms, _] = accum.drain();
        assert_eq!(peak, SILENT_DB);
        assert_eq!(rms, SILENT_DB);
    }
}
