//! Integration tests against a real PipeWire daemon — the real engine thread,
//! its built-in effects, real audio samples — with no hardware, no plugins and
//! no human listening.
//!
//! These are `#[ignore]`d so a bare `cargo test` never touches an audio graph.
//! Run them with `make test-audio`, which starts a private daemon (a null sink,
//! no session manager, its own socket) and points this process at it.
//!
//! The tests drive `engine::spawn()` exactly as the GUI does: commands in,
//! meter frames out. The rig supplies the tone and watches the graph with the
//! engine's own `LinkManager` and registry parser, so a regression shows up
//! here as silence or a wrong level, exactly as a user would hear it.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use lm_engine::links::LinkManager;
use lm_engine::registry::{parse, GraphModel, PortDirection};

use pipewire::context::ContextRc;
use pipewire::core::CoreRc;
use pipewire::main_loop::MainLoopRc;
use pipewire::properties::properties;
use pipewire::stream::{StreamFlags, StreamListener, StreamRc};
use pipewire::types::ObjectType;

const RATE: u32 = 48000;
/// The private daemon's null sink (`scripts/with-test-daemon.sh`).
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
}

/// A PipeWire client with a graph model, a link reconciler, and the tone
/// streams a test has created. Everything lives on one main loop.
struct Rig {
    mainloop: MainLoopRc,
    _context: ContextRc,
    core: CoreRc,
    state: Rc<RefCell<State>>,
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
        }));

        // Mirror the engine: track globals and reconcile links whenever ports
        // appear.
        let reg_listener = {
            let state = state.clone();
            let state_rm = state.clone();
            let core_cb = core.clone();
            registry
                .add_listener_local()
                .global(move |global| {
                    let mut s = state.borrow_mut();
                    match global.type_ {
                        ObjectType::Node => {
                            let Some(props) = global.props else { return };
                            let Some(n) = parse::node(global.id, props) else { return };
                            s.model.nodes.insert(global.id, n);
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
                    s.model.remove_global(id);
                    let State { links, model, .. } = &mut *s;
                    links.prune_dead(model);
                })
                .register()
        };

        let rig = Self {
            mainloop,
            _context: context,
            core,
            state,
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

    fn route(&mut self, from: &str, to: &str, on: bool) {
        let mut s = self.state.borrow_mut();
        s.links.set_route(from, to, on);
        let State { links, model, .. } = &mut *s;
        links.reconcile(&self.core, model);
    }

    fn tone(&mut self, name: &str, freq: f32, amplitude: f32) {
        self.tones.push(Tone::new(self.core.clone(), name, None, freq, amplitude));
    }

    /// A tone that says which application it belongs to (`application.name`),
    /// like the tabs of a browser.
    fn app_tone(&mut self, name: &str, app: &str, freq: f32, amplitude: f32) {
        self.tones.push(Tone::new(self.core.clone(), name, Some(app), freq, amplitude));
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


    /// Port names of a node in one direction (sorted).
    fn port_names(&self, node: &str, dir: PortDirection) -> Vec<String> {
        let s = self.state.borrow();
        let Some(n) = s.model.node_by_name(node) else { return Vec::new() };
        let mut v: Vec<String> = s.model.node_ports(n.id, dir).iter().map(|p| p.name.clone()).collect();
        v.sort();
        v
    }

    /// How many links currently join these two nodes.
    fn link_count(&self, out_node: &str, in_node: &str) -> usize {
        let s = self.state.borrow();
        let (Some(o), Some(i)) = (s.model.node_by_name(out_node), s.model.node_by_name(in_node)) else {
            return 0;
        };
        let outs: Vec<u32> = s.model.node_ports(o.id, PortDirection::Out).iter().map(|p| p.id).collect();
        let ins: Vec<u32> = s.model.node_ports(i.id, PortDirection::In).iter().map(|p| p.id).collect();
        s.model.links.values().filter(|l| outs.contains(&l.output_port) && ins.contains(&l.input_port)).count()
    }
}

/// A sine generator: the signal under test.
struct Tone {
    _stream: StreamRc,
    _listener: StreamListener<f32>,
}

impl Tone {
    fn new(core: CoreRc, name: &str, app: Option<&str>, freq: f32, amplitude: f32) -> Self {
        let mut props = properties! {
            *pipewire::keys::MEDIA_TYPE => "Audio",
            *pipewire::keys::MEDIA_CATEGORY => "Playback",
            *pipewire::keys::NODE_NAME => name,
            *pipewire::keys::NODE_AUTOCONNECT => "false",
            "node.virtual" => "true",
        };
        if let Some(app) = app {
            props.insert("application.name", app);
        }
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

// ---- the engine ----------------------------------------------------------------
//
// These drive the real engine thread (`engine::spawn`) instead of assembling
// parts: commands in, `MeterFrame`s out, exactly as the GUI uses it. The rig
// only supplies the tone and watches the graph. Phase-1 acceptance of
// docs/PlanEngineEinzelnode.md.

use lm_engine::engine::{spawn, EngineHandle};
use lm_protocol::{BusId, EngineCommand, EngineEvent, StripKind, Target};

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
    /// Plugin catalog, once the engine's LV2 scan is done.
    catalog: Option<Vec<lm_protocol::PluginInfo>>,
    plugin_errors: Vec<String>,
    profile_errors: Vec<String>,
    network_errors: Vec<String>,
    midi_learned: Vec<lm_protocol::MidiBinding>,
    midi_controls: Vec<(lm_protocol::MidiTarget, lm_protocol::ControlValue)>,
    midi_errors: Vec<String>,
    /// `PluginUi` events: (slot, open).
    plugin_uis: Vec<(u32, bool)>,
    /// Every format any `State` reported as scanning.
    scanning_seen: Vec<lm_protocol::PluginFormat>,
    /// `ExternalLatency` results.
    ext_latency: Vec<Option<f32>>,
}

impl MixerRig {
    fn new() -> Self {
        require_private_daemon();
        // Fresh profile every test: the engine saves on shutdown, and a gain
        // left at −12 dB by one test must not leak into the next.
        if let Ok(cfg) = std::env::var("XDG_CONFIG_HOME") {
            let _ = std::fs::remove_dir_all(std::path::Path::new(&cfg).join("jammeeter"));
        }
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
        let mut m = Self { rig, engine, stopped: false, bus_order: Vec::new(), state: None, spectra: Vec::new(), dynamics: Vec::new(), catalog: None, plugin_errors: Vec::new(), profile_errors: Vec::new(), network_errors: Vec::new(), midi_learned: Vec::new(), midi_controls: Vec::new(), midi_errors: Vec::new(), plugin_uis: Vec::new(), scanning_seen: Vec::new(), ext_latency: Vec::new() };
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
                        self.scanning_seen.extend(s.plugin_scanning.iter().copied());
                        self.state = Some(s);
                    }
                    EngineEvent::Spectrum(f) => self.spectra.push(f),
                    EngineEvent::Dynamics(f) => self.dynamics.push(f),
                    EngineEvent::PluginCatalog(c) => self.catalog = Some(c),
                    EngineEvent::PluginError { message, .. } => self.plugin_errors.push(message),
                    EngineEvent::ProfileError { message } | EngineEvent::FxPresetError { message } => self.profile_errors.push(message),
                    EngineEvent::NetworkError { message } => self.network_errors.push(message),
                    EngineEvent::MidiLearned { binding } => self.midi_learned.push(binding),
                    EngineEvent::MidiControl { target, value } => self.midi_controls.push((target, value)),
                    EngineEvent::MidiError { message } => self.midi_errors.push(message),
                    EngineEvent::PluginUi { slot, open, .. } => self.plugin_uis.push((slot, open)),
                    EngineEvent::ExternalLatency { latency_ms, .. } => self.ext_latency.push(latency_ms),
                    EngineEvent::PluginParam { .. } | EngineEvent::PluginLoad(_) => {}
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
        "expected the engine node, three strip sinks, two virtual mics (no MIDI input: off by default)"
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
    // Radioknopf (BUG-038): Solo auf System nimmt es Chat weg, System klingt.
    m.send(EngineCommand::SetSolo { strip: SYSTEM, solo: true });
    m.pump(200);
    assert!(m.strip_level(SYSTEM, 400)[0] > -10.0, "soloing System must make it audible");
    let soloed: Vec<u32> = m.state.as_ref().expect("state").strips.iter().filter(|s| s.solo).map(|s| s.id).collect();
    assert_eq!(soloed, vec![SYSTEM], "only one strip may be soloed");
    m.send(EngineCommand::SetSolo { strip: SYSTEM, solo: false });
    m.pump(200);
    assert!(m.strip_level(SYSTEM, 400)[0] > -10.0, "unsolo must restore System");
    m.stop();
}

/// Ducking (BUG-047): System (tone) lowers Music (its own tone) by the
/// depth; Music's meter shows it, System stays; switched off, Music is back.
#[test]
#[ignore = "requires a PipeWire daemon; run with `make test-audio`"]
fn mixer_ducking_lowers_the_target_strip() {
    const MUSIC: u32 = 2;
    let mut m = MixerRig::new();
    m.play_into_system();
    m.rig.tone("lm.test.tone2", 500.0, 0.5);
    m.rig.settle(200);
    m.rig.route("lm.test.tone2", "lm.strip.2", true);
    m.pump(600);
    let before = m.strip_level(MUSIC, 400)[0];
    assert!(before > -10.0, "Music has signal: {before}");
    let duck = lm_protocol::DuckParams { enabled: true, threshold_db: -30.0, depth_db: -12.0, attack_ms: 5.0, release_ms: 100.0, targets: vec![MUSIC] };
    m.send(EngineCommand::SetDuckParams { strip: SYSTEM, params: duck.clone() });
    m.pump(400);
    let ducked = m.strip_level(MUSIC, 400)[0];
    assert!((before - ducked - 12.0).abs() < 1.0, "Music lowered by 12 dB: {before} → {ducked}");
    let sys = m.strip_level(SYSTEM, 400)[0];
    assert!((sys - -6.02).abs() < 0.5, "System untouched: {sys}");
    assert_eq!(m.state.as_ref().expect("state").strips[0].duck.targets, vec![MUSIC], "targets in the state");
    m.send(EngineCommand::SetDuckParams { strip: SYSTEM, params: lm_protocol::DuckParams { enabled: false, ..duck } });
    m.pump(600);
    let back = m.strip_level(MUSIC, 400)[0];
    assert!((back - before).abs() < 0.5, "Music back: {back} vs {before}");
    m.stop();
}

// ---- built-in effects (no plugins) ----------------------------------------------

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
    assert_eq!(m.rig.node_description("lm.strip.2").as_deref(), Some("JAM Spiele"));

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
    assert_eq!(m.rig.node_description("lm.strip.2").as_deref(), Some("JAM Spiele"), "busy device must not be recreated");
    let a1 = m.bus_level(BusId::A1, 600)[0];
    assert!((a1 + 6.02).abs() < 0.5, "stream interrupted by rename: {a1:.2}");
    m.stop();
}

/// Adding buses: an A bus outputs to the hardware sink, a B bus gets its own
/// virtual microphone; both carry audio routed to them, and the existing
/// buses keep working after the node rebuild. Removing drops the bus, its
/// device and its routes; at most MAX_BUSES, and the last bus stays.
#[test]
#[ignore = "requires a PipeWire daemon; run with `make test-audio`"]
fn mixer_buses_can_be_added_and_removed() {
    use lm_protocol::{BusKind, MAX_BUSES};
    let a3 = BusId::new(BusKind::A, 3);
    let b3 = BusId::new(BusKind::B, 3);
    let mut m = MixerRig::new();
    m.send(EngineCommand::AddBus { kind: BusKind::A });
    m.send(EngineCommand::AddBus { kind: BusKind::B });
    m.pump(1500);
    let st = m.state.clone().unwrap();
    let ids: Vec<BusId> = st.buses.iter().map(|b| b.id).collect();
    assert_eq!(ids, [BusId::A1, BusId::A2, a3, BusId::B1, BusId::B2, b3], "sorted, next free numbers");
    let bus = |id| st.buses.iter().find(|b| b.id == id).unwrap().clone();
    assert_eq!(bus(a3).target_hw_key.as_deref(), Some(SINK));
    assert_eq!(bus(b3).target_hw_key, None);
    assert!(st.strips.iter().all(|s| s.routes.get(&a3) == Some(&false)), "new buses start unrouted");
    assert_eq!(m.rig.node_media_class("lm.bus.b3").as_deref(), Some("Audio/Source/Virtual"));
    assert_eq!(m.rig.node_description("lm.bus.b3").as_deref(), Some("JAM Mic 3"));

    m.send(EngineCommand::SetRoute { strip: 1, bus: a3, on: true });
    m.send(EngineCommand::SetRoute { strip: 1, bus: b3, on: true });
    m.play_into_system();
    for id in [a3, b3, BusId::A1] {
        let l = m.wait_level("new bus", |m| m.bus_level(id, 400)[0], |l| (l + 6.02).abs() < 0.5);
        assert!((l + 6.02).abs() < 0.5, "{id}: {l:.2}");
    }
    assert!(m.rig.link_count("lm.engine", SINK) >= 4, "A1 and A3 both linked to the sink");

    m.send(EngineCommand::RemoveBus { bus: b3 });
    m.pump(1500);
    let st = m.state.clone().unwrap();
    assert!(!st.buses.iter().any(|b| b.id == b3));
    assert!(st.strips.iter().all(|s| !s.routes.contains_key(&b3)), "routes to the bus are gone");
    assert_eq!(m.rig.node_media_class("lm.bus.b3"), None, "its virtual mic is gone");
    let l = m.wait_level("A3 after removing B3", |m| m.bus_level(a3, 400)[0], |l| (l + 6.02).abs() < 0.5);
    assert!((l + 6.02).abs() < 0.5, "A3 after the rebuild: {l:.2}");

    // At most MAX_BUSES; the last bus is never removed.
    for _ in 0..MAX_BUSES {
        m.send(EngineCommand::AddBus { kind: BusKind::B });
    }
    m.pump(2500);
    assert_eq!(m.state.clone().unwrap().buses.len(), MAX_BUSES);
    for b in m.state.clone().unwrap().buses {
        m.send(EngineCommand::RemoveBus { bus: b.id });
    }
    m.pump(2500);
    assert_eq!(m.state.clone().unwrap().buses.len(), 1, "the last bus stays");
    m.stop();
}

/// Surround, Phase 2 (docs/PlanMehrkanal.md): a layout change reshapes the
/// engine node's ports, the bus upmixes the stereo System strip (metered per
/// channel), the downmix option applies live, and a 5.1 strip still carries
/// the stereo tone on its fronts.
#[test]
#[ignore = "requires a PipeWire daemon; run with `make test-audio`"]
fn mixer_layouts_reshape_ports_and_upmix_per_bus() {
    use lm_protocol::{ChannelLayout, UpmixMethod, UpmixParams};
    let mut m = MixerRig::new();
    let outs = |m: &MixerRig| -> Vec<String> {
        m.rig.port_names("lm.engine", PortDirection::Out).into_iter().filter(|p| p.starts_with("bus.a1.")).collect()
    };
    assert_eq!(outs(&m), ["bus.a1.FL", "bus.a1.FR"]);

    m.send(EngineCommand::SetBusLayout { bus: BusId::A1, layout: Some(ChannelLayout::S5_1) });
    m.send(EngineCommand::SetBusUpmix {
        bus: BusId::A1,
        params: UpmixParams { method: UpmixMethod::Copy, ..UpmixParams::default() },
    });
    m.pump(1500);
    assert_eq!(m.state.as_ref().unwrap().buses[0].layout, ChannelLayout::S5_1);
    assert_eq!(outs(&m), ["bus.a1.FC", "bus.a1.FL", "bus.a1.FR", "bus.a1.LFE", "bus.a1.RL", "bus.a1.RR"]);

    m.play_into_system();
    let l = m.wait_level("A1 front after the rebuild", |m| m.bus_level(BusId::A1, 400)[0], |l| (l + 6.02).abs() < 0.5);
    assert!((l + 6.02).abs() < 0.5, "A1 FL {l:.2}");
    // bus_extra: FC, LFE, RL, RR (peak, rms) — copy: −3 dB surrounds, no centre.
    let idx = m.bus_order.iter().position(|b| *b == BusId::A1).unwrap();
    let extra = |m: &mut MixerRig| -> Vec<[f32; 2]> {
        let frames = m.pump(500);
        frames.last().map(|f| f.bus_extra[idx].clone()).unwrap_or_default()
    };
    let e = extra(&mut m);
    assert_eq!(e.len(), 4);
    assert!(e[0][0] < -80.0 && e[1][0] < -80.0, "no centre/LFE with copy: {e:?}");
    assert!((e[2][0] + 9.03).abs() < 0.5 && (e[3][0] + 9.03).abs() < 0.5, "surrounds at −3 dB: {e:?}");

    // Simple: centre (L+R)/2 −3 dB = −9 dBFS for the identical channels.
    m.send(EngineCommand::SetBusUpmix {
        bus: BusId::A1,
        params: UpmixParams { method: UpmixMethod::Simple, ..UpmixParams::default() },
    });
    m.pump(300);
    let e = extra(&mut m);
    assert!((e[0][0] + 9.03).abs() < 0.5, "centre with simple: {e:?}");

    // A 5.1 System strip: fronts still carry the stereo tone, the rest is silent.
    m.send(EngineCommand::SetStripLayout { strip: SYSTEM, layout: Some(ChannelLayout::S5_1) });
    m.pump(1500);
    let ins: Vec<String> = m.rig.port_names("lm.engine", PortDirection::In).into_iter().filter(|p| p.starts_with("strip.1.")).collect();
    assert_eq!(ins.len(), 6, "{ins:?}");
    let l = m.wait_level("5.1 strip front", |m| m.strip_level(SYSTEM, 400)[0], |l| (l + 6.02).abs() < 0.5);
    assert!((l + 6.02).abs() < 0.5, "strip FL {l:.2}");
    let frames = m.pump(400);
    assert_eq!(frames.last().unwrap().strip_extra[0].len(), 4);
    assert!(frames.last().unwrap().strip_extra[0].iter().all(|c| c[0] < -80.0));

    m.send(EngineCommand::SetBusLayout { bus: BusId::A1, layout: Some(ChannelLayout::Stereo) });
    m.pump(1500);
    assert_eq!(outs(&m), ["bus.a1.FL", "bus.a1.FR"]);
    m.stop();
}

/// The test daemon's 5.1 sink (`with-test-daemon.sh`).
const SURROUND: &str = "test_output.surround51";

/// Surround, Phase 3: a 5.1 A bus feeds all six channels of a 5.1 device;
/// a 5.1 hardware strip on that device's monitor measures each one. Auto
/// layouts follow the device, also when the bus moves to a stereo one.
#[test]
#[ignore = "requires a PipeWire daemon; run with `make test-audio`"]
fn mixer_surround_bus_reaches_every_channel_of_a_51_device() {
    use lm_protocol::{ChannelLayout, StripKind, UpmixMethod, UpmixParams};
    let mut m = MixerRig::new();
    m.send(EngineCommand::SetBusTarget { bus: BusId::A1, hw_key: SURROUND.into() });
    m.send(EngineCommand::SetBusLayout { bus: BusId::A1, layout: Some(ChannelLayout::S5_1) });
    m.send(EngineCommand::SetBusUpmix { bus: BusId::A1, params: UpmixParams { method: UpmixMethod::Simple, ..UpmixParams::default() } });
    m.send(EngineCommand::AddStrip { kind: StripKind::Hardware });
    m.pump(800);
    let probe = m.state.as_ref().unwrap().strips.iter().map(|s| s.id).max().unwrap();
    m.send(EngineCommand::SetStripDevice { strip: probe, hw_key: SURROUND.into() });
    m.send(EngineCommand::SetStripLayout { strip: probe, layout: Some(ChannelLayout::S5_1) });
    for b in [BusId::A1, BusId::A2, BusId::B1, BusId::B2] {
        m.send(EngineCommand::SetRoute { strip: probe, bus: b, on: false });
    }
    m.pump(1500);
    assert_eq!(m.rig.link_count("lm.engine", SURROUND), 6, "all six channels linked");
    // The test sink is no hardware (`alsa_…`): for the engine it is another
    // program, so the probe strip's inputs sit on lm.return (one cycle late,
    // which also carries the six channels through the return ring).
    assert_eq!(m.rig.link_count(SURROUND, "lm.return"), 6, "the probe strip takes all six monitors");

    m.play_into_system();
    let idx = (probe - 1) as usize;
    let l = m.wait_level("probe FL", |m| m.strip_level(probe, 400)[0], |l| (l + 6.02).abs() < 0.5);
    assert!((l + 6.02).abs() < 0.5, "FL {l:.2}");
    let frames = m.pump(500);
    let e = &frames.last().unwrap().strip_extra[idx]; // FC, LFE, RL, RR
    // Simple: centre (L+R)/2 −3 dB, 1 kHz is above the LFE cutoff, surrounds −3 dB.
    assert!((e[0][0] + 9.03).abs() < 0.5, "FC {e:?}");
    assert!(e[1][0] < -50.0, "LFE {e:?}");
    assert!((e[2][0] + 9.03).abs() < 0.5 && (e[3][0] + 9.03).abs() < 0.5, "RL/RR {e:?}");

    // Auto: both already match the device; moving A1 to the stereo sink
    // makes it stereo by itself.
    m.send(EngineCommand::SetStripLayout { strip: probe, layout: None });
    m.send(EngineCommand::SetBusLayout { bus: BusId::A1, layout: None });
    m.pump(1200);
    let st = m.state.clone().unwrap();
    assert!(st.buses[0].layout_auto && st.buses[0].layout == ChannelLayout::S5_1);
    assert_eq!(st.strips[idx].layout, ChannelLayout::S5_1);
    assert_eq!(st.devices.iter().find(|d| d.node_name == SINK).and_then(|d| d.layout), Some(ChannelLayout::Stereo));
    m.send(EngineCommand::SetBusTarget { bus: BusId::A1, hw_key: SINK.into() });
    m.pump(2000);
    let st = m.state.clone().unwrap();
    assert_eq!(st.buses[0].layout, ChannelLayout::Stereo, "Auto followed the stereo device");
    let l = m.wait_level("A1 on the stereo sink", |m| m.bus_level(BusId::A1, 400)[0], |l| (l + 6.02).abs() < 0.5);
    assert!((l + 6.02).abs() < 0.5, "A1 {l:.2}");
    m.stop();
}

/// Surround, Phase 3: a 5.1 strip into a stereo bus is downmixed (BS.775),
/// upmixing only spreads stereo strips, and a virtual 5.1 strip gets a 5.1
/// device. Chain: System (stereo tone) → A2 5.1 (copy upmix) → 5.1 sink →
/// probe strip 5.1 (its monitor) → A1 stereo.
#[test]
#[ignore = "requires a PipeWire daemon; run with `make test-audio`"]
fn mixer_51_strip_into_stereo_bus_is_downmixed() {
    use lm_protocol::{ChannelLayout, StripKind, UpmixMethod, UpmixParams};
    let mut m = MixerRig::new();
    m.send(EngineCommand::SetRoute { strip: SYSTEM, bus: BusId::A1, on: false });
    m.send(EngineCommand::SetRoute { strip: SYSTEM, bus: BusId::A2, on: true });
    m.send(EngineCommand::SetBusTarget { bus: BusId::A2, hw_key: SURROUND.into() });
    m.send(EngineCommand::SetBusLayout { bus: BusId::A2, layout: Some(ChannelLayout::S5_1) });
    m.send(EngineCommand::SetBusUpmix { bus: BusId::A2, params: UpmixParams { method: UpmixMethod::Copy, ..UpmixParams::default() } });
    m.send(EngineCommand::AddStrip { kind: StripKind::Hardware });
    m.pump(800);
    let probe = m.state.as_ref().unwrap().strips.iter().map(|s| s.id).max().unwrap();
    m.send(EngineCommand::SetStripDevice { strip: probe, hw_key: SURROUND.into() });
    m.send(EngineCommand::SetStripLayout { strip: probe, layout: Some(ChannelLayout::S5_1) });
    for (b, on) in [(BusId::A1, true), (BusId::A2, false), (BusId::B1, false), (BusId::B2, false)] {
        m.send(EngineCommand::SetRoute { strip: probe, bus: b, on });
    }
    m.pump(1500);
    m.play_into_system();
    // A1 = FL + 0.707·RL = 0.5 + 0.707·0.354 = 0.75 → −2.50 dBFS.
    let l = m.wait_level("downmix on A1", |m| m.bus_level(BusId::A1, 400)[0], |l| (l + 2.50).abs() < 0.5);
    assert!((l + 2.50).abs() < 0.5, "A1 {l:.2}");

    // System as a 5.1 strip: its device becomes 5.1, and a 5.1 strip is not
    // upmixed (only its fronts carry the tone) → A1 = 0.5 → −6.02.
    m.send(EngineCommand::SetStripLayout { strip: SYSTEM, layout: Some(ChannelLayout::S5_1) });
    m.pump(1500);
    let ins = m.rig.port_names("lm.strip.1", PortDirection::In);
    assert_eq!(ins.len(), 6, "{ins:?}");
    assert!(ins.contains(&"playback_LFE".to_string()), "{ins:?}");
    let l = m.wait_level("5.1 System strip", |m| m.bus_level(BusId::A1, 400)[0], |l| (l + 6.02).abs() < 0.5);
    assert!((l + 6.02).abs() < 0.5, "A1 {l:.2}");
    // Auto is refused for a virtual strip: it stays 5.1.
    m.send(EngineCommand::SetStripLayout { strip: SYSTEM, layout: None });
    m.pump(300);
    assert_eq!(m.state.as_ref().unwrap().strips[0].layout, ChannelLayout::S5_1);
    m.stop();
}

/// Renaming buses: an A bus only changes its label; an idle B bus's virtual
/// mic takes the new system name at once and still carries audio (recorded
/// through a capture stream); one being recorded from keeps its old name.
#[test]
#[ignore = "requires a PipeWire daemon; run with `make test-audio`"]
fn mixer_bus_rename_updates_idle_mic_and_spares_busy_one() {
    let mut m = MixerRig::new();
    m.send(EngineCommand::SetBusLabel { bus: BusId::A1, label: " Boxen ".into() });
    m.send(EngineCommand::SetBusLabel { bus: BusId::B1, label: "Stream".into() });
    m.pump(1200);
    let st = m.state.clone().unwrap();
    let label = |st: &lm_protocol::AppState, id| st.buses.iter().find(|b| b.id == id).unwrap().label.clone();
    assert_eq!(label(&st, BusId::A1), "Boxen");
    assert_eq!(label(&st, BusId::B1), "Stream");
    assert_eq!(m.rig.node_description("lm.bus.b1").as_deref(), Some("JAM Stream"));

    // Audio still reaches the recreated mic: strip 1 on B1, the engine's
    // B1 meter and a recording link out of lm.bus.b1.
    m.send(EngineCommand::SetRoute { strip: 1, bus: BusId::B1, on: true });
    m.rig.tone("lm.test.tone", 1000.0, 0.5);
    m.rig.settle(200);
    m.rig.route("lm.test.tone", "lm.strip.1", true);
    let b1 = m.wait_level("renamed B1", |m| m.bus_level(BusId::B1, 400)[0], |l| (l + 6.02).abs() < 0.5);
    assert!((b1 + 6.02).abs() < 0.5, "renamed B1: {b1:.2}");

    // Busy: something takes audio out of lm.bus.b1 (the daemon's null sink
    // stands in for a recording app).
    m.rig.route("lm.bus.b1", SINK, true);
    m.wait_level("B1 linked out", |m| { m.rig.settle(100); m.pump(100); m.rig.link_count("lm.bus.b1", SINK) as f32 }, |n| n >= 1.0);
    assert!(m.rig.link_count("lm.bus.b1", SINK) >= 1, "no link out of lm.bus.b1");
    m.send(EngineCommand::SetBusLabel { bus: BusId::B1, label: "Podcast".into() });
    m.pump(1200);
    let st = m.state.clone().unwrap();
    assert_eq!(label(&st, BusId::B1), "Podcast");
    assert_eq!(m.rig.node_description("lm.bus.b1").as_deref(), Some("JAM Stream"), "busy mic must not be recreated");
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

// ---- user plugins (docs/PlanEigenePlugins.md) -------------------------------

const LSP_LIMITER: &str = "http://lsp-plug.in/plugins/lv2/limiter_stereo";

/// Plugin latency in SYNC (docs/PlanEigenePlugins.md, step 7): System runs
/// LSP's limiter with 20 ms lookahead, Music nothing; both play on A1 with
/// SYNC. The engine reads the latency the plugin reports and delays Music on
/// A1 by it (what the RT side applies, read back into the state). Bypassing
/// the chain or switching SYNC off on Music removes the delay; System needs
/// no SYNC of its own to set the pace.
#[test]
#[ignore = "requires a PipeWire daemon; run with `make test-audio`"]
fn mixer_sync_compensates_plugin_latency_between_strips() {
    const MUSIC: u32 = 2;
    let mut m = MixerRig::new();
    m.wait_catalog();
    for strip in [SYSTEM, MUSIC] {
        m.send(EngineCommand::SetStripSync { strip, on: true });
    }
    m.send(EngineCommand::AddPlugin { strip: SYSTEM, uri: LSP_LIMITER.into(), index: None });
    m.pump(300);
    let slot = m.strip_plugins(SYSTEM)[0].slot_id;
    m.send(EngineCommand::SetPluginParam { strip: SYSTEM, slot, symbol: "lk".into(), value: 20.0 });
    m.pump(800);
    let st = m.state.clone().unwrap();
    let (sys, music) = (&st.strips[0], &st.strips[1]);
    assert!(sys.plugin_latency_ms >= 20.0 && sys.plugin_latency_ms < 22.0, "limiter latency {} ms", sys.plugin_latency_ms);
    let d = music.sync_delay_ms.get(&BusId::A1).copied().unwrap_or(0.0);
    assert!((d - sys.plugin_latency_ms).abs() < 0.1, "Music waits {d} ms for System's {} ms", sys.plugin_latency_ms);
    assert!(!sys.sync_delay_ms.contains_key(&BusId::A1), "System itself is not delayed: {:?}", sys.sync_delay_ms);

    m.send(EngineCommand::SetFxBypass { strip: SYSTEM, bypass: true });
    m.pump(500);
    let st = m.state.clone().unwrap();
    assert_eq!(st.strips[0].plugin_latency_ms, 0.0, "bypassed chain: no latency");
    assert!(st.strips[1].sync_delay_ms.is_empty(), "{:?}", st.strips[1].sync_delay_ms);

    // The strip with the plugin needs no SYNC itself: it sets the pace
    // (a hardware mic has no SYNC button).
    m.send(EngineCommand::SetFxBypass { strip: SYSTEM, bypass: false });
    m.send(EngineCommand::SetStripSync { strip: SYSTEM, on: false });
    m.pump(500);
    let st = m.state.clone().unwrap();
    let d = st.strips[1].sync_delay_ms.get(&BusId::A1).copied().unwrap_or(0.0);
    assert!((d - st.strips[0].plugin_latency_ms).abs() < 0.1, "Music still waits: {d}");

    m.send(EngineCommand::SetStripSync { strip: MUSIC, on: false });
    m.pump(500);
    let st = m.state.clone().unwrap();
    assert!(st.strips[0].plugin_latency_ms >= 20.0);
    assert!(st.strips[1].sync_delay_ms.is_empty(), "no SYNC, no delay");
    assert!(m.plugin_errors.is_empty(), "{:?}", m.plugin_errors);
    m.stop();
}

/// The LSP release on Ubuntu 26.04 ships the x16/x32 variants only.
const LSP_EQ: &str = "http://lsp-plug.in/plugins/lv2/para_equalizer_x16_stereo";

impl MixerRig {
    /// Wait for the background LV2 scan. `lsp-plugins-lv2` is a test
    /// dependency (as for lm-host's tests): missing, the test fails instead of
    /// passing silently.
    fn wait_catalog(&mut self) {
        for _ in 0..200 {
            if let Some(c) = &self.catalog {
                assert!(
                    c.iter().any(|p| p.uri == LSP_EQ && p.compatible),
                    "{LSP_EQ} missing from the catalog ({} plugins): install lsp-plugins-lv2",
                    c.len()
                );
                return;
            }
            self.pump(50);
        }
        panic!("no plugin catalog after 10 s");
    }

    fn strip_plugins(&self, strip: u32) -> Vec<lm_protocol::PluginSlot> {
        let s = self.state.as_ref().expect("state");
        s.strips.iter().find(|x| x.id == strip).map(|x| x.plugins.clone()).unwrap_or_default()
    }

    /// Insert the LSP EQ with band 0 as a +6 dB bell at 1 kHz; returns its slot.
    fn add_eq_plus_6(&mut self, strip: u32) -> u32 {
        self.add_plus_6(strip, LSP_EQ)
    }

    /// Insert an LSP parametric EQ (`uri`, stereo or mono) as +6 dB at 1 kHz.
    fn add_plus_6(&mut self, strip: u32, uri: &str) -> u32 {
        self.send(EngineCommand::AddPlugin { strip, uri: uri.into(), index: None });
        self.pump(300);
        let slot = self.strip_plugins(strip).last().expect("slot added").slot_id;
        for (symbol, value) in [("ft_0", 1.0), ("f_0", 1000.0), ("g_0", 10f32.powf(6.0 / 20.0)), ("q_0", 1.0)] {
            self.send(EngineCommand::SetPluginParam { strip, slot, symbol: symbol.into(), value });
        }
        slot
    }
}

/// A user LV2 plugin acts where the plan puts it (after the EQ, before the
/// fader, so the strip meter sees it), switches off and on, and leaves the
/// profile state in order.
#[test]
#[ignore = "requires a PipeWire daemon; run with `make test-audio`"]
fn mixer_user_plugin_takes_effect_and_switches() {
    let mut m = MixerRig::new();
    m.wait_catalog();
    m.play_into_system();
    let slot = m.add_eq_plus_6(SYSTEM);
    let up = m.wait_level("LSP EQ +6 dB as a user plugin", |m| m.strip_level(SYSTEM, 400)[0], |l| l > -1.0);
    assert!((up - -0.02).abs() < 0.5, "−6.02 + 6 dB: {up:.2}");

    m.send(EngineCommand::SetPluginEnabled { strip: SYSTEM, slot, enabled: false });
    m.wait_level("plugin off", |m| m.strip_level(SYSTEM, 400)[0], |l| (l - -6.02).abs() < 0.3);
    // Parameters send no State of their own; the next State carries them.
    let p = &m.strip_plugins(SYSTEM)[0];
    assert!(!p.missing && !p.enabled && p.params.len() == 4, "{p:?}");
    m.send(EngineCommand::SetPluginEnabled { strip: SYSTEM, slot, enabled: true });
    m.wait_level("plugin on again", |m| m.strip_level(SYSTEM, 400)[0], |l| l > -1.0);

    m.send(EngineCommand::SetFxBypass { strip: SYSTEM, bypass: true });
    m.wait_level("chain bypassed", |m| m.strip_level(SYSTEM, 400)[0], |l| (l - -6.02).abs() < 0.3);
    m.send(EngineCommand::SetFxBypass { strip: SYSTEM, bypass: false });

    m.send(EngineCommand::ResetPlugin { strip: SYSTEM, slot });
    m.wait_level("plugin reset to its defaults (flat)", |m| m.strip_level(SYSTEM, 400)[0], |l| (l - -6.02).abs() < 0.3);

    m.send(EngineCommand::RemovePlugin { strip: SYSTEM, slot });
    m.pump(200);
    assert!(m.strip_plugins(SYSTEM).is_empty());
    assert!(m.plugin_errors.is_empty(), "{:?}", m.plugin_errors);
    m.stop();
}

impl MixerRig {
    /// Start a new engine on the same profile directory (the previous one is
    /// shut down first), as a restart of the app would.
    fn restart(&mut self) {
        self.stop();
        for _ in 0..40 {
            if engine_nodes(&self.rig).is_empty() {
                break;
            }
            self.rig.settle(50);
        }
        self.engine = spawn();
        self.stopped = false;
        self.state = None;
        self.catalog = None;
        self.pump(800);
        assert!(self.state.is_some(), "restarted engine reported no state");
    }
}

fn plugins_marker() -> std::path::PathBuf {
    std::path::Path::new(&std::env::var("XDG_CONFIG_HOME").expect("set by the harness"))
        .join("jammeeter/plugins-running")
}

impl MixerRig {
    fn profile(&self) -> (String, Vec<String>) {
        let s = self.state.as_ref().expect("state");
        (s.profile_name.clone(), s.profiles.clone())
    }

    fn system_peak(&mut self) -> f32 {
        self.strip_level(SYSTEM, 400)[0]
    }
}

/// Profiles at runtime: new (factory configuration), switch, copy, rename,
/// delete. Each switch rebuilds the mixer from the profile; the tone keeps
/// playing into the System strip's device because it stays the same device
/// (same node name, same system name) across the switch.
#[test]
#[ignore = "requires a PipeWire daemon; run with `make test-audio`"]
fn mixer_profiles_switch_at_runtime() {
    let mut m = MixerRig::new();
    assert_eq!(m.profile(), ("Default".into(), vec!["Default".into()]));
    m.play_into_system();
    m.send(EngineCommand::SetGain { target: Target::Strip { strip: SYSTEM }, db: -12.0 });
    m.wait_level("Default: −12 dB", MixerRig::system_peak, |l| (l - -18.06).abs() < 0.3);

    m.send(EngineCommand::NewProfile { name: "Zwei".into() });
    m.pump(600);
    assert_eq!(m.profile(), ("Zwei".into(), vec!["Default".into(), "Zwei".into()]));
    m.wait_level("new profile: factory gain 0 dB, tone still playing", MixerRig::system_peak, |l| (l - -6.02).abs() < 0.3);

    m.send(EngineCommand::SwitchProfile { name: "Default".into() });
    m.wait_level("back to Default: −12 dB kept", MixerRig::system_peak, |l| (l - -18.06).abs() < 0.3);
    assert_eq!(m.profile().0, "Default");

    m.send(EngineCommand::CopyProfile { from: "Default".into(), to: "Kopie".into() });
    m.pump(600);
    assert_eq!(m.profile().0, "Kopie");
    m.wait_level("copy has the −12 dB", MixerRig::system_peak, |l| (l - -18.06).abs() < 0.3);

    m.send(EngineCommand::RenameProfile { from: "Kopie".into(), to: "Abend".into() });
    m.pump(300);
    assert_eq!(m.profile(), ("Abend".into(), vec!["Abend".into(), "Default".into(), "Zwei".into()]));

    // Refused: taken name, unusable name, unknown profile.
    for cmd in [
        EngineCommand::NewProfile { name: "Zwei".into() },
        EngineCommand::NewProfile { name: "a/b".into() },
        EngineCommand::RenameProfile { from: "Abend".into(), to: " ".into() },
        EngineCommand::SwitchProfile { name: "gibt es nicht".into() },
    ] {
        m.send(cmd);
    }
    m.pump(300);
    assert_eq!(m.profile_errors.len(), 4, "{:?}", m.profile_errors);

    // Deleting the active profile switches to another one (the first).
    m.send(EngineCommand::DeleteProfile { name: "Abend".into() });
    m.pump(600);
    assert_eq!(m.profile(), ("Default".into(), vec!["Default".into(), "Zwei".into()]));
    m.wait_level("after deleting the active one: Default", MixerRig::system_peak, |l| (l - -18.06).abs() < 0.3);
    m.send(EngineCommand::DeleteProfile { name: "Zwei".into() });
    m.pump(300);
    m.send(EngineCommand::DeleteProfile { name: "Default".into() });
    m.pump(300);
    assert_eq!(m.profile(), ("Default".into(), vec!["Default".into()]));
    assert_eq!(m.profile_errors.len(), 5, "the last profile stays: {:?}", m.profile_errors);

    // One engine node and one device per virtual strip, no leftovers.
    let nodes = engine_nodes(&m.rig);
    assert_eq!(nodes.iter().filter(|n| *n == "lm.engine").count(), 1, "{nodes:?}");
    let mut dedup = nodes.clone();
    dedup.sort();
    dedup.dedup();
    assert_eq!(dedup.len(), nodes.len(), "duplicate nodes: {nodes:?}");

    // The active profile is the one started next time.
    m.send(EngineCommand::NewProfile { name: "Start".into() });
    m.pump(600);
    m.restart();
    assert_eq!(m.profile().0, "Start");
    m.stop();
}

/// Safe start (docs/PlanEigenePlugins.md, step 5): the marker exists while
/// plugins are loaded and is gone after a clean shutdown. Left behind (as
/// after a crash), the next start switches every plugin off, does not load
/// it, says so in the state, and loads it again once it is switched on.
#[test]
#[ignore = "requires a PipeWire daemon; run with `make test-audio`"]
fn mixer_unclean_end_starts_with_plugins_off() {
    let mut m = MixerRig::new();
    m.wait_catalog();
    m.play_into_system();
    let slot = m.add_eq_plus_6(SYSTEM);
    m.wait_level("LSP EQ +6 dB", |m| m.strip_level(SYSTEM, 400)[0], |l| l > -1.0);
    assert!(plugins_marker().exists(), "marker while plugins are loaded");

    // Clean restart: nothing changes.
    m.restart();
    assert!(!m.state.as_ref().unwrap().plugins_safe_mode);
    m.wait_catalog();
    m.wait_level("plugin back on after a clean restart", |m| m.strip_level(SYSTEM, 400)[0], |l| l > -1.0);

    // Crash: the marker survives the end of the process.
    m.stop();
    assert!(!plugins_marker().exists(), "a clean shutdown removes the marker");
    std::fs::write(plugins_marker(), "1\n").unwrap();
    m.restart();
    let st = m.state.clone().unwrap();
    assert!(st.plugins_safe_mode, "safe mode reported");
    let p = &m.strip_plugins(SYSTEM)[0];
    assert!(!p.enabled && !p.missing && p.params.len() == 4, "switched off, settings kept: {p:?}");
    m.wait_catalog();
    m.wait_level("plugin off after the crash", |m| m.strip_level(SYSTEM, 400)[0], |l| (l - -6.02).abs() < 0.3);
    assert!(!plugins_marker().exists(), "no plugin loaded, no marker");

    m.send(EngineCommand::SetPluginEnabled { strip: SYSTEM, slot, enabled: true });
    m.wait_level("switched on: loaded now", |m| m.strip_level(SYSTEM, 400)[0], |l| l > -1.0);
    assert!(plugins_marker().exists());
    m.send(EngineCommand::DismissPluginsSafeMode);
    m.pump(200);
    assert!(!m.state.as_ref().unwrap().plugins_safe_mode);
    assert!(m.plugin_errors.is_empty(), "{:?}", m.plugin_errors);
    m.stop();
    assert!(!plugins_marker().exists());
}

/// A mono plugin (LSP's mono EQ) is accepted and runs once per channel:
/// both channels of the strip get the +6 dB.
#[test]
#[ignore = "requires a PipeWire daemon; run with `make test-audio`"]
fn mixer_mono_plugin_runs_on_both_channels() {
    const MONO_EQ: &str = "http://lsp-plug.in/plugins/lv2/para_equalizer_x16_mono";
    let mut m = MixerRig::new();
    m.wait_catalog();
    let info = m.catalog.as_ref().unwrap().iter().find(|p| p.uri == MONO_EQ).cloned().expect("mono EQ in the catalog");
    assert!(info.compatible && info.mono, "{:?}", info.reason);
    m.play_into_system();
    m.add_plus_6(SYSTEM, MONO_EQ);
    m.wait_level("mono EQ +6 dB, left", |m| m.strip_level(SYSTEM, 400)[0], |l| (l - -0.02).abs() < 0.5);
    let frames = m.pump(400);
    let right = MixerRig::level(&frames, |f| {
        let s = f.strips[(SYSTEM - 1) as usize];
        [s[1], s[1], s[3], s[3]]
    });
    assert!((right[0] - -0.02).abs() < 0.5, "right channel too: {:.2}", right[0]);
    assert!(m.plugin_errors.is_empty(), "{:?}", m.plugin_errors);
    assert!(!m.strip_plugins(SYSTEM)[0].missing);
    m.stop();
}

/// Inserting and removing plugins on one strip must not disturb another:
/// strip 2 keeps its level in every meter frame meanwhile.
#[test]
#[ignore = "requires a PipeWire daemon; run with `make test-audio`"]
fn mixer_plugin_changes_leave_other_strips_alone() {
    const MUSIC: u32 = 2;
    let mut m = MixerRig::new();
    m.wait_catalog();
    m.play_into_system();
    m.rig.route("lm.test.tone", "lm.strip.2", true);
    m.pump(600);
    let mut frames = Vec::new();
    for _ in 0..10 {
        let slot = m.add_eq_plus_6(SYSTEM);
        frames.extend(m.pump(150));
        m.send(EngineCommand::RemovePlugin { strip: SYSTEM, slot });
        frames.extend(m.pump(150));
    }
    let rms: Vec<f32> = frames.iter().skip(2).map(|f| f.strips[(MUSIC - 1) as usize][2]).collect();
    assert!(rms.len() > 50, "{} frames", rms.len());
    let (lo, hi) = rms.iter().fold((f32::MAX, f32::MIN), |(a, b), x| (a.min(*x), b.max(*x)));
    assert!(lo > -9.03 - 0.3 && hi < -9.03 + 0.3, "strip 2 RMS stayed between {lo:.2} and {hi:.2} dBFS");
    m.stop();
}


const CARDINAL_FX: &str = "https://distrho.kx.studio/plugins/cardinal#fx";

/// A window that requires `instance-access`/`data-access` (Cardinal FX, a DPF
/// plugin): it opens on the running instance, is reopened on the new one
/// when the strip's chain is rebuilt (the old instance waits for it), and
/// closes when the plugin is removed. Skipped without Cardinal on
/// `LV2_PATH` or without an X display.
#[test]
#[ignore = "requires a PipeWire daemon; run with `make test-audio`"]
fn mixer_plugin_window_with_direct_access_follows_its_instance() {
    if std::env::var_os("DISPLAY").is_none() {
        eprintln!("skipped: no DISPLAY");
        return;
    }
    let mut m = MixerRig::new();
    m.wait_catalog();
    if !m.catalog.as_ref().is_some_and(|c| c.iter().any(|p| p.uri == CARDINAL_FX && p.compatible)) {
        eprintln!("skipped: Cardinal FX not installed");
        m.stop();
        return;
    }
    m.play_into_system();
    m.send(EngineCommand::AddPlugin { strip: SYSTEM, uri: CARDINAL_FX.into(), index: None });
    m.pump(1500);
    let slot = m.strip_plugins(SYSTEM).last().expect("slot added").slot_id;
    m.send(EngineCommand::OpenPluginUi { strip: SYSTEM, slot });
    m.pump(4000);
    assert!(m.plugin_errors.is_empty(), "{:?}", m.plugin_errors);
    assert_eq!(m.plugin_uis.last(), Some(&(slot, true)), "window open: {:?}", m.plugin_uis);

    // Rebuild the chain (another plugin): the window comes back on the new
    // instance, the old one is freed only after it let go.
    m.plugin_uis.clear();
    let eq = m.add_eq_plus_6(SYSTEM);
    m.pump(4000);
    assert!(m.plugin_errors.is_empty(), "{:?}", m.plugin_errors);
    assert_eq!(m.plugin_uis.last(), Some(&(slot, true)), "reopened: {:?}", m.plugin_uis);
    m.wait_level("audio keeps running", |m| m.system_peak(), |l| l > -40.0);

    m.send(EngineCommand::RemovePlugin { strip: SYSTEM, slot: eq });
    m.pump(1500);
    m.plugin_uis.clear();
    m.send(EngineCommand::RemovePlugin { strip: SYSTEM, slot });
    m.pump(2000);
    assert_eq!(m.plugin_uis.last(), Some(&(slot, false)), "closed with its plugin: {:?}", m.plugin_uis);
    assert!(m.plugin_errors.is_empty(), "{:?}", m.plugin_errors);
    m.stop();
}

const LSP_IR: &str = "http://lsp-plug.in/plugins/lv2/impulse_responses_stereo";

/// A mono 16-bit WAV at 48 kHz holding one impulse of 0.5: convolving with
/// it halves the signal (−6 dB).
fn write_half_impulse_wav(path: &std::path::Path) {
    let data: Vec<u8> = std::iter::once(16384i16).chain(std::iter::repeat_n(0, 479)).flat_map(|v| v.to_le_bytes()).collect();
    let mut f = Vec::new();
    f.extend_from_slice(b"RIFF");
    f.extend_from_slice(&(36 + data.len() as u32).to_le_bytes());
    f.extend_from_slice(b"WAVEfmt ");
    f.extend_from_slice(&16u32.to_le_bytes());
    for v in [1u16, 1] {
        f.extend_from_slice(&v.to_le_bytes()); // PCM, mono
    }
    for v in [48000u32, 96000] {
        f.extend_from_slice(&v.to_le_bytes());
    }
    for v in [2u16, 16] {
        f.extend_from_slice(&v.to_le_bytes());
    }
    f.extend_from_slice(b"data");
    f.extend_from_slice(&(data.len() as u32).to_le_bytes());
    f.extend_from_slice(&data);
    std::fs::write(path, f).unwrap();
}

/// LV2 state through the profile: LSP's impulse responses, wet only, on
/// file 1. Without a file the strip is silent. A state naming a file (as the
/// engine saves it after the file was chosen in the plugin's window) is
/// restored at start: the tone comes through, convolved (−6 dB). The engine
/// reads the state back from the running plugin and keeps it in the profile.
#[test]
#[ignore = "requires a PipeWire daemon; run with `make test-audio`"]
fn mixer_plugin_state_survives_a_restart() {
    let config = std::path::PathBuf::from(std::env::var("XDG_CONFIG_HOME").expect("set by the harness"));
    let wav = config.join("half.wav");
    write_half_impulse_wav(&wav);
    let mut m = MixerRig::new();
    m.wait_catalog();
    m.play_into_system();
    m.send(EngineCommand::AddPlugin { strip: SYSTEM, uri: LSP_IR.into(), index: None });
    m.pump(300);
    let slot = m.strip_plugins(SYSTEM).last().expect("slot added").slot_id;
    for (symbol, value) in [("cs_l", 1.0), ("cs_r", 1.0), ("dry", 0.0)] {
        m.send(EngineCommand::SetPluginParam { strip: SYSTEM, slot, symbol: symbol.into(), value });
    }
    m.wait_level("no file: silent", |m| m.system_peak(), |l| l < -60.0);
    m.stop();

    let mut p = lm_engine::persist::load_profile("Default").expect("profile saved");
    let s = p.strips.iter_mut().find(|s| s.id == SYSTEM).unwrap();
    let file_uri = format!("file://{}", wav.display());
    s.plugins[0].state = Some(format!(
        "<urn:linuxmeeter:plugin-state>\n\ta pset:Preset ;\n\tlv2:appliesTo <{LSP_IR}> ;\n\tstate:state [\n\t\t<{LSP_IR}/ports#ifn0> <{file_uri}>\n\t] .\n"
    ));
    lm_engine::persist::save_profile("Default", &p).unwrap();

    m.restart();
    m.wait_catalog();
    let l = m.wait_level("restored file convolves", |m| m.system_peak(), |l| (l - -12.04).abs() < 0.5);
    assert!((l - -12.04).abs() < 0.5, "0.5 tone through a 0.5 impulse: {l:.2} dBFS");
    // Read back from the running plugin (every ~2 s; it adds its KVT entry,
    // so it differs from what we wrote) and saved by the 5 s timer, without
    // any command or shutdown.
    let system_state = || {
        let p = lm_engine::persist::load_profile("Default").unwrap();
        p.strips.iter().find(|s| s.id == SYSTEM).unwrap().plugins[0].state.clone().unwrap_or_default()
    };
    for _ in 0..30 {
        if system_state().contains("KVT") {
            break;
        }
        m.pump(500);
    }
    let back = system_state();
    assert!(back.contains(&file_uri) && back.contains("KVT"), "state taken from the plugin and saved: {back}");
    m.stop();
    let saved = lm_engine::persist::load_profile("Default").unwrap();
    let st = saved.strips.iter().find(|s| s.id == SYSTEM).unwrap().plugins[0].state.clone().unwrap_or_default();
    assert!(st.contains(&file_uri), "kept in the profile: {st}");
    assert!(m.plugin_errors.is_empty(), "{:?}", m.plugin_errors);
}

/// Grouped applications open up (GUI: right click): two streams of one
/// application (this test process) play into System. The strip lists one
/// application with both streams, and per stream its title (`media.name`,
/// Firefox: the page title) and its own volume, which can be set alone.
#[test]
#[ignore = "requires a PipeWire daemon; run with `make test-audio`"]
fn mixer_app_group_lists_each_stream_with_title_and_volume() {
    let mut m = MixerRig::new();
    for (name, freq) in [("lm.test.tone", 1000.0), ("lm.test.tab2", 500.0)] {
        m.rig.app_tone(name, "Testbrowser", freq, 0.5);
    }
    m.rig.settle(200);
    for name in ["lm.test.tone", "lm.test.tab2"] {
        m.rig.route(name, "lm.strip.1", true);
    }
    let group = |m: &MixerRig| {
        m.state.as_ref().and_then(|s| s.strips[0].apps.iter().find(|a| a.streams.len() == 2).cloned())
    };
    for _ in 0..40 {
        if group(&m).is_some_and(|a| a.details.iter().all(|d| d.title.is_some() && d.volume.is_some())) {
            break;
        }
        m.pump(100);
    }
    let app = group(&m).unwrap_or_else(|| panic!("both streams in one application group: {:?}", m.state.as_ref().map(|s| &s.strips[0].apps)));
    let mut titles: Vec<_> = app.details.iter().map(|d| d.title.clone().unwrap_or_default()).collect();
    titles.sort();
    assert_eq!(titles, ["lm.test.tab2", "lm.test.tone"], "{app:?}");
    assert_eq!(app.details.iter().map(|d| d.id).collect::<Vec<_>>(), app.streams);

    // One stream's volume alone.
    let tab2 = app.details.iter().find(|d| d.title.as_deref() == Some("lm.test.tab2")).unwrap().id;
    m.send(EngineCommand::SetStreamVolume { streams: vec![tab2], volume: 0.25 });
    let mut vols = Vec::new();
    for _ in 0..30 {
        m.pump(100);
        let a = group(&m).unwrap();
        vols = a.details.iter().map(|d| (d.id, d.volume.unwrap_or(-1.0))).collect();
        if vols.iter().any(|(id, v)| *id == tab2 && (v - 0.25).abs() < 0.01) {
            break;
        }
    }
    for (id, v) in &vols {
        let want = if *id == tab2 { 0.25 } else { 1.0 };
        assert!((v - want).abs() < 0.01, "stream {id}: volume {v}, want {want} ({vols:?})");
    }
    let group_volume = group(&m).unwrap().volume.unwrap();
    assert!((group_volume - 1.0).abs() < 0.01, "the group shows its loudest stream: {group_volume}");
    m.stop();
}

/// Network audio settings (docs/PlanNetzwerkAudio.md, phase 1): the main
/// switch is global and survives a restart, senders and receivers belong to
/// the profile, refused edits come back as `NetworkError`, and a removed
/// bus takes its senders along. Nothing is loaded yet (phase 2).
#[test]
#[ignore = "requires a PipeWire daemon; run with `make test-audio`"]
fn mixer_network_settings_follow_the_profile() {
    use lm_protocol::{NetworkConfig, VbanSend};
    let mut m = MixerRig::new();
    let net = |m: &MixerRig| {
        let s = m.state.as_ref().expect("state");
        (s.network_enabled, s.network.clone())
    };
    assert_eq!(net(&m), (false, NetworkConfig::default()), "off by default, one receiver ready");

    m.send(EngineCommand::SetNetworkEnabled { on: true });
    m.send(EngineCommand::AddVbanSend { bus: BusId::A1 });
    m.send(EngineCommand::AddVbanSend { bus: BusId::B1 });
    m.pump(300);
    let (on, cfg) = net(&m);
    assert!(on);
    assert_eq!(cfg.sends.iter().map(|s| s.bus).collect::<Vec<_>>(), vec![BusId::A1, BusId::B1]);
    let a1 = VbanSend { host: "192.168.1.20".into(), ..cfg.sends[0].clone() };
    m.send(EngineCommand::UpdateVbanSend { send: a1.clone() });
    m.send(EngineCommand::UpdateVbanSend { send: VbanSend { host: "kein-ip".into(), ..a1.clone() } });
    m.pump(300);
    assert_eq!(net(&m).1.sends[0], a1);
    assert_eq!(m.network_errors.len(), 1, "{:?}", m.network_errors);

    // B1 removed: its sender goes too.
    m.send(EngineCommand::RemoveBus { bus: BusId::B1 });
    m.pump(600);
    assert_eq!(net(&m).1.sends, vec![a1.clone()]);

    // Another profile has its own (default) settings; the switch stays on.
    m.send(EngineCommand::NewProfile { name: "Ohne".into() });
    m.pump(600);
    assert_eq!(net(&m), (true, NetworkConfig::default()));
    m.send(EngineCommand::SwitchProfile { name: "Default".into() });
    m.pump(600);
    assert_eq!(net(&m).1.sends, vec![a1.clone()], "back: the profile's sender");

    // Restart: switch and sender come back from config.toml / the profile.
    m.restart();
    assert!(net(&m).0);
    assert_eq!(net(&m).1.sends, vec![a1]);
    m.send(EngineCommand::SetNetworkEnabled { on: false });
    m.pump(300);
    m.restart();
    assert!(!net(&m).0, "off survives a restart too");
    m.stop();
}

/// Network audio (docs/PlanNetzwerkAudio.md, phase 2), looped over
/// localhost: A1 sends its output as VBAN, our receiver turns the arriving
/// stream into a device `vban:JAM-A1@127.0.0.1`, a hardware strip picks it
/// and feeds A2. The tone (−6.02 dBFS on A1) must arrive on A2 at the same
/// level. Switching network audio off removes every module node; nothing
/// network-related outlives the engine. Port 6997, not 6980, so a VBAN
/// receiver in the developer's own session is not disturbed.
#[test]
#[ignore = "requires a PipeWire daemon; run with `make test-audio`"]
fn mixer_vban_round_trip_over_localhost() {
    use lm_protocol::{StripKind, VbanReceiver, VbanSend};
    const PORT: u16 = 6997;
    const KEY: &str = "vban:JAM-A1@127.0.0.1";
    let mut m = MixerRig::new();
    let vban_nodes = |m: &MixerRig| {
        let mut v = m.rig.node_names_starting_with("lm.vban.");
        v.extend(m.rig.node_names_starting_with("vban_session."));
        v
    };
    // Off: no module, even with a sender and a receiver configured.
    m.send(EngineCommand::AddVbanSend { bus: BusId::A1 });
    m.pump(300);
    let send = VbanSend { host: "127.0.0.1".into(), port: PORT, ..m.state.as_ref().unwrap().network.sends[0].clone() };
    let receiver = VbanReceiver { port: PORT, latency_ms: 20, ..m.state.as_ref().unwrap().network.receivers[0].clone() };
    m.send(EngineCommand::UpdateVbanSend { send: send.clone() });
    m.send(EngineCommand::UpdateVbanReceiver { receiver: receiver.clone() });
    m.pump(500);
    assert!(vban_nodes(&m).is_empty(), "network audio is off: {:?}", vban_nodes(&m));
    assert_eq!(m.state.as_ref().unwrap().network_status, Default::default());

    // On: sender node, and once the tone plays, the received stream.
    m.send(EngineCommand::SetNetworkEnabled { on: true });
    m.play_into_system();
    let mut found = false;
    for _ in 0..40 {
        m.pump(100);
        if m.state.as_ref().unwrap().devices.iter().any(|d| d.node_name == KEY) {
            found = true;
            break;
        }
    }
    let st = m.state.clone().unwrap();
    assert!(found, "no device {KEY}: devices {:?}, nodes {:?}, errors {:?}", st.devices, vban_nodes(&m), m.network_errors);
    assert_eq!(st.network_status.active_sends, vec![send.id]);
    assert_eq!(st.network_status.active_receivers, vec![receiver.id]);
    assert!(!st.network_status.foreign_receiver);
    let dev = st.devices.iter().find(|d| d.node_name == KEY).unwrap();
    assert_eq!(dev.description, "VBAN: JAM-A1 from 127.0.0.1");
    assert_eq!(dev.media_class, "Audio/Source");
    assert!(m.network_errors.is_empty(), "{:?}", m.network_errors);

    // A hardware strip on the stream, routed to A2 only.
    m.send(EngineCommand::AddStrip { kind: StripKind::Hardware });
    m.pump(800);
    let probe = m.state.as_ref().unwrap().strips.iter().map(|s| s.id).max().unwrap();
    m.send(EngineCommand::SetStripDevice { strip: probe, hw_key: KEY.into() });
    for (b, on) in [(BusId::A1, false), (BusId::A2, true), (BusId::B1, false), (BusId::B2, false)] {
        m.send(EngineCommand::SetRoute { strip: probe, bus: b, on });
    }
    m.send(EngineCommand::SetRoute { strip: SYSTEM, bus: BusId::A2, on: false });
    m.pump(1000);
    let s = m.state.as_ref().unwrap().strips.iter().find(|s| s.id == probe).unwrap().clone();
    assert!(s.online, "the strip found its VBAN device");
    assert_eq!(s.hw_label.as_deref(), Some("VBAN: JAM-A1 from 127.0.0.1"));
    let l = m.wait_level("tone over VBAN on A2", |m| m.bus_level(BusId::A2, 400)[0], |l| (l + 6.02).abs() < 0.5);
    assert!((l + 6.02).abs() < 0.5, "A2 {l:.2}");

    // Every wire format keeps the level. PipeWire's vban-recv fixes a
    // session's format at its first packet and keeps the session (stream name
    // + address) even when the sender pauses: after a format change it plays
    // noise near 0 dBFS until the receiver restarts (seen with PipeWire 1.4,
    // docs/PlanNetzwerkAudio.md). So: change the format, restart the
    // receiver, then the stream comes back under the same key and the strip
    // relinks by itself.
    for format in [lm_protocol::VbanFormat::S24, lm_protocol::VbanFormat::F32, lm_protocol::VbanFormat::S16] {
        m.send(EngineCommand::UpdateVbanSend { send: VbanSend { format, ..send.clone() } });
        m.send(EngineCommand::UpdateVbanReceiver { receiver: VbanReceiver { enabled: false, ..receiver.clone() } });
        m.pump(500);
        m.send(EngineCommand::UpdateVbanReceiver { receiver: receiver.clone() });
        m.pump(1500);
        let l = m.wait_level(&format!("{format:?} over VBAN"), |m| m.bus_level(BusId::A2, 400)[0], |l| (l + 6.02).abs() < 0.5);
        assert!((l + 6.02).abs() < 0.5, "{format:?}: A2 {l:.2}");
    }
    assert!(m.network_errors.is_empty(), "{:?}", m.network_errors);

    // Off: modules and their nodes go, the strip waits offline.
    m.send(EngineCommand::SetNetworkEnabled { on: false });
    m.pump(1000);
    assert!(vban_nodes(&m).is_empty(), "{:?}", vban_nodes(&m));
    let st = m.state.clone().unwrap();
    assert!(!st.devices.iter().any(|d| d.node_name == KEY));
    assert!(!st.strips.iter().find(|s| s.id == probe).unwrap().online);
    assert_eq!(st.network_status, Default::default());

    // On again, then quit while it runs: nothing is left behind.
    m.send(EngineCommand::SetNetworkEnabled { on: true });
    m.pump(1500);
    assert!(!vban_nodes(&m).is_empty(), "loaded again");
    m.stop();
    for _ in 0..40 {
        if vban_nodes(&m).is_empty() {
            break;
        }
        m.rig.settle(50);
    }
    assert!(vban_nodes(&m).is_empty(), "after quitting: {:?}", vban_nodes(&m));
}

/// Receiver option `format_guard` (net_guard.rs): the engine relays the
/// UDP port and restarts a stream's receiver when its format changes. The
/// sender switches S16 -> S24 -> F32 -> S16 while the receiver keeps running;
/// after every switch the tone must come back on A2 at -6.02 dBFS (without
/// the guard PipeWire's vban-recv plays noise near 0 dBFS until it is
/// restarted, see `mixer_vban_round_trip_over_localhost`). The device keeps
/// its key, so the strip relinks by itself. Port 6994.
#[test]
#[ignore = "requires a PipeWire daemon; run with `make test-audio`"]
fn mixer_vban_format_guard_follows_format_changes() {
    use lm_protocol::{StripKind, VbanFormat, VbanReceiver, VbanSend};
    const PORT: u16 = 6994;
    const KEY: &str = "vban:JAM-A1@127.0.0.1";
    let mut m = MixerRig::new();
    m.send(EngineCommand::AddVbanSend { bus: BusId::A1 });
    m.pump(300);
    let st = m.state.clone().unwrap();
    let send = VbanSend { host: "127.0.0.1".into(), port: PORT, format: VbanFormat::S16, ..st.network.sends[0].clone() };
    let receiver = VbanReceiver { port: PORT, latency_ms: 20, format_guard: true, ..st.network.receivers[0].clone() };
    m.send(EngineCommand::UpdateVbanSend { send: send.clone() });
    m.send(EngineCommand::UpdateVbanReceiver { receiver: receiver.clone() });
    m.send(EngineCommand::SetNetworkEnabled { on: true });
    m.play_into_system();
    let mut found = false;
    for _ in 0..40 {
        m.pump(100);
        if m.state.as_ref().unwrap().devices.iter().any(|d| d.node_name == KEY) {
            found = true;
            break;
        }
    }
    let st = m.state.clone().unwrap();
    assert!(found, "no device {KEY}: devices {:?}, errors {:?}", st.devices, m.network_errors);
    assert_eq!(st.network_status.active_receivers, vec![receiver.id], "the guarded receiver counts as running");
    assert_eq!(st.devices.iter().find(|d| d.node_name == KEY).unwrap().description, "VBAN: JAM-A1 from 127.0.0.1");

    m.send(EngineCommand::AddStrip { kind: StripKind::Hardware });
    m.pump(800);
    let probe = m.state.as_ref().unwrap().strips.iter().map(|s| s.id).max().unwrap();
    m.send(EngineCommand::SetStripDevice { strip: probe, hw_key: KEY.into() });
    for (b, on) in [(BusId::A1, false), (BusId::A2, true), (BusId::B1, false), (BusId::B2, false)] {
        m.send(EngineCommand::SetRoute { strip: probe, bus: b, on });
    }
    m.send(EngineCommand::SetRoute { strip: SYSTEM, bus: BusId::A2, on: false });
    m.pump(1000);
    let l = m.wait_level("S16 over the guarded receiver", |m| m.bus_level(BusId::A2, 400)[0], |l| (l + 6.02).abs() < 0.5);
    assert!((l + 6.02).abs() < 0.5, "S16: A2 {l:.2}");

    // Only the sender changes; the receiver is never touched.
    for format in [VbanFormat::S24, VbanFormat::F32, VbanFormat::S16] {
        m.send(EngineCommand::UpdateVbanSend { send: VbanSend { format, ..send.clone() } });
        m.pump(1500);
        let l = m.wait_level(&format!("{format:?} after a format change"), |m| m.bus_level(BusId::A2, 400)[0], |l| (l + 6.02).abs() < 0.5);
        assert!((l + 6.02).abs() < 0.5, "{format:?}: A2 {l:.2}");
        let s = m.state.as_ref().unwrap().strips.iter().find(|s| s.id == probe).unwrap().clone();
        assert!(s.online, "{format:?}: the strip relinked to the restarted stream");
    }
    assert!(m.network_errors.is_empty(), "{:?}", m.network_errors);

    // Guard off at runtime: back to the direct module, still receiving.
    m.send(EngineCommand::UpdateVbanReceiver { receiver: VbanReceiver { format_guard: false, ..receiver.clone() } });
    m.pump(1500);
    let l = m.wait_level("direct module again", |m| m.bus_level(BusId::A2, 400)[0], |l| (l + 6.02).abs() < 0.5);
    assert!((l + 6.02).abs() < 0.5, "direct: A2 {l:.2}");
    m.stop();
}

/// A 5.1 bus over VBAN (docs/PlanNetzwerkAudio.md, phase 4): the stream
/// carries six channels but no positions (ports `UNK`); a hardware strip on
/// it, set to Auto as the GUI does, must become 5.1 (channels by count,
/// `node_layout`) and pass the tone on. Port 6996.
#[test]
#[ignore = "requires a PipeWire daemon; run with `make test-audio`"]
fn mixer_vban_carries_a_51_bus() {
    use lm_protocol::{ChannelLayout, StripKind, UpmixMethod, UpmixParams, VbanReceiver, VbanSend};
    const PORT: u16 = 6996;
    const KEY: &str = "vban:JAM-A2@127.0.0.1";
    let mut m = MixerRig::new();
    m.send(EngineCommand::SetRoute { strip: SYSTEM, bus: BusId::A1, on: false });
    m.send(EngineCommand::SetRoute { strip: SYSTEM, bus: BusId::A2, on: true });
    m.send(EngineCommand::SetBusTarget { bus: BusId::A2, hw_key: SURROUND.into() });
    m.send(EngineCommand::SetBusLayout { bus: BusId::A2, layout: Some(ChannelLayout::S5_1) });
    m.send(EngineCommand::SetBusUpmix { bus: BusId::A2, params: UpmixParams { method: UpmixMethod::Copy, ..UpmixParams::default() } });
    m.send(EngineCommand::AddVbanSend { bus: BusId::A2 });
    m.pump(500);
    let st = m.state.clone().unwrap();
    m.send(EngineCommand::UpdateVbanSend { send: VbanSend { host: "127.0.0.1".into(), port: PORT, ..st.network.sends[0].clone() } });
    m.send(EngineCommand::UpdateVbanReceiver { receiver: VbanReceiver { port: PORT, latency_ms: 20, ..st.network.receivers[0].clone() } });
    m.send(EngineCommand::SetNetworkEnabled { on: true });
    m.play_into_system();
    let mut dev = None;
    for _ in 0..40 {
        m.pump(100);
        dev = m.state.as_ref().unwrap().devices.iter().find(|d| d.node_name == KEY).cloned();
        if dev.as_ref().is_some_and(|d| d.channels == 6) {
            break;
        }
    }
    let dev = dev.unwrap_or_else(|| panic!("no {KEY}: {:?}", m.network_errors));
    assert_eq!(dev.channels, 6);
    assert_eq!(dev.layout, Some(ChannelLayout::S5_1), "six UNK ports count as 5.1");

    m.send(EngineCommand::AddStrip { kind: StripKind::Hardware });
    m.pump(800);
    let probe = m.state.as_ref().unwrap().strips.iter().map(|s| s.id).max().unwrap();
    m.send(EngineCommand::SetStripDevice { strip: probe, hw_key: KEY.into() });
    m.send(EngineCommand::SetStripLayout { strip: probe, layout: None });
    for (b, on) in [(BusId::A1, true), (BusId::A2, false), (BusId::B1, false), (BusId::B2, false)] {
        m.send(EngineCommand::SetRoute { strip: probe, bus: b, on });
    }
    let mut layout = None;
    for _ in 0..30 {
        m.pump(100);
        layout = m.state.as_ref().unwrap().strips.iter().find(|s| s.id == probe).map(|s| s.layout);
        if layout == Some(ChannelLayout::S5_1) {
            break;
        }
    }
    assert_eq!(layout, Some(ChannelLayout::S5_1), "Auto follows the stream's six channels");
    // Copy upmix: every channel of the 5.1 stream carries the tone; the
    // 5.1 strip is downmixed onto stereo A1, so it arrives clearly louder
    // than silence (the exact sum depends on the downmix matrix).
    let l = m.wait_level("5.1 over VBAN on A1", |m| m.bus_level(BusId::A1, 400)[0], |l| l > -20.0);
    assert!(l > -20.0, "A1 {l:.2}");
    m.stop();
}

// ---- MIDI control (docs/PlanMidiLearn.md) ---------------------------------------

/// A controller that looks like one behind WirePlumber's ALSA bridge is
/// connected to `lm.midi`; learning binds its fader to the System strip,
/// which then moves the level by the fader taper's dB value; a learned pad
/// toggles mute; the main switch removes and restores the node; nothing of
/// it outlives the engine.
#[test]
#[ignore = "requires a PipeWire daemon; run with `make test-audio`"]
fn mixer_midi_learns_a_fader_and_a_pad() {
    use lm_engine::midi::node::MidiSourceNode;
    use lm_protocol::midi::MidiRange;
    use lm_protocol::{ControlValue, MidiControl, MidiKind, MidiSource, MidiTarget};

    const DEVICE: &str = "Test Keys: USB MIDI";
    let mut m = MixerRig::new();
    m.play_into_system();
    let mut keys = MidiSourceNode::new(&m.rig.core, "test-midi-keys", DEVICE).expect("MIDI source");
    m.pump(600);
    let state = m.state.clone().expect("state");
    assert!(!state.midi_enabled, "MIDI is off by default");
    assert!(!engine_nodes(&m.rig).contains(&"lm.midi".to_string()), "no lm.midi while off");
    assert!(state.midi_devices.is_empty(), "no devices listed while off");
    m.send(EngineCommand::SetMidiEnabled { on: true });
    m.pump(600);
    let state = m.state.clone().expect("state");
    assert_eq!(state.midi_devices, [DEVICE], "the test controller is listed");
    assert_eq!(m.rig.link_count("test-midi-keys", "lm.midi"), 1, "controller → lm.midi");

    // Learn: the next CC binds the System fader.
    let gain = MidiTarget::strip(MidiControl::Gain, SYSTEM);
    m.send(EngineCommand::MidiLearn { target: Some(gain) });
    m.pump(100);
    keys.send(&[0xb0, 7, 99]);
    m.pump(300);
    assert_eq!(m.midi_learned.len(), 1, "learned: {:?}", m.midi_learned);
    let b = &m.midi_learned[0];
    assert_eq!(b.device.as_deref(), Some(DEVICE));
    assert_eq!(b.source, MidiSource { kind: MidiKind::Cc, channel: 0, number: 7 });
    assert_eq!(m.state.as_ref().unwrap().midi.bindings.len(), 1, "binding is in the profile");

    // The fader stands at 0 dB = CC 99 (soft takeover catches it there), then
    // moves down to CC 70.
    let before = m.strip_level(SYSTEM, 500)[0];
    for v in [99u8, 90, 80, 70] {
        keys.send(&[0xb0, 7, v]);
        m.pump(100);
    }
    m.pump(300);
    let expected = MidiRange::Fader.value_of_midi(70);
    let after = m.strip_level(SYSTEM, 500)[0];
    assert!(((after - before) - expected).abs() < 0.5, "CC 70 = {expected:.2} dB, level moved {:.2} dB", after - before);
    let last = m.midi_controls.iter().rev().find(|(t, _)| *t == gain).map(|(_, v)| *v);
    assert_eq!(last, Some(ControlValue::Level(expected)), "the GUI hears where the fader went");

    // A pad: learned on its press, toggles mute on the next one.
    let mute = MidiTarget::strip(MidiControl::Mute, SYSTEM);
    m.send(EngineCommand::MidiLearn { target: Some(mute) });
    m.pump(100);
    keys.send(&[0x99, 36, 100]);
    keys.send(&[0x89, 36, 0]);
    m.pump(300);
    assert_eq!(m.midi_learned.len(), 2);
    let system_mute = |m: &MixerRig| m.state.as_ref().unwrap().strips.iter().find(|s| s.id == SYSTEM).unwrap().mute;
    assert!(!system_mute(&m), "learning does not toggle");
    keys.send(&[0x99, 36, 100]);
    m.pump(300);
    assert!(system_mute(&m), "the pad mutes System");
    keys.send(&[0x89, 36, 0]);
    keys.send(&[0x99, 36, 100]);
    m.pump(300);
    assert!(!system_mute(&m), "and unmutes it");

    // Main switch off: lm.midi goes, the bindings stay; on: back and linked.
    m.send(EngineCommand::SetMidiEnabled { on: false });
    m.pump(400);
    assert!(!engine_nodes(&m.rig).contains(&"lm.midi".to_string()), "{:?}", engine_nodes(&m.rig));
    assert!(m.state.as_ref().unwrap().midi_devices.is_empty());
    assert_eq!(m.state.as_ref().unwrap().midi.bindings.len(), 2);
    m.send(EngineCommand::SetMidiEnabled { on: true });
    m.pump(600);
    assert_eq!(m.rig.link_count("test-midi-keys", "lm.midi"), 1, "relinked after switching on");

    assert!(m.midi_errors.is_empty(), "{:?}", m.midi_errors);
    m.stop();
    drop(keys);
    assert!(engine_nodes(&m.rig).is_empty(), "lm.* nodes left after exit: {:?}", engine_nodes(&m.rig));
}

/// Bindings survive a restart with the profile; a controller that is
/// unplugged and plugged in again is relinked.
#[test]
#[ignore = "requires a PipeWire daemon; run with `make test-audio`"]
fn mixer_midi_bindings_survive_a_restart_and_replugging() {
    use lm_engine::midi::node::MidiSourceNode;
    use lm_protocol::{MidiControl, MidiTarget};

    const DEVICE: &str = "Test Pads: MIDI 1";
    let mut m = MixerRig::new();
    let mut pads = MidiSourceNode::new(&m.rig.core, "test-midi-pads", DEVICE).expect("MIDI source");
    m.send(EngineCommand::SetMidiEnabled { on: true });
    m.pump(600);
    m.send(EngineCommand::MidiLearn { target: Some(MidiTarget::route(SYSTEM, BusId::B1)) });
    m.pump(100);
    pads.send(&[0x90, 40, 90]);
    m.pump(400);
    assert_eq!(m.midi_learned.len(), 1);

    // Unplug, plug in again.
    drop(pads);
    m.pump(400);
    assert!(m.state.as_ref().unwrap().midi_devices.is_empty(), "unplugged");
    let pads = MidiSourceNode::new(&m.rig.core, "test-midi-pads", DEVICE).expect("MIDI source");
    m.pump(600);
    assert_eq!(m.state.as_ref().unwrap().midi_devices, [DEVICE]);
    assert_eq!(m.rig.link_count("test-midi-pads", "lm.midi"), 1);

    // Restart: same profile directory, the binding is back.
    drop(pads);
    m.stop();
    m.engine = spawn();
    m.stopped = false;
    m.state = None;
    m.pump(1200);
    let state = m.state.clone().expect("state after restart");
    assert_eq!(state.midi.bindings.len(), 1, "binding saved with the profile");
    assert_eq!(state.midi.bindings[0].target, MidiTarget::route(SYSTEM, BusId::B1));
    assert_eq!(state.midi.bindings[0].target.control, MidiControl::Route);
    assert!(state.midi_enabled, "switched on stays on (config.toml)");
    m.stop();
}

// ---- CLAP plugins (docs/PlanClapPlugins.md) ---------------------------------

const CLAP_GAIN: &str = "clap:org.jammeeter.test.gain";

/// The newest `lib<name>.so` cargo built for this profile.
fn built_library(name: &str) -> std::path::PathBuf {
    let exe = std::env::current_exe().unwrap();
    // `<profile>/deps/<test>` or (newer cargo) `<profile>/build/<crate>/<hash>/out/<test>`;
    // a fresh build has no `deps` folder at all.
    let profile = exe
        .ancestors()
        .find(|d| d.file_name().is_some_and(|n| n == "build" || n == "deps"))
        .and_then(|d| d.parent())
        .expect("cargo's profile directory");
    let file = format!("lib{name}.so");
    let mut found = vec![profile.join(&file)];
    for dir in [profile.join("deps"), profile.join(format!("build/{}", name.replace('_', "-")))] {
        for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            found.push(e.path().join("out").join(&file));
            found.push(e.path());
        }
    }
    found
        .into_iter()
        .filter(|p| p.file_name().is_some_and(|n| n.to_string_lossy().starts_with(&format!("lib{name}")) && n.to_string_lossy().ends_with(".so")))
        .filter_map(|p| Some((std::fs::metadata(&p).ok()?.modified().ok()?, p)))
        .max()
        .map(|(_, p)| p)
        .unwrap_or_else(|| panic!("{file} built by cargo"))
}

/// A folder with the test plugins of `lm-clap-testplug` as `test.clap` and
/// the shipped voice changer as `jam-voice.clap` (the newest libraries cargo
/// built for this profile).
fn clap_dir() -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("lm-audio-clap-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::copy(built_library("lm_clap_testplug"), dir.join("test.clap")).unwrap();
    std::fs::copy(built_library("jam_voice"), dir.join("jam-voice.clap")).unwrap();
    dir
}

impl MixerRig {
    /// Wait for a catalog that lists `uri`.
    fn wait_for_plugin(&mut self, uri: &str) -> lm_protocol::PluginInfo {
        for _ in 0..200 {
            if let Some(p) = self.catalog.as_ref().and_then(|c| c.iter().find(|p| p.uri == uri)) {
                return p.clone();
            }
            self.pump(50);
        }
        panic!("{uri} not in the plugin catalog after 10 s");
    }

    fn strip_state(&self, strip: u32) -> lm_protocol::StripState {
        self.state.as_ref().expect("state").strips.iter().find(|s| s.id == strip).cloned().expect("strip")
    }
}

/// LV2 switched off: its plugins pass the sound, and once none runs the
/// host is dropped (its memory back). Switched on again it scans anew and
/// the plugin works as before.
#[test]
#[ignore = "requires a PipeWire daemon; run with `make test-audio`"]
fn mixer_lv2_switched_off_releases_its_host() {
    use lm_protocol::PluginFormat;
    let mut m = MixerRig::new();
    m.wait_catalog();
    m.play_into_system();
    m.add_eq_plus_6(SYSTEM);
    m.wait_level("EQ +6 dB", MixerRig::system_peak, |l| (l - -0.02).abs() < 0.3);
    m.send(EngineCommand::SetPluginFormat { format: PluginFormat::Lv2, on: false });
    m.wait_level("LV2 off: passes", MixerRig::system_peak, |l| (l - -6.02).abs() < 0.3);
    m.pump(1000);
    m.scanning_seen.clear();
    m.catalog = None;
    m.send(EngineCommand::SetPluginFormat { format: PluginFormat::Lv2, on: true });
    m.wait_for_plugin(LSP_EQ);
    assert!(m.scanning_seen.contains(&PluginFormat::Lv2), "the released host means a new scan");
    m.wait_level("LV2 on again", MixerRig::system_peak, |l| (l - -0.02).abs() < 0.3);
    assert!(m.plugin_errors.is_empty(), "{:?}", m.plugin_errors);
    m.stop();
}

/// A CLAP plugin works like an LV2 one: switched on in the settings, found
/// in CLAP_PATH, inserted, its parameters move the level, a change it makes
/// itself comes back, its latency counts for SYNC, it survives a restart,
/// and with CLAP switched off it stays in the profile and passes the sound.
#[test]
#[ignore = "requires a PipeWire daemon; run with `make test-audio`"]
fn mixer_clap_plugin_works_like_an_lv2_one() {
    use lm_protocol::PluginFormat;
    std::env::set_var("CLAP_PATH", clap_dir());
    let mut m = MixerRig::new();
    m.wait_catalog();
    assert!(m.state.as_ref().unwrap().plugin_formats == [PluginFormat::Lv2], "CLAP is off by default");
    assert!(m.catalog.as_ref().unwrap().iter().all(|p| p.format == PluginFormat::Lv2));

    m.send(EngineCommand::SetPluginFormat { format: PluginFormat::Clap, on: true });
    let info = m.wait_for_plugin(CLAP_GAIN);
    assert!(info.compatible && info.format == PluginFormat::Clap, "{info:?}");
    assert!(m.catalog.as_ref().unwrap().iter().any(|p| p.uri == LSP_EQ), "LV2 stays in the catalog");

    m.play_into_system();
    m.send(EngineCommand::AddPlugin { strip: SYSTEM, uri: CLAP_GAIN.into(), index: None });
    m.pump(300);
    let slot = m.strip_plugins(SYSTEM).last().expect("slot added").slot_id;
    m.send(EngineCommand::SetPluginParam { strip: SYSTEM, slot, symbol: "1".into(), value: -12.0 });
    m.wait_level("CLAP gain −12 dB", MixerRig::system_peak, |l| (l - -18.06).abs() < 0.3);

    // Nudge: the plugin sets its gain to −6 dB itself; the engine takes it.
    m.send(EngineCommand::SetPluginParam { strip: SYSTEM, slot, symbol: "5".into(), value: 1.0 });
    m.wait_level("the plugin's own change", MixerRig::system_peak, |l| (l - -12.04).abs() < 0.3);
    m.send(EngineCommand::SetPluginEnabled { strip: SYSTEM, slot, enabled: true }); // any State
    m.pump(200);
    let p = &m.strip_plugins(SYSTEM)[0];
    assert_eq!(p.params.get("1"), Some(&-6.0), "{p:?}");
    let latency = m.strip_state(SYSTEM).plugin_latency_ms;
    assert!((latency - 64.0 / 48.0).abs() < 0.05, "64 samples reported: {latency:.3} ms");

    m.send(EngineCommand::SetPluginEnabled { strip: SYSTEM, slot, enabled: false });
    m.wait_level("CLAP plugin off", MixerRig::system_peak, |l| (l - -6.02).abs() < 0.3);
    m.send(EngineCommand::SetPluginEnabled { strip: SYSTEM, slot, enabled: true });
    m.wait_level("on again", MixerRig::system_peak, |l| (l - -12.04).abs() < 0.3);

    // Restart: format, slot, values and the plugin's state come back.
    m.restart();
    m.wait_for_plugin(CLAP_GAIN);
    m.wait_level("after a restart", MixerRig::system_peak, |l| (l - -12.04).abs() < 0.3);
    let saved = lm_engine::persist::load_profile("Default").unwrap();
    let st = saved.strips.iter().find(|s| s.id == SYSTEM).unwrap().plugins[0].state.clone().unwrap_or_default();
    assert!(!st.is_empty(), "the plugin's state is kept in the profile");

    // Switched off: it stays, marked missing, and passes the sound.
    m.send(EngineCommand::SetPluginFormat { format: PluginFormat::Clap, on: false });
    m.wait_level("CLAP switched off", MixerRig::system_peak, |l| (l - -6.02).abs() < 0.3);
    let p = &m.strip_plugins(SYSTEM)[0];
    assert!(p.missing && p.uri == CLAP_GAIN, "{p:?}");
    assert!(m.catalog.as_ref().unwrap().iter().all(|p| p.format == PluginFormat::Lv2));

    // Off and none of its plugins running: the CLAP host is dropped (memory
    // back). Switched on again it scans anew, and the slot plays again.
    m.pump(1000);
    m.scanning_seen.clear();
    m.send(EngineCommand::SetPluginFormat { format: PluginFormat::Clap, on: true });
    m.wait_for_plugin(CLAP_GAIN);
    assert!(m.scanning_seen.contains(&PluginFormat::Clap), "the released host means a new scan");
    m.wait_level("CLAP on again", MixerRig::system_peak, |l| (l - -12.04).abs() < 0.3);
    assert!(m.plugin_errors.is_empty(), "{:?}", m.plugin_errors);
    m.stop();
}

/// The shipped voice changer (`crates/jam-voice`): found as a CLAP plugin,
/// its voice is a choice list, a voice changes the sound, Amount 0 passes
/// the input unchanged, its latency counts, and the chosen voice survives a
/// restart in the profile.
#[test]
#[ignore = "requires a PipeWire daemon; run with `make test-audio`"]
fn mixer_voice_changer_plugin() {
    use lm_protocol::{ParamKind, PluginFormat};
    const VOICE: &str = "clap:org.jammeeter.voice-changer";
    std::env::set_var("CLAP_PATH", clap_dir());
    let mut m = MixerRig::new();
    m.wait_catalog();
    m.send(EngineCommand::SetPluginFormat { format: PluginFormat::Clap, on: true });
    let info = m.wait_for_plugin(VOICE);
    assert!(info.compatible && info.mono, "{info:?}");
    assert_eq!(info.params[0].kind, ParamKind::Enum);
    assert_eq!(info.params[0].choices.len(), jam_voice::voice::VOICES.len());

    m.play_into_system();
    m.send(EngineCommand::AddPlugin { strip: SYSTEM, uri: VOICE.into(), index: None });
    m.pump(300);
    let slot = m.strip_plugins(SYSTEM).last().expect("slot added").slot_id;
    let set = |m: &mut MixerRig, symbol: &str, value: f32| {
        m.send(EngineCommand::SetPluginParam { strip: SYSTEM, slot, symbol: symbol.into(), value })
    };
    // Amount 0: the dry path, delayed but unchanged.
    set(&mut m, "2", 0.0);
    m.wait_level("Amount 0 passes the tone", MixerRig::system_peak, |l| (l - -6.02).abs() < 0.3);
    // Walkie-talkie (index 6) on a 0.5 sine: band, drive, compressor — a
    // different level, but sound.
    set(&mut m, "1", 6.0);
    set(&mut m, "2", 100.0);
    m.wait_level("walkie-talkie changes the sound", MixerRig::system_peak, |l| l > -30.0 && (l - -6.02).abs() > 1.0);
    m.send(EngineCommand::SetPluginEnabled { strip: SYSTEM, slot, enabled: true }); // any State
    m.pump(200);
    let latency = m.strip_state(SYSTEM).plugin_latency_ms;
    assert!((latency - 1326.0 / 48.0).abs() < 0.05, "1326 samples reported: {latency:.3} ms");

    m.restart();
    m.wait_for_plugin(VOICE);
    m.pump(500);
    let p = &m.strip_plugins(SYSTEM)[0];
    assert_eq!(p.params.get("1"), Some(&6.0), "the voice is kept in the profile: {p:?}");
    m.wait_level("after a restart", MixerRig::system_peak, |l| l > -30.0 && (l - -6.02).abs() > 1.0);
    assert!(m.plugin_errors.is_empty(), "{:?}", m.plugin_errors);
    m.stop();
}

/// The built-in effects move among the plugins (docs/PlanSendReturn.md,
/// part 3): a −12 dB plugin before the gate closes it, after it not; the
/// order survives a restart.
#[test]
#[ignore]
fn mixer_chain_order_moves_the_built_in_effects() {
    use lm_protocol::{ChainItem, GateParams, PluginFormat};
    std::env::set_var("CLAP_PATH", clap_dir());
    let mut m = MixerRig::new();
    m.wait_catalog();
    m.send(EngineCommand::SetPluginFormat { format: PluginFormat::Clap, on: true });
    m.wait_for_plugin(CLAP_GAIN);
    m.play_into_system();
    m.send(EngineCommand::AddPlugin { strip: SYSTEM, uri: CLAP_GAIN.into(), index: None });
    m.pump(300);
    let slot = m.strip_plugins(SYSTEM).last().expect("slot added").slot_id;
    m.send(EngineCommand::SetPluginParam { strip: SYSTEM, slot, symbol: "1".into(), value: -12.0 });
    let gate = GateParams { enabled: true, threshold_db: -15.0, range_db: -60.0, ..GateParams::default() };
    m.send(EngineCommand::SetGateParams { strip: SYSTEM, params: gate });
    m.wait_level("gate open, then −12 dB", MixerRig::system_peak, |l| (l - -18.06).abs() < 0.3);
    assert_eq!(m.strip_state(SYSTEM).chain, [ChainItem::Gate, ChainItem::Comp, ChainItem::Eq, ChainItem::Slot(slot)]);

    m.send(EngineCommand::MoveChainItem { strip: SYSTEM, item: ChainItem::Slot(slot), index: 0 });
    m.wait_level("plugin first: the gate closes", MixerRig::system_peak, |l| l < -60.0);
    assert_eq!(m.strip_state(SYSTEM).chain, [ChainItem::Slot(slot), ChainItem::Gate, ChainItem::Comp, ChainItem::Eq]);

    m.restart();
    m.wait_for_plugin(CLAP_GAIN);
    m.pump(500);
    assert_eq!(m.strip_state(SYSTEM).chain[0], ChainItem::Slot(slot), "order kept in the profile");
    m.wait_level("after a restart", MixerRig::system_peak, |l| l < -60.0);

    m.send(EngineCommand::MoveChainItem { strip: SYSTEM, item: ChainItem::Gate, index: 0 });
    m.wait_level("gate first again", MixerRig::system_peak, |l| (l - -18.06).abs() < 0.3);
    m.stop();
}

/// FX presets: a chain saved from one strip comes back with its values,
/// its place before the gate and fresh slot ids; rename and delete follow.
#[test]
#[ignore]
fn mixer_fx_presets_save_and_load_a_chain() {
    use lm_protocol::{ChainItem, GateParams, PluginFormat};
    std::env::set_var("CLAP_PATH", clap_dir());
    let mut m = MixerRig::new();
    m.wait_catalog();
    m.send(EngineCommand::SetPluginFormat { format: PluginFormat::Clap, on: true });
    m.wait_for_plugin(CLAP_GAIN);
    m.play_into_system();
    m.send(EngineCommand::AddPlugin { strip: SYSTEM, uri: CLAP_GAIN.into(), index: None });
    m.pump(300);
    let slot = m.strip_plugins(SYSTEM).last().expect("slot added").slot_id;
    m.send(EngineCommand::SetPluginParam { strip: SYSTEM, slot, symbol: "1".into(), value: -12.0 });
    m.send(EngineCommand::MoveChainItem { strip: SYSTEM, item: ChainItem::Slot(slot), index: 0 });
    m.wait_level("−12 dB plugin", MixerRig::system_peak, |l| (l - -18.06).abs() < 0.3);

    m.send(EngineCommand::SaveFxPreset { strip: SYSTEM, name: "Voice".into() });
    m.pump(300);
    assert_eq!(m.state.as_ref().unwrap().fx_presets, ["Voice"]);
    assert_eq!(m.strip_state(SYSTEM).fx_preset.as_deref(), Some("Voice"));

    m.send(EngineCommand::RemovePlugin { strip: SYSTEM, slot });
    m.wait_level("plugin removed", MixerRig::system_peak, |l| (l - -6.02).abs() < 0.3);

    // Loaded: value back, place before the gate (which then closes).
    let gate = GateParams { enabled: true, threshold_db: -15.0, range_db: -60.0, ..GateParams::default() };
    m.send(EngineCommand::SetGateParams { strip: SYSTEM, params: gate });
    m.send(EngineCommand::LoadFxPreset { strip: SYSTEM, name: "Voice".into() });
    m.wait_level("preset loaded: plugin, then the closed gate", MixerRig::system_peak, |l| l < -60.0);
    let st = m.strip_state(SYSTEM);
    assert_eq!(st.plugins.len(), 1);
    assert_eq!(st.chain[0], ChainItem::Slot(st.plugins[0].slot_id), "{:?}", st.chain);
    assert_eq!(st.plugins[0].params.get("1"), Some(&-12.0));

    // Loading again replaces, it does not add; ids are fresh.
    let first = st.plugins[0].slot_id;
    m.send(EngineCommand::LoadFxPreset { strip: SYSTEM, name: "Voice".into() });
    m.pump(300);
    let st = m.strip_state(SYSTEM);
    assert_eq!(st.plugins.len(), 1);
    assert!(st.plugins[0].slot_id > first, "fresh id: {}", st.plugins[0].slot_id);
    m.wait_level("loaded again", MixerRig::system_peak, |l| l < -60.0);

    // Effect switcher: hidden is kept in the file, through an overwrite
    // and a rename; shown again it leaves the list.
    assert!(m.state.as_ref().unwrap().fx_presets_hidden.is_empty(), "shown by default");
    m.send(EngineCommand::SetFxPresetInSwitcher { name: "Voice".into(), shown: false });
    m.pump(200);
    assert_eq!(m.state.as_ref().unwrap().fx_presets_hidden, ["Voice"]);
    m.send(EngineCommand::SaveFxPreset { strip: SYSTEM, name: "Voice".into() });
    m.pump(200);
    assert_eq!(m.state.as_ref().unwrap().fx_presets_hidden, ["Voice"], "an overwrite keeps it hidden");

    m.send(EngineCommand::RenameFxPreset { from: "Voice".into(), to: "Speech".into() });
    m.pump(200);
    assert_eq!(m.state.as_ref().unwrap().fx_presets, ["Speech"]);
    assert_eq!(m.state.as_ref().unwrap().fx_presets_hidden, ["Speech"], "a rename keeps it hidden");
    m.send(EngineCommand::SetFxPresetInSwitcher { name: "Speech".into(), shown: true });
    m.pump(200);
    assert!(m.state.as_ref().unwrap().fx_presets_hidden.is_empty());
    assert_eq!(m.strip_state(SYSTEM).fx_preset.as_deref(), Some("Speech"));
    m.send(EngineCommand::LoadFxPreset { strip: SYSTEM, name: "Voice".into() });
    m.pump(200);
    assert_eq!(m.profile_errors.len(), 1, "unknown preset: {:?}", m.profile_errors);
    m.send(EngineCommand::DeleteFxPreset { name: "Speech".into() });
    m.pump(200);
    assert!(m.state.as_ref().unwrap().fx_presets.is_empty());
    assert_eq!(m.strip_state(SYSTEM).fx_preset, None);
    m.stop();
}

// ---- external insert (send/return, docs/PlanSendReturn.md) -----------------

#[test]
#[ignore]
fn mixer_external_insert_sends_and_returns() {
    use lm_engine::mixer::node::{TestHost, ENGINE_NODE, RETURN_NODE};
    const HOST: &str = "fxhost.test";
    let mut m = MixerRig::new();
    m.play_into_system();
    // The "plugin host": plays its input back at −6.02 dB.
    let host = TestHost::new(&m.rig.core, HOST, 0.5).expect("test host");
    m.pump(400);
    let devices = m.state.as_ref().unwrap().devices.clone();
    for class in ["Audio/Sink", "Audio/Source"] {
        assert!(
            devices.iter().any(|d| d.program && d.node_name == HOST && d.media_class == class),
            "{HOST} listed as a program ({class}): {devices:?}"
        );
    }

    m.send(EngineCommand::AddExternalInsert { strip: SYSTEM, index: None });
    m.pump(600);
    let slot = m.strip_plugins(SYSTEM).iter().find(|p| p.is_external()).expect("external slot").slot_id;
    let outs = m.rig.port_names(ENGINE_NODE, PortDirection::Out);
    let ins = m.rig.port_names(RETURN_NODE, PortDirection::In);
    assert!(outs.iter().any(|p| p == "insert.1.send.FL") && ins.iter().any(|p| p == "insert.1.return.FR"), "{outs:?} {ins:?}");
    m.wait_level("nothing linked: the insert passes its input", |m| m.strip_level(SYSTEM, 400)[0], |l| (l - -6.02).abs() < 0.3);

    m.send(EngineCommand::SetExternalInsert { strip: SYSTEM, slot, send_to: Some(HOST.into()), return_from: Some(HOST.into()) });
    m.wait_level("through the host at −6 dB", |m| m.strip_level(SYSTEM, 400)[0], |l| (l - -12.04).abs() < 0.3);
    assert_eq!(m.rig.link_count(ENGINE_NODE, HOST), 2);
    assert_eq!(m.rig.link_count(HOST, RETURN_NODE), 2);
    assert!(m.strip_plugins(SYSTEM)[0].external.as_ref().unwrap().connected);

    // The round trip: at least one cycle (PipeWire breaks the loop there).
    m.send(EngineCommand::MeasureExternalLatency { strip: SYSTEM, slot });
    for _ in 0..40 {
        if !m.ext_latency.is_empty() {
            break;
        }
        m.pump(100);
    }
    let ms = m.ext_latency.first().copied().flatten().expect("a measurement");
    eprintln!("external insert round trip: {ms} ms");
    assert!(ms > 0.5 && ms < 200.0, "{ms} ms");
    m.pump(300);
    let st = m.state.as_ref().unwrap();
    let strip = st.strips.iter().find(|s| s.id == SYSTEM).unwrap();
    assert_eq!(strip.plugins[0].external.as_ref().unwrap().latency_ms, ms);
    assert!((strip.plugin_latency_ms - ms).abs() < 0.1, "SYNC follows: {} ms", strip.plugin_latency_ms);

    // A program made of two nodes (sink + source, pw-loopback): PipeWire
    // cannot see the loop through it. Returned straight into lm.engine this
    // stopped the whole graph; through lm.return it keeps running.
    let props = |class: &str, name: &str| {
        format!("media.class={class} node.name={name} audio.position=[FL,FR] audio.format=F32 audio.rate=48000 audio.channels=2")
    };
    let mut lp = std::process::Command::new("pw-loopback")
        .arg("-n")
        .arg("fxloop.test")
        .arg(format!("--capture-props={}", props("Audio/Sink", "fxloop.in")))
        .arg(format!("--playback-props={}", props("Audio/Source", "fxloop.out")))
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .expect("pw-loopback");
    m.pump(800);
    m.send(EngineCommand::SetExternalInsert { strip: SYSTEM, slot, send_to: Some("fxloop.in".into()), return_from: Some("fxloop.out".into()) });
    m.pump(800);
    assert_eq!(m.rig.link_count("fxloop.out", RETURN_NODE), 2);
    m.ext_latency.clear();
    m.send(EngineCommand::MeasureExternalLatency { strip: SYSTEM, slot });
    for _ in 0..40 {
        if !m.ext_latency.is_empty() {
            break;
        }
        m.pump(100);
    }
    let ms2 = m.ext_latency.first().copied().flatten().expect("a measurement through pw-loopback");
    eprintln!("round trip through pw-loopback: {ms2} ms");
    let level = m.strip_level(SYSTEM, 600)[0];
    assert!((level - -6.02).abs() < 0.3, "the graph keeps running, unity loopback: {level:.2}");
    let _ = lp.kill();
    let _ = lp.wait();

    // Return opened: passed on again (no silence).
    m.send(EngineCommand::SetExternalInsert { strip: SYSTEM, slot, send_to: Some(HOST.into()), return_from: None });
    m.wait_level("return open", |m| m.strip_level(SYSTEM, 400)[0], |l| (l - -6.02).abs() < 0.3);
    assert!(!m.strip_plugins(SYSTEM)[0].external.as_ref().unwrap().connected);

    m.send(EngineCommand::RemovePlugin { strip: SYSTEM, slot });
    m.pump(600);
    assert!(m.strip_plugins(SYSTEM).is_empty());
    assert!(!m.rig.port_names(ENGINE_NODE, PortDirection::Out).iter().any(|p| p.starts_with("insert.")));
    assert!(m.rig.node_names_starting_with(RETURN_NODE).is_empty(), "{RETURN_NODE} goes with the last insert");
    m.wait_level("insert gone", |m| m.strip_level(SYSTEM, 400)[0], |l| (l - -6.02).abs() < 0.3);
    assert!(m.plugin_errors.is_empty(), "{:?}", m.plugin_errors);
    drop(host);
    m.stop();
}

/// Aux send/return through another program: an A bus plays into it, a
/// hardware strip takes its output (through lm.return, one cycle late).
#[test]
#[ignore]
fn mixer_program_as_bus_target_and_strip_source() {
    use lm_engine::mixer::node::{TestHost, RETURN_NODE};
    const HOST: &str = "fxhost.test";
    let mut m = MixerRig::new();
    m.play_into_system();
    let host = TestHost::new(&m.rig.core, HOST, 0.5).expect("test host");
    m.pump(400);
    m.send(EngineCommand::SetRoute { strip: SYSTEM, bus: BusId::A2, on: true });
    m.send(EngineCommand::SetBusTarget { bus: BusId::A2, hw_key: HOST.into() });
    m.send(EngineCommand::AddStrip { kind: StripKind::Hardware });
    m.pump(800);
    let ret = m.state.as_ref().unwrap().strips.last().unwrap().clone();
    m.send(EngineCommand::SetStripDevice { strip: ret.id, hw_key: HOST.into() });
    m.pump(800);
    let ports = m.rig.port_names(RETURN_NODE, PortDirection::In);
    assert!(ports.contains(&format!("strip.{}.FL", ret.id)), "the return strip's inputs are on {RETURN_NODE}: {ports:?}");
    let level = m.wait_level("A2 → host (−6 dB) → return strip", |m| m.strip_level(ret.id, 400)[0], |l| (l - -12.04).abs() < 0.3);
    assert!((level - -12.04).abs() < 0.3, "{level:.2}");

    // A program made of two nodes, fed by A2 and feeding the strip: the
    // graph keeps running (straight into lm.engine it stopped).
    let props = |class: &str, name: &str| {
        format!("media.class={class} node.name={name} audio.position=[FL,FR] audio.format=F32 audio.rate=48000 audio.channels=2")
    };
    let mut lp = std::process::Command::new("pw-loopback")
        .arg("-n")
        .arg("auxloop.test")
        .arg(format!("--capture-props={}", props("Audio/Sink", "auxloop.in")))
        .arg(format!("--playback-props={}", props("Audio/Source", "auxloop.out")))
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .expect("pw-loopback");
    m.pump(800);
    m.send(EngineCommand::SetBusTarget { bus: BusId::A2, hw_key: "auxloop.in".into() });
    m.send(EngineCommand::SetStripDevice { strip: ret.id, hw_key: "auxloop.out".into() });
    m.wait_level("A2 → pw-loopback → return strip", |m| m.strip_level(ret.id, 400)[0], |l| (l - -6.02).abs() < 0.3);
    let sys = m.strip_level(SYSTEM, 400)[0];
    assert!((sys - -6.02).abs() < 0.3, "the mixer keeps running: {sys:.2}");
    let _ = lp.kill();
    let _ = lp.wait();

    // Back to hardware: the inputs move back to lm.engine, lm.return goes.
    m.send(EngineCommand::SetStripDevice { strip: ret.id, hw_key: SINK.into() });
    m.pump(800);
    assert!(m.rig.node_names_starting_with(RETURN_NODE).is_empty(), "{RETURN_NODE} without program sources");
    drop(host);
    m.stop();
}
