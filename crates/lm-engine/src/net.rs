//! Network audio (VBAN, docs/PlanNetzwerkAudio.md).
//!
//! The settings and the commands that edit them (`apply`, pure), and the
//! PipeWire modules that do the work: `libpipewire-module-vban-send` per
//! ready sender, `libpipewire-module-vban-recv` per receiver, loaded into the
//! engine's own context (`LoadedModule`) only while network audio is on. They
//! die with the process, like every other `lm.*` node.
//!
//! Received streams: one catch-all `stream.rules` entry per receiver makes
//! every arriving stream an `Audio/Source` that nothing connects by itself.
//! No `node.name` (one rule per stream would create a second node for it:
//! all matching rules apply) and no `audio.position` (VBAN carries no
//! channel map; a wrong one turns the audio into noise). The module names the
//! node `vban_session.<stream>.<ip>.<sender port>` and describes it as
//! "<stream> from <ip>"; `vban_identity` reads the stable key from that.

use std::collections::BTreeMap;
use std::ffi::CString;
use std::ptr::NonNull;

use lm_protocol::{
    clean_vban_host, clean_vban_name, vban_hw_key, BusId, ChannelLayout, EngineCommand, NetworkConfig, VbanFormat, VbanReceiver,
    VbanSend, VBAN_LATENCY_MAX_MS, VBAN_LATENCY_MIN_MS,
};
use pipewire::context::ContextRc;
use lm_i18n::tr;

/// Node name prefix of our senders: `lm.vban.send.<id>`.
pub const SEND_PREFIX: &str = "lm.vban.send.";
/// Node name prefix `vban-recv` gives a received stream.
const RECV_PREFIX: &str = "vban_session.";
/// What the module writes between stream name and sender in the description.
const FROM: &str = " from ";
/// Sample rate on the wire (the VBAN default; the streams resample when the
/// graph runs at another rate).
pub const WIRE_RATE: u32 = 48_000;

pub fn send_node_name(id: u32) -> String {
    format!("{SEND_PREFIX}{id}")
}

/// The stable key (`vban:<stream>@<ip>`) of a node one of our receivers
/// created, or `None` for any other node. Ours are `Audio/Source`s (the
/// catch-all rule); a receiver someone else configured makes playback
/// streams (`is_foreign_vban`).
pub fn vban_identity(name: &str, description: &str, media_class: &str) -> Option<String> {
    if !name.starts_with(RECV_PREFIX) || media_class != "Audio/Source" {
        return None;
    }
    let (stream, ip) = description.rsplit_once(FROM)?;
    (!stream.is_empty() && !ip.is_empty()).then(|| vban_hw_key(stream, ip))
}

/// A stream received by a VBAN receiver that is not ours (left at the
/// module's default: a playback stream to the default output). Two
/// receivers on one port do not fail; the newer one silently gets all
/// packets (docs/PlanNetzwerkAudio.md, phase 0) — worth a hint.
pub fn is_foreign_vban(name: &str, media_class: &str) -> bool {
    name.starts_with(RECV_PREFIX) && media_class != "Audio/Source"
}

/// SPA-JSON string literal.
pub(crate) fn quote(s: &str) -> String {
    let mut q = String::with_capacity(s.len() + 2);
    q.push('"');
    for c in s.chars() {
        match c {
            '"' | '\\' => {
                q.push('\\');
                q.push(c);
            }
            c if c.is_control() => {}
            c => q.push(c),
        }
    }
    q.push('"');
    q
}

fn wire_format(f: VbanFormat) -> &'static str {
    match f {
        VbanFormat::S16 => "S16LE",
        VbanFormat::S24 => "S24LE",
        VbanFormat::F32 => "F32LE",
    }
}

/// `vban-send` args for a sender on a bus of `layout`.
pub fn send_args(send: &VbanSend, layout: ChannelLayout) -> String {
    let positions: Vec<&str> = layout.positions().iter().map(|c| c.spa_name()).collect();
    format!(
        "{{ destination.ip = {ip} destination.port = {port} sess.name = {name} \
         audio.format = {fmt} audio.rate = {WIRE_RATE} audio.channels = {n} audio.position = [ {pos} ] \
         stream.props = {{ node.name = {node} node.description = {desc} media.class = \"Audio/Sink\" \
         node.autoconnect = false node.dont-reconnect = true state.restore-props = false }} }}",
        ip = quote(&send.host),
        port = send.port,
        name = quote(&send.stream_name),
        fmt = wire_format(send.format),
        n = positions.len(),
        pos = positions.join(" "),
        node = quote(&send_node_name(send.id)),
        desc = quote(&format!("{} VBAN {} → {}", crate::engine::DEVICE_PREFIX, send.stream_name, send.host)),
    )
}

/// `vban-recv` args for a receiver: every address, one catch-all rule.
pub fn recv_args(r: &VbanReceiver) -> String {
    format!(
        "{{ source.ip = \"0.0.0.0\" source.port = {port} sess.latency.msec = {lat} \
         stream.rules = [ {{ matches = [ {{ sess.name = \"~.*\" }} ] \
         actions = {{ create-stream = {{ media.class = \"Audio/Source\" node.autoconnect = false \
         state.restore-props = false }} }} }} ] }}",
        port = r.port,
        lat = r.latency_ms,
    )
}

/// One module the settings call for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModuleSpec {
    /// "send:<id>" / "recv:<id>".
    pub key: String,
    pub module: &'static str,
    pub args: String,
}

pub const SEND_MODULE: &str = "libpipewire-module-vban-send";

fn module_label(module: &str) -> &'static str {
    if module == SEND_MODULE { "Sender" } else { "Empfänger" }
}

/// "send:3" → "3": the entry's stable id.
fn key_number(key: &str) -> &str {
    key.split_once(':').map_or(key, |(_, n)| n)
}
pub const RECV_MODULE: &str = "libpipewire-module-vban-recv";

/// Every module to load: nothing while the main switch is off; senders that
/// are switched on, complete (`is_ready`) and on an existing bus (with that
/// bus's layout); receivers that are switched on.
pub fn wanted_modules(enabled: bool, net: &NetworkConfig, buses: &[(BusId, ChannelLayout)]) -> Vec<ModuleSpec> {
    if !enabled {
        return Vec::new();
    }
    let mut v = Vec::new();
    for s in net.sends.iter().filter(|s| s.enabled && s.is_ready()) {
        let Some((_, layout)) = buses.iter().find(|(b, _)| *b == s.bus) else { continue };
        v.push(ModuleSpec { key: format!("send:{}", s.id), module: SEND_MODULE, args: send_args(s, *layout) });
    }
    // Receivers with `format_guard` run through `net_guard` (one module per
    // stream, `Guards::module_specs`).
    for r in net.receivers.iter().filter(|r| r.enabled && !r.format_guard) {
        v.push(ModuleSpec { key: format!("recv:{}", r.id), module: RECV_MODULE, args: recv_args(r) });
    }
    v
}

/// An in-process PipeWire module: dropping it unloads the module and removes
/// every node it created. Holds a clone of the context, so it can never
/// outlive it.
pub struct LoadedModule {
    ptr: NonNull<pipewire::sys::pw_impl_module>,
    _context: ContextRc,
}

impl LoadedModule {
    pub fn load(context: &ContextRc, name: &str, args: &str) -> Result<Self, String> {
        let cname = CString::new(name).map_err(|e| e.to_string())?;
        let cargs = CString::new(args).map_err(|e| e.to_string())?;
        // SAFETY: the context pointer is valid while the ContextRc lives,
        // and we keep a clone of it for as long as the module exists.
        let ptr = unsafe {
            pipewire::sys::pw_context_load_module(context.as_raw_ptr(), cname.as_ptr(), cargs.as_ptr(), std::ptr::null_mut())
        };
        NonNull::new(ptr)
            .map(|ptr| Self { ptr, _context: context.clone() })
            .ok_or_else(|| std::io::Error::last_os_error().to_string())
    }
}

impl Drop for LoadedModule {
    fn drop(&mut self) {
        // SAFETY: ptr came from pw_context_load_module; the context is alive
        // (we hold an Rc on it).
        unsafe { pipewire::sys::pw_impl_module_destroy(self.ptr.as_ptr()) };
    }
}

/// The loaded modules, by `ModuleSpec::key`, with the args they run with.
#[derive(Default)]
pub struct Modules {
    loaded: BTreeMap<String, (String, LoadedModule)>,
    /// Specs that failed to load: not retried until their args change or
    /// `forget_failures` (a network command) is called.
    failed: BTreeMap<String, String>,
}

impl Modules {
    /// Bring the loaded modules in line with `wanted`: unload what is no
    /// longer wanted or changed, load what is missing. Returns the error
    /// messages of modules that failed to load now (each once).
    pub fn sync(&mut self, context: &ContextRc, wanted: &[ModuleSpec]) -> Vec<String> {
        self.loaded.retain(|key, (args, _)| {
            let keep = wanted.iter().any(|w| &w.key == key && &w.args == args);
            if !keep {
                tracing::info!("network: unload {key}");
                tracing::info!(target: crate::STATUS, "Netzwerk-Audio: {} {} entladen", if key.starts_with("send:") { "Sender" } else { "Empfänger" }, key_number(key));
            }
            keep
        });
        self.failed.retain(|key, args| wanted.iter().any(|w| &w.key == key && &w.args == args));
        let mut errors = Vec::new();
        for w in wanted {
            if self.loaded.contains_key(&w.key) || self.failed.contains_key(&w.key) {
                continue;
            }
            tracing::info!("network: load {} {} {}", w.key, w.module, w.args);
            match LoadedModule::load(context, w.module, &w.args) {
                Ok(m) => {
                    tracing::info!(target: crate::STATUS, "Netzwerk-Audio: {} {} geladen", module_label(w.module), key_number(&w.key));
                    self.loaded.insert(w.key.clone(), (w.args.clone(), m));
                }
                Err(e) => {
                    tracing::warn!("network: {} failed: {e}", w.module);
                    errors.push(if w.module == SEND_MODULE {
                        tr!("Network audio: a sender could not be loaded ({error}). Is PipeWire installed with VBAN support?", error = e)
                    } else {
                        tr!("Network audio: a receiver could not be loaded ({error}). Is PipeWire installed with VBAN support?", error = e)
                    });
                    self.failed.insert(w.key.clone(), w.args.clone());
                }
            }
        }
        errors
    }

    pub fn forget_failures(&mut self) {
        self.failed.clear();
    }

    /// Whether the module for `key` runs.
    pub fn is_loaded(&self, key: &str) -> bool {
        self.loaded.contains_key(key)
    }

    /// Unload everything (shutdown: before the graph goes).
    pub fn clear(&mut self) {
        self.loaded.clear();
        self.failed.clear();
    }
}

/// Result of a network command: `Ok(true)` = the settings changed,
/// `Ok(false)` = nothing to do, `Err` = refused (message for the user,
/// German like the GUI).
pub type Outcome = Result<bool, String>;

/// Apply a network command to the main switch and the profile's settings.
/// `buses` are the buses that exist (a sender needs one). Commands that are
/// not about the network return `Ok(false)`.
pub fn apply(enabled: &mut bool, net: &mut NetworkConfig, buses: &[BusId], cmd: &EngineCommand) -> Outcome {
    match cmd {
        EngineCommand::SetNetworkEnabled { on } => Ok(std::mem::replace(enabled, *on) != *on),
        EngineCommand::AddVbanSend { bus } => {
            if !buses.contains(bus) {
                return Err(tr!("Bus {bus} does not exist.", bus = bus));
            }
            let send = net.new_send(*bus);
            net.sends.push(send);
            Ok(true)
        }
        EngineCommand::UpdateVbanSend { send } => {
            let Some(pos) = net.sends.iter().position(|s| s.id == send.id) else {
                return Err(tr!("This sender no longer exists.").into());
            };
            if !buses.contains(&send.bus) {
                return Err(tr!("Bus {bus} does not exist.", bus = send.bus));
            }
            let mut send = send.clone();
            send.stream_name = clean_vban_name(&send.stream_name)?;
            // An empty address is allowed (not ready yet: nothing is sent).
            if !send.host.trim().is_empty() {
                send.host = clean_vban_host(&send.host)?;
            } else {
                send.host.clear();
            }
            if send.port == 0 {
                return Err(tr!("Port 0 is not possible.").into());
            }
            let changed = net.sends[pos] != send;
            net.sends[pos] = send;
            Ok(changed)
        }
        EngineCommand::RemoveVbanSend { id } => {
            let before = net.sends.len();
            net.sends.retain(|s| s.id != *id);
            Ok(net.sends.len() != before)
        }
        EngineCommand::AddVbanReceiver => {
            let r = net.new_receiver();
            net.receivers.push(r);
            Ok(true)
        }
        EngineCommand::UpdateVbanReceiver { receiver } => {
            let Some(pos) = net.receivers.iter().position(|r| r.id == receiver.id) else {
                return Err(tr!("This receiver no longer exists.").into());
            };
            if receiver.port == 0 {
                return Err(tr!("Port 0 is not possible.").into());
            }
            if net.receivers.iter().any(|r| r.id != receiver.id && r.port == receiver.port) {
                return Err(tr!("Another entry already receives on port {port}.", port = receiver.port));
            }
            let mut receiver = receiver.clone();
            receiver.latency_ms = receiver.latency_ms.clamp(VBAN_LATENCY_MIN_MS, VBAN_LATENCY_MAX_MS);
            let changed = net.receivers[pos] != receiver;
            net.receivers[pos] = receiver;
            Ok(changed)
        }
        EngineCommand::RemoveVbanReceiver { id } => {
            let before = net.receivers.len();
            net.receivers.retain(|r| r.id != *id);
            Ok(net.receivers.len() != before)
        }
        _ => Ok(false),
    }
}

/// A bus was removed: its senders go with it.
pub fn bus_removed(net: &mut NetworkConfig, bus: BusId) {
    net.sends.retain(|s| s.bus != bus);
}

#[cfg(test)]
mod tests {
    use super::*;
    use lm_protocol::{VbanFormat, VbanReceiver, VbanSend, VBAN_PORT};

    const BUSES: &[BusId] = &[BusId::A1, BusId::B1];

    fn run(enabled: &mut bool, net: &mut NetworkConfig, cmd: EngineCommand) -> Outcome {
        apply(enabled, net, BUSES, &cmd)
    }

    #[test]
    fn main_switch_reports_only_real_changes() {
        let (mut on, mut net) = (false, NetworkConfig::default());
        assert_eq!(run(&mut on, &mut net, EngineCommand::SetNetworkEnabled { on: true }), Ok(true));
        assert!(on);
        assert_eq!(run(&mut on, &mut net, EngineCommand::SetNetworkEnabled { on: true }), Ok(false));
        assert_eq!(run(&mut on, &mut net, EngineCommand::Shutdown), Ok(false), "not a network command");
    }

    #[test]
    fn senders_are_added_checked_and_removed() {
        let (mut on, mut net) = (true, NetworkConfig::default());
        assert!(run(&mut on, &mut net, EngineCommand::AddVbanSend { bus: BusId::new(lm_protocol::BusKind::A, 4) }).is_err(), "no such bus");
        assert_eq!(run(&mut on, &mut net, EngineCommand::AddVbanSend { bus: BusId::B1 }), Ok(true));
        let id = net.sends[0].id;
        assert!(!net.sends[0].is_ready(), "a new sender has no address");

        let good = VbanSend { host: " 192.168.1.20 ".into(), stream_name: " Mic ".into(), format: VbanFormat::F32, ..net.sends[0].clone() };
        assert_eq!(run(&mut on, &mut net, EngineCommand::UpdateVbanSend { send: good }), Ok(true));
        assert_eq!((net.sends[0].host.as_str(), net.sends[0].stream_name.as_str()), ("192.168.1.20", "Mic"));
        assert!(net.sends[0].is_ready());

        for bad in [
            VbanSend { host: "pc-wohnzimmer".into(), ..net.sends[0].clone() },
            VbanSend { stream_name: "Bühne".into(), ..net.sends[0].clone() },
            VbanSend { port: 0, ..net.sends[0].clone() },
            VbanSend { bus: BusId::B2, ..net.sends[0].clone() },
            VbanSend { id: 99, ..net.sends[0].clone() },
        ] {
            let before = net.clone();
            assert!(run(&mut on, &mut net, EngineCommand::UpdateVbanSend { send: bad.clone() }).is_err(), "{bad:?}");
            assert_eq!(net, before, "a refused update changes nothing");
        }
        // Clearing the address is allowed: the sender stays, but idle.
        let cleared = VbanSend { host: "  ".into(), ..net.sends[0].clone() };
        assert_eq!(run(&mut on, &mut net, EngineCommand::UpdateVbanSend { send: cleared }), Ok(true));
        assert!(net.sends[0].host.is_empty() && !net.sends[0].is_ready());

        assert_eq!(run(&mut on, &mut net, EngineCommand::RemoveVbanSend { id }), Ok(true));
        assert_eq!(run(&mut on, &mut net, EngineCommand::RemoveVbanSend { id }), Ok(false));
    }

    #[test]
    fn receivers_keep_one_port_each() {
        let (mut on, mut net) = (true, NetworkConfig::default());
        assert_eq!(run(&mut on, &mut net, EngineCommand::AddVbanReceiver), Ok(true));
        let (first, second) = (net.receivers[0].clone(), net.receivers[1].clone());
        assert_eq!(second.port, VBAN_PORT + 1);
        let clash = VbanReceiver { port: first.port, ..second.clone() };
        assert!(run(&mut on, &mut net, EngineCommand::UpdateVbanReceiver { receiver: clash }).is_err());
        let slow = VbanReceiver { latency_ms: 100_000, ..second.clone() };
        assert_eq!(run(&mut on, &mut net, EngineCommand::UpdateVbanReceiver { receiver: slow }), Ok(true));
        assert_eq!(net.receivers[1].latency_ms, VBAN_LATENCY_MAX_MS);
        assert_eq!(run(&mut on, &mut net, EngineCommand::RemoveVbanReceiver { id: first.id }), Ok(true));
        assert_eq!(net.receivers.len(), 1);
    }

    #[test]
    fn module_args_follow_the_settings() {
        let send = VbanSend { host: "192.168.1.20".into(), stream_name: "Mic \"1\"".into(), format: VbanFormat::S24, ..NetworkConfig::default().new_send(BusId::B1) };
        let a = send_args(&send, ChannelLayout::S5_1);
        for part in [
            "destination.ip = \"192.168.1.20\"",
            "destination.port = 6980",
            "sess.name = \"Mic \\\"1\\\"\"",
            "audio.format = S24LE",
            "audio.rate = 48000",
            "audio.channels = 6",
            "audio.position = [ FL FR FC LFE RL RR ]",
            "node.name = \"lm.vban.send.1\"",
            "node.autoconnect = false",
        ] {
            assert!(a.contains(part), "{part} missing in {a}");
        }
        let r = recv_args(&VbanReceiver { id: 2, port: 6990, latency_ms: 20, enabled: true, format_guard: false });
        for part in ["source.ip = \"0.0.0.0\"", "source.port = 6990", "sess.latency.msec = 20", "sess.name = \"~.*\"", "media.class = \"Audio/Source\""] {
            assert!(r.contains(part), "{part} missing in {r}");
        }
        assert!(!r.contains("node.name") && !r.contains("audio.position"), "see the module doc: {r}");
    }

    #[test]
    fn wanted_modules_only_while_on_and_ready() {
        let mut net = NetworkConfig::default();
        net.sends.push(VbanSend { host: "10.0.0.2".into(), ..net.new_send(BusId::A1) });
        net.sends.push(net.new_send(BusId::B1)); // no address yet
        net.sends.push(VbanSend { id: 3, host: "10.0.0.3".into(), enabled: false, ..net.new_send(BusId::B1) });
        let buses = [(BusId::A1, ChannelLayout::Stereo), (BusId::B1, ChannelLayout::Stereo)];
        assert!(wanted_modules(false, &net, &buses).is_empty(), "main switch off: nothing");
        let keys: Vec<String> = wanted_modules(true, &net, &buses).into_iter().map(|m| m.key).collect();
        assert_eq!(keys, vec!["send:1", "recv:1"]);
        // A bus layout change changes the args (the module is reloaded).
        let a = wanted_modules(true, &net, &buses);
        let b = wanted_modules(true, &net, &[(BusId::A1, ChannelLayout::S5_1), (BusId::B1, ChannelLayout::Stereo)]);
        assert_ne!(a[0].args, b[0].args);
        assert_eq!(a[1], b[1]);
        // A guarded receiver is not a module of its own (net_guard).
        net.receivers[0].format_guard = true;
        let keys: Vec<String> = wanted_modules(true, &net, &buses).into_iter().map(|m| m.key).collect();
        assert_eq!(keys, vec!["send:1"]);
    }

    #[test]
    fn received_streams_are_known_by_name_and_sender() {
        assert_eq!(
            vban_identity("vban_session.Stream1.192.168.1.5.41766", "Stream1 from 192.168.1.5", "Audio/Source").as_deref(),
            Some("vban:Stream1@192.168.1.5")
        );
        // A name containing " from " itself: the sender is after the last one.
        assert_eq!(vban_identity("vban_session.x", "Mix from Bob from 10.0.0.1", "Audio/Source").as_deref(), Some("vban:Mix from Bob@10.0.0.1"));
        assert_eq!(vban_identity("vban_session.x", "Stream1 from 10.0.0.1", "Stream/Output/Audio"), None, "not ours");
        assert_eq!(vban_identity("alsa_input.usb", "Mic from USB", "Audio/Source"), None);
        assert!(is_foreign_vban("vban_session.Stream1.10.0.0.1.4000", "Stream/Output/Audio"));
        assert!(!is_foreign_vban("vban_session.Stream1.10.0.0.1.4000", "Audio/Source"));
        assert!(!is_foreign_vban("lm.vban.send.1", "Audio/Sink"));
    }

    #[test]
    fn removing_a_bus_drops_its_senders() {
        let mut net = NetworkConfig::default();
        net.sends.push(net.new_send(BusId::A1));
        net.sends.push(net.new_send(BusId::B1));
        bus_removed(&mut net, BusId::A1);
        assert_eq!(net.sends.iter().map(|s| s.bus).collect::<Vec<_>>(), vec![BusId::B1]);
    }
}
