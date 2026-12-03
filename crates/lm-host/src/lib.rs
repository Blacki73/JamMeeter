//! LV2 plugin host for the single-node engine. No PipeWire in here, so it is
//! testable on its own (see docs/PlanEngineEinzelnode.md, §3.5).
//!
//! Threading model:
//! - [`Host`] and [`Host::instantiate`] run on a normal thread (the engine
//!   thread): loading and instantiating plugins allocates and touches disk.
//! - A [`Plugin`] / [`Chain`] is then moved to the real-time thread and only
//!   `run`/`process` are called there: no allocation, no locks.
//! - Parameters cross over through [`Params`]: the engine thread stores values
//!   into atomics, the RT side copies changed values into the plugin's
//!   control ports at the start of each run.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;

pub mod catalog;
pub mod ui;

use livi::event::LV2AtomSequence;
use livi::{EmptyPortConnections, FeaturesBuilder, PortIndex, PortType, World};

/// Largest block a plugin is ever run with. Callers chunk longer cycles.
pub const MAX_BLOCK: usize = 8192;

/// Capacity of each atom sequence port buffer (LSP's UI ports; we send nothing).
const ATOM_CAPACITY: usize = 4096;

pub const LSP_GATE: &str = "http://lsp-plug.in/plugins/lv2/gate_stereo";
pub const LSP_COMP: &str = "http://lsp-plug.in/plugins/lv2/compressor_stereo";
pub const LSP_EQ_X8: &str = "http://lsp-plug.in/plugins/lv2/para_equalizer_x8_stereo";
/// Fallback when x8 is missing (e.g. LSP 1.2.5 on Debian bookworm). Its bands
/// 8–15 default to "Off", so driving only 0–7 sounds identical to x8.
pub const LSP_EQ_X16: &str = "http://lsp-plug.in/plugins/lv2/para_equalizer_x16_stereo";
pub const LSP_LIMITER: &str = "http://lsp-plug.in/plugins/lv2/limiter_stereo";

#[derive(Debug)]
pub enum HostError {
    NotFound(String),
    NotStereo { uri: String, inputs: usize, outputs: usize },
    Instantiate(String),
}

impl std::fmt::Display for HostError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            HostError::NotFound(u) => write!(f, "LV2 plugin not installed: {u}"),
            HostError::NotStereo { uri, inputs, outputs } => {
                write!(f, "{uri}: expected 2 audio in / 2 out, has {inputs}/{outputs}")
            }
            HostError::Instantiate(u) => write!(f, "LV2 plugin failed to instantiate: {u}"),
        }
    }
}

impl std::error::Error for HostError {}

/// Loaded LV2 world plus the shared host features.
pub struct Host {
    world: World,
    features: Arc<livi::Features>,
}

// SAFETY: lilv worlds are not thread-safe for concurrent use, but may be moved
// between threads. The engine builds a `Host` on a loader thread (loading takes
// ~2 s) and then uses it from the engine thread only; it is never shared.
unsafe impl Send for Host {}

impl Host {
    /// Load only the LSP bundle when it can be found (fast: no full scan),
    /// otherwise scan every installed LV2 plugin.
    pub fn lsp() -> Self {
        match find_bundle("lsp-plugins.lv2") {
            Some(dir) => {
                let uri = format!("file://{}/", dir.display());
                tracing::debug!("loading LV2 bundle {uri}");
                Self::from_world(World::with_load_bundle(&uri))
            }
            None => {
                tracing::warn!("lsp-plugins.lv2 bundle not found on LV2_PATH; scanning all LV2 plugins");
                Self::full_scan()
            }
        }
    }

    /// Every installed LV2 plugin (slow: ~2 s with ~130 plugins).
    pub fn full_scan() -> Self {
        Self::from_world(World::new())
    }

    fn from_world(world: World) -> Self {
        let features = world
            .try_build_features(FeaturesBuilder { min_block_length: 1, max_block_length: MAX_BLOCK })
            .expect("static block bounds are valid");
        Self { world, features }
    }

    pub fn has(&self, uri: &str) -> bool {
        self.world.plugin_by_uri(uri).is_some()
    }

    /// The parametric EQ to use: x16 (11 panel bands + 4 color bands need
    /// 15), else x8 (then only bands 0–7 take effect).
    pub fn eq_uri(&self) -> Option<&'static str> {
        [LSP_EQ_X16, LSP_EQ_X8].into_iter().find(|u| self.has(u))
    }

    /// Instantiate a stereo-in/stereo-out plugin at `rate`. Allocates; never
    /// call from the RT thread.
    pub fn instantiate(&self, uri: &str, rate: f64) -> Result<(Plugin, Params), HostError> {
        let plugin = self.world.plugin_by_uri(uri).ok_or_else(|| HostError::NotFound(uri.into()))?;
        let counts = plugin.port_counts().clone();
        if counts.audio_inputs != 2 || counts.audio_outputs != 2 {
            return Err(HostError::NotStereo {
                uri: uri.into(),
                inputs: counts.audio_inputs,
                outputs: counts.audio_outputs,
            });
        }

        let ports: Vec<livi::Port> = plugin.ports_with_type(PortType::ControlInput).collect();
        let controls = Arc::new(Controls {
            values: ports.iter().map(|p| AtomicU32::new(p.default_value.to_bits())).collect(),
            ports: ports.iter().map(|p| p.index).collect(),
            symbols: ports.iter().enumerate().map(|(i, p)| (p.symbol.clone(), i)).collect(),
        });

        // SAFETY: rate is finite and positive; LSP plugins accept any common
        // rate. The instance keeps its features and library alive.
        let instance = unsafe { plugin.instantiate(self.features.clone(), rate) }
            .map_err(|_| HostError::Instantiate(uri.into()))?;

        let plugin = Plugin {
            uri: uri.to_string(),
            instance,
            controls: controls.clone(),
            // NaN never compares equal, so the first run pushes every value.
            cache: vec![f32::NAN; ports.len()],
            atom_in: (0..counts.atom_sequence_inputs)
                .map(|_| LV2AtomSequence::new(&self.features, ATOM_CAPACITY))
                .collect(),
            atom_out: (0..counts.atom_sequence_outputs)
                .map(|_| LV2AtomSequence::new(&self.features, ATOM_CAPACITY))
                .collect(),
        };
        Ok((plugin, Params(controls)))
    }
}

/// LV2 search path: `LV2_PATH` if set, else the usual system locations.
fn lv2_dirs() -> Vec<PathBuf> {
    if let Ok(p) = std::env::var("LV2_PATH") {
        return std::env::split_paths(&p).collect();
    }
    let mut v = Vec::new();
    if let Ok(home) = std::env::var("HOME") {
        v.push(Path::new(&home).join(".lv2"));
    }
    for d in ["/usr/local/lib/lv2", "/usr/lib/lv2", "/usr/lib64/lv2", "/usr/lib/x86_64-linux-gnu/lv2", "/usr/lib/aarch64-linux-gnu/lv2"] {
        v.push(PathBuf::from(d));
    }
    v
}

fn find_bundle(name: &str) -> Option<PathBuf> {
    lv2_dirs().into_iter().map(|d| d.join(name)).find(|d| d.join("manifest.ttl").is_file())
}

/// Control-port values shared between engine thread (writer) and RT (reader).
struct Controls {
    /// f32 bits, one per control input port.
    values: Vec<AtomicU32>,
    ports: Vec<PortIndex>,
    symbols: HashMap<String, usize>,
}

/// Engine-side handle to a plugin's control inputs.
#[derive(Clone)]
pub struct Params(Arc<Controls>);

impl Params {
    /// Set a control by LV2 symbol (e.g. `"gt"`). Returns false for an unknown
    /// symbol. Takes effect at the start of the plugin's next run.
    pub fn set(&self, symbol: &str, value: f32) -> bool {
        match self.0.symbols.get(symbol) {
            Some(&i) => {
                self.0.values[i].store(value.to_bits(), Ordering::Relaxed);
                true
            }
            None => false,
        }
    }

    pub fn get(&self, symbol: &str) -> Option<f32> {
        self.0.symbols.get(symbol).map(|&i| f32::from_bits(self.0.values[i].load(Ordering::Relaxed)))
    }
}

/// An instantiated stereo plugin. `run` is RT-safe.
pub struct Plugin {
    uri: String,
    instance: livi::Instance,
    controls: Arc<Controls>,
    cache: Vec<f32>,
    atom_in: Vec<LV2AtomSequence>,
    atom_out: Vec<LV2AtomSequence>,
}

impl Plugin {
    pub fn uri(&self) -> &str {
        &self.uri
    }

    /// Process `n ≤ MAX_BLOCK` samples. On a run error the input is copied
    /// through unchanged rather than leaving stale output.
    pub fn run(&mut self, input: [&[f32]; 2], output: [&mut [f32]; 2], n: usize) {
        for (i, v) in self.controls.values.iter().enumerate() {
            let v = f32::from_bits(v.load(Ordering::Relaxed));
            if v.to_bits() != self.cache[i].to_bits() {
                self.instance.set_control_input(self.controls.ports[i], v);
                self.cache[i] = v;
            }
        }
        for a in &mut self.atom_in {
            a.clear();
        }
        for a in &mut self.atom_out {
            a.clear_as_chunk();
        }
        let [out_l, out_r] = output;
        let ports = EmptyPortConnections::new()
            .with_audio_inputs([&input[0][..n], &input[1][..n]].into_iter())
            .with_audio_outputs([&mut out_l[..n], &mut out_r[..n]].into_iter())
            .with_atom_sequence_inputs(self.atom_in.iter())
            .with_atom_sequence_outputs(self.atom_out.iter_mut());
        // SAFETY: buffers are n samples long, n within the block bounds the
        // features were built with; ports match the plugin's port counts.
        if unsafe { self.instance.run(n, ports) }.is_err() {
            out_l[..n].copy_from_slice(&input[0][..n]);
            out_r[..n].copy_from_slice(&input[1][..n]);
        }
    }
}

/// Plugins processed in series, in place on a stereo buffer.
pub struct Chain {
    plugins: Vec<Plugin>,
    a: [Vec<f32>; 2],
    b: [Vec<f32>; 2],
}

impl Chain {
    pub fn new(plugins: Vec<Plugin>) -> Self {
        Self {
            plugins,
            a: [vec![0.0; MAX_BLOCK], vec![0.0; MAX_BLOCK]],
            b: [vec![0.0; MAX_BLOCK], vec![0.0; MAX_BLOCK]],
        }
    }

    pub fn is_empty(&self) -> bool {
        self.plugins.is_empty()
    }

    pub fn len(&self) -> usize {
        self.plugins.len()
    }

    /// Run the chain over `buf[..n]` in place (`n ≤ MAX_BLOCK`). RT-safe.
    pub fn process(&mut self, buf: [&mut [f32]; 2], n: usize) {
        let [l, r] = buf;
        if self.plugins.is_empty() {
            return;
        }
        self.run_tapped(l, r, n, |_, _, _| {});
    }

    /// Like [`Chain::process`], and `tap(i, l, r)` sees the stereo signal
    /// entering plugin `i`, for every `i` in `0..len()`, then the chain's
    /// output as `i == len()` (an empty chain: only `tap(0, …)`). RT-safe as
    /// long as `tap` is.
    pub fn process_tapped(&mut self, buf: [&mut [f32]; 2], n: usize, mut tap: impl FnMut(usize, &[f32], &[f32])) {
        let [l, r] = buf;
        if self.plugins.is_empty() {
            tap(0, &l[..n], &r[..n]);
            return;
        }
        self.run_tapped(l, r, n, tap);
    }

    fn run_tapped(&mut self, l: &mut [f32], r: &mut [f32], n: usize, mut tap: impl FnMut(usize, &[f32], &[f32])) {
        self.a[0][..n].copy_from_slice(&l[..n]);
        self.a[1][..n].copy_from_slice(&r[..n]);
        for (i, p) in self.plugins.iter_mut().enumerate() {
            tap(i, &self.a[0][..n], &self.a[1][..n]);
            let [a0, a1] = &self.a;
            let [b0, b1] = &mut self.b;
            p.run([a0.as_slice(), a1.as_slice()], [b0.as_mut_slice(), b1.as_mut_slice()], n);
            std::mem::swap(&mut self.a, &mut self.b);
        }
        tap(self.plugins.len(), &self.a[0][..n], &self.a[1][..n]);
        l[..n].copy_from_slice(&self.a[0][..n]);
        r[..n].copy_from_slice(&self.a[1][..n]);
    }
}

#[cfg(test)]
mod tests;
