//! Mixing core of the single-node engine — no PipeWire, so it is unit-testable.
//!
//! Per cycle: every strip's input (one buffer per channel of its layout,
//! 1.0 … 7.2) → built-in effects (gate → comp → EQ, pre-fader, `lm_dsp`,
//! linked over all channels) × ramped strip gain (fader · mute/solo) → strip
//! meter → summed into every bus with a ramped route coefficient (on/off) →
//! ramped bus gain (fader · mute) → limiter (post-fader) → bus meter → out.
//!
//! Channel layouts (docs/PlanMehrkanal.md): a strip reaches a bus through a
//! fixed `lm_dsp::downmix` matrix (identity for the same layout, BS.775
//! downmix for more channels), except mono/stereo strips into a surround
//! bus: those go into the bus's stereo pre-sum, which the bus's
//! `lm_dsp::Upmixer` spreads once per cycle. Stereo into stereo is
//! sample-identical to the former stereo-only core.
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

use lm_dsp::downmix;
use lm_protocol::{ChainItem, ChannelLayout, MAX_CHANNELS};

use super::fx::{BusFx, ParamBank, StripFx, StripFxControls, LIMITER_N, UPMIX_N};
use super::inserts::{ExtIo, InsertChain, Mailbox};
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
    /// Channel format (fixed per node: a change recreates the node).
    pub layout: ChannelLayout,
    /// Extra delay (samples) of the channels beyond the front pair: the
    /// latency of the user plugins, which run on FL/FR only.
    pub side_delay: AtomicU32,
    /// Order of gate, compressor and EQ among the user plugins
    /// ([`encode_order`]).
    pub order: AtomicU64,
    /// The node has external insert ports for this strip
    /// (`insert.<id>.send/return.FL/FR`; fixed per node).
    pub external: bool,
    /// The strip's source is another program: its inputs are on `lm.return`
    /// and arrive through a ring, one cycle late (fixed per node).
    pub returned: bool,
}

pub struct BusControls {
    /// Linear gain including mute.
    pub gain: AtomicF32,
    pub meter: Arc<MeterAccum>,
    pub limiter: ParamBank<LIMITER_N>,
    /// Upmix of mono/stereo strips and the downmix option.
    pub upmix: ParamBank<UPMIX_N>,
    /// Channel format (fixed per node).
    pub layout: ChannelLayout,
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
    /// After the gate.
    pub dyn_mid: MeterAccum,
    /// Before the compressor (= `dyn_mid` while it follows the gate).
    pub dyn_cin: MeterAccum,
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
            dyn_cin: MeterAccum::default(),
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
            let at = (end as usize + ANALYZER_LEN - n + i) % ANALYZER_LEN;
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
    /// All strips and buses stereo.
    pub fn new(strips: usize, buses: usize) -> Self {
        Self::with_layouts(&vec![ChannelLayout::Stereo; strips], &vec![ChannelLayout::Stereo; buses])
    }

    pub fn with_layouts(strips: &[ChannelLayout], buses: &[ChannelLayout]) -> Self {
        assert!(buses.len() <= BUSES, "at most {BUSES} buses");
        Self {
            strips: strips
                .iter()
                .map(|&layout| StripControls {
                    gain: AtomicF32::new(1.0),
                    routes: AtomicU32::new(0),
                    meter: Arc::new(MeterAccum::default()),
                    delay: Default::default(),
                    fx: StripFxControls::default(),
                    inserts: Mailbox::default(),
                    fx_bypass: AtomicBool::new(false),
                    layout,
                    side_delay: AtomicU32::new(0),
                    external: false,
                    returned: false,
                    order: AtomicU64::new(DEFAULT_ORDER),
                })
                .collect(),
            buses: buses
                .iter()
                .map(|&layout| BusControls {
                    gain: AtomicF32::new(1.0),
                    meter: Arc::new(MeterAccum::default()),
                    limiter: ParamBank::default(),
                    upmix: ParamBank::default(),
                    layout,
                })
                .collect(),
            rate: AtomicU32::new(0),
            stats: RtStats::default(),
            analyzer: Analyzer::default(),
        }
    }
}

impl MixControls {
    /// Mark the strips that get external insert ports (by index).
    pub fn with_external(mut self, external: &[bool]) -> Self {
        for (c, &e) in self.strips.iter_mut().zip(external) {
            c.external = e;
        }
        self
    }

    /// Mark the strips whose source is another program (by index).
    pub fn with_returned(mut self, returned: &[bool]) -> Self {
        for (c, &r) in self.strips.iter_mut().zip(returned) {
            c.returned = r;
        }
        self
    }
}

/// Bits per built-in effect in [`StripControls::order`]: 2 for which one,
/// 19 for how many running plugins come before it.
const ORDER_BITS: u32 = 21;
const ORDER_BEFORE: u64 = (1 << 19) - 1;

/// Gate, compressor, EQ, then the plugins: the former fixed order.
pub const DEFAULT_ORDER: u64 = 1 << (19 + ORDER_BITS) | 2 << (19 + 2 * ORDER_BITS);

/// Pack the built-in effects in their order, each with the number of
/// running plugins (`InsertChain` slots) before it.
pub fn encode_order(stages: [(ChainItem, usize); 3]) -> u64 {
    let mut v = 0u64;
    for (k, (item, before)) in stages.into_iter().enumerate() {
        let id: u64 = match item {
            ChainItem::Gate => 0,
            ChainItem::Comp => 1,
            _ => 2,
        };
        v |= (id << 19 | (before as u64).min(ORDER_BEFORE)) << (k as u32 * ORDER_BITS);
    }
    v
}

/// The other way round (RT).
pub fn decode_order(v: u64) -> [(ChainItem, usize); 3] {
    std::array::from_fn(|k| {
        let x = v >> (k as u32 * ORDER_BITS);
        let item = match (x >> 19) & 3 {
            0 => ChainItem::Gate,
            1 => ChainItem::Comp,
            _ => ChainItem::Eq,
        };
        (item, (x & ORDER_BEFORE) as usize)
    })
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

/// How one strip reaches one bus.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Send {
    /// Through a fixed channel matrix (same layout: identity; more channels
    /// than the bus: downmix; fewer, but not mono/stereo: own positions).
    Matrix,
    /// Mono or stereo into a surround bus: into the bus's stereo pre-sum,
    /// which the bus's upmixer spreads once for all such strips.
    PreSum,
}

fn send_kind(strip: ChannelLayout, bus: ChannelLayout) -> Send {
    if bus.channels() > 2 && strip.channels() <= 2 {
        Send::PreSum
    } else {
        Send::Matrix
    }
}

/// The first `n` buffers as channel slices of `len` samples, for the
/// `process_multi` effects. No allocation: unused entries are empty.
fn chans(bufs: &mut [Vec<f32>], len: usize) -> [&mut [f32]; MAX_CHANNELS] {
    let mut it = bufs.iter_mut();
    std::array::from_fn(|_| it.next().map_or(<&mut [f32]>::default(), |v| &mut v[..len]))
}

/// RT-owned mixing state.
pub struct MixCore {
    controls: Arc<MixControls>,
    strip_gain: Vec<Ramp>,
    /// `[strip][bus]` route coefficient (0 or 1, ramped).
    route: Vec<[Ramp; BUSES]>,
    bus_gain: Vec<Ramp>,
    /// Post-fader strip signal, reused per strip (one buffer per channel).
    strip_buf: Vec<Vec<f32>>,
    /// One channel of a delayed send, read back from the ring.
    send_buf: Vec<f32>,
    /// Bus sums, `[bus][channel]` (the bus's own channel count).
    bus_buf: Vec<Vec<Vec<f32>>>,
    /// Stereo pre-sum of a surround bus (mono/stereo strips, before the
    /// upmix); empty for buses with ≤ 2 channels or no such strip.
    presum: Vec<Vec<Vec<f32>>>,
    /// `[strip][bus]`: how the strip reaches the bus, and its matrix.
    send: Vec<[Send; BUSES]>,
    matrix: Vec<[downmix::Matrix; BUSES]>,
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
    ring: Vec<Vec<Vec<f32>>>,
    /// Write position of the current chunk in every ring (shared: all rings
    /// advance together).
    ring_pos: usize,
    /// `[strip][bus]` delay in effect (samples).
    cur_delay: Vec<[u32; BUSES]>,
    /// Per strip: side-channel delay in effect (see `StripControls::side_delay`).
    cur_side: Vec<u32>,
    /// Ducking (BUG-047): per source strip the gain it asks of its targets
    /// (1.0 = none), and per target strip the gain applied at the end of the
    /// last chunk (ramped to the new value over each chunk).
    duck_gain: Vec<f32>,
    duck_applied: Vec<f32>,
}

/// Input of one strip for one cycle, one entry per channel of its layout
/// (the rest `None`); `None` = port not connected.
pub type StripIn<'a> = [Option<&'a [f32]>; MAX_CHANNELS];
/// Output of one bus for one cycle; `None` = no buffer this cycle.
pub type BusOut<'a> = [Option<&'a mut [f32]>; MAX_CHANNELS];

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
        let cur_delay = controls
            .strips
            .iter()
            .map(|c| std::array::from_fn(|b| c.delay[b].load(Ordering::Relaxed).min(MAX_DELAY_SAMPLES as u32)))
            .collect();
        let bus_layout = |b: usize| controls.buses.get(b).map_or(ChannelLayout::Stereo, |c| c.layout);
        let send: Vec<[Send; BUSES]> =
            controls.strips.iter().map(|c| std::array::from_fn(|b| send_kind(c.layout, bus_layout(b)))).collect();
        let matrix = controls
            .strips
            .iter()
            .map(|c| std::array::from_fn(|b| downmix::matrix(c.layout, bus_layout(b), false)))
            .collect();
        let presum = (0..controls.buses.len())
            .map(|b| {
                if send.iter().any(|row| row[b] == Send::PreSum) {
                    vec![vec![0.0; MAX_BLOCK]; 2]
                } else {
                    Vec::new()
                }
            })
            .collect();
        let block = |n: usize| vec![vec![0.0; MAX_BLOCK]; n];
        Self {
            strip_gain,
            route,
            bus_gain,
            strip_buf: block(MAX_CHANNELS),
            send_buf: vec![0.0; MAX_BLOCK],
            bus_buf: controls.buses.iter().map(|c| block(c.layout.channels())).collect(),
            presum,
            send,
            matrix,
            strip_fx: (0..strips).map(|_| StripFx::new(INITIAL_RATE)).collect(),
            strip_inserts: (0..strips).map(|_| None).collect(),
            bus_fx: controls.buses.iter().map(|_| BusFx::new(INITIAL_RATE)).collect(),
            fx_rate: INITIAL_RATE,
            limiters: true,
            ring: controls.strips.iter().map(|c| vec![vec![0.0; RING_LEN]; c.layout.channels()]).collect(),
            ring_pos: 0,
            cur_delay,
            cur_side: vec![0; strips],
            duck_gain: vec![1.0; strips],
            duck_applied: vec![1.0; strips],
            controls,
        }
    }

    /// Process one cycle of `n` samples at `rate` Hz. `inputs.len()` must equal
    /// the strip count, `outputs.len()` the bus count.
    pub fn process(&mut self, rate: u32, n: usize, inputs: &[StripIn<'_>], outputs: &mut [BusOut<'_>]) {
        self.process_ext(rate, n, inputs, outputs, &mut []);
    }

    /// [`Self::process`] with the external insert ports, one entry per strip
    /// (default = none), whole cycle. Sends nobody writes stay silent.
    pub fn process_ext(
        &mut self,
        rate: u32,
        n: usize,
        inputs: &[StripIn<'_>],
        outputs: &mut [BusOut<'_>],
        ext: &mut [ExtIo<'_>],
    ) {
        for e in ext.iter_mut() {
            for send in e.send.iter_mut().flatten() {
                send.fill(0.0);
            }
        }
        self.controls.rate.store(rate, Ordering::Relaxed);
        if rate != self.fx_rate && rate > 0 {
            self.fx_rate = rate;
            for fx in &mut self.strip_fx {
                fx.set_rate(rate);
            }
            for fx in &mut self.bus_fx {
                fx.set_rate(rate);
            }
        }
        let ramp_len = (rate as f32 * RAMP_SECONDS) as u32;
        let mut done = 0;
        while done < n {
            let len = (n - done).min(MAX_BLOCK);
            self.process_chunk(ramp_len, done, len, inputs, outputs, ext);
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
        ext: &mut [ExtIo<'_>],
    ) {
        let controls = Arc::clone(&self.controls);
        for (b, ctl) in controls.buses.iter().enumerate() {
            for ch in self.bus_buf[b].iter_mut().chain(self.presum[b].iter_mut()) {
                ch[..n].fill(0.0);
            }
            // Bus parameters first: a changed downmix option changes the
            // matrices the strips are about to use.
            if self.bus_fx[b].sync(&ctl.limiter, &ctl.upmix) {
                let lfe = self.bus_fx[b].lfe_to_front;
                for (s, sc) in controls.strips.iter().enumerate() {
                    self.matrix[s][b] = downmix::matrix(sc.layout, ctl.layout, lfe);
                }
            }
        }

        let buses = controls.buses.len();
        for (s, ctl) in controls.strips.iter().enumerate() {
            let nch = ctl.layout.channels();
            self.strip_gain[s].set(ctl.gain.load(), ramp_len);
            let bits = ctl.routes.load(Ordering::Relaxed);
            for b in 0..buses {
                self.route[s][b].set(if bits & (1 << b) != 0 { 1.0 } else { 0.0 }, ramp_len);
            }
            let input = inputs.get(s).copied().unwrap_or([None; MAX_CHANNELS]);
            for ch in 0..nch {
                let out = &mut self.strip_buf[ch][..n];
                match input[ch] {
                    Some(inp) => out.copy_from_slice(&inp[off..off + n]),
                    None => out.fill(0.0),
                }
            }

            // Effects, pre-fader: thresholds do not move with the fader.
            // Gate, compressor, EQ and the user plugins in the strip's order
            // (`StripControls::order`; plugins after the EQ by default). The
            // analyzer taps both sides of the dynamics stages and of the EQ
            // (front channels; mono: its one channel).
            let analyzed = controls.analyzer.strip.load(Ordering::Relaxed) == s as u32;
            let an = &controls.analyzer;
            let start_at = if analyzed { an.written.load(Ordering::Relaxed) } else { 0 };
            let fx = &mut self.strip_fx[s];
            fx.sync(&ctl.fx);
            let mut ch = chans(&mut self.strip_buf, n);
            let ch = &mut ch[..nch];
            let tap = |accum: &MeterAccum, ch: &[&mut [f32]]| {
                let (l, r) = front(ch);
                meter_lr(accum, l, r);
            };

            // User plugins run on the front pair only (other channels stay
            // dry). A chain built for another rate waits (dry) until the
            // engine rebuilds it.
            ctl.inserts.install_with(&mut self.strip_inserts[s], InsertChain::stop);
            let mut chain = self.strip_inserts[s].as_deref_mut().filter(|c| c.rate() == self.fx_rate && !c.is_empty());
            let bypass = ctl.fx_bypass.load(Ordering::Relaxed);
            // This chunk's part of the external insert ports.
            let mut io = match ext.get_mut(s) {
                Some(e) => ExtIo {
                    send: e.send.each_mut().map(|b| b.as_deref_mut().map(|b| &mut b[off..off + n])),
                    ret: e.ret.map(|b| b.map(|b| &b[off..off + n])),
                },
                None => ExtIo::default(),
            };
            let tmp = &mut self.send_buf[..n];
            let mut plugins_done = 0;
            let mut run_plugins = |upto: usize, ch: &mut [&mut [f32]], io: &mut ExtIo<'_>| {
                let Some(chain) = chain.as_deref_mut() else { return };
                let upto = upto.min(chain.len());
                if upto <= plugins_done {
                    return;
                }
                let range = plugins_done..upto;
                plugins_done = upto;
                if ch.len() >= 2 {
                    let (l, r) = ch.split_at_mut(1);
                    chain.process_range(l[0], r[0], bypass, io, range);
                } else {
                    // Mono: the plugin gets the channel twice, its left output is kept.
                    tmp.copy_from_slice(ch[0]);
                    chain.process_range(ch[0], tmp, bypass, io, range);
                }
            };
            for (stage, before) in decode_order(ctl.order.load(Ordering::Relaxed)) {
                run_plugins(before, ch, &mut io);
                match stage {
                    ChainItem::Gate => {
                        if analyzed {
                            tap(&an.dyn_in, ch);
                        }
                        fx.gate.process_multi(ch);
                        if analyzed {
                            tap(&an.dyn_mid, ch);
                        }
                    }
                    ChainItem::Comp => {
                        if analyzed {
                            tap(&an.dyn_cin, ch);
                        }
                        fx.comp.process_multi(ch);
                        if analyzed {
                            tap(&an.dyn_out, ch);
                        }
                    }
                    _ => {
                        if analyzed {
                            let (l, r) = front(ch);
                            Analyzer::push(&an.pre, start_at, l, r);
                        }
                        fx.eq.process_multi(ch);
                        if analyzed {
                            let (l, r) = front(ch);
                            Analyzer::push(&an.post, start_at, l, r);
                            an.written.store(start_at + n as u64, Ordering::Release);
                        }
                    }
                }
            }
            run_plugins(usize::MAX, ch, &mut io);

            // Ducking (BUG-047): this strip's level after its effects, before
            // its fader; a muted strip (gain target 0) lowers nothing. Sources
            // later in the loop act on their targets one chunk later.
            self.duck_gain[s] = fx.duck.detect(ch, ctl.gain.load() > 0.0);
            let mut duck = 1.0f32;
            if s < 64 {
                for (src, sc) in controls.strips.iter().enumerate() {
                    if src != s && sc.fx.duck_targets.load(Ordering::Relaxed) & (1 << s) != 0 {
                        duck = duck.min(self.duck_gain[src]);
                    }
                }
            }
            let duck_from = self.duck_applied[s];
            self.duck_applied[s] = duck;
            let duck_step = (duck - duck_from) / n as f32;

            // Strip gain: one ramp shared by all channels, times the ducking
            // gain gliding from the last chunk's value to this one.
            let start = self.strip_gain[s];
            for (c, buf) in self.strip_buf[..nch].iter_mut().enumerate() {
                let mut g = start;
                for (k, x) in buf[..n].iter_mut().enumerate() {
                    *x *= g.next() * (duck_from + duck_step * (k + 1) as f32);
                }
                if c == nch - 1 {
                    self.strip_gain[s] = g;
                }
            }
            meter(&ctl.meter, &self.strip_buf[..nch], n);

            // History for delayed sends. Always written, so switching a
            // delay on finds real audio, not silence.
            let pos = self.ring_pos;
            for (ring, src) in self.ring[s].iter_mut().zip(&self.strip_buf) {
                let first = n.min(RING_LEN - pos);
                ring[pos..pos + first].copy_from_slice(&src[..first]);
                ring[..n - first].copy_from_slice(&src[first..n]);
            }

            // Channels beyond the front pair wait for the user plugins.
            let old_side = self.cur_side[s];
            let new_side = if nch > 2 { ctl.side_delay.load(Ordering::Relaxed) } else { 0 };
            self.cur_side[s] = new_side;

            // Matrix: add the post-fader strip into every routed bus.
            for b in 0..buses {
                let bus_new = ctl.delay[b].load(Ordering::Relaxed).min(MAX_DELAY_SAMPLES as u32);
                let bus_old = self.cur_delay[s][b];
                self.cur_delay[s][b] = bus_new;
                let start = self.route[s][b];
                if start.steady() == Some(0.0) {
                    continue;
                }
                let mut end = start;
                let mut added = false;
                for i in 0..nch {
                    let (old_d, new_d) = if i >= 2 {
                        let cap = MAX_DELAY_SAMPLES as u32;
                        ((bus_old + old_side).min(cap), (bus_new + new_side).min(cap))
                    } else {
                        (bus_old, bus_new)
                    };
                    let src: &[f32] = if old_d == 0 && new_d == 0 {
                        &self.strip_buf[i][..n]
                    } else {
                        // Sample k of this chunk sits at ring[pos + k]; a delay of
                        // d samples reads d positions earlier. A changed delay
                        // crossfades old → new over the chunk (no click).
                        let ring = &self.ring[s][i];
                        let at = |k: usize, d: u32| ring[(pos + k + RING_LEN - d as usize) % RING_LEN];
                        let inv = 1.0 / n as f32;
                        for (k, x) in self.send_buf[..n].iter_mut().enumerate() {
                            *x = if old_d == new_d {
                                at(k, new_d)
                            } else {
                                let t = (k + 1) as f32 * inv;
                                at(k, old_d) * (1.0 - t) + at(k, new_d) * t
                            };
                        }
                        &self.send_buf[..n]
                    };
                    let (dsts, gains): (&mut Vec<Vec<f32>>, [f32; MAX_CHANNELS]) = match self.send[s][b] {
                        Send::PreSum => {
                            // Mono feeds both sides of the pre-sum, stereo its own side.
                            let mut g = [0.0; MAX_CHANNELS];
                            if nch == 1 {
                                g[0] = 1.0;
                                g[1] = 1.0;
                            } else {
                                g[i] = 1.0;
                            }
                            (&mut self.presum[b], g)
                        }
                        Send::Matrix => (&mut self.bus_buf[b], std::array::from_fn(|o| self.matrix[s][b][o][i])),
                    };
                    for (dst, g) in dsts.iter_mut().zip(gains) {
                        if g == 0.0 {
                            continue;
                        }
                        let mut r = start;
                        let dst = &mut dst[..n];
                        if g == 1.0 {
                            for (d, &x) in dst.iter_mut().zip(src) {
                                *d += x * r.next();
                            }
                        } else {
                            for (d, &x) in dst.iter_mut().zip(src) {
                                *d += g * x * r.next();
                            }
                        }
                        end = r;
                        added = true;
                    }
                }
                if !added {
                    // Nothing reaches this bus (e.g. only an LFE that the
                    // downmix drops): the ramp still moves on.
                    for _ in 0..n {
                        end.next();
                    }
                }
                self.route[s][b] = end;
            }
        }
        self.ring_pos = (self.ring_pos + n) % RING_LEN;

        for (b, ctl) in controls.buses.iter().enumerate() {
            let m = ctl.layout.channels();
            let fx = &mut self.bus_fx[b];
            // Upmix of the stereo pre-sum into the bus's own channels.
            if let [l, r] = &self.presum[b][..] {
                let mut out = chans(&mut self.bus_buf[b], n);
                fx.upmix.process(&l[..n], &r[..n], ctl.layout, &mut out[..m]);
            }
            self.bus_gain[b].set(ctl.gain.load(), ramp_len);
            let start = self.bus_gain[b];
            for (c, buf) in self.bus_buf[b].iter_mut().enumerate() {
                let mut g = start;
                for x in buf[..n].iter_mut() {
                    *x *= g.next();
                }
                if c == m - 1 {
                    self.bus_gain[b] = g;
                }
            }
            // Limiter, post-fader: protects whatever leaves the bus.
            if self.limiters {
                let mut out = chans(&mut self.bus_buf[b], n);
                fx.limiter.process_multi(&mut out[..m]);
            }
            meter(&ctl.meter, &self.bus_buf[b], n);
            if let Some(out) = outputs.get_mut(b) {
                for (ch, src) in self.bus_buf[b].iter().enumerate() {
                    if let Some(o) = out[ch].as_deref_mut() {
                        o[off..off + n].copy_from_slice(&src[..n]);
                    }
                }
            }
        }
    }
}

/// Front pair of a strip's channels (mono: its one channel twice).
fn front<'a>(ch: &'a [&mut [f32]]) -> (&'a [f32], &'a [f32]) {
    let l: &[f32] = ch[0];
    (l, if ch.len() > 1 { ch[1] } else { l })
}

fn meter(accum: &MeterAccum, bufs: &[Vec<f32>], n: usize) {
    for (ch, b) in bufs.iter().enumerate().take(MAX_CHANNELS) {
        accumulate(accum, ch, &b[..n]);
    }
}

fn meter_lr(accum: &MeterAccum, l: &[f32], r: &[f32]) {
    accumulate(accum, 0, l);
    accumulate(accum, 1, r);
}

fn accumulate(accum: &MeterAccum, ch: usize, b: &[f32]) {
    let mut peak = 0.0f32;
    let mut sum_sq = 0.0f64;
    for &x in b {
        peak = peak.max(x.abs());
        sum_sq += (x as f64) * (x as f64);
    }
    accum.accumulate(ch, peak, sum_sq, b.len() as u64);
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

    /// A strip's input from its channel buffers.
    fn strip_in<'a>(ch: &[&'a [f32]]) -> StripIn<'a> {
        let mut a = [None; MAX_CHANNELS];
        for (slot, c) in a.iter_mut().zip(ch) {
            *slot = Some(*c);
        }
        a
    }

    /// A bus's output into its channel buffers.
    fn bus_out(bufs: &mut [Vec<f32>]) -> BusOut<'_> {
        let mut a: BusOut = Default::default();
        for (slot, b) in a.iter_mut().zip(bufs.iter_mut()) {
            *slot = Some(b.as_mut_slice());
        }
        a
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
            let ins: Vec<StripIn> = (0..strips).map(|_| strip_in(&[input, input])).collect();
            let mut o: Vec<BusOut> = outs.iter_mut().map(|lr| bus_out(lr)).collect();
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
            let ins: Vec<StripIn> = vec![strip_in(&[chunk, chunk])];
            let mut o: Vec<BusOut> = outs.iter_mut().map(|lr| bus_out(lr)).collect();
            core.process(RATE, n, &ins, &mut o);
            a[0].extend_from_slice(&outs[0][0]);
            a[1].extend_from_slice(&outs[1][0]);
        }
        a
    }

    fn impulse_at(v: &[f32]) -> Option<usize> {
        v.iter().position(|x| x.abs() > 0.5)
    }

    /// Ducking (BUG-047): strip 0 (loud) lowers strip 1 by the depth on
    /// strip 1's bus; strip 1 never lowers itself; off or muted: no change.
    #[test]
    fn ducking_lowers_the_target_strip_by_the_depth() {
        let ctl = Arc::new(MixControls::new(2, BUSES_IN_TESTS));
        ctl.strips[0].routes.store(0b0001, Ordering::Relaxed); // source → A1
        ctl.strips[1].routes.store(0b0010, Ordering::Relaxed); // target → A2
        let duck = lm_protocol::DuckParams { enabled: true, threshold_db: -30.0, depth_db: -12.0, attack_ms: 5.0, release_ms: 100.0, targets: Vec::new() };
        ctl.strips[0].fx.duck.publish(&super::super::fx::encode_duck(&duck));
        ctl.strips[0].fx.duck_targets.store(0b10, Ordering::Relaxed);
        let mut core = plain(ctl.clone());
        let input = sine(0.5, 1024);
        let outs = run(&mut core, 2, &input, 20); // ~430 ms
        let (a1, a2) = (db(peak(&outs[0][0])), db(peak(&outs[1][0])));
        assert!((a1 - db(0.5)).abs() < 0.1, "source untouched: {a1}");
        assert!((a2 - (db(0.5) - 12.0)).abs() < 0.3, "target lowered by 12 dB: {a2}");
        // Source muted: the target comes back.
        ctl.strips[0].gain.store(0.0);
        let outs = run(&mut core, 2, &input, 40);
        assert!((db(peak(&outs[1][0])) - db(0.5)).abs() < 0.2, "released after mute");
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
        let ins: Vec<StripIn> = vec![[None; MAX_CHANNELS]];
        let mut buf = vec![1.0f32; 256];
        let mut first: BusOut = Default::default();
        first[0] = Some(buf.as_mut_slice());
        let mut outs: Vec<BusOut> = vec![first, Default::default()];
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

    /// Gate, compressor and EQ run where `order` puts them among the
    /// plugins: a −12 dB plugin before the gate closes it, after it not.
    #[test]
    fn built_ins_run_where_the_order_puts_them() {
        use super::super::fx::encode_gate;
        use super::super::inserts::tests::{flags, Gain};
        use super::super::inserts::Insert;
        use lm_protocol::GateParams;
        let ctl = Arc::new(MixControls::new(1, BUSES_IN_TESTS));
        ctl.strips[0].routes.store(0b0001, Ordering::Relaxed);
        let mut core = plain(ctl.clone());
        let gate = GateParams { enabled: true, threshold_db: -15.0, range_db: -60.0, ..GateParams::default() };
        ctl.strips[0].fx.gate.publish(&encode_gate(&gate));
        let chain = Box::new(InsertChain::new(RATE, vec![(Box::new(Gain(0.25)) as Box<dyn Insert>, flags(true))]));
        ctl.strips[0].inserts.offer(chain).ok().unwrap();
        let input = sine(0.5, 4800); // −6.02 dBFS
        let a1 = |core: &mut MixCore| db(peak(&run(core, 1, &input, 10)[0][0][2400..]));
        assert_eq!(decode_order(DEFAULT_ORDER), [(ChainItem::Gate, 0), (ChainItem::Comp, 0), (ChainItem::Eq, 0)]);
        let open = a1(&mut core);
        assert!((open - -18.06).abs() < 0.1, "gate (open at −6 dB), then −12 dB: {open:.2}");

        // Plugin first: −18 dB reach the gate, below its −15 dB threshold.
        ctl.strips[0].order.store(encode_order([(ChainItem::Gate, 1), (ChainItem::Comp, 1), (ChainItem::Eq, 1)]), Ordering::Relaxed);
        let closed = a1(&mut core);
        assert!(closed < -70.0, "plugin, then the closed gate: {closed:.2}");

        // Counts beyond the chain are clamped (a chain not installed yet).
        ctl.strips[0].order.store(encode_order([(ChainItem::Eq, 7), (ChainItem::Gate, 9), (ChainItem::Comp, 9)]), Ordering::Relaxed);
        let late = a1(&mut core);
        assert!(late < -70.0, "{late:.2}");
    }

    #[test]
    fn process_reports_the_graph_rate() {
        let ctl = Arc::new(MixControls::new(1, BUSES_IN_TESTS));
        let mut core = plain(ctl.clone());
        run(&mut core, 1, &sine(0.5, 256), 1);
        assert_eq!(ctl.rate.load(Ordering::Relaxed), RATE);
    }

    // ---- surround (docs/PlanMehrkanal.md, Phase 2) -------------------------

    use lm_protocol::{Channel, ChannelLayout as L, UpmixMethod, UpmixParams};

    /// Run one cycle of `n` samples, every strip routed to every bus, strip
    /// `s` fed `inputs[s]` (one buffer per channel of its layout); returns
    /// the bus outputs `[bus][channel]`.
    fn run_layouts(core: &mut MixCore, inputs: &[Vec<Vec<f32>>], cycles: usize) -> Vec<Vec<Vec<f32>>> {
        let n = inputs[0][0].len();
        let layouts: Vec<L> = core.controls().buses.iter().map(|b| b.layout).collect();
        let mut outs: Vec<Vec<Vec<f32>>> = layouts.iter().map(|l| vec![vec![0.0; n]; l.channels()]).collect();
        for _ in 0..cycles {
            let ins: Vec<StripIn> = inputs
                .iter()
                .map(|chs| {
                    let refs: Vec<&[f32]> = chs.iter().map(|c| c.as_slice()).collect();
                    strip_in(&refs)
                })
                .collect();
            let mut o: Vec<BusOut> = outs.iter_mut().map(|b| bus_out(b)).collect();
            core.process(RATE, n, &ins, &mut o);
        }
        outs
    }

    fn surround_core(strips: &[L], buses: &[L], upmix: Option<UpmixParams>) -> MixCore {
        let ctl = Arc::new(MixControls::with_layouts(strips, buses));
        for s in &ctl.strips {
            s.routes.store((1 << buses.len()) - 1, Ordering::Relaxed);
        }
        if let Some(u) = upmix {
            for b in &ctl.buses {
                b.upmix.publish(&super::super::fx::encode_upmix(&u));
            }
        }
        plain(ctl)
    }

    fn ch(bus: &[Vec<f32>], layout: L, c: Channel) -> &[f32] {
        &bus[layout.index_of(c).unwrap()]
    }

    /// Stereo strip into a 5.1 bus, for every upmix method: the fronts are
    /// the strip itself; centre, LFE and surrounds follow the method.
    #[test]
    fn stereo_into_five_one_follows_the_upmix_method() {
        let n = 4800;
        let l = sine(0.5, n);
        let r: Vec<f32> = l.iter().map(|x| -x).collect(); // out of phase: PSD sends it back
        for method in [UpmixMethod::Off, UpmixMethod::Copy, UpmixMethod::Simple, UpmixMethod::Psd] {
            let p = UpmixParams { method, ..UpmixParams::default() };
            let mut core = surround_core(&[L::Stereo], &[L::S5_1], Some(p));
            let out = run_layouts(&mut core, &[vec![l.clone(), r.clone()]], 3);
            let bus = &out[0];
            assert_eq!(ch(bus, L::S5_1, Channel::FL), &l[..], "{method:?}");
            assert_eq!(ch(bus, L::S5_1, Channel::FR), &r[..], "{method:?}");
            let rear = peak(ch(bus, L::S5_1, Channel::RL));
            let centre = peak(ch(bus, L::S5_1, Channel::FC));
            match method {
                UpmixMethod::Off => assert_eq!((rear, centre), (0.0, 0.0)),
                // −3 dB surround copies of L.
                UpmixMethod::Copy | UpmixMethod::Simple => {
                    assert!((db(rear) - (-6.02 - 3.0)).abs() < 0.1, "{method:?} rear {}", db(rear));
                    assert_eq!(centre, 0.0, "L + R = 0");
                }
                // (L − R)/2 = L behind, −3 dB.
                UpmixMethod::Psd => {
                    assert!((db(rear) - (-6.02 - 3.0)).abs() < 0.2, "psd rear {}", db(rear));
                    assert_eq!(centre, 0.0);
                }
            }
        }
    }

    /// Two stereo strips share one pre-sum: the bus upmixes their sum.
    #[test]
    fn stereo_strips_are_upmixed_once_as_a_sum() {
        let n = 4800;
        let a = sine(0.25, n);
        let p = UpmixParams { method: UpmixMethod::Copy, surround_db: 0.0, ..UpmixParams::default() };
        let mut core = surround_core(&[L::Stereo, L::Stereo], &[L::S5_1], Some(p));
        // 6 × 100 ms: the surrounds have glided in from "off" (20 ms time constant).
        let out = run_layouts(&mut core, &[vec![a.clone(), a.clone()], vec![a.clone(), a.clone()]], 6);
        let rl = ch(&out[0], L::S5_1, Channel::RL);
        assert!(rl.iter().zip(&a).all(|(x, y)| (x - 2.0 * y).abs() < 1e-6));
        // A mono strip feeds both sides of the pre-sum.
        let mut core = surround_core(&[L::Mono], &[L::S5_1], Some(p));
        let out = run_layouts(&mut core, &[vec![a.clone()]], 6);
        assert_eq!(ch(&out[0], L::S5_1, Channel::FL), &a[..]);
        assert_eq!(ch(&out[0], L::S5_1, Channel::RR), &a[..]);
    }

    /// 5.1 strip into a stereo bus: BS.775 downmix; the LFE only with the
    /// bus's downmix option (−10 dB), which applies at run time.
    #[test]
    fn five_one_into_stereo_is_downmixed() {
        let n = 4800;
        let s = sine(0.25, n);
        let z = vec![0.0; n];
        // Only FC and LFE carry signal.
        let input = vec![z.clone(), z.clone(), s.clone(), s.clone(), z.clone(), z.clone()];
        let mut core = surround_core(&[L::S5_1], &[L::Stereo], None);
        let out = run_layouts(&mut core, std::slice::from_ref(&input), 3);
        let fl = db(peak(&out[0][0]));
        assert!((fl - (-12.04 - 3.01)).abs() < 0.05, "centre at −3 dB: {fl}");
        assert_eq!(out[0][0], out[0][1]);

        let ctl = core.controls();
        ctl.buses[0].upmix.publish(&super::super::fx::encode_upmix(&UpmixParams { downmix_lfe: true, ..UpmixParams::default() }));
        let out = run_layouts(&mut core, &[input], 3);
        let with_lfe = db(peak(&out[0][0]));
        let want = 20.0 * (0.25 * (std::f32::consts::FRAC_1_SQRT_2 + 0.316_227_77)).log10();
        assert!((with_lfe - want).abs() < 0.05, "LFE folded in: {with_lfe} vs {want}");
    }

    /// Same layout: every channel lands on its own position, untouched.
    #[test]
    fn five_one_into_five_one_is_one_to_one() {
        let n = 1024;
        let input: Vec<Vec<f32>> = (0..6).map(|c| vec![(c + 1) as f32 * 0.1; n]).collect();
        let p = UpmixParams { method: UpmixMethod::Psd, ..UpmixParams::default() };
        let mut core = surround_core(&[L::S5_1], &[L::S5_1, L::Stereo], Some(p));
        let out = run_layouts(&mut core, std::slice::from_ref(&input), 2);
        assert_eq!(out[0], input, "no upmix on a native 5.1 strip");
        assert_eq!(out[1].len(), 2);
    }

    /// Layouts change the node's port count, metering and the bus's
    /// channel count; the stereo strip keeps its meters on channels 0/1.
    #[test]
    fn meters_cover_every_channel_of_a_surround_bus() {
        let n = 4800;
        let a = sine(0.5, n);
        let p = UpmixParams { method: UpmixMethod::Copy, ..UpmixParams::default() };
        let mut core = surround_core(&[L::Stereo], &[L::S7_1], Some(p));
        run_layouts(&mut core, &[vec![a.clone(), a]], 2);
        let (main, extra) = core.controls().buses[0].meter.drain_layout(8);
        assert!((main[0] - (-6.02)).abs() < 0.1);
        assert_eq!(extra.len(), 6);
        let [fc, lfe, rl, ..] = [extra[0], extra[1], extra[2], extra[3]];
        assert!(fc[0] < -80.0 && lfe[0] < -80.0, "copy: no centre/LFE");
        assert!((rl[0] - (-9.03)).abs() < 0.1, "RL {rl:?}");
    }

    /// User plugins run on FL/FR only: the other channels of a surround
    /// strip are delayed by their latency, on top of any SYNC delay.
    #[test]
    fn side_channels_wait_for_the_plugin_latency() {
        let n = 512;
        let mut core = surround_core(&[L::S5_1], &[L::S5_1], None);
        core.controls().strips[0].side_delay.store(100, Ordering::Relaxed);
        core.controls().strips[0].delay[0].store(20, Ordering::Relaxed);
        let mut impulse = vec![0.0; n];
        impulse[10] = 1.0;
        let input = vec![impulse; 6];
        // The first cycle crossfades from no delay to the new one; the second is steady.
        let out = run_layouts(&mut core, std::slice::from_ref(&input), 2);
        let at = |c: Channel| ch(&out[0], L::S5_1, c).iter().position(|x| *x > 0.5);
        assert_eq!(at(Channel::FL), Some(30), "front: SYNC only");
        assert_eq!(at(Channel::FR), Some(30));
        assert_eq!(at(Channel::FC), Some(130), "side: SYNC + plugin latency");
        assert_eq!(at(Channel::RR), Some(130));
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
