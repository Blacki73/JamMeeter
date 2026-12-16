//! Routing-matrix link reconciliation.
//!
//! Desired routes are pairs of *node names* (stable identity), optionally
//! narrowed to a group of ports by `port.name` prefix (the single-node mixer
//! carries every strip and bus on one node: `strip.2.FL`, `bus.a1.FR`, …).
//! The reconciler resolves them against the live [`GraphModel`], matches ports by
//! `audio.channel` (mono fans out to every input channel), creates missing
//! links through `link-factory`, and destroys removed ones by dropping the
//! proxies (our links don't linger, so proxy drop == link teardown).

use std::collections::{HashMap, HashSet};

use pipewire::core::CoreRc;
use pipewire::link::Link;
use pipewire::properties::properties;

use crate::registry::{GraphModel, PortDirection, PortInfo};

/// One end of a route: a node, optionally narrowed to ports whose `port.name`
/// starts with `port_prefix` (empty = every port of that direction).
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Endpoint {
    pub node: String,
    pub port_prefix: String,
}

impl Endpoint {
    pub fn node(node: &str) -> Self {
        Self { node: node.to_string(), port_prefix: String::new() }
    }
    pub fn ports(node: &str, port_prefix: &str) -> Self {
        Self { node: node.to_string(), port_prefix: port_prefix.to_string() }
    }
    fn matches(&self, port: &PortInfo) -> bool {
        port.name.starts_with(&self.port_prefix)
    }
}

type Route = (Endpoint, Endpoint);

#[derive(Default)]
pub struct LinkManager {
    desired: HashSet<Route>,
    /// (out node name, in node name, out port id, in port id) -> proxy
    held: HashMap<(String, String, u32, u32), Link>,
}

impl LinkManager {
    /// Node-to-node route (all ports).
    pub fn set_route(&mut self, output_node: &str, input_node: &str, enabled: bool) {
        self.set_endpoint_route(Endpoint::node(output_node), Endpoint::node(input_node), enabled);
    }

    /// Route between port groups (see [`Endpoint`]).
    pub fn set_endpoint_route(&mut self, output: Endpoint, input: Endpoint, enabled: bool) {
        let route = (output, input);
        if enabled {
            self.desired.insert(route);
        } else {
            self.desired.remove(&route);
        }
    }

    /// Drop every desired route whose input is `input` (e.g. a strip's old device).
    pub fn clear_routes_into(&mut self, input: &Endpoint) {
        self.desired.retain(|(_, i)| i != input);
    }

    /// Drop every desired route (profile switch: the new profile sets its own).
    /// Held links go at the next reconcile.
    pub fn clear_routes(&mut self) {
        self.desired.clear();
    }

    /// Drop every desired route whose output is `output` (e.g. an A bus's old target).
    pub fn clear_routes_from(&mut self, output: &Endpoint) {
        self.desired.retain(|(o, _)| o != output);
    }

    /// Keep only the desired routes `keep` accepts.
    pub fn retain_routes(&mut self, keep: impl FnMut(&Route) -> bool) {
        self.desired.retain(keep);
    }

    pub fn desired(&self) -> impl Iterator<Item = &Route> {
        self.desired.iter()
    }

    /// Bring actual links in line with desired routes. Call after any relevant
    /// registry change. Safe to call repeatedly; only diffs are applied, and
    /// stale links (e.g. from a port-arrival race) are torn down.
    pub fn reconcile(&mut self, core: &CoreRc, model: &GraphModel) {
        // Compute the full wanted set of (route, out port, in port).
        let mut wanted: HashMap<(String, String, u32, u32), (u32, u32)> = HashMap::new();
        for (out_ep, in_ep) in &self.desired {
            let (Some(out_node), Some(in_node)) = (model.node_by_name(&out_ep.node), model.node_by_name(&in_ep.node))
            else {
                continue; // node offline; retried on next reconcile
            };
            let outs: Vec<&PortInfo> = model
                .node_ports(out_node.id, PortDirection::Out)
                .into_iter()
                .filter(|p| out_ep.matches(p))
                .collect();
            let ins: Vec<&PortInfo> = model
                .node_ports(in_node.id, PortDirection::In)
                .into_iter()
                .filter(|p| in_ep.matches(p))
                .collect();
            for (op, ip) in pair_ports(&outs, &ins) {
                wanted.insert(
                    (out_ep.node.clone(), in_ep.node.clone(), op.id, ip.id),
                    (out_node.id, in_node.id),
                );
            }
        }

        // Destroy held links that are no longer wanted (route removed, or the
        // port pairing changed as ports settled). Dropping the proxy destroys
        // the link server-side.
        self.held.retain(|key, _| wanted.contains_key(key));

        // Create what's missing.
        for (key, (out_node, in_node)) in wanted {
            if self.held.contains_key(&key) || model.link_between(key.2, key.3).is_some() {
                continue;
            }
            let props = properties! {
                "link.output.node" => out_node.to_string(),
                "link.output.port" => key.2.to_string(),
                "link.input.node" => in_node.to_string(),
                "link.input.port" => key.3.to_string(),
                "object.linger" => "false",
            };
            match core.create_object::<Link>("link-factory", &props) {
                Ok(link) => {
                    tracing::debug!("linked {}:{} -> {}:{}", key.0, key.2, key.1, key.3);
                    self.held.insert(key, link);
                }
                Err(e) => tracing::warn!("link {} -> {} failed: {e}", key.0, key.1),
            }
        }
    }

    /// Forget proxies for links the server already removed (e.g. node died).
    pub fn prune_dead(&mut self, model: &GraphModel) {
        self.held.retain(|(.., op, ip), _| {
            // If both ports still exist, keep the proxy even if the Link global
            // hasn't appeared in the model yet (creation is async).
            model.ports.contains_key(op) && model.ports.contains_key(ip)
        });
    }
}

/// Channel-strict matching: FL→FL / FR→FR. Fallbacks, in order:
/// - no channel matched at all but both sides have ports (streams expose
///   `UNK` channels before format negotiation; a device in the "Pro Audio"
///   profile names its channels AUX0, AUX1 …): pair in channel order
///   ([`channel_order`]), not in global id order — global ids of a device's
///   ports need not follow its channels, and pairing by them crossed L/R;
/// - a *single* output port with no matching input channel (a true mono
///   source: MONO/AUX0) fans out to every input port;
/// - one side named positions, the other side `AUX<n>` with a different
///   count (a 5.1 bus into an 8-channel "Pro Audio" interface): the k-th
///   position in [`channel_order`] goes to `AUX<k>`, extra channels on
///   either side stay unlinked. AUX numbers are final names (unlike `UNK`),
///   so a port that has not arrived yet cannot shift the others.
///
/// Never fans out multi-port outputs — during port arrival a stereo node
/// briefly has one port, and fanning out then cross-links FL→FR.
/// Audio with audio, MIDI with MIDI (BUG-029): a JACK program such as Carla
/// has `events-in`/`events-out` beside `audio-in1/2`; counted together, two
/// send ports never matched its three inputs and nothing was linked.
fn pair_ports<'a>(outs: &[&'a PortInfo], ins: &[&'a PortInfo]) -> Vec<(&'a PortInfo, &'a PortInfo)> {
    let mut pairs = Vec::new();
    for midi in [false, true] {
        let o: Vec<&PortInfo> = outs.iter().copied().filter(|p| p.midi == midi).collect();
        let i: Vec<&PortInfo> = ins.iter().copied().filter(|p| p.midi == midi).collect();
        pairs.extend(match_ports(&o, &i));
    }
    pairs
}

fn match_ports<'a>(outs: &[&'a PortInfo], ins: &[&'a PortInfo]) -> Vec<(&'a PortInfo, &'a PortInfo)> {
    let mut pairs = Vec::new();
    for o in outs {
        let matched: Vec<_> = ins.iter().filter(|i| i.channel == o.channel).collect();
        if !matched.is_empty() {
            pairs.extend(matched.into_iter().map(|i| (*o, *i)));
        } else if outs.len() == 1 {
            pairs.extend(ins.iter().map(|i| (*o, *i)));
        }
    }
    if pairs.is_empty() && !outs.is_empty() && outs.len() == ins.len() {
        let mut outs = outs.to_vec();
        let mut ins = ins.to_vec();
        outs.sort_by_key(|p| channel_order(p));
        ins.sort_by_key(|p| channel_order(p));
        pairs.extend(outs.into_iter().zip(ins));
    } else if pairs.is_empty() && !outs.is_empty() && !ins.is_empty() {
        let aux = |p: &PortInfo| p.channel.strip_prefix("AUX").and_then(|n| n.parse::<usize>().ok());
        let named = |p: &PortInfo| p.channel != "UNK" && aux(p).is_none();
        let by_aux = |positions: &[&'a PortInfo], auxes: &[&'a PortInfo], out_is_aux: bool| {
            let mut positions = positions.to_vec();
            positions.sort_by_key(|p| channel_order(p));
            let mut v = Vec::new();
            for (k, p) in positions.into_iter().enumerate() {
                if let Some(a) = auxes.iter().find(|a| aux(a) == Some(k)) {
                    v.push(if out_is_aux { (*a, p) } else { (p, *a) });
                }
            }
            v
        };
        if ins.iter().all(|p| aux(p).is_some()) && outs.iter().all(|p| named(p)) {
            pairs = by_aux(outs, ins, false);
        } else if outs.iter().all(|p| aux(p).is_some()) && ins.iter().all(|p| named(p)) {
            pairs = by_aux(ins, outs, true);
        }
    }
    pairs
}

/// Sort key for pairing ports by position: known speaker positions in
/// PipeWire's layout order (FL, FR, FC, LFE, RL, RR, SL, SR, LFE2 — the
/// order of `ChannelLayout::positions`, so a 7.1 bus meets AUX0…AUX7 as
/// FL…SR; which AUX a real interface wires to which speaker is
/// [ungeprüft]), `AUX<n>` by n, then the node-local `port.id`, then the
/// global id (ports created in order, as before negotiation).
fn channel_order(p: &PortInfo) -> (u32, u32, u32) {
    const POSITIONS: [&str; 12] = ["MONO", "FL", "FR", "FC", "LFE", "RL", "RR", "SL", "SR", "LFE2", "FLC", "FRC"];
    let rank = match POSITIONS.iter().position(|c| *c == p.channel) {
        Some(i) => i as u32,
        None => p.channel.strip_prefix("AUX").and_then(|n| n.parse::<u32>().ok()).unwrap_or(u32::MAX),
    };
    (rank, p.index.unwrap_or(u32::MAX), p.id)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn port(id: u32, direction: PortDirection, channel: &str) -> PortInfo {
        PortInfo { id, node_id: 1, direction, channel: channel.into(), name: channel.into(), index: None, midi: false }
    }

    fn out(id: u32, channel: &str) -> PortInfo {
        port(id, PortDirection::Out, channel)
    }

    fn inp(id: u32, channel: &str) -> PortInfo {
        port(id, PortDirection::In, channel)
    }

    /// (out port id, in port id) pairs, sorted for stable comparison.
    fn pairs(outs: &[PortInfo], ins: &[PortInfo]) -> Vec<(u32, u32)> {
        let o: Vec<&PortInfo> = outs.iter().collect();
        let i: Vec<&PortInfo> = ins.iter().collect();
        let mut v: Vec<(u32, u32)> = match_ports(&o, &i).into_iter().map(|(a, b)| (a.id, b.id)).collect();
        v.sort_unstable();
        v
    }

    /// Arctis Nova 7 in the "Pro Audio" profile (unconfirmed which numbers it
    /// really gets): our FL/FR meet AUX0/AUX1 whose global ids run the other
    /// way. Left must still reach AUX0.
    #[test]
    fn aux_channels_pair_in_channel_order_not_by_global_id() {
        let outs = [out(10, "FL"), out(11, "FR")];
        let ins = [inp(20, "AUX1"), inp(21, "AUX0")];
        assert_eq!(pairs(&outs, &ins), vec![(10, 21), (11, 20)]);
        // More than ten: AUX10 after AUX9, not after AUX1.
        let outs: Vec<PortInfo> = (0..12).map(|n| out(100 + n, &format!("AUX{n}"))).collect();
        let ins: Vec<PortInfo> = (0..12).rev().map(|n| inp(300 - n, &format!("AUX{n}"))).collect();
        assert_eq!(pairs(&outs, &ins).len(), 12);
    }

    /// Unknown channels on one side: its node-local `port.id` decides, then
    /// the global id.
    #[test]
    fn unknown_channels_pair_by_port_index() {
        let mut a = inp(20, "UNK");
        let mut b = inp(21, "UNK");
        a.index = Some(1);
        b.index = Some(0);
        let outs = [out(10, "FL"), out(11, "FR")];
        assert_eq!(pairs(&outs, &[a, b]), vec![(10, 21), (11, 20)]);
        assert_eq!(pairs(&outs, &[inp(20, "UNK"), inp(21, "UNK")]), vec![(10, 20), (11, 21)]);
    }

    #[test]
    fn stereo_pairs_by_channel() {
        let outs = [out(10, "FL"), out(11, "FR")];
        let ins = [inp(20, "FL"), inp(21, "FR")];
        assert_eq!(pairs(&outs, &ins), vec![(10, 20), (11, 21)]);
    }

    /// Ports do not arrive in channel order; matching must not rely on it.
    #[test]
    fn channel_matching_ignores_port_order() {
        let outs = [out(10, "FR"), out(11, "FL")];
        let ins = [inp(20, "FL"), inp(21, "FR")];
        assert_eq!(pairs(&outs, &ins), vec![(10, 21), (11, 20)]);
    }

    #[test]
    fn true_mono_source_fans_out_to_every_input() {
        let outs = [out(10, "MONO")];
        let ins = [inp(20, "FL"), inp(21, "FR")];
        assert_eq!(pairs(&outs, &ins), vec![(10, 20), (10, 21)]);
    }

    /// REGRESSION: a stereo node briefly exposes a single port while its ports
    /// are still arriving. Fanning that port out would cross-link FL into FR
    /// and permanently mis-wire the strip. The channel match must win.
    #[test]
    fn half_arrived_stereo_output_does_not_fan_out() {
        let outs = [out(10, "FL")]; // FR has not appeared yet
        let ins = [inp(20, "FL"), inp(21, "FR")];
        assert_eq!(
            pairs(&outs, &ins),
            vec![(10, 20)],
            "FL must link only to FL; the missing FR link appears on a later reconcile"
        );
    }

    /// A meter tap's stream ports report channel UNK until the format is
    /// negotiated, while the node it taps already reports FL/FR. No channel
    /// matches, so the index fallback pairs them in port order — which is
    /// creation order, which is channel order.
    #[test]
    fn unmatched_channels_pair_by_index() {
        let outs = [out(10, "FL"), out(11, "FR")];
        let ins = [inp(20, "UNK"), inp(21, "UNK")];
        assert_eq!(pairs(&outs, &ins), vec![(10, 20), (11, 21)]);
    }

    /// A 5.1 bus into an 8-channel Pro Audio interface: positions in layout
    /// order onto AUX0…AUX5, even while some AUX ports are still missing;
    /// and the other way round (capture from AUX into a stereo strip).
    #[test]
    fn positions_meet_aux_by_number_whatever_the_counts() {
        let outs: Vec<PortInfo> =
            ["RR", "FL", "LFE", "FR", "RL", "FC"].iter().enumerate().map(|(i, c)| out(10 + i as u32, c)).collect();
        let ins: Vec<PortInfo> = (0..8).map(|n| inp(30 + n, &format!("AUX{n}"))).collect();
        // FL=11 FR=13 FC=15 LFE=12 RL=14 RR=10 → AUX0…AUX5 = 30…35
        assert_eq!(pairs(&outs, &ins), vec![(10, 35), (11, 30), (12, 33), (13, 31), (14, 34), (15, 32)]);
        // AUX2 not there yet: the others keep their place.
        let partial: Vec<PortInfo> = ins.iter().filter(|p| p.channel != "AUX2").cloned().collect();
        assert!(!pairs(&outs, &partial).contains(&(15, 32)));
        assert!(pairs(&outs, &partial).contains(&(12, 33)));
        // Capture: AUX0/AUX1 of a 4-channel interface into a stereo strip.
        let outs: Vec<PortInfo> = (0..4).map(|n| out(40 + n, &format!("AUX{n}"))).collect();
        let ins = [inp(50, "FR"), inp(51, "FL")];
        assert_eq!(pairs(&outs, &ins), vec![(40, 51), (41, 50)]);
        // UNK on the named side: no guess.
        assert!(pairs(&[out(10, "UNK"), out(11, "FL")], &ins_aux(3)).is_empty());
    }

    fn ins_aux(n: u32) -> Vec<PortInfo> {
        (0..n).map(|k| inp(60 + k, &format!("AUX{k}"))).collect()
    }

    /// Index fallback is only safe when the counts agree; guessing otherwise
    /// would silently mis-map channels.
    #[test]
    fn index_fallback_requires_equal_counts() {
        let outs = [out(10, "FL"), out(11, "FR")];
        let ins = [inp(20, "UNK"), inp(21, "UNK"), inp(22, "UNK")];
        assert!(pairs(&outs, &ins).is_empty());
    }

    /// SHARP EDGE, documented deliberately: when BOTH sides are still
    /// pre-negotiation, "UNK" compares equal to "UNK", so every output matches
    /// every input and the index fallback below is never reached — the result
    /// is a full cross-product, not index pairing.
    ///
    /// This heals on the next reconcile once the formats settle (the reconciler
    /// diffs a full wanted-set and drops the extra links), so it is a transient
    /// rather than a stuck mis-wiring. It is asserted here so the behaviour
    /// cannot change silently.
    #[test]
    fn both_sides_unknown_cross_links_until_formats_settle() {
        let outs = [out(10, "UNK"), out(11, "UNK")];
        let ins = [inp(20, "UNK"), inp(21, "UNK")];
        assert_eq!(pairs(&outs, &ins), vec![(10, 20), (10, 21), (11, 20), (11, 21)]);
    }

    #[test]
    fn no_inputs_yields_no_links() {
        assert!(pairs(&[out(10, "FL")], &[]).is_empty());
        assert!(pairs(&[], &[inp(20, "FL")]).is_empty());
    }

    /// Two strips feeding one bus is the normal mixing case: each strip's FL
    /// lands on the same bus FL input.
    #[test]
    fn many_outputs_may_share_one_input_channel() {
        let outs = [out(10, "FL")];
        let ins = [inp(20, "FL")];
        assert_eq!(pairs(&outs, &ins), vec![(10, 20)]);
    }

    #[test]
    fn set_route_toggles_desired_state() {
        let mut lm = LinkManager::default();
        lm.set_route("a.out", "b.in", true);
        assert_eq!(lm.desired().count(), 1);
        // Re-enabling is idempotent, not additive.
        lm.set_route("a.out", "b.in", true);
        assert_eq!(lm.desired().count(), 1);
        lm.set_route("a.out", "b.in", false);
        assert_eq!(lm.desired().count(), 0);
    }

    /// The single-node mixer has every strip's inputs on one node. A route into
    /// `strip.2.*` must only touch those ports; channel matching across the
    /// whole node would wire the device into every strip at once.
    #[test]
    fn port_prefix_narrows_a_route_to_one_port_group() {
        let engine_in = [
            PortInfo { id: 20, node_id: 2, direction: PortDirection::In, channel: "FL".into(), name: "strip.1.FL".into(), index: None, midi: false },
            PortInfo { id: 21, node_id: 2, direction: PortDirection::In, channel: "FR".into(), name: "strip.1.FR".into(), index: None, midi: false },
            PortInfo { id: 22, node_id: 2, direction: PortDirection::In, channel: "FL".into(), name: "strip.2.FL".into(), index: None, midi: false },
            PortInfo { id: 23, node_id: 2, direction: PortDirection::In, channel: "FR".into(), name: "strip.2.FR".into(), index: None, midi: false },
        ];
        let ep = Endpoint::ports("lm.engine", "strip.2.");
        let ins: Vec<&PortInfo> = engine_in.iter().filter(|p| ep.matches(p)).collect();
        let outs = [out(10, "FL"), out(11, "FR")];
        let o: Vec<&PortInfo> = outs.iter().collect();
        let mut v: Vec<(u32, u32)> = match_ports(&o, &ins).into_iter().map(|(a, b)| (a.id, b.id)).collect();
        v.sort_unstable();
        assert_eq!(v, vec![(10, 22), (11, 23)]);
        // "strip.1" must not swallow "strip.10.*": the prefix carries the dot.
        let p10 = PortInfo { id: 30, node_id: 2, direction: PortDirection::In, channel: "FL".into(), name: "strip.10.FL".into(), index: None, midi: false };
        assert!(!Endpoint::ports("lm.engine", "strip.1.").matches(&p10));
    }

    #[test]
    fn clearing_routes_into_an_endpoint_keeps_the_others() {
        let mut lm = LinkManager::default();
        let s2 = Endpoint::ports("lm.engine", "strip.2.");
        lm.set_endpoint_route(Endpoint::node("alsa_input.old"), s2.clone(), true);
        lm.set_endpoint_route(Endpoint::node("lm.strip.3"), Endpoint::ports("lm.engine", "strip.3."), true);
        lm.clear_routes_into(&s2);
        assert_eq!(lm.desired().count(), 1);
        assert!(lm.desired().all(|(o, _)| o.node == "lm.strip.3"));
    }

    #[test]
    fn a_program_s_midi_ports_do_not_spoil_the_audio_pairing() {
        // Carla über pipewire-jack: audio-in1/2 ohne Position plus events-in.
        let jack = |id: u32, dir: PortDirection, name: &str, midi: bool| PortInfo {
            id,
            node_id: 2,
            direction: dir,
            channel: "UNK".into(),
            name: name.into(),
            index: None,
            midi,
        };
        let send = [port(1, PortDirection::Out, "FL"), port(2, PortDirection::Out, "FR")];
        let carla_in = [jack(10, PortDirection::In, "audio-in1", false), jack(11, PortDirection::In, "audio-in2", false), jack(12, PortDirection::In, "events-in", true)];
        let outs: Vec<&PortInfo> = send.iter().collect();
        let ins: Vec<&PortInfo> = carla_in.iter().collect();
        assert!(match_ports(&outs, &ins).is_empty(), "the old pairing found nothing");
        let ids: Vec<(u32, u32)> = pair_ports(&outs, &ins).iter().map(|(o, i)| (o.id, i.id)).collect();
        assert_eq!(ids, vec![(1, 10), (2, 11)]);
        // Rückweg: audio-out1/2 + events-out → zwei Return-Ports.
        let carla_out = [jack(20, PortDirection::Out, "audio-out1", false), jack(21, PortDirection::Out, "audio-out2", false), jack(22, PortDirection::Out, "events-out", true)];
        let ret = [port(30, PortDirection::In, "FL"), port(31, PortDirection::In, "FR")];
        let outs: Vec<&PortInfo> = carla_out.iter().collect();
        let ins: Vec<&PortInfo> = ret.iter().collect();
        let ids: Vec<(u32, u32)> = pair_ports(&outs, &ins).iter().map(|(o, i)| (o.id, i.id)).collect();
        assert_eq!(ids, vec![(20, 30), (21, 31)]);
        // MIDI mit MIDI bleibt möglich.
        let m_out = [jack(40, PortDirection::Out, "capture", true)];
        let m_in = [jack(41, PortDirection::In, "in.0.midi", true)];
        let ids: Vec<(u32, u32)> = pair_ports(&m_out.iter().collect::<Vec<_>>(), &m_in.iter().collect::<Vec<_>>()).iter().map(|(o, i)| (o.id, i.id)).collect();
        assert_eq!(ids, vec![(40, 41)]);
    }

    #[test]
    fn routes_are_directional() {
        let mut lm = LinkManager::default();
        lm.set_route("a.out", "b.in", true);
        lm.set_route("b.in", "a.out", true);
        assert_eq!(lm.desired().count(), 2, "reversed pair is a distinct route");
    }
}
