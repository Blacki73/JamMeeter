//! MIDI control (docs/PlanMidiLearn.md): what a binding connects and how a
//! 7-bit MIDI value maps onto a control's range. Bindings belong to the
//! profile (`MidiConfig`), saved in TOML like this:
//!
//! ```toml
//! [[midi.bindings]]
//! device = "Oxygen Pro 49: USB MIDI"
//! source = { kind = "cc", channel = 0, number = 7 }
//! control = "gain"
//! strip = 1
//! mode = "absolute"
//! ```

use serde::{Deserialize, Serialize};

use crate::{BusId, StripId, Target};

/// Kind of MIDI message a binding listens to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MidiKind {
    /// Control change: faders, knobs, many buttons.
    Cc,
    /// Note on/off: keys and pads.
    Note,
}

/// One controller element: message kind, MIDI channel (0–15, shown as 1–16)
/// and CC or note number (0–127).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MidiSource {
    pub kind: MidiKind,
    pub channel: u8,
    pub number: u8,
}

impl MidiSource {
    /// Short label as shown on a bound control: "CC 7", "N 36" (channel 1 is
    /// the usual case and left out; others add "/ch").
    pub fn short_label(&self) -> String {
        let kind = match self.kind {
            MidiKind::Cc => "CC",
            MidiKind::Note => "N",
        };
        if self.channel == 0 {
            format!("{kind} {}", self.number)
        } else {
            format!("{kind} {}/{}", self.number, self.channel + 1)
        }
    }
}

/// What a binding moves. Switches toggle or follow, the others are
/// continuous; see [`MidiControl::is_switch`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MidiControl {
    /// Fader of a strip or a bus (dB, fader taper).
    Gain,
    /// M of a strip or a bus.
    Mute,
    /// S of a strip.
    Solo,
    /// Route button of a strip to `bus` (A1 … B4).
    Route,
    /// SYNC of a strip.
    Sync,
    /// GATE knob of a strip: threshold.
    GateThreshold,
    /// GATE knob of a strip: on/off.
    GateOn,
    /// COMP knob of a strip: threshold.
    CompThreshold,
    /// COMP knob of a strip: on/off.
    CompOn,
    /// EQ button of a strip.
    EqOn,
    /// DYN button of a strip (gate and compressor together).
    DynOn,
    /// FX button of a strip (on = plugin chain runs, not bypassed).
    FxOn,
    /// LIM knob of a bus: threshold.
    LimiterThreshold,
    /// LIM knob of a bus: on/off.
    LimiterOn,
    /// DELAY knob of an A bus (extra delay, ms).
    ExtraDelay,
}

/// What a control sits on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MidiScope {
    /// A strip or a bus (fader, mute).
    Either,
    Strip,
    Bus,
    /// A strip and a bus (route button).
    StripAndBus,
}

/// Range and curve of a continuous control.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum MidiRange {
    /// The on-screen fader's taper, [`FADER_MIN_DB`] … [`FADER_MAX_DB`].
    Fader,
    /// Straight line from `min` to `max` (the knobs' default taper).
    Linear { min: f32, max: f32 },
    /// Zero in the middle (value 64), each half quadratic like the DELAY
    /// knob: fine around zero, coarse towards the ends.
    Bipolar { min: f32, max: f32 },
}

/// Range of the GATE knob (threshold, dB).
pub const GATE_THRESHOLD_RANGE: (f32, f32) = (-70.0, 0.0);
/// Range of the COMP knob (threshold, dB).
pub const COMP_THRESHOLD_RANGE: (f32, f32) = (-60.0, 0.0);
/// Range of the LIM knob (threshold, dB).
pub const LIMITER_THRESHOLD_RANGE: (f32, f32) = (-12.0, 0.0);
/// Range of a bus's extra delay (ms), as the engine limits it.
pub const EXTRA_DELAY_RANGE: (f32, f32) = (-500.0, 1500.0);

impl MidiControl {
    pub const ALL: [MidiControl; 15] = [
        MidiControl::Gain,
        MidiControl::Mute,
        MidiControl::Solo,
        MidiControl::Route,
        MidiControl::Sync,
        MidiControl::GateThreshold,
        MidiControl::GateOn,
        MidiControl::CompThreshold,
        MidiControl::CompOn,
        MidiControl::EqOn,
        MidiControl::DynOn,
        MidiControl::FxOn,
        MidiControl::LimiterThreshold,
        MidiControl::LimiterOn,
        MidiControl::ExtraDelay,
    ];

    /// On/off controls (buttons) as opposed to faders and knobs.
    pub fn is_switch(self) -> bool {
        self.range().is_none()
    }

    /// Range of a continuous control; `None` for switches.
    pub fn range(self) -> Option<MidiRange> {
        let linear = |(min, max): (f32, f32)| Some(MidiRange::Linear { min, max });
        match self {
            MidiControl::Gain => Some(MidiRange::Fader),
            MidiControl::GateThreshold => linear(GATE_THRESHOLD_RANGE),
            MidiControl::CompThreshold => linear(COMP_THRESHOLD_RANGE),
            MidiControl::LimiterThreshold => linear(LIMITER_THRESHOLD_RANGE),
            MidiControl::ExtraDelay => {
                let (min, max) = EXTRA_DELAY_RANGE;
                Some(MidiRange::Bipolar { min, max })
            }
            MidiControl::Mute
            | MidiControl::Solo
            | MidiControl::Route
            | MidiControl::Sync
            | MidiControl::GateOn
            | MidiControl::CompOn
            | MidiControl::EqOn
            | MidiControl::DynOn
            | MidiControl::FxOn
            | MidiControl::LimiterOn => None,
        }
    }

    pub fn scope(self) -> MidiScope {
        match self {
            MidiControl::Gain | MidiControl::Mute => MidiScope::Either,
            MidiControl::Route => MidiScope::StripAndBus,
            MidiControl::LimiterThreshold | MidiControl::LimiterOn | MidiControl::ExtraDelay => {
                MidiScope::Bus
            }
            _ => MidiScope::Strip,
        }
    }

    /// The mode a newly learned binding gets: switches toggle, the rest
    /// follows the controller.
    pub fn default_mode(self) -> MidiMode {
        if self.is_switch() { MidiMode::Toggle } else { MidiMode::Absolute }
    }
}

/// A control's value: level for faders and knobs (dB, ms), state for buttons.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ControlValue {
    Level(f32),
    Switch(bool),
}

/// How incoming values act on the control.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MidiMode {
    /// The control follows the value (switches: on from 64 up).
    #[default]
    Absolute,
    /// Every press (note on, CC rising to 64 or above) flips a switch.
    Toggle,
    /// A switch is on while the key or button is held.
    Momentary,
}

/// The control a binding moves: which one, on which strip and/or bus.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MidiTarget {
    pub control: MidiControl,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub strip: Option<StripId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bus: Option<BusId>,
}

impl MidiTarget {
    pub fn strip(control: MidiControl, strip: StripId) -> Self {
        Self { control, strip: Some(strip), bus: None }
    }

    pub fn bus(control: MidiControl, bus: BusId) -> Self {
        Self { control, strip: None, bus: Some(bus) }
    }

    pub fn route(strip: StripId, bus: BusId) -> Self {
        Self { control: MidiControl::Route, strip: Some(strip), bus: Some(bus) }
    }

    /// For a control on a strip or a bus ([`MidiScope::Either`]).
    pub fn on(control: MidiControl, target: Target) -> Self {
        match target {
            Target::Strip { strip } => Self::strip(control, strip),
            Target::Bus { bus } => Self::bus(control, bus),
        }
    }

    /// Strip or bus of an [`MidiScope::Either`] control.
    pub fn target(&self) -> Option<Target> {
        match (self.strip, self.bus) {
            (Some(strip), None) => Some(Target::Strip { strip }),
            (None, Some(bus)) => Some(Target::Bus { bus }),
            _ => None,
        }
    }

    /// Strip and bus fit the control (a profile edited by hand may not).
    pub fn is_valid(&self) -> bool {
        match self.control.scope() {
            MidiScope::Either => self.strip.is_some() != self.bus.is_some(),
            MidiScope::Strip => self.strip.is_some() && self.bus.is_none(),
            MidiScope::Bus => self.strip.is_none() && self.bus.is_some(),
            MidiScope::StripAndBus => self.strip.is_some() && self.bus.is_some(),
        }
    }

    /// Whether the control sits on this strip (removing the strip drops it).
    pub fn uses_strip(&self, strip: StripId) -> bool {
        self.strip == Some(strip)
    }

    /// Whether the control sits on, or routes to, this bus.
    pub fn uses_bus(&self, bus: BusId) -> bool {
        self.bus == Some(bus)
    }
}

/// One learned connection: a controller element moves a control.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MidiBinding {
    /// Device (port name without " (capture)", e.g. "Oxygen Pro 49: USB
    /// MIDI"); `None` = any device.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub device: Option<String>,
    pub source: MidiSource,
    #[serde(flatten)]
    pub target: MidiTarget,
    #[serde(default)]
    pub mode: MidiMode,
}

impl MidiBinding {
    /// Whether a message from `device` on `source` triggers this binding.
    pub fn matches(&self, device: &str, source: &MidiSource) -> bool {
        self.source == *source && self.device.as_deref().is_none_or(|d| d == device)
    }
}

/// The profile's MIDI settings.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct MidiConfig {
    pub bindings: Vec<MidiBinding>,
    /// A fader or knob without a motor takes over only once it reaches the
    /// control's current value, so the level does not jump.
    pub soft_takeover: bool,
}

impl Default for MidiConfig {
    fn default() -> Self {
        Self { bindings: Vec::new(), soft_takeover: true }
    }
}

impl MidiConfig {
    /// Adds a learned binding. A controller element moves one control only:
    /// an existing binding of the same device and source is replaced.
    pub fn learn(&mut self, binding: MidiBinding) {
        self.bindings.retain(|b| !(b.device == binding.device && b.source == binding.source));
        self.bindings.push(binding);
    }

    /// Drops every binding on a removed strip.
    pub fn remove_strip(&mut self, strip: StripId) {
        self.bindings.retain(|b| !b.target.uses_strip(strip));
    }

    /// Drops every binding on, or routing to, a removed bus.
    pub fn remove_bus(&mut self, bus: BusId) {
        self.bindings.retain(|b| !b.target.uses_bus(bus));
    }

    /// Drops bindings that do not fit (hand-edited profile, removed strip or
    /// bus); returns how many.
    pub fn sanitize(&mut self, strips: &[StripId], buses: &[BusId]) -> usize {
        let before = self.bindings.len();
        self.bindings.retain(|b| {
            b.source.channel < 16
                && b.source.number < 128
                && b.target.is_valid()
                && b.target.strip.is_none_or(|s| strips.contains(&s))
                && b.target.bus.is_none_or(|bus| buses.contains(&bus))
        });
        before - self.bindings.len()
    }
}

// ---- fader taper (shared by the GUI fader and MIDI) ------------------------

/// Bottom of the fader: dB at position 0 (the GUI fader stops here).
pub const FADER_MIN_DB: f32 = -72.0;
/// Top of the fader.
pub const FADER_MAX_DB: f32 = 12.0;

/// Piecewise-linear audio taper: about 55 % of the travel covers −12…+12 dB.
const BREAKPOINTS: [(f32, f32); 6] =
    [(0.0, -72.0), (0.08, -50.0), (0.30, -30.0), (0.55, -12.0), (0.78, 0.0), (1.0, 12.0)];

/// Normalized fader position (0..=1) to dB; 0 is −∞.
pub fn pos_to_db(mut position: f32) -> f32 {
    if position <= 0.0 {
        return f32::NEG_INFINITY;
    }
    position = position.min(1.0);
    for pair in BREAKPOINTS.windows(2) {
        let (p0, d0) = pair[0];
        let (p1, d1) = pair[1];
        if position <= p1 {
            return d0 + ((d1 - d0) * (position - p0)) / (p1 - p0);
        }
    }
    FADER_MAX_DB
}

/// dB to a normalized fader position (0..=1).
pub fn db_to_pos(db: f32) -> f32 {
    if db == f32::NEG_INFINITY || db <= FADER_MIN_DB {
        return 0.0;
    }
    let db = db.min(FADER_MAX_DB);
    for pair in BREAKPOINTS.windows(2) {
        let (p0, d0) = pair[0];
        let (p1, d1) = pair[1];
        if db <= d1 {
            return p0 + ((p1 - p0) * (db - d0)) / (d1 - d0);
        }
    }
    1.0
}

// ---- 7-bit values ↔ control values ----------------------------------------

impl MidiRange {
    /// Control value for a normalized position `t` (0..=1).
    pub fn value_at(self, t: f32) -> f32 {
        let t = t.clamp(0.0, 1.0);
        match self {
            MidiRange::Fader => pos_to_db(t).max(FADER_MIN_DB),
            MidiRange::Linear { min, max } => min + (max - min) * t,
            MidiRange::Bipolar { min, max } => {
                let u = (t - 0.5).abs() * 2.0;
                if t >= 0.5 { max * u * u } else { min * u * u }
            }
        }
    }

    /// Normalized position (0..=1) of a control value.
    pub fn position_of(self, value: f32) -> f32 {
        match self {
            MidiRange::Fader => db_to_pos(value),
            MidiRange::Linear { min, max } => ((value - min) / (max - min)).clamp(0.0, 1.0),
            MidiRange::Bipolar { min, max } => {
                if value >= 0.0 {
                    0.5 + 0.5 * (value / max).clamp(0.0, 1.0).sqrt()
                } else {
                    0.5 - 0.5 * (value / min).clamp(0.0, 1.0).sqrt()
                }
            }
        }
    }

    /// Normalized position of a 7-bit MIDI value. [`MidiRange::Bipolar`]
    /// puts 64 exactly in the middle (zero), the other ranges spread 0…127
    /// evenly.
    pub fn position_of_midi(self, value: u8) -> f32 {
        let v = value.min(127) as f32;
        match self {
            MidiRange::Bipolar { .. } => {
                if v < 64.0 { v / 128.0 } else { 0.5 + (v - 64.0) / 126.0 }
            }
            _ => v / 127.0,
        }
    }

    /// Control value of a 7-bit MIDI value.
    pub fn value_of_midi(self, value: u8) -> f32 {
        self.value_at(self.position_of_midi(value))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cc(number: u8) -> MidiSource {
        MidiSource { kind: MidiKind::Cc, channel: 0, number }
    }

    fn binding(device: Option<&str>, source: MidiSource, target: MidiTarget) -> MidiBinding {
        MidiBinding { device: device.map(Into::into), source, target, mode: target.control.default_mode() }
    }

    /// The saved form: flat keys, camelCase, strip/bus only where used.
    #[test]
    fn binding_serializes_flat_and_camel_case() {
        let b = binding(Some("Oxygen Pro 49: USB MIDI"), cc(7), MidiTarget::strip(MidiControl::GateThreshold, 1));
        let json = serde_json::to_value(&b).unwrap();
        assert_eq!(
            json,
            serde_json::json!({
                "device": "Oxygen Pro 49: USB MIDI",
                "source": { "kind": "cc", "channel": 0, "number": 7 },
                "control": "gateThreshold",
                "strip": 1,
                "mode": "absolute"
            })
        );
        let back: MidiBinding = serde_json::from_value(json).unwrap();
        assert_eq!(back, b);

        let route = binding(None, MidiSource { kind: MidiKind::Note, channel: 9, number: 36 }, MidiTarget::route(2, BusId::B1));
        let json = serde_json::to_value(&route).unwrap();
        assert_eq!(json["bus"], "B1");
        assert_eq!(json["mode"], "toggle");
        assert!(json.get("device").is_none(), "any device: no key");
        assert_eq!(serde_json::from_value::<MidiBinding>(json).unwrap(), route);
    }

    /// Missing fields in an older or hand-written profile get defaults.
    #[test]
    fn config_defaults() {
        let c: MidiConfig = serde_json::from_str("{}").unwrap();
        assert!(c.bindings.is_empty());
        assert!(c.soft_takeover, "soft takeover is on by default");
        let b: MidiBinding = serde_json::from_value(serde_json::json!({
            "source": { "kind": "note", "channel": 0, "number": 40 },
            "control": "mute", "bus": "A1"
        }))
        .unwrap();
        assert_eq!(b.mode, MidiMode::Absolute);
        assert_eq!(b.target, MidiTarget::bus(MidiControl::Mute, BusId::A1));
    }

    #[test]
    fn learning_a_used_source_moves_it() {
        let mut c = MidiConfig::default();
        let dev = Some("Pad");
        c.learn(binding(dev, cc(7), MidiTarget::strip(MidiControl::Gain, 1)));
        c.learn(binding(dev, cc(8), MidiTarget::strip(MidiControl::Gain, 1))); // second source, same control
        c.learn(binding(Some("Other"), cc(7), MidiTarget::strip(MidiControl::Mute, 1)));
        assert_eq!(c.bindings.len(), 3, "one control may have several sources; devices differ");
        c.learn(binding(dev, cc(7), MidiTarget::strip(MidiControl::Gain, 2)));
        assert_eq!(c.bindings.len(), 3);
        let moved: Vec<_> = c.bindings.iter().filter(|b| b.source == cc(7) && b.device.as_deref() == dev).collect();
        assert_eq!(moved.len(), 1);
        assert_eq!(moved[0].target, MidiTarget::strip(MidiControl::Gain, 2));
    }

    #[test]
    fn matching_by_device() {
        let any = binding(None, cc(7), MidiTarget::strip(MidiControl::Gain, 1));
        let one = binding(Some("Pad"), cc(7), MidiTarget::strip(MidiControl::Gain, 1));
        assert!(any.matches("Pad", &cc(7)) && any.matches("Keys", &cc(7)));
        assert!(one.matches("Pad", &cc(7)));
        assert!(!one.matches("Keys", &cc(7)));
        assert!(!one.matches("Pad", &cc(8)));
        let ch2 = MidiSource { channel: 1, ..cc(7) };
        assert!(!one.matches("Pad", &ch2), "other MIDI channel");
    }

    #[test]
    fn removing_strips_and_buses_drops_their_bindings() {
        let mut c = MidiConfig::default();
        c.learn(binding(None, cc(1), MidiTarget::strip(MidiControl::Gain, 1)));
        c.learn(binding(None, cc(2), MidiTarget::route(1, BusId::A2)));
        c.learn(binding(None, cc(3), MidiTarget::route(2, BusId::A2)));
        c.learn(binding(None, cc(4), MidiTarget::bus(MidiControl::Gain, BusId::A2)));
        c.learn(binding(None, cc(5), MidiTarget::strip(MidiControl::Mute, 2)));
        c.remove_bus(BusId::A2);
        assert_eq!(c.bindings.iter().map(|b| b.source.number).collect::<Vec<_>>(), [1, 5]);
        c.remove_strip(1);
        assert_eq!(c.bindings.iter().map(|b| b.source.number).collect::<Vec<_>>(), [5]);
    }

    #[test]
    fn sanitize_drops_what_does_not_fit() {
        let mut c = MidiConfig::default();
        let ok = binding(None, cc(1), MidiTarget::strip(MidiControl::Gain, 1));
        c.bindings = vec![
            ok.clone(),
            binding(None, cc(2), MidiTarget::strip(MidiControl::Gain, 9)), // strip missing
            binding(None, cc(3), MidiTarget::bus(MidiControl::Gain, BusId::B2)), // bus missing
            binding(None, cc(4), MidiTarget::strip(MidiControl::LimiterOn, 1)), // limiter is on buses
            binding(None, cc(5), MidiTarget { control: MidiControl::Route, strip: Some(1), bus: None }),
            binding(None, MidiSource { channel: 16, ..cc(6) }, MidiTarget::strip(MidiControl::Mute, 1)),
            binding(None, cc(200), MidiTarget::strip(MidiControl::Mute, 1)),
        ];
        assert_eq!(c.sanitize(&[1], &[BusId::A1]), 6);
        assert_eq!(c.bindings, [ok]);
    }

    #[test]
    fn scopes_ranges_and_modes_fit_together() {
        for control in MidiControl::ALL {
            assert_eq!(control.is_switch(), control.default_mode() == MidiMode::Toggle, "{control:?}");
            let target = match control.scope() {
                MidiScope::Either | MidiScope::Strip => MidiTarget::strip(control, 1),
                MidiScope::Bus => MidiTarget::bus(control, BusId::A1),
                MidiScope::StripAndBus => MidiTarget::route(1, BusId::A1),
            };
            assert!(target.is_valid(), "{control:?}");
        }
        assert!(MidiTarget::bus(MidiControl::Gain, BusId::A1).is_valid(), "bus fader");
        assert!(!MidiTarget::bus(MidiControl::Solo, BusId::A1).is_valid(), "buses have no solo");
        assert_eq!(MidiTarget::bus(MidiControl::Mute, BusId::B2).target(), Some(Target::Bus { bus: BusId::B2 }));
    }

    #[test]
    fn fader_values_span_the_fader() {
        let r = MidiControl::Gain.range().unwrap();
        assert_eq!(r.value_of_midi(0), FADER_MIN_DB, "bottom: the fader's lowest value, not −∞");
        assert_eq!(r.value_of_midi(127), FADER_MAX_DB);
        // 0 dB sits at 78 % of the travel, like on screen: CC 99 is just below.
        let zero = (0.78f32 * 127.0).round() as u8;
        assert_eq!(zero, 99);
        assert!(r.value_of_midi(zero).abs() < 0.2, "{}", r.value_of_midi(zero));
        // Finer steps around 0 dB than at the bottom.
        let step_top = r.value_of_midi(100) - r.value_of_midi(99);
        let step_low = r.value_of_midi(6) - r.value_of_midi(5);
        assert!(step_top < 0.5 && step_low > 1.5, "{step_top} {step_low}");
    }

    #[test]
    fn knob_values() {
        let gate = MidiControl::GateThreshold.range().unwrap();
        assert_eq!((gate.value_of_midi(0), gate.value_of_midi(127)), GATE_THRESHOLD_RANGE);
        let lim = MidiControl::LimiterThreshold.range().unwrap();
        assert_eq!((lim.value_of_midi(0), lim.value_of_midi(127)), LIMITER_THRESHOLD_RANGE);
        let delay = MidiControl::ExtraDelay.range().unwrap();
        assert_eq!(delay.value_of_midi(64), 0.0, "64 is exactly zero delay");
        assert_eq!(delay.value_of_midi(0), EXTRA_DELAY_RANGE.0);
        assert_eq!(delay.value_of_midi(127), EXTRA_DELAY_RANGE.1);
        assert!(delay.value_of_midi(65) > 0.0 && delay.value_of_midi(65) < 1.0, "fine around zero");
        assert!(delay.value_of_midi(63) < 0.0);
    }

    #[test]
    fn positions_round_trip() {
        for range in [
            MidiRange::Fader,
            MidiControl::CompThreshold.range().unwrap(),
            MidiControl::ExtraDelay.range().unwrap(),
        ] {
            for i in 1..=100 {
                let t = i as f32 / 100.0;
                let back = range.position_of(range.value_at(t));
                assert!((back - t).abs() < 1e-4, "{range:?} {t} → {back}");
            }
        }
    }

    #[test]
    fn short_labels() {
        assert_eq!(cc(7).short_label(), "CC 7");
        assert_eq!(MidiSource { kind: MidiKind::Note, channel: 9, number: 36 }.short_label(), "N 36/10");
    }
}
