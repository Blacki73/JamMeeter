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

use std::sync::atomic::{AtomicBool, AtomicPtr, Ordering};
use std::sync::Arc;

use super::dsp::MAX_BLOCK;

/// Crossfade when a plugin is switched on or off.
pub const FADE_MS: f32 = 10.0;

/// One stereo processor in a chain. RT-safe `run`: no allocation, no locks.
pub trait Insert {
    /// Process `n ≤ MAX_BLOCK` samples from `input` into `output`.
    fn run(&mut self, input: [&[f32]; 2], output: [&mut [f32]; 2], n: usize);
}

impl Insert for lm_host::Plugin {
    fn run(&mut self, input: [&[f32]; 2], output: [&mut [f32]; 2], n: usize) {
        lm_host::Plugin::run(self, input, output, n);
    }
}

/// Flags shared between the engine (writer of `enabled`, reader of `fault`)
/// and the RT side.
#[derive(Default)]
pub struct SlotFlags {
    pub enabled: AtomicBool,
    pub fault: AtomicBool,
}

struct Slot {
    insert: Box<dyn Insert>,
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
    pub fn new(rate: u32, inserts: Vec<(Box<dyn Insert>, Arc<SlotFlags>)>) -> Self {
        let slots = inserts
            .into_iter()
            .map(|(insert, flags)| {
                let mix = if flags.enabled.load(Ordering::Relaxed) { 1.0 } else { 0.0 };
                Slot { insert, flags, mix }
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

    pub fn len(&self) -> usize {
        self.slots.len()
    }

    pub fn is_empty(&self) -> bool {
        self.slots.is_empty()
    }

    /// RT: run the chain in place over `l`/`r` (`len ≤ MAX_BLOCK`).
    /// `bypass` fades every slot to dry.
    pub fn process(&mut self, l: &mut [f32], r: &mut [f32], bypass: bool) {
        let n = l.len().min(r.len()).min(MAX_BLOCK);
        let step = self.step;
        for slot in &mut self.slots {
            let target = if !bypass && slot.flags.enabled.load(Ordering::Relaxed) { 1.0 } else { 0.0 };
            if slot.mix == 0.0 && target == 0.0 {
                continue; // fully off: the plugin does not run
            }
            let [dl, dr] = &mut self.dry;
            dl[..n].copy_from_slice(&l[..n]);
            dr[..n].copy_from_slice(&r[..n]);
            let [wl, wr] = &mut self.wet;
            slot.insert.run([&dl[..n], &dr[..n]], [&mut wl[..n], &mut wr[..n]], n);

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
        if !self.retired.load(Ordering::Acquire).is_null() {
            return; // the engine has not collected the previous one yet
        }
        let ptr = self.incoming.swap(std::ptr::null_mut(), Ordering::AcqRel);
        if ptr.is_null() {
            return;
        }
        // SAFETY: see `collect`.
        let new = unsafe { Box::from_raw(ptr) };
        if let Some(old) = current.replace(new) {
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
