//! The assembled engine: one thread owning the PipeWire main loop, driven by
//! [`EngineCommand`]s, emitting [`EngineEvent`]s.
//!
//! Everything the spikes proved lives here: in-process filter-chain modules
//! (strips/buses), the link reconciler (routing matrix + meter taps), Props
//! pods for volume/mute/DSP params, and the 30 Hz meter drain.

use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};
use std::rc::Rc;
use std::sync::Arc;
use std::sync::mpsc;
use std::time::Duration;

use lm_protocol::{
    AppState, BusId, ChainItem, BusKind, BusState, ChannelLayout, CompParams, DeviceInfo, EngineCommand, EngineEvent, EqParams,
    GateParams, LimiterParams, PluginFormat, PluginInfo, AppStream, StripApp, StripId, StripKind, StripState, Target,
};
use pipewire::context::ContextRc;
use pipewire::core::CoreRc;
use pipewire::main_loop::MainLoopRc;
use pipewire::metadata::Metadata;
use pipewire::node::Node;
use pipewire::proxy::Listener as ProxyListener;
use pipewire::types::ObjectType;

use crate::links::{Endpoint, LinkManager};
use crate::mixer::dsp::{self, MixControls};
use crate::mixer::fx;
use crate::mixer::inserts::{External, ExternalCtl, Insert, InsertChain, LoadWatch, SlotFlags, SlotKind, PING_FAILED, PING_NONE};
use crate::mixer::node::{
    bus_port_prefix, insert_return_prefix, insert_send_prefix, parse_latency_pod, strip_port_prefix, virtual_device,
    DeviceClass, LatencyInfo, MixerNode, ENGINE_NODE, RETURN_NODE,
};
use crate::registry::{parse, GraphModel, PortDirection};
use lm_i18n::tr;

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
    /// Keeps the PipeWire context alive as long as the engine (and is where
    /// the VBAN modules are loaded).
    context: ContextRc,
    /// Loaded VBAN modules (`net_sync`).
    net_modules: crate::net::Modules,
    /// Relays of the receivers with `format_guard` (`net_sync`).
    net_guards: crate::net_guard::Guards,
    /// The hint about another program's VBAN receiver was sent.
    net_foreign_warned: bool,
    core: CoreRc,
    evt_tx: mpsc::Sender<EngineEvent>,
    app: AppState,
    model: GraphModel,
    links: LinkManager,
    /// Keep metadata proxy + listener alive.
    metadata: Option<(Metadata, Box<dyn ProxyListener>)>,
    default_sink: Option<String>,
    /// `Shutdown` waits for this `core.sync` (default output handed back).
    shutdown_sync: Option<pipewire::spa::utils::result::AsyncSeq>,
    default_source: Option<String>,
    built: bool,
    dirty: bool,
    seq: u32,
    /// Whether the 30 Hz drain emits. Off while the window is hidden.
    meters_on: bool,
    mixer: Option<Mixer>,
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
    /// Their `media.name` (Firefox: the page title), from the node info;
    /// follows changes.
    stream_title: Rc<RefCell<HashMap<u32, String>>>,
    /// Set by the Props and info listeners; the 30 Hz tick republishes the apps.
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
    /// Auto layouts waiting to settle: target → (detected layout, ticks).
    auto_layout_wait: HashMap<String, (ChannelLayout, u32)>,
    /// Single streams moved out of their group (`MoveStreams` without
    /// `remember`) and their successors after a reload.
    stream_rules: crate::stream_rules::StreamRules,
    /// New streams whose placement waits for their title (ticks waited).
    fresh_streams: HashMap<u32, u8>,
    /// DEFAULT OUT off: new streams of applications with a strip assignment
    /// (ticks waited). WirePlumber may restore the target we once set for
    /// them; if one lands on a virtual strip it is released (BUG-027).
    app_release: HashMap<u32, u8>,
    /// LV2 host for user plugins, loaded on a background thread (full scan,
    /// ~2 s) so nothing waits for it.
    host: Option<lm_host::Host>,
    host_rx: Option<mpsc::Receiver<(lm_host::Host, Vec<PluginInfo>)>>,
    /// Hosts replaced by a new scan: kept (their plugins may still run in a
    /// chain that is being replaced, and the LV2 worker belongs to the host).
    retired_hosts: Vec<lm_host::Host>,
    /// CLAP host (docs/PlanClapPlugins.md), loaded when CLAP is switched on.
    clap: Option<lm_host::clap::ClapHost>,
    clap_rx: Option<mpsc::Receiver<lm_host::clap::ScanResult>>,
    /// Catalog per format; `catalog` is the merge of the switched-on ones.
    lv2_catalog: Vec<PluginInfo>,
    clap_catalog: Vec<PluginInfo>,
    /// Every plugin the GUI can see (empty until a scan is done).
    catalog: Vec<PluginInfo>,
    /// Open CLAP plugin windows, by (strip, slot).
    clap_uis: HashMap<(StripId, u32), lm_host::clap::ClapKey>,
    /// Instantiated user plugins per strip, in chain order (missing slots
    /// left out): their parameter handles and on/off/fault flags.
    live_inserts: HashMap<StripId, Vec<LiveSlot>>,
    /// Chains whose offer found the strip's mailbox busy; retried each tick.
    insert_queue: HashMap<StripId, Box<InsertChain>>,
    /// External insert measurements under way: (strip, slot) → ticks waited.
    ext_measures: HashMap<(StripId, u32), u32>,
    /// Ports of a program (`is_program`) arrived: list the devices again.
    programs_dirty: bool,
    /// Sample rate the live chains were built for.
    inserts_rate: u32,
    /// Open plugin windows, by (strip, slot). Dropping one closes it.
    uis: HashMap<(StripId, u32), lm_host::ui::UiHandle>,
    /// Safe start (unclean shutdown while plugins ran): plugins that are off
    /// are not instantiated this session until switched on.
    safe_start: bool,
    /// Whether this run created `persist::plugins_marker()`.
    marker_set: bool,
    /// 30 Hz ticks since the last `PluginLoad` event.
    load_ticks: u32,
    /// 30 Hz ticks since the plugins' LV2 state was last read.
    state_ticks: u32,
    /// `lm.midi`, while MIDI is on (`midi_sync`).
    midi_node: Option<crate::midi::node::MidiInputNode>,
    /// Controller ports it listens to, input `n` = entry `n`.
    midi_inputs: Vec<crate::midi::sources::MidiInput>,
    midi_mapper: crate::midi::Mapper,
    /// Control waiting for its binding (`MidiLearn`).
    midi_learning: Option<lm_protocol::MidiTarget>,
    /// The MIDI error was reported (once per failure, not every sync).
    midi_error_sent: bool,
}

/// One instantiated user plugin, engine side.
struct LiveSlot {
    slot_id: u32,
    params: SlotParams,
    /// Reads the plugin's state while it runs (`capture_plugin_states`).
    state: SlotState,
    flags: Arc<SlotFlags>,
    load: LoadWatch,
}

/// A running plugin's parameters, per format.
enum SlotParams {
    Lv2(lm_host::Params),
    Clap(lm_host::clap::ClapParams),
    /// An external insert: no parameters, its latency is the round trip.
    External(Arc<ExternalCtl>),
}

impl SlotParams {
    fn set(&self, symbol: &str, value: f32) {
        match self {
            SlotParams::Lv2(p) => {
                p.set(symbol, value);
            }
            SlotParams::Clap(p) => {
                p.set(symbol, value);
            }
            SlotParams::External(_) => {}
        }
    }

    fn latency_samples(&self) -> Option<f32> {
        match self {
            SlotParams::Lv2(p) => p.latency_samples(),
            SlotParams::Clap(p) => p.latency_samples(),
            SlotParams::External(c) => Some(c.latency.load(std::sync::atomic::Ordering::Relaxed) as f32),
        }
    }
}

/// Where a running plugin's state is read from, per format.
enum SlotState {
    Lv2(lm_host::StateTap),
    Clap(lm_host::clap::ClapKey),
    /// An external insert keeps no state of ours.
    None,
}

/// The plugins' LV2 state is read every this many 30 Hz ticks (~2 s).
const STATE_TICKS: u32 = 60;

/// `PluginLoad` is sent every this many 30 Hz ticks (~3 per second).
const LOAD_REPORT_TICKS: u32 = 10;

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

/// Ticks (33 ms) a new stream waits for its title before it is placed.
const FRESH_TITLE_TICKS: u8 = 15;

/// Moves per stream before giving up (no session manager, strip gone …).
const APP_MOVE_ATTEMPTS: u8 = 5;
/// First look after the stream appears (~100 ms), then between attempts (~0.5 s).
const APP_MOVE_FIRST_WAIT: u8 = 3;
/// How long (30 Hz ticks) a new stream is watched for a restored target on a
/// virtual strip while DEFAULT OUT is off.
const APP_RELEASE_TICKS: u8 = 90;

/// Ticks (30 Hz) a detected device layout must hold before an Auto strip or
/// bus follows it (ports arrive one by one).
const AUTO_LAYOUT_TICKS: u32 = 15;
const APP_MOVE_RETRY_WAIT: u8 = 15;

/// Single-node engine state (see `crate::mixer`). Field order is drop order:
/// the node goes first, then the virtual devices.
struct Mixer {
    node: Option<MixerNode>,
    /// Virtual sinks/sources by node name. Kept across node rebuilds
    /// (add/remove strip) so apps playing into other strips keep their sink.
    devices: HashMap<String, Node>,
    controls: Arc<MixControls>,
}

/// Index of a bus in the RT controls and node ports: its position in
/// `app.buses` (kept sorted; every change of the list rebuilds the node).
/// Channels of an audio device: its playback (sink) or capture (source)
/// ports; 2 while they have not appeared yet.
fn device_channels(model: &GraphModel, node: &crate::registry::NodeInfo) -> u32 {
    let dir = if node.media_class == "Audio/Sink" { PortDirection::In } else { PortDirection::Out };
    match model.node_ports(node.id, dir).len() {
        0 => 2,
        n => n as u32,
    }
}

/// Another program a strip can take its input from or a bus / an external
/// insert can play into (docs/PlanSendReturn.md): a JACK client (Carla,
/// Ardour …) or an audio device no hardware stands behind (a virtual sink of
/// another program). Not ours, no hardware, no ordinary app stream (those
/// are `Stream/*` and belong to the strips' app lists).
fn is_program(node: &crate::registry::NodeInfo) -> bool {
    let hardware = node.name.starts_with("alsa_") || node.name.starts_with("bluez_") || node.vban_key.is_some();
    let ours = node.name.starts_with("lm.");
    let class = matches!(node.media_class.as_str(), "Audio/Sink" | "Audio/Source" | "Audio/Source/Virtual" | "Audio/Duplex");
    !hardware && !ours && (node.jack || class)
}

/// Layout of a device from the `audio.channel` of its playback (sink) or
/// capture (source) ports, or — for a sink used as a capture source — its
/// monitor ports (`ChannelLayout::from_channels`).
fn device_layout(model: &GraphModel, node: &crate::registry::NodeInfo) -> Option<ChannelLayout> {
    let dir = if node.media_class == "Audio/Sink" { PortDirection::In } else { PortDirection::Out };
    node_layout(model, node, dir)
}

/// Layout of the ports of node `name` in one direction: Out for a capture
/// source (a sink's monitor), In for an output device.
fn ports_layout(model: &GraphModel, name: &str, dir: PortDirection) -> Option<ChannelLayout> {
    node_layout(model, model.node_by_name(name)?, dir)
}

fn node_layout(model: &GraphModel, node: &crate::registry::NodeInfo, dir: PortDirection) -> Option<ChannelLayout> {
    let names: Vec<&str> = model.node_ports(node.id, dir).iter().map(|p| p.channel.as_str()).collect();
    // A received VBAN stream carries only a channel count: from three
    // channels on its ports stay `UNK` (docs/PlanNetzwerkAudio.md, phase 0)
    // and are taken in order, like a Pro Audio device's AUX ports.
    if node.vban_key.is_some() && !names.is_empty() && names.iter().all(|n| *n == "UNK") {
        let aux: Vec<String> = (0..names.len()).map(|i| format!("AUX{i}")).collect();
        return ChannelLayout::from_channels(&aux.iter().map(String::as_str).collect::<Vec<_>>());
    }
    ChannelLayout::from_channels(&names)
}

fn bus_index(buses: &[BusState], id: BusId) -> Option<usize> {
    buses.iter().position(|b| b.id == id)
}

/// Where a strip's audio comes from: its own virtual sink, or the hardware device.
/// A hardware strip whose source is another program (docs/PlanSendReturn.md):
/// its inputs sit on `lm.return`, not `lm.engine`. Fed by a bus of ours, the
/// program closes a loop through the mixer; through a program made of two
/// nodes PipeWire cannot see that loop and the graph stops. The ring of
/// `lm.return` breaks it, for one cycle of latency.
fn strip_returned(strip: &StripState) -> bool {
    strip.kind == StripKind::Hardware && strip.hw_key.as_deref().is_some_and(is_program_key)
}

/// Device keys of hardware (and received VBAN) start like this; every other
/// key a strip or bus keeps names a program (`DeviceInfo::program`).
fn is_program_key(key: &str) -> bool {
    !(key.starts_with("alsa_") || key.starts_with("bluez_") || key.starts_with("vban:"))
}

/// Where a strip's source is linked to.
fn strip_input(strip: &StripState) -> Endpoint {
    Endpoint::ports(if strip_returned(strip) { RETURN_NODE } else { ENGINE_NODE }, &strip_port_prefix(strip.id))
}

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

/// Start of the system name (`node.description`) of every device JAMMeeter
/// creates: "JAM System", "JAM Stream Mic" … (until 0.13.1 "LM").
pub const DEVICE_PREFIX: &str = "JAM";

impl Engine {
    fn send_state(&mut self) {
        self.dirty = true;
        self.net_sync();
        self.midi_sync();
        self.publish_state();
    }

    /// Load / unload the VBAN modules the settings call for and route each
    /// running sender's bus into it (docs/PlanNetzwerkAudio.md). Cheap when
    /// nothing changed: the args are compared, nothing is reloaded.
    fn net_sync(&mut self) {
        if !self.built {
            return;
        }
        let buses: Vec<(BusId, ChannelLayout)> = self.app.buses.iter().map(|b| (b.id, b.layout)).collect();
        let mut errors = self.net_guards.sync(self.app.network_enabled, &self.app.network.receivers);
        self.net_guards.take_changed();
        let mut wanted = crate::net::wanted_modules(self.app.network_enabled, &self.app.network, &buses);
        wanted.extend(self.net_guards.module_specs());
        errors.extend(self.net_modules.sync(&self.context, &wanted));
        for message in errors {
            let _ = self.evt_tx.send(EngineEvent::NetworkError { message });
        }
        let mut status = lm_protocol::NetworkStatus {
            foreign_receiver: self.app.network_status.foreign_receiver,
            ..Default::default()
        };
        let mut routes = Vec::new();
        for s in &self.app.network.sends {
            if self.net_modules.is_loaded(&format!("send:{}", s.id)) {
                status.active_sends.push(s.id);
                routes.push((Endpoint::ports(ENGINE_NODE, &bus_port_prefix(s.bus)), Endpoint::node(&crate::net::send_node_name(s.id))));
            }
        }
        for r in &self.app.network.receivers {
            if self.net_modules.is_loaded(&format!("recv:{}", r.id)) || self.net_guards.is_running(r.id) {
                status.active_receivers.push(r.id);
            }
        }
        // Routes into our senders: exactly the running ones.
        let before = self.links.desired().filter(|(_, i)| i.node.starts_with(crate::net::SEND_PREFIX)).count();
        self.links.retain_routes(|(o, i)| !i.node.starts_with(crate::net::SEND_PREFIX) || routes.iter().any(|(ro, ri)| ro == o && ri == i));
        let kept = self.links.desired().filter(|(_, i)| i.node.starts_with(crate::net::SEND_PREFIX)).count();
        for (o, i) in routes.iter().cloned() {
            self.links.set_endpoint_route(o, i, true);
        }
        if before != kept || kept != routes.len() {
            self.reconcile();
        }
        self.app.network_status = status;
        self.check_foreign_vban();
    }

    /// Another program's VBAN receiver in the graph while ours run: one
    /// hint (`NetworkError`) and the flag in `network_status`.
    fn check_foreign_vban(&mut self) {
        let foreign = self.model.nodes.values().any(|n| crate::net::is_foreign_vban(&n.name, &n.media_class));
        let ours = !self.app.network_status.active_receivers.is_empty();
        if self.app.network_status.foreign_receiver != foreign {
            self.app.network_status.foreign_receiver = foreign;
        }
        if foreign && ours && !self.net_foreign_warned {
            self.net_foreign_warned = true;
            let _ = self.evt_tx.send(EngineEvent::NetworkError {
                message: tr!("Another program also receives VBAN. If two receivers run on the same port, only one gets the packets – switch the other receiver off or choose another port.").into(),
            });
        }
    }

    /// Send the current state without marking the profile dirty (runtime
    /// changes only, e.g. which apps play where).
    fn publish_state(&mut self) {
        self.refresh_devices();
        for s in &mut self.app.strips {
            s.chain = crate::plugins::sync_chain(&s.chain, &s.plugins);
        }
        self.app.can_edit_strips = true;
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
            let titles = self.stream_title.borrow();
            for a in &mut apps {
                // The loudest stream: with streams set one by one (opened
                // group) the first one would misrepresent the rest.
                a.volume = a.streams.iter().filter_map(|id| volumes.get(id).map(|v| v.0)).reduce(f32::max);
                for d in &mut a.details {
                    d.volume = volumes.get(&d.id).map(|v| v.0);
                    d.title = titles.get(&d.id).cloned();
                }
            }
            drop((volumes, titles));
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
            self.app_release.remove(id);
            let Some(n) = self.model.nodes.get(id) else { continue };
            if is_virtual && n.media_class.starts_with("Stream/Output/Audio") {
                let app = app_key(n);
                self.stream_rules.app_moved(&app);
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
        let app = app_key(n);
        // The user's assignments count only while JAMMeeter is the default
        // output; otherwise the system's own assignment applies.
        if !self.app.take_default_output {
            if self.app_strips.contains_key(&app) || self.stream_rules.knows(&app) {
                self.app_release.insert(id, 0);
            }
            return;
        }
        if self.stream_rules.waiting(&app) {
            // Maybe a moved tab reloaded: decide once its title is known.
            self.fresh_streams.insert(id, 0);
            return;
        }
        if let Some(&strip) = self.app_strips.get(&app) {
            self.app_pending.insert(id, AppMove { strip, attempts: 0, wait: APP_MOVE_FIRST_WAIT });
        }
    }

    /// 30 Hz: keep the moved streams' titles current and place new streams
    /// that may follow one (`stream_rules`): its strip, else the
    /// application's remembered one.
    fn place_fresh_streams(&mut self) {
        // Tab assignments are part of the profile (5 s debounce).
        if self.stream_rules.take_changed() {
            self.dirty = true;
        }
        if self.stream_rules.is_empty() {
            self.fresh_streams.clear();
            return;
        }
        for (id, title) in self.stream_title.borrow().iter() {
            self.stream_rules.title(*id, title);
        }
        if self.fresh_streams.is_empty() {
            return;
        }
        let now = std::time::Instant::now();
        let mut decided = Vec::new();
        for (id, ticks) in self.fresh_streams.iter_mut() {
            *ticks += 1;
            let title = self.stream_title.borrow().get(id).cloned();
            if title.is_some() || *ticks >= FRESH_TITLE_TICKS {
                decided.push((*id, title));
            }
        }
        for (id, title) in decided {
            self.fresh_streams.remove(&id);
            let Some(n) = self.model.nodes.get(&id) else { continue };
            let app = app_key(n);
            let strip = match self.stream_rules.place(&app, id, title.as_deref(), now) {
                Some(s) => {
                    tracing::info!("stream {id} ({app}, {title:?}): follows a moved stream to strip {s}");
                    Some(s)
                }
                None => self.app_strips.get(&app).copied(),
            };
            if let Some(strip) = strip {
                self.app_pending.insert(id, AppMove { strip, attempts: 0, wait: 0 });
            }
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
        self.capture_plugin_states();
        let profile = crate::persist::Profile {
            app_strips: self.app_strips.clone(),
            take_default_output: self.app.take_default_output,
            strips: self.app.strips.clone(),
            buses: self.app.buses.clone(),
            stream_rules: self.stream_rules.saved(),
            network: self.app.network.clone(),
            midi: self.app.midi.clone(),
        };
        if let Err(e) = crate::persist::save_profile(&self.app.profile_name, &profile) {
            tracing::warn!("profile save failed: {e}");
        }
        let _ = crate::persist::save_config(&crate::persist::Config {
            last_profile: self.app.profile_name.clone(),
            network_enabled: self.app.network_enabled,
            midi_enabled: self.app.midi_enabled,
            plugin_formats: self.app.plugin_formats.clone(),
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
                    && (n.name.starts_with("alsa_") || n.name.starts_with("bluez_") || n.vban_key.is_some())
            })
            .map(|n| DeviceInfo {
                // A received VBAN stream by its stable key (see NodeInfo::vban_key).
                node_name: n.key().to_string(),
                description: match &n.vban_key {
                    Some(_) => format!("VBAN: {}", n.description.replace(" from ", tr!(" from "))),
                    None => n.description.clone(),
                },
                media_class: n.media_class.clone(),
                serial: n.serial,
                channels: device_channels(&self.model, n),
                layout: device_layout(&self.model, n),
                program: false,
            })
            .collect();
        // Other programs (plugin hosts …): once per direction they have audio ports in.
        for n in self.model.nodes.values().filter(|n| is_program(n)) {
            for (dir, class) in [(PortDirection::In, "Audio/Sink"), (PortDirection::Out, "Audio/Source")] {
                let ports = self.model.node_ports(n.id, dir).into_iter().filter(|p| !p.midi).count();
                if ports == 0 {
                    continue;
                }
                devices.push(DeviceInfo {
                    node_name: n.name.clone(),
                    description: n.description.clone(),
                    media_class: class.to_string(),
                    serial: n.serial,
                    channels: ports as u32,
                    layout: node_layout(&self.model, n, dir),
                    program: true,
                });
            }
        }
        devices.sort_by(|a, b| (a.program, &a.node_name).cmp(&(b.program, &b.node_name)));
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
        let config = crate::persist::load_config();
        self.app.network_enabled = config.network_enabled;
        self.app.midi_enabled = config.midi_enabled;
        let profile_name = config.last_profile;
        if let Some(p) = crate::persist::load_profile(&profile_name) {
            self.adopt_profile(profile_name, p);
            self.check_plugins_marker();
            self.finish_build();
            return;
        }
        let Some(p) = self.factory_profile() else {
            tracing::warn!("no audio sink found yet; deferring graph build");
            return;
        };
        self.adopt_profile("Default".into(), p);
        self.finish_build();
    }

    /// Take over a profile's state (graph not touched): strips, buses,
    /// remembered applications. Streams already playing are queued for their
    /// remembered strips; hardware strips are marked online as present.
    fn adopt_profile(&mut self, name: String, p: crate::persist::Profile) {
        self.app.strips = p.strips;
        self.app.buses = p.buses;
        self.app.take_default_output = p.take_default_output;
        self.app.profile_name = name;
        self.app_strips = p.app_strips;
        self.app_pending.clear();
        self.stream_rules.load(&p.stream_rules);
        self.app.network = p.network;
        self.app.midi = p.midi;
        self.midi_mapper.reset();
        self.midi_learning = None;
        self.fresh_streams.clear();
        // Applications already playing: back to their strips.
        let streams: Vec<u32> = self.model.nodes.keys().copied().collect();
        for id in streams {
            self.queue_app_move(id);
        }
        for s in &mut self.app.strips {
            if s.kind == StripKind::Hardware {
                s.online = s
                    .hw_key
                    .as_deref()
                    .is_some_and(|k| self.model.nodes.values().any(|n| n.name == k));
            }
        }
    }

    /// The factory configuration (first start, `NewProfile`): the default
    /// source as "Mic", three virtual strips, A1/A2 on the hardware outputs,
    /// safe routes only (the mic never feeds the speakers). None while no
    /// audio sink exists yet.
    fn factory_profile(&self) -> Option<crate::persist::Profile> {
        let default_sink = self
            .default_sink
            .clone()
            .or_else(|| self.first_node("Audio/Sink"));
        let default_sink = default_sink?;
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
                duck: Default::default(),
                eq: EqParams::default(),
                sync: false,
                sync_delay_ms: Default::default(),
                apps: Vec::new(),
                plugins: Vec::new(),
                fx_bypass: false,
                fx_preset: None,
                chain: Vec::new(),
                plugin_latency_ms: 0.0,
                layout: Default::default(),
                layout_auto: false,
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
                duck: Default::default(),
                eq: EqParams::default(),
                sync: false,
                sync_delay_ms: Default::default(),
                apps: Vec::new(),
                plugins: Vec::new(),
                fx_bypass: false,
                fx_preset: None,
                chain: Vec::new(),
                plugin_latency_ms: 0.0,
                layout: Default::default(),
                layout_auto: false,
            });
            next_id += 1;
        }
        let buses = vec![
            bus(BusId::A1, "Speakers", Some(default_sink.clone())),
            bus(BusId::A2, "Headphones", Some(second_sink.unwrap_or(default_sink))),
            bus(BusId::B1, "Stream Mic", None),
            bus(BusId::B2, "Aux", None),
        ];
        Some(crate::persist::Profile {
            take_default_output: false,
            strips,
            buses,
            app_strips: BTreeMap::new(),
            stream_rules: Vec::new(),
            network: Default::default(),
            midi: Default::default(),
        })
    }

    /// Builds the engine node, devices and routes for whatever `self.app` describes.
    fn finish_build(&mut self) {
        self.build_mixer(HashMap::new());
        self.built = true;
        self.reconcile();
        if self.app.take_default_output {
            self.apply_default_output(true);
        }
        self.save_now(); // ensure the profile file exists from first launch
        self.app.profiles = crate::persist::list_profiles();
        self.refresh_fx_presets();
        tracing::info!("graph built: {} strips, {} buses", self.app.strips.len(), self.app.buses.len());
        self.log_status_profile();
        self.refresh_devices();
        let count = |class: &str| self.app.devices.iter().filter(|d| d.media_class == class).count();
        tracing::info!(
            target: crate::STATUS,
            "Geräte: {} Ausgänge, {} Eingänge",
            count("Audio/Sink"),
            count("Audio/Source")
        );
        self.send_state(); // also loads the network modules (net_sync)
    }

    /// Status line: the active profile and what it holds.
    fn log_status_profile(&self) {
        tracing::info!(
            target: crate::STATUS,
            "Profil „{}“ geladen: {} Kanäle, {} Busse",
            self.app.profile_name,
            self.app.strips.len(),
            self.app.buses.len()
        );
    }

    // ---- single-node mixer ----------------------------------------------------

    /// `keep`: virtual devices of the previous profile that are reused (same
    /// node name and description), so applications playing into them stay.
    fn build_mixer(&mut self, mut keep: HashMap<String, Node>) {
        // With a session manager (its "default" metadata exists) WirePlumber
        // configures the ports of our virtual devices, as for any null sink;
        // configuring them ourselves as well races its session-item
        // activation, and an inactive item is never chosen as default nor
        // linked to streams (BUG-016, logs 2026-12-02). Without one (test
        // daemon) nothing would configure them, so we do.
        tracing::info!(
            target: "lm_diag",
            "virtual device ports configured by {}",
            if self.own_device_ports() { "JAMMeeter (no session manager)" } else { "the session manager" }
        );
        let mut devices = HashMap::new();
        for s in self.app.strips.clone().iter().filter(|s| s.kind == StripKind::Virtual) {
            if let Some(n) = keep.remove(&s.node_base()) {
                devices.insert(s.node_base(), n);
            } else if let Some(n) = self.create_strip_device(s) {
                devices.insert(s.node_base(), n);
            }
        }
        let own_ports = self.own_device_ports();
        for b in self.app.buses.iter().filter(|b| b.target_hw_key.is_none()) {
            if let Some(n) = keep.remove(&b.node_base()) {
                devices.insert(b.node_base(), n);
                continue;
            }
            if let Some(n) = self.create_bus_device(b, own_ports) {
                devices.insert(b.node_base(), n);
            }
        }
        for s in &self.app.strips {
            if let Some(src) = strip_source(s) {
                self.links.set_endpoint_route(src, strip_input(s), true);
            }
        }
        for b in &self.app.buses {
            self.links.set_endpoint_route(Endpoint::ports(ENGINE_NODE, &bus_port_prefix(b.id)), bus_sink(b), true);
        }
        self.mixer_install_node(devices);
    }

    // ---- profiles -------------------------------------------------------------

    /// Network audio settings (`net::apply`). Phase 1 keeps and saves them;
    /// the VBAN modules are loaded in phase 2 (docs/PlanNetzwerkAudio.md).
    fn cmd_network(&mut self, cmd: &EngineCommand) {
        let buses: Vec<BusId> = self.app.buses.iter().map(|b| b.id).collect();
        match crate::net::apply(&mut self.app.network_enabled, &mut self.app.network, &buses, cmd) {
            Ok(true) => {
                tracing::info!("network: {cmd:?}");
                self.net_modules.forget_failures();
                self.net_guards.forget_failures();
                self.send_state();
            }
            Ok(false) => {}
            Err(message) => {
                tracing::warn!("network: {message}");
                let _ = self.evt_tx.send(EngineEvent::NetworkError { message });
            }
        }
    }

    /// `AppState.fx_presets` and `fx_presets_hidden` from the preset folder.
    fn refresh_fx_presets(&mut self) {
        self.app.fx_presets = crate::persist::list_fx_presets();
        self.app.fx_presets_hidden = crate::persist::fx_presets_hidden(&self.app.fx_presets);
    }

    /// `SetFxPresetInSwitcher`: the flag lives in the preset file.
    fn set_fx_preset_in_switcher(&mut self, name: &str, shown: bool) {
        let mut preset = match crate::persist::load_fx_preset(name) {
            Ok(p) => p,
            Err(e) => return self.fx_preset_error(tr!("FX preset “{name}” could not be read: {error}", name = name, error = e)),
        };
        preset.switcher_hidden = !shown;
        if let Err(e) = crate::persist::save_fx_preset(name, &preset) {
            return self.fx_preset_error(tr!("FX preset “{name}” could not be saved: {error}", name = name, error = e));
        }
        self.refresh_fx_presets();
        self.send_state();
    }

    fn fx_preset_error(&self, message: String) {
        tracing::warn!("FX preset: {message}");
        let _ = self.evt_tx.send(EngineEvent::FxPresetError { message });
    }

    /// `SaveFxPreset`: the strip's chain with the plugins' current state.
    fn save_fx_preset(&mut self, strip: StripId, name: &str) {
        let name = match crate::persist::clean_profile_name(name) {
            Ok(n) => n,
            Err(e) => return self.fx_preset_error(e.to_string()),
        };
        self.capture_plugin_states();
        let Some(s) = self.app.strips.iter_mut().find(|s| s.id == strip) else { return };
        let mut preset = crate::plugins::to_preset(&s.chain, &s.plugins);
        // Overwriting keeps the preset's place in the effect switcher.
        preset.switcher_hidden = crate::persist::load_fx_preset(&name).is_ok_and(|p| p.switcher_hidden);
        if let Err(e) = crate::persist::save_fx_preset(&name, &preset) {
            return self.fx_preset_error(tr!("FX preset “{name}” could not be saved: {error}", name = name, error = e));
        }
        tracing::info!("FX preset {name:?} saved from strip {strip} ({} plugins)", preset.plugins.len());
        s.fx_preset = Some(name);
        self.refresh_fx_presets();
        self.send_state();
    }

    /// `LoadFxPreset`: replace the strip's plugins (and the places of the
    /// built-in effects) by the preset's.
    fn load_fx_preset(&mut self, strip: StripId, name: &str) {
        let preset = match crate::persist::load_fx_preset(name) {
            Ok(p) => p,
            Err(e) => return self.fx_preset_error(tr!("FX preset “{name}” could not be read: {error}", name = name, error = e)),
        };
        let Some(s) = self.app.strips.iter_mut().find(|s| s.id == strip) else { return };
        let old: Vec<u32> = s.plugins.iter().map(|p| p.slot_id).collect();
        let (chain, plugins) = crate::plugins::from_preset(&preset, &s.plugins);
        tracing::info!("FX preset {name:?} loaded into strip {strip} ({} plugins)", plugins.len());
        s.plugins = plugins;
        s.chain = chain;
        s.fx_preset = Some(name.to_string());
        for slot in old {
            if self.close_plugin_ui(strip, slot) {
                let _ = self.evt_tx.send(EngineEvent::PluginUi { strip, slot, open: false });
            }
        }
        if !self.node_ports_sync() {
            self.build_inserts(strip);
            self.insert_routes_sync();
        }
        self.send_state();
    }

    fn rename_fx_preset(&mut self, from: &str, to: &str) {
        let to = match crate::persist::clean_profile_name(to) {
            Ok(n) => n,
            Err(e) => return self.fx_preset_error(e.to_string()),
        };
        if to == from {
            return;
        }
        if crate::persist::fx_preset_exists(&to) {
            return self.fx_preset_error(tr!("An FX preset “{name}” already exists.", name = to));
        }
        if let Err(e) = crate::persist::rename_fx_preset(from, &to) {
            return self.fx_preset_error(tr!("FX preset “{name}” could not be renamed: {error}", name = from, error = e));
        }
        for s in self.app.strips.iter_mut().filter(|s| s.fx_preset.as_deref() == Some(from)) {
            s.fx_preset = Some(to.clone());
        }
        self.refresh_fx_presets();
        self.send_state();
    }

    fn delete_fx_preset(&mut self, name: &str) {
        if let Err(e) = crate::persist::delete_fx_preset(name) {
            return self.fx_preset_error(tr!("FX preset “{name}” could not be deleted: {error}", name = name, error = e));
        }
        tracing::info!("delete FX preset {name:?}");
        for s in self.app.strips.iter_mut().filter(|s| s.fx_preset.as_deref() == Some(name)) {
            s.fx_preset = None;
        }
        self.refresh_fx_presets();
        self.send_state();
    }

    fn profile_error(&self, message: String) {
        tracing::warn!("profile: {message}");
        let _ = self.evt_tx.send(EngineEvent::ProfileError { message });
    }

    /// Replace the running mixer with profile `p` (saved as `name`). The old
    /// profile must already be saved. Virtual devices whose node name and
    /// system name stay the same are kept (applications playing into them
    /// keep playing); everything else is rebuilt as at start.
    fn switch_to(&mut self, name: String, p: crate::persist::Profile) {
        if !self.built {
            return;
        }
        tracing::info!("switch profile {:?} -> {name:?}", self.app.profile_name);
        let was_default_out = self.app.take_default_output;
        let old = device_descriptions(&self.app.strips, &self.app.buses);
        let new = device_descriptions(&p.strips, &p.buses);
        let mut keep = HashMap::new();
        if let Some(mut m) = self.mixer.take() {
            m.node = None; // the engine node first, then the devices not kept
            for (k, n) in m.devices.drain() {
                if old.get(&k).is_some_and(|d| new.get(&k) == Some(d)) {
                    keep.insert(k, n);
                }
            }
        }
        self.uis.clear();
        self.live_inserts.clear();
        self.insert_queue.clear();
        self.links.clear_routes();
        self.analyzer_strip = None; // the GUI asks again for an open panel
        self.adopt_profile(name, p);
        self.build_mixer(keep);
        self.reconcile();
        if self.app.take_default_output {
            self.apply_default_output(true);
        } else if was_default_out {
            self.apply_default_output(false);
        }
        self.save_now(); // also makes it the last profile in config.toml
        self.app.profiles = crate::persist::list_profiles();
        self.log_status_profile();
        self.send_state();
    }

    fn cmd_switch_profile(&mut self, name: &str) {
        if name == self.app.profile_name {
            return;
        }
        let Some(p) = crate::persist::load_profile(name) else {
            return self.profile_error(tr!("Profile “{name}” could not be read.", name = name));
        };
        self.save_now();
        self.switch_to(name.to_string(), p);
    }

    /// A new, unused profile name, or the message why not.
    fn free_profile_name(&self, name: &str) -> Result<String, String> {
        let name = crate::persist::clean_profile_name(name).map_err(str::to_string)?;
        if crate::persist::profile_exists(&name) || name == self.app.profile_name {
            return Err(tr!("A profile “{name}” already exists.", name = name));
        }
        Ok(name)
    }

    fn cmd_new_profile(&mut self, name: &str) {
        let name = match self.free_profile_name(name) {
            Ok(n) => n,
            Err(e) => return self.profile_error(e),
        };
        let Some(p) = self.factory_profile() else {
            return self.profile_error(tr!("No audio output found; the default configuration needs one.").into());
        };
        self.save_now();
        if let Err(e) = crate::persist::save_profile(&name, &p) {
            return self.profile_error(tr!("Profile “{name}” could not be saved: {error}", name = name, error = e));
        }
        self.switch_to(name, p);
    }

    fn cmd_copy_profile(&mut self, from: &str, to: &str) {
        let to = match self.free_profile_name(to) {
            Ok(n) => n,
            Err(e) => return self.profile_error(e),
        };
        if from == self.app.profile_name {
            self.save_now(); // the copy is the profile as it is now
        }
        let Some(p) = crate::persist::load_profile(from) else {
            return self.profile_error(tr!("Profile “{name}” could not be read.", name = from));
        };
        if let Err(e) = crate::persist::save_profile(&to, &p) {
            return self.profile_error(tr!("Profile “{name}” could not be saved: {error}", name = to, error = e));
        }
        if from != self.app.profile_name {
            self.save_now();
        }
        self.switch_to(to, p);
    }

    fn cmd_rename_profile(&mut self, from: &str, to: &str) {
        let to = match self.free_profile_name(to) {
            Ok(n) => n,
            Err(e) => return self.profile_error(e),
        };
        let active = from == self.app.profile_name;
        if active {
            self.save_now();
        }
        if let Err(e) = crate::persist::rename_profile(from, &to) {
            return self.profile_error(tr!("Profile “{name}” could not be renamed: {error}", name = from, error = e));
        }
        tracing::info!("rename profile {from:?} -> {to:?}");
        if active {
            self.app.profile_name = to;
            self.save_now(); // config.toml follows
        }
        self.app.profiles = crate::persist::list_profiles();
        self.send_state();
    }

    fn cmd_delete_profile(&mut self, name: &str) {
        let profiles = crate::persist::list_profiles();
        if !profiles.iter().any(|p| p == name) {
            return self.profile_error(tr!("Profile “{name}” does not exist.", name = name));
        }
        let Some(other) = profiles.iter().find(|p| *p != name).cloned() else {
            return self.profile_error(tr!("The last profile cannot be deleted.").into());
        };
        // The active one: switch away first (without saving it again).
        let switch = (name == self.app.profile_name).then(|| crate::persist::load_profile(&other));
        if let Some(None) = switch {
            return self.profile_error(tr!("Profile “{name}” could not be read.", name = other));
        }
        if let Err(e) = crate::persist::delete_profile(name) {
            return self.profile_error(tr!("Profile “{name}” could not be deleted: {error}", name = name, error = e));
        }
        tracing::info!("delete profile {name:?}");
        match switch {
            Some(Some(p)) => self.switch_to(other, p),
            _ => {
                self.app.profiles = crate::persist::list_profiles();
                self.send_state();
            }
        }
    }

    fn own_device_ports(&self) -> bool {
        self.metadata.is_none()
    }

    /// Virtual microphone of a B bus ("JAM <label>", `Audio/Source/Virtual`).
    fn create_bus_device(&self, b: &BusState, own_ports: bool) -> Option<Node> {
        match virtual_device(&self.core, &b.node_base(), &format!("{DEVICE_PREFIX} {}", b.label), DeviceClass::Source, own_ports, b.layout) {
            Ok(n) => Some(n),
            Err(e) => {
                tracing::error!("virtual mic for bus {:?} failed: {e}", b.id);
                None
            }
        }
    }

    fn create_strip_device(&self, s: &StripState) -> Option<Node> {
        match virtual_device(&self.core, &s.node_base(), &format!("{DEVICE_PREFIX} {}", s.label), DeviceClass::Sink, self.own_device_ports(), s.layout) {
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
    /// relink the new ports as they appear, and every effect parameter is
    /// published again for the new node's built-in effects. Audio pauses
    /// briefly; the virtual devices stay.
    fn mixer_install_node(&mut self, devices: HashMap<String, Node>) {
        if let Some(mut old) = self.mixer.take() {
            old.node = None; // destroy before creating the replacement
        }
        let ids: Vec<StripId> = self.app.strips.iter().map(|s| s.id).collect();
        let bus_ids: Vec<BusId> = self.app.buses.iter().map(|b| b.id).collect();
        let strip_layouts: Vec<ChannelLayout> = self.app.strips.iter().map(|s| s.layout).collect();
        let bus_layouts: Vec<ChannelLayout> = self.app.buses.iter().map(|b| b.layout).collect();
        let external: Vec<bool> = self.app.strips.iter().map(|s| s.plugins.iter().any(|p| p.is_external())).collect();
        let returned: Vec<bool> = self.app.strips.iter().map(strip_returned).collect();
        let controls =
            Arc::new(MixControls::with_layouts(&strip_layouts, &bus_layouts).with_external(&external).with_returned(&returned));
        let node = match MixerNode::new(&self.core, &ids, &bus_ids, controls.clone()) {
            Ok(n) => Some(n),
            Err(e) => {
                tracing::error!("{ENGINE_NODE} failed: {e}");
                None
            }
        };
        self.mixer = Some(Mixer { node, devices, controls });
        self.apply_analyzer();
        self.last_rt = Default::default();
        self.mixer_sync();
        for s in self.app.strips.clone() {
            self.apply_gate(&s);
            self.apply_comp(&s);
            self.apply_eq(&s);
            self.apply_duck(&s);
        }
        for b in self.app.buses.clone() {
            self.apply_limiter(&b);
            self.apply_upmix(&b);
        }
        // The old node took its chains with it: build them for the new one.
        self.live_inserts.clear();
        self.insert_queue.clear();
        self.ext_measures.clear();
        self.rebuild_all_inserts();
        for id in self.app.strips.iter().map(|s| s.id).collect::<Vec<_>>() {
            self.publish_order(id);
        }
        self.insert_routes_sync();
    }

    /// Tell the RT side where gate, compressor and EQ sit among the running
    /// plugins of strip `id` (docs/PlanSendReturn.md, part 3). Plugins that
    /// are not running (missing, off in safe mode) do not count.
    fn publish_order(&self, id: StripId) {
        let Some(m) = &self.mixer else { return };
        let Some(idx) = self.app.strips.iter().position(|s| s.id == id) else { return };
        let s = &self.app.strips[idx];
        let live = self.live_inserts.get(&id);
        let mut before = 0;
        let mut stages = Vec::with_capacity(3);
        for item in crate::plugins::sync_chain(&s.chain, &s.plugins) {
            match item {
                ChainItem::Slot(slot) => {
                    if live.is_some_and(|l| l.iter().any(|l| l.slot_id == slot)) {
                        before += 1;
                    }
                }
                built_in => stages.push((built_in, before)),
            }
        }
        if let (Ok(stages), Some(ctl)) = (<[_; 3]>::try_from(stages), m.controls.strips.get(idx)) {
            ctl.order.store(dsp::encode_order(stages), std::sync::atomic::Ordering::Relaxed);
        }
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
            routes: self.app.buses.iter().map(|b| (b.id, default_routes.contains(&b.id))).collect(),
            gate: GateParams::default(),
            comp: CompParams::default(),
            duck: Default::default(),
            eq: EqParams::default(),
            sync: false,
            sync_delay_ms: Default::default(),
            apps: Vec::new(),
            plugins: Vec::new(),
            fx_bypass: false,
            fx_preset: None,
            chain: Vec::new(),
            plugin_latency_ms: 0.0,
            layout: Default::default(),
            layout_auto: false,
        };
        tracing::info!("add strip {id} ({kind:?}, {:?})", strip.label);
        let mut devices = self.mixer.as_mut().map(|m| std::mem::take(&mut m.devices)).unwrap_or_default();
        if kind == StripKind::Virtual {
            if let Some(n) = self.create_strip_device(&strip) {
                devices.insert(strip.node_base(), n);
            }
        }
        if let Some(src) = strip_source(&strip) {
            self.links.set_endpoint_route(src, strip_input(&strip), true);
        }
        self.app.strips.push(strip);
        self.mixer_install_node(devices);
        self.reconcile();
    }

    /// `SetStripLabel`. The label is ours alone; the system device of a
    /// virtual strip carries it as "JAM <label>" in `node.description`, which
    /// cannot change on a live server-side node. So in the single-node engine
    /// the device is recreated (same node name: routes and the default-output
    /// metadata relink it) — but only while no app plays into it, because
    /// recreating it would drop those streams onto another sink. Otherwise,
    /// and in the filter-chain engine, the device name follows at next start.
    /// `SetBusLabel`, like [`Self::rename_strip`]: a B bus's virtual mic is
    /// recreated under the same node name only while nothing records from
    /// it (recreating would cut the recording app off); A buses feed a
    /// hardware sink and have no device of their own.
    fn rename_bus(&mut self, id: BusId, label: &str) {
        let label = clean_label(label);
        if label.is_empty() {
            return;
        }
        let Some(bus) = self.app.buses.iter_mut().find(|b| b.id == id) else { return };
        if bus.label == label {
            return;
        }
        tracing::info!("rename bus {id:?}: {:?} -> {label:?}", bus.label);
        bus.label = label;
        let bus = bus.clone();
        if bus.target_hw_key.is_some() {
            return;
        }
        let name = bus.node_base();
        let busy = self.model.node_by_name(&name).is_some_and(|n| {
            let nid = n.id;
            self.model.links.values().any(|l| l.output_node == nid)
        });
        if busy {
            tracing::info!("device {name} is in use; its system name changes at next start");
            return;
        }
        if let Some(m) = self.mixer.as_mut() {
            m.devices.remove(&name); // destroy first, then recreate under the same name
        }
        if let Some(n) = self.create_bus_device(&bus, self.own_device_ports()) {
            if let Some(m) = self.mixer.as_mut() {
                m.devices.insert(name, n);
            }
        }
    }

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
        if strip.kind != StripKind::Virtual {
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

    /// `AddBus`: the next free number of that kind, at most `MAX_BUSES` in
    /// all. An A bus starts on the hardware default output (refused while no
    /// sink exists: an A bus is defined by having a target); a B bus gets its
    /// virtual microphone. Strips start unrouted to it. The node is rebuilt
    /// for the new port set, as when a strip is added.
    fn mixer_add_bus(&mut self, kind: BusKind) {
        if self.app.buses.len() >= lm_protocol::MAX_BUSES {
            tracing::warn!("add bus: already {} buses", self.app.buses.len());
            return;
        }
        let Some(n) = (1..=u8::MAX).find(|n| !self.app.buses.iter().any(|b| b.id == BusId::new(kind, *n))) else { return };
        let id = BusId::new(kind, n);
        let (label, target) = match kind {
            BusKind::A => {
                let Some(sink) = self.default_sink.clone().or_else(|| self.first_node("Audio/Sink")) else {
                    tracing::warn!("add bus {id}: no audio output to send it to");
                    return;
                };
                (format!("Output {n}"), Some(sink))
            }
            BusKind::B => (format!("Mic {n}"), None),
        };
        let mut b = bus(id, &label, target);
        b.online = b.target_hw_key.as_deref().is_none_or(|k| self.model.node_by_name(k).is_some());
        tracing::info!("add bus {id} ({:?}, target {:?})", b.label, b.target_hw_key);
        self.app.buses.push(b.clone());
        self.app.buses.sort_by_key(|b| b.id);
        for s in &mut self.app.strips {
            s.routes.insert(id, false);
        }
        let mut devices = self.mixer.as_mut().map(|m| std::mem::take(&mut m.devices)).unwrap_or_default();
        if kind == BusKind::B {
            if let Some(node) = self.create_bus_device(&b, self.own_device_ports()) {
                devices.insert(b.node_base(), node);
            }
        }
        self.links.set_endpoint_route(Endpoint::ports(ENGINE_NODE, &bus_port_prefix(id)), bus_sink(&b), true);
        self.mixer_install_node(devices);
        self.reconcile();
    }

    /// `RemoveBus`: drops its routes, links and (B) its virtual microphone;
    /// the node is rebuilt without its ports. The last bus stays.
    fn mixer_remove_bus(&mut self, id: BusId) {
        if self.app.buses.len() <= 1 {
            tracing::warn!("remove bus {id}: the last bus stays");
            return;
        }
        let Some(pos) = self.app.buses.iter().position(|b| b.id == id) else { return };
        let b = self.app.buses.remove(pos);
        tracing::info!("remove bus {id} ({:?})", b.label);
        crate::net::bus_removed(&mut self.app.network, id);
        self.app.midi.remove_bus(id);
        for s in &mut self.app.strips {
            s.routes.remove(&id);
            s.sync_delay_ms.remove(&id);
        }
        self.bus_latency.borrow_mut().retain(|_, (bus, _)| *bus != id);
        self.links.clear_routes_from(&Endpoint::ports(ENGINE_NODE, &bus_port_prefix(id)));
        let mut devices = self.mixer.as_mut().map(|m| std::mem::take(&mut m.devices)).unwrap_or_default();
        devices.remove(&b.node_base()); // drops the virtual mic, if any
        self.mixer_install_node(devices);
        self.reconcile();
    }

    /// `RemoveStrip` (single-node engine).
    fn mixer_remove_strip(&mut self, id: StripId) {
        let Some(pos) = self.app.strips.iter().position(|s| s.id == id) else { return };
        let strip = self.app.strips.remove(pos);
        tracing::info!("remove strip {id} ({:?})", strip.label);
        // Its applications go back to the session manager's choice.
        self.app_strips.retain(|_, s| *s != id);
        self.app_pending.retain(|_, mv| mv.strip != id);
        self.stream_rules.strip_removed(id);
        self.app.midi.remove_strip(id);
        self.uis.retain(|(s, _), _| *s != id);
        self.links.clear_routes_into(&Endpoint::ports(ENGINE_NODE, &strip_port_prefix(id)));
        self.links.clear_routes_into(&Endpoint::ports(RETURN_NODE, &strip_port_prefix(id)));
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
                .filter_map(|(b, _)| bus_index(&self.app.buses, *b))
                .fold(0u32, |acc, i| acc | 1 << i);
            ctl.routes.store(bits, std::sync::atomic::Ordering::Relaxed);
            ctl.fx_bypass.store(s.fx_bypass, std::sync::atomic::Ordering::Relaxed);
        }
        for (b, ctl) in self.app.buses.iter().zip(&m.controls.buses) {
            ctl.gain.store(dsp::bus_gain(b.gain_db, b.mute));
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
        let plugin_ms: Vec<f32> = self.app.strips.iter().map(|s| s.plugin_latency_ms).collect();
        (sync_delays_all(&self.app.strips, &plugin_ms, &latency), latency)
    }

    /// Output sync: write every strip's per-bus send delay into the RT controls.
    fn mixer_sync_delays(&self) {
        let Some(m) = &self.mixer else { return };
        let rate = m.controls.rate.load(std::sync::atomic::Ordering::Relaxed);
        let (delays, _) = self.compute_sync_delays();
        for ((delays, ctl), s) in delays.iter().zip(&m.controls.strips).zip(&self.app.strips) {
            for (b, d) in self.app.buses.iter().zip(&ctl.delay) {
                let ms = delays.get(&b.id).copied().unwrap_or(0.0);
                d.store((ms * rate as f32 / 1000.0).round() as u32, std::sync::atomic::Ordering::Relaxed);
            }
            // The user plugins run on the front pair only: the other channels
            // of a surround strip wait as long as the plugins take.
            let side = (s.plugin_latency_ms * rate as f32 / 1000.0).round() as u32;
            ctl.side_delay.store(side, std::sync::atomic::Ordering::Relaxed);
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
                self.app
                    .buses
                    .iter()
                    .zip(&ctl.delay)
                    .map(|(b, d)| (b.id, d.load(std::sync::atomic::Ordering::Relaxed)))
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
        m.controls.analyzer.dyn_cin.drain();
        m.controls.analyzer.dyn_out.drain();
    }

    /// 30 Hz: levels around the dynamics of the analysed strip. Sent every
    /// tick (silence included) so the panel's level history keeps time.
    fn dynamics_frame(&mut self) -> Option<lm_protocol::DynamicsFrame> {
        let strip = self.analyzer_strip?;
        let m = self.mixer.as_ref()?;
        let [il, ir, ..] = m.controls.analyzer.dyn_in.drain();
        let [gl, gr, ..] = m.controls.analyzer.dyn_mid.drain();
        let [cl, cr, ..] = m.controls.analyzer.dyn_cin.drain();
        let [ol, or, ..] = m.controls.analyzer.dyn_out.drain();
        Some(lm_protocol::DynamicsFrame {
            strip,
            input_db: il.max(ir),
            gate_db: gl.max(gr),
            output_db: ol.max(or),
            comp_in_db: cl.max(cr),
        })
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

    /// Bind a playback stream and follow its Props (application volume) and
    /// its title (`media.name` in the node info).
    fn watch_stream(&mut self, registry: &pipewire::registry::RegistryRc, global: &pipewire::registry::GlobalObject<&pipewire::spa::utils::dict::DictRef>) {
        let Ok(node) = registry.bind::<Node, _>(global) else { return };
        let id = global.id;
        let store = self.stream_volume.clone();
        let dirty = self.stream_volume_dirty.clone();
        let (titles, dirty_t) = (self.stream_title.clone(), self.stream_volume_dirty.clone());
        let listener = node
            .add_listener_local()
            .info(move |info| {
                let Some(title) = info.props().and_then(|p| p.get("media.name")).filter(|t| !t.is_empty()) else { return };
                if titles.borrow().get(&id).map(String::as_str) != Some(title) {
                    titles.borrow_mut().insert(id, title.to_string());
                    dirty_t.set(true);
                }
            })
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
                target: crate::STATUS,
                "Audio-Engine: {} Hz, {} Frames ({:.1} ms), Takt von {}",
                rate,
                r.quantum,
                r.quantum as f64 * 1000.0 / rate.max(1) as f64,
                driver_name(r.driver)
            );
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
        } else if self.diag_ticks.is_multiple_of(10) && r.cycles > 0 {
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

    /// Device change on the mixer is a relink, not a module reload.
    fn mixer_relink_strip(&mut self, id: StripId) {
        let Some(strip) = self.app.strips.iter().find(|s| s.id == id).cloned() else { return };
        self.links.clear_routes_into(&Endpoint::ports(ENGINE_NODE, &strip_port_prefix(id)));
        self.links.clear_routes_into(&Endpoint::ports(RETURN_NODE, &strip_port_prefix(id)));
        if let Some(src) = strip_source(&strip) {
            self.links.set_endpoint_route(src, strip_input(&strip), true);
        }
        // To or from a program: the strip's inputs move between the nodes.
        if !self.node_ports_sync() {
            self.reconcile();
        }
    }

    fn mixer_relink_bus(&mut self, id: BusId) {
        let Some(b) = self.app.buses.iter().find(|b| b.id == id).cloned() else { return };
        let output = Endpoint::ports(ENGINE_NODE, &bus_port_prefix(id));
        // The old target goes; network senders on this bus stay.
        self.links.retain_routes(|(o, i)| o != &output || i.node.starts_with(crate::net::SEND_PREFIX));
        self.links.set_endpoint_route(output, bus_sink(&b), true);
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

    /// Single-node engine: the built-in effect parameters of strip `id`
    /// (`None` in filter-chain mode or for an unknown strip).
    fn mixer_strip_fx(&self, id: StripId) -> Option<&crate::mixer::fx::StripFxControls> {
        let m = self.mixer.as_ref()?;
        let idx = self.app.strips.iter().position(|s| s.id == id)?;
        m.controls.strips.get(idx).map(|c| &c.fx)
    }

    fn apply_gate(&self, strip: &StripState) {
        // No node yet: mixer_install_node publishes everything then.
        if let Some(fx) = self.mixer_strip_fx(strip.id) {
            fx.gate.publish(&fx::encode_gate(&strip.gate));
        }
    }

    /// Ducking (BUG-047): Werte und Ziele als Bitmaske der Kanal-Indizes
    /// dieses Knotens (Ziele ab Index 64 nehmen nicht teil).
    fn apply_duck(&self, strip: &StripState) {
        let Some(fx) = self.mixer_strip_fx(strip.id) else { return };
        let mask = strip
            .duck
            .targets
            .iter()
            .filter_map(|t| self.app.strips.iter().position(|s| s.id == *t))
            .filter(|i| *i < 64)
            .fold(0u64, |m, i| m | (1 << i));
        fx.duck_targets.store(mask, std::sync::atomic::Ordering::Relaxed);
        fx.duck.publish(&fx::encode_duck(&strip.duck));
    }

    fn apply_comp(&self, strip: &StripState) {
        // No node yet: mixer_install_node publishes everything then.
        if let Some(fx) = self.mixer_strip_fx(strip.id) {
            fx.comp.publish(&fx::encode_comp(&strip.comp));
        }
    }

    fn apply_limiter(&self, bus: &BusState) {
        // No node yet: mixer_install_node publishes everything then.
        if let Some(m) = &self.mixer {
            if let Some(ctl) = bus_index(&self.app.buses, bus.id).and_then(|i| m.controls.buses.get(i)) {
                ctl.limiter.publish(&fx::encode_limiter(&bus.limiter));
            }
        }
    }

    fn apply_upmix(&self, bus: &BusState) {
        // No node yet: mixer_install_node publishes everything then.
        if let Some(m) = &self.mixer {
            if let Some(ctl) = bus_index(&self.app.buses, bus.id).and_then(|i| m.controls.buses.get(i)) {
                ctl.upmix.publish(&fx::encode_upmix(&bus.upmix));
            }
        }
    }

    /// `SetStripLayout` / `SetBusLayout`. `None` = Auto, only where a device
    /// defines the format (hardware strips, A buses): the layout then follows
    /// the device (`apply_auto_layouts`). The node's ports follow the layout,
    /// so it is recreated; a virtual device is recreated in the new format.
    fn set_layout(&mut self, target: Target, choice: Option<ChannelLayout>) {
        let device = match target {
            Target::Strip { strip } => {
                let Some(s) = self.app.strips.iter().find(|s| s.id == strip) else { return };
                (s.kind == StripKind::Hardware).then(|| s.hw_key.clone()).map(|k| (k, PortDirection::Out))
            }
            Target::Bus { bus } => {
                let Some(b) = self.app.buses.iter().find(|b| b.id == bus) else { return };
                b.target_hw_key.clone().map(|k| (Some(k), PortDirection::In))
            }
        };
        let auto = choice.is_none();
        if auto && device.is_none() {
            tracing::warn!("{target:?}: Auto needs a hardware device; layout unchanged");
            return;
        }
        let flag = match target {
            Target::Strip { strip } => self.app.strips.iter_mut().find(|s| s.id == strip).map(|s| &mut s.layout_auto),
            Target::Bus { bus } => self.app.buses.iter_mut().find(|b| b.id == bus).map(|b| &mut b.layout_auto),
        };
        if let Some(f) = flag {
            if *f != auto {
                *f = auto;
                self.dirty = true;
            }
        }
        let layout = match choice {
            Some(l) => Some(l),
            None => device.and_then(|(key, dir)| key.and_then(|k| ports_layout(&self.model, &k, dir))),
        };
        if let Some(layout) = layout {
            if self.apply_layout(target, layout) {
                self.reinstall_node();
            }
        }
    }

    /// Sets the layout of a strip or bus and recreates its virtual device
    /// in that format (the streams playing into a virtual strip are moved
    /// back once it is there). The caller recreates the engine node. Returns
    /// whether anything changed.
    fn apply_layout(&mut self, target: Target, layout: ChannelLayout) -> bool {
        let changed = match target {
            Target::Strip { strip } => self.app.strips.iter_mut().find(|s| s.id == strip).map(|s| std::mem::replace(&mut s.layout, layout)),
            Target::Bus { bus } => self.app.buses.iter_mut().find(|b| b.id == bus).map(|b| std::mem::replace(&mut b.layout, layout)),
        };
        if changed.is_none_or(|old| old == layout) {
            return false;
        }
        tracing::info!("layout of {target:?} → {}", layout.label());
        self.dirty = true;
        match target {
            Target::Strip { strip } => {
                let Some(s) = self.app.strips.iter().find(|s| s.id == strip).cloned() else { return true };
                if s.kind != StripKind::Virtual {
                    return true;
                }
                // Streams playing into the device now: they come back to it.
                let name = s.node_base();
                let playing: Vec<u32> = self.model.node_by_name(&name).map_or(Vec::new(), |dev| {
                    let mut v: Vec<u32> = self
                        .model
                        .links
                        .values()
                        .filter(|l| l.input_node == dev.id)
                        .map(|l| l.output_node)
                        .filter(|id| self.model.nodes.get(id).is_some_and(|n| n.media_class.starts_with("Stream/Output/Audio")))
                        .collect();
                    v.sort_unstable();
                    v.dedup();
                    v
                });
                if let Some(m) = self.mixer.as_mut() {
                    m.devices.remove(&name); // destroy first, then recreate under the same name
                }
                if let Some(n) = self.create_strip_device(&s) {
                    if let Some(m) = self.mixer.as_mut() {
                        m.devices.insert(name, n);
                    }
                }
                for id in playing {
                    tracing::info!("stream {id}: back to strip {strip} after the format change");
                    self.app_pending.insert(id, AppMove { strip, attempts: 0, wait: APP_MOVE_FIRST_WAIT });
                }
            }
            Target::Bus { bus } => {
                let Some(b) = self.app.buses.iter().find(|b| b.id == bus).cloned() else { return true };
                if b.target_hw_key.is_some() {
                    return true;
                }
                // A recording app loses the microphone for a moment and is
                // moved by the session manager; there is no way to keep it.
                let name = b.node_base();
                if let Some(m) = self.mixer.as_mut() {
                    m.devices.remove(&name);
                }
                if let Some(n) = self.create_bus_device(&b, self.own_device_ports()) {
                    if let Some(m) = self.mixer.as_mut() {
                        m.devices.insert(name, n);
                    }
                }
            }
        }
        true
    }

    fn reinstall_node(&mut self) {
        if self.mixer.is_some() {
            let devices = self.mixer.as_mut().map(|m| std::mem::take(&mut m.devices)).unwrap_or_default();
            self.mixer_install_node(devices);
        }
    }

    /// 30 Hz: Auto layouts follow their device. A detected layout must hold
    /// for [`AUTO_LAYOUT_TICKS`] first: ports arrive one by one, and a 5.1
    /// device briefly looks like stereo. Returns whether anything changed.
    fn apply_auto_layouts(&mut self) -> bool {
        let mut wanted: Vec<(Target, ChannelLayout)> = Vec::new();
        for s in &self.app.strips {
            if s.layout_auto && s.kind == StripKind::Hardware {
                if let Some(l) = s.hw_key.as_deref().and_then(|k| ports_layout(&self.model, k, PortDirection::Out)) {
                    wanted.push((Target::Strip { strip: s.id }, l));
                }
            }
        }
        for b in &self.app.buses {
            if b.layout_auto {
                if let Some(l) = b.target_hw_key.as_deref().and_then(|k| ports_layout(&self.model, k, PortDirection::In)) {
                    wanted.push((Target::Bus { bus: b.id }, l));
                }
            }
        }
        let current = |e: &Self, t: Target| match t {
            Target::Strip { strip } => e.app.strips.iter().find(|s| s.id == strip).map(|s| s.layout),
            Target::Bus { bus } => e.app.buses.iter().find(|b| b.id == bus).map(|b| b.layout),
        };
        let mut seen = std::collections::HashSet::new();
        let mut apply = Vec::new();
        for (t, l) in wanted {
            let key = format!("{t:?}");
            seen.insert(key.clone());
            if current(self, t) == Some(l) {
                self.auto_layout_wait.remove(&key);
                continue;
            }
            let entry = self.auto_layout_wait.entry(key).or_insert((l, 0));
            if entry.0 != l {
                *entry = (l, 0);
            }
            entry.1 += 1;
            if entry.1 >= AUTO_LAYOUT_TICKS {
                apply.push((t, l));
            }
        }
        self.auto_layout_wait.retain(|k, _| seen.contains(k));
        let mut changed = false;
        for (t, l) in apply {
            self.auto_layout_wait.remove(&format!("{t:?}"));
            changed |= self.apply_layout(t, l);
        }
        if changed {
            self.reinstall_node();
        }
        changed
    }

    fn apply_eq(&self, strip: &StripState) {
        // No node yet: mixer_install_node publishes everything then.
        if let Some(fx) = self.mixer_strip_fx(strip.id) {
            fx.eq.publish(&fx::encode_eq(&strip.eq));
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
                self.mixer_sync();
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
                        self.mixer_sync();
                    }
                    Target::Bus { bus } => {
                        if let Some(b) = self.app.buses.iter_mut().find(|b| b.id == bus) {
                            b.mute = mute;
                        }
                        self.mixer_sync();
                    }
                }
                self.send_state();
            }
            EngineCommand::SetSolo { strip, solo } => {
                // Solo wirkt wie ein Radioknopf (BUG-038): höchstens ein Kanal.
                for s in &mut self.app.strips {
                    if s.id == strip {
                        s.solo = solo;
                    } else if solo {
                        s.solo = false;
                    }
                }
                self.mixer_sync();
                self.send_state();
            }
            EngineCommand::SetRoute { strip, bus, on } => {
                if let Some(s) = self.app.strips.iter_mut().find(|s| s.id == strip) {
                    s.routes.insert(bus, on);
                }
                // Routing is the matrix inside lm.engine, not links.
                self.mixer_sync();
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
            EngineCommand::SetDuckParams { strip, mut params } => {
                params.targets.retain(|t| *t != strip);
                params.targets.sort_unstable();
                params.targets.dedup();
                let mut targets_changed = false;
                if let Some(s) = self.app.strips.iter_mut().find(|s| s.id == strip) {
                    targets_changed = s.duck.targets != params.targets;
                    s.duck = params;
                }
                if let Some(s) = self.app.strips.iter().find(|s| s.id == strip) {
                    self.apply_duck(s);
                }
                // Regler senden kein `State` (wie Gate/Kompressor), eine neue
                // Zielauswahl schon.
                if targets_changed {
                    self.send_state();
                } else {
                    self.dirty = true;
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
                self.mixer_relink_strip(strip);
                self.send_state();
            }
            EngineCommand::SetStripLabel { strip, label } => {
                self.rename_strip(strip, &label);
                self.send_state();
            }
            EngineCommand::SetBusLabel { bus, label } => {
                self.rename_bus(bus, &label);
                self.send_state();
            }
            EngineCommand::SetStripLayout { strip, layout } => {
                self.set_layout(Target::Strip { strip }, layout);
                self.send_state();
            }
            EngineCommand::SetBusLayout { bus, layout } => {
                self.set_layout(Target::Bus { bus }, layout);
                self.send_state();
            }
            EngineCommand::SetBusUpmix { bus, params } => {
                if let Some(b) = self.app.buses.iter_mut().find(|b| b.id == bus) {
                    b.upmix = params;
                    self.dirty = true;
                }
                if let Some(b) = self.app.buses.iter().find(|b| b.id == bus) {
                    self.apply_upmix(b);
                }
            }
            EngineCommand::MoveStreams { streams, strip, remember } => {
                if remember {
                    self.move_streams(&streams, strip);
                } else {
                    // One stream out of its group: the application keeps its
                    // place; the stream (and its successors) gets a rule.
                    for &id in &streams {
                        self.app_pending.remove(&id);
                        self.fresh_streams.remove(&id);
                        self.app_release.remove(&id);
                        let Some(n) = self.model.nodes.get(&id) else { continue };
                        let app = app_key(n);
                        let title = self.stream_title.borrow().get(&id).cloned();
                        let home = self.app_strips.get(&app).copied();
                        self.stream_rules.moved(&app, id, title.as_deref(), strip, home);
                    }
                    self.move_streams_to(&streams, strip);
                }
            }
            EngineCommand::SetAnalyzer { strip } => {
                self.analyzer_strip = strip;
                self.apply_analyzer();
            }
            EngineCommand::SetStreamVolume { streams, volume } => {
                self.set_stream_volume(&streams, volume);
            }
            EngineCommand::SetStripSync { strip, on } => {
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
                self.mixer_add_strip(kind);
                self.send_state();
            }
            EngineCommand::RemoveStrip { strip } => {
                // Kein Kanal senkt den entfernten mehr ab (seine ID kann ein
                // neuer Kanal später wieder bekommen).
                for s in &mut self.app.strips {
                    s.duck.targets.retain(|t| *t != strip);
                }
                self.mixer_remove_strip(strip);
                self.send_state();
            }
            EngineCommand::AddBus { kind } => {
                self.mixer_add_bus(kind);
                self.send_state();
            }
            EngineCommand::RemoveBus { bus } => {
                self.mixer_remove_bus(bus);
                self.send_state();
            }
            EngineCommand::SetBusTarget { bus, hw_key } => {
                if let Some(b) = self.app.buses.iter_mut().find(|b| b.id == bus) {
                    if b.target_hw_key.is_none() {
                        return; // B buses are virtual sources; no target to set
                    }
                    b.target_hw_key = Some(hw_key);
                }
                self.mixer_relink_bus(bus);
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
            EngineCommand::ListPlugins => {
                if self.host.is_some() || self.clap.is_some() {
                    let _ = self.evt_tx.send(EngineEvent::PluginCatalog(self.catalog.clone()));
                }
            }
            EngineCommand::AddPlugin { strip, uri, index } => self.add_plugin(strip, &uri, index),
            EngineCommand::RemovePlugin { strip, slot } => {
                if let Some(s) = self.app.strips.iter_mut().find(|s| s.id == strip) {
                    if crate::plugins::remove(&mut s.plugins, slot) {
                        if self.close_plugin_ui(strip, slot) {
                            let _ = self.evt_tx.send(EngineEvent::PluginUi { strip, slot, open: false });
                        }
                        if !self.node_ports_sync() {
                            self.build_inserts(strip);
                            self.insert_routes_sync();
                        }
                        self.send_state();
                    }
                }
            }
            EngineCommand::MoveChainItem { strip, item, index } => {
                let Some(s) = self.app.strips.iter_mut().find(|s| s.id == strip) else { return };
                let Some((chain, order)) = crate::plugins::move_in_chain(&s.chain, &s.plugins, item, index) else { return };
                s.chain = chain;
                let before: Vec<u32> = s.plugins.iter().map(|p| p.slot_id).collect();
                if before != order {
                    crate::plugins::reorder(&mut s.plugins, &order);
                    self.build_inserts(strip); // publishes the order too
                } else {
                    self.publish_order(strip);
                }
                self.send_state();
            }
            EngineCommand::MovePlugin { strip, slot, index } => {
                if let Some(s) = self.app.strips.iter_mut().find(|s| s.id == strip) {
                    if crate::plugins::move_to(&mut s.plugins, slot, index) {
                        self.build_inserts(strip);
                        self.send_state();
                    }
                }
            }
            EngineCommand::SetPluginEnabled { strip, slot, enabled } => {
                let Some(s) = self.app.strips.iter_mut().find(|s| s.id == strip) else { return };
                let Some(p) = crate::plugins::find_mut(&mut s.plugins, slot) else { return };
                p.enabled = enabled;
                let missing = p.missing;
                if let Some(live) = self.live_slot(strip, slot) {
                    live.flags.fault.store(false, std::sync::atomic::Ordering::Relaxed);
                    live.flags.enabled.store(enabled, std::sync::atomic::Ordering::Relaxed);
                } else if enabled && !missing {
                    // Not instantiated (safe start): build the chain with it.
                    self.build_inserts(strip);
                }
                self.send_state();
            }
            EngineCommand::SwitchProfile { name } => self.cmd_switch_profile(&name),
            EngineCommand::NewProfile { name } => self.cmd_new_profile(&name),
            EngineCommand::CopyProfile { from, to } => self.cmd_copy_profile(&from, &to),
            EngineCommand::RenameProfile { from, to } => self.cmd_rename_profile(&from, &to),
            EngineCommand::DeleteProfile { name } => self.cmd_delete_profile(&name),
            EngineCommand::SaveFxPreset { strip, name } => self.save_fx_preset(strip, &name),
            EngineCommand::LoadFxPreset { strip, name } => self.load_fx_preset(strip, &name),
            EngineCommand::RenameFxPreset { from, to } => self.rename_fx_preset(&from, &to),
            EngineCommand::DeleteFxPreset { name } => self.delete_fx_preset(&name),
            EngineCommand::SetFxPresetInSwitcher { name, shown } => self.set_fx_preset_in_switcher(&name, shown),
            EngineCommand::SetNetworkEnabled { .. }
            | EngineCommand::AddVbanSend { .. }
            | EngineCommand::UpdateVbanSend { .. }
            | EngineCommand::RemoveVbanSend { .. }
            | EngineCommand::AddVbanReceiver
            | EngineCommand::UpdateVbanReceiver { .. }
            | EngineCommand::RemoveVbanReceiver { .. } => self.cmd_network(&cmd),
            EngineCommand::SetPluginFormat { format, on } => self.set_plugin_format(format, on),
            EngineCommand::RescanPlugins { format } => {
                if self.app.plugin_formats.contains(&format) {
                    self.start_scan(format, true);
                    self.publish_state();
                }
            }
            EngineCommand::DismissPluginsSafeMode => {
                if self.app.plugins_safe_mode {
                    self.app.plugins_safe_mode = false;
                    self.send_state();
                }
            }
            EngineCommand::SetPluginParam { strip, slot, symbol, value } => {
                let Some(s) = self.app.strips.iter_mut().find(|s| s.id == strip) else { return };
                let Some(p) = crate::plugins::find_mut(&mut s.plugins, slot) else { return };
                if !value.is_finite() {
                    return;
                }
                p.params.insert(symbol.clone(), value);
                if let Some(live) = self.live_slot(strip, slot) {
                    live.params.set(&symbol, value);
                }
                if let Some(ui) = self.uis.get(&(strip, slot)) {
                    ui.set(&symbol, value);
                }
                // No State echo, like gains: the panel is optimistic.
                self.dirty = true;
            }
            EngineCommand::ResetPlugin { strip, slot } => {
                let Some(s) = self.app.strips.iter_mut().find(|s| s.id == strip) else { return };
                let Some(p) = crate::plugins::find_mut(&mut s.plugins, slot) else { return };
                p.params.clear();
                let uri = p.uri.clone();
                if let Some(info) = self.catalog.iter().find(|i| i.uri == uri) {
                    let live = self.live_slot(strip, slot);
                    let ui = self.uis.get(&(strip, slot));
                    for param in &info.params {
                        if let Some(live) = live {
                            live.params.set(&param.symbol, param.default);
                        }
                        if let Some(ui) = ui {
                            ui.set(&param.symbol, param.default);
                        }
                    }
                }
                self.send_state();
            }
            EngineCommand::SetMidiEnabled { .. }
            | EngineCommand::MidiLearn { .. }
            | EngineCommand::SetMidiSoftTakeover { .. }
            | EngineCommand::UpdateMidiBinding { .. }
            | EngineCommand::RemoveMidiBinding { .. }
            | EngineCommand::ClearMidiBindings { .. } => self.cmd_midi(cmd),
            EngineCommand::SetFxBypass { strip, bypass } => {
                if let Some(s) = self.app.strips.iter_mut().find(|s| s.id == strip) {
                    s.fx_bypass = bypass;
                }
                self.mixer_sync();
                self.send_state();
            }
            EngineCommand::AddExternalInsert { strip, index } => self.add_external_insert(strip, index),
            EngineCommand::SetExternalInsert { strip, slot, send_to, return_from } => {
                self.set_external_insert(strip, slot, send_to, return_from)
            }
            EngineCommand::SetExternalLatency { strip, slot, latency_ms } => self.set_external_latency(strip, slot, latency_ms),
            EngineCommand::MeasureExternalLatency { strip, slot } => self.measure_external_latency(strip, slot),
            EngineCommand::OpenPluginUi { strip, slot } => self.open_plugin_ui(strip, slot),
            EngineCommand::ClosePluginUi { strip, slot } => {
                if self.close_plugin_ui(strip, slot) {
                    let _ = self.evt_tx.send(EngineEvent::PluginUi { strip, slot, open: false });
                }
            }
            EngineCommand::Shutdown => unreachable!("handled by caller"),
        }
    }

    fn apply_default_output(&mut self, on: bool) {
        if on {
            self.app_release.clear();
        } else {
            self.release_default_streams("default output off");
        }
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
            self.restore_default_sink();
        }
        self.app.take_default_output = on;
        if on {
            // Applications already playing: onto their assigned strips.
            let streams: Vec<u32> = self.model.nodes.keys().copied().collect();
            for id in streams {
                self.queue_app_move(id);
            }
        }
    }

    /// Restore the remembered hardware default, or clear it so the session
    /// manager picks the best available device.
    fn restore_default_sink(&self) {
        let Some((md, _)) = &self.metadata else { return };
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

    /// Quitting with DEFAULT OUT on: hand the streams and the default output
    /// back as switching it off would, but keep the setting (the profile is
    /// already saved); the next start takes them over again.
    /// `true` if something was sent (then the caller waits for a `core.sync`
    /// before quitting: metadata writes still queued are lost at exit).
    fn hand_back_default_output(&mut self) -> bool {
        if !self.app.take_default_output || self.metadata.is_none() {
            return false;
        }
        self.release_default_streams("quitting");
        self.restore_default_sink();
        true
    }

    /// Last step of `Shutdown`: graph, plugins and modules go while the core
    /// is still connected, so no lm.* node outlives us even briefly.
    fn teardown(&mut self) {
        self.uis.clear();
        self.clap_uis.clear();
        if let Some(c) = self.clap.as_mut() {
            c.close_all_windows();
        }
        self.net_modules.clear();
        self.net_guards.clear();
        self.midi_node = None;
        self.mixer = None;
        // Plugins are freed (also the chains a mailbox still held):
        // from here on a crash is not theirs.
        self.live_inserts.clear();
        self.insert_queue.clear();
        // CLAP instances live in their host: freed now that no chain
        // holds them.
        if let Some(c) = self.clap.as_mut() {
            c.collect();
        }
        self.clap = None;
        if self.marker_set {
            crate::persist::set_plugins_marker(false);
        }
    }

    /// DEFAULT OUT off: the user's strip assignments no longer count. Every
    /// stream playing into a virtual strip gets its `target.object` cleared
    /// (-1), so it follows the restored default again (BUG-027). A stream
    /// that has a target – written by us, by a desktop's volume applet or by
    /// WirePlumber's `state-stream` restoring the app's last move – follows
    /// no default change; -1 also clears WirePlumber's stored target.
    fn release_default_streams(&mut self, why: &str) {
        self.app_pending.clear();
        self.fresh_streams.clear();
        let ids: Vec<u32> = self
            .app
            .strips
            .iter()
            .filter(|s| s.kind == StripKind::Virtual)
            .flat_map(|s| streams_into(&self.model, &s.node_base()))
            .collect();
        for id in ids {
            self.release_stream(id, why);
        }
    }

    /// Clear a stream's target: it follows the default output again.
    fn release_stream(&self, id: u32, why: &str) {
        let Some((md, _)) = &self.metadata else { return };
        let app = self.model.nodes.get(&id).map(app_key).unwrap_or_default();
        tracing::info!(target: "lm_diag", "{why}: stream {id} ({app}) follows the default again");
        md.set_property(id, "target.object", Some("Spa:Id"), Some("-1"));
        md.set_property(id, "target.node", Some("Spa:Id"), Some("-1"));
    }

    /// 30 Hz, DEFAULT OUT off: a watched new stream (`app_release`) that
    /// lands on a virtual strip – WirePlumber restored the target we set while
    /// DEFAULT OUT was on – is released.
    fn release_restored_streams(&mut self) {
        if self.app_release.is_empty() {
            return;
        }
        let sinks: Vec<u32> = self
            .app
            .strips
            .iter()
            .filter(|s| s.kind == StripKind::Virtual)
            .filter_map(|s| self.model.node_by_name(&s.node_base()).map(|n| n.id))
            .collect();
        let mut release = Vec::new();
        let model = &self.model;
        self.app_release.retain(|&id, ticks| {
            if !model.nodes.contains_key(&id) {
                return false;
            }
            if model.links.values().any(|l| l.output_node == id && sinks.contains(&l.input_node)) {
                release.push(id);
                return false;
            }
            *ticks += 1;
            *ticks < APP_RELEASE_TICKS
        });
        for id in release {
            self.release_stream(id, "restored target while default output is off");
        }
    }

    // ---- metering -----------------------------------------------------------

    fn meter_frame(&mut self) -> lm_protocol::MeterFrame {
        self.seq = self.seq.wrapping_add(1);
        let Some(m) = &self.mixer else {
            return lm_protocol::MeterFrame { seq: self.seq, ..Default::default() };
        };
        // Order: app.strips, app.buses.
        let (strips, strip_extra) = m.controls.strips.iter().map(|c| c.meter.drain_layout(c.layout.channels())).unzip();
        let (buses, bus_extra) = m.controls.buses.iter().map(|c| c.meter.drain_layout(c.layout.channels())).unzip();
        lm_protocol::MeterFrame { seq: self.seq, strips, buses, strip_extra, bus_extra }
    }
}

// ---- user plugins (docs/PlanEigenePlugins.md) --------------------------------

/// Samples of silence a new plugin must turn into finite output before it is
/// inserted.
const PROBE_LEN: usize = 256;

impl Engine {
    /// Graph rate for instantiating plugins: what the RT callback last saw,
    /// else 48 kHz (the node has not run yet).
    fn graph_rate(&self) -> u32 {
        let rt = self.mixer.as_ref().map_or(0, |m| m.controls.rate.load(std::sync::atomic::Ordering::Relaxed));
        if rt > 0 { rt } else { 48_000 }
    }

    /// At start, after the profile is loaded: a marker left behind means the
    /// last run ended uncleanly while plugins were loaded. Switch them all
    /// off (saved so), load them only when switched on, tell the GUI.
    fn check_plugins_marker(&mut self) {
        let marker = crate::persist::plugins_marker();
        if !marker.exists() {
            return;
        }
        crate::persist::set_plugins_marker(false);
        let mut any = false;
        for p in self.app.strips.iter_mut().flat_map(|s| s.plugins.iter_mut()) {
            any |= p.enabled;
            p.enabled = false;
        }
        if any {
            tracing::warn!("{} left over: last run ended uncleanly, user plugins switched off", marker.display());
            self.safe_start = true;
            self.app.plugins_safe_mode = true;
            self.dirty = true;
        }
    }

    fn live_slot(&self, strip: StripId, slot: u32) -> Option<&LiveSlot> {
        self.live_inserts.get(&strip)?.iter().find(|l| l.slot_id == slot)
    }

    fn plugin_error(&self, strip: StripId, slot: Option<u32>, message: String) {
        tracing::warn!("plugin on strip {strip}: {message}");
        let _ = self.evt_tx.send(EngineEvent::PluginError { strip, slot, message });
    }

    /// `OpenPluginUi`: the plugin's own X11 window, with the current values.
    /// A second open of the same slot keeps the window that is there.
    fn open_plugin_ui(&mut self, strip: StripId, slot: u32) {
        if self.uis.contains_key(&(strip, slot)) || self.clap_uis.contains_key(&(strip, slot)) {
            return;
        }
        let Some(s) = self.app.strips.iter().find(|s| s.id == strip) else { return };
        let Some(p) = s.plugins.iter().find(|p| p.slot_id == slot) else { return };
        let title = format!("{} – {}", p.name, s.label);
        if PluginFormat::of_uri(&p.uri) == PluginFormat::Clap {
            let name = p.name.clone();
            let key = match self.live_slot(strip, slot).map(|l| &l.state) {
                Some(SlotState::Clap(key)) => *key,
                _ => return self.plugin_error(strip, Some(slot), tr!("{name} is not running.", name = name)),
            };
            let Some(clap) = self.clap.as_mut() else { return };
            tracing::info!("strip {strip}: open CLAP window of slot {slot}");
            match clap.open_window(key, &title) {
                Ok(()) => {
                    self.clap_uis.insert((strip, slot), key);
                    let _ = self.evt_tx.send(EngineEvent::PluginUi { strip, slot, open: true });
                }
                Err(e) => self.plugin_error(strip, Some(slot), tr!("Plugin window: {reason}", reason = e)),
            }
            return;
        }
        let Some(host) = &self.host else { return };
        let Some(mut ui) = host.ui_info(&p.uri) else {
            return self.plugin_error(strip, Some(slot), tr!("{name} has no window of its own.", name = p.name));
        };
        let info = self.catalog.iter().find(|i| i.uri == p.uri);
        let values: Vec<(String, f32)> = info
            .map(|i| i.params.iter().map(|q| (q.symbol.clone(), p.params.get(&q.symbol).copied().unwrap_or(q.default))).collect())
            .unwrap_or_default();
        tracing::info!("strip {strip}: open UI of slot {slot} ({})", ui.ui_uri);
        ui.sample_rate = f64::from(self.graph_rate());
        let lv2 = match self.live_slot(strip, slot).map(|l| &l.params) {
            Some(SlotParams::Lv2(p)) => Some(p),
            _ => None,
        };
        let link = lv2.map(|p| p.ui_link());
        let direct = lv2.map(|p| p.direct());
        self.uis.insert((strip, slot), lm_host::ui::open(ui, title, values, link, direct));
        let _ = self.evt_tx.send(EngineEvent::PluginUi { strip, slot, open: true });
    }

    /// Close a slot's window, whatever format; true if one was open.
    fn close_plugin_ui(&mut self, strip: StripId, slot: u32) -> bool {
        if let Some(key) = self.clap_uis.remove(&(strip, slot)) {
            if let Some(clap) = self.clap.as_mut() {
                clap.close_window(key);
            }
            return true;
        }
        self.uis.remove(&(strip, slot)).is_some()
    }

    /// 30 Hz: values the user moved in plugin windows, closed windows.
    fn ui_tick(&mut self) {
        let mut writes = Vec::new();
        let mut closed = Vec::new();
        for (&(strip, slot), ui) in &self.uis {
            while let Some(m) = ui.try_recv() {
                match m {
                    lm_host::ui::FromUi::Write { symbol, value } => writes.push((strip, slot, symbol, value)),
                    lm_host::ui::FromUi::Closed(reason) => {
                        closed.push((strip, slot, reason));
                        break;
                    }
                }
            }
        }
        self.apply_plugin_writes(writes);
        for (strip, slot, reason) in closed {
            self.uis.remove(&(strip, slot));
            if let Some(r) = reason {
                self.plugin_error(strip, Some(slot), tr!("Plugin window: {reason}", reason = r));
            }
            let _ = self.evt_tx.send(EngineEvent::PluginUi { strip, slot, open: false });
        }
    }

    /// Values a plugin or its window changed: into the slot (saved), to the
    /// running instance (LV2 windows write through us) and to the GUI.
    fn apply_plugin_writes(&mut self, writes: Vec<(StripId, u32, String, f32)>) {
        for (strip, slot, symbol, value) in writes {
            let Some(s) = self.app.strips.iter_mut().find(|s| s.id == strip) else { continue };
            let Some(p) = crate::plugins::find_mut(&mut s.plugins, slot) else { continue };
            if p.params.get(&symbol) == Some(&value) {
                continue; // the window echoing what we sent it
            }
            p.params.insert(symbol.clone(), value);
            if let Some(live) = self.live_slot(strip, slot) {
                live.params.set(&symbol, value);
            }
            self.dirty = true;
            let _ = self.evt_tx.send(EngineEvent::PluginParam { strip, slot, symbol, value });
        }
    }

    /// ~100 Hz while a CLAP plugin needs it: its main-thread callbacks,
    /// timers, file descriptors and window.
    fn clap_pump(&mut self) {
        let Some(clap) = self.clap.as_mut() else { return };
        for ev in clap.pump() {
            let lm_host::clap::ClapEvent::WindowClosed(key, reason) = ev;
            let Some(&(strip, slot)) = self.clap_uis.iter().find(|(_, k)| **k == key).map(|(id, _)| id) else { continue };
            self.clap_uis.remove(&(strip, slot));
            if let Some(r) = reason {
                self.plugin_error(strip, Some(slot), tr!("Plugin window: {reason}", reason = r));
            }
            let _ = self.evt_tx.send(EngineEvent::PluginUi { strip, slot, open: false });
        }
    }

    /// Whether the pump timer should run.
    fn clap_wants_pump(&self) -> bool {
        self.clap.as_ref().is_some_and(|c| c.wants_pump())
    }

    /// 30 Hz: CLAP plugins' own parameter changes, restart requests, freeing
    /// instances whose chain is gone.
    fn clap_tick(&mut self) {
        let Some(clap) = self.clap.as_mut() else { return };
        clap.collect();
        let restarts = clap.take_restarts();
        let mut writes = Vec::new();
        let mut rebuild = Vec::new();
        for (&strip, slots) in &self.live_inserts {
            for l in slots {
                if let SlotParams::Clap(p) = &l.params {
                    writes.extend(p.take_plugin_writes().into_iter().map(|(sym, v)| (strip, l.slot_id, sym, v)));
                }
                if let SlotState::Clap(key) = &l.state {
                    if restarts.contains(key) && !rebuild.contains(&strip) {
                        rebuild.push(strip);
                    }
                }
            }
        }
        self.apply_plugin_writes(writes);
        for strip in rebuild {
            tracing::info!("strip {strip}: a CLAP plugin asked for a restart");
            if self.build_inserts(strip) {
                self.send_state();
            }
        }
    }

    /// Start the plugin scan of `format` on a background thread (unless one
    /// runs). `fresh`: forget what the last scans remembered (CLAP cache and
    /// blocked list).
    fn start_scan(&mut self, format: PluginFormat, fresh: bool) {
        if self.app.plugin_scanning.contains(&format) {
            return;
        }
        match format {
            PluginFormat::Lv2 => {
                let (tx, rx) = mpsc::channel();
                let spawned = std::thread::Builder::new().name("lm-lv2-scan".into()).spawn(move || {
                    let t = std::time::Instant::now();
                    // The catalog reads every port of every plugin: here (or in
                    // the scan process), not on the engine thread, whose 30 Hz
                    // tick must not stall.
                    let (host, catalog) = crate::plugin_scan::scan_lv2();
                    tracing::info!("LV2 scan done in {:.1} s", t.elapsed().as_secs_f32());
                    let _ = tx.send((host, catalog));
                });
                if spawned.is_err() {
                    return;
                }
                self.host_rx = Some(rx);
            }
            PluginFormat::Clap => {
                let (tx, rx) = mpsc::channel();
                let spawned = std::thread::Builder::new().name("lm-clap-scan".into()).spawn(move || {
                    let t = std::time::Instant::now();
                    if fresh {
                        crate::plugin_scan::clap_cache().clear();
                    }
                    let result = crate::plugin_scan::scan_clap();
                    tracing::info!("CLAP scan done in {:.1} s", t.elapsed().as_secs_f32());
                    let _ = tx.send(result);
                });
                if spawned.is_err() {
                    return;
                }
                self.clap_rx = Some(rx);
            }
        }
        self.app.plugin_scanning.push(format);
    }

    /// Drop what a switched-off format (or a newer scan) left behind once none
    /// of its plugins exists any more, and give the memory back.
    fn release_idle_hosts(&mut self) {
        let before = self.retired_hosts.len();
        self.retired_hosts.retain(|h| h.in_use());
        let mut freed = self.retired_hosts.len() != before;
        let formats = &self.app.plugin_formats;
        if !formats.contains(&PluginFormat::Lv2)
            && self.host_rx.is_none()
            && self.host.as_ref().is_some_and(|h| !h.in_use())
        {
            self.host = None;
            self.lv2_catalog.clear();
            tracing::info!(target: crate::STATUS, "Plugins: LV2-Host freigegeben");
            freed = true;
        }
        if !formats.contains(&PluginFormat::Clap)
            && self.clap_rx.is_none()
            && self.clap.as_ref().is_some_and(|c| c.is_idle())
            && self.clap_uis.is_empty()
        {
            self.clap = None;
            self.clap_catalog.clear();
            tracing::info!(target: crate::STATUS, "Plugins: CLAP-Host freigegeben");
            freed = true;
        }
        if freed {
            lm_host::release_free_memory();
        }
    }

    /// 30 Hz: pick up finished scans.
    fn scan_tick(&mut self) {
        let mut done = false;
        if let Some((host, catalog)) = self.host_rx.as_ref().and_then(|rx| rx.try_recv().ok()) {
            self.host_rx = None;
            self.app.plugin_scanning.retain(|f| *f != PluginFormat::Lv2);
            tracing::info!(
                target: crate::STATUS,
                "Plugins: {} LV2-Plugins gefunden, {} in Kanälen nutzbar",
                catalog.len(),
                catalog.iter().filter(|p| p.compatible).count()
            );
            if let Some(old) = self.host.replace(host) {
                self.retired_hosts.push(old);
            }
            self.lv2_catalog = catalog;
            done = true;
        }
        if let Some(result) = self.clap_rx.as_ref().and_then(|rx| rx.try_recv().ok()) {
            self.clap_rx = None;
            self.app.plugin_scanning.retain(|f| *f != PluginFormat::Clap);
            tracing::info!(
                target: crate::STATUS,
                "Plugins: {} CLAP-Plugins gefunden, {} in Kanälen nutzbar",
                result.plugins.len(),
                result.plugins.iter().filter(|p| p.compatible).count()
            );
            for b in &result.blocked {
                tracing::warn!(target: crate::STATUS, "CLAP: {} übersprungen (Absturz beim letzten Scan)", b.display());
            }
            match self.clap.as_mut() {
                Some(c) => c.update(&result),
                None => self.clap = Some(lm_host::clap::ClapHost::new(&result)),
            }
            self.app.plugin_blocked = result.blocked.iter().map(|p| p.display().to_string()).collect();
            self.clap_catalog = result.plugins;
            done = true;
        }
        if done {
            self.merge_catalog();
            let _ = self.evt_tx.send(EngineEvent::PluginCatalog(self.catalog.clone()));
            self.rebuild_all_inserts();
            self.publish_state(); // `missing` flags are known now
        }
    }

    /// `catalog` = the catalogs of the formats switched on, by name.
    fn merge_catalog(&mut self) {
        let formats = &self.app.plugin_formats;
        let mut all: Vec<PluginInfo> = Vec::new();
        if formats.contains(&PluginFormat::Lv2) {
            all.extend(self.lv2_catalog.iter().cloned());
        }
        if formats.contains(&PluginFormat::Clap) {
            all.extend(self.clap_catalog.iter().cloned());
        }
        all.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()).then_with(|| a.uri.cmp(&b.uri)));
        self.catalog = all;
    }

    /// `SetPluginFormat`: switch a plugin format (its host) on or off.
    /// Switched off, its plugins leave the chains (they stay in the profile
    /// and pass audio); the host is dropped once none of its plugins exists
    /// any more (`release_idle_hosts`).
    fn set_plugin_format(&mut self, format: PluginFormat, on: bool) {
        if self.app.plugin_formats.contains(&format) == on {
            return;
        }
        tracing::info!(target: crate::STATUS, "Plugins: {} {}", format.label(), if on { "an" } else { "aus" });
        if on {
            self.app.plugin_formats.push(format);
            self.app.plugin_formats.sort();
            let loaded = match format {
                PluginFormat::Lv2 => self.host.is_some(),
                PluginFormat::Clap => self.clap.is_some(),
            };
            if !loaded {
                self.start_scan(format, false);
            }
        } else {
            self.app.plugin_formats.retain(|f| *f != format);
            let open: Vec<(StripId, u32)> = self
                .app
                .strips
                .iter()
                .flat_map(|s| s.plugins.iter().map(move |p| (s.id, p)))
                .filter(|(_, p)| PluginFormat::of_uri(&p.uri) == format)
                .map(|(id, p)| (id, p.slot_id))
                .collect();
            for (strip, slot) in open {
                if self.close_plugin_ui(strip, slot) {
                    let _ = self.evt_tx.send(EngineEvent::PluginUi { strip, slot, open: false });
                }
            }
        }
        self.merge_catalog();
        let _ = self.evt_tx.send(EngineEvent::PluginCatalog(self.catalog.clone()));
        self.rebuild_all_inserts();
        self.dirty = true;
        self.send_state();
    }

    /// `AddPlugin`: only compatible plugins from the catalog.
    fn add_plugin(&mut self, strip: StripId, uri: &str, index: Option<usize>) {
        let format = PluginFormat::of_uri(uri);
        let ready = match format {
            PluginFormat::Lv2 => self.host.is_some(),
            PluginFormat::Clap => self.clap.is_some(),
        };
        if !ready || !self.app.plugin_formats.contains(&format) {
            return self.plugin_error(strip, None, tr!("The plugin list is still loading.").into());
        }
        let Some(info) = self.catalog.iter().find(|i| i.uri == uri) else {
            return self.plugin_error(strip, None, tr!("Plugin not installed: {uri}", uri = uri));
        };
        if !info.compatible {
            let why = info.reason.clone().unwrap_or_default();
            return self.plugin_error(strip, None, tr!("{name} does not fit into a channel: {reason}", name = info.name, reason = why));
        }
        let name = info.name.clone();
        let Some(s) = self.app.strips.iter_mut().find(|s| s.id == strip) else { return };
        let slot = lm_protocol::PluginSlot {
            slot_id: crate::plugins::next_slot_id(&s.plugins),
            uri: uri.to_string(),
            name,
            enabled: true,
            params: BTreeMap::new(),
            missing: false,
            state: None,
            external: None,
        };
        tracing::info!("strip {strip}: add plugin {uri} as slot {}", slot.slot_id);
        crate::plugins::insert(&mut s.plugins, slot, index);
        self.build_inserts(strip);
        self.send_state();
    }

    /// `AddExternalInsert`: one per strip. The node gets the strip's
    /// `insert.<id>.*` ports, so it is recreated.
    fn add_external_insert(&mut self, strip: StripId, index: Option<usize>) {
        let Some(s) = self.app.strips.iter_mut().find(|s| s.id == strip) else { return };
        if s.plugins.iter().any(|p| p.is_external()) {
            return self.plugin_error(strip, None, tr!("A channel has only one external insert.").into());
        }
        let slot = lm_protocol::PluginSlot::external(crate::plugins::next_slot_id(&s.plugins), tr!("External insert"));
        tracing::info!("strip {strip}: add external insert as slot {}", slot.slot_id);
        crate::plugins::insert(&mut s.plugins, slot, index);
        self.node_ports_sync();
        self.send_state();
    }

    /// Recreate the engine node when the strips with an external insert or
    /// with a program as source changed (its ports are fixed); otherwise
    /// nothing. True when it was recreated.
    fn node_ports_sync(&mut self) -> bool {
        let Some(m) = &self.mixer else { return false };
        let differs = self.app.strips.iter().zip(&m.controls.strips).any(|(s, c)| {
            c.external != s.plugins.iter().any(|p| p.is_external()) || c.returned != strip_returned(s)
        });
        if !differs {
            return false;
        }
        tracing::info!("external inserts / program sources changed: recreating {ENGINE_NODE}");
        let devices = self.mixer.as_mut().map(|m| std::mem::take(&mut m.devices)).unwrap_or_default();
        self.mixer_install_node(devices);
        self.reconcile();
        true
    }

    /// Routes of every external insert: send → the chosen program's inputs,
    /// its outputs → return. Slots without a choice are patched by hand.
    fn insert_routes_sync(&mut self) {
        let is_insert = |e: &Endpoint| (e.node == ENGINE_NODE || e.node == RETURN_NODE) && e.port_prefix.starts_with("insert.");
        self.links.retain_routes(|(o, i)| !is_insert(o) && !is_insert(i));
        let mut routes = Vec::new();
        for s in &self.app.strips {
            for e in s.plugins.iter().filter(|p| p.is_external()).filter_map(|p| p.external.as_ref()) {
                if let Some(to) = &e.send_to {
                    routes.push((Endpoint::ports(ENGINE_NODE, &insert_send_prefix(s.id)), Endpoint::node(to)));
                }
                if let Some(from) = &e.return_from {
                    routes.push((Endpoint::node(from), Endpoint::ports(RETURN_NODE, &insert_return_prefix(s.id))));
                }
            }
        }
        for (o, i) in routes {
            self.links.set_endpoint_route(o, i, true);
        }
        self.reconcile();
    }

    fn external_slot(&mut self, strip: StripId, slot: u32) -> Option<&mut lm_protocol::ExternalInsert> {
        let s = self.app.strips.iter_mut().find(|s| s.id == strip)?;
        let p = crate::plugins::find_mut(&mut s.plugins, slot).filter(|p| p.is_external())?;
        Some(p.external.get_or_insert_with(Default::default))
    }

    fn external_ctl(&self, strip: StripId, slot: u32) -> Option<Arc<ExternalCtl>> {
        match &self.live_slot(strip, slot)?.params {
            SlotParams::External(c) => Some(c.clone()),
            _ => None,
        }
    }

    /// `SetExternalInsert`.
    fn set_external_insert(&mut self, strip: StripId, slot: u32, send_to: Option<String>, return_from: Option<String>) {
        let Some(e) = self.external_slot(strip, slot) else { return };
        e.send_to = send_to.filter(|n| !n.is_empty());
        e.return_from = return_from.filter(|n| !n.is_empty());
        self.insert_routes_sync();
        self.send_state();
    }

    /// `SetExternalLatency`: the round trip for SYNC (ms).
    fn set_external_latency(&mut self, strip: StripId, slot: u32, ms: f32) {
        let ms = if ms.is_finite() { ms.clamp(0.0, 1000.0) } else { 0.0 };
        let Some(e) = self.external_slot(strip, slot) else { return };
        e.latency_ms = ms;
        let rate = self.graph_rate();
        if let Some(ctl) = self.external_ctl(strip, slot) {
            ctl.latency.store((ms * rate as f32 / 1000.0).round() as u32, std::sync::atomic::Ordering::Relaxed);
        }
        self.send_state(); // plugin_tick follows with SYNC
    }

    /// `MeasureExternalLatency`: the slot sends a click and times its return
    /// (≈ 1.3 s); `external_tick` collects the result.
    fn measure_external_latency(&mut self, strip: StripId, slot: u32) {
        let Some(ctl) = self.external_ctl(strip, slot) else {
            let _ = self.evt_tx.send(EngineEvent::ExternalLatency { strip, slot, latency_ms: None });
            return;
        };
        ctl.result.store(PING_NONE, std::sync::atomic::Ordering::Relaxed);
        ctl.ping.store(true, std::sync::atomic::Ordering::Relaxed);
        self.ext_measures.insert((strip, slot), 0);
    }

    /// 30 Hz: whether something is linked to each external insert's return
    /// (without, the slot passes its input on), and measurement results.
    fn external_tick(&mut self) {
        use std::sync::atomic::Ordering::Relaxed;
        if std::mem::take(&mut self.programs_dirty) && self.built {
            let before = self.app.devices.clone();
            self.refresh_devices();
            if before != self.app.devices {
                self.publish_state();
            }
        }
        let return_id = self.model.node_by_name(RETURN_NODE).map(|n| n.id);
        let rate = self.graph_rate() as f32;
        let mut changed = false;
        let mut results = Vec::new();
        for s in &mut self.app.strips {
            let Some(live) = self.live_inserts.get(&s.id) else { continue };
            let prefix = insert_return_prefix(s.id);
            let connected = return_id.is_some_and(|id| {
                self.model.links.values().any(|l| {
                    l.input_node == id && self.model.ports.get(&l.input_port).is_some_and(|p| p.name.starts_with(&prefix))
                })
            });
            for l in live {
                let SlotParams::External(ctl) = &l.params else { continue };
                ctl.connected.store(connected, Relaxed);
                let Some(e) = crate::plugins::find_mut(&mut s.plugins, l.slot_id).and_then(|p| p.external.as_mut()) else {
                    continue;
                };
                if e.connected != connected {
                    tracing::info!("strip {} external insert: return {}", s.id, if connected { "linked" } else { "open" });
                    e.connected = connected;
                    changed = true;
                }
                let r = ctl.result.swap(PING_NONE, Relaxed);
                if r == PING_NONE {
                    continue;
                }
                self.ext_measures.remove(&(s.id, l.slot_id));
                if r >= 0 {
                    let ms = (r as f32 * 1000.0 / rate * 100.0).round() / 100.0;
                    tracing::info!(target: crate::STATUS, "Kanal {}: externer Insert {r} Samples = {ms} ms", s.label);
                    e.latency_ms = ms;
                    ctl.latency.store(r as u32, Relaxed);
                    changed = true;
                    results.push((s.id, l.slot_id, Some(ms)));
                } else {
                    debug_assert_eq!(r, PING_FAILED);
                    results.push((s.id, l.slot_id, None));
                }
            }
        }
        // A slot that is off (or gone) never answers.
        self.ext_measures.retain(|&(strip, slot), ticks| {
            *ticks += 1;
            if *ticks < 90 {
                return true;
            }
            results.push((strip, slot, None));
            false
        });
        for (strip, slot, latency_ms) in results {
            if latency_ms.is_none() {
                self.plugin_error(
                    strip,
                    Some(slot),
                    tr!("No click came back. Is the insert switched on, and does the program send its output back?").into(),
                );
            }
            let _ = self.evt_tx.send(EngineEvent::ExternalLatency { strip, slot, latency_ms });
        }
        if changed {
            self.send_state();
        }
    }

    fn rebuild_all_inserts(&mut self) {
        let ids: Vec<StripId> = self.app.strips.iter().filter(|s| !s.plugins.is_empty()).map(|s| s.id).collect();
        for id in ids {
            self.build_inserts(id);
        }
        self.inserts_rate = self.graph_rate();
    }

    /// Instantiate strip `id`'s plugins and offer the chain to its mailbox.
    /// Other strips are not touched. Slots whose plugin is not installed or
    /// fails, or whose format is switched off, are left out (they pass audio)
    /// and marked `missing`; slots whose format is still being scanned are
    /// left out as they are. Returns whether a `missing` flag changed.
    fn build_inserts(&mut self, id: StripId) -> bool {
        let Some(idx) = self.app.strips.iter().position(|s| s.id == id) else { return false };
        let Some(m) = &self.mixer else { return false };
        // The node has this strip's external insert ports (else it is about
        // to be recreated with them, and the slot waits until then).
        let ext_ports = m.controls.strips.get(idx).is_some_and(|c| c.external);
        let has_external = self.app.strips[idx].plugins.iter().any(|p| p.is_external());
        if self.host.is_none() && self.clap.is_none() && self.host_rx.is_some() && !has_external {
            return false; // nothing loaded yet: built when the first scan is done
        }
        if self.app.strips[idx].plugins.is_empty() && !self.live_inserts.contains_key(&id) {
            return false; // nothing there, nothing to clear
        }
        let rate = self.graph_rate();
        let skip_off = self.safe_start;
        let formats = self.app.plugin_formats.clone();
        let lv2 = self.host.as_ref().filter(|_| formats.contains(&PluginFormat::Lv2));
        let mut clap = self.clap.as_mut().filter(|_| formats.contains(&PluginFormat::Clap));
        let mut parts: Vec<(SlotKind, Arc<SlotFlags>)> = Vec::new();
        let mut live = Vec::new();
        let mut errors = Vec::new();
        let mut changed = false;
        let mut marker_set = self.marker_set;
        let label = self.app.strips[idx].label.clone();
        for slot in self.app.strips[idx].plugins.iter_mut() {
            if slot.is_external() {
                // No plugin code: never left out in safe mode, never missing.
                changed |= slot.missing;
                slot.missing = false;
                if !ext_ports {
                    continue;
                }
                let ext = slot.external.get_or_insert_with(Default::default);
                let ctl = Arc::new(ExternalCtl::default());
                ctl.latency.store((ext.latency_ms * rate as f32 / 1000.0).round() as u32, std::sync::atomic::Ordering::Relaxed);
                ctl.connected.store(ext.connected, std::sync::atomic::Ordering::Relaxed);
                let flags = Arc::new(SlotFlags::default());
                flags.enabled.store(slot.enabled, std::sync::atomic::Ordering::Relaxed);
                parts.push((SlotKind::External(External::new(ctl.clone(), rate)), flags.clone()));
                live.push(LiveSlot {
                    slot_id: slot.slot_id,
                    params: SlotParams::External(ctl),
                    state: SlotState::None,
                    flags,
                    load: LoadWatch::default(),
                });
                continue;
            }
            if skip_off && !slot.enabled {
                continue; // safe start: loaded when switched on
            }
            let format = PluginFormat::of_uri(&slot.uri);
            let on = formats.contains(&format);
            let loaded = match format {
                PluginFormat::Lv2 => lv2.is_some(),
                PluginFormat::Clap => clap.is_some(),
            };
            if on && !loaded {
                continue; // its scan is still running
            }
            if on && !marker_set {
                // Before the first plugin code runs (instantiate can crash, too).
                crate::persist::set_plugins_marker(true);
                marker_set = true;
            }
            let built: Result<(Box<dyn Insert>, SlotParams, SlotState), lm_host::HostError> = if !on {
                Err(lm_host::HostError::NotFound(slot.uri.clone()))
            } else if let (PluginFormat::Clap, Some(clap)) = (format, clap.as_deref_mut()) {
                clap.instantiate(&slot.uri, &format!("{} – {label}", slot.name), rate as f64, slot.state.as_deref()).map(|(plugin, params, key)| {
                    for (k, v) in &slot.params {
                        params.set(k, *v);
                    }
                    (Box::new(plugin) as Box<dyn Insert>, SlotParams::Clap(params), SlotState::Clap(key))
                })
            } else if let Some(host) = lv2 {
                host.instantiate(&slot.uri, rate as f64).map(|(mut plugin, params)| {
                    if let Some(st) = &slot.state {
                        // Kept in the slot even when it fails: a newer plugin
                        // version may read it again.
                        if let Err(e) = host.restore_state(&mut plugin, st) {
                            tracing::warn!("strip {id} slot {}: {e}", slot.slot_id);
                        }
                    }
                    for (k, v) in &slot.params {
                        params.set(k, *v);
                    }
                    let state = plugin.state_tap();
                    (Box::new(plugin) as Box<dyn Insert>, SlotParams::Lv2(params), SlotState::Lv2(state))
                })
            } else {
                continue;
            };
            let missing = match built {
                Ok((mut plugin, params, state)) => {
                    let silence = [0.0f32; PROBE_LEN];
                    let (mut l, mut r) = ([0.0f32; PROBE_LEN], [0.0f32; PROBE_LEN]);
                    plugin.run([&silence, &silence], [&mut l, &mut r], PROBE_LEN);
                    if l.iter().chain(&r).all(|x| x.is_finite()) {
                        let flags = Arc::new(SlotFlags::default());
                        flags.enabled.store(slot.enabled, std::sync::atomic::Ordering::Relaxed);
                        parts.push((SlotKind::Plugin(plugin), flags.clone()));
                        live.push(LiveSlot { slot_id: slot.slot_id, params, state, flags, load: LoadWatch::default() });
                        false
                    } else {
                        plugin.stop();
                        errors.push((slot.slot_id, tr!("{name} delivers invalid values and stays off.", name = slot.name)));
                        true
                    }
                }
                Err(lm_host::HostError::NotFound(_)) => true,
                Err(e) => {
                    errors.push((slot.slot_id, format!("{}: {e}", slot.name)));
                    true
                }
            };
            changed |= slot.missing != missing;
            slot.missing = missing;
        }
        self.marker_set = marker_set;
        let chain = Box::new(InsertChain::new(rate, parts));
        let mailbox = &m.controls.strips[idx].inserts;
        // A pending older offer is replaced: the queue keeps only the newest.
        if let Err(chain) = mailbox.offer(chain) {
            self.insert_queue.insert(id, chain);
        } else {
            self.insert_queue.remove(&id);
        }
        if self.app.strips[idx].plugins.is_empty() {
            self.live_inserts.remove(&id);
        } else {
            self.live_inserts.insert(id, live);
        }
        self.publish_order(id);
        // Open windows of this strip talk to the new instances from now on.
        // A window with direct access (and every CLAP window, which belongs
        // to its instance) works on the old instance itself: it is closed and
        // reopened on the new one, or stays closed if the plugin no longer runs.
        let mut reopen = Vec::new();
        for (&(strip, slot), ui) in &self.uis {
            if strip != id {
                continue;
            }
            if ui.is_direct() {
                reopen.push(slot);
            } else {
                let link = match self.live_slot(strip, slot).map(|l| &l.params) {
                    Some(SlotParams::Lv2(p)) => Some(p.ui_link()),
                    _ => None,
                };
                ui.relink(link);
            }
        }
        for (&(strip, slot), &key) in &self.clap_uis {
            let current = matches!(self.live_slot(strip, slot).map(|l| &l.state), Some(SlotState::Clap(k)) if *k == key);
            if strip == id && !current {
                reopen.push(slot);
            }
        }
        for slot in reopen {
            self.close_plugin_ui(id, slot);
            if self.live_slot(id, slot).is_some() {
                self.open_plugin_ui(id, slot);
            } else {
                let _ = self.evt_tx.send(EngineEvent::PluginUi { strip: id, slot, open: false });
            }
        }
        for (slot, msg) in errors {
            self.plugin_error(id, Some(slot), msg);
        }
        changed
    }

    /// 30 Hz: pick up the LV2 host when the scan is done, free replaced
    /// chains, retry queued offers, report faulted plugins, follow rate
    /// changes.
    /// Read the LV2 state of every running plugin into its slot (engine
    /// thread, while the plugins run). Slots that are not running (missing,
    /// off in safe mode) keep the state they have. True when one changed.
    fn capture_plugin_states(&mut self) -> bool {
        let mut changed = false;
        for strip in &mut self.app.strips {
            let Some(live) = self.live_inserts.get(&strip.id) else { continue };
            for l in live {
                let state = match &l.state {
                    SlotState::Lv2(tap) => self.host.as_ref().and_then(|h| h.save_state(tap)),
                    SlotState::Clap(key) => self.clap.as_mut().and_then(|c| c.save_state(*key)),
                    SlotState::None => None,
                };
                let Some(state) = state else { continue };
                if let Some(slot) = strip.plugins.iter_mut().find(|p| p.slot_id == l.slot_id) {
                    if slot.state.as_deref() != Some(state.as_str()) {
                        tracing::debug!(target: "lm_diag", "strip {} slot {}: plugin state changed", strip.id, l.slot_id);
                        slot.state = Some(state);
                        changed = true;
                    }
                }
            }
        }
        changed
    }

    fn plugin_tick(&mut self) {
        if !self.uis.is_empty() {
            self.ui_tick();
        }
        self.scan_tick();
        self.clap_tick();
        self.release_idle_hosts();
        self.external_tick();
        // Internal state changes without any command (a file loaded in the
        // plugin's own window): look every ~2 s, save when it moved.
        self.state_ticks += 1;
        if self.state_ticks >= STATE_TICKS {
            self.state_ticks = 0;
            if self.capture_plugin_states() {
                self.dirty = true;
            }
        }
        let Some(m) = &self.mixer else { return };
        for (idx, ctl) in m.controls.strips.iter().enumerate() {
            // Engine thread: a retired chain's plugins are freed here (CLAP
            // instances with the next `clap_tick`).
            drop(ctl.inserts.collect());
            let Some(id) = self.app.strips.get(idx).map(|s| s.id) else { continue };
            if let Some(chain) = self.insert_queue.remove(&id) {
                if let Err(chain) = ctl.inserts.offer(chain) {
                    self.insert_queue.insert(id, chain);
                }
            }
        }
        let mut faulted = Vec::new();
        let mut overloaded = Vec::new();
        let ms_per_sample = 1000.0 / self.graph_rate() as f32;
        self.load_ticks += 1;
        let report = self.load_ticks >= LOAD_REPORT_TICKS;
        let mut loads = Vec::new();
        for (strip, slots) in &mut self.live_inserts {
            for l in slots.iter_mut() {
                if l.flags.fault.swap(false, std::sync::atomic::Ordering::Relaxed) {
                    faulted.push((*strip, l.slot_id));
                }
                let sample = l.flags.take_load();
                if l.load.tick(sample) && l.flags.enabled.swap(false, std::sync::atomic::Ordering::Relaxed) {
                    overloaded.push((*strip, l.slot_id, l.load.peak));
                }
                if report {
                    loads.push(lm_protocol::PluginLoad {
                        strip: *strip,
                        slot: l.slot_id,
                        load: l.load.take_peak(),
                        latency_ms: l.params.latency_samples().unwrap_or(0.0) * ms_per_sample,
                    });
                }
            }
        }
        if report {
            self.load_ticks = 0;
            if self.meters_on && !loads.is_empty() {
                let _ = self.evt_tx.send(EngineEvent::PluginLoad(loads));
            }
        }
        for (strip, slot) in &faulted {
            let Some(s) = self.app.strips.iter_mut().find(|s| s.id == *strip) else { continue };
            let Some(p) = crate::plugins::find_mut(&mut s.plugins, *slot) else { continue };
            p.enabled = false;
            let msg = tr!("{name} delivered invalid values and was switched off.", name = p.name);
            self.plugin_error(*strip, Some(*slot), msg);
        }
        for (strip, slot, peak) in &overloaded {
            let Some(s) = self.app.strips.iter_mut().find(|s| s.id == *strip) else { continue };
            let Some(p) = crate::plugins::find_mut(&mut s.plugins, *slot) else { continue };
            p.enabled = false;
            let msg = tr!(
                "{name} needs too much processing time (up to {load} % of the audio duration) and was switched off.",
                name = p.name,
                load = format!("{:.0}", peak * 100.0)
            );
            self.plugin_error(*strip, Some(*slot), msg);
        }
        // Plugin latency per strip (plugins switched on, chain not bypassed):
        // SYNC follows it, e.g. when a lookahead is changed.
        let mut latency_changed = false;
        for s in &mut self.app.strips {
            let total = if s.fx_bypass {
                0.0
            } else {
                self.live_inserts.get(&s.id).map_or(0.0, |slots| {
                    slots
                        .iter()
                        .filter(|l| l.flags.enabled.load(std::sync::atomic::Ordering::Relaxed))
                        .filter_map(|l| l.params.latency_samples())
                        .sum::<f32>()
                        * ms_per_sample
                })
            };
            if (total - s.plugin_latency_ms).abs() > 0.01 {
                tracing::info!(target: "lm_diag", "strip {} plugin latency {:.2} -> {total:.2} ms", s.id, s.plugin_latency_ms);
                s.plugin_latency_ms = total;
                latency_changed = true;
            }
        }
        if latency_changed {
            self.mixer_sync_delays();
            self.refresh_sync_display();
        }
        if !faulted.is_empty() || !overloaded.is_empty() || latency_changed {
            self.send_state();
        }
        let rate = self.graph_rate();
        if self.inserts_rate != 0 && rate != self.inserts_rate && !self.live_inserts.is_empty() {
            tracing::info!("graph rate {} → {rate} Hz: rebuilding user plugins", self.inserts_rate);
            self.rebuild_all_inserts();
        }
        if self.inserts_rate == 0 && (self.host.is_some() || self.clap.is_some()) {
            self.inserts_rate = rate;
        }
    }
}

// ---- MIDI control (docs/PlanMidiLearn.md) ------------------------------------

impl Engine {
    /// Creates or removes `lm.midi` per the main switch and routes every
    /// controller port into it. Routes are set again every time (a profile
    /// switch clears all routes); the ports change only when the list of
    /// controller ports does. Returns whether the device list changed.
    fn midi_sync(&mut self) -> bool {
        use crate::links::Endpoint;
        use crate::midi::node::{input_port_prefix, MidiInputNode, MIDI_NODE};
        let want = if self.app.midi_enabled && self.built {
            crate::midi::sources::midi_inputs(&self.model)
        } else {
            Vec::new()
        };
        if !self.app.midi_enabled || !self.built {
            if self.midi_node.take().is_some() {
                tracing::info!(target: crate::STATUS, "MIDI aus");
            }
            self.midi_learning = None;
        } else if self.midi_node.is_none() {
            match MidiInputNode::new(&self.core) {
                Ok(node) => {
                    self.midi_node = Some(node);
                    self.midi_error_sent = false;
                    self.midi_inputs.clear(); // a new node has no ports yet
                }
                Err(e) => {
                    tracing::warn!("MIDI input: {e}");
                    if !self.midi_error_sent {
                        self.midi_error_sent = true;
                        let message = tr!("MIDI input could not be started: {error}", error = e);
                        let _ = self.evt_tx.send(EngineEvent::MidiError { message });
                    }
                }
            }
        }
        let want = if self.midi_node.is_some() { want } else { Vec::new() };
        let changed = want != self.midi_inputs;
        if changed {
            if let Some(node) = self.midi_node.as_mut() {
                let devices: Vec<String> = want.iter().map(|i| i.device.clone()).collect();
                if let Err(e) = node.set_devices(&devices) {
                    tracing::warn!("MIDI input: {e}");
                }
            }
            if want.is_empty() {
                tracing::debug!("MIDI: no controller");
            } else {
                tracing::info!(
                    target: crate::STATUS,
                    "MIDI: {}",
                    want.iter().map(|i| i.device.as_str()).collect::<Vec<_>>().join(", ")
                );
            }
            self.midi_inputs = want;
        }
        self.links.retain_routes(|(_, input)| input.node != MIDI_NODE);
        for (n, input) in self.midi_inputs.iter().enumerate() {
            self.links.set_endpoint_route(
                Endpoint::ports(&input.node, &input.port),
                Endpoint::ports(MIDI_NODE, &input_port_prefix(n)),
                true,
            );
        }
        self.reconcile();
        let devices: Vec<String> = self.midi_inputs.iter().map(|i| i.device.clone()).collect();
        let devices_changed = devices != self.app.midi_devices;
        self.app.midi_devices = devices;
        devices_changed
    }

    /// Drains `lm.midi`: learns, or applies the bindings. Changes of one
    /// control within a tick reach the GUI once, with the last value.
    fn midi_tick(&mut self) {
        let Some(node) = self.midi_node.as_mut() else { return };
        let events = node.take_events();
        if events.is_empty() {
            return;
        }
        let mut changed: Vec<(lm_protocol::MidiTarget, lm_protocol::ControlValue)> = Vec::new();
        for (device, event) in events {
            if let Some(target) = self.midi_learning {
                if !event.learnable() {
                    continue;
                }
                let binding = lm_protocol::MidiBinding {
                    device: Some(device),
                    source: event.source(),
                    target,
                    mode: target.control.default_mode(),
                };
                tracing::info!("MIDI learned: {binding:?}");
                self.app.midi.learn(binding.clone());
                self.midi_learning = None;
                self.midi_mapper.reset();
                let _ = self.evt_tx.send(EngineEvent::MidiLearned { binding });
                self.send_state();
                continue;
            }
            let Engine { midi_mapper, app, .. } = self;
            let changes = midi_mapper.handle(&app.midi, &device, &event, |t| midi_current(app, t));
            for (target, value) in changes {
                if self.apply_midi(target, value) {
                    changed.retain(|(t, _)| *t != target);
                    changed.push((target, value));
                }
            }
        }
        for (target, value) in changed {
            let _ = self.evt_tx.send(EngineEvent::MidiControl { target, value });
        }
    }

    /// Applies one MIDI change through the same command a click sends.
    fn apply_midi(&mut self, t: lm_protocol::MidiTarget, value: lm_protocol::ControlValue) -> bool {
        use lm_protocol::{ControlValue::*, MidiControl as C};
        let strip = t.strip.and_then(|id| self.app.strips.iter().find(|s| s.id == id).cloned());
        let bus = t.bus.and_then(|id| self.app.buses.iter().find(|b| b.id == id).cloned());
        let cmds: Vec<EngineCommand> = match (t.control, value, strip, bus) {
            (C::Gain, Level(db), ..) => t.target().map(|target| EngineCommand::SetGain { target, db }).into_iter().collect(),
            (C::Mute, Switch(mute), ..) => t.target().map(|target| EngineCommand::SetMute { target, mute }).into_iter().collect(),
            (C::Solo, Switch(solo), Some(s), _) => vec![EngineCommand::SetSolo { strip: s.id, solo }],
            (C::Route, Switch(on), Some(s), Some(b)) => vec![EngineCommand::SetRoute { strip: s.id, bus: b.id, on }],
            (C::Sync, Switch(on), Some(s), _) => vec![EngineCommand::SetStripSync { strip: s.id, on }],
            (C::GateThreshold, Level(db), Some(s), _) => {
                vec![EngineCommand::SetGateParams { strip: s.id, params: lm_protocol::GateParams { threshold_db: db, ..s.gate } }]
            }
            (C::GateOn, Switch(on), Some(s), _) => {
                vec![EngineCommand::SetGateParams { strip: s.id, params: lm_protocol::GateParams { enabled: on, ..s.gate } }]
            }
            (C::CompThreshold, Level(db), Some(s), _) => {
                vec![EngineCommand::SetCompParams { strip: s.id, params: lm_protocol::CompParams { threshold_db: db, ..s.comp } }]
            }
            (C::CompOn, Switch(on), Some(s), _) => {
                vec![EngineCommand::SetCompParams { strip: s.id, params: lm_protocol::CompParams { enabled: on, ..s.comp } }]
            }
            (C::DynOn, Switch(on), Some(s), _) => vec![
                EngineCommand::SetGateParams { strip: s.id, params: lm_protocol::GateParams { enabled: on, ..s.gate } },
                EngineCommand::SetCompParams { strip: s.id, params: lm_protocol::CompParams { enabled: on, ..s.comp } },
            ],
            (C::EqOn, Switch(on), Some(s), _) => {
                let mut params = s.eq.clone();
                params.enabled = on;
                vec![EngineCommand::SetEqParams { strip: s.id, params }]
            }
            (C::FxOn, Switch(on), Some(s), _) => vec![EngineCommand::SetFxBypass { strip: s.id, bypass: !on }],
            (C::LimiterThreshold, Level(db), _, Some(b)) => {
                vec![EngineCommand::SetLimiterParams { bus: b.id, params: lm_protocol::LimiterParams { threshold_db: db, ..b.limiter } }]
            }
            (C::LimiterOn, Switch(on), _, Some(b)) => {
                vec![EngineCommand::SetLimiterParams { bus: b.id, params: lm_protocol::LimiterParams { enabled: on, ..b.limiter } }]
            }
            (C::ExtraDelay, Level(ms), _, Some(b)) => vec![EngineCommand::SetBusExtraDelay { bus: b.id, ms }],
            _ => Vec::new(),
        };
        if cmds.is_empty() {
            return false;
        }
        for cmd in cmds {
            self.handle(cmd);
        }
        self.dirty = true;
        true
    }

    fn cmd_midi(&mut self, cmd: EngineCommand) {
        match cmd {
            EngineCommand::SetMidiEnabled { on } => {
                self.app.midi_enabled = on;
                self.midi_mapper.reset();
            }
            EngineCommand::MidiLearn { target } => {
                self.midi_learning = target.filter(|t| t.is_valid());
                return; // nothing visible changes until something is learned
            }
            EngineCommand::SetMidiSoftTakeover { on } => {
                self.app.midi.soft_takeover = on;
                self.midi_mapper.reset();
            }
            EngineCommand::UpdateMidiBinding { index, binding } => {
                if binding.target.is_valid() && index < self.app.midi.bindings.len() {
                    self.app.midi.bindings[index] = binding;
                    self.midi_mapper.reset();
                }
            }
            EngineCommand::RemoveMidiBinding { index } => {
                if index < self.app.midi.bindings.len() {
                    self.app.midi.bindings.remove(index);
                }
            }
            EngineCommand::ClearMidiBindings { target } => {
                match target {
                    Some(t) => self.app.midi.bindings.retain(|b| b.target != t),
                    None => self.app.midi.bindings.clear(),
                }
                self.midi_mapper.reset();
            }
            _ => return,
        }
        self.send_state();
    }
}

/// A control's present value, for toggles and soft takeover (`None`: the
/// strip or bus is gone).
fn midi_current(app: &AppState, t: &lm_protocol::MidiTarget) -> Option<lm_protocol::ControlValue> {
    use lm_protocol::{ControlValue::*, MidiControl as C};
    let strip = || t.strip.and_then(|id| app.strips.iter().find(|s| s.id == id));
    let bus = || t.bus.and_then(|id| app.buses.iter().find(|b| b.id == id));
    Some(match t.control {
        C::Gain => match (t.strip, t.bus) {
            (Some(_), None) => Level(strip()?.gain_db),
            _ => Level(bus()?.gain_db),
        },
        C::Mute => match (t.strip, t.bus) {
            (Some(_), None) => Switch(strip()?.mute),
            _ => Switch(bus()?.mute),
        },
        C::Solo => Switch(strip()?.solo),
        C::Route => {
            let b = bus()?.id;
            Switch(strip()?.routes.get(&b).copied().unwrap_or(false))
        }
        C::Sync => Switch(strip()?.sync),
        C::GateThreshold => Level(strip()?.gate.threshold_db),
        C::GateOn => Switch(strip()?.gate.enabled),
        C::CompThreshold => Level(strip()?.comp.threshold_db),
        C::CompOn => Switch(strip()?.comp.enabled),
        C::EqOn => Switch(strip()?.eq.enabled),
        C::DynOn => {
            let s = strip()?;
            Switch(s.gate.enabled || s.comp.enabled)
        }
        C::FxOn => Switch(!strip()?.fx_bypass),
        C::LimiterThreshold => Level(bus()?.limiter.threshold_db),
        C::LimiterOn => Switch(bus()?.limiter.enabled),
        C::ExtraDelay => Level(bus()?.extra_delay_ms),
    })
}

/// System name ("JAM <label>") and layout of every virtual device a profile
/// has, by node name: virtual strips and B buses without a hardware target.
/// A device is reused on a profile switch only when both match.
fn device_descriptions(strips: &[StripState], buses: &[BusState]) -> HashMap<String, String> {
    strips
        .iter()
        .filter(|s| s.kind == StripKind::Virtual)
        .map(|s| (s.node_base(), format!("{DEVICE_PREFIX} {} [{}]", s.label, s.layout.label())))
        .chain(
            buses
                .iter()
                .filter(|b| b.target_hw_key.is_none())
                .map(|b| (b.node_base(), format!("{DEVICE_PREFIX} {} [{}]", b.label, b.layout.label()))),
        )
        .collect()
}

fn routes(on: &[BusId]) -> std::collections::BTreeMap<BusId, bool> {
    BusId::DEFAULTS.iter().map(|b| (*b, on.contains(b))).collect()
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
        layout: Default::default(),
        layout_auto: false,
        upmix: Default::default(),
    }
}

fn run(
    cmd_rx: pipewire::channel::Receiver<EngineCommand>,
    evt_tx: mpsc::Sender<EngineEvent>,
) -> Result<(), Box<dyn std::error::Error>> {
    pipewire::init();
    let mainloop = MainLoopRc::new(None)?;
    let context = ContextRc::new(&mainloop, None)?;
    // As a Flatpak, PipeWire marks the client `pipewire.access = flatpak`;
    // WirePlumber then grants only "rx" (no links, no metadata), except to
    // clients that declare themselves a manager (access-default.lua), as
    // patchbays do. Outside a sandbox the key changes nothing.
    let core = context.connect_rc(Some(pipewire::properties::properties! { "media.category" => "Manager" }))?;
    let registry = core.get_registry_rc()?;

    let engine = Rc::new(RefCell::new(Engine {
        context: context.clone(),
        net_modules: Default::default(),
        net_guards: Default::default(),
        net_foreign_warned: false,
        core: core.clone(),
        evt_tx,
        app: AppState::default(),
        model: GraphModel::default(),
        links: LinkManager::default(),
        metadata: None,
        default_sink: None,
        shutdown_sync: None,
        default_source: None,
        built: false,
        dirty: false,
        seq: 0,
        meters_on: true,
        mixer: None,
        last_rt: Default::default(),
        bus_ports: HashMap::new(),
        bus_latency: Rc::new(RefCell::new(HashMap::new())),
        stream_nodes: HashMap::new(),
        stream_volume: Rc::new(RefCell::new(HashMap::new())),
        stream_title: Rc::new(RefCell::new(HashMap::new())),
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
        auto_layout_wait: HashMap::new(),
        stream_rules: Default::default(),
        fresh_streams: HashMap::new(),
        app_release: HashMap::new(),
        host: None,
        host_rx: None,
        retired_hosts: Vec::new(),
        clap: None,
        clap_rx: None,
        lv2_catalog: Vec::new(),
        clap_catalog: Vec::new(),
        catalog: Vec::new(),
        clap_uis: HashMap::new(),
        live_inserts: HashMap::new(),
        insert_queue: HashMap::new(),
        ext_measures: HashMap::new(),
        programs_dirty: false,
        inserts_rate: 0,
        uis: HashMap::new(),
        safe_start: false,
        marker_set: false,
        load_ticks: 0,
        state_ticks: 0,
        midi_node: None,
        midi_inputs: Vec::new(),
        midi_mapper: Default::default(),
        midi_learning: None,
        midi_error_sent: false,
    }));
    tracing::info!("single-node engine ({ENGINE_NODE})");
    {
        // Plugin hosts: only the formats switched on are loaded.
        let mut e = engine.borrow_mut();
        e.app.plugin_formats = crate::persist::load_config().plugin_formats;
        for f in e.app.plugin_formats.clone() {
            e.start_scan(f, false);
        }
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
                        if n.media_class.starts_with("Stream/Output/Audio") {
                            if let Some(registry) = registry_weak.upgrade() {
                                e.watch_stream(&registry, global);
                            }
                        }
                        let name = n.key().to_string();
                        let is_device = n.media_class == "Audio/Sink" || n.media_class == "Audio/Source";
                        let foreign_vban = crate::net::is_foreign_vban(&n.name, &n.media_class);
                        e.model.nodes.insert(global.id, n);
                        if e.built {
                            e.queue_app_move(global.id);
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
                        } else if e.built && foreign_vban {
                            e.check_foreign_vban();
                        }
                    }
                    ObjectType::Port => {
                        let Some(props) = global.props else { return };
                        if let Some(p) = parse::port(global.id, props) {
                            let on_engine = e.model.nodes.get(&p.node_id).is_some_and(|n| n.name == ENGINE_NODE);
                            if on_engine {
                                let bus = e.app.buses.iter().map(|b| b.id).find(|b| p.name.starts_with(&bus_port_prefix(*b)));
                                if let (Some(bus), Some(registry)) = (bus, registry_weak.upgrade()) {
                                    e.watch_bus_port(&registry, global, bus);
                                }
                            }
                            let midi = p.midi;
                            // A program's ports arrive one by one after its
                            // node: the device list follows in the next tick.
                            if !midi && e.model.nodes.get(&p.node_id).is_some_and(is_program) {
                                e.programs_dirty = true;
                            }
                            e.model.ports.insert(global.id, p);
                            if e.built {
                                if midi && e.midi_sync() {
                                    e.publish_state();
                                }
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
                let removed_name = e.model.nodes.get(&id).map(|n| n.key().to_string());
                e.bus_ports.remove(&id);
                e.bus_latency.borrow_mut().remove(&id);
                e.stream_nodes.remove(&id);
                e.stream_volume.borrow_mut().remove(&id);
                e.stream_title.borrow_mut().remove(&id);
                e.stream_rules.ended(id, std::time::Instant::now());
                e.fresh_streams.remove(&id);
                e.model.remove_global(id);
                {
                    let Engine { links, model, .. } = &mut *e;
                    links.prune_dead(model);
                }
                if e.built && e.refresh_apps() {
                    e.publish_state();
                }
                if e.built && e.midi_sync() {
                    e.publish_state();
                }
                if let Some(name) = removed_name {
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
        let ml = mainloop.clone();
        core.add_listener_local()
            .done(move |_id, seq| {
                let mut e = engine.borrow_mut();
                if e.shutdown_sync == Some(seq) {
                    tracing::info!("default output handed back, shutting down");
                    e.teardown();
                    drop(e);
                    ml.quit();
                    return;
                }
                e.build_graph();
            })
            .register()
    };
    core.sync(0)?;

    // --- commands from the GUI ---
    let _attached = {
        let engine = engine.clone();
        let ml = mainloop.clone();
        cmd_rx.attach(mainloop.loop_(), move |cmd| {
            if engine.borrow().shutdown_sync.is_some() {
                return; // shutting down: waiting for the server's `done`
            }
            if matches!(cmd, EngineCommand::Shutdown) {
                let mut e = engine.borrow_mut();
                e.save_now();
                // DEFAULT OUT on: streams and default output back to the
                // hardware first (the setting stays); the rest follows once
                // the server has them (`done` below).
                if e.hand_back_default_output() {
                    match e.core.sync(0) {
                        Ok(seq) => {
                            e.shutdown_sync = Some(seq);
                            return;
                        }
                        Err(err) => tracing::warn!("core sync before shutdown failed: {err}"),
                    }
                }
                e.teardown();
                drop(e);
                ml.quit();
                return;
            }
            engine.borrow_mut().handle(cmd);
        })
    };

    // --- ~100 Hz CLAP main-thread service (timers, fds, windows of CLAP
    // plugins); does nothing unless a CLAP plugin needs it ---
    let pump_timer = {
        let engine = engine.clone();
        mainloop.loop_().add_timer(move |_| {
            let mut e = engine.borrow_mut();
            if e.clap_wants_pump() {
                e.clap_pump();
            }
        })
    };
    pump_timer
        .update_timer(Some(Duration::from_millis(10)), Some(Duration::from_millis(10)))
        .into_result()?;

    // --- 30 Hz meter drain ---
    let timer = {
        let engine = engine.clone();
        mainloop.loop_().add_timer(move |_| {
            let mut e = engine.borrow_mut();
            if e.built {
                e.midi_tick();
                e.plugin_tick();
                e.place_fresh_streams();
                e.apply_app_moves();
                e.release_restored_streams();
                if e.apply_auto_layouts() {
                    e.send_state();
                }
                // A guarded VBAN stream appeared or changed its format.
                if e.net_guards.take_changed() {
                    e.net_sync();
                }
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

    tracing::info!(target: crate::STATUS, "Engine gestartet");
    mainloop.run();
    tracing::info!(target: crate::STATUS, "Engine beendet");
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

/// Output sync (delays in ms, in `strips` order).
///
/// A strip's signal reaches a listener on bus `b` after its plugin latency
/// (`plugin_ms`), its send delay and the device latency of `b`. Arrivals are
/// made equal within each group of linked (strip, bus) pairs:
/// - pairs on the same bus are linked (game and mic on B1 arrive together,
///   whatever plugins either runs);
/// - the A buses of a strip *with SYNC* are linked (speakers and Bluetooth
///   box play it together — the original SYNC).
///
/// Only strips with SYNC are delayed. Strips without SYNC still count as a
/// fixed reference on their buses: a mic (hardware strips have no SYNC)
/// with a 10 ms noise suppressor makes the SYNC strips on its bus wait
/// 10 ms. Without plugin latency they never raise a group's target, so
/// they change nothing compared with SYNC across one strip's outputs.
///
/// Each group arrives as late as its slowest pair; the user's extra delay of
/// an A bus adds on top. B buses are delayed only when plugin latency needs
/// it (entries > 0).
fn sync_delays_all(strips: &[StripState], plugin_ms: &[f32], buses: &[SyncBus]) -> Vec<HashMap<BusId, f32>> {
    let is_a = |b: BusId| b.is_a();
    let device = |b: BusId| buses.iter().find(|x| x.bus == b).map_or((0.0, 0.0), |x| (x.latency_ms, x.extra_ms));
    let nodes: Vec<(usize, BusId)> = strips
        .iter()
        .enumerate()
        .flat_map(|(i, s)| s.routes.iter().filter(|(_, on)| **on).map(move |(b, _)| (i, *b)))
        .collect();
    // Union-find over the pairs.
    let mut parent: Vec<usize> = (0..nodes.len()).collect();
    fn root(p: &mut [usize], mut x: usize) -> usize {
        while p[x] != x {
            p[x] = p[p[x]];
            x = p[x];
        }
        x
    }
    for a in 0..nodes.len() {
        for c in a + 1..nodes.len() {
            let ((i, b), (j, d)) = (nodes[a], nodes[c]);
            if b == d || (i == j && strips[i].sync && is_a(b) && is_a(d)) {
                let (ra, rc) = (root(&mut parent, a), root(&mut parent, c));
                parent[ra] = rc;
            }
        }
    }
    let arrival = |(i, b): (usize, BusId)| plugin_ms.get(i).copied().unwrap_or(0.0) + device(b).0;
    let mut target: HashMap<usize, f32> = HashMap::new();
    for (k, node) in nodes.iter().enumerate() {
        let r = root(&mut parent, k);
        let t = target.entry(r).or_insert(f32::MIN);
        *t = t.max(arrival(*node));
    }
    let mut out = vec![HashMap::new(); strips.len()];
    for (k, &(i, b)) in nodes.iter().enumerate() {
        if !strips[i].sync {
            continue; // reference only
        }
        let r = root(&mut parent, k);
        let extra = if is_a(b) { device(b).1 } else { 0.0 };
        let d = (target[&r] - arrival((i, b)) + extra).max(0.0);
        if is_a(b) || d > 0.0 {
            out[i].insert(b, d);
        }
    }
    out
}

#[cfg(test)]
mod sync_tests {
    use super::*;

    /// One strip on its own (the original SYNC).
    fn sync_delays_ms(strip: &StripState, buses: &[SyncBus]) -> HashMap<BusId, f32> {
        sync_delays_all(std::slice::from_ref(strip), &[0.0], buses).remove(0)
    }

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
            routes: BusId::DEFAULTS.iter().map(|b| (*b, routes.contains(b))).collect(),
            gate: GateParams::default(),
            comp: CompParams::default(),
            duck: Default::default(),
            eq: EqParams::default(),
            sync,
            sync_delay_ms: Default::default(),
            apps: Vec::new(),
            plugins: Vec::new(),
            fx_bypass: false,
            fx_preset: None,
            chain: Vec::new(),
            plugin_latency_ms: 0.0,
            layout: Default::default(),
            layout_auto: false,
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

    fn on(id: u32, routes: &[BusId]) -> StripState {
        StripState { id, ..strip(true, routes) }
    }

    /// Mic with a noise suppressor (10 ms) and the game, both on B1 with SYNC:
    /// the game waits for the mic on B1. Plugin latency of a single strip
    /// alone changes nothing (all its outputs are late together).
    #[test]
    fn strips_on_one_bus_wait_for_the_plugin_latency_of_the_others() {
        let strips = [on(1, &[BusId::B1]), on(2, &[BusId::B1])];
        let d = sync_delays_all(&strips, &[10.0, 0.0], &[]);
        assert!(d[0].is_empty(), "the late one is not delayed: {:?}", d[0]);
        assert!((d[1][&BusId::B1] - 10.0).abs() < 1e-4);
        // Alone, its own latency cancels out.
        let d = sync_delays_all(&strips[..1], &[10.0], &[]);
        assert!(d[0].is_empty());
    }

    #[test]
    fn strips_without_sync_are_never_delayed() {
        let strips = [on(1, &[BusId::B1]), StripState { id: 2, ..strip(false, &[BusId::B1]) }];
        let d = sync_delays_all(&strips, &[10.0, 0.0], &[]);
        assert!(d[1].is_empty());
    }

    /// The mic is a hardware strip (no SYNC button) with a 10 ms noise
    /// suppressor; the game has SYNC: on B1 the game waits for the mic.
    #[test]
    fn a_strip_without_sync_still_sets_the_pace_on_its_bus() {
        let mic = StripState { id: 1, kind: StripKind::Hardware, ..strip(false, &[BusId::B1]) };
        let strips = [mic, on(2, &[BusId::A1, BusId::B1])];
        let buses = [bus(BusId::A1, 21.3, 0.0), bus(BusId::A2, 264.0, 0.0)];
        let d = sync_delays_all(&strips, &[10.0, 0.0], &buses);
        assert!(d[0].is_empty(), "the mic itself is not delayed");
        assert!((d[1][&BusId::B1] - 10.0).abs() < 1e-4, "{:?}", d[1]);
        assert_eq!(d[1][&BusId::A1], 0.0, "A1 is not linked to B1");
    }

    /// A strip without SYNC on A1 and the Bluetooth A2 must not pull the
    /// Bluetooth latency into a SYNC strip that plays only on A1.
    #[test]
    fn outputs_of_a_strip_without_sync_are_not_linked() {
        let buses = [bus(BusId::A1, 21.3, 0.0), bus(BusId::A2, 264.0, 0.0)];
        let strips = [StripState { id: 1, ..strip(false, &[BusId::A1, BusId::A2]) }, on(2, &[BusId::A1])];
        let d = sync_delays_all(&strips, &[0.0, 0.0], &buses);
        assert_eq!(d[1][&BusId::A1], 0.0);
    }

    /// Device and plugin latency together: X (5 ms plugin) plays on speakers
    /// and the Bluetooth box, Y only on the speakers. On the speakers both
    /// must arrive together, and X on both outputs together.
    #[test]
    fn device_and_plugin_latency_align_in_one_group() {
        let buses = [bus(BusId::A1, 21.3, 0.0), bus(BusId::A2, 264.0, 0.0)];
        let strips = [on(1, &[BusId::A1, BusId::A2]), on(2, &[BusId::A1])];
        let d = sync_delays_all(&strips, &[5.0, 0.0], &buses);
        let arrive = |s: usize, b: BusId, p: f32, dev: f32| p + d[s][&b] + dev;
        let t = arrive(0, BusId::A2, 5.0, 264.0);
        assert!((arrive(0, BusId::A1, 5.0, 21.3) - t).abs() < 1e-3);
        assert!((arrive(1, BusId::A1, 0.0, 21.3) - t).abs() < 1e-3);
        assert_eq!(d[0][&BusId::A2], 0.0, "the slowest path waits for nothing");
    }

    /// No shared bus, no link: one strip only on A1, another only on A2 stay
    /// undelayed (as before).
    #[test]
    fn strips_without_a_shared_bus_stay_independent() {
        let buses = [bus(BusId::A1, 21.3, 0.0), bus(BusId::A2, 264.0, 0.0)];
        let strips = [on(1, &[BusId::A1]), on(2, &[BusId::A2])];
        let d = sync_delays_all(&strips, &[5.0, 0.0], &buses);
        assert_eq!(d[0][&BusId::A1], 0.0);
        assert_eq!(d[1][&BusId::A2], 0.0);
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

/// Playback streams (`Stream/Output/Audio`) linked into the sink `sink_name`,
/// each once, sorted.
fn streams_into(model: &GraphModel, sink_name: &str) -> Vec<u32> {
    let Some(sink) = model.node_by_name(sink_name) else { return Vec::new() };
    let mut ids: Vec<u32> = model
        .links
        .values()
        .filter(|l| l.input_node == sink.id)
        .filter(|l| model.nodes.get(&l.output_node).is_some_and(|n| n.media_class.starts_with("Stream/Output/Audio")))
        .map(|l| l.output_node)
        .collect();
    ids.sort_unstable();
    ids.dedup();
    ids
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
            let details = streams.iter().map(|&id| AppStream { id, title: None, volume: None }).collect();
            StripApp { name, streams, volume: None, details }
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
            vban_key: None,
            jack: false,
        }
    }

    fn detail(id: u32) -> AppStream {
        AppStream { id, title: None, volume: None }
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
                StripApp { name: "Firefox".into(), streams: vec![20, 21], volume: None, details: vec![detail(20), detail(21)] },
                StripApp { name: "Rhythmbox".into(), streams: vec![30], volume: None, details: vec![detail(30)] },
            ]
        );
        assert!(strip_apps(&m, "lm.strip.9").is_empty());
        assert_eq!(streams_into(&m, "lm.strip.2"), vec![20, 21, 30]);
        assert!(streams_into(&m, "lm.strip.9").is_empty());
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
            layout: None,
            program: false,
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

#[cfg(test)]
mod device_channel_tests {
    use super::*;
    use crate::registry::{NodeInfo, PortInfo};

    fn node(id: u32, class: &str) -> NodeInfo {
        NodeInfo { id, serial: id as u64, name: format!("alsa_{id}"), description: String::new(), media_class: class.into(), app_name: None, vban_key: None, jack: false }
    }

    /// A 5.1 sink has six playback ports (plus six monitors, not counted);
    /// a source counts its capture ports; no ports yet → 2.
    #[test]
    fn device_channels_count_the_ports_of_the_main_direction() {
        let mut model = GraphModel::default();
        let sink = node(10, "Audio/Sink");
        let source = node(20, "Audio/Source");
        let mut pid = 100;
        for (n, dir, chans) in [(10, PortDirection::In, 6), (10, PortDirection::Out, 6), (20, PortDirection::Out, 1)] {
            for c in 0..chans {
                pid += 1;
                model.ports.insert(pid, PortInfo { id: pid, node_id: n, direction: dir, channel: format!("C{c}"), name: format!("p{c}"), index: Some(c), midi: false });
            }
        }
        assert_eq!(device_channels(&model, &sink), 6);
        assert_eq!(device_channels(&model, &source), 1);
        assert_eq!(device_channels(&model, &node(30, "Audio/Sink")), 2);
    }
}
