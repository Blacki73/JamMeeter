//! Peak/RMS accumulation for the meters.
//!
//! The mixer's RT thread feeds one [`MeterAccum`] per strip and bus (and the
//! DYN panel's taps); peak and sum-of-squares go into atomics, and the 30 Hz
//! engine timer drains them all into one batched frame.

use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};

use lm_protocol::MAX_CHANNELS;


const SILENT_DB: f32 = -90.0;

/// Lock-free accumulator shared between the process callback and the drain timer.
#[derive(Default)]
pub struct MeterAccum {
    /// Bit-cast f32 peak per channel (reset to 0.0 on drain).
    peak: [AtomicU32; MAX_CHANNELS],
    /// Sum of squares per channel, f64 bits (f64 loses no precision at meter timescales).
    sum_sq: [AtomicU64; MAX_CHANNELS],
    samples: [AtomicU64; MAX_CHANNELS],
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
        let [l, r] = [0, 1].map(|ch| self.drain_channel(ch));
        [l[0], r[0], l[1], r[1]]
    }

    /// Read-and-reset of a strip or bus with `channels` channels: the first
    /// two as in [`Self::drain`] (mono: its one channel on both sides), the
    /// rest as `[peak, rms]` each.
    pub fn drain_layout(&self, channels: usize) -> ([f32; 4], Vec<[f32; 2]>) {
        if channels <= 1 {
            let m = self.drain_channel(0);
            self.drain_channel(1);
            return ([m[0], m[0], m[1], m[1]], Vec::new());
        }
        let main = self.drain();
        let extra = (2..channels.min(MAX_CHANNELS)).map(|ch| self.drain_channel(ch)).collect();
        (main, extra)
    }

    fn drain_channel(&self, ch: usize) -> [f32; 2] {
        let peak = f32::from_bits(self.peak[ch].swap(0, Ordering::Relaxed));
        let sum_sq = f64::from_bits(self.sum_sq[ch].swap(0, Ordering::Relaxed));
        let n = self.samples[ch].swap(0, Ordering::Relaxed);
        [amp_to_db(peak), if n > 0 { amp_to_db((sum_sq / n as f64).sqrt() as f32) } else { SILENT_DB }]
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

    #[test]
    fn surround_channels_drain_separately_and_mono_shows_on_both_sides() {
        let accum = MeterAccum::default();
        feed(&accum, 0, &[1.0]);
        feed(&accum, 1, &[0.5]);
        feed(&accum, 5, &[0.1]);
        let (main, extra) = accum.drain_layout(6);
        assert!(main[0].abs() < 0.01 && (main[1] + 6.02).abs() < 0.1);
        assert_eq!(extra.len(), 4);
        assert_eq!(extra[0], [SILENT_DB, SILENT_DB]);
        assert!((extra[3][0] + 20.0).abs() < 0.1, "RR {:?}", extra[3]);
        assert_eq!(accum.drain_layout(6).1, vec![[SILENT_DB; 2]; 4], "drained");

        feed(&accum, 0, &[0.5]);
        let (main, extra) = accum.drain_layout(1);
        assert_eq!(main[0], main[1]);
        assert!(extra.is_empty());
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
