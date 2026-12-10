//! Which controller ports `lm.midi` listens to, and the device names
//! bindings keep (docs/PlanMidiLearn.md, phase 0).
//!
//! WirePlumber's ALSA bridge puts every MIDI device on one node
//! (`Midi-Bridge`, media class `Midi/Bridge`) as output ports named
//! "<device>: <port> (capture)", e.g. "Oxygen Pro 49: USB MIDI (capture)".
//! Those names carry no ALSA client number and stay the same across
//! restarts. Listened to: MIDI output ports of `Midi/Bridge` nodes, except
//! "Midi Through" (ALSA's loopback, an echo of programs, not a device) and
//! our own `lm.*` nodes. Programs' MIDI outputs are left alone.

use crate::registry::{GraphModel, PortDirection};

/// One controller port to listen to.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct MidiInput {
    /// Device name as bindings keep it.
    pub device: String,
    pub node: String,
    pub port: String,
}

/// The device name of a bridge port: its name without " (capture)"; a bare
/// port name ("out", Bluetooth MIDI) gets the node's description in front.
pub fn device_name(node_description: &str, port_name: &str) -> String {
    let name = port_name.strip_suffix(" (capture)").unwrap_or(port_name).trim();
    if name.contains(':') || node_description.is_empty() {
        name.to_string()
    } else {
        format!("{node_description}: {name}")
    }
}

/// The controller ports present now, sorted by device name.
pub fn midi_inputs(model: &GraphModel) -> Vec<MidiInput> {
    let mut v: Vec<MidiInput> = model
        .ports
        .values()
        .filter(|p| p.midi && p.direction == PortDirection::Out && !p.name.starts_with("Midi Through"))
        .filter_map(|p| {
            let n = model.nodes.get(&p.node_id)?;
            (n.media_class.starts_with("Midi/Bridge") && !n.name.starts_with("lm.")).then(|| MidiInput {
                device: device_name(&n.description, &p.name),
                node: n.name.clone(),
                port: p.name.clone(),
            })
        })
        .collect();
    v.sort();
    v.dedup_by(|a, b| a.device == b.device);
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry::{NodeInfo, PortInfo};

    fn node(id: u32, name: &str, description: &str, class: &str) -> NodeInfo {
        NodeInfo {
            id,
            serial: id as u64,
            name: name.into(),
            description: description.into(),
            media_class: class.into(),
            app_name: None,
            vban_key: None,
            jack: false,
        }
    }

    fn port(id: u32, node_id: u32, name: &str, direction: PortDirection, midi: bool) -> PortInfo {
        PortInfo { id, node_id, direction, channel: "UNK".into(), name: name.into(), index: None, midi }
    }

    /// The ports the user's system showed (`pw-link -o`, 2026-12-05).
    #[test]
    fn bridge_ports_become_devices() {
        let mut m = GraphModel::default();
        m.nodes.insert(54, node(54, "Midi-Bridge", "Midi-Bridge", "Midi/Bridge"));
        m.nodes.insert(57, node(57, "bluez_midi.server", "BLE MIDI", "Midi/Bridge"));
        m.nodes.insert(60, node(60, "lm.midi", "JAMMeeter MIDI", "Midi/Sink"));
        m.nodes.insert(61, node(61, "Some DAW", "Some DAW", "Midi/Source"));
        m.nodes.insert(62, node(62, "alsa_input.mic", "Mic", "Audio/Source"));
        let out = PortDirection::Out;
        for (id, name) in [
            (100, "Midi Through: Port-0 (capture)"),
            (101, "Oxygen Pro 49: USB MIDI (capture)"),
            (102, "Oxygen Pro 49: MIDI DIN (capture)"),
            (103, "Oxygen Pro 49: Mackie/HUI (capture)"),
            (104, "Oxygen Pro 49: Editor (capture)"),
        ] {
            m.ports.insert(id, port(id, 54, name, out, true));
        }
        m.ports.insert(105, port(105, 54, "Oxygen Pro 49: USB MIDI (playback)", PortDirection::In, true));
        m.ports.insert(106, port(106, 57, "out", out, true));
        m.ports.insert(107, port(107, 60, "in.0.midi", PortDirection::In, true));
        m.ports.insert(108, port(108, 61, "midi_out", out, true));
        m.ports.insert(109, port(109, 62, "capture_FL", out, false));

        let devices: Vec<String> = midi_inputs(&m).into_iter().map(|i| i.device).collect();
        assert_eq!(
            devices,
            [
                "BLE MIDI: out",
                "Oxygen Pro 49: Editor",
                "Oxygen Pro 49: MIDI DIN",
                "Oxygen Pro 49: Mackie/HUI",
                "Oxygen Pro 49: USB MIDI",
            ]
        );
        let usb = midi_inputs(&m).into_iter().find(|i| i.device == "Oxygen Pro 49: USB MIDI").unwrap();
        assert_eq!((usb.node.as_str(), usb.port.as_str()), ("Midi-Bridge", "Oxygen Pro 49: USB MIDI (capture)"));
    }

    #[test]
    fn device_names() {
        assert_eq!(device_name("Midi-Bridge", "Oxygen Pro 49: USB MIDI (capture)"), "Oxygen Pro 49: USB MIDI");
        assert_eq!(device_name("BLE MIDI", "out"), "BLE MIDI: out");
        assert_eq!(device_name("", "out"), "out");
    }
}
