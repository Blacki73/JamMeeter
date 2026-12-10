//! User plugin chains per strip (docs/PlanEigenePlugins.md, step 2).
//!
//! Each strip has its own [`Mailbox`]: the engine thread builds a new
//! [`InsertChain`] (instantiating plugins allocates and touches disk) and
//! offers it; the RT callback installs it at the start of a cycle and parks
//! the chain it replaced, which the engine then collects and drops. RT never
//! allocates or frees, and no other strip is touched — changing the plugins
//! of one strip is inaudible on every other strip.
//!
//! Switching a plugin on or off needs no rebuild: each slot crossfades
//! between its dry input and its output over [`FADE_MS`]. The FX bypass of
//! the whole chain uses the same fades. A slot whose output turns non-finite
//! (NaN/Inf) is replaced by its input and flags a fault for the engine.
//!
//! Every running slot is timed (`Instant`, i.e. vDSO `clock_gettime`, RT-safe)
//! against the length of the audio it processed; the engine reads the load
//! at 30 Hz and switches off a plugin that keeps overrunning
//! ([`OVERLOAD`]).

use std::sync::atomic::{AtomicBool, AtomicI32, AtomicPtr, AtomicU32, AtomicUsize, Ordering};
use std::time::Instant;
use std::sync::Arc;

use super::dsp::MAX_BLOCK;

/// Crossfade when a plugin is switched on or off.
pub const FADE_MS: f32 = 10.0;

/// Share of the audio's duration one plugin may take (one run over a block
/// of n samples may last at most this × n / rate).
pub const OVERLOAD: f32 = 0.5;

/// One stereo processor in a chain. RT-safe `run`: no allocation, no locks.
pub trait Insert {
    /// Process `n ≤ MAX_BLOCK` samples from `input` into `output`.
    fn run(&mut self, input: [&[f32]; 2], output: [&mut [f32]; 2], n: usize);

    /// RT, every cycle the slot is fully off (not run): a CLAP plugin takes
    /// parameter changes and stops processing here.
    fn idle(&mut self) {}

    /// RT, when the chain is taken out (CLAP: `stop_processing` belongs to
    /// the audio thread).
    fn stop(&mut self) {}
}

impl Insert for lm_host::Plugin {
    fn run(&mut self, input: [&[f32]; 2], output: [&mut [f32]; 2], n: usize) {
        lm_host::Plugin::run(self, input, output, n);
    }
}

impl Insert for lm_host::clap::ClapPlugin {
    fn run(&mut self, input: [&[f32]; 2], output: [&mut [f32]; 2], n: usize) {
        lm_host::clap::ClapPlugin::run(self, input, output, n);
    }

    fn idle(&mut self) {
        lm_host::clap::ClapPlugin::idle(self);
    }

    fn stop(&mut self) {
        lm_host::clap::ClapPlugin::stop(self);
    }
}

/// Flags shared between the engine (writer of `enabled`, reader of `fault`)
/// and the RT side.
#[derive(Default)]
pub struct SlotFlags {
    pub enabled: AtomicBool,
    pub fault: AtomicBool,
    /// Highest load (f32 bits: run time / audio time) since the engine last
    /// took it. Non-negative floats order like their bits, so `fetch_max`.
    pub load_peak: AtomicU32,
    /// Runs above [`OVERLOAD`] since the engine last took them.
    pub overruns: AtomicU32,
}

impl SlotFlags {
    /// Engine: take (and reset) the peak load and the overrun count.
    pub fn take_load(&self) -> (f32, u32) {
        (
            f32::from_bits(self.load_peak.swap(0, Ordering::Relaxed)),
            self.overruns.swap(0, Ordering::Relaxed),
        )
    }

    fn record(&self, load: f32) {
        self.load_peak.fetch_max(load.max(0.0).to_bits(), Ordering::Relaxed);
        if load > OVERLOAD {
            self.overruns.fetch_add(1, Ordering::Relaxed);
        }
    }
}

/// One strip's external insert ports for the current chunk (see
/// [`External`]). Empty when the strip has none.
#[derive(Default)]
pub struct ExtIo<'a> {
    /// `insert.<id>.send.FL/FR`, this chunk's part.
    pub send: [Option<&'a mut [f32]>; 2],
    /// `insert.<id>.return.FL/FR`, this chunk's part.
    pub ret: [Option<&'a [f32]>; 2],
}

/// Shared between the engine and an external insert slot.
pub struct ExternalCtl {
    /// Engine: something is linked to the return ports. Without, the slot
    /// passes its input on instead of the (silent) return.
    pub connected: AtomicBool,
    /// Engine: the round trip in samples (for SYNC, read by the engine).
    pub latency: AtomicU32,
    /// Engine sets it to ask for a measurement, RT takes it.
    pub ping: AtomicBool,
    /// RT: result of the last measurement: [`PING_NONE`], [`PING_FAILED`]
    /// or the round trip in samples.
    pub result: AtomicI32,
}

pub const PING_NONE: i32 = -1;
pub const PING_FAILED: i32 = -2;

impl Default for ExternalCtl {
    fn default() -> Self {
        Self {
            connected: AtomicBool::new(false),
            latency: AtomicU32::new(0),
            ping: AtomicBool::new(false),
            result: AtomicI32::new(PING_NONE),
        }
    }
}

/// Samples per channel a [`ReturnRing`] holds (power of two, ≥ 2 × the
/// largest quantum PipeWire uses, 8192).
pub const RING_LEN: usize = 32_768;

/// The return of an external insert on its way from the return node
/// `lm.return` to the engine (docs/PlanSendReturn.md).
///
/// The return does not come straight back into `lm.engine`: a program made of
/// two nodes (a sink and a source, e.g. pw-loopback, filter-chain) hides the
/// loop from PipeWire, and the graph stopped dead when it closed (measured
/// 2026-12-10). The return node is a dead end instead; it writes here, the
/// engine reads one cycle later. One writer, one reader, no locks, no
/// allocation after `new`.
pub struct ReturnRing {
    buf: Vec<Box<[AtomicU32]>>,
    /// Samples written / read so far (wrapping counters).
    write: AtomicUsize,
    read: AtomicUsize,
}

impl Default for ReturnRing {
    /// Stereo.
    fn default() -> Self {
        Self::new(2)
    }
}

impl ReturnRing {
    pub fn new(channels: usize) -> Self {
        let ch = || (0..RING_LEN).map(|_| AtomicU32::new(0)).collect::<Box<[_]>>();
        Self { buf: (0..channels).map(|_| ch()).collect(), write: AtomicUsize::new(0), read: AtomicUsize::new(0) }
    }

    pub fn channels(&self) -> usize {
        self.buf.len()
    }

    /// Return node (RT): append one cycle, one slice per channel (missing
    /// channels stay silent). Dropped when the reader fell too far behind
    /// (it is not running).
    pub fn push(&self, input: &[&[f32]]) {
        let Some(n) = input.iter().map(|c| c.len()).min() else { return };
        let w = self.write.load(Ordering::Relaxed);
        let r = self.read.load(Ordering::Acquire);
        if w.wrapping_sub(r) + n > RING_LEN {
            return;
        }
        for (c, buf) in self.buf.iter().enumerate() {
            match input.get(c) {
                Some(inp) => {
                    for (i, &x) in inp[..n].iter().enumerate() {
                        buf[(w + i) % RING_LEN].store(x.to_bits(), Ordering::Relaxed);
                    }
                }
                None => {
                    for i in 0..n {
                        buf[(w + i) % RING_LEN].store(0, Ordering::Relaxed);
                    }
                }
            }
        }
        self.write.store(w.wrapping_add(n), Ordering::Release);
    }

    /// Engine (RT): take `out[c].len()` samples. False (and nothing taken)
    /// while fewer are there; a backlog of more than two cycles is skipped
    /// (the two nodes ran under different clocks for a while).
    pub fn pop(&self, out: &mut [&mut [f32]]) -> bool {
        let Some(n) = out.iter().map(|c| c.len()).min() else { return false };
        let w = self.write.load(Ordering::Acquire);
        let mut r = self.read.load(Ordering::Relaxed);
        let avail = w.wrapping_sub(r);
        if avail < n {
            return false;
        }
        if avail > 3 * n {
            r = w.wrapping_sub(n);
        }
        for (o, buf) in out.iter_mut().zip(&self.buf) {
            for (i, x) in o[..n].iter_mut().enumerate() {
                *x = f32::from_bits(buf[(r + i) % RING_LEN].load(Ordering::Relaxed));
            }
        }
        self.read.store(r.wrapping_add(n), Ordering::Release);
        true
    }
}

/// Silence before the measuring click (s): what the host still returns of
/// the program material dies away first.
const PING_QUIET_S: f32 = 0.25;
/// How long the return is watched after the click (s).
const PING_LISTEN_S: f32 = 1.0;
/// Below this the return counts as silent (no host behind the ports).
const PING_MIN_PEAK: f32 = 1e-3;

/// A measurement in progress: `pos` counts samples from its start.
struct Ping {
    pos: u32,
    click_at: u32,
    end: u32,
    peak: f32,
    peak_at: u32,
}

/// The external insert (docs/PlanSendReturn.md): sends the slot's input to
/// another program and plays what comes back. The return arrives at least
/// one cycle late (PipeWire breaks the loop through the program there).
pub struct External {
    ctl: Arc<ExternalCtl>,
    rate: u32,
    ping: Option<Ping>,
}

impl External {
    pub fn new(ctl: Arc<ExternalCtl>, rate: u32) -> Self {
        Self { ctl, rate: rate.max(1), ping: None }
    }

    /// RT: `input` → send, return (or `input`) → `output`.
    fn run(&mut self, io: &mut ExtIo<'_>, input: [&[f32]; 2], output: [&mut [f32]; 2], n: usize) {
        if self.ping.is_none() && self.ctl.ping.swap(false, Ordering::Relaxed) {
            let quiet = (PING_QUIET_S * self.rate as f32) as u32;
            self.ping = Some(Ping { pos: 0, click_at: quiet, end: quiet + (PING_LISTEN_S * self.rate as f32) as u32, peak: 0.0, peak_at: 0 });
        }
        let [ol, or] = output;
        if let Some(p) = &mut self.ping {
            // Measuring: the click goes out, the dry input is heard.
            for send in io.send.iter_mut().flatten() {
                for (i, x) in send[..n].iter_mut().enumerate() {
                    *x = if p.pos + i as u32 == p.click_at { 1.0 } else { 0.0 };
                }
            }
            for i in 0..n {
                let at = p.pos + i as u32;
                if at < p.click_at {
                    continue;
                }
                let v = io.ret.iter().flatten().map(|r| r[i].abs()).fold(0.0f32, f32::max);
                if v > p.peak {
                    p.peak = v;
                    p.peak_at = at - p.click_at;
                }
            }
            p.pos += n as u32;
            if p.pos >= p.end {
                let result = if p.peak >= PING_MIN_PEAK { p.peak_at as i32 } else { PING_FAILED };
                self.ctl.result.store(result, Ordering::Relaxed);
                self.ping = None;
            }
            ol[..n].copy_from_slice(&input[0][..n]);
            or[..n].copy_from_slice(&input[1][..n]);
            return;
        }
        for (c, send) in io.send.iter_mut().enumerate() {
            if let Some(send) = send {
                send[..n].copy_from_slice(&input[c][..n]);
            }
        }
        let back = self.ctl.connected.load(Ordering::Relaxed);
        for (c, out) in [ol, or].into_iter().enumerate() {
            match io.ret[c] {
                Some(r) if back => out[..n].copy_from_slice(&r[..n]),
                _ => out[..n].copy_from_slice(&input[c][..n]),
            }
        }
    }
}

/// What a slot runs.
pub enum SlotKind {
    Plugin(Box<dyn Insert>),
    External(External),
}

impl From<Box<dyn Insert>> for SlotKind {
    fn from(insert: Box<dyn Insert>) -> Self {
        SlotKind::Plugin(insert)
    }
}

struct Slot {
    insert: SlotKind,
    flags: Arc<SlotFlags>,
    /// Current wet share, 0 = dry (off) … 1 = wet (on).
    mix: f32,
}

/// The user plugins of one strip, built for one sample rate.
pub struct InsertChain {
    rate: u32,
    slots: Vec<Slot>,
    /// Mix change per sample for a [`FADE_MS`] fade.
    step: f32,
    dry: [Vec<f32>; 2],
    wet: [Vec<f32>; 2],
}

impl InsertChain {
    /// Engine thread: allocates the work buffers. Slots start at their
    /// current `enabled` without a fade (a new chain replaces the old one at
    /// once; the plugins themselves start from silence).
    pub fn new<K: Into<SlotKind>>(rate: u32, inserts: Vec<(K, Arc<SlotFlags>)>) -> Self {
        let slots = inserts
            .into_iter()
            .map(|(insert, flags)| {
                let mix = if flags.enabled.load(Ordering::Relaxed) { 1.0 } else { 0.0 };
                Slot { insert: insert.into(), flags, mix }
            })
            .collect();
        Self {
            rate,
            slots,
            step: 1.0 / (FADE_MS * 0.001 * rate.max(1) as f32),
            dry: [vec![0.0; MAX_BLOCK], vec![0.0; MAX_BLOCK]],
            wet: [vec![0.0; MAX_BLOCK], vec![0.0; MAX_BLOCK]],
        }
    }

    pub fn rate(&self) -> u32 {
        self.rate
    }

    /// RT: the chain is being replaced; its plugins stop processing.
    pub fn stop(&mut self) {
        for slot in &mut self.slots {
            if let SlotKind::Plugin(p) = &mut slot.insert {
                p.stop();
            }
        }
    }

    pub fn len(&self) -> usize {
        self.slots.len()
    }

    pub fn is_empty(&self) -> bool {
        self.slots.is_empty()
    }

    /// RT: run the chain in place over `l`/`r` (`len ≤ MAX_BLOCK`).
    /// `bypass` fades every slot to dry.
    pub fn process(&mut self, l: &mut [f32], r: &mut [f32], bypass: bool) {
        self.process_io(l, r, bypass, &mut ExtIo::default());
    }

    /// [`Self::process`] with the strip's external insert ports.
    pub fn process_io(&mut self, l: &mut [f32], r: &mut [f32], bypass: bool, io: &mut ExtIo<'_>) {
        let len = self.slots.len();
        self.process_range(l, r, bypass, io, 0..len);
    }

    /// Run only the slots in `range` (the built-in effects may sit between
    /// them, `StripControls::order`).
    pub fn process_range(&mut self, l: &mut [f32], r: &mut [f32], bypass: bool, io: &mut ExtIo<'_>, range: std::ops::Range<usize>) {
        let n = l.len().min(r.len()).min(MAX_BLOCK);
        let step = self.step;
        let end = range.end.min(self.slots.len());
        let start = range.start.min(end);
        for slot in &mut self.slots[start..end] {
            let target = if !bypass && slot.flags.enabled.load(Ordering::Relaxed) { 1.0 } else { 0.0 };
            if slot.mix == 0.0 && target == 0.0 {
                if let SlotKind::Plugin(p) = &mut slot.insert {
                    p.idle();
                }
                continue; // fully off: the plugin does not run (an external insert sends silence)
            }
            let [dl, dr] = &mut self.dry;
            dl[..n].copy_from_slice(&l[..n]);
            dr[..n].copy_from_slice(&r[..n]);
            let [wl, wr] = &mut self.wet;
            let t0 = Instant::now();
            match &mut slot.insert {
                SlotKind::Plugin(p) => p.run([&dl[..n], &dr[..n]], [&mut wl[..n], &mut wr[..n]], n),
                SlotKind::External(e) => e.run(io, [&dl[..n], &dr[..n]], [&mut wl[..n], &mut wr[..n]], n),
            }
            if n > 0 {
                slot.flags.record(t0.elapsed().as_secs_f32() * self.rate as f32 / n as f32);
            }

            if !wl[..n].iter().chain(&wr[..n]).all(|x| x.is_finite()) {
                // Keep the dry signal, switch the slot off, tell the engine.
                slot.flags.enabled.store(false, Ordering::Relaxed);
                slot.flags.fault.store(true, Ordering::Relaxed);
                slot.mix = 0.0;
                continue;
            }

            if slot.mix == 1.0 && target == 1.0 {
                l[..n].copy_from_slice(&wl[..n]);
                r[..n].copy_from_slice(&wr[..n]);
                continue;
            }
            let mut m = slot.mix;
            for i in 0..n {
                m = if target > m { (m + step).min(1.0) } else { (m - step).max(0.0) };
                l[i] = dl[i] + (wl[i] - dl[i]) * m;
                r[i] = dr[i] + (wr[i] - dr[i]) * m;
            }
            slot.mix = m;
        }
    }
}

/// Engine side of the load measurement for one slot, fed every 30 Hz tick
/// with [`SlotFlags::take_load`].
#[derive(Debug, Default, Clone, Copy)]
pub struct LoadWatch {
    /// Highest load since the last report.
    pub peak: f32,
    /// +1 per tick with an overrun, −1 per tick without.
    strikes: u32,
}

impl LoadWatch {
    /// Ticks with overruns (net) before a plugin is switched off: ~0.5 s of a
    /// plugin that keeps overrunning. Single spikes (page faults, the first
    /// run, preemption) never get there.
    pub const STRIKES: u32 = 15;

    /// Returns true when the plugin must be switched off.
    pub fn tick(&mut self, (peak, overruns): (f32, u32)) -> bool {
        self.peak = self.peak.max(peak);
        self.strikes = if overruns > 0 { self.strikes + 1 } else { self.strikes.saturating_sub(1) };
        if self.strikes >= Self::STRIKES {
            self.strikes = 0;
            return true;
        }
        false
    }

    /// The peak since the last call (for the GUI), reset.
    pub fn take_peak(&mut self) -> f32 {
        std::mem::take(&mut self.peak)
    }
}

/// Hand-over of one boxed value from the engine thread to the RT thread and
/// back (see module docs).
pub struct Mailbox<T> {
    incoming: AtomicPtr<T>,
    retired: AtomicPtr<T>,
}

impl<T> Default for Mailbox<T> {
    fn default() -> Self {
        Self { incoming: AtomicPtr::new(std::ptr::null_mut()), retired: AtomicPtr::new(std::ptr::null_mut()) }
    }
}

impl<T> Mailbox<T> {
    /// Engine side. Fails (returning the value) while an earlier offer is pending.
    pub fn offer(&self, value: Box<T>) -> Result<(), Box<T>> {
        let ptr = Box::into_raw(value);
        match self.incoming.compare_exchange(std::ptr::null_mut(), ptr, Ordering::AcqRel, Ordering::Acquire) {
            Ok(_) => Ok(()),
            // SAFETY: ptr came from Box::into_raw above and was not published.
            Err(_) => Err(unsafe { Box::from_raw(ptr) }),
        }
    }

    /// Engine side: a value the RT thread has replaced, to be dropped here.
    pub fn collect(&self) -> Option<Box<T>> {
        let ptr = self.retired.swap(std::ptr::null_mut(), Ordering::AcqRel);
        // SAFETY: only Box::into_raw pointers are ever stored, and swap hands
        // ownership to exactly one caller.
        (!ptr.is_null()).then(|| unsafe { Box::from_raw(ptr) })
    }

    /// Engine side: an offer the RT thread has not picked up yet.
    pub fn is_pending(&self) -> bool {
        !self.incoming.load(Ordering::Acquire).is_null()
    }

    /// RT side: swap in a pending value, if any and if `retired` is free.
    /// Never allocates or frees.
    pub fn install(&self, current: &mut Option<Box<T>>) {
        self.install_with(current, |_| {});
    }

    /// [`Self::install`], calling `retire` (RT) on the value it replaces.
    pub fn install_with(&self, current: &mut Option<Box<T>>, retire: impl FnOnce(&mut T)) {
        if !self.retired.load(Ordering::Acquire).is_null() {
            return; // the engine has not collected the previous one yet
        }
        let ptr = self.incoming.swap(std::ptr::null_mut(), Ordering::AcqRel);
        if ptr.is_null() {
            return;
        }
        // SAFETY: see `collect`.
        let new = unsafe { Box::from_raw(ptr) };
        if let Some(mut old) = current.replace(new) {
            retire(&mut old);
            self.retired.store(Box::into_raw(old), Ordering::Release);
        }
    }
}

impl<T> Drop for Mailbox<T> {
    fn drop(&mut self) {
        for slot in [&self.incoming, &self.retired] {
            let ptr = slot.swap(std::ptr::null_mut(), Ordering::AcqRel);
            if !ptr.is_null() {
                // SAFETY: see `collect`.
                drop(unsafe { Box::from_raw(ptr) });
            }
        }
    }
}

// SAFETY: the pointers are only handed over through the atomics; each value
// is owned by exactly one side at a time.
unsafe impl<T> Send for Mailbox<T> {}
unsafe impl<T> Sync for Mailbox<T> {}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Test insert: multiplies by `gain`, or emits NaN.
    pub struct Gain(pub f32);

    impl Insert for Gain {
        fn run(&mut self, input: [&[f32]; 2], output: [&mut [f32]; 2], n: usize) {
            let [ol, or] = output;
            for i in 0..n {
                ol[i] = input[0][i] * self.0;
                or[i] = input[1][i] * self.0;
            }
        }
    }

    pub fn flags(on: bool) -> Arc<SlotFlags> {
        let f = Arc::new(SlotFlags::default());
        f.enabled.store(on, Ordering::Relaxed);
        f
    }

    fn chain(gains: &[(f32, bool)]) -> (InsertChain, Vec<Arc<SlotFlags>>) {
        let fl: Vec<Arc<SlotFlags>> = gains.iter().map(|(_, on)| flags(*on)).collect();
        let inserts = gains.iter().zip(&fl).map(|((g, _), f)| (Box::new(Gain(*g)) as Box<dyn Insert>, f.clone())).collect();
        (InsertChain::new(48_000, inserts), fl)
    }

    fn run(c: &mut InsertChain, v: f32, n: usize, bypass: bool) -> Vec<f32> {
        let mut l = vec![v; n];
        let mut r = vec![v; n];
        c.process(&mut l, &mut r, bypass);
        l
    }

    /// Test insert that takes `ms` per run (a plugin too slow for real time).
    struct Slow(f32);

    impl Insert for Slow {
        fn run(&mut self, input: [&[f32]; 2], output: [&mut [f32]; 2], n: usize) {
            std::thread::sleep(std::time::Duration::from_secs_f32(self.0 / 1000.0));
            let [ol, or] = output;
            ol[..n].copy_from_slice(&input[0][..n]);
            or[..n].copy_from_slice(&input[1][..n]);
        }
    }

    /// External insert in a chain with a gain plugin after it.
    fn external_chain() -> (InsertChain, Arc<ExternalCtl>) {
        let ctl = Arc::new(ExternalCtl::default());
        let c = InsertChain::new(
            48_000,
            vec![
                (SlotKind::External(External::new(ctl.clone(), 48_000)), flags(true)),
                (SlotKind::Plugin(Box::new(Gain(2.0))), flags(true)),
            ],
        );
        (c, ctl)
    }

    #[test]
    fn return_ring_hands_cycles_over_in_order() {
        let ring = ReturnRing::default();
        let (mut l, mut r) = (vec![0.0f32; 4], vec![0.0f32; 4]);
        assert!(!ring.pop(&mut [&mut l, &mut r]), "empty");
        ring.push(&[&[1.0, 2.0, 3.0, 4.0], &[5.0, 6.0, 7.0, 8.0]]);
        assert!(ring.pop(&mut [&mut l, &mut r]));
        assert_eq!((l.as_slice(), r.as_slice()), (&[1.0, 2.0, 3.0, 4.0][..], &[5.0, 6.0, 7.0, 8.0][..]));
        assert!(!ring.pop(&mut [&mut l, &mut r]), "taken");
        // A backlog of more than two cycles: only the newest is played.
        for k in 0..5 {
            let v = k as f32;
            ring.push(&[&[v; 4], &[v; 4]]);
        }
        assert!(ring.pop(&mut [&mut l, &mut r]));
        assert_eq!(l, [4.0; 4]);
        // Across the wrap-around.
        for k in 0..(RING_LEN / 4 + 3) {
            let v = k as f32;
            ring.push(&[&[v; 4], &[-v; 4]]);
            assert!(ring.pop(&mut [&mut l, &mut r]));
            assert_eq!((l[3], r[0]), (v, -v));
        }
    }

    #[test]
    fn external_insert_sends_its_input_and_plays_the_return() {
        let (mut c, ctl) = external_chain();
        let n = 64;
        let ret = vec![0.25f32; n];
        let (mut sl, mut sr) = (vec![0.0f32; n], vec![0.0f32; n]);
        let go = |c: &mut InsertChain, sl: &mut [f32], sr: &mut [f32]| {
            let (mut l, mut r) = (vec![0.5f32; n], vec![0.5f32; n]);
            let mut io = ExtIo { send: [Some(sl), Some(sr)], ret: [Some(&ret), Some(&ret)] };
            c.process_io(&mut l, &mut r, false, &mut io);
            (l[n - 1], r[n - 1])
        };
        // Nothing linked to the return: passed on (then ×2 by the gain).
        assert_eq!(go(&mut c, &mut sl, &mut sr), (1.0, 1.0));
        assert_eq!((sl[0], sr[n - 1]), (0.5, 0.5), "the send carries the input");
        ctl.connected.store(true, Ordering::Relaxed);
        assert_eq!(go(&mut c, &mut sl, &mut sr), (0.5, 0.5), "the return replaces it");
    }

    #[test]
    fn external_insert_times_the_click_on_its_return() {
        let (mut c, ctl) = external_chain();
        ctl.connected.store(true, Ordering::Relaxed);
        ctl.ping.store(true, Ordering::Relaxed);
        // A host 300 samples late: the return is the send delayed by 300.
        let delay = 300;
        let n = 256;
        // FIFO of what the host plays back, `delay` samples long (> n).
        let mut fifo = vec![0.0f32; delay];
        let mut cycles = 0;
        while ctl.result.load(Ordering::Relaxed) == PING_NONE {
            cycles += 1;
            assert!(cycles < 1000, "no result");
            let ret: Vec<f32> = fifo.drain(..n).collect();
            let (mut sl, mut sr) = (vec![0.0f32; n], vec![0.0f32; n]);
            let (mut l, mut r) = (vec![0.1f32; n], vec![0.1f32; n]);
            let mut io = ExtIo { send: [Some(&mut sl), Some(&mut sr)], ret: [Some(&ret), Some(&ret)] };
            c.process_io(&mut l, &mut r, false, &mut io);
            assert!((l[0] - 0.2).abs() < 1e-6, "measuring plays the dry input");
            fifo.extend(sl);
        }
        assert_eq!(ctl.result.load(Ordering::Relaxed), delay as i32);

        // Nothing comes back: failed.
        ctl.result.store(PING_NONE, Ordering::Relaxed);
        ctl.ping.store(true, Ordering::Relaxed);
        let silent = vec![0.0f32; n];
        while ctl.result.load(Ordering::Relaxed) == PING_NONE {
            let (mut l, mut r) = (vec![0.1f32; n], vec![0.1f32; n]);
            let mut io = ExtIo { send: [None, None], ret: [Some(&silent), Some(&silent)] };
            c.process_io(&mut l, &mut r, false, &mut io);
        }
        assert_eq!(ctl.result.load(Ordering::Relaxed), PING_FAILED);
    }

    #[test]
    fn each_slot_reports_its_load_and_overruns() {
        // 480 samples at 48 kHz = 10 ms of audio; 8 ms per run = load ~0.8.
        let (fast, slow, off) = (flags(true), flags(true), flags(false));
        let mut c = InsertChain::new(
            48_000,
            vec![
                (Box::new(Gain(1.0)) as Box<dyn Insert>, fast.clone()),
                (Box::new(Slow(8.0)) as Box<dyn Insert>, slow.clone()),
                (Box::new(Slow(8.0)) as Box<dyn Insert>, off.clone()),
            ],
        );
        for _ in 0..3 {
            run(&mut c, 0.5, 480, false);
        }
        let (peak, over) = slow.take_load();
        assert!(peak > OVERLOAD && peak < 5.0, "slow plugin load {peak}");
        assert_eq!(over, 3);
        let (peak, over) = fast.take_load();
        assert!(peak < 0.1 && over == 0, "gain is cheap: {peak}");
        assert_eq!(off.take_load(), (0.0, 0), "a slot that is off does not run");
        assert_eq!(slow.take_load(), (0.0, 0), "taking resets");
    }

    #[test]
    fn only_a_plugin_that_keeps_overrunning_is_switched_off() {
        let mut w = LoadWatch::default();
        // Spikes every other tick never add up.
        for i in 0..300 {
            assert!(!w.tick((0.9, (i % 2 == 0) as u32)), "tick {i}");
        }
        assert!((w.take_peak() - 0.9).abs() < 1e-6);
        assert_eq!(w.take_peak(), 0.0);
        // Overrunning in every tick: off after STRIKES ticks (~0.5 s).
        let mut w = LoadWatch::default();
        let n = (1..100).find(|_| w.tick((0.8, 2))).unwrap();
        assert_eq!(n, LoadWatch::STRIKES);
    }

    #[test]
    fn slots_run_in_series() {
        let (mut c, _) = chain(&[(2.0, true), (3.0, true), (5.0, false)]);
        assert!(run(&mut c, 1.0, 64, false).iter().all(|x| (x - 6.0).abs() < 1e-6));
    }

    /// Off → on fades over 10 ms (480 samples at 48 kHz) instead of jumping.
    #[test]
    fn switching_a_slot_fades() {
        let (mut c, f) = chain(&[(0.0, false)]);
        assert!(run(&mut c, 1.0, 64, false).iter().all(|x| *x == 1.0), "off = dry");
        f[0].enabled.store(true, Ordering::Relaxed);
        let out = run(&mut c, 1.0, 960, false);
        let max_step = out.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0f32, f32::max);
        assert!(max_step < 0.01, "no jump: {max_step}");
        assert!(out[479] < 0.01 && out[959] == 0.0, "fully wet after 10 ms");
    }

    #[test]
    fn bypass_fades_the_whole_chain_to_dry() {
        let (mut c, _) = chain(&[(0.5, true), (0.5, true)]);
        assert!((run(&mut c, 1.0, 64, false)[63] - 0.25).abs() < 1e-6);
        let out = run(&mut c, 1.0, 960, true);
        assert!(out[0] < 0.3, "starts where it was");
        assert_eq!(out[959], 1.0, "dry after the fade");
    }

    #[test]
    fn a_nan_slot_is_cut_out_and_flagged() {
        let (mut c, f) = chain(&[(f32::NAN, true), (2.0, true)]);
        let out = run(&mut c, 1.0, 64, false);
        assert!(out.iter().all(|x| *x == 2.0), "NaN slot passes dry, next slot still runs");
        assert!(f[0].fault.load(Ordering::Relaxed));
        assert!(!f[0].enabled.load(Ordering::Relaxed));
        assert!(!f[1].fault.load(Ordering::Relaxed));
    }

    /// The hand-over contract: RT installs an offer, parks the replaced value
    /// for the engine to free, and never installs again until that value is
    /// collected (so RT never has to drop anything).
    #[test]
    fn mailbox_hands_values_over_and_back_without_rt_drops() {
        let mb = Mailbox::<u32>::default();
        let mut current: Option<Box<u32>> = None;

        mb.offer(Box::new(1)).unwrap();
        assert!(mb.offer(Box::new(9)).is_err(), "second offer while one is pending");
        mb.install(&mut current);
        assert_eq!(current.as_deref(), Some(&1));
        assert!(mb.collect().is_none(), "nothing replaced yet");

        mb.offer(Box::new(2)).unwrap();
        mb.install(&mut current);
        assert_eq!(current.as_deref(), Some(&2));

        mb.offer(Box::new(3)).unwrap();
        mb.install(&mut current);
        assert_eq!(current.as_deref(), Some(&2), "waits until the retired value is collected");
        assert!(mb.is_pending());

        assert_eq!(mb.collect().as_deref(), Some(&1));
        mb.install(&mut current);
        assert_eq!(current.as_deref(), Some(&3));
        assert_eq!(mb.collect().as_deref(), Some(&2));
        assert!(!mb.is_pending());
    }
}
