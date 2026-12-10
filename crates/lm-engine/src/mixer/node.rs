//! PipeWire side of the single-node engine.
//!
//! - [`MixerNode`]: one `pw_filter` node `lm.engine` with mono F32 ports
//!   `strip.<id>.<pos>` (in) and `bus.<a1|a2|b1|b2…>.<pos>` (out), one per
//!   channel of the strip's or bus's layout (`FL`, `FR`, `FC`, `LFE` …). The RT
//!   process callback runs [`MixCore`]. pipewire-rs 0.10 has no safe
//!   `pw_filter` wrapper, so this is a small FFI shim (proved in Phase 0,
//!   `spikes/lm-spike/src/bin/filter.rs`, removed 2026-12-05, in git history).
//! - [`virtual_device`]: `support.null-audio-sink` adapters for virtual strips
//!   (`Audio/Sink`) and B buses (`Audio/Source/Virtual`).

use std::ffi::{c_void, CStr, CString};
use std::ptr;
use std::sync::Arc;

use lm_protocol::{BusId, StripId};
use libspa::sys as spa;
use pipewire::core::CoreRc;
use pipewire::node::Node;
use pipewire::properties::properties;
use pipewire::sys as pws;

use lm_protocol::MAX_CHANNELS;

use super::dsp::{BusOut, MixControls, MixCore, StripIn, BUSES};
use super::inserts::{ExtIo, ReturnRing};

pub const ENGINE_NODE: &str = "lm.engine";

/// Node with the inputs that come from other programs: the external inserts'
/// returns (`insert.<id>.return.FL/FR`) and the strips whose source is a
/// program (`strip.<id>.<pos>`). A dead end that hands the audio to the
/// engine through a [`ReturnRing`] (see there why it is not part of
/// `lm.engine`).
pub const RETURN_NODE: &str = "lm.return";

/// Longest cycle the external insert return takes (PipeWire's largest quantum).
const MAX_CYCLE: usize = 8192;

/// Port-name prefix of a strip's inputs on [`ENGINE_NODE`] (`strip.3.`).
/// The trailing dot keeps `strip.1.` from matching `strip.10.*`.
pub fn strip_port_prefix(id: StripId) -> String {
    format!("strip.{id}.")
}

/// Port-name prefix of a bus's outputs on [`ENGINE_NODE`] (`bus.a1.`).
pub fn bus_port_prefix(id: BusId) -> String {
    format!("bus.{}.", id.name().to_lowercase())
}

/// Port-name prefix of a strip's external insert send (outputs, `insert.3.send.`).
/// Not `strip.3.…`: that prefix names the strip's inputs.
pub fn insert_send_prefix(id: StripId) -> String {
    format!("insert.{id}.send.")
}

/// Port-name prefix of a strip's external insert return (inputs).
pub fn insert_return_prefix(id: StripId) -> String {
    format!("insert.{id}.return.")
}

/// A program-fed strip's ring and its per-cycle buffers (one per channel).
type RingIn = (Arc<ReturnRing>, Vec<Vec<f32>>);

/// Everything the RT callback touches. Allocated once, freed after the filter
/// is destroyed (so the callback can no longer run).
struct RtData {
    core: MixCore,
    /// Ports per strip / bus, in layout order.
    in_ports: Vec<Vec<*mut c_void>>,
    out_ports: Vec<Vec<*mut c_void>>,
    /// Per strip: external insert send ports and the ring its return comes
    /// through, if any.
    ext_ports: Vec<Option<([*mut c_void; 2], Arc<ReturnRing>)>>,
    /// Per strip: the return of this cycle, taken from the ring (empty
    /// without an external insert).
    ret_buf: Vec<[Vec<f32>; 2]>,
    /// Per strip whose source is a program: the ring its input comes
    /// through and this cycle's samples (one buffer per channel).
    in_rings: Vec<Option<RingIn>>,
    ext: Vec<ExtIo<'static>>,
    /// Per-cycle scratch, capacity reserved up front: `clear` + `push` never allocates.
    ins: Vec<StripIn<'static>>,
    outs: Vec<BusOut<'static>>,
    /// Clock position the next cycle should start at (gap detection).
    next_position: u64,
    /// Monotonic origin for callback timing.
    epoch: std::time::Instant,
}

unsafe extern "C" fn on_process(data: *mut c_void, position: *mut spa::spa_io_position) {
    if data.is_null() || position.is_null() {
        return;
    }
    let rt = &mut *(data as *mut RtData);
    let clock = &(*position).clock;
    let n = clock.duration as usize;
    let rate = if clock.rate.denom > 0 { clock.rate.denom } else { 48_000 };
    if n == 0 {
        return;
    }

    // Buffers are valid for this cycle only; the 'static lifetimes are erased
    // again before returning (both Vecs are cleared).
    rt.ins.clear();
    for (ports, ring) in rt.in_ports.iter().zip(rt.in_rings.iter_mut()) {
        let mut pair: StripIn<'static> = [None; MAX_CHANNELS];
        for (ch, &p) in ports.iter().enumerate() {
            let buf = pws::pw_filter_get_dsp_buffer(p, n as u32) as *const f32;
            if !buf.is_null() {
                pair[ch] = Some(std::slice::from_raw_parts(buf, n));
            }
        }
        // A program's audio, one cycle late through lm.return (else silence).
        if let Some((ring, bufs)) = ring {
            if n <= MAX_CYCLE {
                let mut out: [&mut [f32]; MAX_CHANNELS] = Default::default();
                let k = bufs.len();
                for (o, b) in out.iter_mut().zip(bufs.iter_mut()) {
                    *o = &mut b[..n];
                }
                if ring.pop(&mut out[..k]) {
                    for (ch, b) in bufs.iter().enumerate() {
                        pair[ch] = Some(std::slice::from_raw_parts(b.as_ptr(), n));
                    }
                }
            }
        }
        rt.ins.push(pair);
    }
    rt.outs.clear();
    for ports in &rt.out_ports {
        let mut pair: BusOut<'static> = Default::default();
        for (ch, &p) in ports.iter().enumerate() {
            let buf = pws::pw_filter_get_dsp_buffer(p, n as u32) as *mut f32;
            if !buf.is_null() {
                pair[ch] = Some(std::slice::from_raw_parts_mut(buf, n));
            }
        }
        rt.outs.push(pair);
    }
    rt.ext.clear();
    for (ports, ret) in rt.ext_ports.iter().zip(rt.ret_buf.iter_mut()) {
        let mut io = ExtIo::default();
        if let Some((send, ring)) = ports {
            for c in 0..2 {
                let buf = pws::pw_filter_get_dsp_buffer(send[c], n as u32) as *mut f32;
                if !buf.is_null() {
                    io.send[c] = Some(std::slice::from_raw_parts_mut(buf, n));
                }
            }
            // Nothing (yet) in the ring: the insert passes its input on.
            if n <= MAX_CYCLE {
                let [l, r] = ret;
                if ring.pop(&mut [&mut l[..n], &mut r[..n]]) {
                    // The scratch outlives the cycle; the 'static is erased below.
                    io.ret = [
                        Some(std::slice::from_raw_parts(l.as_ptr(), n)),
                        Some(std::slice::from_raw_parts(r.as_ptr(), n)),
                    ];
                }
            }
        }
        rt.ext.push(io);
    }

    // Timing for the diagnostic log: Instant::now is clock_gettime(MONOTONIC)
    // via vDSO – no syscall, no allocation.
    let start = rt.epoch.elapsed();
    rt.core.process_ext(rate, n, &rt.ins, &mut rt.outs, &mut rt.ext);
    rt.ins.clear();
    rt.outs.clear();
    rt.ext.clear();
    let elapsed = rt.epoch.elapsed().saturating_sub(start).as_nanos() as u64;

    let gap = rt.next_position != 0 && clock.position != rt.next_position;
    rt.next_position = clock.position + n as u64;
    let budget_ns = n as u64 * 1_000_000_000 / rate.max(1) as u64;
    rt.core.controls().stats.record(elapsed, budget_ns, gap, clock.id, n as u32);
}

/// One `SPA_PARAM_Latency` of a port (max values, the fields `spa_latency_parse` reads).
///
/// Measured on the user's system (diag log 2026-12-02): the latency of the
/// device a bus plays into arrives on our `bus.*` output ports in direction
/// INPUT (A1 → ALSA sink: `Input:q1.0`), B buses (virtual sources) report 0.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct LatencyInfo {
    pub direction: u32,
    pub max_quantum: f32,
    pub max_rate: u32,
    pub max_ns: u64,
}

/// Parse a `SPA_TYPE_OBJECT_ParamLatency` pod.
pub fn parse_latency_pod(pod: &libspa::pod::Pod) -> Option<LatencyInfo> {
    use libspa::pod::deserialize::PodDeserializer;
    use libspa::pod::Value;
    let (_, value) = PodDeserializer::deserialize_any_from(pod.as_bytes()).ok()?;
    let Value::Object(obj) = value else { return None };
    latency_from_props(obj.properties.iter().map(|p| (p.key, &p.value)))
}

pub fn latency_from_props<'a>(props: impl Iterator<Item = (u32, &'a libspa::pod::Value)>) -> Option<LatencyInfo> {
    use libspa::pod::Value;
    let mut info = LatencyInfo::default();
    let mut has_dir = false;
    for (key, value) in props {
        match (key, value) {
            (spa::SPA_PARAM_LATENCY_direction, Value::Id(id)) => {
                info.direction = id.0;
                has_dir = true;
            }
            (spa::SPA_PARAM_LATENCY_maxQuantum, Value::Float(q)) => info.max_quantum = *q,
            (spa::SPA_PARAM_LATENCY_maxRate, Value::Int(r)) => info.max_rate = (*r).max(0) as u32,
            (spa::SPA_PARAM_LATENCY_maxNs, Value::Long(ns)) => info.max_ns = (*ns).max(0) as u64,
            _ => {}
        }
    }
    has_dir.then_some(info)
}

impl LatencyInfo {
    /// Latency in seconds for the graph's quantum and rate (PipeWire's
    /// convention: quantum × graph quantum + rate samples + ns).
    pub fn seconds(&self, graph_quantum: u32, graph_rate: u32) -> f64 {
        if graph_rate == 0 {
            return self.max_ns as f64 * 1e-9;
        }
        let r = graph_rate as f64;
        self.max_quantum as f64 * graph_quantum as f64 / r + self.max_rate as f64 / r + self.max_ns as f64 * 1e-9
    }
}

unsafe extern "C" fn on_state_changed(
    _data: *mut c_void,
    _old: pws::pw_filter_state,
    state: pws::pw_filter_state,
    error: *const std::os::raw::c_char,
) {
    let name = CStr::from_ptr(pws::pw_filter_state_as_string(state)).to_string_lossy();
    if error.is_null() {
        tracing::debug!("{ENGINE_NODE}: {name}");
    } else {
        tracing::error!("{ENGINE_NODE}: {name} ({})", CStr::from_ptr(error).to_string_lossy());
    }
}

unsafe fn add_port(filter: *mut pws::pw_filter, direction: spa::spa_direction, name: &str, channel: &str) -> *mut c_void {
    let props = properties! {
        "format.dsp" => "32 bit float mono audio",
        "port.name" => name,
        "audio.channel" => channel,
    };
    pws::pw_filter_add_port(
        filter,
        direction,
        pws::pw_filter_port_flags_PW_FILTER_PORT_FLAG_MAP_BUFFERS,
        0,
        props.into_raw(),
        ptr::null_mut(),
        0,
    )
}

/// The `lm.engine` node. Dropping it destroys the node (and its ports/links).
pub struct MixerNode {
    filter: *mut pws::pw_filter,
    /// `lm.return`, while a strip has an external insert.
    returns: Option<ReturnNode>,
    rt: *mut RtData,
    _hook: Box<spa::spa_hook>,
    _events: Box<pws::pw_filter_events>,
    _name: CString,
}

impl MixerNode {
    /// `strips` and `buses` in the same order as `controls.strips` and
    /// `controls.buses` (the engine keeps `app.buses` sorted: A before B).
    pub fn new(core: &CoreRc, strips: &[StripId], buses: &[BusId], controls: Arc<MixControls>) -> Result<Self, String> {
        assert_eq!(strips.len(), controls.strips.len());
        assert_eq!(buses.len(), controls.buses.len());
        let name = CString::new(ENGINE_NODE).expect("static name");
        let events = Box::new(pws::pw_filter_events {
            version: pws::PW_VERSION_FILTER_EVENTS,
            destroy: None,
            state_changed: Some(on_state_changed),
            io_changed: None,
            param_changed: None,
            add_buffer: None,
            remove_buffer: None,
            process: Some(on_process),
            drained: None,
            command: None,
        });
        // SAFETY: zeroed spa_hook is its documented initial state.
        let mut hook: Box<spa::spa_hook> = Box::new(unsafe { std::mem::zeroed() });
        let controls_ref = controls.clone();
        let rt = Box::into_raw(Box::new(RtData {
            core: MixCore::new(controls),
            in_ports: Vec::with_capacity(strips.len()),
            out_ports: Vec::with_capacity(BUSES),
            ext_ports: Vec::with_capacity(strips.len()),
            in_rings: Vec::with_capacity(strips.len()),
            ret_buf: controls_ref
                .strips
                .iter()
                .map(|c| if c.external { [vec![0.0; MAX_CYCLE], vec![0.0; MAX_CYCLE]] } else { [Vec::new(), Vec::new()] })
                .collect(),
            ext: Vec::with_capacity(strips.len()),
            ins: Vec::with_capacity(strips.len()),
            outs: Vec::with_capacity(BUSES),
            next_position: 0,
            epoch: std::time::Instant::now(),
        }));

        // SAFETY: plain FFI against a live core; `rt`, `hook`, `events` outlive
        // the filter (freed in Drop after pw_filter_destroy).
        unsafe {
            let props = properties! {
                "node.name" => ENGINE_NODE,
                "node.description" => "JAMMeeter Engine",
                "media.type" => "Audio",
                "media.category" => "Filter",
                "media.role" => "DSP",
                "node.autoconnect" => "false",
                "node.always-process" => "true",
                "state.restore-props" => "false",
            };
            let filter = pws::pw_filter_new(core.as_raw_ptr(), name.as_ptr(), props.into_raw());
            if filter.is_null() {
                drop(Box::from_raw(rt));
                return Err("pw_filter_new failed".into());
            }
            pws::pw_filter_add_listener(filter, hook.as_mut(), events.as_ref(), rt.cast());

            // Ports are added before connect, so the RT side never sees the
            // port vectors change.
            let ports = |dir, prefix: &str, layout: lm_protocol::ChannelLayout| -> Vec<*mut c_void> {
                layout
                    .positions()
                    .iter()
                    .map(|c| add_port(filter, dir, &format!("{prefix}{}", c.spa_name()), c.spa_name()))
                    .collect()
            };
            // Ports on lm.return: (prefix, channel names, ring).
            let mut returns: Vec<(String, Vec<&'static str>, Arc<ReturnRing>)> = Vec::new();
            for (id, ctl) in strips.iter().zip(&controls_ref.strips) {
                if ctl.returned {
                    let names: Vec<&'static str> = ctl.layout.positions().iter().map(|c| c.spa_name()).collect();
                    let ring = Arc::new(ReturnRing::new(names.len()));
                    (*rt).in_rings.push(Some((ring.clone(), names.iter().map(|_| vec![0.0; MAX_CYCLE]).collect())));
                    returns.push((strip_port_prefix(*id), names, ring));
                    (*rt).in_ports.push(Vec::new());
                } else {
                    (*rt).in_rings.push(None);
                    (*rt).in_ports.push(ports(spa::SPA_DIRECTION_INPUT, &strip_port_prefix(*id), ctl.layout));
                }
            }
            for (bus, ctl) in buses.iter().zip(&controls_ref.buses) {
                (*rt).out_ports.push(ports(spa::SPA_DIRECTION_OUTPUT, &bus_port_prefix(*bus), ctl.layout));
            }
            let mut ext_null = false;
            for (id, ctl) in strips.iter().zip(&controls_ref.strips) {
                let pair = ctl.external.then(|| {
                    let prefix = insert_send_prefix(*id);
                    let send = ["FL", "FR"].map(|c| add_port(filter, spa::SPA_DIRECTION_OUTPUT, &format!("{prefix}{c}"), c));
                    ext_null |= send.iter().any(|p| p.is_null());
                    let ring = Arc::new(ReturnRing::default());
                    returns.push((insert_return_prefix(*id), vec!["FL", "FR"], ring.clone()));
                    (send, ring)
                });
                (*rt).ext_ports.push(pair);
            }
            if ext_null || (*rt).in_ports.iter().chain(&(*rt).out_ports).flatten().any(|p| p.is_null()) {
                pws::pw_filter_destroy(filter);
                drop(Box::from_raw(rt));
                return Err("pw_filter_add_port failed".into());
            }

            let rc = pws::pw_filter_connect(filter, pws::pw_filter_flags_PW_FILTER_FLAG_RT_PROCESS, ptr::null_mut(), 0);
            if rc < 0 {
                pws::pw_filter_destroy(filter);
                drop(Box::from_raw(rt));
                return Err(format!("pw_filter_connect failed: {rc}"));
            }
            let returns = if returns.is_empty() {
                None
            } else {
                match ReturnNode::new(core, returns) {
                    Ok(r) => Some(r),
                    Err(e) => {
                        pws::pw_filter_destroy(filter);
                        drop(Box::from_raw(rt));
                        return Err(format!("{RETURN_NODE}: {e}"));
                    }
                }
            };
            Ok(Self {
                filter,
                returns,
                rt,
                _hook: hook,
                _events: events,
                _name: name,
            })
        }
    }
}

impl Drop for MixerNode {
    fn drop(&mut self) {
        self.returns = None;
        // SAFETY: destroy first (stops the RT callback), then free its data.
        unsafe {
            pws::pw_filter_destroy(self.filter);
            drop(Box::from_raw(self.rt));
        }
    }
}

/// The node `lm.return` ([`RETURN_NODE`]): one group of inputs per
/// external insert return or program-fed strip; each cycle goes into the
/// group's [`ReturnRing`].
struct ReturnNode {
    filter: *mut pws::pw_filter,
    rt: *mut ReturnRt,
    _hook: Box<spa::spa_hook>,
    _events: Box<pws::pw_filter_events>,
    _name: CString,
}

struct ReturnRt {
    ports: Vec<(Vec<*mut c_void>, Arc<ReturnRing>)>,
}

/// Input of an unlinked return port with linked siblings.
static SILENCE: [f32; MAX_CYCLE] = [0.0; MAX_CYCLE];

unsafe extern "C" fn return_process(data: *mut c_void, position: *mut spa::spa_io_position) {
    if data.is_null() || position.is_null() {
        return;
    }
    let rt = &*(data as *const ReturnRt);
    let n = (*position).clock.duration as usize;
    if n > MAX_CYCLE {
        return;
    }
    for (ports, ring) in &rt.ports {
        let mut chans: [&[f32]; MAX_CHANNELS] = [&[]; MAX_CHANNELS];
        let mut any = false;
        for (c, &p) in ports.iter().enumerate().take(MAX_CHANNELS) {
            let buf = pws::pw_filter_get_dsp_buffer(p, n as u32) as *const f32;
            chans[c] = if buf.is_null() {
                &SILENCE[..n]
            } else {
                any = true;
                std::slice::from_raw_parts(buf, n)
            };
        }
        // Nothing linked: nothing goes in (an insert then passes its input on).
        if any {
            ring.push(&chans[..ports.len().min(MAX_CHANNELS)]);
        }
    }
}

impl ReturnNode {
    /// `groups`: (port-name prefix, channel names, ring).
    fn new(core: &CoreRc, groups: Vec<(String, Vec<&'static str>, Arc<ReturnRing>)>) -> Result<Self, String> {
        let name = CString::new(RETURN_NODE).expect("static name");
        let events = Box::new(pws::pw_filter_events {
            version: pws::PW_VERSION_FILTER_EVENTS,
            destroy: None,
            state_changed: None,
            io_changed: None,
            param_changed: None,
            add_buffer: None,
            remove_buffer: None,
            process: Some(return_process),
            drained: None,
            command: None,
        });
        // SAFETY: as in MixerNode::new.
        let mut hook: Box<spa::spa_hook> = Box::new(unsafe { std::mem::zeroed() });
        let rt = Box::into_raw(Box::new(ReturnRt { ports: Vec::with_capacity(groups.len()) }));
        unsafe {
            let props = properties! {
                "node.name" => RETURN_NODE,
                "node.description" => "JAMMeeter Insert Return",
                "media.type" => "Audio",
                "media.category" => "Filter",
                "media.role" => "DSP",
                "node.autoconnect" => "false",
                "state.restore-props" => "false",
            };
            let filter = pws::pw_filter_new(core.as_raw_ptr(), name.as_ptr(), props.into_raw());
            if filter.is_null() {
                drop(Box::from_raw(rt));
                return Err("pw_filter_new failed".into());
            }
            pws::pw_filter_add_listener(filter, hook.as_mut(), events.as_ref(), rt.cast());
            for (prefix, names, ring) in groups {
                let ports: Vec<*mut c_void> =
                    names.iter().map(|c| add_port(filter, spa::SPA_DIRECTION_INPUT, &format!("{prefix}{c}"), c)).collect();
                if ports.iter().any(|p| p.is_null()) {
                    pws::pw_filter_destroy(filter);
                    drop(Box::from_raw(rt));
                    return Err("pw_filter_add_port failed".into());
                }
                (*rt).ports.push((ports, ring));
            }
            let rc = pws::pw_filter_connect(filter, pws::pw_filter_flags_PW_FILTER_FLAG_RT_PROCESS, ptr::null_mut(), 0);
            if rc < 0 {
                pws::pw_filter_destroy(filter);
                drop(Box::from_raw(rt));
                return Err(format!("pw_filter_connect failed: {rc}"));
            }
            Ok(Self { filter, rt, _hook: hook, _events: events, _name: name })
        }
    }
}

impl Drop for ReturnNode {
    fn drop(&mut self) {
        // SAFETY: as in MixerNode's Drop.
        unsafe {
            pws::pw_filter_destroy(self.filter);
            drop(Box::from_raw(self.rt));
        }
    }
}

/// A stand-in for an external plugin host in the audio tests
/// (docs/PlanSendReturn.md): one node `name` (`Audio/Duplex`) with inputs
/// `in_FL/in_FR` and outputs `out_FL/out_FR`, playing its input back × `gain`
/// in the same cycle, like a JACK client running a gain plugin.
pub struct TestHost {
    filter: *mut pws::pw_filter,
    rt: *mut TestHostRt,
    _hook: Box<spa::spa_hook>,
    _events: Box<pws::pw_filter_events>,
    _name: CString,
}

struct TestHostRt {
    ins: [*mut c_void; 2],
    outs: [*mut c_void; 2],
    gain: f32,
}

unsafe extern "C" fn test_host_process(data: *mut c_void, position: *mut spa::spa_io_position) {
    if data.is_null() || position.is_null() {
        return;
    }
    let rt = &*(data as *const TestHostRt);
    let n = (*position).clock.duration as u32;
    for c in 0..2 {
        let out = pws::pw_filter_get_dsp_buffer(rt.outs[c], n) as *mut f32;
        if out.is_null() {
            continue;
        }
        let out = std::slice::from_raw_parts_mut(out, n as usize);
        let inp = pws::pw_filter_get_dsp_buffer(rt.ins[c], n) as *const f32;
        if inp.is_null() {
            out.fill(0.0);
        } else {
            for (o, i) in out.iter_mut().zip(std::slice::from_raw_parts(inp, n as usize)) {
                *o = i * rt.gain;
            }
        }
    }
}

impl TestHost {
    pub fn new(core: &CoreRc, name: &str, gain: f32) -> Result<Self, String> {
        let cname = CString::new(name).map_err(|e| e.to_string())?;
        let events = Box::new(pws::pw_filter_events {
            version: pws::PW_VERSION_FILTER_EVENTS,
            destroy: None,
            state_changed: None,
            io_changed: None,
            param_changed: None,
            add_buffer: None,
            remove_buffer: None,
            process: Some(test_host_process),
            drained: None,
            command: None,
        });
        // SAFETY: as in MixerNode::new.
        let mut hook: Box<spa::spa_hook> = Box::new(unsafe { std::mem::zeroed() });
        let rt = Box::into_raw(Box::new(TestHostRt { ins: [ptr::null_mut(); 2], outs: [ptr::null_mut(); 2], gain }));
        unsafe {
            let props = properties! {
                "node.name" => name,
                "node.description" => name,
                "media.type" => "Audio",
                "media.class" => "Audio/Duplex",
                "node.autoconnect" => "false",
                "node.always-process" => "true",
            };
            let filter = pws::pw_filter_new(core.as_raw_ptr(), cname.as_ptr(), props.into_raw());
            if filter.is_null() {
                drop(Box::from_raw(rt));
                return Err("pw_filter_new failed".into());
            }
            pws::pw_filter_add_listener(filter, hook.as_mut(), events.as_ref(), rt.cast());
            for (c, ch) in ["FL", "FR"].iter().enumerate() {
                (*rt).ins[c] = add_port(filter, spa::SPA_DIRECTION_INPUT, &format!("in_{ch}"), ch);
                (*rt).outs[c] = add_port(filter, spa::SPA_DIRECTION_OUTPUT, &format!("out_{ch}"), ch);
            }
            let rc = pws::pw_filter_connect(filter, pws::pw_filter_flags_PW_FILTER_FLAG_RT_PROCESS, ptr::null_mut(), 0);
            if rc < 0 {
                pws::pw_filter_destroy(filter);
                drop(Box::from_raw(rt));
                return Err(format!("pw_filter_connect failed: {rc}"));
            }
            Ok(Self { filter, rt, _hook: hook, _events: events, _name: cname })
        }
    }
}

impl Drop for TestHost {
    fn drop(&mut self) {
        // SAFETY: as in MixerNode's Drop.
        unsafe {
            pws::pw_filter_destroy(self.filter);
            drop(Box::from_raw(self.rt));
        }
    }
}

/// Media class of a virtual device.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeviceClass {
    /// Apps play into it (virtual strip). Its `monitor_*` ports feed the engine.
    Sink,
    /// Apps record from it (B bus). The engine feeds `input_*`; apps read `capture_*`.
    Source,
}

/// Create a `support.null-audio-sink` adapter in our own client. Dropping the
/// returned proxy (or the process exiting) removes it — `object.linger=false`.
///
/// `configure_ports`: set `adapter.auto-port-config` (dsp mode, monitor ports)
/// so the ports appear without a session manager (Phase-0 finding: a virtual
/// source has no `capture_*` outputs otherwise). Pass `false` when
/// WirePlumber runs: it configures the ports itself, and doing both races its
/// session-item activation (BUG-016).
pub fn virtual_device(
    core: &CoreRc,
    name: &str,
    description: &str,
    class: DeviceClass,
    configure_ports: bool,
    layout: lm_protocol::ChannelLayout,
) -> Result<Node, pipewire::Error> {
    let media_class = match class {
        DeviceClass::Sink => "Audio/Sink",
        DeviceClass::Source => "Audio/Source/Virtual",
    };
    let mut props = properties! {
        "factory.name" => "support.null-audio-sink",
        "node.name" => name,
        "node.description" => description,
        "media.class" => media_class,
        "node.virtual" => "true",
        "object.linger" => "false",
        "state.restore-props" => "false",
    };
    let names: Vec<&str> = layout.positions().iter().map(|c| c.spa_name()).collect();
    props.insert("audio.position", format!("[ {} ]", names.join(" ")));
    if configure_ports {
        // PipeWire ≥ 1.4 applies `position = preserve` only to a fully fixed
        // follower format; with format/rate left open the adapter silently
        // stays in convert mode with a single `playback_1` port and no monitor.
        // 48 kHz is PipeWire's default clock; a graph at another rate is
        // resampled by the adapter. Only this no-session-manager path is affected.
        props.insert("audio.format", "F32P");
        props.insert("audio.rate", "48000");
        // The channel count must be fixed as well, or the adapter falls back
        // to a single port (Phase 0 of docs/PlanMehrkanal.md).
        props.insert("audio.channels", layout.channels().to_string());
        props.insert(
            "adapter.auto-port-config",
            "{ mode = dsp monitor = true control = false position = preserve }",
        );
    }
    core.create_object::<Node>("adapter", &props)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn latency_pod_is_parsed() {
        use libspa::pod::serialize::PodSerializer;
        use libspa::pod::{Object, Property, PropertyFlags, Value};
        use libspa::utils::Id;
        let prop = |key, value| Property { key, flags: PropertyFlags::empty(), value };
        let obj = Value::Object(Object {
            type_: spa::SPA_TYPE_OBJECT_ParamLatency,
            id: spa::SPA_PARAM_Latency,
            properties: vec![
                prop(spa::SPA_PARAM_LATENCY_direction, Value::Id(Id(spa::SPA_DIRECTION_INPUT))),
                prop(spa::SPA_PARAM_LATENCY_minQuantum, Value::Float(1.0)),
                prop(spa::SPA_PARAM_LATENCY_maxQuantum, Value::Float(1.0)),
                prop(spa::SPA_PARAM_LATENCY_minRate, Value::Int(0)),
                prop(spa::SPA_PARAM_LATENCY_maxRate, Value::Int(480)),
                prop(spa::SPA_PARAM_LATENCY_minNs, Value::Long(0)),
                prop(spa::SPA_PARAM_LATENCY_maxNs, Value::Long(250_000_000)),
            ],
        });
        let bytes = PodSerializer::serialize(std::io::Cursor::new(Vec::new()), &obj).unwrap().0.into_inner();
        let pod = libspa::pod::Pod::from_bytes(&bytes).unwrap();
        let info = parse_latency_pod(pod).unwrap();
        assert_eq!(info.direction, spa::SPA_DIRECTION_INPUT);
        // 1 quantum of 1024 + 480 samples at 48 kHz + 250 ms = 21.33 + 10 + 250.
        assert!((info.seconds(1024, 48_000) * 1000.0 - 281.33).abs() < 0.01, "{info:?}");
    }

    #[test]
    fn port_prefixes_are_stable_and_dot_terminated() {
        assert_eq!(strip_port_prefix(3), "strip.3.");
        assert_eq!(bus_port_prefix(BusId::A1), "bus.a1.");
        assert_eq!(bus_port_prefix(BusId::B2), "bus.b2.");
        let a3 = BusId::new(lm_protocol::BusKind::A, 3);
        assert_eq!(bus_port_prefix(a3), "bus.a3.");
    }
}
