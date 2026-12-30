//! Built-in effects in the mixer (`lm_dsp`): how their parameters cross from
//! the engine thread to the RT thread, and the per-strip/per-bus RT state.
//!
//! Parameters travel through a [`ParamBank`]: a fixed array of f32 atomics plus a
//! generation counter. The engine writes every value and then bumps the
//! generation. The RT side reloads when the generation moved; a read that
//! overlaps a write may mix old and new values for one cycle and is redone on
//! the next. No locks, no allocation, no `unsafe`.

use std::sync::atomic::{AtomicU32, Ordering};

use std::sync::atomic::AtomicU64;

use lm_dsp::{Compressor, Ducker, Equalizer, Gate, Limiter, Upmixer};
use lm_protocol::{
    CompParams, DuckParams, EqBand, EqBandKind, EqParams, GateParams, LimiterParams, UpmixMethod, UpmixParams,
    EQ_BAND_COUNT,
};

/// Values of one effect as f32 bits plus a generation counter.
pub struct ParamBank<const N: usize> {
    values: [AtomicU32; N],
    gen: AtomicU32,
}

impl<const N: usize> Default for ParamBank<N> {
    fn default() -> Self {
        Self { values: std::array::from_fn(|_| AtomicU32::new(0)), gen: AtomicU32::new(0) }
    }
}

impl<const N: usize> ParamBank<N> {
    /// Engine side: publish a full set of values.
    pub fn publish(&self, v: &[f32; N]) {
        for (slot, x) in self.values.iter().zip(v) {
            slot.store(x.to_bits(), Ordering::Relaxed);
        }
        self.gen.fetch_add(1, Ordering::Release);
    }

    /// RT side: the values, if they changed since generation `seen`. Nothing
    /// has been published while the generation is still 0.
    pub fn fetch(&self, seen: &mut u32) -> Option<[f32; N]> {
        let gen = self.gen.load(Ordering::Acquire);
        if gen == *seen {
            return None;
        }
        let v = std::array::from_fn(|i| f32::from_bits(self.values[i].load(Ordering::Relaxed)));
        // A write that started meanwhile is picked up next cycle.
        if self.gen.load(Ordering::Acquire) == gen {
            *seen = gen;
        }
        Some(v)
    }
}

pub const GATE_N: usize = 6;
pub const COMP_N: usize = 6;
pub const LIMITER_N: usize = 3;
pub const DUCK_N: usize = 5;
pub const UPMIX_N: usize = 8;
/// enabled, preamp, then (kind, freq, gain, q) per band.
pub const EQ_N: usize = 2 + 4 * EQ_BAND_COUNT;

fn flag(b: bool) -> f32 {
    if b { 1.0 } else { 0.0 }
}

pub fn encode_gate(g: &GateParams) -> [f32; GATE_N] {
    [flag(g.enabled), g.threshold_db, g.attack_ms, g.release_ms, g.hold_ms, g.range_db]
}

fn decode_gate(v: &[f32; GATE_N]) -> GateParams {
    GateParams { enabled: v[0] != 0.0, threshold_db: v[1], attack_ms: v[2], release_ms: v[3], hold_ms: v[4], range_db: v[5] }
}

pub fn encode_comp(c: &CompParams) -> [f32; COMP_N] {
    [flag(c.enabled), c.threshold_db, c.ratio, c.attack_ms, c.release_ms, c.makeup_db]
}

fn decode_comp(v: &[f32; COMP_N]) -> CompParams {
    CompParams { enabled: v[0] != 0.0, threshold_db: v[1], ratio: v[2], attack_ms: v[3], release_ms: v[4], makeup_db: v[5] }
}

pub fn encode_duck(d: &DuckParams) -> [f32; DUCK_N] {
    [flag(d.enabled), d.threshold_db, d.depth_db, d.attack_ms, d.release_ms]
}

fn decode_duck(v: &[f32; DUCK_N]) -> DuckParams {
    DuckParams { enabled: v[0] != 0.0, threshold_db: v[1], depth_db: v[2], attack_ms: v[3], release_ms: v[4], targets: Vec::new() }
}

pub fn encode_limiter(l: &LimiterParams) -> [f32; LIMITER_N] {
    [flag(l.enabled), l.threshold_db, l.release_ms]
}

fn decode_limiter(v: &[f32; LIMITER_N]) -> LimiterParams {
    LimiterParams { enabled: v[0] != 0.0, threshold_db: v[1], release_ms: v[2] }
}

pub fn encode_upmix(u: &UpmixParams) -> [f32; UPMIX_N] {
    let method = match u.method {
        UpmixMethod::Off => 0.0,
        UpmixMethod::Copy => 1.0,
        UpmixMethod::Simple => 2.0,
        UpmixMethod::Psd => 3.0,
    };
    [method, u.center_db, u.surround_db, u.lfe_db, u.lfe_cutoff_hz, u.fc_cutoff_hz, u.rear_delay_ms, flag(u.downmix_lfe)]
}

fn decode_upmix(v: &[f32; UPMIX_N]) -> UpmixParams {
    let method = match v[0] as u32 {
        1 => UpmixMethod::Copy,
        2 => UpmixMethod::Simple,
        3 => UpmixMethod::Psd,
        _ => UpmixMethod::Off,
    };
    UpmixParams {
        method,
        center_db: v[1],
        surround_db: v[2],
        lfe_db: v[3],
        lfe_cutoff_hz: v[4],
        fc_cutoff_hz: v[5],
        rear_delay_ms: v[6],
        downmix_lfe: v[7] != 0.0,
    }
}

fn kind_code(k: EqBandKind) -> f32 {
    match k {
        EqBandKind::Peak => 0.0,
        EqBandKind::LowShelf => 1.0,
        EqBandKind::HighShelf => 2.0,
    }
}

fn kind_of(x: f32) -> EqBandKind {
    match x as u32 {
        1 => EqBandKind::LowShelf,
        2 => EqBandKind::HighShelf,
        _ => EqBandKind::Peak,
    }
}

/// Bands missing from `e` (older profiles) are sent flat.
pub fn encode_eq(e: &EqParams) -> [f32; EQ_N] {
    let mut v = [0.0; EQ_N];
    v[0] = flag(e.enabled);
    v[1] = e.preamp_db;
    for i in 0..EQ_BAND_COUNT {
        let b = e.bands.get(i).copied().unwrap_or_else(|| EqParams::default_band(i));
        let at = 2 + 4 * i;
        v[at] = kind_code(b.kind);
        v[at + 1] = b.freq_hz;
        v[at + 2] = b.gain_db;
        v[at + 3] = b.q;
    }
    v
}

fn decode_eq_bands(v: &[f32; EQ_N]) -> [EqBand; EQ_BAND_COUNT] {
    std::array::from_fn(|i| {
        let at = 2 + 4 * i;
        EqBand { kind: kind_of(v[at]), freq_hz: v[at + 1], gain_db: v[at + 2], q: v[at + 3] }
    })
}

/// Parameter banks of one strip (written by the engine).
#[derive(Default)]
pub struct StripFxControls {
    pub gate: ParamBank<GATE_N>,
    pub comp: ParamBank<COMP_N>,
    pub eq: ParamBank<EQ_N>,
    /// Ducking (BUG-047) and the strips it lowers: bit `i` = strip index
    /// `i` of the node (at most 64 strips take part).
    pub duck: ParamBank<DUCK_N>,
    pub duck_targets: AtomicU64,
}

/// RT state of one strip's built-in chain: gate → compressor → EQ.
pub struct StripFx {
    pub gate: Gate,
    pub comp: Compressor,
    pub eq: Equalizer,
    pub duck: Ducker,
    seen: [u32; 4],
}

impl StripFx {
    pub fn new(rate: u32) -> Self {
        Self { gate: Gate::new(rate), comp: Compressor::new(rate), eq: Equalizer::new(rate), duck: Ducker::new(rate), seen: [0; 4] }
    }

    /// Take over new values the engine published. RT-safe.
    pub fn sync(&mut self, c: &StripFxControls) {
        if let Some(v) = c.gate.fetch(&mut self.seen[0]) {
            self.gate.set_params(&decode_gate(&v));
        }
        if let Some(v) = c.comp.fetch(&mut self.seen[1]) {
            self.comp.set_params(&decode_comp(&v));
        }
        if let Some(v) = c.eq.fetch(&mut self.seen[2]) {
            self.eq.set_bands(v[0] != 0.0, v[1], &decode_eq_bands(&v));
        }
        if let Some(v) = c.duck.fetch(&mut self.seen[3]) {
            self.duck.set_params(&decode_duck(&v));
        }
    }

    pub fn set_rate(&mut self, rate: u32) {
        self.gate.set_rate(rate);
        self.comp.set_rate(rate);
        self.eq.set_rate(rate);
        self.duck.set_rate(rate);
    }
}

/// RT state of one bus's limiter.
pub struct BusFx {
    pub limiter: Limiter,
    pub upmix: Upmixer,
    /// Downmix option of the bus (`UpmixParams::downmix_lfe`).
    pub lfe_to_front: bool,
    seen: [u32; 2],
}

impl BusFx {
    pub fn new(rate: u32) -> Self {
        Self { limiter: Limiter::new(rate), upmix: Upmixer::new(rate), lfe_to_front: false, seen: [0; 2] }
    }

    /// Picks up new parameters; true when the downmix option changed (the
    /// core then recomputes the bus's matrices).
    pub fn sync(&mut self, limiter: &ParamBank<LIMITER_N>, upmix: &ParamBank<UPMIX_N>) -> bool {
        if let Some(v) = limiter.fetch(&mut self.seen[0]) {
            self.limiter.set_params(&decode_limiter(&v));
        }
        if let Some(v) = upmix.fetch(&mut self.seen[1]) {
            let p = decode_upmix(&v);
            self.upmix.set_params(&p);
            if p.downmix_lfe != self.lfe_to_front {
                self.lfe_to_front = p.downmix_lfe;
                return true;
            }
        }
        false
    }

    pub fn set_rate(&mut self, rate: u32) {
        self.limiter.set_rate(rate);
        self.upmix.set_rate(rate);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bank_delivers_each_publication_once() {
        let bank = ParamBank::<3>::default();
        let mut seen = 0;
        assert_eq!(bank.fetch(&mut seen), None, "nothing published yet");
        bank.publish(&[1.0, 2.0, 3.0]);
        assert_eq!(bank.fetch(&mut seen), Some([1.0, 2.0, 3.0]));
        assert_eq!(bank.fetch(&mut seen), None);
        bank.publish(&[4.0, 5.0, 6.0]);
        assert_eq!(bank.fetch(&mut seen), Some([4.0, 5.0, 6.0]));
    }

    #[test]
    fn codecs_round_trip() {
        let g = GateParams { enabled: true, threshold_db: -33.0, attack_ms: 2.0, release_ms: 150.0, hold_ms: 80.0, range_db: -60.0 };
        assert_eq!(decode_gate(&encode_gate(&g)), g);
        let c = CompParams { enabled: true, threshold_db: -20.0, ratio: 3.5, attack_ms: 4.0, release_ms: 90.0, makeup_db: 5.0 };
        assert_eq!(decode_comp(&encode_comp(&c)), c);
        let d = DuckParams { enabled: true, threshold_db: -25.0, depth_db: -9.0, attack_ms: 5.0, release_ms: 300.0, targets: Vec::new() };
        assert_eq!(decode_duck(&encode_duck(&d)), d);
        let l = LimiterParams { enabled: false, threshold_db: -3.0, release_ms: 80.0 };
        assert_eq!(decode_limiter(&encode_limiter(&l)), l);
        for method in [UpmixMethod::Off, UpmixMethod::Copy, UpmixMethod::Simple, UpmixMethod::Psd] {
            let u = UpmixParams { method, center_db: -4.5, rear_delay_ms: 15.0, downmix_lfe: true, ..UpmixParams::default() };
            assert_eq!(decode_upmix(&encode_upmix(&u)), u);
        }
        let mut e = EqParams { enabled: true, preamp_db: -4.0, ..EqParams::default() };
        e.bands[0].gain_db = 6.0;
        e.bands[14].kind = EqBandKind::HighShelf;
        let v = encode_eq(&e);
        assert_eq!((v[0], v[1]), (1.0, -4.0));
        assert_eq!(&decode_eq_bands(&v)[..], &e.bands[..]);
    }

    #[test]
    fn short_eq_band_lists_are_filled_flat() {
        let e = EqParams { bands: EqParams::default().bands[..4].to_vec(), ..EqParams::default() };
        let bands = decode_eq_bands(&encode_eq(&e));
        assert_eq!(bands[10], EqParams::default_band(10));
    }
}
