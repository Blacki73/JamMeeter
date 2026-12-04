//! Fixed channel matrices between two layouts: downmix (the source has more
//! channels than the bus) and plain remapping (fewer: the source's channels
//! land on their own positions, everything else stays silent; the derived
//! centre/LFE/surrounds of an upmix come from [`crate::upmix`]).
//!
//! Coefficients after ITU-R BS.775: `L' = L + 0.707·C + 0.707·Ls`, the LFE is
//! dropped unless `lfe_to_front` (then −10 dB into both fronts). Surrounds
//! move to the equivalent position when the bus has it (rear ↔ side, so
//! 5.1 ↔ 5.1 (Side) is 1:1 and 7.1 → 5.1 folds the sides into the rears).
//! Nothing is normalised: a full-scale 5.1 can exceed 0 dBFS in stereo, the
//! bus limiter catches that.
//!
//! A mono source goes to both fronts at full level, as mono strips always
//! have; a mono bus takes `(L + R) / 2` of the stereo downmix.

use std::f32::consts::FRAC_1_SQRT_2;

use lm_protocol::{Channel, ChannelLayout, MAX_CHANNELS};

/// Centre into the fronts (−3 dB).
pub const CENTER_TO_FRONT: f32 = FRAC_1_SQRT_2;
/// A surround without its own speaker into its front (−3 dB).
pub const SURROUND_TO_FRONT: f32 = FRAC_1_SQRT_2;
/// LFE into the fronts when enabled (−10 dB).
pub const LFE_TO_FRONT: f32 = 0.316_227_77;

/// `m[out][in]`: gain from input channel `in` to output channel `out`,
/// indices as in [`ChannelLayout::positions`].
pub type Matrix = [[f32; MAX_CHANNELS]; MAX_CHANNELS];

/// Matrix from layout `from` to layout `to`.
pub fn matrix(from: ChannelLayout, to: ChannelLayout, lfe_to_front: bool) -> Matrix {
    let mut m = [[0.0; MAX_CHANNELS]; MAX_CHANNELS];
    for (i, &c) in from.positions().iter().enumerate() {
        for (target, g) in route(c, to, lfe_to_front).into_iter().flatten() {
            if let Some(o) = to.index_of(target) {
                m[o][i] += g;
            }
        }
    }
    m
}

/// Where one source channel goes in `to`: at most two (position, gain).
fn route(c: Channel, to: ChannelLayout, lfe: bool) -> [Option<(Channel, f32)>; 2] {
    use Channel::*;
    if to.index_of(c).is_some() {
        return [Some((c, 1.0)), None];
    }
    if to == ChannelLayout::Mono {
        // Via the stereo downmix, then (L + R) / 2.
        let mut out = [None, None];
        let mut sum = 0.0;
        for (ch, g) in route(c, ChannelLayout::Stereo, lfe).into_iter().flatten() {
            if matches!(ch, FL | FR) {
                sum += g * 0.5;
            }
        }
        if sum != 0.0 {
            out[0] = Some((Mono, sum));
        }
        return out;
    }
    let has = |ch: Channel| to.index_of(ch).is_some();
    let fronts = |g: f32| [Some((FL, g)), Some((FR, g))];
    match c {
        Mono => fronts(1.0),
        FC => fronts(CENTER_TO_FRONT),
        RL if has(SL) => [Some((SL, 1.0)), None],
        RR if has(SR) => [Some((SR, 1.0)), None],
        SL if has(RL) => [Some((RL, 1.0)), None],
        SR if has(RR) => [Some((RR, 1.0)), None],
        RL | SL => [Some((FL, SURROUND_TO_FRONT)), None],
        RR | SR => [Some((FR, SURROUND_TO_FRONT)), None],
        LFE2 if has(LFE) => [Some((LFE, 1.0)), None],
        LFE | LFE2 if lfe => fronts(LFE_TO_FRONT),
        // FL/FR exist in every layout but mono (handled above); LFE dropped.
        _ => [None, None],
    }
}

/// `out[o] += Σ m[o][i] · input[i]` over one block. RT-safe.
pub fn apply(m: &Matrix, input: &[&[f32]], out: &mut [&mut [f32]]) {
    for (o, dst) in out.iter_mut().enumerate().take(MAX_CHANNELS) {
        for (i, src) in input.iter().enumerate().take(MAX_CHANNELS) {
            let g = m[o][i];
            if g == 0.0 {
                continue;
            }
            for (d, s) in dst.iter_mut().zip(src.iter()) {
                *d += g * s;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ChannelLayout as L;

    /// Gain from `from`'s channel `a` to `to`'s channel `b`.
    fn gain(m: &Matrix, from: L, a: Channel, to: L, b: Channel) -> f32 {
        m[to.index_of(b).unwrap()][from.index_of(a).unwrap()]
    }

    #[test]
    fn same_layout_is_the_identity() {
        for l in L::ALL {
            let m = matrix(l, l, true);
            for (o, row) in m.iter().enumerate() {
                for (i, g) in row.iter().enumerate() {
                    let want = if o == i && i < l.channels() { 1.0 } else { 0.0 };
                    assert_eq!(*g, want, "{l:?} [{o}][{i}]");
                }
            }
        }
    }

    /// ITU-R BS.775: L' = L + 0.707 C + 0.707 Ls, LFE dropped.
    #[test]
    fn five_one_to_stereo_follows_bs775() {
        use Channel::*;
        let m = matrix(L::S5_1, L::Stereo, false);
        let row = |out: Channel| -> Vec<f32> { L::S5_1.positions().iter().map(|c| gain(&m, L::S5_1, *c, L::Stereo, out)).collect() };
        let h = FRAC_1_SQRT_2;
        //            FL   FR   FC LFE   RL   RR
        assert_eq!(row(FL), [1.0, 0.0, h, 0.0, h, 0.0]);
        assert_eq!(row(FR), [0.0, 1.0, h, 0.0, 0.0, h]);
        // The same for the side variant and with the LFE folded in at −10 dB.
        let s = matrix(L::S5_1Side, L::Stereo, true);
        assert_eq!(gain(&s, L::S5_1Side, SL, L::Stereo, FL), h);
        assert!((gain(&s, L::S5_1Side, LFE, L::Stereo, FR) - 10f32.powf(-0.5)).abs() < 1e-6);
    }

    #[test]
    fn surrounds_move_to_the_equivalent_position() {
        use Channel::*;
        let m = matrix(L::S5_1, L::S5_1Side, false);
        assert_eq!(gain(&m, L::S5_1, RL, L::S5_1Side, SL), 1.0);
        assert_eq!(gain(&m, L::S5_1, RR, L::S5_1Side, SR), 1.0);
        // 7.1 → 5.1: sides into the rears; 7.2 → 7.1: LFE2 into the LFE.
        let m = matrix(L::S7_1, L::S5_1, false);
        assert_eq!(gain(&m, L::S7_1, SL, L::S5_1, RL), 1.0);
        assert_eq!(gain(&m, L::S7_1, RL, L::S5_1, RL), 1.0);
        let m = matrix(L::S7_2, L::S7_1, false);
        assert_eq!(gain(&m, L::S7_2, LFE2, L::S7_1, LFE), 1.0);
        // 5.1 → 4.0: centre into the fronts, rears stay.
        let m = matrix(L::S5_1, L::Quad, false);
        assert_eq!(gain(&m, L::S5_1, FC, L::Quad, FL), FRAC_1_SQRT_2);
        assert_eq!(gain(&m, L::S5_1, RL, L::Quad, RL), 1.0);
    }

    /// Fewer channels than the bus: only the own positions (upmix "off").
    #[test]
    fn stereo_into_surround_stays_on_the_fronts() {
        let m = matrix(L::Stereo, L::S7_1, false);
        assert_eq!(m[0][0], 1.0);
        assert_eq!(m[1][1], 1.0);
        let total: f32 = m.iter().flatten().sum();
        assert_eq!(total, 2.0);
    }

    #[test]
    fn mono_goes_to_both_fronts_and_a_mono_bus_takes_the_average() {
        use Channel::*;
        let m = matrix(L::Mono, L::S5_1, false);
        assert_eq!(gain(&m, L::Mono, Mono, L::S5_1, FL), 1.0);
        assert_eq!(gain(&m, L::Mono, Mono, L::S5_1, FR), 1.0);
        assert_eq!(gain(&m, L::Mono, Mono, L::S5_1, FC), 0.0);
        let m = matrix(L::Stereo, L::Mono, false);
        assert_eq!(m[0][..2], [0.5, 0.5]);
        // Mono → stereo → mono keeps the level.
        let m = matrix(L::S5_1, L::Mono, false);
        assert!((gain(&m, L::S5_1, FC, L::Mono, Mono) - FRAC_1_SQRT_2).abs() < 1e-6);
        assert!((gain(&m, L::S5_1, RL, L::Mono, Mono) - 0.5 * FRAC_1_SQRT_2).abs() < 1e-6);
        assert_eq!(gain(&m, L::S5_1, LFE, L::Mono, Mono), 0.0);
    }

    #[test]
    fn apply_adds_the_weighted_inputs() {
        let m = matrix(L::S5_1, L::Stereo, false);
        let ins: Vec<Vec<f32>> = (0..6).map(|c| vec![(c + 1) as f32; 4]).collect();
        let refs: Vec<&[f32]> = ins.iter().map(|v| v.as_slice()).collect();
        let (mut l, mut r) = (vec![10.0f32; 4], vec![0.0f32; 4]);
        apply(&m, &refs, &mut [&mut l, &mut r]);
        let h = FRAC_1_SQRT_2;
        // FL=1, FC=3, RL=5 → 10 + 1 + 3h + 5h (added, not replaced)
        assert!((l[0] - (11.0 + 8.0 * h)).abs() < 1e-5, "{}", l[0]);
        assert!((r[3] - (2.0 + 3.0 * h + 6.0 * h)).abs() < 1e-5, "{}", r[3]);
    }
}
