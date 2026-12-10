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
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::Arc;

pub mod catalog;
pub mod clap;
pub mod ring;
pub mod ui;

use livi::event::LV2AtomSequence;
use livi::{EmptyPortConnections, FeaturesBuilder, PortIndex, PortType, World};

/// Largest block a plugin is ever run with. Callers chunk longer cycles.
pub const MAX_BLOCK: usize = 8192;

/// Capacity of an atom sequence port buffer when the plugin names no
/// `rsz:minimumSize` (LSP asks for up to 260 KiB for its graphs).
const ATOM_CAPACITY: usize = 8192;
/// Room for messages between a plugin and its window, each direction.
pub(crate) const UI_RING: usize = 1 << 20;
/// Largest single message from the window to the plugin.
const UI_MSG_MAX: usize = 64 * 1024;
const RSZ_MIN: &str = "http://lv2plug.in/ns/ext/resize-port#minimumSize";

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
    /// A saved LV2 state could not be read or does not fit the plugin.
    State(String),
}

impl std::fmt::Display for HostError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            HostError::NotFound(u) => write!(f, "LV2 plugin not installed: {u}"),
            HostError::NotStereo { uri, inputs, outputs } => {
                write!(f, "{uri}: expected 2 audio in / 2 out (or 1/1), has {inputs}/{outputs}")
            }
            HostError::Instantiate(u) => write!(f, "LV2 plugin failed to instantiate: {u}"),
            HostError::State(e) => write!(f, "LV2 plugin state: {e}"),
        }
    }
}

impl std::error::Error for HostError {}

/// Give memory the allocator holds free back to the system (glibc keeps
/// freed memory in its per-thread arenas; after a scan or after dropping a
/// host that can be tens of MB). Elsewhere a no-op.
pub fn release_free_memory() {
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    // SAFETY: plain libc call without pointers.
    unsafe {
        libc::malloc_trim(0);
    }
}

/// Loaded LV2 world plus the shared host features.
pub struct Host {
    world: World,
    features: Arc<livi::Features>,
    /// Set on drop: ends the worker thread.
    stop_workers: Arc<AtomicBool>,
    /// One clone per living [`Plugin`] of this host ([`Host::in_use`]).
    users: Arc<()>,
}

impl Drop for Host {
    fn drop(&mut self) {
        self.stop_workers.store(true, Ordering::Relaxed);
    }
}

/// How often the worker thread looks for scheduled work.
const WORKER_PERIOD: std::time::Duration = std::time::Duration::from_millis(5);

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

    /// Every installed LV2 plugin (slow: ~2 s with ~130 plugins). Reads
    /// every plugin's description (tens of MB with a large collection): for
    /// [`Host::catalog`], i.e. the scan. To run plugins, use [`Host::lazy`].
    pub fn full_scan() -> Self {
        Self::from_world(World::new())
    }

    /// Every installed LV2 plugin known by its manifest; a plugin's
    /// description is read when it is instantiated or asked about (fast, a
    /// few MB). [`Host::catalog`] is empty here: the catalog comes from a
    /// [`Host::full_scan`].
    pub fn lazy() -> Self {
        Self::from_world(World::lazy())
    }

    /// A [`Plugin`] of this host still exists (in a chain, parked or being
    /// built): the host must not be dropped yet.
    pub fn in_use(&self) -> bool {
        Arc::strong_count(&self.users) > 1
    }

    fn from_world(world: World) -> Self {
        let features = world
            .try_build_features(FeaturesBuilder { min_block_length: 1, max_block_length: MAX_BLOCK })
            .expect("static block bounds are valid");
        // LV2 Worker (work:schedule): plugins do slow jobs off the RT thread
        // through it, e.g. LSP loading an impulse response or sample file
        // (from its window or when a saved state is restored). livi only
        // queues the jobs; this thread runs them for every instance.
        let stop_workers = Arc::new(AtomicBool::new(false));
        let (wm, stop) = (features.worker_manager().clone(), stop_workers.clone());
        let spawned = std::thread::Builder::new().name("lv2-worker".into()).spawn(move || {
            while !stop.load(Ordering::Relaxed) {
                wm.run_workers();
                std::thread::sleep(WORKER_PERIOD);
            }
        });
        if let Err(e) = spawned {
            tracing::warn!("LV2 worker thread not started: {e}");
        }
        Self { world, features, stop_workers, users: Arc::new(()) }
    }

    pub fn has(&self, uri: &str) -> bool {
        self.world.plugin_by_uri(uri).is_some()
    }

    /// The parametric EQ to use: x16 (11 panel bands + 4 color bands need
    /// 15), else x8 (then only bands 0–7 take effect).
    pub fn eq_uri(&self) -> Option<&'static str> {
        [LSP_EQ_X16, LSP_EQ_X8].into_iter().find(|u| self.has(u))
    }

    /// Instantiate a plugin for a stereo strip at `rate`: a stereo plugin
    /// (2 → 2) once, a mono plugin (1 → 1) twice, one instance per channel
    /// (dual mono, same parameters). Allocates; never call from the RT thread.
    pub fn instantiate(&self, uri: &str, rate: f64) -> Result<(Plugin, Params), HostError> {
        let plugin = self.world.plugin_by_uri(uri).ok_or_else(|| HostError::NotFound(uri.into()))?;
        let counts = *plugin.port_counts();
        let copies = match (counts.audio_inputs, counts.audio_outputs) {
            (2, 2) => 1,
            (1, 1) => 2,
            (inputs, outputs) => return Err(HostError::NotStereo { uri: uri.into(), inputs, outputs }),
        };

        let ports: Vec<livi::Port> = plugin.ports_with_type(PortType::ControlInput).collect();
        let outputs: Vec<PortIndex> = plugin.ports_with_type(PortType::ControlOutput).map(|p| p.index).collect();
        let atom_ins: Vec<PortIndex> = plugin.ports_with_type(PortType::AtomSequenceInput).map(|p| p.index).collect();
        let atom_outs: Vec<PortIndex> = plugin.ports_with_type(PortType::AtomSequenceOutput).map(|p| p.index).collect();
        // Buffer size per atom port: what the plugin asks for, at least ours.
        let rsz = self.world.raw().new_uri(RSZ_MIN);
        let size_of = |i: PortIndex| {
            plugin
                .raw()
                .port_by_index(i.0)
                .and_then(|p| p.get(&rsz))
                .and_then(|n| n.as_int())
                .map_or(ATOM_CAPACITY, |n| (n.max(0) as usize).max(ATOM_CAPACITY))
        };
        let link = Arc::new(UiLink {
            active: AtomicBool::new(false),
            to_ui: ring::ByteRing::new(UI_RING),
            from_ui: ring::ByteRing::new(UI_RING),
            out_ports: outputs.iter().map(|i| i.0 as u32).collect(),
            outputs: outputs.iter().map(|_| AtomicU32::new(0)).collect(),
        });
        // The control output carrying the plugin's latency (lv2:reportsLatency).
        let latency_port = plugin
            .raw()
            .latency_port_index()
            .map(PortIndex)
            .filter(|i| outputs.contains(i));

        let mut insts = Vec::with_capacity(copies);
        for _ in 0..copies {
            // SAFETY: rate is finite and positive; LSP plugins accept any
            // common rate. The instance keeps its features and library alive.
            let instance = unsafe { plugin.instantiate(self.features.clone(), rate) }
                .map_err(|_| HostError::Instantiate(uri.into()))?;
            insts.push(Inst {
                instance,
                // NaN never compares equal, so the first run pushes every value.
                cache: vec![f32::NAN; ports.len()],
                atom_in: atom_ins.iter().map(|&i| LV2AtomSequence::new(&self.features, size_of(i))).collect(),
                atom_out: atom_outs.iter().map(|&i| LV2AtomSequence::new(&self.features, size_of(i))).collect(),
            });
        }

        // Window access to the first instance (instance-access, data-access).
        let first = insts[0].instance.raw().instance();
        let direct = Arc::new(Direct::new(
            first.handle(),
            first.descriptor().and_then(|d| d.extension_data),
        ));
        let controls = Arc::new(Controls {
            latency: AtomicU32::new(f32::NAN.to_bits()),
            values: ports.iter().map(|p| AtomicU32::new(p.default_value.to_bits())).collect(),
            ports: ports.iter().map(|p| p.index).collect(),
            symbols: ports.iter().enumerate().map(|(i, p)| (p.symbol.clone(), i)).collect(),
            link: link.clone(),
            direct: direct.clone(),
        });

        let plugin = Plugin {
            _host: self.users.clone(),
            uri: uri.to_string(),
            direct,
            alive: Arc::new(()),
            insts,
            controls: controls.clone(),
            atom_in_ports: atom_ins.iter().map(|i| i.0 as u32).collect(),
            atom_out_ports: atom_outs.iter().map(|i| i.0 as u32).collect(),
            latency_port,
            outputs,
            link,
            scratch: vec![0; UI_MSG_MAX],
        };
        Ok((plugin, Params(controls)))
    }
}

// ---- LV2 state ------------------------------------------------------------
//
// Besides its control ports a plugin may keep internal state (LSP: loaded
// impulse responses and samples, i.e. file paths set from its window). It is
// saved through the LV2 State extension as a Turtle string and stored in the
// profile.
//
// Saving reads the instance while the RT thread runs it: the LV2 State spec
// gives `save()` its own threading class that may run concurrently with
// `run()`. Restoring happens before the chain reaches the RT thread
// (`restore()` must not run concurrently with `run()`).

/// Subject URI of a serialized state (only needs to be stable).
const STATE_URI: &str = "urn:linuxmeeter:plugin-state";

/// The engine thread's handle to a plugin's first instance, for saving its
/// LV2 state while the plugin runs on the RT thread. Holds no ownership: it
/// notices when the plugin has been dropped.
pub struct StateTap {
    uri: String,
    alive: std::sync::Weak<()>,
    instance: *const livi::Instance,
}

// SAFETY: the pointer is only dereferenced in `Host::save_state` on the
// thread that owns the `Host`, and only while `alive` shows the plugin exists.
unsafe impl Send for StateTap {}

impl Plugin {
    /// A handle for [`Host::save_state`]. The instance lives in a heap
    /// allocation that does not move when the `Plugin` moves.
    pub fn state_tap(&self) -> StateTap {
        StateTap {
            uri: self.uri.clone(),
            alive: Arc::downgrade(&self.alive),
            instance: &self.insts[0].instance,
        }
    }
}

impl Host {
    /// The URID map and unmap features livi built (both share one map).
    fn urid_features(&self) -> (lv2_raw::LV2UridMap, lv2_sys::LV2_URID_Unmap, [&lv2_raw::LV2Feature; 2]) {
        static NONE: &std::ffi::CStr = c"urn:linuxmeeter:none";
        let dummy = lv2_raw::LV2Feature { uri: NONE.as_ptr(), data: std::ptr::null_mut() };
        // SAFETY: livi's first two features are urid:map and urid:unmap; their
        // data point to the LV2 structs, which are plain handle + fn pointer.
        let mut it = self.features.iter_features(&dummy);
        let (m, u) = (it.next().unwrap(), it.next().unwrap());
        let map = unsafe { std::ptr::read(m.data as *const lv2_raw::LV2UridMap) };
        let unmap = unsafe { std::ptr::read(u.data as *const lv2_sys::LV2_URID_Unmap) };
        // The feature references outlive this call (they live in `features`).
        let feats: [&lv2_raw::LV2Feature; 2] = unsafe { [&*(m as *const _), &*(u as *const _)] };
        (map, unmap, feats)
    }

    /// The running plugin's LV2 state (without port values) as a Turtle
    /// string; None when the plugin is gone or lilv fails.
    pub fn save_state(&self, tap: &StateTap) -> Option<String> {
        if tap.alive.strong_count() == 0 {
            return None;
        }
        let plugin = self.world.plugin_by_uri(&tap.uri)?;
        let (mut map, mut unmap, feats) = self.urid_features();
        let flags = lv2_sys::LV2_State_Flags(
            lv2_sys::LV2_State_Flags::LV2_STATE_IS_POD.0 | lv2_sys::LV2_State_Flags::LV2_STATE_IS_PORTABLE.0,
        );
        // SAFETY: `alive` shows the plugin (and with it the instance) still
        // exists; plugins are dropped only on this thread, so it cannot go
        // away during the call. Reading the instance concurrently with the
        // RT thread's `run()` is what LV2 allows for `save()`; no Rust
        // reference to the instance's mutable parts is formed.
        let instance = unsafe { &*tap.instance }.raw().instance();
        let state = plugin.raw().new_state_from_instance(
            instance,
            &mut map,
            None,
            None,
            None,
            None,
            None, // port values live in the slot's params, not in the state
            flags,
            feats,
        )?;
        state.to_string(&mut map, &mut unmap, STATE_URI, None)
    }

    /// Restore a state saved with [`Host::save_state`] into every instance
    /// of a plugin that is not running yet. Port values in it are ignored:
    /// the plugin's `Params` set them on the first run.
    pub fn restore_state(&self, plugin: &mut Plugin, state: &str) -> Result<(), HostError> {
        let st = self.world.state_from_string(&self.features, state).map_err(|e| HostError::State(format!("{e:?}")))?;
        for inst in &mut plugin.insts {
            inst.instance.restore_state(&st).map_err(|e| HostError::State(format!("{e:?}")))?;
        }
        Ok(())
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
    /// Latency the plugin reports (samples, f32 bits) after its last run;
    /// NaN = it reports none or has not run yet.
    latency: AtomicU32,
    /// f32 bits, one per control input port.
    values: Vec<AtomicU32>,
    ports: Vec<PortIndex>,
    symbols: HashMap<String, usize>,
    link: Arc<UiLink>,
    direct: Arc<Direct>,
}

/// A plugin window's direct access to the first instance (LV2
/// `instance-access`: the instance handle, `data-access`: the plugin's
/// `extension_data`), for UIs that require it (DPF with direct access, e.g.
/// Cardinal). Such a window calls into the running plugin from its own
/// thread, as the plugin was written for.
///
/// The instance must outlive the window: [`Plugin`]'s drop revokes the access
/// and waits until the window has run its cleanup ([`Direct::release`]). If
/// the window does not let go in time, the instances are leaked rather than
/// freed under it.
pub struct Direct {
    handle: *mut std::ffi::c_void,
    extension_data: Option<ExtensionData>,
    revoked: AtomicBool,
    /// A window holds the access.
    held: std::sync::Mutex<bool>,
    released: std::sync::Condvar,
}

// SAFETY: the pointers are only handed to a plugin window, which the plugin
// explicitly supports using from its UI thread; their lifetime is guarded by
// `revoked`/`held`.
unsafe impl Send for Direct {}
unsafe impl Sync for Direct {}

/// A plugin's `extension_data` function.
pub type ExtensionData = extern "C" fn(*const std::ffi::c_char) -> *const std::ffi::c_void;

/// How long a plugin's drop waits for its window to let go.
const DIRECT_RELEASE_WAIT: std::time::Duration = std::time::Duration::from_secs(3);

impl Direct {
    fn new(
        handle: *mut std::ffi::c_void,
        extension_data: Option<ExtensionData>,
    ) -> Self {
        Self { handle, extension_data, revoked: AtomicBool::new(false), held: Default::default(), released: Default::default() }
    }

    /// The instance handle (`instance-access`).
    pub fn handle(&self) -> *mut std::ffi::c_void {
        self.handle
    }

    /// The plugin's `extension_data` (`data-access`).
    pub fn extension_data(&self) -> Option<ExtensionData> {
        self.extension_data
    }

    /// A window takes the access; false if the plugin is going away or
    /// another window holds it.
    pub fn acquire(&self) -> bool {
        let mut held = self.held.lock().unwrap_or_else(|e| e.into_inner());
        if *held || self.revoked.load(Ordering::Acquire) {
            return false;
        }
        *held = true;
        true
    }

    /// The plugin is going away: the window must close.
    pub fn is_revoked(&self) -> bool {
        self.revoked.load(Ordering::Acquire)
    }

    /// The window ran its cleanup and no longer touches the instance.
    pub fn release(&self) {
        *self.held.lock().unwrap_or_else(|e| e.into_inner()) = false;
        self.released.notify_all();
    }

    /// Revoke and wait for the window; false if it did not let go in time.
    fn revoke_and_wait(&self, wait: std::time::Duration) -> bool {
        self.revoked.store(true, Ordering::Release);
        let held = self.held.lock().unwrap_or_else(|e| e.into_inner());
        let (held, _) = self.released.wait_timeout_while(held, wait, |h| *h).unwrap_or_else(|e| e.into_inner());
        !*held
    }
}

/// What a plugin instance and its window exchange besides control inputs:
/// atom messages both ways (LSP: graphs, meters, file loading) and the
/// control outputs. Only while a window is attached (`active`) does the RT
/// side fill it.
pub struct UiLink {
    active: AtomicBool,
    /// Plugin → window: `(atom output port index, LV2_Atom with body)`.
    to_ui: ring::ByteRing,
    /// Window → plugin: `(atom input port index, LV2_Atom with body)`.
    from_ui: ring::ByteRing,
    out_ports: Vec<u32>,
    /// f32 bits of each control output after the last run.
    outputs: Vec<AtomicU32>,
}

impl UiLink {
    pub(crate) fn attach(&self, on: bool) {
        if on {
            self.to_ui.clear();
        }
        self.active.store(on, Ordering::Release);
    }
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

    /// Latency (samples) the plugin reported in its last run; None if it
    /// reports none (or has not run yet). Read on any thread.
    pub fn latency_samples(&self) -> Option<f32> {
        let v = f32::from_bits(self.0.latency.load(Ordering::Relaxed));
        (v.is_finite() && v >= 0.0).then_some(v)
    }

    /// The instance's connection for its window ([`ui::open`]).
    pub fn ui_link(&self) -> Arc<UiLink> {
        self.0.link.clone()
    }

    /// Direct access for windows that require it ([`Direct`]).
    pub fn direct(&self) -> Arc<Direct> {
        self.0.direct.clone()
    }
}

/// One LV2 instance with its own port buffers.
struct Inst {
    instance: livi::Instance,
    /// Control values last given to this instance.
    cache: Vec<f32>,
    atom_in: Vec<LV2AtomSequence>,
    atom_out: Vec<LV2AtomSequence>,
}

/// An instantiated plugin for a stereo strip: one stereo instance, or two
/// mono instances (left, right) sharing the parameters. `run` is RT-safe.
///
/// Dual mono and the plugin's window: messages from the window reach both
/// instances; graphs, meters and control outputs come from the left one.
pub struct Plugin {
    /// Keeps [`Host::in_use`] true while this plugin exists.
    _host: Arc<()>,
    uri: String,
    /// See [`Direct`]; revoked on drop.
    direct: Arc<Direct>,
    /// Only `StateTap`s hold weak references: they see when it is gone.
    alive: Arc<()>,
    insts: Vec<Inst>,
    controls: Arc<Controls>,
    atom_in_ports: Vec<u32>,
    atom_out_ports: Vec<u32>,
    /// Control output with the plugin's latency, if it reports one.
    latency_port: Option<PortIndex>,
    outputs: Vec<PortIndex>,
    link: Arc<UiLink>,
    /// One window message on its way into an atom input (RT: preallocated).
    scratch: Vec<u8>,
}

/// Append one event (time 0) carrying `atom` (an LV2_Atom header plus body)
/// to a sequence; false when it does not fit. RT-safe.
fn push_atom(seq: &mut LV2AtomSequence, atom: &[u8]) -> bool {
    if atom.len() < 8 {
        return false;
    }
    let cap = seq.capacity() + 16; // the buffer, header included
    let base = seq.as_mut_ptr() as *mut u8;
    // SAFETY: header fields at their LV2 offsets; writes stay below `cap`.
    unsafe {
        let size = (base as *const u32).read_unaligned() as usize; // atom.size: body incl. 8-byte seq body header
        let end = 8 + size;
        let event = 8 + atom.len(); // time (i64) + atom
        let padded = (event + 7) & !7;
        if end + padded > cap {
            return false;
        }
        std::ptr::write_bytes(base.add(end), 0, 8);
        std::ptr::copy_nonoverlapping(atom.as_ptr(), base.add(end + 8), atom.len());
        (base as *mut u32).write_unaligned((size + padded) as u32);
    }
    true
}

impl Plugin {
    pub fn uri(&self) -> &str {
        &self.uri
    }

    /// Whether this runs as two mono instances.
    pub fn is_dual_mono(&self) -> bool {
        self.insts.len() == 2
    }

    /// Process `n ≤ MAX_BLOCK` samples. On a run error the input is copied
    /// through unchanged rather than leaving stale output.
    pub fn run(&mut self, input: [&[f32]; 2], output: [&mut [f32]; 2], n: usize) {
        for inst in &mut self.insts {
            for (i, v) in self.controls.values.iter().enumerate() {
                let v = f32::from_bits(v.load(Ordering::Relaxed));
                if v.to_bits() != inst.cache[i].to_bits() {
                    inst.instance.set_control_input(self.controls.ports[i], v);
                    inst.cache[i] = v;
                }
            }
            for a in &mut inst.atom_in {
                a.clear();
            }
            for a in &mut inst.atom_out {
                a.clear_as_chunk();
            }
        }
        let ui = self.link.active.load(Ordering::Acquire);
        if ui {
            // Window → plugin, into the matching atom input (of every instance).
            while let Some((port, len)) = self.link.from_ui.read(&mut self.scratch) {
                if let Some(k) = self.atom_in_ports.iter().position(|p| *p == port) {
                    for inst in &mut self.insts {
                        push_atom(&mut inst.atom_in[k], &self.scratch[..len]);
                    }
                }
            }
        }
        let [out_l, out_r] = output;
        // SAFETY (both runs): buffers are n samples long, n within the block
        // bounds the features were built with; ports match the plugin's
        // port counts (2/2 for one instance, 1/1 for each of two).
        let ok = if let [inst] = &mut self.insts[..] {
            let ports = EmptyPortConnections::new()
                .with_audio_inputs([&input[0][..n], &input[1][..n]].into_iter())
                .with_audio_outputs([&mut out_l[..n], &mut out_r[..n]].into_iter())
                .with_atom_sequence_inputs(inst.atom_in.iter())
                .with_atom_sequence_outputs(inst.atom_out.iter_mut());
            unsafe { inst.instance.run(n, ports) }.is_ok()
        } else {
            let mut ok = true;
            for (inst, (inp, out)) in self.insts.iter_mut().zip([(input[0], &mut *out_l), (input[1], &mut *out_r)]) {
                let ports = EmptyPortConnections::new()
                    .with_audio_inputs(std::iter::once(&inp[..n]))
                    .with_audio_outputs(std::iter::once(&mut out[..n]))
                    .with_atom_sequence_inputs(inst.atom_in.iter())
                    .with_atom_sequence_outputs(inst.atom_out.iter_mut());
                ok &= unsafe { inst.instance.run(n, ports) }.is_ok();
            }
            ok
        };
        if !ok {
            out_l[..n].copy_from_slice(&input[0][..n]);
            out_r[..n].copy_from_slice(&input[1][..n]);
        }
        if let Some(v) = self.latency_port.and_then(|i| self.insts[0].instance.control_output(i)) {
            self.controls.latency.store(v.to_bits(), Ordering::Relaxed);
        }
        if ui {
            self.publish_to_ui();
        }
    }

    /// Plugin → window: control outputs and every atom the plugin wrote
    /// (of the first instance: the left channel for dual mono).
    fn publish_to_ui(&self) {
        let first = &self.insts[0];
        for (k, &i) in self.outputs.iter().enumerate() {
            if let Some(v) = first.instance.control_output(i) {
                self.link.outputs[k].store(v.to_bits(), Ordering::Relaxed);
            }
        }
        for (seq, &port) in first.atom_out.iter().zip(&self.atom_out_ports) {
            for ev in seq.iter() {
                // The event's atom header sits right before its data.
                let header = unsafe {
                    std::slice::from_raw_parts(&ev.event.body as *const _ as *const u8, 8)
                };
                self.link.to_ui.write(port, &[header, ev.data]);
            }
        }
    }
}

impl Drop for Plugin {
    fn drop(&mut self) {
        // A window with direct access must be gone before the instances are.
        if !self.direct.revoke_and_wait(DIRECT_RELEASE_WAIT) {
            tracing::warn!("{}: its window still holds the instance; leaking the instance", self.uri);
            std::mem::forget(std::mem::take(&mut self.insts));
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
