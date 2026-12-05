//! PipeWire side of MIDI control: the node `lm.midi` with one MIDI input
//! port per connected controller port ([`MidiInputNode`]), and a MIDI
//! source that looks like a device, for the audio tests and the headless
//! example ([`MidiSourceNode`]).
//!
//! Both are `pw_filter`s without `RT_PROCESS`: PipeWire then calls `process`
//! on the main loop, i.e. the engine thread. Ports can be added and removed
//! while it runs, and the events land in a plain queue the 30 Hz tick
//! drains (docs/PlanMidiLearn.md: up to 33 ms, enough for faders). The same
//! FFI style as `mixer/node.rs` (pipewire-rs 0.10 has no safe filter).
//!
//! Each port receives a `SPA_TYPE_Sequence` pod of control events.
//! [`parse_sequence`] and [`build_sequence`] read and write it in safe Rust.

use std::collections::VecDeque;
use std::ffi::{c_void, CStr, CString};
use std::ptr;

use libspa::sys as spa;
use pipewire::core::CoreRc;
use pipewire::properties::properties;
use pipewire::sys as pws;

use super::parse::{decode_ump, MidiEvent, Parser};

/// Node name of the MIDI input (`pw-dump` must show none after exit).
pub const MIDI_NODE: &str = "lm.midi";

/// Port name of input `n` on [`MIDI_NODE`]; [`input_port_prefix`] selects it.
pub fn input_port_name(n: usize) -> String {
    format!("in.{n}.midi")
}

/// Port-name prefix of input `n` (the trailing dot keeps `in.1.` from
/// matching `in.10.`).
pub fn input_port_prefix(n: usize) -> String {
    format!("in.{n}.")
}

/// Control types inside a sequence (`spa/control/control.h`). UMP has no
/// constant in PipeWire 1.0's headers, which the noble build uses.
const CONTROL_MIDI: u32 = spa::SPA_CONTROL_Midi;
const CONTROL_UMP: u32 = 4;

/// Most events kept between two ticks; beyond that the oldest are dropped.
const QUEUE_MAX: usize = 4096;

fn pad8(n: usize) -> usize {
    (n + 7) & !7
}

fn u32_at(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_ne_bytes(b.get(at..at + 4)?.try_into().ok()?))
}

/// The control events of a sequence pod: (type, value bytes). Malformed or
/// truncated data ends the list instead of reading past the buffer.
pub fn parse_sequence(buf: &[u8]) -> Vec<(u32, &[u8])> {
    let mut out = Vec::new();
    let (Some(size), Some(ty)) = (u32_at(buf, 0), u32_at(buf, 4)) else { return out };
    if ty != spa::SPA_TYPE_Sequence {
        return out;
    }
    let end = (8 + size as usize).min(buf.len());
    let mut at = 16; // pod header + sequence body (unit, pad)
    while at + 16 <= end {
        let (Some(ctype), Some(vsize)) = (u32_at(buf, at + 4), u32_at(buf, at + 8)) else { break };
        let body = at + 16;
        let Some(value) = buf.get(body..body + vsize as usize) else { break };
        if body + vsize as usize > end {
            break;
        }
        out.push((ctype, value));
        at = body + pad8(vsize as usize);
    }
    out
}

/// A sequence pod with one control event per message, all at `offset` 0
/// (sample offset in the cycle) and of the given control type.
pub fn build_sequence(ctype: u32, messages: &[&[u8]]) -> Vec<u8> {
    let mut b = Vec::with_capacity(16 + messages.len() * 24);
    b.extend_from_slice(&0u32.to_ne_bytes()); // size, filled in below
    b.extend_from_slice(&spa::SPA_TYPE_Sequence.to_ne_bytes());
    b.extend_from_slice(&[0; 8]); // unit, pad
    for m in messages {
        b.extend_from_slice(&0u32.to_ne_bytes()); // offset
        b.extend_from_slice(&ctype.to_ne_bytes());
        b.extend_from_slice(&(m.len() as u32).to_ne_bytes());
        b.extend_from_slice(&spa::SPA_TYPE_Bytes.to_ne_bytes());
        b.extend_from_slice(m);
        b.resize(pad8(b.len()), 0);
    }
    let size = (b.len() - 8) as u32;
    b[..4].copy_from_slice(&size.to_ne_bytes());
    b
}

/// Events of one sequence, as the controller sent them.
fn sequence_events(buf: &[u8], parser: &mut Parser, mut out: impl FnMut(MidiEvent)) {
    for (ctype, value) in parse_sequence(buf) {
        match ctype {
            CONTROL_MIDI => parser.feed(value, &mut out),
            CONTROL_UMP => {
                let words: Vec<u32> = value.as_chunks::<4>().0.iter().map(|w| u32::from_ne_bytes(*w)).collect();
                decode_ump(&words).into_iter().for_each(&mut out);
            }
            _ => {}
        }
    }
}

/// The valid bytes of a dequeued buffer's first data block.
///
/// # Safety
/// `b` must be a buffer just dequeued from a port with `MAP_BUFFERS`.
unsafe fn buffer_bytes<'a>(b: *mut pws::pw_buffer) -> Option<&'a [u8]> {
    let buf = (*b).buffer;
    if buf.is_null() || (*buf).n_datas == 0 {
        return None;
    }
    let d = &*(*buf).datas;
    if d.data.is_null() || d.chunk.is_null() {
        return None;
    }
    let chunk = &*d.chunk;
    let (offset, size) = (chunk.offset as usize, chunk.size as usize);
    if offset.checked_add(size)? > d.maxsize as usize {
        return None;
    }
    Some(std::slice::from_raw_parts((d.data as *const u8).add(offset), size))
}

struct Input {
    port: *mut c_void,
    device: String,
    parser: Parser,
}

/// What `process` touches. Only the engine thread uses it (no RT_PROCESS).
#[derive(Default)]
struct InputData {
    inputs: Vec<Input>,
    queue: VecDeque<(String, MidiEvent)>,
}

unsafe extern "C" fn on_input_process(data: *mut c_void, _position: *mut spa::spa_io_position) {
    if data.is_null() {
        return;
    }
    let d = &mut *(data as *mut InputData);
    let InputData { inputs, queue } = d;
    for input in inputs.iter_mut() {
        let b = pws::pw_filter_dequeue_buffer(input.port);
        if b.is_null() {
            continue;
        }
        if let Some(bytes) = buffer_bytes(b) {
            let device = &input.device;
            sequence_events(bytes, &mut input.parser, |ev| {
                if queue.len() == QUEUE_MAX {
                    queue.pop_front();
                }
                queue.push_back((device.clone(), ev));
            });
        }
        pws::pw_filter_queue_buffer(input.port, b);
    }
}

unsafe extern "C" fn on_state_changed(
    data: *mut c_void,
    _old: pws::pw_filter_state,
    state: pws::pw_filter_state,
    error: *const std::os::raw::c_char,
) {
    let _ = data;
    let name = CStr::from_ptr(pws::pw_filter_state_as_string(state)).to_string_lossy();
    if error.is_null() {
        tracing::debug!("MIDI filter: {name}");
    } else {
        tracing::warn!("MIDI filter: {name} ({})", CStr::from_ptr(error).to_string_lossy());
    }
}

unsafe fn add_midi_port(filter: *mut pws::pw_filter, direction: spa::spa_direction, name: &str, alias: &str) -> *mut c_void {
    let props = properties! {
        "format.dsp" => "8 bit raw midi",
        "port.name" => name,
        "port.alias" => alias,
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

/// A connected `pw_filter` with its listener; destroyed on drop, before the
/// data its callbacks use.
struct Filter<T> {
    filter: *mut pws::pw_filter,
    data: *mut T,
    _hook: Box<spa::spa_hook>,
    _events: Box<pws::pw_filter_events>,
    _name: CString,
}

impl<T> Filter<T> {
    fn new(
        core: &CoreRc,
        name: &str,
        props: pipewire::properties::PropertiesBox,
        data: T,
        process: unsafe extern "C" fn(*mut c_void, *mut spa::spa_io_position),
        ports: impl FnOnce(*mut pws::pw_filter, &mut T) -> bool,
    ) -> Result<Self, String> {
        let cname = CString::new(name).map_err(|e| e.to_string())?;
        let events = Box::new(pws::pw_filter_events {
            version: pws::PW_VERSION_FILTER_EVENTS,
            destroy: None,
            state_changed: Some(on_state_changed),
            io_changed: None,
            param_changed: None,
            add_buffer: None,
            remove_buffer: None,
            process: Some(process),
            drained: None,
            command: None,
        });
        // SAFETY: a zeroed spa_hook is its documented initial state.
        let mut hook: Box<spa::spa_hook> = Box::new(unsafe { std::mem::zeroed() });
        let data = Box::into_raw(Box::new(data));
        // SAFETY: plain FFI against a live core; `data`, `hook` and `events`
        // outlive the filter (freed in Drop after pw_filter_destroy).
        unsafe {
            let filter = pws::pw_filter_new(core.as_raw_ptr(), cname.as_ptr(), props.into_raw());
            if filter.is_null() {
                drop(Box::from_raw(data));
                return Err("pw_filter_new failed".into());
            }
            pws::pw_filter_add_listener(filter, hook.as_mut(), events.as_ref(), data.cast());
            if !ports(filter, &mut *data) {
                pws::pw_filter_destroy(filter);
                drop(Box::from_raw(data));
                return Err("pw_filter_add_port failed".into());
            }
            let rc = pws::pw_filter_connect(filter, 0, ptr::null_mut(), 0);
            if rc < 0 {
                pws::pw_filter_destroy(filter);
                drop(Box::from_raw(data));
                return Err(format!("pw_filter_connect failed: {rc}"));
            }
            Ok(Self { filter, data, _hook: hook, _events: events, _name: cname })
        }
    }

    /// The callback data. Only on the engine thread, outside `process`
    /// (which runs on the same thread, so never at the same time).
    fn data(&mut self) -> &mut T {
        // SAFETY: see above; the box lives until Drop.
        unsafe { &mut *self.data }
    }
}

impl<T> Drop for Filter<T> {
    fn drop(&mut self) {
        // SAFETY: destroy first (no more callbacks), then free their data.
        unsafe {
            pws::pw_filter_destroy(self.filter);
            drop(Box::from_raw(self.data));
        }
    }
}

/// `lm.midi`: one input port per controller port, each tagged with its
/// device name. Dropping it removes the node and its links.
pub struct MidiInputNode {
    filter: Filter<InputData>,
}

impl MidiInputNode {
    pub fn new(core: &CoreRc) -> Result<Self, String> {
        let props = properties! {
            "node.name" => MIDI_NODE,
            "node.description" => "JAMMeeter MIDI",
            "media.type" => "Midi",
            "media.category" => "Capture",
            "media.class" => "Midi/Sink",
            "node.autoconnect" => "false",
            "node.always-process" => "true",
            "state.restore-props" => "false",
        };
        let filter = Filter::new(core, MIDI_NODE, props, InputData::default(), on_input_process, |_, _| true)?;
        Ok(Self { filter })
    }

    /// Device names of the current input ports, in port order (input `n`
    /// is [`input_port_name`]`(n)`).
    pub fn devices(&mut self) -> Vec<String> {
        self.filter.data().inputs.iter().map(|i| i.device.clone()).collect()
    }

    /// Makes the input ports match `devices` (one per controller port).
    /// Ports are kept by position: an unchanged list touches nothing; when
    /// it changes, all ports are recreated so names and devices line up.
    pub fn set_devices(&mut self, devices: &[String]) -> Result<(), String> {
        if self.devices() == devices {
            return Ok(());
        }
        let raw = self.filter.filter;
        let data = self.filter.data();
        for input in data.inputs.drain(..) {
            // SAFETY: a port of this filter, removed once.
            unsafe { pws::pw_filter_remove_port(input.port) };
        }
        for (n, device) in devices.iter().enumerate() {
            // SAFETY: live filter; the port lives until removed above or the
            // filter is destroyed.
            let port = unsafe { add_midi_port(raw, spa::SPA_DIRECTION_INPUT, &input_port_name(n), device) };
            if port.is_null() {
                return Err(format!("MIDI input for {device} could not be created"));
            }
            data.inputs.push(Input { port, device: device.clone(), parser: Parser::default() });
        }
        Ok(())
    }

    /// Everything received since the last call: (device, event).
    pub fn take_events(&mut self) -> Vec<(String, MidiEvent)> {
        self.filter.data().queue.drain(..).collect()
    }
}

/// What the source's `process` touches.
struct SourceData {
    port: *mut c_void,
    pending: VecDeque<Vec<u8>>,
}

unsafe extern "C" fn on_source_process(data: *mut c_void, _position: *mut spa::spa_io_position) {
    if data.is_null() {
        return;
    }
    let d = &mut *(data as *mut SourceData);
    let b = pws::pw_filter_dequeue_buffer(d.port);
    if b.is_null() {
        return;
    }
    let messages: Vec<Vec<u8>> = d.pending.drain(..).collect();
    let refs: Vec<&[u8]> = messages.iter().map(Vec::as_slice).collect();
    let seq = build_sequence(CONTROL_MIDI, &refs);
    let buf = (*b).buffer;
    if !buf.is_null() && (*buf).n_datas > 0 {
        let sd = &mut *(*buf).datas;
        if !sd.data.is_null() && !sd.chunk.is_null() && seq.len() <= sd.maxsize as usize {
            ptr::copy_nonoverlapping(seq.as_ptr(), sd.data as *mut u8, seq.len());
            (*sd.chunk).offset = 0;
            (*sd.chunk).size = seq.len() as u32;
            (*sd.chunk).stride = 1;
        } else if !sd.chunk.is_null() {
            (*sd.chunk).size = 0;
        }
    }
    pws::pw_filter_queue_buffer(d.port, b);
}

/// A MIDI source that looks like a controller behind WirePlumber's ALSA
/// bridge (`media.class` `Midi/Bridge`, port "<name> (capture)"), for the
/// audio tests and `make graph`. [`send`](Self::send) queues raw MIDI bytes
/// for the next cycle.
pub struct MidiSourceNode {
    filter: Filter<SourceData>,
}

impl MidiSourceNode {
    /// `node_name` must not start with `lm.` (our own nodes are never
    /// listened to); the device shows up as `device`.
    pub fn new(core: &CoreRc, node_name: &str, device: &str) -> Result<Self, String> {
        let props = properties! {
            "node.name" => node_name,
            "node.description" => node_name,
            "media.type" => "Midi",
            "media.category" => "Playback",
            "media.class" => "Midi/Bridge",
            "node.autoconnect" => "false",
            "node.always-process" => "true",
        };
        let port_name = format!("{device} (capture)");
        let filter = Filter::new(
            core,
            node_name,
            props,
            SourceData { port: ptr::null_mut(), pending: VecDeque::new() },
            on_source_process,
            |raw, data| {
                // SAFETY: live filter before connect.
                data.port = unsafe { add_midi_port(raw, spa::SPA_DIRECTION_OUTPUT, &port_name, &port_name) };
                !data.port.is_null()
            },
        )?;
        Ok(Self { filter })
    }

    /// Queues one raw MIDI message (e.g. `[0xb0, 7, 100]`).
    pub fn send(&mut self, message: &[u8]) {
        self.filter.data().pending.push_back(message.to_vec());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sequences_round_trip() {
        let seq = build_sequence(CONTROL_MIDI, &[&[0xb0, 7, 100], &[0x90, 36, 64, 0x80, 36, 0]]);
        assert_eq!(seq.len() % 8, 0);
        let events = parse_sequence(&seq);
        assert_eq!(events, [(CONTROL_MIDI, &[0xb0u8, 7, 100][..]), (CONTROL_MIDI, &[0x90, 36, 64, 0x80, 36, 0][..])]);
        assert!(parse_sequence(&build_sequence(CONTROL_MIDI, &[])).is_empty());
    }

    #[test]
    fn broken_sequences_end_early() {
        let seq = build_sequence(CONTROL_MIDI, &[&[0xb0, 7, 100], &[0xb0, 8, 1]]);
        assert_eq!(parse_sequence(&seq[..seq.len() - 8]).len(), 1, "second event cut");
        assert!(parse_sequence(&seq[..10]).is_empty());
        let mut other = seq.clone();
        other[4..8].copy_from_slice(&spa::SPA_TYPE_Bytes.to_ne_bytes());
        assert!(parse_sequence(&other).is_empty(), "not a sequence");
        let mut huge = seq.clone();
        huge[24..28].copy_from_slice(&u32::MAX.to_ne_bytes()); // first value's size
        assert!(parse_sequence(&huge).is_empty());
    }

    #[test]
    fn midi_and_ump_events() {
        let mut parser = Parser::default();
        let mut got = Vec::new();
        sequence_events(&build_sequence(CONTROL_MIDI, &[&[0xb0, 7, 100]]), &mut parser, |e| got.push(e));
        let ump = 0x20b0_0710u32.to_ne_bytes();
        sequence_events(&build_sequence(CONTROL_UMP, &[&ump]), &mut parser, |e| got.push(e));
        sequence_events(&build_sequence(7, &[&[1, 2, 3]]), &mut parser, |e| got.push(e));
        assert_eq!(
            got,
            [
                MidiEvent::Cc { channel: 0, number: 7, value: 100 },
                MidiEvent::Cc { channel: 0, number: 7, value: 16 }
            ]
        );
    }
}
