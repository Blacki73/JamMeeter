//! Mixing core of the single-node engine — no PipeWire, so it is unit-testable.
//!
//! Per cycle: every strip's stereo input → built-in effects (gate → comp →
//! EQ, pre-fader, `lm_dsp`) × ramped strip gain (fader · mute/solo) → strip
//! meter → summed into every bus with a ramped matrix coefficient (route
//! on/off) × ramped bus gain (fader · mute) → limiter (post-fader) → bus meter
//! → out.
//!
//! The effects are plain Rust (no plugins), present from the first cycle;
//! their parameters arrive through [`super::fx::ParamBank`]s.
//!
//! Real-time rules (the process callback calls [`MixCore::process`]):
//! no allocation, no locks, no syscalls. Targets come from [`MixControls`]
//! (atomics written by the engine thread); everything the RT side mutates
//! (ramps, scratch buffers) is owned by [`MixCore`] and preallocated.

use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::Arc;

use super::fx::{BusFx, ParamBank, StripFx, StripFxControls, LIMITER_N};
use super::inserts::{InsertChain, Mailbox};
use crate::meter::MeterAccum;

/// Largest cycle the core handles in one pass. PipeWire's quantum ceiling is
/// 8192; longer cycles are processed in chunks.
pub const MAX_BLOCK: usize = 8192;

/// Rate the effects are built for before the first cycle reports the real one.
const INITIAL_RATE: u32 = 48_000;

/// Ramp length for every gain/route change: long enough to avoid clicks,
/// short enough to feel instant.
pub const RAMP_SECONDS: f32 = 0.010;

/// Capacity of the per-bus arrays ([`lm_protocol::MAX_BUSES`]); the node's
/// actual bus count is `MixControls::buses.len()` (fixed per node: adding or
/// removing a bus recreates the node, like a strip).
pub const BUSES: usize = lm_protocol::MAX_BUSES;

/// Longest per-send delay (output sync, e.g. waiting for a Bluetooth sink):
/// 1 s at 96 kHz, 2 s at 48 kHz. Larger requests are clamped.
pub const MAX_DELAY_SAMPLES: usize = 96_000;

/// Ring buffer length per strip channel: the delay plus one block.
const RING_LEN: usize = MAX_DELAY_SAMPLES + MAX_BLOCK;

/// An f32 stored as bits in an [`AtomicU32`].
#[derive(Default)]
pub struct AtomicF32(AtomicU32);

impl AtomicF32 {
    pub fn new(v: f32) -> Self {
        Self(AtomicU32::new(v.to_bits()))
    }
    pub fn load(&self) -> f32 {
        f32::from_bits(self.0.load(Ordering::Relaxed))
    }
    pub fn store(&self, v: f32) {
        self.0.store(v.to_bits(), Ordering::Relaxed);
    }
}

/// Targets written by the engine thread, read by the RT callback.
pub struct StripControls {
    /// Linear gain including mute/solo (0.0 = silent).
    pub gain: AtomicF32,
    /// Bit `b` set = strip feeds bus `b` (index into `MixControls::buses`).
    pub routes: AtomicU32,
    pub meter: Arc<MeterAccum>,
    /// Per-bus send delay in samples (output sync); 0 = none.
    pub delay: [AtomicU32; BUSES],
    /// Gate, compressor and EQ parameters.
    pub fx: StripFxControls,
    /// The strip's user plugin chain, handed over by the engine.
    pub inserts: Mailbox<InsertChain>,
    /// The whole user plugin chain bypassed (fades to dry).
    pub fx_bypass: AtomicBool,
}

pub struct BusControls {
    /// Linear gain including mute.
    pub gain: AtomicF32,
    pub meter: Arc<MeterAccum>,
    pub limiter: ParamBank<LIMITER_N>,
}

pub struct MixControls {
    pub strips: Vec<StripControls>,
    pub buses: Vec<BusControls>,
    /// Graph sample rate as last seen by the RT callback (0 = not running yet).
    pub rate: AtomicU32,
    /// Timing statistics written by the RT callback, drained by the engine
    /// for the diagnostic log (BUG-018).
    pub stats: RtStats,
    /// Spectrum analysis tap (one strip at a time).
    pub analyzer: Analyzer,
}

/// Samples kept per analyzer signal (≥ the FFT size).
pub const ANALYZER_LEN: usize = 8192;

/// Mono history of one strip before and after its EQ, written by the RT
/// callback, read by the engine thread for the spectrum. Samples are
/// atomics: a reader racing the writer sees a few new samples among old
/// ones, which a spectrum does not mind.
pub struct Analyzer {
    /// Strip index being analysed, `u32::MAX` = off.
    pub strip: AtomicU32,
    pre: Box<[AtomicU32]>,
    post: Box<[AtomicU32]>,
    /// Samples written so far (both signals advance together).
    pub written: AtomicU64,
    /// Levels before the strip DSP (gate input) and after gate + compressor
    /// (EQ input) for the dynamics panel; drained every meter tick.
    pub dyn_in: MeterAccum,
    /// After the gate = compressor input.
    pub dyn_mid: MeterAccum,
    pub dyn_out: MeterAccum,
}

impl Default for Analyzer {
    fn default() -> Self {
        let buf = || (0..ANALYZER_LEN).map(|_| AtomicU32::new(0)).collect::<Vec<_>>().into_boxed_slice();
        Self {
            strip: AtomicU32::new(u32::MAX),
            pre: buf(),
            post: buf(),
            written: AtomicU64::new(0),
            dyn_in: MeterAccum::default(),
            dyn_mid: MeterAccum::default(),
            dyn_out: MeterAccum::default(),
        }
    }
}

impl Analyzer {
    fn push(ring: &[AtomicU32], start: u64, l: &[f32], r: &[f32]) {
        for (i, (a, b)) in l.iter().zip(r).enumerate() {
            let at = (start as usize + i) % ANALYZER_LEN;
            ring[at].store((0.5 * (a + b)).to_bits(), Ordering::Relaxed);
        }
    }

    /// Copy the newest `pre.len()` samples of both signals (oldest first).
    /// Returns the write counter they end at.
    pub fn read(&self, pre: &mut [f32], post: &mut [f32]) -> u64 {
        let end = self.written.load(Ordering::Acquire);
        let n = pre.len().min(post.len()).min(ANALYZER_LEN);
        for i in 0..n {
            let at = ((end as usize + ANALYZER_LEN - n + i) % ANALYZER_LEN) as usize;
            pre[i] = f32::from_bits(self.pre[at].load(Ordering::Relaxed));
            post[i] = f32::from_bits(self.post[at].load(Ordering::Relaxed));
        }
        end
    }
}

/// What the RT callback observes about its own cycles. Counters are drained
/// (swapped to 0) by [`RtStats::drain`]; the `driver`/`quantum` fields hold
/// the latest value.
#[derive(Debug, Default)]
pub struct RtStats {
    pub cycles: AtomicU64,
    /// Longest callback in the period, ns.
    pub max_ns: AtomicU64,
    /// Longest callback as per-mille of the cycle's time budget.
    pub max_load_permille: AtomicU32,
    /// Callbacks that took longer than half their budget.
    pub slow: AtomicU32,
    /// Cycles whose clock position did not follow the previous one
    /// (skipped cycles: xrun, driver change or graph restart).
    pub gaps: AtomicU32,
    /// Node id of the driver of our graph (`spa_io_clock.id`).
    pub driver: AtomicU32,
    pub quantum: AtomicU32,
}

/// One drained period of [`RtStats`].
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct RtReport {
    pub cycles: u64,
    pub max_ns: u64,
    pub max_load_permille: u32,
    pub slow: u32,
    pub gaps: u32,
    pub driver: u32,
    pub quantum: u32,
}

impl RtStats {
    /// RT side: record one callback.
    pub fn record(&self, elapsed_ns: u64, budget_ns: u64, gap: bool, driver: u32, quantum: u32) {
        self.cycles.fetch_add(1, Ordering::Relaxed);
        self.max_ns.fetch_max(elapsed_ns, Ordering::Relaxed);
        if budget_ns > 0 {
            let load = (elapsed_ns.saturating_mul(1000) / budget_ns).min(u32::MAX as u64) as u32;
            self.max_load_permille.fetch_max(load, Ordering::Relaxed);
            if elapsed_ns * 2 > budget_ns {
                self.slow.fetch_add(1, Ordering::Relaxed);
            }
        }
        if gap {
            self.gaps.fetch_add(1, Ordering::Relaxed);
        }
        self.driver.store(driver, Ordering::Relaxed);
        self.quantum.store(quantum, Ordering::Relaxed);
    }

    /// Engine side: take the counters of the last period.
    pub fn drain(&self) -> RtReport {
        RtReport {
            cycles: self.cycles.swap(0, Ordering::Relaxed),
            max_ns: self.max_ns.swap(0, Ordering::Relaxed),
            max_load_permille: self.max_load_permille.swap(0, Ordering::Relaxed),
            slow: self.slow.swap(0, Ordering::Relaxed),
            gaps: self.gaps.swap(0, Ordering::Relaxed),
            driver: self.driver.load(Ordering::Relaxed),
            quantum: self.quantum.load(Ordering::Relaxed),
        }
    }
}

impl MixControls {
    pub fn new(strips: usize, buses: usize) -> Self {
        assert!(buses <= BUSES, "at most {BUSES} buses");
        Self {
            strips: (0..strips)
                .map(|_| StripControls {
                    gain: AtomicF32::new(1.0),
                    routes: AtomicU32::new(0),
                    meter: Arc::new(MeterAccum::default()),
                    delay: Default::default(),
                    fx: StripFxControls::default(),
                    inserts: Mailbox::default(),
                    fx_bypass: AtomicBool::new(false),
                })
                .collect(),
            buses: (0..buses)
                .map(|_| BusControls {
                    gain: AtomicF32::new(1.0),
                    meter: Arc::new(MeterAccum::default()),
                    limiter: ParamBank::default(),
                })
                .collect(),
            rate: AtomicU32::new(0),
            stats: RtStats::default(),
            analyzer: Analyzer::default(),
        }
    }
}

/// Linear ramp towards a target over a fixed number of samples.
#[derive(Debug, Clone, Copy)]
pub struct Ramp {
    cur: f32,
    target: f32,
    step: f32,
    left: u32,
}

impl Ramp {
    pub fn new(v: f32) -> Self {
        Self { cur: v, target: v, step: 0.0, left: 0 }
    }

    /// Retarget; restarts the ramp from the current value if the target moved.
    pub fn set(&mut self, target: f32, len: u32) {
        if target == self.target {
            return;
        }
        self.target = target;
        if len == 0 {
            self.cur = target;
            self.left = 0;
        } else {
            self.step = (target - self.cur) / len as f32;
            self.left = len;
        }
    }

    #[inline]
    pub fn next(&mut self) -> f32 {
        if self.left > 0 {
            self.left -= 1;
            self.cur = if self.left == 0 { self.target } else { self.cur + self.step };
        }
        self.cur
    }

    /// Steady (not ramping): callers may use a cheaper constant-gain loop.
    pub fn steady(&self) -> Option<f32> {
        (self.left == 0).then_some(self.cur)
    }

    pub fn value(&self) -> f32 {
        self.cur
    }
}

/// RT-owned mixing state.
pub struct MixCore {
    controls: Arc<MixControls>,
    strip_gain: Vec<Ramp>,
    /// `[strip][bus]` route coefficient (0 or 1, ramped).
    route: Vec<[Ramp; BUSES]>,
    bus_gain: Vec<Ramp>,
    /// Post-fader strip signal, reused per strip.
    strip_buf: [Vec<f32>; 2],
    /// Bus sums.
    bus_buf: Vec<[Vec<f32>; 2]>,
    /// Built-in effects per strip and per bus, and the rate they run at.
    strip_fx: Vec<StripFx>,
    /// Installed user plugin chains (see `inserts`), per strip.
    strip_inserts: Vec<Option<Box<InsertChain>>>,
    bus_fx: Vec<BusFx>,
    fx_rate: u32,
    /// Off only in tests of the matrix, which compare samples exactly (the
    /// limiter's lookahead delays every bus by 1.5 ms).
    limiters: bool,
    /// Per strip: post-fader history for delayed sends, `[strip][ch]`.
    ring: Vec<[Vec<f32>; 2]>,
    /// Write position of the current chunk in every ring (shared: all rings
    /// advance together).
    ring_pos: usize,
    /// `[strip][bus]` delay in effect (samples).
    cur_delay: Vec<[u32; BUSES]>,
}

/// Stereo input of one strip for one cycle; `None` = port not connected.
pub type StripIn<'a> = [Option<&'a [f32]>; 2];
/// Stereo output of one bus for one cycle; `None` = no buffer this cycle.
pub type BusOut<'a> = [Option<&'a mut [f32]>; 2];

impl MixCore {
    pub fn controls(&self) -> &MixControls {
        &self.controls
    }

    pub fn new(controls: Arc<MixControls>) -> Self {
        let strip_gain = controls.strips.iter().map(|c| Ramp::new(c.gain.load())).collect();
        let route = controls
            .strips
            .iter()
            .map(|c| {
                let bits = c.routes.load(Ordering::Relaxed);
                std::array::from_fn(|b| Ramp::new(if bits & (1 << b) != 0 { 1.0 } else { 0.0 }))
            })
            .collect();
        let bus_gain = controls.buses.iter().map(|c| Ramp::new(c.gain.load())).collect();
        let strips = controls.strips.len();
        let buses = controls.buses.len();
        let cur_delay = controls
            .strips
            .iter()
            .map(|c| std::array::from_fn(|b| c.delay[b].load(Ordering::Relaxed).min(MAX_DELAY_SAMPLES as u32)))
            .collect();
        Self {
            controls,
            strip_gain,
            route,
            bus_gain,
            strip_buf: [vec![0.0; MAX_BLOCK], vec![0.0; MAX_BLOCK]],
            bus_buf: (0..buses).map(|_| [vec![0.0; MAX_BLOCK], vec![0.0; MAX_BLOCK]]).collect(),
            strip_fx: (0..strips).map(|_| StripFx::new(INITIAL_RATE)).collect(),
            strip_inserts: (0..strips).map(|_| None).collect(),
            bus_fx: (0..buses).map(|_| BusFx::new(INITIAL_RATE)).collect(),
            fx_rate: INITIAL_RATE,
            limiters: true,
            ring: (0..strips).map(|_| [vec![0.0; RING_LEN], vec![0.0; RING_LEN]]).collect(),
            ring_pos: 0,
            cur_delay,
        }
    }

    /// Process one cycle of `n` samples at `rate` Hz. `inputs.len()` must equal
    /// the strip count, `outputs.len()` the bus count.
    pub fn process(&mut self, rate: u32, n: usize, inputs: &[StripIn<'_>], outputs: &mut [BusOut<'_>]) {
        self.controls.rate.store(rate, Ordering::Relaxed);
        if rate != self.fx_rate && rate > 0 {
            self.fx_rate = rate;
            for fx in &mut self.strip_fx {
                fx.set_rate(rate);
            }
            for fx in &mut self.bus_fx {
                fx.limiter.set_rate(rate);
            }
        }
        let ramp_len = (rate as f32 * RAMP_SECONDS) as u32;
        let mut done = 0;
        while done < n {
            let len = (n - done).min(MAX_BLOCK);
            self.process_chunk(ramp_len, done, len, inputs, outputs);
            done += len;
        }
    }

    fn process_chunk(
        &mut self,
        ramp_len: u32,
        off: usize,
        n: usize,
        inputs: &[StripIn<'_>],
        outputs: &mut [BusOut<'_>],
    ) {
        for bus in self.bus_buf.iter_mut() {
            bus[0][..n].fill(0.0);
            bus[1][..n].fill(0.0);
        }

        let controls = Arc::clone(&self.controls);
        let buses = controls.buses.len();
        for (s, ctl) in controls.strips.iter().enumerate() {
            self.strip_gain[s].set(ctl.gain.load(), ramp_len);
            let bits = ctl.routes.load(Ordering::Relaxed);
            for b in 0..buses {
                self.route[s][b].set(if bits & (1 << b) != 0 { 1.0 } else { 0.0 }, ramp_len);
            }
            let input = inputs.get(s).copied().unwrap_or([None, None]);
            for ch in 0..2 {
                let out = &mut self.strip_buf[ch][..n];
                match input[ch] {
                    Some(inp) => out.copy_from_slice(&inp[off..off + n]),
                    None => out.fill(0.0),
                }
            }

            // Built-in effects, pre-fader: thresholds do not move with the
            // fader. The analyzer taps the dynamics stages and both sides of
            // the EQ.
            let analyzed = controls.analyzer.strip.load(Ordering::Relaxed) == s as u32;
            let an = &controls.analyzer;
            let start_at = if analyzed { an.written.load(Ordering::Relaxed) } else { 0 };
            let fx = &mut self.strip_fx[s];
            fx.sync(&ctl.fx);
            let [l, r] = &mut self.strip_buf;
            let (l, r) = (&mut l[..n], &mut r[..n]);
            if analyzed {
                meter_lr(&an.dyn_in, l, r);
            }
            fx.gate.process(l, r);
            if analyzed {
                meter_lr(&an.dyn_mid, l, r);
            }
            fx.comp.process(l, r);
            if analyzed {
                meter_lr(&an.dyn_out, l, r);
                Analyzer::push(&an.pre, start_at, l, r);
            }
            fx.eq.process(l, r);
            if analyzed {
                Analyzer::push(&an.post, start_at, l, r);
                an.written.store(start_at + n as u64, Ordering::Release);
            }

            // User plugins: after the EQ, before the fader. A chain built for
            // another rate waits (dry) until the engine rebuilds it.
            ctl.inserts.install(&mut self.strip_inserts[s]);
            if let Some(chain) = self.strip_inserts[s].as_deref_mut() {
                if chain.rate() == self.fx_rate && !chain.is_empty() {
                    chain.process(l, r, ctl.fx_bypass.load(Ordering::Relaxed));
                }
            }

            // Strip gain: one ramp shared by both channels.
            let start = self.strip_gain[s];
            for ch in 0..2 {
                let mut g = start;
                for x in self.strip_buf[ch][..n].iter_mut() {
                    *x *= g.next();
                }
                if ch == 1 {
                    self.strip_gain[s] = g;
                }
            }
            meter(&ctl.meter, &self.strip_buf, n);

            // History for delayed sends. Always written, so switching a
            // delay on finds real audio, not silence.
            let pos = self.ring_pos;
            for ch in 0..2 {
                let ring = &mut self.ring[s][ch];
                let first = n.min(RING_LEN - pos);
                ring[pos..pos + first].copy_from_slice(&self.strip_buf[ch][..first]);
                ring[..n - first].copy_from_slice(&self.strip_buf[ch][first..n]);
            }

            // Matrix: add the post-fader strip into every routed bus.
            for b in 0..buses {
                let new_d = ctl.delay[b].load(Ordering::Relaxed).min(MAX_DELAY_SAMPLES as u32);
                let old_d = self.cur_delay[s][b];
                self.cur_delay[s][b] = new_d;
                let start = self.route[s][b];
                if start.steady() == Some(0.0) {
                    continue;
                }
                for ch in 0..2 {
                    let mut r = start;
                    let dst = &mut self.bus_buf[b][ch][..n];
                    if old_d == 0 && new_d == 0 {
                        let src = &self.strip_buf[ch][..n];
                        for (d, &x) in dst.iter_mut().zip(src) {
                            *d += x * r.next();
                        }
                    } else {
                        // Sample i of this chunk sits at ring[pos + i]; a delay of
                        // d samples reads d positions earlier. A changed delay
                        // crossfades old → new over the chunk (no click).
                        let ring = &self.ring[s][ch];
                        let at = |i: usize, d: u32| ring[(pos + i + RING_LEN - d as usize) % RING_LEN];
                        let inv = 1.0 / n as f32;
                        for (i, d) in dst.iter_mut().enumerate() {
                            let x = if old_d == new_d {
                                at(i, new_d)
                            } else {
                                let t = (i + 1) as f32 * inv;
                                at(i, old_d) * (1.0 - t) + at(i, new_d) * t
                            };
                            *d += x * r.next();
                        }
                    }
                    if ch == 1 {
                        self.route[s][b] = r;
                    }
                }
            }
        }
        self.ring_pos = (self.ring_pos + n) % RING_LEN;

        for (b, ctl) in controls.buses.iter().enumerate() {
            self.bus_gain[b].set(ctl.gain.load(), ramp_len);
            let start = self.bus_gain[b];
            for ch in 0..2 {
                let mut g = start;
                for x in self.bus_buf[b][ch][..n].iter_mut() {
                    *x *= g.next();
                }
                if ch == 1 {
                    self.bus_gain[b] = g;
                }
            }
            // Limiter, post-fader: protects whatever leaves the bus.
            let fx = &mut self.bus_fx[b];
            fx.sync(&ctl.limiter);
            if self.limiters {
                let [l, r] = &mut self.bus_buf[b];
                fx.limiter.process(&mut l[..n], &mut r[..n]);
            }
            meter(&ctl.meter, &self.bus_buf[b], n);
            if let Some(out) = outputs.get_mut(b) {
                for ch in 0..2 {
                    if let Some(o) = out[ch].as_deref_mut() {
                        o[off..off + n].copy_from_slice(&self.bus_buf[b][ch][..n]);
                    }
                }
            }
        }
    }
}

fn meter(accum: &MeterAccum, buf: &[Vec<f32>; 2], n: usize) {
    meter_lr(accum, &buf[0][..n], &buf[1][..n]);
}

fn meter_lr(accum: &MeterAccum, l: &[f32], r: &[f32]) {
    for (ch, b) in [l, r].into_iter().enumerate() {
        let mut peak = 0.0f32;
        let mut sum_sq = 0.0f64;
        for &x in b {
            peak = peak.max(x.abs());
            sum_sq += (x as f64) * (x as f64);
        }
        accum.accumulate(ch, peak, sum_sq, b.len() as u64);
    }
}

/// Effective linear strip gain the engine writes into [`StripControls::gain`].
/// Mutes are solo-aware: any active solo silences every non-solo strip.
pub fn strip_gain(gain_db: f32, mute: bool, solo: bool, any_solo: bool) -> f32 {
    if mute || (any_solo && !solo) {
        0.0
    } else {
        fader_linear(gain_db)
    }
}

pub fn bus_gain(gain_db: f32, mute: bool) -> f32 {
    if mute {
        0.0
    } else {
        fader_linear(gain_db)
    }
}

/// Fader dB → linear; the bottom of the fader (≤ −71 dB) is silence, as in the
/// filter-chain engine.
pub fn fader_linear(db: f32) -> f32 {
    if db == f32::NEG_INFINITY || db <= -71.0 {
        0.0
    } else {
        crate::params::db_to_linear(db)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: u32 = 48_000;
    /// The four buses of a default profile.
    const BUSES_IN_TESTS: usize = 4;

    /// Mixing core without bus limiters: matrix, ramps and delays compared
    /// sample by sample.
    fn plain(ctl: Arc<MixControls>) -> MixCore {
        let mut core = MixCore::new(ctl);
        core.limiters = false;
        core
    }

    fn sine(amp: f32, n: usize) -> Vec<f32> {
        (0..n).map(|i| amp * (2.0 * std::f32::consts::PI * 1000.0 * i as f32 / RATE as f32).sin()).collect()
    }

    fn db(x: f32) -> f32 {
        20.0 * x.max(1e-9).log10()
    }

    /// Run `cycles` of `n` samples with every strip fed `input` on both
    /// channels; returns the bus outputs of the last cycle.
    fn run(core: &mut MixCore, strips: usize, input: &[f32], cycles: usize) -> Vec<[Vec<f32>; 2]> {
        let n = input.len();
        let buses = core.controls().buses.len();
        let mut outs: Vec<[Vec<f32>; 2]> = (0..buses).map(|_| [vec![0.0; n], vec![0.0; n]]).collect();
        for _ in 0..cycles {
            let ins: Vec<StripIn> = (0..strips).map(|_| [Some(input), Some(input)]).collect();
            let mut o: Vec<BusOut> = outs
                .iter_mut()
                .map(|[l, r]| [Some(l.as_mut_slice()), Some(r.as_mut_slice())])
                .collect();
            core.process(RATE, n, &ins, &mut o);
        }
        outs
    }

    fn peak(v: &[f32]) -> f32 {
        v.iter().fold(0.0f32, |m, x| m.max(x.abs()))
    }

    /// Feed one strip block by block, return the concatenated A1/A2 left channels.
    fn stream(core: &mut MixCore, input: &[f32], block: usize) -> [Vec<f32>; 2] {
        let mut a = [Vec::new(), Vec::new()];
        for chunk in input.chunks(block) {
            let n = chunk.len();
            let mut outs: Vec<[Vec<f32>; 2]> = (0..BUSES_IN_TESTS).map(|_| [vec![0.0; n], vec![0.0; n]]).collect();
            let ins: Vec<StripIn> = vec![[Some(chunk), Some(chunk)]];
            let mut o: Vec<BusOut> =
                outs.iter_mut().map(|[l, r]| [Some(l.as_mut_slice()), Some(r.as_mut_slice())]).collect();
            core.process(RATE, n, &ins, &mut o);
            a[0].extend_from_slice(&outs[0][0]);
            a[1].extend_from_slice(&outs[1][0]);
        }
        a
    }

    fn impulse_at(v: &[f32]) -> Option<usize> {
        v.iter().position(|x| x.abs() > 0.5)
    }

    #[test]
    fn send_delay_shifts_only_that_bus() {
        let ctl = Arc::new(MixControls::new(1, BUSES_IN_TESTS));
        ctl.strips[0].routes.store(0b0011, Ordering::Relaxed); // A1 + A2
        ctl.strips[0].delay[0].store(14_400, Ordering::Relaxed); // A1: 300 ms @ 48 kHz
        let mut core = plain(ctl);
        let mut input = vec![0.0; 48_000];
        input[1000] = 1.0;
        let [a1, a2] = stream(&mut core, &input, 1024);
        assert_eq!(impulse_at(&a2), Some(1000), "undelayed send unchanged");
        assert_eq!(impulse_at(&a1), Some(1000 + 14_400), "delay spans many blocks and wraps");
        assert!((a1[1000 + 14_400] - 1.0).abs() < 1e-6);
    }

    #[test]
    fn delay_is_clamped_to_the_ring() {
        let ctl = Arc::new(MixControls::new(1, BUSES_IN_TESTS));
        ctl.strips[0].routes.store(0b0001, Ordering::Relaxed);
        ctl.strips[0].delay[0].store(u32::MAX, Ordering::Relaxed);
        let mut core = plain(ctl);
        let mut input = vec![0.0; MAX_DELAY_SAMPLES + 4096];
        input[10] = 1.0;
        let [a1, _] = stream(&mut core, &input, 512);
        assert_eq!(impulse_at(&a1), Some(10 + MAX_DELAY_SAMPLES));
    }

    #[test]
    fn changing_the_delay_crossfades_without_jumps() {
        let ctl = Arc::new(MixControls::new(1, BUSES_IN_TESTS));
        ctl.strips[0].routes.store(0b0001, Ordering::Relaxed);
        let mut core = plain(ctl.clone());
        // DC: any discontinuity between old and new read position would show
        // as a step; with a constant signal the crossfade must stay flat.
        let dc = vec![0.5; 1024];
        stream(&mut core, &dc, 1024);
        ctl.strips[0].delay[0].store(480, Ordering::Relaxed);
        let [a1, _] = stream(&mut core, &dc, 1024);
        // The first 480 samples of history are DC as well: output stays 0.5.
        assert!(a1.iter().all(|x| (x - 0.5).abs() < 1e-5), "jump in crossfade");
        ctl.strips[0].delay[0].store(0, Ordering::Relaxed);
        let [a1, _] = stream(&mut core, &dc, 1024);
        assert!(a1.iter().all(|x| (x - 0.5).abs() < 1e-5));
    }

    #[test]
    fn unity_route_passes_the_signal_unchanged() {
        let ctl = Arc::new(MixControls::new(1, BUSES_IN_TESTS));
        ctl.strips[0].routes.store(0b0001, Ordering::Relaxed); // A1
        let mut core = plain(ctl.clone());
        let input = sine(0.5, 1024);
        let out = run(&mut core, 1, &input, 2);
        assert_eq!(out[0][0], input, "A1 must carry the strip bit-exact at unity");
        assert!(peak(&out[1][0]) == 0.0, "unrouted bus must stay silent");
        let m = ctl.strips[0].meter.drain();
        assert!((m[0] - -6.02).abs() < 0.05, "strip peak {}", m[0]);
        assert!((m[2] - -9.03).abs() < 0.05, "strip rms {}", m[2]);
    }

    /// A node with the most buses: route bits address every one of them, and
    /// each carries only what is routed to it.
    #[test]
    fn every_bus_up_to_the_maximum_is_addressable() {
        let ctl = Arc::new(MixControls::new(1, BUSES));
        ctl.strips[0].routes.store(1 << (BUSES - 1) | 1 << 2, Ordering::Relaxed);
        ctl.strips[0].delay[BUSES - 1].store(0, Ordering::Relaxed);
        let mut core = plain(ctl.clone());
        let input = sine(0.5, 1024);
        let out = run(&mut core, 1, &input, 2);
        assert_eq!(out.len(), BUSES);
        for (b, o) in out.iter().enumerate() {
            let routed = b == 2 || b == BUSES - 1;
            assert_eq!(peak(&o[0]) > 0.4, routed, "bus {b}");
        }
        assert_eq!(out[BUSES - 1][1], input, "last bus bit-exact at unity");
    }

    #[test]
    fn strip_gain_moves_the_bus_level_by_the_requested_db() {
        let ctl = Arc::new(MixControls::new(1, BUSES_IN_TESTS));
        ctl.strips[0].routes.store(0b0001, Ordering::Relaxed);
        ctl.strips[0].gain.store(fader_linear(-12.0));
        let mut core = plain(ctl.clone());
        let out = run(&mut core, 1, &sine(0.5, 1024), 2);
        assert!((db(peak(&out[0][0])) - (-6.02 - 12.0)).abs() < 0.05);
    }

    #[test]
    fn two_strips_sum_into_one_bus() {
        let ctl = Arc::new(MixControls::new(2, BUSES_IN_TESTS));
        ctl.strips[0].routes.store(0b0100, Ordering::Relaxed); // B1
        ctl.strips[1].routes.store(0b0100, Ordering::Relaxed);
        let mut core = plain(ctl);
        let out = run(&mut core, 2, &sine(0.25, 1024), 2);
        assert!((db(peak(&out[2][0])) - -6.02).abs() < 0.05, "0.25 + 0.25 = 0.5");
    }

    #[test]
    fn mute_reaches_silence_after_the_ramp() {
        let ctl = Arc::new(MixControls::new(1, BUSES_IN_TESTS));
        ctl.strips[0].routes.store(0b0001, Ordering::Relaxed);
        let mut core = plain(ctl.clone());
        run(&mut core, 1, &sine(0.5, 1024), 1);
        ctl.strips[0].gain.store(strip_gain(0.0, true, false, false));
        let first = run(&mut core, 1, &sine(0.5, 1024), 1);
        // 10 ms = 480 samples: the ramp is audible at the start, done by the end.
        assert!(peak(&first[0][0][..100]) > 0.1, "mute must ramp, not cut");
        assert_eq!(peak(&first[0][0][480..]), 0.0, "silent once the ramp completes");
    }

    #[test]
    fn route_change_ramps_instead_of_clicking() {
        let ctl = Arc::new(MixControls::new(1, BUSES_IN_TESTS));
        let mut core = plain(ctl.clone());
        let dc = vec![1.0f32; 1024];
        ctl.strips[0].routes.store(0b0001, Ordering::Relaxed);
        let out = run(&mut core, 1, &dc, 1);
        let a1 = &out[0][0];
        assert!(a1[0] < 0.01, "first sample after route-on must start near zero, got {}", a1[0]);
        assert!((a1[239] - 0.5).abs() < 0.01, "halfway through the 480-sample ramp");
        assert_eq!(a1[600], 1.0);
        // Monotonic rise: no overshoot, no jump.
        assert!(a1.windows(2).all(|w| w[1] >= w[0]));
    }

    #[test]
    fn bus_gain_and_mute_apply_after_the_sum() {
        let ctl = Arc::new(MixControls::new(1, BUSES_IN_TESTS));
        ctl.strips[0].routes.store(0b0010, Ordering::Relaxed); // A2
        ctl.buses[1].gain.store(bus_gain(-6.0, false));
        let mut core = plain(ctl.clone());
        let out = run(&mut core, 1, &sine(0.5, 1024), 2);
        assert!((db(peak(&out[1][0])) - (-6.02 - 6.0)).abs() < 0.05);
        let m = ctl.buses[1].meter.drain();
        assert!((m[0] - (-12.02)).abs() < 0.1, "bus meter is post-gain: {}", m[0]);

        ctl.buses[1].gain.store(bus_gain(-6.0, true));
        let out = run(&mut core, 1, &sine(0.5, 1024), 2);
        assert_eq!(peak(&out[1][0]), 0.0);
    }

    #[test]
    fn solo_silences_every_other_strip() {
        assert_eq!(strip_gain(0.0, false, false, true), 0.0, "non-solo strip under solo");
        assert_eq!(strip_gain(0.0, false, true, true), 1.0, "the soloed strip");
        assert_eq!(strip_gain(0.0, true, true, true), 0.0, "mute beats solo");
        assert_eq!(strip_gain(-80.0, false, false, false), 0.0, "fader bottom is silence");
    }

    #[test]
    fn disconnected_inputs_and_outputs_are_tolerated() {
        let ctl = Arc::new(MixControls::new(1, BUSES_IN_TESTS));
        ctl.strips[0].routes.store(0b1111, Ordering::Relaxed);
        let mut core = plain(ctl);
        let ins: Vec<StripIn> = vec![[None, None]];
        let mut buf = vec![1.0f32; 256];
        let mut outs: Vec<BusOut> = vec![[Some(buf.as_mut_slice()), None], [None, None]];
        core.process(RATE, 256, &ins, &mut outs);
        assert!(buf.iter().all(|&x| x == 0.0), "no input = silence written, not stale data");
    }

    #[test]
    fn cycles_longer_than_max_block_are_chunked() {
        let ctl = Arc::new(MixControls::new(1, BUSES_IN_TESTS));
        ctl.strips[0].routes.store(0b0001, Ordering::Relaxed);
        let mut core = plain(ctl);
        let input = sine(0.5, MAX_BLOCK + 100);
        let out = run(&mut core, 1, &input, 1);
        assert_eq!(out[0][0], input);
    }

    /// Effects as the engine drives them: parameters published into the
    /// banks take effect on the next cycle.
    #[test]
    fn built_in_effects_follow_the_published_parameters() {
        use super::super::fx::{encode_eq, encode_gate, encode_limiter};
        use lm_protocol::{EqBandKind, EqParams, GateParams, LimiterParams};
        let ctl = Arc::new(MixControls::new(1, BUSES_IN_TESTS));
        ctl.strips[0].routes.store(0b0001, Ordering::Relaxed);
        let mut core = MixCore::new(ctl.clone());
        let input = sine(0.5, 4800); // −6.02 dBFS, 1 kHz
        let a1 = |core: &mut MixCore| db(peak(&run(core, 1, &input, 10)[0][0][2400..]));
        assert!((a1(&mut core) - -6.02).abs() < 0.05, "defaults: all off, limiter at −1 dB");

        let mut eq = EqParams { enabled: true, ..EqParams::default() };
        eq.bands[1] = lm_protocol::EqBand { kind: EqBandKind::Peak, freq_hz: 1000.0, gain_db: -6.0, q: 1.0 };
        ctl.strips[0].fx.eq.publish(&encode_eq(&eq));
        assert!((a1(&mut core) - -12.02).abs() < 0.2, "EQ −6 dB at 1 kHz");

        let gate = GateParams { enabled: true, threshold_db: -3.0, range_db: -60.0, ..GateParams::default() };
        ctl.strips[0].fx.gate.publish(&encode_gate(&gate));
        assert!(a1(&mut core) < -60.0, "gate closed by 60 dB");

        ctl.strips[0].fx.gate.publish(&encode_gate(&GateParams::default()));
        ctl.strips[0].fx.eq.publish(&encode_eq(&EqParams::default()));
        ctl.buses[0].limiter.publish(&encode_limiter(&LimiterParams { enabled: true, threshold_db: -12.0, release_ms: 50.0 }));
        let lim = a1(&mut core);
        assert!(lim <= -12.0 && lim > -12.5, "limiter holds the bus at −12 dB: {lim:.2}");
    }

    /// A chain offered to strip 0 is installed on the next cycle, acts on
    /// that strip only, and the replaced chain comes back to the engine.
    #[test]
    fn insert_chains_are_per_strip_and_come_back() {
        use super::super::inserts::tests::{flags, Gain};
        use super::super::inserts::Insert;
        let ctl = Arc::new(MixControls::new(2, BUSES_IN_TESTS));
        ctl.strips[0].routes.store(0b0001, Ordering::Relaxed); // A1
        ctl.strips[1].routes.store(0b0010, Ordering::Relaxed); // A2
        let mut core = plain(ctl.clone());
        let input = vec![0.5f32; 256];
        let chain = |g: f32| Box::new(InsertChain::new(RATE, vec![(Box::new(Gain(g)) as Box<dyn Insert>, flags(true))]));

        ctl.strips[0].inserts.offer(chain(0.5)).ok().unwrap();
        let out = run(&mut core, 2, &input, 1);
        assert!((out[0][0][255] - 0.25).abs() < 1e-6, "strip 0 halved: {}", out[0][0][255]);
        assert!((out[1][0][255] - 0.5).abs() < 1e-6, "strip 1 untouched");

        ctl.strips[0].inserts.offer(chain(2.0)).ok().unwrap();
        let out = run(&mut core, 2, &input, 1);
        assert!((out[0][0][255] - 1.0).abs() < 1e-6);
        assert!(ctl.strips[0].inserts.collect().is_some(), "old chain handed back");

        ctl.strips[0].fx_bypass.store(true, Ordering::Relaxed);
        let out = run(&mut core, 2, &input, 4); // > 10 ms
        assert!((out[0][0][255] - 0.5).abs() < 1e-6, "bypassed: dry");
    }

    #[test]
    fn process_reports_the_graph_rate() {
        let ctl = Arc::new(MixControls::new(1, BUSES_IN_TESTS));
        let mut core = plain(ctl.clone());
        run(&mut core, 1, &sine(0.5, 256), 1);
        assert_eq!(ctl.rate.load(Ordering::Relaxed), RATE);
    }

    #[test]
    fn ramp_lands_exactly_on_target() {
        let mut r = Ramp::new(0.0);
        r.set(1.0, 4);
        let v: Vec<f32> = (0..6).map(|_| r.next()).collect();
        assert_eq!(v, vec![0.25, 0.5, 0.75, 1.0, 1.0, 1.0]);
        assert_eq!(r.steady(), Some(1.0));
    }

    #[test]
    fn rt_stats_drain_resets_counters_and_keeps_driver() {
        let st = RtStats::default();
        st.record(100_000, 1_000_000, false, 42, 1024);
        st.record(600_000, 1_000_000, true, 42, 1024);
        let r = st.drain();
        assert_eq!((r.cycles, r.max_ns, r.max_load_permille, r.slow, r.gaps), (2, 600_000, 600, 1, 1));
        assert_eq!((r.driver, r.quantum), (42, 1024));
        let r = st.drain();
        assert_eq!((r.cycles, r.slow, r.gaps, r.driver), (0, 0, 0, 42));
    }
}
