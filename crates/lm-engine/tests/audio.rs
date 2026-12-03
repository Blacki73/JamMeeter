//! Integration tests against a real PipeWire daemon — real filter-chain
//! modules, real LSP plugins, real audio samples — with no hardware and no
//! human listening.
//!
//! These are `#[ignore]`d so a bare `cargo test` never touches an audio graph.
//! Run them with `make test-audio`, which starts a private daemon (a null sink,
//! no session manager, its own socket) and points this process at it.
//!
//! The rig deliberately uses the engine's own building blocks — `LoadedModule`,
//! `LinkManager`, `MeterTap`, `params` — so a regression in any of them shows
//! up here as silence or a wrong level, exactly as a user would hear it.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use lm_engine::filterchain::{bus_args, virtual_strip_args, LoadedModule};
use lm_engine::links::LinkManager;
use lm_engine::meter::{MeterAccum, MeterTap};
use lm_engine::params;
use lm_engine::registry::{parse, GraphModel, PortDirection};
use lm_protocol::{BusState, LimiterParams, StripKind, StripState};

use pipewire::context::ContextRc;
use pipewire::core::CoreRc;
use pipewire::main_loop::MainLoopRc;
use pipewire::node::Node;
use pipewire::properties::properties;
use pipewire::stream::{StreamFlags, StreamListener, StreamRc};
use pipewire::types::ObjectType;

const RATE: u32 = 48000;
const SINK: &str = "alsa_output.lm-test-sink";

/// Guard against ever running these against the user's live audio session,
/// where they would create real devices and rewire real links.
fn require_private_daemon() {
    assert_eq!(
        std::env::var("LM_TEST_DAEMON").ok().as_deref(),
        Some("1"),
        "audio tests must run against the private daemon — use `make test-audio`, \
         not a bare `cargo test -- --ignored`"
    );
}

struct State {
    model: GraphModel,
    links: LinkManager,
    /// Node names we want proxies for, so params can be written to them.
    wanted: HashSet<String>,
    nodes: HashMap<String, Node>,
}

/// A PipeWire client with a graph model, a link reconciler, and whatever
/// modules/taps/streams a test has created. Everything lives on one main loop.
struct Rig {
    mainloop: MainLoopRc,
    context: ContextRc,
    core: CoreRc,
    state: Rc<RefCell<State>>,
    modules: Vec<LoadedModule>,
    taps: Vec<MeterTap>,
    tones: Vec<Tone>,
    /// The registry proxy must outlive its listener — dropping it silently
    /// unsubscribes and the graph model stays empty forever.
    _registry: pipewire::registry::RegistryRc,
    _reg_listener: pipewire::registry::Listener,
}

impl Rig {
    fn new() -> Self {
        require_private_daemon();
        pipewire::init();

        let mainloop = MainLoopRc::new(None).expect("main loop");
        let context = ContextRc::new(&mainloop, None).expect("context");
        let core = context.connect_rc(None).expect("connect to the test daemon");
        let registry = core.get_registry_rc().expect("registry");

        let state = Rc::new(RefCell::new(State {
            model: GraphModel::default(),
            links: LinkManager::default(),
            wanted: HashSet::new(),
            nodes: HashMap::new(),
        }));

        // Mirror the engine: track globals, bind wanted control nodes, and
        // reconcile links whenever ports appear.
        let reg_listener = {
            let state = state.clone();
            let state_rm = state.clone();
            let core_cb = core.clone();
            let registry_weak = registry.downgrade();
            registry
                .add_listener_local()
                .global(move |global| {
                    let mut s = state.borrow_mut();
                    match global.type_ {
                        ObjectType::Node => {
                            let Some(props) = global.props else { return };
                            let Some(n) = parse::node(global.id, props) else { return };
                            let name = n.name.clone();
                            s.model.nodes.insert(global.id, n);
                            if s.wanted.contains(&name) && !s.nodes.contains_key(&name) {
                                if let Some(registry) = registry_weak.upgrade() {
                                    if let Ok(node) = registry.bind::<Node, _>(global) {
                                        s.nodes.insert(name, node);
                                    }
                                }
                            }
                        }
                        ObjectType::Port => {
                            let Some(props) = global.props else { return };
                            if let Some(p) = parse::port(global.id, props) {
                                s.model.ports.insert(global.id, p);
                                let State { links, model, .. } = &mut *s;
                                links.reconcile(&core_cb, model);
                            }
                        }
                        ObjectType::Link => {
                            let Some(props) = global.props else { return };
                            if let Some(l) = parse::link(global.id, props) {
                                s.model.links.insert(global.id, l);
                            }
                        }
                        _ => {}
                    }
                })
                .global_remove(move |id| {
                    let mut s = state_rm.borrow_mut();
                    if let Some(n) = s.model.nodes.get(&id) {
                        let name = n.name.clone();
                        s.nodes.remove(&name);
                    }
                    s.model.remove_global(id);
                    let State { links, model, .. } = &mut *s;
                    links.prune_dead(model);
                })
                .register()
        };

        let rig = Self {
            mainloop,
            context,
            core,
            state,
            modules: Vec::new(),
            taps: Vec::new(),
            tones: Vec::new(),
            _registry: registry,
            _reg_listener: reg_listener,
        };
        rig.settle(300); // initial enumeration
        rig
    }

    /// Run the loop for `ms`, letting globals arrive, links reconcile, and
    /// audio flow.
    fn settle(&self, ms: u64) {
        let ml = self.mainloop.clone();
        let timer = self.mainloop.loop_().add_timer(move |_| ml.quit());
        timer
            .update_timer(Some(Duration::from_millis(ms)), None)
            .into_result()
            .expect("arm timer");
        self.mainloop.run();
    }

    fn want_control(&mut self, node_name: &str) {
        self.state.borrow_mut().wanted.insert(node_name.to_string());
    }

    fn load(&mut self, args: &str) {
        let module = LoadedModule::load(&self.context, "libpipewire-module-filter-chain", args)
            .expect("filter-chain module must load (is lsp-plugins-lv2 installed?)");
        self.modules.push(module);
    }

    fn route(&mut self, from: &str, to: &str, on: bool) {
        let mut s = self.state.borrow_mut();
        s.links.set_route(from, to, on);
        let State { links, model, .. } = &mut *s;
        links.reconcile(&self.core, model);
    }

    /// Tap `target`'s output. Returns the accumulator the meter drains.
    fn tap(&mut self, key: &str, target: &str) -> Arc<MeterAccum> {
        let tap = MeterTap::new(self.core.clone(), key).expect("meter tap");
        let accum = tap.accum.clone();
        let node_name = tap.node_name.clone();
        self.taps.push(tap);
        self.route(target, &node_name, true);
        accum
    }

    fn tone(&mut self, name: &str, freq: f32, amplitude: f32) {
        self.tones.push(Tone::new(self.core.clone(), name, freq, amplitude));
    }

    fn set_props(&self, node_name: &str, bytes: &[u8]) {
        let s = self.state.borrow();
        let node = s
            .nodes
            .get(node_name)
            .unwrap_or_else(|| panic!("no proxy bound for {node_name}; call want_control first"));
        let pod = libspa::pod::Pod::from_bytes(bytes).expect("valid pod");
        node.set_param(libspa::param::ParamType::Props, 0, pod);
    }

    fn node_exists(&self, name: &str) -> bool {
        self.state.borrow().model.node_by_name(name).is_some()
    }

    fn node_media_class(&self, name: &str) -> Option<String> {
        self.state.borrow().model.node_by_name(name).map(|n| n.media_class.clone())
    }

    fn node_description(&self, name: &str) -> Option<String> {
        self.state.borrow().model.nodes.values().find(|n| n.name == name).map(|n| n.description.clone())
    }

    fn node_names_starting_with(&self, prefix: &str) -> Vec<String> {
        let mut v: Vec<String> = self
            .state
            .borrow()
            .model
            .nodes
            .values()
            .filter(|n| n.name.starts_with(prefix))
            .map(|n| n.name.clone())
            .collect();
        v.sort();
        v
    }

    /// How many links currently join these two nodes.
    fn link_count(&self, out_node: &str, in_node: &str) -> usize {
        let s = self.state.borrow();
        let (Some(o), Some(i)) =
            (s.model.node_by_name(out_node), s.model.node_by_name(in_node))
        else {
            return 0;
        };
        let outs: Vec<u32> = s.model.node_ports(o.id, PortDirection::Out).iter().map(|p| p.id).collect();
        let ins: Vec<u32> = s.model.node_ports(i.id, PortDirection::In).iter().map(|p| p.id).collect();
        s.model
            .links
            .values()
            .filter(|l| outs.contains(&l.output_port) && ins.contains(&l.input_port))
            .count()
    }

    /// Let audio flow, then read the meter. Drains once first so the reading
    /// covers only the measured window.
    fn measure(&self, accum: &MeterAccum, ms: u64) -> [f32; 4] {
        accum.drain();
        self.settle(ms);
        accum.drain()
    }
}

/// A sine generator: the signal under test.
struct Tone {
    _stream: StreamRc,
    _listener: StreamListener<f32>,
}

impl Tone {
    fn new(core: CoreRc, name: &str, freq: f32, amplitude: f32) -> Self {
        let props = properties! {
            *pipewire::keys::MEDIA_TYPE => "Audio",
            *pipewire::keys::MEDIA_CATEGORY => "Playback",
            *pipewire::keys::NODE_NAME => name,
            *pipewire::keys::NODE_AUTOCONNECT => "false",
            "node.virtual" => "true",
        };
        let stream = StreamRc::new(core, name, props).expect("tone stream");

        let step = 2.0 * std::f32::consts::PI * freq / RATE as f32;
        // user data = running phase, so the waveform is continuous across buffers
        let listener = stream
            .add_local_listener_with_user_data::<f32>(0.0)
            .process(move |stream, phase| {
                let Some(mut buffer) = stream.dequeue_buffer() else { return };
                let datas = buffer.datas_mut();
                let Some(data) = datas.first_mut() else { return };
                const STRIDE: usize = 8; // 2 channels * f32
                let Some(slice) = data.data() else { return };
                let frames = slice.len() / STRIDE;
                for f in 0..frames {
                    let v = amplitude * phase.sin();
                    *phase += step;
                    if *phase > std::f32::consts::TAU {
                        *phase -= std::f32::consts::TAU;
                    }
                    let bytes = v.to_ne_bytes();
                    slice[f * STRIDE..f * STRIDE + 4].copy_from_slice(&bytes);
                    slice[f * STRIDE + 4..f * STRIDE + 8].copy_from_slice(&bytes);
                }
                let chunk = data.chunk_mut();
                *chunk.offset_mut() = 0;
                *chunk.stride_mut() = STRIDE as i32;
                *chunk.size_mut() = (frames * STRIDE) as u32;
            })
            .register()
            .expect("tone listener");

        let mut info = libspa::param::audio::AudioInfoRaw::new();
        info.set_format(libspa::param::audio::AudioFormat::F32LE);
        info.set_rate(RATE);
        info.set_channels(2);
        let mut position = [0u32; libspa::sys::SPA_AUDIO_MAX_CHANNELS as usize];
        position[0] = libspa::sys::SPA_AUDIO_CHANNEL_FL;
        position[1] = libspa::sys::SPA_AUDIO_CHANNEL_FR;
        info.set_position(position);

        let obj = libspa::pod::Object {
            type_: libspa::utils::SpaTypes::ObjectParamFormat.as_raw(),
            id: libspa::param::ParamType::EnumFormat.as_raw(),
            properties: info.into(),
        };
        let bytes = libspa::pod::serialize::PodSerializer::serialize(
            std::io::Cursor::new(Vec::new()),
            &libspa::pod::Value::Object(obj),
        )
        .expect("serialize format")
        .0
        .into_inner();
        let mut params = [libspa::pod::Pod::from_bytes(&bytes).expect("format pod")];

        stream
            .connect(libspa::utils::Direction::Output, None, StreamFlags::MAP_BUFFERS, &mut params)
            .expect("connect tone");

        Self { _stream: stream, _listener: listener }
    }
}

// ---- helpers ---------------------------------------------------------------

fn strip(id: u32) -> StripState {
    let mut s = StripState {
        id,
        kind: StripKind::Virtual,
        label: format!("Test Strip {id}"),
        hw_key: None,
        hw_label: None,
        online: true,
        gain_db: 0.0,
        mute: false,
        solo: false,
        routes: Default::default(),
        gate: Default::default(),
        comp: Default::default(),
        eq: Default::default(),
        sync: false,
        sync_delay_ms: Default::default(),
        apps: Vec::new(),
    };
    s.gain_db = 0.0;
    s
}

fn bus_a1() -> BusState {
    BusState {
        id: lm_protocol::BusId::A1,
        label: "Test A1".into(),
        target_hw_key: Some(SINK.into()),
        target_label: None,
        online: true,
        gain_db: 0.0,
        mute: false,
        limiter: LimiterParams::default(),
        extra_delay_ms: 0.0,
        device_latency_ms: None,
    }
}

/// Put the DSP into a known, transparent state — the plugins' own defaults are
/// not necessarily unity gain.
fn make_transparent(rig: &Rig, control_node: &str) {
    rig.set_props(control_node, &params::filter_params(&[("gate:enabled", 0.0), ("comp:enabled", 0.0), ("eq:enabled", 0.0)]));
    rig.set_props(control_node, &params::channel_volumes(1.0));
    rig.set_props(control_node, &params::mute(false));
}

/// Build the production signal path: tone -> strip (gate/comp/eq) -> A1
/// (limiter) -> null sink, with meter taps on the strip and bus outputs.
fn full_chain(amplitude: f32) -> (Rig, Arc<MeterAccum>, Arc<MeterAccum>, StripState, BusState) {
    let mut rig = Rig::new();
    let s = strip(1);
    let b = bus_a1();

    rig.want_control(&s.control_node());
    rig.want_control(&b.in_node());
    rig.load(&virtual_strip_args(&s.node_base(), &s.label, false));
    rig.load(&bus_args(&b.node_base(), &b.label, b.target_hw_key.as_deref()));
    rig.settle(400);

    rig.tone("lm.test.tone", 1000.0, amplitude);
    rig.settle(200);

    rig.route("lm.test.tone", &s.node_base(), true);
    rig.route(&s.out_node(), &b.in_node(), true);
    rig.route(&b.tap_node(), SINK, true);

    let strip_meter = rig.tap("test-strip", &s.out_node());
    let bus_meter = rig.tap("test-bus", &b.tap_node());
    rig.settle(500);

    make_transparent(&rig, &s.control_node());
    rig.set_props(&b.in_node(), &params::filter_params(&[("lim:enabled", 0.0)]));
    rig.set_props(&b.in_node(), &params::channel_volumes(1.0));
    rig.settle(300);

    (rig, strip_meter, bus_meter, s, b)
}

// ---- tests -----------------------------------------------------------------

/// The cleanliness invariant: every node we create must vanish with the module
/// that made it. A leak here means stale devices in the user's session.
#[test]
#[ignore = "requires a PipeWire daemon; run with `make test-audio`"]
fn strip_module_appears_and_vanishes() {
    let mut rig = Rig::new();
    let s = strip(1);

    assert!(!rig.node_exists(&s.node_base()), "graph must start clean");

    rig.load(&virtual_strip_args(&s.node_base(), &s.label, false));
    rig.settle(400);

    assert!(rig.node_exists(&s.node_base()), "strip sink did not appear");
    assert!(rig.node_exists(&s.out_node()), "strip output did not appear");
    assert_eq!(
        rig.node_media_class(&s.node_base()).as_deref(),
        Some("Audio/Sink"),
        "apps must see the strip as a playback device"
    );

    rig.modules.clear(); // drop unloads the module
    rig.settle(400);

    assert_eq!(
        rig.node_names_starting_with("lm."),
        Vec::<String>::new(),
        "unloading must leave zero lm.* nodes behind"
    );
}

/// B buses are the virtual microphones other apps select.
#[test]
#[ignore = "requires a PipeWire daemon; run with `make test-audio`"]
fn b_bus_appears_as_a_microphone() {
    let mut rig = Rig::new();
    let b = BusState {
        id: lm_protocol::BusId::B1,
        label: "Test B1".into(),
        target_hw_key: None,
        target_label: None,
        online: true,
        gain_db: 0.0,
        mute: false,
        limiter: LimiterParams::default(),
        extra_delay_ms: 0.0,
        device_latency_ms: None,
    };

    rig.load(&bus_args(&b.node_base(), &b.label, None));
    rig.settle(400);

    assert_eq!(
        rig.node_media_class(&b.node_base()).as_deref(),
        Some("Audio/Source"),
        "a B bus must be selectable as a microphone"
    );
    assert!(rig.node_exists(&b.in_node()), "bus mix input did not appear");
}

/// Toggling a route must create and destroy real links, not just bookkeeping.
#[test]
#[ignore = "requires a PipeWire daemon; run with `make test-audio`"]
fn routing_matrix_creates_and_destroys_links() {
    let mut rig = Rig::new();
    let s = strip(1);
    let b = bus_a1();

    rig.load(&virtual_strip_args(&s.node_base(), &s.label, false));
    rig.load(&bus_args(&b.node_base(), &b.label, b.target_hw_key.as_deref()));
    rig.settle(500);

    assert_eq!(rig.link_count(&s.out_node(), &b.in_node()), 0, "no links before routing");

    rig.route(&s.out_node(), &b.in_node(), true);
    rig.settle(400);
    assert_eq!(
        rig.link_count(&s.out_node(), &b.in_node()),
        2,
        "a stereo route is exactly two links: FL->FL and FR->FR"
    );

    rig.route(&s.out_node(), &b.in_node(), false);
    rig.settle(400);
    assert_eq!(rig.link_count(&s.out_node(), &b.in_node()), 0, "route off must tear the links down");
}

/// The end-to-end proof: a known sine played into a strip comes out of the bus
/// at the level it went in, having passed through both LSP filter chains.
#[test]
#[ignore = "requires a PipeWire daemon; run with `make test-audio`"]
fn tone_travels_the_full_chain_at_the_expected_level() {
    // -6 dBFS peak, -9 dBFS RMS for a sine.
    let (rig, strip_meter, bus_meter, _s, _b) = full_chain(0.5);

    let [strip_peak, _, strip_rms, _] = rig.measure(&strip_meter, 500);
    assert!(
        (strip_peak - -6.02).abs() < 1.5,
        "strip peak {strip_peak} dBFS, expected about -6; is audio reaching the strip at all?"
    );
    assert!((strip_rms - -9.03).abs() < 1.5, "strip rms {strip_rms} dBFS, expected about -9");

    let [bus_peak, _, bus_rms, _] = rig.measure(&bus_meter, 500);
    assert!(
        (bus_peak - -6.02).abs() < 1.5,
        "bus peak {bus_peak} dBFS, expected about -6; the routing matrix or limiter changed the level"
    );
    assert!((bus_rms - -9.03).abs() < 1.5, "bus rms {bus_rms} dBFS, expected about -9");
}

/// Volume is applied as a Props pod carrying *linear* gain. If `db_to_linear`
/// were wrong — or the pod went to the wrong node — the level would not move
/// by the amount asked for.
#[test]
#[ignore = "requires a PipeWire daemon; run with `make test-audio`"]
fn strip_gain_moves_the_metered_level_by_the_requested_db() {
    let (rig, _strip_meter, bus_meter, s, _b) = full_chain(0.5);

    let before = rig.measure(&bus_meter, 500)[0];
    assert!(before > -20.0, "no signal to attenuate (peak {before} dBFS)");

    rig.set_props(&s.control_node(), &params::channel_volumes(params::db_to_linear(-12.0)));
    rig.settle(300);

    let after = rig.measure(&bus_meter, 500)[0];
    let delta = before - after;
    assert!(
        (delta - 12.0).abs() < 1.5,
        "asked for -12 dB, meter moved {delta:.2} dB ({before:.2} -> {after:.2})"
    );
}

/// Mute must actually silence the audio, not just grey out a button.
#[test]
#[ignore = "requires a PipeWire daemon; run with `make test-audio`"]
fn mute_silences_the_strip() {
    let (rig, _strip_meter, bus_meter, s, _b) = full_chain(0.5);

    let before = rig.measure(&bus_meter, 400)[0];
    assert!(before > -20.0, "no signal to mute (peak {before} dBFS)");

    rig.set_props(&s.control_node(), &params::mute(true));
    rig.settle(300);
    let muted = rig.measure(&bus_meter, 400)[0];
    assert!(muted < -60.0, "muted strip still metering {muted} dBFS");

    rig.set_props(&s.control_node(), &params::mute(false));
    rig.settle(300);
    let unmuted = rig.measure(&bus_meter, 400)[0];
    assert!(unmuted > -20.0, "unmute did not restore audio (peak {unmuted} dBFS)");
}

/// The gate threshold is written as linear gain. A gate set well above the
/// signal must close; set well below, it must pass. This is the DSP-control
/// path end to end: dB -> linear -> Props -> LSP control port -> audible.
#[test]
#[ignore = "requires a PipeWire daemon; run with `make test-audio`"]
fn gate_threshold_opens_and_closes_the_signal() {
    let (rig, _strip_meter, bus_meter, s, _b) = full_chain(0.5); // -6 dBFS

    // Threshold far above the signal: the gate should shut it out.
    rig.set_props(
        &s.control_node(),
        &params::filter_params(&[
            ("gate:enabled", 1.0),
            ("gate:gt", params::db_to_linear(-1.0)),
            ("gate:at", 1.0),
            ("gate:rt", 10.0),
            ("gate:hold", 0.0),
        ]),
    );
    rig.settle(400);
    let closed = rig.measure(&bus_meter, 500)[0];

    // Threshold far below the signal: it should pass again.
    rig.set_props(
        &s.control_node(),
        &params::filter_params(&[("gate:gt", params::db_to_linear(-60.0))]),
    );
    rig.settle(400);
    let open = rig.measure(&bus_meter, 500)[0];

    assert!(
        open - closed > 12.0,
        "gate made little difference: closed {closed:.1} dBFS vs open {open:.1} dBFS"
    );
    assert!(open > -20.0, "gate never reopened (peak {open} dBFS)");
}

/// LIM must hold the signal at the ceiling the user set. The LSP limiter ships
/// with automatic level regulation and gain boost on; with those the output sat
/// at −7.85 dBFS for a −12 dB ceiling (Phase-0 measurement), so the bus config
/// pins both off. Bus-only rig (no strip) so it does not depend on the EQ plugin.
#[test]
#[ignore = "requires a PipeWire daemon; run with `make test-audio`"]
fn limiter_holds_the_signal_at_the_ceiling() {
    let mut rig = Rig::new();
    let b = bus_a1();

    rig.want_control(&b.in_node());
    rig.load(&bus_args(&b.node_base(), &b.label, b.target_hw_key.as_deref()));
    rig.settle(400);

    rig.tone("lm.test.tone", 1000.0, 0.5); // −6 dBFS
    rig.settle(200);
    rig.route("lm.test.tone", &b.in_node(), true);
    rig.route(&b.tap_node(), SINK, true);
    let bus_meter = rig.tap("test-bus", &b.tap_node());
    rig.settle(500);

    rig.set_props(&b.in_node(), &params::channel_volumes(1.0));
    rig.set_props(
        &b.in_node(),
        &params::filter_params(&[
            ("lim:enabled", 1.0),
            ("lim:th", params::db_to_linear(-12.0)),
            ("lim:rt", 50.0),
        ]),
    );
    rig.settle(800);

    let peak = rig.measure(&bus_meter, 500)[0];
    assert!(
        (peak - -12.0).abs() < 1.0,
        "limiter ceiling −12 dB, bus peak {peak:.2} dBFS; alr/boost not pinned off?"
    );
}

// ---- single-node mixer (LM_ENGINE=mixer) -------------------------------------
//
// These drive the real engine thread (`engine::spawn`) instead of assembling
// parts: commands in, `MeterFrame`s out, exactly as the GUI uses it. The rig
// only supplies the tone and watches the graph. Phase-1 acceptance of
// docs/PlanEngineEinzelnode.md.

use lm_engine::engine::{spawn, EngineHandle};
use lm_protocol::{BusId, EngineCommand, EngineEvent, Target};

/// Default profile without a capture device: System, Music, Chat (ids 1–3);
/// System → A1 (the test sink), Chat → A1 + B1.
const SYSTEM: u32 = 1;

struct MixerRig {
    rig: Rig,
    engine: EngineHandle,
    stopped: bool,
    /// `app.buses` order from the last State event, to index MeterFrame.buses.
    bus_order: Vec<BusId>,
    /// Last full State event.
    state: Option<lm_protocol::AppState>,
    /// Spectrum frames received by `pump` (newest last).
    spectra: Vec<lm_protocol::SpectrumFrame>,
    dynamics: Vec<lm_protocol::DynamicsFrame>,
}

impl MixerRig {
    fn new() -> Self {
        require_private_daemon();
        // Fresh profile every test: the engine saves on shutdown, and a gain
        // left at −12 dB by one test must not leak into the next.
        if let Ok(cfg) = std::env::var("XDG_CONFIG_HOME") {
            let _ = std::fs::remove_dir_all(std::path::Path::new(&cfg).join("linuxmeeter"));
        }
        std::env::set_var("LM_ENGINE", "mixer");
        let rig = Rig::new();
        // A previous test's engine must be gone, or its lm.strip.1 would
        // capture our tone (name lookups find the stale node first).
        for _ in 0..40 {
            if engine_nodes(&rig).is_empty() {
                break;
            }
            rig.settle(50);
        }
        assert_eq!(engine_nodes(&rig), Vec::<String>::new(), "graph not clean before the test");
        let engine = spawn();
        let mut m = Self { rig, engine, stopped: false, bus_order: Vec::new(), state: None, spectra: Vec::new(), dynamics: Vec::new() };
        m.pump(800);
        assert!(!m.bus_order.is_empty(), "engine never reported its state (graph not built?)");
        m
    }

    /// Run the rig loop for `ms`, collecting meter frames meanwhile.
    fn pump(&mut self, ms: u64) -> Vec<lm_protocol::MeterFrame> {
        let mut frames = Vec::new();
        let steps = (ms / 50).max(1);
        for _ in 0..steps {
            self.rig.settle(50);
            while let Ok(ev) = self.engine.evt_rx.try_recv() {
                match ev {
                    EngineEvent::Meters(f) => frames.push(f),
                    EngineEvent::State(s) => {
                        self.bus_order = s.buses.iter().map(|b| b.id).collect();
                        self.state = Some(s);
                    }
                    EngineEvent::Spectrum(f) => self.spectra.push(f),
                    EngineEvent::Dynamics(f) => self.dynamics.push(f),
                    _ => {}
                }
            }
        }
        frames
    }

    fn send(&self, cmd: EngineCommand) {
        self.engine.cmd_tx.send(cmd).map_err(|_| "engine gone").unwrap();
    }

    /// [peak, rms] in dBFS (left channel) over a window: max peak, median rms.
    /// Median, not mean: one silent frame (the DSP chain being swapped in
    /// shortly after startup) would drag a dB mean down by several dB.
    fn level(frames: &[lm_protocol::MeterFrame], pick: impl Fn(&lm_protocol::MeterFrame) -> [f32; 4]) -> [f32; 2] {
        let vals: Vec<[f32; 4]> = frames.iter().skip(2).map(pick).collect();
        assert!(!vals.is_empty(), "no meter frames arrived");
        let peak = vals.iter().map(|v| v[0]).fold(f32::NEG_INFINITY, f32::max);
        let mut rms: Vec<f32> = vals.iter().map(|v| v[2]).collect();
        rms.sort_by(f32::total_cmp);
        [peak, rms[rms.len() / 2]]
    }

    fn strip_level(&mut self, strip: u32, ms: u64) -> [f32; 2] {
        let frames = self.pump(ms);
        Self::level(&frames, |f| f.strips[(strip - 1) as usize])
    }

    fn bus_level(&mut self, bus: BusId, ms: u64) -> [f32; 2] {
        let idx = self.bus_order.iter().position(|b| *b == bus).expect("bus in state");
        let frames = self.pump(ms);
        Self::level(&frames, |f| f.buses[idx])
    }

    /// Tone into the System strip's virtual sink.
    fn play_into_system(&mut self) {
        self.rig.tone("lm.test.tone", 1000.0, 0.5);
        self.rig.settle(200);
        self.rig.route("lm.test.tone", "lm.strip.1", true);
        self.pump(600);
    }

    /// Shut the engine down and give the server time to drop its objects.
    fn stop(&mut self) {
        if !self.stopped {
            self.stopped = true;
            let _ = self.engine.cmd_tx.send(EngineCommand::Shutdown);
            self.pump(800);
        }
    }

}

/// A failing assertion must still stop the engine; otherwise its lm.* nodes
/// outlive the test and the next one links into them.
impl Drop for MixerRig {
    fn drop(&mut self) {
        self.stop();
    }
}

fn engine_nodes(rig: &Rig) -> Vec<String> {
    rig.node_names_starting_with("lm.")
        .into_iter()
        .filter(|n| !n.starts_with("lm.test.") && !n.starts_with("lm.meter."))
        .collect()
}

/// The point of the single-node engine: three strips and four buses become
/// one mixer node plus one device per virtual strip and per B bus — and all
/// of it disappears on exit.
#[test]
#[ignore = "requires a PipeWire daemon; run with `make test-audio`"]
fn mixer_graph_is_one_node_plus_devices_and_vanishes_on_exit() {
    let m = MixerRig::new();
    assert_eq!(
        engine_nodes(&m.rig),
        vec!["lm.bus.b1", "lm.bus.b2", "lm.engine", "lm.strip.1", "lm.strip.2", "lm.strip.3"],
        "expected the engine node, three strip sinks, two virtual mics"
    );
    assert_eq!(m.rig.node_media_class("lm.strip.1").as_deref(), Some("Audio/Sink"));
    assert_eq!(m.rig.node_media_class("lm.bus.b1").as_deref(), Some("Audio/Source/Virtual"));
    assert_eq!(m.rig.link_count("lm.strip.1", "lm.engine"), 2, "strip sink monitor → strip.1.FL/FR");
    // The private daemon has one sink, so A1 and A2 both default to it: 2 × FL/FR.
    assert_eq!(m.rig.link_count("lm.engine", SINK), 4, "A1 + A2 → test sink, FL/FR each");
    assert_eq!(m.rig.link_count("lm.engine", "lm.bus.b1"), 2, "B1 → virtual mic");

    let mut m = m;
    m.stop();
    assert_eq!(engine_nodes(&m.rig), Vec::<String>::new(), "exit must leave zero lm.* nodes");
}

#[test]
#[ignore = "requires a PipeWire daemon; run with `make test-audio`"]
fn mixer_tone_arrives_at_strip_and_bus_at_the_expected_level() {
    let mut m = MixerRig::new();
    m.play_into_system();
    let [sp, sr] = m.strip_level(SYSTEM, 600);
    assert!((sp - -6.02).abs() < 0.5, "strip peak {sp} dBFS, expected −6.02");
    assert!((sr - -9.03).abs() < 0.5, "strip rms {sr} dBFS, expected −9.03");
    let [bp, br] = m.bus_level(BusId::A1, 600);
    assert!((bp - -6.02).abs() < 0.5, "A1 peak {bp} dBFS, expected −6.02");
    assert!((br - -9.03).abs() < 0.5, "A1 rms {br} dBFS, expected −9.03");
    let [b1, _] = m.bus_level(BusId::B1, 400);
    assert!(b1 < -60.0, "System is not routed to B1, but B1 meters {b1} dBFS");
    m.stop();
}

#[test]
#[ignore = "requires a PipeWire daemon; run with `make test-audio`"]
fn mixer_strip_gain_moves_the_meter_by_the_requested_db() {
    let mut m = MixerRig::new();
    m.play_into_system();
    let before = m.strip_level(SYSTEM, 500)[0];
    m.send(EngineCommand::SetGain { target: Target::Strip { strip: SYSTEM }, db: -12.0 });
    m.pump(200);
    let after = m.strip_level(SYSTEM, 500)[0];
    assert!(((before - after) - 12.0).abs() < 0.5, "asked −12 dB, moved {:.2} dB", before - after);
    m.stop();
}

#[test]
#[ignore = "requires a PipeWire daemon; run with `make test-audio`"]
fn mixer_mute_and_route_silence_the_bus() {
    let mut m = MixerRig::new();
    m.play_into_system();
    assert!(m.bus_level(BusId::A1, 400)[0] > -10.0, "no signal on A1 to begin with");

    m.send(EngineCommand::SetMute { target: Target::Strip { strip: SYSTEM }, mute: true });
    m.pump(200);
    assert!(m.strip_level(SYSTEM, 400)[0] < -60.0, "muted strip still metering");
    assert!(m.bus_level(BusId::A1, 400)[0] < -60.0, "muted strip still reaches A1");

    m.send(EngineCommand::SetMute { target: Target::Strip { strip: SYSTEM }, mute: false });
    m.send(EngineCommand::SetRoute { strip: SYSTEM, bus: BusId::A1, on: false });
    m.send(EngineCommand::SetRoute { strip: SYSTEM, bus: BusId::B1, on: true });
    m.pump(200);
    assert!(m.bus_level(BusId::A1, 400)[0] < -60.0, "route off, but A1 still has signal");
    let b1 = m.bus_level(BusId::B1, 400)[0];
    assert!((b1 - -6.02).abs() < 0.5, "route on B1: {b1} dBFS, expected −6.02");

    m.send(EngineCommand::SetMute { target: Target::Bus { bus: BusId::B1 }, mute: true });
    m.pump(200);
    assert!(m.bus_level(BusId::B1, 400)[0] < -60.0, "muted bus still metering");
    m.stop();
}

#[test]
#[ignore = "requires a PipeWire daemon; run with `make test-audio`"]
fn mixer_solo_silences_the_other_strips() {
    let mut m = MixerRig::new();
    m.play_into_system();
    m.send(EngineCommand::SetSolo { strip: 3, solo: true }); // Chat
    m.pump(200);
    assert!(m.strip_level(SYSTEM, 400)[0] < -60.0, "System must fall silent while Chat is soloed");
    m.send(EngineCommand::SetSolo { strip: 3, solo: false });
    m.pump(200);
    assert!(m.strip_level(SYSTEM, 400)[0] > -10.0, "unsolo must restore System");
    m.stop();
}

// ---- single-node mixer: built-in LV2 chain (Phase 2) -------------------------

use lm_protocol::{CompParams, EqBand, EqParams, GateParams};

impl MixerRig {
    /// The LV2 host loads in the background (~2 s), so DSP effects appear a
    /// little after the graph. Poll until `ok` holds on the measured level.
    fn wait_level(&mut self, what: &str, mut level: impl FnMut(&mut Self) -> f32, ok: impl Fn(f32) -> bool) -> f32 {
        let mut last = f32::NAN;
        for _ in 0..20 {
            last = level(self);
            if ok(last) {
                return last;
            }
        }
        panic!("{what}: condition never met, last level {last:.2} dBFS");
    }
}

#[test]
#[ignore = "requires a PipeWire daemon; run with `make test-audio`"]
fn mixer_gate_closes_and_opens() {
    let mut m = MixerRig::new();
    m.play_into_system();
    let closed = GateParams { enabled: true, threshold_db: -1.0, attack_ms: 1.0, release_ms: 10.0, hold_ms: 0.0, range_db: lm_protocol::GATE_RANGE_DEFAULT_DB };
    m.send(EngineCommand::SetGateParams { strip: SYSTEM, params: closed });
    // The closed gate lowers by its range: −24 dB by default (what the LSP
    // gate did, so older profiles sound the same).
    let shut = m.wait_level("gate above the signal", |m| m.strip_level(SYSTEM, 400)[0], |l| l < -20.0);
    assert!((shut - (-6.02 - 24.0)).abs() < 1.0, "closed gate: {shut:.2} dBFS, expected −30");
    m.send(EngineCommand::SetGateParams { strip: SYSTEM, params: GateParams { threshold_db: -60.0, ..closed } });
    let open = m.wait_level("gate below the signal", |m| m.strip_level(SYSTEM, 400)[0], |l| l > -10.0);
    assert!((open - -6.02).abs() < 0.5, "open gate must pass unchanged: {open:.2}");
    m.stop();
}

/// RANGE: how far the closed gate lowers; the deepest setting is silence.
#[test]
#[ignore = "requires a PipeWire daemon; run with `make test-audio`"]
fn mixer_gate_range_sets_the_depth() {
    let mut m = MixerRig::new();
    m.play_into_system();
    let closed = GateParams { enabled: true, threshold_db: -1.0, attack_ms: 1.0, release_ms: 10.0, hold_ms: 1.0, range_db: -60.0 };
    m.send(EngineCommand::SetGateParams { strip: SYSTEM, params: closed });
    let shut = m.wait_level("gate with range −60", |m| m.strip_level(SYSTEM, 400)[0], |l| l < -50.0);
    assert!((shut - (-6.02 - 60.0)).abs() < 1.0, "range −60: {shut:.2} dBFS, expected −66");
    let silent = GateParams { range_db: lm_protocol::GATE_RANGE_MIN_DB, ..closed };
    m.send(EngineCommand::SetGateParams { strip: SYSTEM, params: silent });
    // The meters bottom out at −90 dBFS: that is what silence reads.
    m.wait_level("gate with the deepest range", |m| m.strip_level(SYSTEM, 400)[0], |l| l <= -89.9);
    m.stop();
}

#[test]
#[ignore = "requires a PipeWire daemon; run with `make test-audio`"]
fn mixer_compressor_reduces_the_level() {
    let mut m = MixerRig::new();
    m.play_into_system();
    let comp = CompParams { enabled: true, threshold_db: -30.0, ratio: 4.0, attack_ms: 1.0, release_ms: 50.0, makeup_db: 0.0 };
    m.send(EngineCommand::SetCompParams { strip: SYSTEM, params: comp });
    m.wait_level("compressor at −30 dB / 4:1", |m| m.strip_level(SYSTEM, 400)[0], |l| l < -15.0);
    m.stop();
}

#[test]
#[ignore = "requires a PipeWire daemon; run with `make test-audio`"]
fn mixer_eq_band_raises_the_level() {
    let mut m = MixerRig::new();
    m.play_into_system();
    let mut eq = EqParams::default();
    eq.enabled = true;
    eq.bands[0] = EqBand { kind: lm_protocol::EqBandKind::Peak, freq_hz: 1000.0, gain_db: 6.0, q: 1.0 };
    // The rig's tone is 1 kHz: a +6 dB bell there lifts −6 dBFS to about 0.
    m.send(EngineCommand::SetEqParams { strip: SYSTEM, params: eq });
    let l = m.wait_level("+6 dB EQ band at 1 kHz", |m| m.strip_level(SYSTEM, 400)[0], |l| l > -3.0);
    assert!((l - -0.02).abs() < 1.0, "expected ≈0 dBFS, got {l:.2}");
    m.stop();
}

/// The EQ preamp (LSP `g_in`) scales the whole strip: −12 dB moves the
/// −6.02 dBFS tone to −18.
#[test]
#[ignore = "requires a PipeWire daemon; run with `make test-audio`"]
fn mixer_eq_preamp_moves_the_level() {
    let mut m = MixerRig::new();
    m.play_into_system();
    let eq = EqParams { enabled: true, preamp_db: -12.0, ..EqParams::default() };
    m.send(EngineCommand::SetEqParams { strip: SYSTEM, params: eq });
    let l = m.wait_level("EQ preamp −12 dB", |m| m.strip_level(SYSTEM, 400)[0], |l| l < -15.0);
    assert!((l - -18.02).abs() < 0.5, "expected −18.02 dBFS, got {l:.2}");
    m.stop();
}

/// The seven extra panel bands live at indices 8–14, which only exist on the
/// 16-band EQ: a +6 dB bell at 1 kHz on band 12 must be audible.
#[test]
#[ignore = "requires a PipeWire daemon; run with `make test-audio`"]
fn mixer_eq_extra_bands_take_effect() {
    let mut m = MixerRig::new();
    m.play_into_system();
    let mut eq = EqParams::default();
    eq.enabled = true;
    eq.bands[12] = EqBand { kind: lm_protocol::EqBandKind::Peak, freq_hz: 1000.0, gain_db: 6.0, q: 1.0 };
    m.send(EngineCommand::SetEqParams { strip: SYSTEM, params: eq });
    let l = m.wait_level("+6 dB on band 12 at 1 kHz", |m| m.strip_level(SYSTEM, 400)[0], |l| l > -3.0);
    assert!((l - -0.02).abs() < 1.0, "expected ≈0 dBFS, got {l:.2}");
    m.stop();
}

/// Live analysis for the EQ panel: the 1 kHz tone shows at −6 dBFS before
/// the EQ and at ≈0 after a +6 dB bell; nothing at 100 Hz; switching the
/// analyzer off stops the frames.
#[test]
#[ignore = "requires a PipeWire daemon; run with `make test-audio`"]
fn mixer_analyzer_shows_the_spectrum_before_and_after_the_eq() {
    let mut m = MixerRig::new();
    m.play_into_system();
    let mut eq = EqParams::default();
    eq.enabled = true;
    eq.bands[1] = EqBand { kind: lm_protocol::EqBandKind::Peak, freq_hz: 1000.0, gain_db: 6.0, q: 1.0 };
    m.send(EngineCommand::SetEqParams { strip: SYSTEM, params: eq });
    m.send(EngineCommand::SetAnalyzer { strip: Some(SYSTEM) });
    m.pump(800);
    let f = m.spectra.last().cloned().expect("no spectrum frames while the analyzer is on");
    assert_eq!(f.strip, SYSTEM);
    assert_eq!((f.pre.len(), f.post.len()), (lm_protocol::SPECTRUM_POINTS, lm_protocol::SPECTRUM_POINTS));
    let near = |hz: f32| {
        (0..lm_protocol::SPECTRUM_POINTS)
            .min_by(|&a, &b| {
                (lm_protocol::spectrum_freq(a) / hz).ln().abs().total_cmp(&(lm_protocol::spectrum_freq(b) / hz).ln().abs())
            })
            .unwrap()
    };
    let (pre, post) = (f.pre[near(1000.0)], f.post[near(1000.0)]);
    assert!((-7.6..=-5.5).contains(&pre), "pre-EQ at 1 kHz: {pre:.2} dBFS, expected ≈ −6");
    assert!((post - (pre + 6.0)).abs() < 1.0, "post-EQ must be ≈6 dB above pre: pre {pre:.2}, post {post:.2}");
    assert!(f.pre[near(100.0)] < -50.0 && f.post[near(100.0)] < -50.0, "nothing at 100 Hz");

    m.send(EngineCommand::SetAnalyzer { strip: None });
    m.pump(300);
    m.spectra.clear();
    m.pump(500);
    assert!(m.spectra.is_empty(), "analyzer off must stop the frames");
    m.stop();
}

/// Dynamics panel levels: input before the gate, gate = after the gate
/// (compressor input), output after gate + compressor but before the EQ (an
/// EQ boost must not show up).
#[test]
#[ignore = "requires a PipeWire daemon; run with `make test-audio`"]
fn mixer_dynamics_levels_frame_gate_and_compressor() {
    let mut m = MixerRig::new();
    m.play_into_system();
    let mut eq = EqParams::default();
    eq.enabled = true;
    eq.bands[1] = EqBand { kind: lm_protocol::EqBandKind::Peak, freq_hz: 1000.0, gain_db: 6.0, q: 1.0 };
    m.send(EngineCommand::SetEqParams { strip: SYSTEM, params: eq });
    m.send(EngineCommand::SetAnalyzer { strip: Some(SYSTEM) });
    m.pump(800);
    let last = |m: &MixerRig| {
        let f = *m.dynamics.last().expect("no dynamics frames while the analyzer is on");
        assert_eq!(f.strip, SYSTEM);
        (f.input_db, f.gate_db, f.output_db)
    };
    let (i, g, o) = last(&m);
    assert!((i - -6.02).abs() < 0.5, "input {i:.2} dBFS, expected −6.02");
    assert!((g - i).abs() < 0.5 && (o - i).abs() < 0.5, "dynamics off, EQ boost excluded: in {i:.2}, gate {g:.2}, out {o:.2}");

    let comp = lm_protocol::CompParams { enabled: true, threshold_db: -30.0, ratio: 10.0, attack_ms: 1.0, release_ms: 50.0, makeup_db: 0.0 };
    m.send(EngineCommand::SetCompParams { strip: SYSTEM, params: comp });
    m.pump(800);
    let (i, g, o) = last(&m);
    assert!((i - -6.02).abs() < 0.5 && (g - i).abs() < 0.5, "input and gate output stay before the compressor: in {i:.2}, gate {g:.2}");
    assert!(o < g - 10.0, "compressor at −30 dB / 10:1 must reduce: comp in {g:.2}, out {o:.2}");

    m.send(EngineCommand::SetCompParams { strip: SYSTEM, params: lm_protocol::CompParams::default() });
    let gate = lm_protocol::GateParams { enabled: true, threshold_db: -3.0, attack_ms: 1.0, release_ms: 20.0, hold_ms: 1.0, range_db: lm_protocol::GATE_RANGE_DEFAULT_DB };
    m.send(EngineCommand::SetGateParams { strip: SYSTEM, params: gate });
    m.pump(800);
    let (i, g, o) = last(&m);
    // −24 dB is the LSP default `gr`; the dynamics panel draws its gate step with it.
    assert!((g - (i - 24.0)).abs() < 1.0, "closed gate must reduce by 24 dB: in {i:.2}, gate {g:.2}");
    assert!((o - g).abs() < 0.5, "compressor off: out = gate output ({g:.2} vs {o:.2})");

    m.send(EngineCommand::SetAnalyzer { strip: None });
    m.pump(300);
    m.dynamics.clear();
    m.pump(500);
    assert!(m.dynamics.is_empty(), "analyzer off must stop the frames");
    m.stop();
}

/// The bus limiter runs post-fader and holds the ceiling exactly (alr/boost
/// pinned off): a −6 dBFS tone under a −12 dB ceiling leaves A1 at −12.
#[test]
#[ignore = "requires a PipeWire daemon; run with `make test-audio`"]
fn mixer_limiter_holds_the_bus_ceiling() {
    let mut m = MixerRig::new();
    m.play_into_system();
    let lim = lm_protocol::LimiterParams { enabled: true, threshold_db: -12.0, release_ms: 50.0 };
    m.send(EngineCommand::SetLimiterParams { bus: BusId::A1, params: lim });
    let l = m.wait_level("A1 limiter at −12 dB", |m| m.bus_level(BusId::A1, 400)[0], |l| l < -10.0);
    assert!((l - -12.0).abs() < 0.5, "ceiling −12 dB, A1 peak {l:.2}");
    assert!((m.strip_level(SYSTEM, 400)[0] - -6.02).abs() < 0.5, "the limiter must not touch the strip");
    m.stop();
}

/// "+" / remove in the UI: a new virtual strip gets its own sink, its audio
/// reaches A1 (default route); removing it takes the sink away while the
/// other strips keep working. A new hardware strip starts without a device.
#[test]
#[ignore = "requires a PipeWire daemon; run with `make test-audio`"]
fn mixer_strips_can_be_added_and_removed() {
    let mut m = MixerRig::new();
    let before = m.state.clone().expect("initial state");
    assert!(before.can_edit_strips, "single-node engine must allow editing strips");
    let n_before = before.strips.len();

    m.send(EngineCommand::AddStrip { kind: StripKind::Virtual });
    m.pump(1500);
    let st = m.state.clone().unwrap();
    assert_eq!(st.strips.len(), n_before + 1);
    let new = st.strips.last().unwrap().clone();
    assert_eq!(new.kind, StripKind::Virtual);
    assert!(engine_nodes(&m.rig).contains(&new.node_base()), "no sink {} after AddStrip", new.node_base());

    m.rig.tone("lm.test.tone", 1000.0, 0.5);
    m.rig.settle(200);
    m.rig.route("lm.test.tone", &new.node_base(), true);
    let a1 = m.wait_level("tone into the added strip on A1", |m| m.bus_level(BusId::A1, 400)[0], |l| (l + 6.02).abs() < 0.5);
    assert!((a1 + 6.02).abs() < 0.5, "added strip on A1: {a1:.2}");
    m.rig.route("lm.test.tone", &new.node_base(), false);

    m.send(EngineCommand::RemoveStrip { strip: new.id });
    m.pump(1500);
    let st = m.state.clone().unwrap();
    assert_eq!(st.strips.len(), n_before);
    assert!(!st.strips.iter().any(|s| s.id == new.id));
    assert!(!engine_nodes(&m.rig).contains(&new.node_base()), "sink {} survived RemoveStrip", new.node_base());

    // The remaining strips still work after the engine node was rebuilt twice.
    m.rig.route("lm.test.tone", "lm.strip.1", true);
    let a1 = m.wait_level("System strip after remove", |m| m.bus_level(BusId::A1, 400)[0], |l| (l + 6.02).abs() < 0.5);
    assert!((a1 + 6.02).abs() < 0.5, "System on A1 after remove: {a1:.2}");

    m.send(EngineCommand::AddStrip { kind: StripKind::Hardware });
    m.pump(800);
    let hw = m.state.clone().unwrap().strips.last().unwrap().clone();
    assert_eq!((hw.kind, hw.hw_key.as_deref()), (StripKind::Hardware, None));
    m.stop();
    assert!(engine_nodes(&m.rig).is_empty(), "lm.* nodes left after exit: {:?}", engine_nodes(&m.rig));
}

/// Double-click rename: an idle virtual strip's system device takes the new
/// name at once and still carries audio; a device an app is playing into
/// keeps its old system name (recreating it would drop the stream) while the
/// strip label changes anyway.
#[test]
#[ignore = "requires a PipeWire daemon; run with `make test-audio`"]
fn mixer_rename_updates_idle_device_and_spares_busy_one() {
    let mut m = MixerRig::new();
    m.send(EngineCommand::SetStripLabel { strip: 2, label: "  Spiele ".into() });
    m.pump(1200);
    let st = m.state.clone().unwrap();
    assert_eq!(st.strips.iter().find(|s| s.id == 2).unwrap().label, "Spiele");
    assert_eq!(m.rig.node_description("lm.strip.2").as_deref(), Some("LM Spiele"));

    m.rig.tone("lm.test.tone", 1000.0, 0.5);
    m.rig.settle(200);
    m.rig.route("lm.test.tone", "lm.strip.2", true);
    let a1 = m.wait_level("renamed strip on A1", |m| m.bus_level(BusId::A1, 400)[0], |l| (l + 6.02).abs() < 0.5);
    assert!((a1 + 6.02).abs() < 0.5, "renamed strip on A1: {a1:.2}");

    // Busy: tone still linked into lm.strip.2.
    m.send(EngineCommand::SetStripLabel { strip: 2, label: "Musik".into() });
    m.pump(1200);
    let st = m.state.clone().unwrap();
    assert_eq!(st.strips.iter().find(|s| s.id == 2).unwrap().label, "Musik");
    assert_eq!(m.rig.node_description("lm.strip.2").as_deref(), Some("LM Spiele"), "busy device must not be recreated");
    let a1 = m.bus_level(BusId::A1, 600)[0];
    assert!((a1 + 6.02).abs() < 0.5, "stream interrupted by rename: {a1:.2}");
    m.stop();
}

/// Output sync: a strip on A1 and A2 with sync on, A1 with +300 ms extra
/// delay (the test sinks report no latency; in real life the automatic part
/// comes from a slow Bluetooth sink). A1 must start ~300 ms after A2 — at the
/// same level — and without sync both start together.
#[test]
#[ignore = "requires a PipeWire daemon; run with `make test-audio`"]
fn mixer_sync_delays_the_faster_bus() {
    fn onset(frames: &[lm_protocol::MeterFrame], idx: usize) -> Option<usize> {
        frames.iter().position(|f| f.buses[idx][0] > -20.0)
    }
    let mut m = MixerRig::new();
    m.send(EngineCommand::SetRoute { strip: 1, bus: BusId::A2, on: true });
    m.send(EngineCommand::SetStripSync { strip: 1, on: true });
    m.send(EngineCommand::SetBusExtraDelay { bus: BusId::A1, ms: 300.0 });
    m.pump(1000);
    let st = m.state.clone().unwrap();
    assert!(st.strips[0].sync);
    assert_eq!(st.buses.iter().find(|b| b.id == BusId::A1).unwrap().extra_delay_ms, 300.0);
    // The state shows what the DSP really applies (read back from the RT controls).
    let shown = &st.strips[0].sync_delay_ms;
    assert!((shown.get(&BusId::A1).copied().unwrap_or(0.0) - 300.0).abs() < 1.0, "shown delays {shown:?}");
    assert!(!shown.contains_key(&BusId::A2), "slowest bus is not delayed: {shown:?}");
    let a1 = m.bus_order.iter().position(|b| *b == BusId::A1).unwrap();
    let a2 = m.bus_order.iter().position(|b| *b == BusId::A2).unwrap();

    m.rig.tone("lm.test.tone", 1000.0, 0.5);
    m.rig.settle(200);
    m.rig.route("lm.test.tone", "lm.strip.1", true);
    let frames = m.pump(1500);
    let (t1, t2) = (onset(&frames, a1).expect("A1 never sounded"), onset(&frames, a2).expect("A2 never sounded"));
    let lag_ms = (t1 as f32 - t2 as f32) * 1000.0 / 30.0;
    assert!((lag_ms - 300.0).abs() < 100.0, "A1 lags A2 by {lag_ms:.0} ms (frames {t1} vs {t2}), want ~300");
    let lvl = MixerRig::level(&frames[t1 + 3..], |f| f.buses[a1]);
    assert!((lvl[0] + 6.02).abs() < 0.5, "delayed A1 level {:.2}", lvl[0]);

    // Sync off: both buses again start together.
    m.rig.route("lm.test.tone", "lm.strip.1", false);
    m.send(EngineCommand::SetStripSync { strip: 1, on: false });
    m.pump(1000);
    m.rig.route("lm.test.tone", "lm.strip.1", true);
    let frames = m.pump(1000);
    let (t1, t2) = (onset(&frames, a1).unwrap(), onset(&frames, a2).unwrap());
    assert!(t1.abs_diff(t2) <= 1, "without sync A1/A2 differ by {} frames", t1.abs_diff(t2));
    m.stop();
}

