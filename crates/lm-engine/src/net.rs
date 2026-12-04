//! Network audio (VBAN, docs/PlanNetzwerkAudio.md).
//!
//! Phase 1: the settings and the commands that edit them. `apply` is pure
//! (no PipeWire) so the rules are unit-tested here; loading PipeWire's
//! `vban-send` / `vban-recv` modules follows in phase 2.

use lm_protocol::{clean_vban_host, clean_vban_name, BusId, EngineCommand, NetworkConfig, VBAN_LATENCY_MAX_MS, VBAN_LATENCY_MIN_MS};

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
                return Err(format!("Bus {bus} gibt es nicht."));
            }
            let send = net.new_send(*bus);
            net.sends.push(send);
            Ok(true)
        }
        EngineCommand::UpdateVbanSend { send } => {
            let Some(pos) = net.sends.iter().position(|s| s.id == send.id) else {
                return Err("Diesen Sender gibt es nicht mehr.".into());
            };
            if !buses.contains(&send.bus) {
                return Err(format!("Bus {} gibt es nicht.", send.bus));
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
                return Err("Port 0 ist nicht möglich.".into());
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
                return Err("Diesen Empfänger gibt es nicht mehr.".into());
            };
            if receiver.port == 0 {
                return Err("Port 0 ist nicht möglich.".into());
            }
            if net.receivers.iter().any(|r| r.id != receiver.id && r.port == receiver.port) {
                return Err(format!("Auf Port {} empfängt schon ein anderer Eintrag.", receiver.port));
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
    fn removing_a_bus_drops_its_senders() {
        let mut net = NetworkConfig::default();
        net.sends.push(net.new_send(BusId::A1));
        net.sends.push(net.new_send(BusId::B1));
        bus_removed(&mut net, BusId::A1);
        assert_eq!(net.sends.iter().map(|s| s.bus).collect::<Vec<_>>(), vec![BusId::B1]);
    }
}
