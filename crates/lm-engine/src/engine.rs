//! The assembled engine: one thread owning the PipeWire main loop, driven by
//! [`EngineCommand`]s, emitting [`EngineEvent`]s.
//!
//! Everything the spikes proved lives here: in-process filter-chain modules
//! (strips/buses), the link reconciler (routing matrix + meter taps), Props
//! pods for volume/mute/DSP params, and the 30 Hz meter drain.

use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::rc::Rc;
use std::sync::Arc;
use std::sync::mpsc;
use std::time::Duration;

use lm_protocol::{
    AppState, BusId, BusState, CompParams, DeviceInfo, EngineCommand, EngineEvent, EqParams,
    GateParams, LimiterParams, StripApp, StripId, StripKind, StripState, Target,
};
use pipewire::context::ContextRc;
use pipewire::core::CoreRc;
use pipewire::main_loop::MainLoopRc;
use pipewire::metadata::Metadata;
use pipewire::node::Node;
use pipewire::proxy::Listener as ProxyListener;
use pipewire::types::ObjectType;

use crate::filterchain::{bus_args, hardware_strip_args, virtual_strip_args, LoadedModule};
use crate::links::{Endpoint, LinkManager};
use crate::meter::MeterTap;
use crate::mixer::dsp::{self, MixControls};
use crate::mixer::node::{
    bus_port_prefix, parse_latency_pod, strip_port_prefix, virtual_device, DeviceClass, LatencyInfo, MixerNode, ENGINE_NODE,
};
use crate::params;
use crate::registry::{parse, GraphModel};

pub struct EngineHandle {
    pub cmd_tx: pipewire::channel::Sender<EngineCommand>,
    pub evt_rx: mpsc::Receiver<EngineEvent>,
}

pub fn spawn() -> EngineHandle {
    let (cmd_tx, cmd_rx) = pipewire::channel::channel::<EngineCommand>();
    let (evt_tx, evt_rx) = mpsc::channel::<EngineEvent>();
    std::thread::Builder::new()
        .name("lm-engine".into())
        .spawn(move || {
            if let Err(e) = run(cmd_rx, evt_tx) {
                tracing::error!("engine thread died: {e}");
            }
        })
        .expect("spawn engine thread");
    EngineHandle { cmd_tx, evt_rx }
}

struct Engine {
    context: ContextRc,
    core: CoreRc,
    evt_tx: mpsc::Sender<EngineEvent>,
    app: AppState,
    model: GraphModel,
    links: LinkManager,
    strip_modules: HashMap<StripId, LoadedModule>,
    bus_modules: HashMap<BusId, LoadedModule>,
    strip_taps: Vec<MeterTap>,
    bus_taps: Vec<MeterTap>,
    /// Control-node name -> bound proxy (Props target for volume/mute/DSP).
    nodes: HashMap<String, Node>,
    /// Names we want to bind when they appear.
    wanted_controls: HashSet<String>,
    /// Keep metadata proxy + listener alive.
    metadata: Option<(Metadata, Box<dyn ProxyListener>)>,
    default_sink: Option<String>,
    default_source: Option<String>,
    built: bool,
    dirty: bool,
    seq: u32,
    /// Whether the 30 Hz drain emits. Off while the window is hidden.
    meters_on: bool,
    /// `LM_ENGINE=mixer`: single-node engine instead of filter-chain modules.
    use_mixer: bool,
    mixer: Option<Mixer>,
    /// LV2 host, loaded on a background thread (≈2 s) so startup is not blocked.
    host: Option<lm_host::Host>,
    host_rx: Option<mpsc::Receiver<lm_host::Host>>,
    /// Control symbols already reported missing (warn once).
    missing_controls: RefCell<HashSet<String>>,
    /// Previous RT report (detect driver/quantum changes) and its rate.
    last_rt: crate::mixer::dsp::RtReport,
    /// Output sync: bound `bus.*` ports of `lm.engine`, by global id, with
    /// their Latency subscription.
    bus_ports: HashMap<u32, (pipewire::port::Port, pipewire::port::PortListener)>,
    /// Latency the linked devices report on those ports (direction INPUT).
    bus_latency: Rc<RefCell<HashMap<u32, (BusId, LatencyInfo)>>>,
    /// Bound playback streams (application volume), by global id.
    stream_nodes: HashMap<u32, (Node, pipewire::node::NodeListener)>,
    /// Their last reported `channelVolumes`: (mean linear volume, channels).
    stream_volume: Rc<RefCell<HashMap<u32, (f32, usize)>>>,
    /// Set by the Props listeners; the 30 Hz tick republishes the apps.
    stream_volume_dirty: Rc<std::cell::Cell<bool>>,
    /// Strip whose spectrum the EQ panel shows (`SetAnalyzer`).
    analyzer_strip: Option<StripId>,
    /// Analyzer write counter at the last spectrum (skip when nothing new).
    analyzer_seen: u64,
    analyzer: crate::mixer::spectrum::Analyzer,
    analyzer_buf: (Vec<f32>, Vec<f32>),
    last_rt_rate: u32,
    diag_ticks: u32,
    /// Remembered strip per application (profile `app_strips`): set by
    /// `MoveStreams`, applied to every new stream of that application.
    app_strips: BTreeMap<String, StripId>,
    /// Streams still to be moved to their remembered strip, by global id.
    app_pending: HashMap<u32, AppMove>,
}

/// A stream on its way to the strip its application was last moved to.
#[derive(Debug, Clone, Copy, PartialEq)]
struct AppMove {
    strip: StripId,
    /// Moves sent so far.
    attempts: u8,
    /// Ticks (33 ms) before the next look: the session manager restores its
    /// own remembered target first, and relinking takes a moment.
    wait: u8,
}

/// Moves per stream before giving up (no session manager, strip gone …).
const APP_MOVE_ATTEMPTS: u8 = 5;
/// First look after the stream appears (~100 ms), then between attempts (~0.5 s).
const APP_MOVE_FIRST_WAIT: u8 = 3;
const APP_MOVE_RETRY_WAIT: u8 = 15;

/// Single-node engine state (see `crate::mixer`). Field order is drop order:
/// the node goes first, then the virtual devices.
struct Mixer {
    node: Option<MixerNode>,
    /// Virtual sinks/sources by node name. Kept across node rebuilds
    /// (add/remove strip) so apps playing into other strips keep their sink.
    devices: HashMap<String, Node>,
    controls: Arc<MixControls>,
    /// Handles to the plugins of the installed (or offered) DSP set.
    params: Option<DspParams>,
}

/// Plugin parameter handles, parallel to `Dsp` (strips: app order; buses:
/// `BusId::ALL` order). `None` = that plugin is not installed.
struct DspParams {
    rate: u32,
    strips: Vec<StripParams>,
    buses: Vec<Option<lm_host::Params>>,
}

struct StripParams {
    gate: Option<lm_host::Params>,
    comp: Option<lm_host::Params>,
    eq: Option<lm_host::Params>,
}

/// Engine selection. Default stays filter-chain until Phase 3 of
/// docs/PlanEngineEinzelnode.md.
fn mixer_requested() -> bool {
    std::env::var("LM_ENGINE").is_ok_and(|v| v == "mixer")
}

/// Instantiate every strip's gate → comp → EQ and every bus's limiter at
/// `rate`. A plugin that fails is left out (logged) instead of failing the
/// whole mixer.
fn build_dsp(host: &lm_host::Host, rate: u32, strips: &[StripState]) -> (Box<dsp::Dsp>, DspParams) {
    let make = |uri: &str| match host.instantiate(uri, rate as f64) {
        Ok(pair) => Some(pair),
        Err(e) => {
            tracing::error!("{e}");
            None
        }
    };
    let eq_uri = host.eq_uri();
    if eq_uri.is_none() {
        tracing::error!("no LSP parametric EQ installed; strips run without EQ");
    }

    let mut chains = Vec::new();
    let mut taps = Vec::new();
    let mut strip_params = Vec::new();
    for _ in strips {
        let mut plugins = Vec::new();
        let mut take = |pair: Option<(lm_host::Plugin, lm_host::Params)>| {
            pair.map(|(p, params)| {
                plugins.push(p);
                params
            })
        };
        let gate = take(make(lm_host::LSP_GATE));
        let comp = take(make(lm_host::LSP_COMP));
        // Plugin order gate → comp → EQ; positions count only loaded plugins.
        taps.push(dsp::StripTaps {
            after_gate: gate.is_some() as usize,
            eq_input: gate.is_some() as usize + comp.is_some() as usize,
        });
        let eq = take(eq_uri.and_then(make));
        chains.push(lm_host::Chain::new(plugins));
        strip_params.push(StripParams { gate, comp, eq });
    }

    let mut bus_chains = Vec::new();
    let mut bus_params = Vec::new();
    for _ in BusId::ALL {
        match make(lm_host::LSP_LIMITER) {
            Some((p, params)) => {
                for (k, v) in params::LIMITER_FIXED {
                    params.set(k, *v);
                }
                bus_chains.push(lm_host::Chain::new(vec![p]));
                bus_params.push(Some(params));
            }
            None => {
                bus_chains.push(lm_host::Chain::new(Vec::new()));
                bus_params.push(None);
            }
        }
    }

    (
        Box::new(dsp::Dsp { rate, strips: chains, taps, buses: bus_chains }),
        DspParams { rate, strips: strip_params, buses: bus_params },
    )
}

fn bus_index(id: BusId) -> usize {
    BusId::ALL.iter().position(|b| *b == id).expect("BusId::ALL is complete")
}

/// Where a strip's audio comes from: its own virtual sink, or the hardware device.
fn strip_source(strip: &StripState) -> Option<Endpoint> {
    match (&strip.kind, &strip.hw_key) {
        (StripKind::Hardware, Some(hw)) => Some(Endpoint::node(hw)),
        (StripKind::Hardware, None) => None,
        _ => Some(Endpoint::node(&strip.node_base())),
    }
}

/// Where a bus's audio goes: the hardware target (A), or its virtual mic (B).
fn bus_sink(bus: &BusState) -> Endpoint {
    match &bus.target_hw_key {
        Some(hw) => Endpoint::node(hw),
        None => Endpoint::node(&bus.node_base()),
    }
}

impl Engine {
    fn send_state(&mut self) {
        self.dirty = true;
        self.publish_state();
    }

    /// Send the current state without marking the profile dirty (runtime
    /// changes only, e.g. which apps play where).
    fn publish_state(&mut self) {
        self.refresh_devices();
        self.app.can_edit_strips = self.use_mixer;
        self.refresh_sync_display();
        self.refresh_apps();
        let _ = self.evt_tx.send(EngineEvent::State(self.app.clone()));
    }

    /// Recompute which applications play into each virtual strip. Returns
    /// whether anything changed.
    fn refresh_apps(&mut self) -> bool {
        let mut changed = false;
        for s in &mut self.app.strips {
            let mut apps = if s.kind == StripKind::Virtual { strip_apps(&self.model, &s.node_base()) } else { Vec::new() };
            let volumes = self.stream_volume.borrow();
            for a in &mut apps {
                a.volume = a.streams.iter().find_map(|id| volumes.get(id).map(|v| v.0));
            }
            drop(volumes);
            if s.apps != apps {
                s.apps = apps;
                changed = true;
            }
        }
        changed
    }

    /// `MoveStreams`: like `pactl move-sink-input` – set the streams'
    /// `target.object` in the "default" metadata; the session manager
    /// relinks them (and remembers the choice per application).
    /// The user's choice: remember it per application (also for later
    /// streams and restarts) and move the streams now.
    fn move_streams(&mut self, streams: &[u32], strip: StripId) {
        let is_virtual = self.app.strips.iter().any(|s| s.id == strip && s.kind == StripKind::Virtual);
        for id in streams {
            self.app_pending.remove(id);
            let Some(n) = self.model.nodes.get(id) else { continue };
            if is_virtual && n.media_class.starts_with("Stream/Output/Audio") {
                let app = app_key(n);
                if self.app_strips.get(&app) != Some(&strip) {
                    tracing::info!("remember {app:?} on strip {strip}");
                    self.app_strips.insert(app, strip);
                    self.dirty = true;
                }
            }
        }
        self.move_streams_to(streams, strip);
    }

    fn move_streams_to(&mut self, streams: &[u32], strip: StripId) {
        let Some(target) = self.app.strips.iter().find(|s| s.id == strip && s.kind == StripKind::Virtual) else {
            tracing::warn!("move streams: strip {strip} is not a virtual strip");
            return;
        };
        let Some(sink) = self.model.node_by_name(&target.node_base()) else {
            tracing::warn!("move streams: device {} not in the graph", target.node_base());
            return;
        };
        let (sink_id, sink_serial) = (sink.id, sink.serial);
        let Some((md, _)) = &self.metadata else {
            tracing::warn!("move streams: no session manager (\"default\" metadata), cannot move");
            return;
        };
        for &id in streams {
            let Some(n) = self.model.nodes.get(&id) else { continue };
            if !n.media_class.starts_with("Stream/Output/Audio") {
                continue;
            }
            tracing::info!(
                target: "lm_diag",
                "move stream {id} ({}) -> {} (serial {sink_serial})",
                n.app_name.as_deref().unwrap_or(&n.name),
                target.node_base()
            );
            md.set_property(id, "target.object", Some("Spa:Id"), Some(&sink_serial.to_string()));
            md.set_property(id, "target.node", Some("Spa:Id"), Some(&sink_id.to_string()));
        }
    }

    /// A new playback stream: queue it if its application has a remembered strip.
    fn queue_app_move(&mut self, id: u32) {
        let Some(n) = self.model.nodes.get(&id) else { return };
        if !n.media_class.starts_with("Stream/Output/Audio") {
            return;
        }
        if let Some(&strip) = self.app_strips.get(&app_key(n)) {
            self.app_pending.insert(id, AppMove { strip, attempts: 0, wait: APP_MOVE_FIRST_WAIT });
        }
    }

    /// 30 Hz: move queued streams until they are linked to their strip.
    fn apply_app_moves(&mut self) {
        if self.app_pending.is_empty() {
            return;
        }
        let mut send = Vec::new();
        let mut give_up = Vec::new();
        let (model, strips) = (&self.model, &self.app.strips);
        self.app_pending.retain(|&id, mv| {
            if !model.nodes.contains_key(&id) {
                return false; // stream ended
            }
            let Some(strip) = strips.iter().find(|s| s.id == mv.strip && s.kind == StripKind::Virtual) else {
                return false; // strip removed
            };
            let sink = model.node_by_name(&strip.node_base()).map(|n| n.id);
            let linked: Vec<u32> = model.links.values().filter(|l| l.output_node == id).map(|l| l.input_node).collect();
            match app_move_step(mv, sink, &linked) {
                AppStep::Wait => true,
                AppStep::Done => false,
                AppStep::Move => {
                    send.push((id, mv.strip));
                    true
                }
                AppStep::GiveUp => {
                    give_up.push((id, mv.strip));
                    false
                }
            }
        });
        for (id, strip) in give_up {
            tracing::warn!("stream {id}: could not move it to its remembered strip {strip}");
        }
        for (id, strip) in send {
            self.move_streams_to(&[id], strip);
        }
    }

    fn save_now(&mut self) {
        if !self.built {
            return;
        }
        let profile = crate::persist::Profile {
            app_strips: self.app_strips.clone(),
            take_default_output: self.app.take_default_output,
            strips: self.app.strips.clone(),
            buses: self.app.buses.clone(),
        };
        if let Err(e) = crate::persist::save_profile(&self.app.profile_name, &profile) {
            tracing::warn!("profile save failed: {e}");
        }
        let _ = crate::persist::save_config(&crate::persist::Config {
            last_profile: self.app.profile_name.clone(),
        });
        self.dirty = false;
    }

    fn refresh_devices(&mut self) {
        let mut devices: Vec<DeviceInfo> = self
            .model
            .nodes
            .values()
            .filter(|n| {
                (n.media_class == "Audio/Sink" || n.media_class == "Audio/Source")
                    && (n.name.starts_with("alsa_") || n.name.starts_with("bluez_"))
            })
            .map(|n| DeviceInfo {
                node_name: n.name.clone(),
                description: n.description.clone(),
                media_class: n.media_class.clone(),
                serial: n.serial,
                channels: 2,
            })
            .collect();
        devices.sort_by(|a, b| a.node_name.cmp(&b.node_name));
        if remember_device_labels(&mut self.app.strips, &mut self.app.buses, &devices) {
            self.dirty = true;
        }
        self.app.devices = devices;
    }

    // ---- graph construction -------------------------------------------------

    fn build_graph(&mut self) {
        if self.built {
            return;
        }
        let profile_name = crate::persist::load_config().last_profile;
        if let Some(p) = crate::persist::load_profile(&profile_name) {
            self.app.strips = p.strips;
            self.app.buses = p.buses;
            self.app.take_default_output = p.take_default_output;
            self.app.profile_name = profile_name;
            self.app_strips = p.app_strips;
            // Applications already playing: back to their strips.
            if self.use_mixer {
                let streams: Vec<u32> = self.model.nodes.keys().copied().collect();
                for id in streams {
                    self.queue_app_move(id);
                }
            }
            for s in &mut self.app.strips {
                if s.kind == StripKind::Hardware {
                    s.online = s
                        .hw_key
                        .as_deref()
                        .is_some_and(|k| self.model.nodes.values().any(|n| n.name == k));
                }
            }
            self.finish_build();
            return;
        }
        let default_sink = self
            .default_sink
            .clone()
            .or_else(|| self.first_node("Audio/Sink"));
        let Some(default_sink) = default_sink else {
            tracing::warn!("no audio sink found yet; deferring graph build");
            return;
        };
        let default_source = self.default_source.clone().or_else(|| self.first_node("Audio/Source"));
        let second_sink = self
            .model
            .nodes
            .values()
            .filter(|n| n.media_class == "Audio/Sink" && n.name.starts_with("alsa_output") && n.name != default_sink)
            .map(|n| n.name.clone())
            .next();

        // Default mixer: safe routes only (mic never feeds speakers by default).
        let mut strips = Vec::new();
        let mut next_id: StripId = 1;
        if let Some(src) = &default_source {
            strips.push(StripState {
                id: next_id,
                kind: StripKind::Hardware,
                label: "Mic".into(),
                hw_key: Some(src.clone()),
                hw_label: None,
                online: true,
                gain_db: 0.0,
                mute: false,
                solo: false,
                routes: routes(&[BusId::B1]),
                gate: GateParams::default(),
                comp: CompParams::default(),
                eq: EqParams::default(),
                sync: false,
                sync_delay_ms: Default::default(),
                apps: Vec::new(),
            });
            next_id += 1;
        }
        for (label, on) in [("System", vec![BusId::A1]), ("Music", vec![BusId::A1]), ("Chat", vec![BusId::A1, BusId::B1])] {
            strips.push(StripState {
                id: next_id,
                kind: StripKind::Virtual,
                label: label.into(),
                hw_key: None,
                hw_label: None,
                online: true,
                gain_db: 0.0,
                mute: false,
                solo: false,
                routes: routes(&on),
                gate: GateParams::default(),
                comp: CompParams::default(),
                eq: EqParams::default(),
                sync: false,
                sync_delay_ms: Default::default(),
                apps: Vec::new(),
            });
            next_id += 1;
        }
        let buses = vec![
            bus(BusId::A1, "Speakers", Some(default_sink.clone())),
            bus(BusId::A2, "Headphones", Some(second_sink.unwrap_or(default_sink))),
            bus(BusId::B1, "Stream Mic", None),
            bus(BusId::B2, "Aux", None),
        ];
        self.app.strips = strips;
        self.app.buses = buses;
        self.app.profile_name = "Default".into();
        self.finish_build();
    }

    /// Loads modules, routes, and taps for whatever `self.app` describes.
    fn finish_build(&mut self) {
        if self.use_mixer {
            self.build_mixer();
            self.built = true;
            self.reconcile();
            if self.app.take_default_output {
                self.apply_default_output(true);
            }
            self.send_state();
            self.save_now();
            tracing::info!(
                "graph built (single-node mixer): {} strips, {} buses",
                self.app.strips.len(),
                self.app.buses.len()
            );
            return;
        }
        // Load modules.
        for strip in self.app.strips.clone() {
            self.load_strip_module(&strip);
        }
        for b in self.app.buses.clone() {
            self.load_bus_module(&b);
        }

        // Routing matrix.
        for strip in &self.app.strips {
            for (bus_id, on) in &strip.routes {
                if *on {
                    if let Some(b) = self.app.buses.iter().find(|b| b.id == *bus_id) {
                        self.links.set_route(&strip.out_node(), &b.in_node(), true);
                    }
                }
            }
        }

        // Meter taps (linked through the same reconciler).
        for strip in &self.app.strips {
            match MeterTap::new(self.core.clone(), &format!("s{}", strip.id)) {
                Ok(tap) => {
                    self.links.set_route(&strip.out_node(), &tap.node_name.clone(), true);
                    self.strip_taps.push(tap);
                }
                Err(e) => tracing::warn!("strip tap failed: {e}"),
            }
        }
        for b in &self.app.buses {
            match MeterTap::new(self.core.clone(), &format!("b{:?}", b.id).to_lowercase()) {
                Ok(tap) => {
                    self.links.set_route(&b.tap_node(), &tap.node_name.clone(), true);
                    self.bus_taps.push(tap);
                }
                Err(e) => tracing::warn!("bus tap failed: {e}"),
            }
        }

        self.built = true;
        self.reconcile();
        if self.app.take_default_output {
            self.apply_default_output(true);
        }
        self.send_state();
        self.save_now(); // ensure the profile file exists from first launch
        tracing::info!("graph built: {} strips, {} buses", self.app.strips.len(), self.app.buses.len());
    }

    // ---- single-node mixer ----------------------------------------------------

    fn build_mixer(&mut self) {
        // With a session manager (its "default" metadata exists) WirePlumber
        // configures the ports of our virtual devices, as for any null sink;
        // configuring them ourselves as well races its session-item
        // activation, and an inactive item is never chosen as default nor
        // linked to streams (BUG-016, logs 2026-12-02). Without one (test
        // daemon) nothing would configure them, so we do.
        tracing::info!(
            target: "lm_diag",
            "virtual device ports configured by {}",
            if self.own_device_ports() { "LinuxMeeter (no session manager)" } else { "the session manager" }
        );
        let mut devices = HashMap::new();
        for s in self.app.strips.clone().iter().filter(|s| s.kind == StripKind::Virtual) {
            if let Some(n) = self.create_strip_device(s) {
                devices.insert(s.node_base(), n);
            }
        }
        let own_ports = self.own_device_ports();
        for b in self.app.buses.iter().filter(|b| b.target_hw_key.is_none()) {
            match virtual_device(&self.core, &b.node_base(), &format!("LM {}", b.label), DeviceClass::Source, own_ports) {
                Ok(n) => {
                    devices.insert(b.node_base(), n);
                }
                Err(e) => tracing::error!("virtual mic for bus {:?} failed: {e}", b.id),
            }
        }
        for s in &self.app.strips {
            if let Some(src) = strip_source(s) {
                self.links.set_endpoint_route(src, Endpoint::ports(ENGINE_NODE, &strip_port_prefix(s.id)), true);
            }
        }
        for b in &self.app.buses {
            self.links.set_endpoint_route(Endpoint::ports(ENGINE_NODE, &bus_port_prefix(b.id)), bus_sink(b), true);
        }
        self.mixer_install_node(devices);
    }

    fn own_device_ports(&self) -> bool {
        self.metadata.is_none()
    }

    fn create_strip_device(&self, s: &StripState) -> Option<Node> {
        match virtual_device(&self.core, &s.node_base(), &format!("LM {}", s.label), DeviceClass::Sink, self.own_device_ports()) {
            Ok(n) => Some(n),
            Err(e) => {
                tracing::error!("virtual device for strip {} failed: {e}", s.label);
                None
            }
        }
    }

    /// (Re)create `lm.engine` for the current strip list. The node's ports are
    /// fixed at creation, so a changed strip list means a new node: the old
    /// one is destroyed first (its links go with it), the LinkManager's routes
    /// relink the new ports as they appear, and the DSP is rebuilt by
    /// `mixer_dsp_tick` once the new node reports its rate. Audio pauses
    /// briefly; the virtual devices stay.
    fn mixer_install_node(&mut self, devices: HashMap<String, Node>) {
        if let Some(mut old) = self.mixer.take() {
            old.node = None; // destroy before creating the replacement
        }
        let ids: Vec<StripId> = self.app.strips.iter().map(|s| s.id).collect();
        let controls = Arc::new(MixControls::new(ids.len()));
        let node = match MixerNode::new(&self.core, &ids, controls.clone()) {
            Ok(n) => Some(n),
            Err(e) => {
                tracing::error!("{ENGINE_NODE} failed: {e}");
                None
            }
        };
        self.mixer = Some(Mixer { node, devices, controls, params: None });
        self.apply_analyzer();
        self.last_rt = Default::default();
        self.mixer_sync();
    }

    /// `AddStrip` (single-node engine).
    fn mixer_add_strip(&mut self, kind: StripKind) {
        let id = self.app.strips.iter().map(|s| s.id).max().unwrap_or(0) + 1;
        let (label, default_routes) = match kind {
            StripKind::Hardware => (format!("Input {id}"), [BusId::B1]),
            StripKind::Virtual => (format!("Virtual {id}"), [BusId::A1]),
        };
        let strip = StripState {
            id,
            kind,
            label,
            hw_key: None,
            hw_label: None,
            online: true,
            gain_db: 0.0,
            mute: false,
            solo: false,
            routes: BusId::ALL.iter().map(|b| (*b, default_routes.contains(b))).collect(),
            gate: GateParams::default(),
            comp: CompParams::default(),
            eq: EqParams::default(),
            sync: false,
            sync_delay_ms: Default::default(),
            apps: Vec::new(),
        };
        tracing::info!("add strip {id} ({kind:?}, {:?})", strip.label);
        let mut devices = self.mixer.as_mut().map(|m| std::mem::take(&mut m.devices)).unwrap_or_default();
        if kind == StripKind::Virtual {
            if let Some(n) = self.create_strip_device(&strip) {
                devices.insert(strip.node_base(), n);
            }
        }
        if let Some(src) = strip_source(&strip) {
            self.links.set_endpoint_route(src, Endpoint::ports(ENGINE_NODE, &strip_port_prefix(id)), true);
        }
        self.app.strips.push(strip);
        self.mixer_install_node(devices);
        self.reconcile();
    }

    /// `SetStripLabel`. The label is ours alone; the system device of a
    /// virtual strip carries it as "LM <label>" in `node.description`, which
    /// cannot change on a live server-side node. So in the single-node engine
    /// the device is recreated (same node name: routes and the default-output
    /// metadata relink it) — but only while no app plays into it, because
    /// recreating it would drop those streams onto another sink. Otherwise,
    /// and in the filter-chain engine, the device name follows at next start.
    fn rename_strip(&mut self, id: StripId, label: &str) {
        let label = clean_label(label);
        if label.is_empty() {
            return;
        }
        let Some(strip) = self.app.strips.iter_mut().find(|s| s.id == id) else { return };
        if strip.label == label {
            return;
        }
        tracing::info!("rename strip {id}: {:?} -> {label:?}", strip.label);
        strip.label = label;
        let strip = strip.clone();
        if !self.use_mixer || strip.kind != StripKind::Virtual {
            return;
        }
        let name = strip.node_base();
        let busy = self.model.node_by_name(&name).is_some_and(|n| {
            let nid = n.id;
            self.model.links.values().any(|l| l.input_node == nid)
        });
        if busy {
            tracing::info!("device {name} is in use; its system name changes at next start");
            return;
        }
        if let Some(m) = self.mixer.as_mut() {
            m.devices.remove(&name); // destroy first, then recreate under the same name
        }
        if let Some(n) = self.create_strip_device(&strip) {
            if let Some(m) = self.mixer.as_mut() {
                m.devices.insert(name, n);
            }
        }
    }

    /// `RemoveStrip` (single-node engine).
    fn mixer_remove_strip(&mut self, id: StripId) {
        let Some(pos) = self.app.strips.iter().position(|s| s.id == id) else { return };
        let strip = self.app.strips.remove(pos);
        tracing::info!("remove strip {id} ({:?})", strip.label);
        // Its applications go back to the session manager's choice.
        self.app_strips.retain(|_, s| *s != id);
        self.app_pending.retain(|_, mv| mv.strip != id);
        self.links.clear_routes_into(&Endpoint::ports(ENGINE_NODE, &strip_port_prefix(id)));
        let mut devices = self.mixer.as_mut().map(|m| std::mem::take(&mut m.devices)).unwrap_or_default();
        devices.remove(&strip.node_base()); // drops the virtual sink, if any
        self.mixer_install_node(devices);
        self.reconcile();
        // The System strip (first virtual) may have been the default output:
        // hand the role to the next virtual strip, or restore the hardware
        // default when none is left.
        if self.app.take_default_output {
            let any_virtual = self.app.strips.iter().any(|s| s.kind == StripKind::Virtual);
            self.apply_default_output(any_virtual);
        }
    }

    /// Push every gain/mute/solo/route target into the RT controls. Cheap
    /// (a few atomic stores), so every relevant command just calls this.
    fn mixer_sync(&self) {
        let Some(m) = &self.mixer else { return };
        let any_solo = self.app.strips.iter().any(|s| s.solo);
        for (s, ctl) in self.app.strips.iter().zip(&m.controls.strips) {
            ctl.gain.store(dsp::strip_gain(s.gain_db, s.mute, s.solo, any_solo));
            let bits = s
                .routes
                .iter()
                .filter(|(_, on)| **on)
                .fold(0u32, |acc, (b, _)| acc | 1 << bus_index(*b));
            ctl.routes.store(bits, std::sync::atomic::Ordering::Relaxed);
        }
        for b in &self.app.buses {
            m.controls.buses[bus_index(b.id)].gain.store(dsp::bus_gain(b.gain_db, b.mute));
        }
        self.mixer_sync_delays();
    }

    /// Reported device latency per bus in ms (max over the bus's ports), at
    /// the graph's current quantum and rate.
    fn reported_bus_latency_ms(&self) -> HashMap<BusId, f32> {
        let Some(m) = &self.mixer else { return HashMap::new() };
        let rate = m.controls.rate.load(std::sync::atomic::Ordering::Relaxed);
        let quantum = self.last_rt.quantum;
        let mut out: HashMap<BusId, f32> = HashMap::new();
        for (bus, info) in self.bus_latency.borrow().values() {
            let ms = (info.seconds(quantum, rate) * 1000.0) as f32;
            let e = out.entry(*bus).or_insert(0.0);
            *e = e.max(ms);
        }
        out
    }

    /// Output sync: delays (ms) per strip, in `app.strips` order, plus the
    /// per-bus inputs (reported device latency, extra delay) they came from.
    fn compute_sync_delays(&self) -> (Vec<HashMap<BusId, f32>>, Vec<SyncBus>) {
        let reported = self.reported_bus_latency_ms();
        let latency: Vec<SyncBus> = self
            .app
            .buses
            .iter()
            .filter(|b| b.target_hw_key.is_some())
            .map(|b| SyncBus { bus: b.id, latency_ms: reported.get(&b.id).copied().unwrap_or(0.0), extra_ms: b.extra_delay_ms })
            .collect();
        (self.app.strips.iter().map(|s| sync_delays_ms(s, &latency)).collect(), latency)
    }

    /// Output sync: write every strip's per-bus send delay into the RT controls.
    fn mixer_sync_delays(&self) {
        let Some(m) = &self.mixer else { return };
        let rate = m.controls.rate.load(std::sync::atomic::Ordering::Relaxed);
        let (delays, _) = self.compute_sync_delays();
        for (delays, ctl) in delays.iter().zip(&m.controls.strips) {
            for (b, d) in BusId::ALL.iter().zip(&ctl.delay) {
                let ms = delays.get(b).copied().unwrap_or(0.0);
                d.store((ms * rate as f32 / 1000.0).round() as u32, std::sync::atomic::Ordering::Relaxed);
            }
        }
    }

    /// Mirror the applied delays into the strip state (shown under SYNC) and
    /// log changes. Reads back the RT atomics, so the display shows what the
    /// DSP really uses, not just what was computed.
    fn refresh_sync_display(&mut self) {
        let Some(m) = &self.mixer else { return };
        let rate = m.controls.rate.load(std::sync::atomic::Ordering::Relaxed);
        let applied: Vec<BTreeMap<BusId, f32>> = m
            .controls
            .strips
            .iter()
            .map(|ctl| {
                BusId::ALL
                    .iter()
                    .zip(&ctl.delay)
                    .map(|(b, d)| (*b, d.load(std::sync::atomic::Ordering::Relaxed)))
                    .filter(|(_, n)| *n > 0 && rate > 0)
                    .map(|(b, n)| (b, n as f32 * 1000.0 / rate as f32))
                    .collect()
            })
            .collect();
        let (_, latency) = self.compute_sync_delays();
        for (s, shown) in self.app.strips.iter_mut().zip(applied) {
            if s.sync_delay_ms != shown {
                tracing::info!(
                    target: "lm_diag",
                    "sync strip {} ({}): sync={} routes={:?} buses={:?} -> delays {:?} ms (rate {rate})",
                    s.id,
                    s.label,
                    s.sync,
                    s.routes.iter().filter(|(_, on)| **on).map(|(b, _)| *b).collect::<Vec<_>>(),
                    latency,
                    shown
                );
                s.sync_delay_ms = shown;
            }
        }
    }

    /// Timer: pick up changed device latencies (device switched, Bluetooth
    /// codec changed, quantum changed), show them, resync.
    fn mixer_update_latency(&mut self) {
        if self.mixer.is_none() {
            return;
        }
        let reported = self.reported_bus_latency_ms();
        let mut changed = false;
        for b in &mut self.app.buses {
            let new = if b.target_hw_key.is_some() { reported.get(&b.id).copied() } else { None };
            let differs = match (b.device_latency_ms, new) {
                (Some(a), Some(n)) => (a - n).abs() >= 0.5,
                (a, n) => a.is_some() != n.is_some(),
            };
            if differs {
                tracing::info!(target: "lm_diag", "bus {:?}: device latency {:?} ms -> {new:?} ms", b.id, b.device_latency_ms);
                b.device_latency_ms = new;
                changed = true;
            }
        }
        if changed {
            self.mixer_sync_delays();
            self.send_state();
        }
    }

    /// Point the RT analyzer tap at `analyzer_strip` (or switch it off).
    fn apply_analyzer(&mut self) {
        let Some(m) = &self.mixer else { return };
        let idx = self
            .analyzer_strip
            .and_then(|id| self.app.strips.iter().position(|s| s.id == id))
            .map_or(u32::MAX, |i| i as u32);
        m.controls.analyzer.strip.store(idx, std::sync::atomic::Ordering::Relaxed);
        self.analyzer_seen = m.controls.analyzer.written.load(std::sync::atomic::Ordering::Relaxed);
        // Discard levels of the previously analysed strip.
        m.controls.analyzer.dyn_in.drain();
        m.controls.analyzer.dyn_mid.drain();
        m.controls.analyzer.dyn_out.drain();
    }

    /// 30 Hz: levels around the dynamics of the analysed strip. Sent every
    /// tick (silence included) so the panel's level history keeps time.
    fn dynamics_frame(&mut self) -> Option<lm_protocol::DynamicsFrame> {
        let strip = self.analyzer_strip?;
        let m = self.mixer.as_ref()?;
        let [il, ir, ..] = m.controls.analyzer.dyn_in.drain();
        let [gl, gr, ..] = m.controls.analyzer.dyn_mid.drain();
        let [ol, or, ..] = m.controls.analyzer.dyn_out.drain();
        Some(lm_protocol::DynamicsFrame { strip, input_db: il.max(ir), gate_db: gl.max(gr), output_db: ol.max(or) })
    }

    /// 30 Hz: spectrum of the analysed strip, if new audio arrived.
    fn spectrum_frame(&mut self) -> Option<lm_protocol::SpectrumFrame> {
        let strip = self.analyzer_strip?;
        let m = self.mixer.as_ref()?;
        let rate = m.controls.rate.load(std::sync::atomic::Ordering::Relaxed);
        let (pre, post) = &mut self.analyzer_buf;
        let end = m.controls.analyzer.read(pre, post);
        if end == self.analyzer_seen || rate == 0 {
            return None;
        }
        self.analyzer_seen = end;
        let pre = self.analyzer.spectrum(&self.analyzer_buf.0, rate);
        let post = self.analyzer.spectrum(&self.analyzer_buf.1, rate);
        Some(lm_protocol::SpectrumFrame { strip, pre, post })
    }

    /// Bind a playback stream and follow its Props (application volume).
    fn watch_stream(&mut self, registry: &pipewire::registry::RegistryRc, global: &pipewire::registry::GlobalObject<&pipewire::spa::utils::dict::DictRef>) {
        let Ok(node) = registry.bind::<Node, _>(global) else { return };
        let id = global.id;
        let store = self.stream_volume.clone();
        let dirty = self.stream_volume_dirty.clone();
        let listener = node
            .add_listener_local()
            .param(move |_seq, kind, _index, _next, pod| {
                if kind != pipewire::spa::param::ParamType::Props {
                    return;
                }
                let Some(v) = pod.and_then(crate::params::parse_channel_volumes) else { return };
                if store.borrow_mut().insert(id, v) != Some(v) {
                    dirty.set(true);
                }
            })
            .register();
        node.subscribe_params(&[pipewire::spa::param::ParamType::Props]);
        self.stream_nodes.insert(id, (node, listener));
    }

    /// `SetStreamVolume`: set `channelVolumes` on the streams (like wpctl /
    /// pavucontrol do).
    fn set_stream_volume(&mut self, streams: &[u32], volume: f32) {
        let volume = volume.clamp(0.0, 4.0);
        for id in streams {
            let Some((node, _)) = self.stream_nodes.get(id) else { continue };
            let channels = self.stream_volume.borrow().get(id).map(|v| v.1).unwrap_or(2);
            let bytes = crate::params::channel_volumes_n(volume, channels);
            if let Some(pod) = libspa::pod::Pod::from_bytes(&bytes) {
                node.set_param(pipewire::spa::param::ParamType::Props, 0, pod);
            }
        }
    }

    /// Bind a `bus.*` port of `lm.engine` and subscribe to its Latency param.
    fn watch_bus_port(&mut self, registry: &pipewire::registry::RegistryRc, global: &pipewire::registry::GlobalObject<&pipewire::spa::utils::dict::DictRef>, bus: BusId) {
        let Ok(port) = registry.bind::<pipewire::port::Port, _>(global) else { return };
        let id = global.id;
        let store = self.bus_latency.clone();
        let listener = port
            .add_listener_local()
            .param(move |_seq, kind, _index, _next, pod| {
                if kind != pipewire::spa::param::ParamType::Latency {
                    return;
                }
                let Some(info) = pod.and_then(parse_latency_pod) else { return };
                if info.direction == pipewire::spa::sys::SPA_DIRECTION_INPUT {
                    tracing::debug!(target: "lm_diag", "latency on {bus:?} port {id}: {info:?}");
                    store.borrow_mut().insert(id, (bus, info));
                }
            })
            .register();
        port.subscribe_params(&[pipewire::spa::param::ParamType::Latency]);
        self.bus_ports.insert(id, (port, listener));
    }

    /// Once per second: drain the RT statistics of `lm.engine` and log what
    /// matters for dropouts (BUG-018). Problems and changes go out on `info`,
    /// a heartbeat every 10 s on `debug` (target `lm_diag`).
    fn mixer_rt_report(&mut self) {
        let Some(m) = &self.mixer else { return };
        let r = m.controls.stats.drain();
        self.diag_ticks = self.diag_ticks.wrapping_add(1);
        let driver_name = |id: u32| {
            self.model.nodes.get(&id).map(|n| n.name.clone()).unwrap_or_else(|| format!("#{id}"))
        };
        let rate = m.controls.rate.load(std::sync::atomic::Ordering::Relaxed);
        let prev = self.last_rt;
        if r.cycles > 0 && (r.driver != prev.driver || r.quantum != prev.quantum || rate != self.last_rt_rate) {
            tracing::info!(
                target: "lm_diag",
                "engine clock: driver={} quantum={} rate={} ({:.1} ms/cycle)",
                driver_name(r.driver),
                r.quantum,
                rate,
                r.quantum as f64 * 1000.0 / rate.max(1) as f64
            );
        }
        if r.cycles == 0 && prev.cycles > 0 {
            tracing::info!(target: "lm_diag", "engine not running (no cycles in the last second)");
        }
        if r.gaps > 0 || r.slow > 0 {
            tracing::info!(
                target: "lm_diag",
                "engine cycles: {} skipped/discontinuous, {} slow (>50% budget), max {:.2} ms = {:.0}% of budget, {} cycles",
                r.gaps,
                r.slow,
                r.max_ns as f64 / 1e6,
                r.max_load_permille as f64 / 10.0,
                r.cycles
            );
        } else if self.diag_ticks % 10 == 0 && r.cycles > 0 {
            tracing::debug!(
                target: "lm_diag",
                "engine ok: {} cycles/s, max {:.2} ms = {:.0}% of budget, driver={}",
                r.cycles,
                r.max_ns as f64 / 1e6,
                r.max_load_permille as f64 / 10.0,
                driver_name(r.driver)
            );
        }
        self.last_rt = r;
        self.last_rt_rate = rate;
    }

    /// Runs on the engine timer: free retired DSP sets, pick up the plugin host
    /// once loaded, and (re)build the DSP when the graph rate is known or changed.
    fn mixer_dsp_tick(&mut self) {
        let Some(m) = &self.mixer else { return };
        while let Some(old) = m.controls.dsp.collect() {
            tracing::debug!("freeing retired DSP set ({} Hz)", old.rate);
        }
        if self.host.is_none() {
            match self.host_rx.as_ref().map(|rx| rx.try_recv()) {
                Some(Ok(h)) => {
                    tracing::info!("LV2 host ready");
                    self.host = Some(h);
                }
                Some(Err(mpsc::TryRecvError::Disconnected)) => {
                    tracing::error!("LV2 host loader died; running without DSP");
                    self.host_rx = None;
                }
                _ => {}
            }
        }
        let (Some(host), Some(m)) = (&self.host, &self.mixer) else { return };
        let rate = m.controls.rate.load(std::sync::atomic::Ordering::Relaxed);
        let built_rate = m.params.as_ref().map(|p| p.rate);
        if rate == 0 || built_rate == Some(rate) || m.controls.dsp.is_pending() {
            return;
        }
        let (dsp, params) = build_dsp(host, rate, &self.app.strips);
        match m.controls.dsp.offer(dsp) {
            Ok(()) => {
                tracing::info!("DSP built at {rate} Hz");
                if let Some(m) = &mut self.mixer {
                    m.params = Some(params);
                }
                // Values first reach the plugins on their first run, so pushing
                // them now (after the offer) is still before any audio.
                for s in self.app.strips.clone() {
                    self.apply_gate(&s);
                    self.apply_comp(&s);
                    self.apply_eq(&s);
                }
                for b in self.app.buses.clone() {
                    self.apply_limiter(&b);
                }
            }
            Err(_) => tracing::debug!("DSP offer pending; retrying"),
        }
    }

    /// Device change on the mixer is a relink, not a module reload.
    fn mixer_relink_strip(&mut self, id: StripId) {
        let Some(strip) = self.app.strips.iter().find(|s| s.id == id).cloned() else { return };
        let input = Endpoint::ports(ENGINE_NODE, &strip_port_prefix(id));
        self.links.clear_routes_into(&input);
        if let Some(src) = strip_source(&strip) {
            self.links.set_endpoint_route(src, input, true);
        }
        self.reconcile();
    }

    fn mixer_relink_bus(&mut self, id: BusId) {
        let Some(b) = self.app.buses.iter().find(|b| b.id == id).cloned() else { return };
        let output = Endpoint::ports(ENGINE_NODE, &bus_port_prefix(id));
        self.links.clear_routes_from(&output);
        self.links.set_endpoint_route(output, bus_sink(&b), true);
        self.reconcile();
    }

    fn load_strip_module(&mut self, strip: &StripState) {
        let args = match (&strip.kind, &strip.hw_key) {
            (StripKind::Hardware, Some(hw)) => hardware_strip_args(&strip.node_base(), &strip.label, hw),
            _ => virtual_strip_args(&strip.node_base(), &strip.label, false),
        };
        match LoadedModule::load(&self.context, "libpipewire-module-filter-chain", &args) {
            Ok(m) => {
                self.strip_modules.insert(strip.id, m);
            }
            Err(e) => tracing::error!("strip {} failed to load: {e}", strip.label),
        }
        self.wanted_controls.insert(strip.control_node());
    }

    fn load_bus_module(&mut self, b: &BusState) {
        let args = bus_args(&b.node_base(), &b.label, b.target_hw_key.as_deref());
        match LoadedModule::load(&self.context, "libpipewire-module-filter-chain", &args) {
            Ok(m) => {
                self.bus_modules.insert(b.id, m);
            }
            Err(e) => tracing::error!("bus {:?} failed to load: {e}", b.id),
        }
        self.wanted_controls.insert(b.in_node());
    }

    /// Tear down and re-create a strip's filter-chain (e.g. new capture
    /// device). Node names stay identical, so the LinkManager's desired routes
    /// and the meter tap re-link automatically as the new ports appear.
    fn reload_strip(&mut self, id: StripId) {
        let Some(strip) = self.app.strips.iter().find(|s| s.id == id).cloned() else { return };
        self.nodes.remove(&strip.control_node());
        self.strip_modules.remove(&id); // drop unloads the old module
        self.load_strip_module(&strip);
        self.reconcile();
    }

    fn reload_bus(&mut self, id: BusId) {
        let Some(b) = self.app.buses.iter().find(|b| b.id == id).cloned() else { return };
        self.nodes.remove(&b.in_node());
        self.bus_modules.remove(&id);
        self.load_bus_module(&b);
        self.reconcile();
    }

    fn first_node(&self, class: &str) -> Option<String> {
        self.model
            .nodes
            .values()
            .filter(|n| n.media_class == class && n.name.starts_with("alsa_"))
            .map(|n| n.name.clone())
            .next()
    }

    fn reconcile(&mut self) {
        let Engine { links, core, model, .. } = self;
        links.reconcile(core, model);
    }

    // ---- param application --------------------------------------------------

    fn set_props(&self, node_name: &str, bytes: &[u8]) {
        let Some(node) = self.nodes.get(node_name) else { return };
        if let Some(pod) = libspa::pod::Pod::from_bytes(bytes) {
            node.set_param(libspa::param::ParamType::Props, 0, pod);
        }
    }

    fn apply_gain(&self, target: Target) {
        if self.mixer.is_some() {
            return self.mixer_sync();
        }
        let (node, db) = match target {
            Target::Strip { strip } => match self.app.strips.iter().find(|s| s.id == strip) {
                Some(s) => (s.control_node(), s.gain_db),
                None => return,
            },
            Target::Bus { bus } => match self.app.buses.iter().find(|b| b.id == bus) {
                Some(b) => (b.in_node(), b.gain_db),
                None => return,
            },
        };
        let lin = if db == f32::NEG_INFINITY || db <= -71.0 { 0.0 } else { params::db_to_linear(db) };
        self.set_props(&node, &params::channel_volumes(lin));
    }

    /// Mutes are solo-aware: any active solo silences every non-solo strip.
    fn apply_strip_mutes(&self) {
        if self.mixer.is_some() {
            return self.mixer_sync();
        }
        let any_solo = self.app.strips.iter().any(|s| s.solo);
        for s in &self.app.strips {
            let effective = s.mute || (any_solo && !s.solo);
            self.set_props(&s.control_node(), &params::mute(effective));
        }
    }

    fn apply_bus_mute(&self, bus: BusId) {
        if self.mixer.is_some() {
            return self.mixer_sync();
        }
        if let Some(b) = self.app.buses.iter().find(|b| b.id == bus) {
            self.set_props(&b.in_node(), &params::mute(b.mute));
        }
    }

    /// filter-chain addresses LSP controls as `"<node>:<symbol>"`.
    fn set_filter_controls(&self, node: &str, prefix: &str, controls: &[(String, f32)]) {
        let pairs: Vec<(String, f32)> = controls.iter().map(|(k, v)| (format!("{prefix}:{k}"), *v)).collect();
        let borrowed: Vec<(&str, f32)> = pairs.iter().map(|(k, v)| (k.as_str(), *v)).collect();
        self.set_props(node, &params::filter_params(&borrowed));
    }

    /// Single-node engine: write controls straight into the plugin's params.
    fn mixer_set_controls(&self, target: Option<&lm_host::Params>, controls: &[(String, f32)]) {
        let Some(p) = target else { return }; // plugin missing or DSP not built yet
        for (k, v) in controls {
            // e.g. the gate's "hold" exists only in newer LSP releases (absent
            // in 1.2.5). Say so once, not on every parameter change.
            if !p.set(k, *v) && self.missing_controls.borrow_mut().insert(k.clone()) {
                tracing::warn!("LV2 control {k} not found in the installed plugin; ignored");
            }
        }
    }

    fn apply_gate(&self, strip: &StripState) {
        let c = params::gate_controls(&strip.gate);
        match self.mixer_strip_params(strip.id) {
            Some(p) => self.mixer_set_controls(p.gate.as_ref(), &c),
            None => self.set_filter_controls(&strip.control_node(), "gate", &c),
        }
    }

    fn apply_comp(&self, strip: &StripState) {
        let c = params::comp_controls(&strip.comp);
        match self.mixer_strip_params(strip.id) {
            Some(p) => self.mixer_set_controls(p.comp.as_ref(), &c),
            None => self.set_filter_controls(&strip.control_node(), "comp", &c),
        }
    }

    fn apply_limiter(&self, bus: &BusState) {
        let c = params::limiter_controls(&bus.limiter);
        if self.mixer.is_some() {
            let p = self.mixer.as_ref().and_then(|m| m.params.as_ref()).and_then(|p| p.buses[bus_index(bus.id)].as_ref());
            self.mixer_set_controls(p, &c);
        } else {
            self.set_filter_controls(&bus.in_node(), "lim", &c);
        }
    }

    fn apply_eq(&self, strip: &StripState) {
        match self.mixer_strip_params(strip.id) {
            // x16 (or x8: unknown band symbols are ignored by `Params::set`).
            Some(p) => self.mixer_set_controls(p.eq.as_ref(), &params::eq_controls(&strip.eq, lm_protocol::EQ_BAND_COUNT, true)),
            // filter-chain: unchanged x8, bands 0–7, no preamp.
            None => self.set_filter_controls(&strip.control_node(), "eq", &params::eq_controls(&strip.eq, 8, false)),
        }
    }

    /// `Some` in mixer mode, even before the DSP exists (then every plugin
    /// handle is `None` and the values are applied when it is built).
    fn mixer_strip_params(&self, id: StripId) -> Option<&StripParams> {
        static NONE: StripParams = StripParams { gate: None, comp: None, eq: None };
        let m = self.mixer.as_ref()?;
        let idx = self.app.strips.iter().position(|s| s.id == id)?;
        Some(m.params.as_ref().and_then(|p| p.strips.get(idx)).unwrap_or(&NONE))
    }

    /// Push the full parameter set for whichever strip/bus owns `node_name`.
    fn apply_all_for(&self, node_name: &str) {
        if let Some(s) = self.app.strips.iter().find(|s| s.control_node() == node_name) {
            self.apply_gain(Target::Strip { strip: s.id });
            self.apply_gate(s);
            self.apply_comp(s);
            self.apply_eq(s);
            self.apply_strip_mutes();
        }
        if let Some(b) = self.app.buses.iter().find(|b| b.in_node() == node_name) {
            self.apply_gain(Target::Bus { bus: b.id });
            self.apply_limiter(b);
            self.apply_bus_mute(b.id);
        }
    }

    // ---- command handling ---------------------------------------------------

    fn handle(&mut self, cmd: EngineCommand) {
        match cmd {
            EngineCommand::SetGain { target, db } => {
                match target {
                    Target::Strip { strip } => {
                        if let Some(s) = self.app.strips.iter_mut().find(|s| s.id == strip) {
                            s.gain_db = db;
                        }
                    }
                    Target::Bus { bus } => {
                        if let Some(b) = self.app.buses.iter_mut().find(|b| b.id == bus) {
                            b.gain_db = db;
                        }
                    }
                }
                self.apply_gain(target);
                // No state event: gains stream at rAF rate and the frontend is
                // optimistic. Still mark dirty so the debounced save picks it up.
                self.dirty = true;
            }
            EngineCommand::SetMute { target, mute } => {
                match target {
                    Target::Strip { strip } => {
                        if let Some(s) = self.app.strips.iter_mut().find(|s| s.id == strip) {
                            s.mute = mute;
                        }
                        self.apply_strip_mutes();
                    }
                    Target::Bus { bus } => {
                        if let Some(b) = self.app.buses.iter_mut().find(|b| b.id == bus) {
                            b.mute = mute;
                        }
                        self.apply_bus_mute(bus);
                    }
                }
                self.send_state();
            }
            EngineCommand::SetSolo { strip, solo } => {
                if let Some(s) = self.app.strips.iter_mut().find(|s| s.id == strip) {
                    s.solo = solo;
                }
                self.apply_strip_mutes();
                self.send_state();
            }
            EngineCommand::SetRoute { strip, bus, on } => {
                let pair = self
                    .app
                    .strips
                    .iter_mut()
                    .find(|s| s.id == strip)
                    .map(|s| {
                        s.routes.insert(bus, on);
                        s.out_node()
                    })
                    .zip(self.app.buses.iter().find(|b| b.id == bus).map(|b| b.in_node()));
                if self.mixer.is_some() {
                    // Routing is the matrix inside lm.engine, not links.
                    self.mixer_sync();
                } else if let Some((out, into)) = pair {
                    self.links.set_route(&out, &into, on);
                    self.reconcile();
                }
                self.send_state();
            }
            EngineCommand::SetGateParams { strip, params } => {
                if let Some(s) = self.app.strips.iter_mut().find(|s| s.id == strip) {
                    s.gate = params;
                }
                if let Some(s) = self.app.strips.iter().find(|s| s.id == strip) {
                    self.apply_gate(s);
                }
            }
            EngineCommand::SetCompParams { strip, params } => {
                if let Some(s) = self.app.strips.iter_mut().find(|s| s.id == strip) {
                    s.comp = params;
                }
                if let Some(s) = self.app.strips.iter().find(|s| s.id == strip) {
                    self.apply_comp(s);
                }
            }
            EngineCommand::SetEqParams { strip, params } => {
                tracing::debug!(
                    "SetEqParams strip={strip} enabled={} gains={:?}",
                    params.enabled,
                    params.bands.iter().map(|b| b.gain_db).collect::<Vec<_>>()
                );
                if let Some(s) = self.app.strips.iter_mut().find(|s| s.id == strip) {
                    s.eq = params;
                }
                if let Some(s) = self.app.strips.iter().find(|s| s.id == strip) {
                    self.apply_eq(s);
                }
                self.dirty = true;
            }
            EngineCommand::SetLimiterParams { bus, params } => {
                if let Some(b) = self.app.buses.iter_mut().find(|b| b.id == bus) {
                    b.limiter = params;
                }
                if let Some(b) = self.app.buses.iter().find(|b| b.id == bus) {
                    self.apply_limiter(b);
                }
            }
            EngineCommand::SetStripDevice { strip, hw_key } => {
                let known = self.model.node_by_name(&hw_key).is_some();
                if let Some(s) = self.app.strips.iter_mut().find(|s| s.id == strip) {
                    if s.kind != StripKind::Hardware {
                        return;
                    }
                    s.hw_key = Some(hw_key);
                    s.online = known;
                }
                if self.use_mixer {
                    self.mixer_relink_strip(strip);
                } else {
                    self.reload_strip(strip);
                }
                self.send_state();
            }
            EngineCommand::SetStripLabel { strip, label } => {
                self.rename_strip(strip, &label);
                self.send_state();
            }
            EngineCommand::MoveStreams { streams, strip } => {
                self.move_streams(&streams, strip);
            }
            EngineCommand::SetAnalyzer { strip } => {
                self.analyzer_strip = strip;
                self.apply_analyzer();
            }
            EngineCommand::SetStreamVolume { streams, volume } => {
                self.set_stream_volume(&streams, volume);
            }
            EngineCommand::SetStripSync { strip, on } => {
                if !self.use_mixer {
                    tracing::warn!("output sync needs the single-node engine (LM_ENGINE=mixer)");
                    return;
                }
                if let Some(s) = self.app.strips.iter_mut().find(|s| s.id == strip) {
                    s.sync = on;
                }
                self.mixer_sync_delays();
                self.send_state();
            }
            EngineCommand::SetBusExtraDelay { bus, ms } => {
                if let Some(b) = self.app.buses.iter_mut().find(|b| b.id == bus) {
                    b.extra_delay_ms = ms.clamp(-500.0, 1500.0);
                }
                self.mixer_sync_delays();
                self.send_state();
            }
            EngineCommand::AddStrip { kind } => {
                if !self.use_mixer {
                    tracing::warn!("AddStrip needs the single-node engine (LM_ENGINE=mixer)");
                    return;
                }
                self.mixer_add_strip(kind);
                self.send_state();
            }
            EngineCommand::RemoveStrip { strip } => {
                if !self.use_mixer {
                    tracing::warn!("RemoveStrip needs the single-node engine (LM_ENGINE=mixer)");
                    return;
                }
                self.mixer_remove_strip(strip);
                self.send_state();
            }
            EngineCommand::SetBusTarget { bus, hw_key } => {
                if let Some(b) = self.app.buses.iter_mut().find(|b| b.id == bus) {
                    if b.target_hw_key.is_none() {
                        return; // B buses are virtual sources; no target to set
                    }
                    b.target_hw_key = Some(hw_key);
                }
                if self.use_mixer {
                    self.mixer_relink_bus(bus);
                } else {
                    self.reload_bus(bus);
                }
                self.send_state();
            }
            EngineCommand::SetDefaultOutput { on } => {
                self.apply_default_output(on);
                self.send_state();
            }
            EngineCommand::SetMetersEnabled { on } => {
                // The taps keep accumulating while disabled — peak is a latched
                // max — so discard whatever piled up rather than opening with a
                // stale spike from minutes ago.
                if on && !self.meters_on {
                    self.meter_frame();
                }
                self.meters_on = on;
            }
            EngineCommand::Shutdown => unreachable!("handled by caller"),
        }
    }

    fn apply_default_output(&mut self, on: bool) {
        let Some((md, _)) = &self.metadata else {
            tracing::warn!("no default metadata bound; cannot set default output");
            return;
        };
        if on {
            let Some(system) = self
                .app
                .strips
                .iter()
                .find(|s| s.kind == StripKind::Virtual)
                .map(|s| s.node_base())
            else {
                return;
            };
            md.set_property(
                0,
                "default.configured.audio.sink",
                Some("Spa:String:JSON"),
                Some(&format!("{{\"name\":\"{system}\"}}")),
            );
            tracing::info!("default output -> {system}");
        } else {
            // Restore the remembered hardware default, or clear so the
            // session manager picks the best available device.
            match &self.default_sink {
                Some(hw) => md.set_property(
                    0,
                    "default.configured.audio.sink",
                    Some("Spa:String:JSON"),
                    Some(&format!("{{\"name\":\"{hw}\"}}")),
                ),
                None => md.set_property(0, "default.configured.audio.sink", None, None),
            }
            tracing::info!("default output restored to {:?}", self.default_sink);
        }
        self.app.take_default_output = on;
    }

    // ---- metering -----------------------------------------------------------

    fn meter_frame(&mut self) -> lm_protocol::MeterFrame {
        self.seq = self.seq.wrapping_add(1);
        if let Some(m) = &self.mixer {
            // Same order as the filter-chain taps: app.strips, app.buses.
            return lm_protocol::MeterFrame {
                seq: self.seq,
                strips: m.controls.strips.iter().map(|c| c.meter.drain()).collect(),
                buses: self.app.buses.iter().map(|b| m.controls.buses[bus_index(b.id)].meter.drain()).collect(),
            };
        }
        lm_protocol::MeterFrame {
            seq: self.seq,
            strips: self.strip_taps.iter().map(|t| t.accum.drain()).collect(),
            buses: self.bus_taps.iter().map(|t| t.accum.drain()).collect(),
        }
    }
}

fn routes(on: &[BusId]) -> std::collections::BTreeMap<BusId, bool> {
    BusId::ALL.iter().map(|b| (*b, on.contains(b))).collect()
}

/// Remember the description of every assigned device that is present, so a
/// strip or bus can still name it ("JBL Grip") while it is switched off and
/// only its node name would be left. Returns whether a label changed (the
/// profile then needs saving).
fn remember_device_labels(strips: &mut [StripState], buses: &mut [BusState], devices: &[DeviceInfo]) -> bool {
    let describe = |key: &Option<String>| {
        let key = key.as_deref()?;
        devices.iter().find(|d| d.node_name == key).map(|d| d.description.clone()).filter(|d| !d.is_empty())
    };
    let mut changed = false;
    let mut set = |label: &mut Option<String>, new: Option<String>| {
        if new.is_some() && *label != new {
            *label = new;
            changed = true;
        }
    };
    for s in strips.iter_mut() {
        set(&mut s.hw_label, describe(&s.hw_key));
    }
    for b in buses.iter_mut() {
        set(&mut b.target_label, describe(&b.target_hw_key));
    }
    changed
}

fn bus(id: BusId, label: &str, target: Option<String>) -> BusState {
    BusState {
        id,
        label: label.into(),
        target_hw_key: target,
        target_label: None,
        online: true,
        gain_db: 0.0,
        mute: false,
        limiter: LimiterParams::default(),
        extra_delay_ms: 0.0,
        device_latency_ms: None,
    }
}

fn run(
    cmd_rx: pipewire::channel::Receiver<EngineCommand>,
    evt_tx: mpsc::Sender<EngineEvent>,
) -> Result<(), Box<dyn std::error::Error>> {
    pipewire::init();
    let mainloop = MainLoopRc::new(None)?;
    let context = ContextRc::new(&mainloop, None)?;
    let core = context.connect_rc(None)?;
    let registry = core.get_registry_rc()?;

    let engine = Rc::new(RefCell::new(Engine {
        context: context.clone(),
        core: core.clone(),
        evt_tx,
        app: AppState::default(),
        model: GraphModel::default(),
        links: LinkManager::default(),
        strip_modules: HashMap::new(),
        bus_modules: HashMap::new(),
        strip_taps: Vec::new(),
        bus_taps: Vec::new(),
        nodes: HashMap::new(),
        wanted_controls: HashSet::new(),
        metadata: None,
        default_sink: None,
        default_source: None,
        built: false,
        dirty: false,
        seq: 0,
        meters_on: true,
        use_mixer: mixer_requested(),
        mixer: None,
        host: None,
        host_rx: None,
        missing_controls: RefCell::new(HashSet::new()),
        last_rt: Default::default(),
        bus_ports: HashMap::new(),
        bus_latency: Rc::new(RefCell::new(HashMap::new())),
        stream_nodes: HashMap::new(),
        stream_volume: Rc::new(RefCell::new(HashMap::new())),
        stream_volume_dirty: Rc::new(std::cell::Cell::new(false)),
        analyzer_strip: None,
        analyzer_seen: 0,
        analyzer: Default::default(),
        analyzer_buf: (
            vec![0.0; crate::mixer::spectrum::FFT_SIZE],
            vec![0.0; crate::mixer::spectrum::FFT_SIZE],
        ),
        last_rt_rate: 0,
        diag_ticks: 0,
        app_strips: BTreeMap::new(),
        app_pending: HashMap::new(),
    }));
    if engine.borrow().use_mixer {
        tracing::info!("LM_ENGINE=mixer: single-node engine ({ENGINE_NODE})");
        let (tx, rx) = mpsc::channel();
        std::thread::Builder::new()
            .name("lm-lv2-load".into())
            .spawn(move || {
                let _ = tx.send(lm_host::Host::lsp());
            })
            .expect("spawn LV2 loader");
        engine.borrow_mut().host_rx = Some(rx);
    }

    // --- registry events -> model + binding + reconcile ---
    let _reg_listener = {
        let engine = engine.clone();
        let engine_rm = engine.clone();
        let registry_weak = registry.downgrade();
        registry
            .add_listener_local()
            .global(move |global| {
                let mut e = engine.borrow_mut();
                match global.type_ {
                    ObjectType::Node => {
                        let Some(props) = global.props else { return };
                        if props.get("media.class").is_some_and(|c| c.starts_with("Stream/")) {
                            tracing::info!(
                                target: "lm_diag",
                                "stream {} appeared: {} app={:?} name={:?} target.object={:?} dont-reconnect={:?}",
                                global.id,
                                props.get("media.class").unwrap_or(""),
                                props.get("application.name"),
                                props.get("node.name"),
                                props.get("target.object"),
                                props.get("node.dont-reconnect"),
                            );
                        }
                        let Some(n) = parse::node(global.id, props) else { return };
                        if e.use_mixer && n.media_class.starts_with("Stream/Output/Audio") {
                            if let Some(registry) = registry_weak.upgrade() {
                                e.watch_stream(&registry, global);
                            }
                        }
                        let name = n.name.clone();
                        let is_device = n.media_class == "Audio/Sink" || n.media_class == "Audio/Source";
                        e.model.nodes.insert(global.id, n);
                        if e.use_mixer && e.built {
                            e.queue_app_move(global.id);
                        }
                        if e.wanted_controls.contains(&name) && !e.nodes.contains_key(&name) {
                            if let Some(registry) = registry_weak.upgrade() {
                                if let Ok(node) = registry.bind::<Node, _>(global) {
                                    e.nodes.insert(name.clone(), node);
                                    e.apply_all_for(&name);
                                }
                            }
                        }
                        // Hardware strip target reappeared -> back online.
                        let mut changed = false;
                        for s in &mut e.app.strips {
                            if s.hw_key.as_deref() == Some(name.as_str()) && !s.online {
                                s.online = true;
                                changed = true;
                            }
                        }
                        if e.built && (is_device || changed) {
                            e.send_state();
                        }
                    }
                    ObjectType::Port => {
                        let Some(props) = global.props else { return };
                        if let Some(p) = parse::port(global.id, props) {
                            let on_engine = e.model.nodes.get(&p.node_id).is_some_and(|n| n.name == ENGINE_NODE);
                            if on_engine {
                                let bus = BusId::ALL.into_iter().find(|b| p.name.starts_with(&bus_port_prefix(*b)));
                                if let (Some(bus), Some(registry)) = (bus, registry_weak.upgrade()) {
                                    e.watch_bus_port(&registry, global, bus);
                                }
                            }
                            e.model.ports.insert(global.id, p);
                            if e.built {
                                e.reconcile();
                            }
                        }
                    }
                    ObjectType::Link => {
                        let Some(props) = global.props else { return };
                        if let Some(l) = parse::link(global.id, props) {
                            e.model.links.insert(global.id, l);
                            if e.built && e.refresh_apps() {
                                e.publish_state();
                            }
                        }
                    }
                    ObjectType::Metadata => {
                        let Some(props) = global.props else { return };
                        if props.get("metadata.name") != Some("default") || e.metadata.is_some() {
                            return;
                        }
                        let Some(registry) = registry_weak.upgrade() else { return };
                        if let Ok(md) = registry.bind::<Metadata, _>(global) {
                            let engine2 = engine.clone();
                            let listener = md
                                .add_listener_local()
                                .property(move |_subject, key, _type, value| {
                                    let mut e = engine2.borrow_mut();
                                    if key.is_some_and(|k| k.starts_with("default.")) {
                                        tracing::info!(target: "lm_diag", "metadata {} = {:?}", key.unwrap_or(""), value);
                                    }
                                    let name = value.and_then(parse_default_name);
                                    // Ignore our own nodes: while we ARE the
                                    // default, keep remembering the hardware
                                    // device underneath (A1 target, restore).
                                    if name.as_deref().is_some_and(|n| n.starts_with("lm.")) {
                                        return 0;
                                    }
                                    match key {
                                        Some("default.audio.sink") => e.default_sink = name,
                                        Some("default.audio.source") => e.default_source = name,
                                        _ => {}
                                    }
                                    0
                                })
                                .register();
                            e.metadata = Some((md, Box::new(listener)));
                        }
                    }
                    _ => {}
                }
            })
            .global_remove(move |id| {
                let mut e = engine_rm.borrow_mut();
                let removed_name = e.model.nodes.get(&id).map(|n| n.name.clone());
                e.bus_ports.remove(&id);
                e.bus_latency.borrow_mut().remove(&id);
                e.stream_nodes.remove(&id);
                e.stream_volume.borrow_mut().remove(&id);
                e.model.remove_global(id);
                {
                    let Engine { links, model, .. } = &mut *e;
                    links.prune_dead(model);
                }
                if e.built && e.refresh_apps() {
                    e.publish_state();
                }
                if let Some(name) = removed_name {
                    // Drop stale proxies so the node re-binds if it reappears
                    // (device replug, strip/bus module reload).
                    e.nodes.remove(&name);
                    let mut changed = false;
                    for s in &mut e.app.strips {
                        if s.hw_key.as_deref() == Some(name.as_str()) {
                            s.online = false;
                            changed = true;
                        }
                    }
                    if e.built {
                        if changed {
                            tracing::info!("device {name} disappeared");
                        }
                        e.send_state();
                    }
                }
            })
            .register()
    };

    // --- initial enumeration done -> build graph ---
    let _core_listener = {
        let engine = engine.clone();
        core.add_listener_local()
            .done(move |_id, _seq| {
                engine.borrow_mut().build_graph();
            })
            .register()
    };
    core.sync(0)?;

    // --- commands from the Tauri side ---
    let _attached = {
        let engine = engine.clone();
        let ml = mainloop.clone();
        cmd_rx.attach(mainloop.loop_(), move |cmd| {
            if matches!(cmd, EngineCommand::Shutdown) {
                let mut e = engine.borrow_mut();
                e.save_now();
                // Tear the graph down while the core is still connected, so
                // no lm.* node outlives us even briefly.
                e.mixer = None;
                drop(e);
                ml.quit();
                return;
            }
            engine.borrow_mut().handle(cmd);
        })
    };

    // --- 30 Hz meter drain ---
    let timer = {
        let engine = engine.clone();
        mainloop.loop_().add_timer(move |_| {
            let mut e = engine.borrow_mut();
            if e.built {
                e.mixer_dsp_tick();
                e.apply_app_moves();
                if e.stream_volume_dirty.replace(false) && e.refresh_apps() {
                    e.publish_state();
                }
            }
            if !e.built || !e.meters_on {
                return;
            }
            let frame = e.meter_frame();
            let _ = e.evt_tx.send(EngineEvent::Meters(frame));
            if let Some(spectrum) = e.spectrum_frame() {
                let _ = e.evt_tx.send(EngineEvent::Spectrum(spectrum));
            }
            if let Some(dynamics) = e.dynamics_frame() {
                let _ = e.evt_tx.send(EngineEvent::Dynamics(dynamics));
            }
        })
    };
    timer
        .update_timer(Some(Duration::from_millis(33)), Some(Duration::from_millis(33)))
        .into_result()?;

    // RT timing report for the diagnostic log (once per second).
    let diag_timer = {
        let engine = engine.clone();
        mainloop.loop_().add_timer(move |_| {
            engine.borrow_mut().mixer_rt_report();
            engine.borrow_mut().mixer_update_latency();
        })
    };
    diag_timer
        .update_timer(Some(Duration::from_secs(1)), Some(Duration::from_secs(1)))
        .into_result()?;

    // Debounced profile auto-save.
    let save_timer = {
        let engine = engine.clone();
        mainloop.loop_().add_timer(move |_| {
            let mut e = engine.borrow_mut();
            if e.built && e.dirty {
                e.save_now();
            }
        })
    };
    save_timer
        .update_timer(Some(Duration::from_secs(5)), Some(Duration::from_secs(5)))
        .into_result()?;

    tracing::info!("engine running");
    mainloop.run();
    tracing::info!("engine stopped");
    Ok(())
}

/// Metadata values look like `{"name":"alsa_output.foo"}`.
fn parse_default_name(value: &str) -> Option<String> {
    serde_json::from_str::<serde_json::Value>(value)
        .ok()?
        .get("name")?
        .as_str()
        .map(String::from)
}

/// Strip labels: single line, trimmed, at most 32 characters.
fn clean_label(label: &str) -> String {
    let one_line: String = label.chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
    one_line.trim().chars().take(32).collect()
}

#[cfg(test)]
mod label_tests {
    use super::clean_label;

    #[test]
    fn labels_are_trimmed_single_line_and_bounded() {
        assert_eq!(clean_label("  Spiele \n"), "Spiele");
        assert_eq!(clean_label("a\tb"), "a b");
        assert_eq!(clean_label("   "), "");
        assert_eq!(clean_label(&"x".repeat(50)).chars().count(), 32);
        assert_eq!(clean_label("Überspielung äöü"), "Überspielung äöü");
    }
}

/// Per-bus input of the output-sync calculation.
#[derive(Debug, Clone, Copy)]
struct SyncBus {
    bus: BusId,
    /// Latency the device reports (ms).
    latency_ms: f32,
    /// User's extra delay for this output (ms).
    extra_ms: f32,
}

/// Output sync for one strip: per A bus, how long its send must wait so that
/// it sounds together with the slowest A bus the strip plays on (by reported
/// latency), plus the user's extra delay of that bus. Strips without sync,
/// B buses (virtual microphones: no device to align) and buses the strip does
/// not feed get no delay.
fn sync_delays_ms(strip: &StripState, buses: &[SyncBus]) -> HashMap<BusId, f32> {
    let mut out = HashMap::new();
    if !strip.sync {
        return out;
    }
    let active: Vec<SyncBus> = buses
        .iter()
        .copied()
        .filter(|b| matches!(b.bus, BusId::A1 | BusId::A2) && strip.routes.get(&b.bus).copied().unwrap_or(false))
        .collect();
    let Some(slowest) = active.iter().map(|b| b.latency_ms).reduce(f32::max) else { return out };
    for b in active {
        out.insert(b.bus, (slowest - b.latency_ms + b.extra_ms).max(0.0));
    }
    out
}

#[cfg(test)]
mod sync_tests {
    use super::*;

    fn strip(sync: bool, routes: &[BusId]) -> StripState {
        StripState {
            id: 2,
            kind: StripKind::Virtual,
            label: "Music".into(),
            hw_key: None,
            hw_label: None,
            online: true,
            gain_db: 0.0,
            mute: false,
            solo: false,
            routes: BusId::ALL.iter().map(|b| (*b, routes.contains(b))).collect(),
            gate: GateParams::default(),
            comp: CompParams::default(),
            eq: EqParams::default(),
            sync,
            sync_delay_ms: Default::default(),
            apps: Vec::new(),
        }
    }

    fn bus(bus: BusId, latency_ms: f32, extra_ms: f32) -> SyncBus {
        SyncBus { bus, latency_ms, extra_ms }
    }

    #[test]
    fn faster_bus_waits_for_the_slower_one() {
        // User's system 2026-12-03: speakers 21.3 ms, Bluetooth box 264 ms.
        let buses = [bus(BusId::A1, 21.3, 0.0), bus(BusId::A2, 264.0, 0.0)];
        let d = sync_delays_ms(&strip(true, &[BusId::A1, BusId::A2]), &buses);
        assert!((d[&BusId::A1] - 242.7).abs() < 1e-3);
        assert_eq!(d[&BusId::A2], 0.0);
    }

    #[test]
    fn extra_delay_adds_to_the_automatic_one() {
        // "Speakers still early" → +30 on A1: 242.7 + 30.
        let buses = [bus(BusId::A1, 21.3, 30.0), bus(BusId::A2, 264.0, 0.0)];
        let d = sync_delays_ms(&strip(true, &[BusId::A1, BusId::A2]), &buses);
        assert!((d[&BusId::A1] - 272.7).abs() < 1e-3);
        // The user's first attempt (244 on A1) now delays A1 even more instead of cancelling.
        let buses = [bus(BusId::A1, 21.3, 244.0), bus(BusId::A2, 264.0, 0.0)];
        let d = sync_delays_ms(&strip(true, &[BusId::A1, BusId::A2]), &buses);
        assert!((d[&BusId::A1] - 486.7).abs() < 1e-3);
    }

    #[test]
    fn no_sync_no_delay_and_unrouted_buses_do_not_count() {
        let buses = [bus(BusId::A1, 20.0, 0.0), bus(BusId::A2, 320.0, 0.0)];
        assert!(sync_delays_ms(&strip(false, &[BusId::A1, BusId::A2]), &buses).is_empty());
        // Only A1 active: the slow A2 must not delay it.
        let d = sync_delays_ms(&strip(true, &[BusId::A1, BusId::B1]), &buses);
        assert_eq!(d.get(&BusId::A1).copied(), Some(0.0));
        assert!(!d.contains_key(&BusId::B1), "B buses are never delayed");
    }

    #[test]
    fn negative_extra_delay_never_yields_negative_delay() {
        let buses = [bus(BusId::A1, 20.0, -500.0), bus(BusId::A2, 120.0, 0.0)];
        let d = sync_delays_ms(&strip(true, &[BusId::A1, BusId::A2]), &buses);
        assert_eq!(d[&BusId::A1], 0.0);
    }
}

#[derive(Debug, PartialEq)]
enum AppStep {
    Wait,
    Move,
    Done,
    GiveUp,
}

/// One tick for a queued stream: `sink` = node id of its strip's sink (None
/// while it does not exist yet), `linked` = nodes the stream is linked into.
fn app_move_step(mv: &mut AppMove, sink: Option<u32>, linked: &[u32]) -> AppStep {
    let Some(sink) = sink else { return AppStep::Wait };
    if linked.contains(&sink) {
        return AppStep::Done;
    }
    // Waiting, or relinking after our last move (briefly unlinked).
    if mv.wait > 0 || (linked.is_empty() && mv.attempts > 0) {
        mv.wait = mv.wait.saturating_sub(1);
        return AppStep::Wait;
    }
    if mv.attempts >= APP_MOVE_ATTEMPTS {
        return AppStep::GiveUp;
    }
    mv.attempts += 1;
    mv.wait = APP_MOVE_RETRY_WAIT;
    AppStep::Move
}

/// Name an application is listed and remembered under: `application.name`,
/// else the stream's description.
fn app_key(n: &crate::registry::NodeInfo) -> String {
    n.app_name.clone().filter(|a| !a.is_empty()).unwrap_or_else(|| n.description.clone())
}

/// Applications playing into the sink `sink_name`: every `Stream/Output/Audio`
/// node linked into it, grouped by application name (sorted, streams by id).
fn strip_apps(model: &GraphModel, sink_name: &str) -> Vec<StripApp> {
    let Some(sink) = model.node_by_name(sink_name) else { return Vec::new() };
    let mut by_app: BTreeMap<String, Vec<u32>> = BTreeMap::new();
    for l in model.links.values().filter(|l| l.input_node == sink.id) {
        let Some(n) = model.nodes.get(&l.output_node) else { continue };
        if !n.media_class.starts_with("Stream/Output/Audio") {
            continue;
        }
        let ids = by_app.entry(app_key(n)).or_default();
        if !ids.contains(&n.id) {
            ids.push(n.id);
        }
    }
    by_app
        .into_iter()
        .map(|(name, mut streams)| {
            streams.sort_unstable();
            StripApp { name, streams, volume: None }
        })
        .collect()
}

#[cfg(test)]
mod apps_tests {
    use super::*;
    use crate::registry::{LinkInfo, NodeInfo};

    fn node(id: u32, name: &str, class: &str, app: Option<&str>) -> NodeInfo {
        NodeInfo {
            id,
            serial: id as u64 + 100,
            name: name.into(),
            description: name.into(),
            media_class: class.into(),
            app_name: app.map(str::to_string),
        }
    }

    fn link(id: u32, from: u32, to: u32) -> LinkInfo {
        LinkInfo { id, output_node: from, output_port: 0, input_node: to, input_port: 0 }
    }

    #[test]
    fn apps_are_grouped_per_application_and_only_streams_count() {
        let mut m = GraphModel::default();
        for n in [
            node(10, "lm.strip.2", "Audio/Sink", None),
            node(20, "Firefox", "Stream/Output/Audio", Some("Firefox")),
            node(21, "Firefox", "Stream/Output/Audio", Some("Firefox")),
            node(30, "rhythmbox", "Stream/Output/Audio", Some("Rhythmbox")),
            node(40, "alsa_input.mic", "Audio/Source", None),
            node(50, "pw-play", "Stream/Output/Audio", None),
        ] {
            m.nodes.insert(n.id, n);
        }
        // Two links per stereo stream (FL/FR): one entry per stream.
        for (i, (from, to)) in [(20, 10), (20, 10), (21, 10), (30, 10), (40, 10), (50, 99)].into_iter().enumerate() {
            m.links.insert(i as u32, link(i as u32, from, to));
        }
        let apps = strip_apps(&m, "lm.strip.2");
        assert_eq!(
            apps,
            vec![
                StripApp { name: "Firefox".into(), streams: vec![20, 21], volume: None },
                StripApp { name: "Rhythmbox".into(), streams: vec![30], volume: None },
            ]
        );
        assert!(strip_apps(&m, "lm.strip.9").is_empty());
    }

    #[test]
    fn stream_without_application_name_uses_its_description() {
        let mut m = GraphModel::default();
        m.nodes.insert(10, node(10, "lm.strip.1", "Audio/Sink", None));
        m.nodes.insert(50, node(50, "pw-play", "Stream/Output/Audio", None));
        m.links.insert(1, link(1, 50, 10));
        assert_eq!(strip_apps(&m, "lm.strip.1")[0].name, "pw-play");
    }
}


#[cfg(test)]
mod device_label_tests {
    use super::*;

    fn device(node_name: &str, description: &str, media_class: &str) -> DeviceInfo {
        DeviceInfo {
            node_name: node_name.into(),
            description: description.into(),
            media_class: media_class.into(),
            serial: 1,
            channels: 2,
        }
    }

    #[test]
    fn labels_are_remembered_while_the_device_is_gone() {
        const BOX: &str = "bluez_output.AA_BB_CC_DD_EE_FF.1";
        let mut buses = vec![bus(BusId::A2, "A2", Some(BOX.into()))];
        let mut strips: Vec<StripState> = Vec::new();
        let present = [device(BOX, "JBL Grip", "Audio/Sink")];

        assert!(remember_device_labels(&mut strips, &mut buses, &present), "first sighting is a change");
        assert_eq!(buses[0].target_label.as_deref(), Some("JBL Grip"));
        assert!(!remember_device_labels(&mut strips, &mut buses, &present), "unchanged: profile stays clean");

        // Switched off: the device leaves the list, the name stays.
        assert!(!remember_device_labels(&mut strips, &mut buses, &[]));
        assert_eq!(buses[0].target_label.as_deref(), Some("JBL Grip"));

        // Another device chosen: its name replaces the old one.
        buses[0].target_hw_key = Some("alsa_output.pci".into());
        let other = [device("alsa_output.pci", "Speakers", "Audio/Sink")];
        assert!(remember_device_labels(&mut strips, &mut buses, &other));
        assert_eq!(buses[0].target_label.as_deref(), Some("Speakers"));
    }
}

#[cfg(test)]
mod app_move_tests {
    use super::*;

    fn run(mv: &mut AppMove, sink: Option<u32>, linked: &[u32], ticks: usize) -> Vec<AppStep> {
        (0..ticks).map(|_| app_move_step(mv, sink, linked)).collect()
    }

    #[test]
    fn waits_for_the_session_manager_then_moves_once_per_retry() {
        let mut mv = AppMove { strip: 2, attempts: 0, wait: APP_MOVE_FIRST_WAIT };
        // On the hardware sink (id 30), strip sink is 40.
        let steps = run(&mut mv, Some(40), &[30], APP_MOVE_FIRST_WAIT as usize + 1);
        assert_eq!(steps.last(), Some(&AppStep::Move));
        assert!(steps[..steps.len() - 1].iter().all(|s| *s == AppStep::Wait));
        // Still elsewhere: the next move only after the retry pause.
        let steps = run(&mut mv, Some(40), &[30], APP_MOVE_RETRY_WAIT as usize + 1);
        assert_eq!(steps.iter().filter(|s| **s == AppStep::Move).count(), 1);
        // Arrived.
        assert_eq!(app_move_step(&mut mv, Some(40), &[40]), AppStep::Done);
    }

    #[test]
    fn missing_sink_waits_and_stubborn_streams_give_up() {
        let mut mv = AppMove { strip: 2, attempts: 0, wait: 0 };
        assert!(run(&mut mv, None, &[30], 100).iter().all(|s| *s == AppStep::Wait), "strip sink not there yet");
        let steps = run(&mut mv, Some(40), &[30], 200);
        assert_eq!(steps.iter().filter(|s| **s == AppStep::Move).count(), APP_MOVE_ATTEMPTS as usize);
        assert!(steps.contains(&AppStep::GiveUp));
    }

    #[test]
    fn unlinked_after_a_move_is_relinking_not_failure() {
        let mut mv = AppMove { strip: 2, attempts: 1, wait: 0 };
        assert!(run(&mut mv, Some(40), &[], 50).iter().all(|s| *s == AppStep::Wait));
    }
}
