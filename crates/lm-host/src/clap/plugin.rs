//! The RT side of a running CLAP plugin: what goes into a strip's insert
//! chain. Its instances stay on the engine thread ([`super::ClapHost`]);
//! only their activated audio processors live here.
//!
//! RT-safe: buffers and event lists are allocated when it is built; `run`
//! only copies, pushes events into reserved space and calls the plugin.

use std::sync::atomic::Ordering;
use std::sync::Arc;

use clack_extensions::params::PluginParams;
use clack_host::events::event_types::ParamValueEvent;
use clack_host::events::spaces::CoreEventSpace;
use clack_host::prelude::*;

use super::handlers::{AudioThread, Handlers};
use super::params::Controls;
use crate::MAX_BLOCK;

/// One activated instance: a stereo plugin has one, a mono plugin two (left,
/// right; dual mono like LV2).
pub(crate) struct Proc {
    pub processor: PluginAudioProcessor<Handlers>,
    /// Value (f64 bits) last sent to this instance, per parameter.
    cache: Vec<u64>,
    events_in: EventBuffer,
    events_out: EventBuffer,
    in_ports: AudioPorts,
    out_ports: AudioPorts,
    inputs: Vec<Vec<f32>>,
    outputs: Vec<Vec<f32>>,
    /// The plugin's `params` extension, for flushing while it does not run.
    params: Option<PluginParams>,
}

impl Proc {
    pub fn new(
        processor: StoppedPluginAudioProcessor<Handlers>,
        channels: usize,
        controls: &Controls,
        params: Option<PluginParams>,
    ) -> Self {
        let n = controls.ids.len();
        Self {
            processor: processor.into(),
            // NaN bits never match a value: the first run sends every value.
            cache: vec![f64::NAN.to_bits(); n],
            events_in: EventBuffer::with_capacity(n + 16),
            events_out: EventBuffer::with_capacity(n + 64),
            in_ports: AudioPorts::with_capacity(channels, 1),
            out_ports: AudioPorts::with_capacity(channels, 1),
            inputs: vec![vec![0.0; MAX_BLOCK]; channels],
            outputs: vec![vec![0.0; MAX_BLOCK]; channels],
            params,
        }
    }

    /// Changed values as parameter events.
    fn queue_changes(&mut self, controls: &Controls) {
        self.events_in.clear();
        for (i, v) in controls.values.iter().enumerate() {
            let bits = v.load(Ordering::Relaxed);
            if bits != self.cache[i] {
                self.cache[i] = bits;
                if self.events_in.len() as usize >= self.events_in_capacity() {
                    continue; // stays different: sent next time
                }
                self.events_in.push(&ParamValueEvent::new(
                    0,
                    ClapId::new(controls.ids[i]),
                    Pckn::match_all(),
                    f64::from_bits(bits),
                ));
            }
        }
    }

    fn events_in_capacity(&self) -> usize {
        self.cache.len() + 16
    }

    /// Values the plugin changed itself: into the shared values (so they
    /// are not sent back) and, for `report`, to the engine.
    fn take_changes(&mut self, controls: &Controls, report: bool) {
        for e in self.events_out.iter() {
            let Some(CoreEventSpace::ParamValue(p)) = e.as_core_event() else {
                continue;
            };
            let Some(i) = p.param_id().and_then(|id| controls.index_of(id.get())) else {
                continue;
            };
            let bits = p.value().to_bits();
            controls.values[i].store(bits, Ordering::Relaxed);
            self.cache[i] = bits;
            if report {
                controls
                    .from_plugin
                    .write(i as u32, &[&p.value().to_ne_bytes()]);
            }
        }
        self.events_out.clear();
    }
}

/// A CLAP plugin in a strip's chain.
pub struct ClapPlugin {
    pub(crate) procs: Vec<Proc>,
    pub(crate) controls: Arc<Controls>,
    /// Held while this exists: the host sees when it is gone and frees the
    /// instances (on the engine thread).
    pub(crate) _alive: Arc<()>,
    steady: u64,
}

impl ClapPlugin {
    pub(crate) fn new(procs: Vec<Proc>, controls: Arc<Controls>, alive: Arc<()>) -> Self {
        Self {
            procs,
            controls,
            _alive: alive,
            steady: 0,
        }
    }

    pub fn is_dual_mono(&self) -> bool {
        self.procs.len() == 2
    }

    /// Process `n ≤ MAX_BLOCK` samples (RT). On an error the input is copied
    /// through unchanged.
    pub fn run(&mut self, input: [&[f32]; 2], output: [&mut [f32]; 2], n: usize) {
        let _audio = AudioThread::enter();
        let n = n.min(MAX_BLOCK);
        let [out_l, out_r] = output;
        let dual = self.procs.len() == 2;
        let mut ok = true;
        for (k, p) in self.procs.iter_mut().enumerate() {
            p.queue_changes(&self.controls);
            // Stereo: both channels; dual mono: instance k gets channel k.
            let chans: &[usize] = if dual {
                if k == 0 {
                    &[0]
                } else {
                    &[1]
                }
            } else {
                &[0, 1]
            };
            for (b, &c) in p.inputs.iter_mut().zip(chans) {
                b[..n].copy_from_slice(&input[c][..n]);
            }
            let Ok(started) = p.processor.ensure_processing_started() else {
                ok = false;
                continue;
            };
            let input_audio = p.in_ports.with_input_buffers([AudioPortBuffer {
                latency: 0,
                channels: AudioPortBufferType::f32_input_only(
                    p.inputs
                        .iter_mut()
                        .map(|b| InputChannel::variable(&mut b[..n])),
                ),
            }]);
            let mut output_audio = p.out_ports.with_output_buffers([AudioPortBuffer {
                latency: 0,
                channels: AudioPortBufferType::f32_output_only(
                    p.outputs.iter_mut().map(|b| &mut b[..n]),
                ),
            }]);
            let result = started.process(
                &input_audio,
                &mut output_audio,
                &InputEvents::from_buffer(&p.events_in),
                &mut OutputEvents::from_buffer(&mut p.events_out),
                Some(self.steady),
                None,
            );
            if result.is_err() {
                ok = false;
            }
            p.take_changes(&self.controls, k == 0);
        }
        self.steady = self.steady.wrapping_add(n as u64);
        if !ok {
            out_l[..n].copy_from_slice(&input[0][..n]);
            out_r[..n].copy_from_slice(&input[1][..n]);
            return;
        }
        if dual {
            out_l[..n].copy_from_slice(&self.procs[0].outputs[0][..n]);
            out_r[..n].copy_from_slice(&self.procs[1].outputs[0][..n]);
        } else {
            out_l[..n].copy_from_slice(&self.procs[0].outputs[0][..n]);
            out_r[..n].copy_from_slice(&self.procs[0].outputs[1][..n]);
        }
    }

    /// RT, while the slot is switched off (not processed): parameter changes
    /// still reach the plugin, and changes it asked to hand over
    /// (`request_flush`, e.g. from its window) are taken.
    pub fn idle(&mut self) {
        let _audio = AudioThread::enter();
        for (k, p) in self.procs.iter_mut().enumerate() {
            let asked = p
                .processor
                .access_shared_handler(|s| s.flush.swap(false, Ordering::AcqRel));
            let pending = self
                .controls
                .values
                .iter()
                .zip(&p.cache)
                .any(|(v, c)| v.load(Ordering::Relaxed) != *c);
            if !(asked || pending) {
                continue;
            }
            let Some(params) = p.params else { continue };
            p.queue_changes(&self.controls);
            let stopped = p.processor.ensure_processing_stopped();
            params.flush_active(
                &mut stopped.plugin_handle(),
                &InputEvents::from_buffer(&p.events_in),
                &mut OutputEvents::from_buffer(&mut p.events_out),
            );
            p.take_changes(&self.controls, k == 0);
        }
    }

    /// RT, when the chain is taken out: `stop_processing` belongs to the
    /// audio thread.
    pub fn stop(&mut self) {
        let _audio = AudioThread::enter();
        for p in &mut self.procs {
            p.processor.ensure_processing_stopped();
        }
    }
}
