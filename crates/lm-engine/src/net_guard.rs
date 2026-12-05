//! VBAN format guard (option `VbanReceiver::format_guard`).
//!
//! PipeWire's `vban-recv` creates a stream session from the first packet of a
//! stream name and never looks at the format again: when the sender switches
//! between 16 bit, 24 bit and float, the receiver reads the new samples in the
//! old format and plays loud, stuttering noise until it is restarted
//! (docs/PlanNetzwerkAudio.md, phase 4; still so in PipeWire's master).
//!
//! With the guard, a relay thread owns the receiver's UDP port. It reads the
//! 28-byte VBAN header of every packet and forwards the packet unchanged over
//! loopback to one `vban-recv` module per stream (stream name + sender
//! address), each on its own local port. When a stream's format (rate,
//! channels, sample type) changes, the relay stops forwarding it and flags
//! the change; the engine (`Guards::take_changed`, 30 Hz tick) gives the
//! stream a new local port, which changes the module's args, so
//! `net::Modules::sync` unloads the old module and loads a fresh one. The
//! node keeps the name and description the direct module would give it
//! (`vban_session.<stream>.<ip>.<port>`, "<stream> from <ip>"), so devices,
//! hardware strips and `net::vban_identity` see no difference.
//!
//! Cost: one `recv_from` and one loopback `send_to` per packet (a packet
//! carries ~5 ms of audio at 48 kHz); measured by `relay_forwards_quickly`.

use std::collections::BTreeMap;
use std::net::{IpAddr, Ipv4Addr, UdpSocket};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

use lm_protocol::VbanReceiver;

use crate::net::{quote, ModuleSpec, RECV_MODULE};
use lm_i18n::tr;

/// Size of the VBAN header (protocol spec).
pub const HEADER_SIZE: usize = 28;
/// Streams one guarded receiver follows at most (stray packets from a
/// network must not load modules without end).
pub const MAX_SESSIONS: usize = 32;
/// How often the relay thread looks at its stop flag while no packet comes.
const POLL: Duration = Duration::from_millis(200);

/// One stream as the relay sees it: VBAN stream name and sender address,
/// the same identity as the device key (`vban:<stream>@<ip>`). Not the
/// sender's port: a sender that restarts (e.g. PipeWire's vban-send after a
/// format change) sends from a new one.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SessionKey {
    pub name: String,
    pub ip: IpAddr,
}

/// The format fields of a VBAN header: rate/protocol (`format_SR`),
/// channels − 1 (`format_nbc`) and codec/sample type (`format_bit`). The
/// samples per packet (`format_nbs`) may vary freely.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WireFormat {
    pub sr: u8,
    pub nbc: u8,
    pub bit: u8,
}

/// Stream name and format of a VBAN audio packet (PCM); `None` for anything
/// else (too short, not VBAN, serial/text sub-protocols, other codecs).
pub fn parse_header(packet: &[u8]) -> Option<(String, WireFormat)> {
    if packet.len() < HEADER_SIZE || &packet[0..4] != b"VBAN" {
        return None;
    }
    let (sr, nbc, bit) = (packet[4], packet[6], packet[7]);
    // Sub-protocol audio (upper 3 bits 0) and codec PCM (upper 4 bits 0).
    if sr & 0xE0 != 0 || bit & 0xF0 != 0 {
        return None;
    }
    let raw = &packet[8..24];
    let end = raw.iter().position(|&b| b == 0).unwrap_or(raw.len());
    let name = String::from_utf8_lossy(&raw[..end]).into_owned();
    (!name.is_empty()).then_some((name, WireFormat { sr, nbc, bit }))
}

/// A stream's state shared by relay and engine.
#[derive(Debug, Clone)]
struct Route {
    format: WireFormat,
    /// Sender port when the format was last seen new (part of the node
    /// name, as with the direct module).
    sender_port: u16,
    /// Local port of the stream's module; `None` until the engine assigned
    /// one (new stream, or its format just changed): packets are dropped.
    port: Option<u16>,
}

#[derive(Default)]
struct Shared {
    routes: Mutex<BTreeMap<SessionKey, Route>>,
    /// A stream appeared or changed format.
    changed: AtomicBool,
    stop: AtomicBool,
}

/// The relay of one guarded receiver: a thread on the public UDP port.
struct Relay {
    /// What it was started with; another port or buffer restarts it.
    port: u16,
    latency_ms: u32,
    shared: Arc<Shared>,
    thread: Option<JoinHandle<()>>,
}

impl Relay {
    fn start(port: u16, latency_ms: u32) -> std::io::Result<Self> {
        let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, port))?;
        socket.set_read_timeout(Some(POLL))?;
        let out = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0))?;
        let shared = Arc::new(Shared::default());
        let s = shared.clone();
        let thread = std::thread::Builder::new()
            .name(format!("vban-guard-{port}"))
            .spawn(move || relay_loop(&socket, &out, &s))?;
        Ok(Self { port, latency_ms, shared, thread: Some(thread) })
    }
}

impl Drop for Relay {
    fn drop(&mut self) {
        self.shared.stop.store(true, Ordering::Relaxed);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

fn relay_loop(socket: &UdpSocket, out: &UdpSocket, shared: &Shared) {
    let mut buf = [0u8; 2048];
    while !shared.stop.load(Ordering::Relaxed) {
        let (len, sender) = match socket.recv_from(&mut buf) {
            Ok(r) => r,
            Err(e) if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => continue,
            Err(e) => {
                tracing::warn!("vban guard: receive failed: {e}");
                std::thread::sleep(POLL);
                continue;
            }
        };
        let packet = &buf[..len];
        let Some((name, format)) = parse_header(packet) else { continue };
        let target = {
            let mut routes = shared.routes.lock().unwrap();
            let key = SessionKey { name, ip: sender.ip() };
            let full = routes.len() >= MAX_SESSIONS;
            match routes.get_mut(&key) {
                Some(route) if route.format == format => route.port,
                Some(route) => {
                    tracing::info!(target: crate::STATUS, "Netzwerk-Audio: {} von {} wechselt das Format, Empfang startet neu", key.name, sender.ip());
                    *route = Route { format, sender_port: sender.port(), port: None };
                    shared.changed.store(true, Ordering::Relaxed);
                    None
                }
                None if !full => {
                    routes.insert(key, Route { format, sender_port: sender.port(), port: None });
                    shared.changed.store(true, Ordering::Relaxed);
                    None
                }
                None => None,
            }
        };
        if let Some(port) = target {
            // Errors only while the module is not listening yet: drop.
            let _ = out.send_to(packet, (Ipv4Addr::LOCALHOST, port));
        }
    }
}

/// A free loopback UDP port for a stream's module. (It is released before
/// the module binds it; another program taking it in between is unlikely
/// and only costs that stream until its next restart.)
fn free_local_port() -> std::io::Result<u16> {
    Ok(UdpSocket::bind((Ipv4Addr::LOCALHOST, 0))?.local_addr()?.port())
}

/// `vban-recv` args for one relayed stream: listens on loopback `local_port`
/// and names the node as the direct module would (`net::vban_identity`).
pub fn session_args(key: &SessionKey, sender_port: u16, local_port: u16, latency_ms: u32) -> String {
    let ip = key.ip.to_string();
    format!(
        "{{ source.ip = \"127.0.0.1\" source.port = {local_port} sess.latency.msec = {latency_ms} \
         stream.rules = [ {{ matches = [ {{ sess.name = \"~.*\" }} ] \
         actions = {{ create-stream = {{ media.class = \"Audio/Source\" node.autoconnect = false \
         state.restore-props = false node.name = {node} node.description = {desc} media.name = {media} }} }} }} ] }}",
        node = quote(&format!("vban_session.{}.{}.{}", key.name, ip, sender_port)),
        desc = quote(&format!("{} from {}", key.name, ip)),
        media = quote(&format!("VBAN {} from {}", key.name, ip)),
    )
}

/// The relays of all guarded receivers, by receiver id.
#[derive(Default)]
pub struct Guards {
    relays: BTreeMap<u32, Relay>,
    /// Receivers whose port could not be opened, with the port: reported
    /// once, retried when the settings change (`forget_failures`).
    failed: BTreeMap<u32, u16>,
}

impl Guards {
    /// Start / stop / restart relays so that exactly the enabled guarded
    /// receivers run (none while network audio is off). Returns messages
    /// for ports that could not be opened (each once).
    pub fn sync(&mut self, enabled: bool, receivers: &[VbanReceiver]) -> Vec<String> {
        let wanted: Vec<&VbanReceiver> = receivers.iter().filter(|r| enabled && r.enabled && r.format_guard).collect();
        self.relays.retain(|id, relay| {
            let keep = wanted.iter().any(|r| r.id == *id && r.port == relay.port && r.latency_ms == relay.latency_ms);
            if !keep {
                tracing::info!(target: crate::STATUS, "Netzwerk-Audio: Empfänger {id} (Formatwechsel abfangen) beendet");
            }
            keep
        });
        self.failed.retain(|id, port| wanted.iter().any(|r| r.id == *id && r.port == *port));
        let mut errors = Vec::new();
        for r in wanted {
            if self.relays.contains_key(&r.id) || self.failed.contains_key(&r.id) {
                continue;
            }
            match Relay::start(r.port, r.latency_ms) {
                Ok(relay) => {
                    tracing::info!(target: crate::STATUS, "Netzwerk-Audio: Empfänger {} auf Port {} (Formatwechsel abfangen) läuft", r.id, r.port);
                    self.relays.insert(r.id, relay);
                }
                Err(e) => {
                    tracing::warn!("vban guard: port {} failed: {e}", r.port);
                    errors.push(tr!("Network audio: port {port} cannot be opened ({error}). Is another program already receiving there?", port = r.port, error = e));
                    self.failed.insert(r.id, r.port);
                }
            }
        }
        errors
    }

    pub fn forget_failures(&mut self) {
        self.failed.clear();
    }

    /// Whether the relay of receiver `id` runs.
    pub fn is_running(&self, id: u32) -> bool {
        self.relays.contains_key(&id)
    }

    /// A stream appeared or changed its format since the last call: give
    /// every stream without a module port a fresh one. `true` = the module
    /// specs changed (call `net_sync`).
    pub fn take_changed(&mut self) -> bool {
        let mut any = false;
        for relay in self.relays.values() {
            if !relay.shared.changed.swap(false, Ordering::Relaxed) {
                continue;
            }
            any = true;
            let mut routes = relay.shared.routes.lock().unwrap();
            for route in routes.values_mut().filter(|r| r.port.is_none()) {
                match free_local_port() {
                    Ok(p) => route.port = Some(p),
                    Err(e) => tracing::warn!("vban guard: no local port: {e}"),
                }
            }
        }
        any
    }

    /// One `vban-recv` module per relayed stream that has a local port.
    pub fn module_specs(&self) -> Vec<ModuleSpec> {
        let mut v = Vec::new();
        for (id, relay) in &self.relays {
            let routes = relay.shared.routes.lock().unwrap();
            for (key, route) in routes.iter() {
                let Some(port) = route.port else { continue };
                v.push(ModuleSpec {
                    key: format!("recv:{id}:{}@{}", key.name, key.ip),
                    module: RECV_MODULE,
                    args: session_args(key, route.sender_port, port, relay.latency_ms),
                });
            }
        }
        v
    }

    /// Stop every relay (shutdown, after the modules are gone).
    pub fn clear(&mut self) {
        self.relays.clear();
        self.failed.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    fn packet(name: &str, sr: u8, nbc: u8, bit: u8, payload: usize) -> Vec<u8> {
        let mut p = vec![0u8; HEADER_SIZE + payload];
        p[0..4].copy_from_slice(b"VBAN");
        p[4] = sr;
        p[5] = 255;
        p[6] = nbc;
        p[7] = bit;
        p[8..8 + name.len()].copy_from_slice(name.as_bytes());
        p
    }

    #[test]
    fn headers_are_read_and_foreign_packets_skipped() {
        // 48 kHz = index 3, stereo = 1, INT16 = 1.
        let (name, f) = parse_header(&packet("Stream1", 3, 1, 1, 1024)).unwrap();
        assert_eq!((name.as_str(), f), ("Stream1", WireFormat { sr: 3, nbc: 1, bit: 1 }));
        let full = "ABCDEFGHIJKLMNOP"; // 16 bytes, no terminating NUL
        assert_eq!(parse_header(&packet(full, 3, 1, 1, 0)).unwrap().0, full);
        assert!(parse_header(&packet("x", 3, 1, 1, 0)[..20]).is_none(), "short");
        let mut not_vban = packet("x", 3, 1, 1, 8);
        not_vban[0] = b'X';
        assert!(parse_header(&not_vban).is_none());
        assert!(parse_header(&packet("midi", 0x20 | 3, 0, 0, 8)).is_none(), "serial sub-protocol");
        assert!(parse_header(&packet("vbca", 3, 1, 0x10 | 1, 8)).is_none(), "other codec");
        assert!(parse_header(&packet("", 3, 1, 1, 8)).is_none(), "no name");
    }

    #[test]
    fn session_args_name_the_node_like_the_direct_module() {
        let key = SessionKey { name: "Mic \"1\"".into(), ip: "192.168.1.5".parse().unwrap() };
        let a = session_args(&key, 41766, 50123, 40);
        for part in [
            "source.ip = \"127.0.0.1\"",
            "source.port = 50123",
            "sess.latency.msec = 40",
            "media.class = \"Audio/Source\"",
            "node.name = \"vban_session.Mic \\\"1\\\".192.168.1.5.41766\"",
            "node.description = \"Mic \\\"1\\\" from 192.168.1.5\"",
        ] {
            assert!(a.contains(part), "{part} missing in {a}");
        }
        let id = crate::net::vban_identity("vban_session.Mic.192.168.1.5.41766", "Mic from 192.168.1.5", "Audio/Source");
        assert_eq!(id.as_deref(), Some("vban:Mic@192.168.1.5"));
    }

    /// The relay follows streams, forwards only to an assigned port, stops
    /// a stream on a format change until it gets a new port, and is fast.
    #[test]
    fn relay_forwards_and_restarts_a_stream_on_a_format_change() {
        // A free public port for the test.
        let port = free_local_port().unwrap();
        let r = VbanReceiver { id: 7, port, latency_ms: 20, enabled: true, format_guard: true };
        let mut guards = Guards::default();
        assert!(guards.sync(true, std::slice::from_ref(&r)).is_empty());
        assert!(guards.is_running(7));

        let sender = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let send = |p: &[u8]| sender.send_to(p, (Ipv4Addr::LOCALHOST, port)).unwrap();
        let wait_changed = |g: &mut Guards| {
            let t = Instant::now();
            while t.elapsed() < Duration::from_secs(2) {
                if g.take_changed() {
                    return true;
                }
                std::thread::sleep(Duration::from_millis(5));
            }
            false
        };

        send(&packet("Stream1", 3, 1, 1, 1024));
        assert!(wait_changed(&mut guards), "a new stream is reported");
        let specs = guards.module_specs();
        assert_eq!(specs.len(), 1);
        let local: u16 = specs[0].args.split("source.port = ").nth(1).unwrap().split(' ').next().unwrap().parse().unwrap();

        // Stand-in for the module: a socket on the assigned local port.
        let module = UdpSocket::bind((Ipv4Addr::LOCALHOST, local)).unwrap();
        module.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
        let mut buf = [0u8; 2048];
        let p16 = packet("Stream1", 3, 1, 1, 1024);
        let mut times = Vec::new();
        for _ in 0..200 {
            let t = Instant::now();
            send(&p16);
            let (n, _) = module.recv_from(&mut buf).expect("forwarded");
            times.push(t.elapsed());
            assert_eq!(&buf[..n], &p16[..], "forwarded unchanged");
        }
        times.sort();
        let (median, worst) = (times[times.len() / 2], times[times.len() - 1]);
        eprintln!("vban guard relay: median {median:?}, worst {worst:?} (send -> relay -> module, 200 packets)");
        // Generous bound for a loaded test machine; typically tens of µs.
        assert!(worst < Duration::from_millis(20), "relay took {worst:?}");

        // The sender restarts on another port, same format: same stream,
        // still forwarded, no reload.
        let sender2 = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        sender2.send_to(&p16, (Ipv4Addr::LOCALHOST, port)).unwrap();
        module.recv_from(&mut buf).expect("forwarded from the new sender port");
        assert!(!guards.take_changed(), "no restart for a new sender port");
        assert_eq!(guards.module_specs(), specs);

        // Format change (INT16 -> INT24): not forwarded, reported, new port.
        send(&packet("Stream1", 3, 1, 2, 1536));
        assert!(wait_changed(&mut guards), "a format change is reported");
        module.set_read_timeout(Some(Duration::from_millis(100))).unwrap();
        assert!(module.recv_from(&mut buf).is_err(), "the changed packet did not reach the old module");
        let after = guards.module_specs();
        assert_eq!(after.len(), 1);
        assert_eq!(after[0].key, specs[0].key, "same stream");
        assert_ne!(after[0].args, specs[0].args, "new local port: the module is reloaded");

        // Off: the relay stops and frees the port.
        guards.sync(false, std::slice::from_ref(&r));
        assert!(!guards.is_running(7));
        assert!(guards.module_specs().is_empty());
        UdpSocket::bind((Ipv4Addr::UNSPECIFIED, port)).expect("port free again");
    }

    #[test]
    fn a_busy_port_is_reported_once() {
        let taken = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).unwrap();
        let port = taken.local_addr().unwrap().port();
        let r = VbanReceiver { id: 1, port, latency_ms: 50, enabled: true, format_guard: true };
        let mut guards = Guards::default();
        assert_eq!(guards.sync(true, std::slice::from_ref(&r)).len(), 1);
        assert!(guards.sync(true, std::slice::from_ref(&r)).is_empty(), "not repeated");
        assert!(!guards.is_running(1));
        // Unguarded or switched-off receivers never start a relay.
        let plain = VbanReceiver { format_guard: false, ..r.clone() };
        let mut g2 = Guards::default();
        assert!(g2.sync(true, &[plain]).is_empty() && !g2.is_running(1));
    }
}
