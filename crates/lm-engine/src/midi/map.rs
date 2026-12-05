//! Incoming messages → control changes, per the profile's bindings.
//!
//! Pure logic: the engine asks [`Mapper::handle`] what to change and applies
//! the result as it applies the equivalent `EngineCommand`s.
//!
//! - Continuous controls (faders, knobs) follow CC values through the
//!   control's range ([`lm_protocol::midi::MidiRange`]). With soft takeover
//!   a controller takes over only once it reaches the control's current
//!   position (or crosses it), so the level does not jump when the hardware
//!   stands elsewhere. A change from elsewhere (mouse, profile) releases it
//!   again.
//! - Switches react to presses: a note on, or a CC rising to 64 or above,
//!   and the matching release. `Toggle` flips on every press, `Momentary`
//!   is on while held, `Absolute` follows the CC value (≥ 64 = on).

use std::collections::HashMap;

use lm_protocol::{MidiConfig, MidiMode, MidiSource, MidiTarget};

use super::parse::MidiEvent;

/// A control's value: level for faders and knobs (dB, ms), state for buttons.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ControlValue {
    Level(f32),
    Switch(bool),
}

/// Positions closer than this count as "reached" for soft takeover: one and
/// a half 7-bit steps.
const TAKEOVER_TOLERANCE: f32 = 1.5 / 127.0;

/// Soft-takeover state of one binding.
#[derive(Debug, Default, Clone, Copy)]
struct Takeover {
    engaged: bool,
    /// The controller's previous position (crossing detection).
    last_pos: Option<f32>,
    /// The value this binding set last; if the control holds another one, it
    /// was moved from elsewhere and the controller has to catch up again.
    sent: Option<f32>,
}

type Key = (String, MidiSource);

/// Remembers what single messages cannot tell: the previous CC value of a
/// button (edges) and the takeover state of faders and knobs.
#[derive(Debug, Default)]
pub struct Mapper {
    last_cc: HashMap<Key, u8>,
    takeover: HashMap<(Key, MidiTarget), Takeover>,
}

impl Mapper {
    /// Forgets all state (profile switch, bindings replaced).
    pub fn reset(&mut self) {
        self.last_cc.clear();
        self.takeover.clear();
    }

    /// The changes one message from `device` causes. `current` gives a
    /// control's present value (`None`: the control does not exist, e.g. a
    /// strip that is gone; its bindings then do nothing).
    pub fn handle(
        &mut self,
        config: &MidiConfig,
        device: &str,
        event: &MidiEvent,
        current: impl Fn(&MidiTarget) -> Option<ControlValue>,
    ) -> Vec<(MidiTarget, ControlValue)> {
        let source = event.source();
        let key: Key = (device.to_owned(), source);
        let previous_cc = match event {
            MidiEvent::Cc { value, .. } => self.last_cc.insert(key.clone(), *value),
            _ => None,
        };
        let mut changes = Vec::new();
        for b in config.bindings.iter().filter(|b| b.matches(device, &source)) {
            let Some(now) = current(&b.target) else { continue };
            let change = match b.target.control.range() {
                Some(range) => {
                    let MidiEvent::Cc { value, .. } = *event else { continue };
                    let pos = range.position_of_midi(value);
                    let ControlValue::Level(cur) = now else { continue };
                    let new = range.value_at(pos);
                    if config.soft_takeover {
                        let t = self.takeover.entry((key.clone(), b.target)).or_default();
                        if t.sent.is_some_and(|s| (s - cur).abs() > 1e-3) {
                            t.engaged = false; // moved from elsewhere since
                        }
                        let cur_pos = range.position_of(cur);
                        let crossed = t.last_pos.is_some_and(|last| (last - cur_pos) * (pos - cur_pos) <= 0.0);
                        if !t.engaged && ((pos - cur_pos).abs() <= TAKEOVER_TOLERANCE || crossed) {
                            t.engaged = true;
                        }
                        t.last_pos = Some(pos);
                        if !t.engaged {
                            continue;
                        }
                        t.sent = Some(new);
                    }
                    ControlValue::Level(new)
                }
                None => {
                    let ControlValue::Switch(on) = now else { continue };
                    let (press, release) = match *event {
                        MidiEvent::NoteOn { .. } => (true, false),
                        MidiEvent::NoteOff { .. } => (false, true),
                        MidiEvent::Cc { value, .. } => {
                            let was = previous_cc.unwrap_or(0) >= 64;
                            let is = value >= 64;
                            if b.mode == MidiMode::Absolute {
                                // Follow the value; only a change of state counts.
                                if previous_cc.is_some() && was == is && on == is {
                                    continue;
                                }
                                changes.push((b.target, ControlValue::Switch(is)));
                                continue;
                            }
                            (is && !was, was && !is)
                        }
                    };
                    let next = match b.mode {
                        MidiMode::Toggle if press => !on,
                        MidiMode::Momentary | MidiMode::Absolute if press => true,
                        MidiMode::Momentary | MidiMode::Absolute if release => false,
                        _ => continue,
                    };
                    ControlValue::Switch(next)
                }
            };
            changes.push((b.target, change));
        }
        changes
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lm_protocol::{BusId, MidiBinding, MidiControl, MidiKind};
    use std::cell::Cell;

    const DEV: &str = "Oxygen Pro 49: USB MIDI";

    fn cc(number: u8, value: u8) -> MidiEvent {
        MidiEvent::Cc { channel: 0, number, value }
    }

    fn src(kind: MidiKind, number: u8) -> MidiSource {
        MidiSource { kind, channel: 0, number }
    }

    fn config(bindings: Vec<(MidiSource, MidiTarget, MidiMode)>, soft_takeover: bool) -> MidiConfig {
        MidiConfig {
            bindings: bindings
                .into_iter()
                .map(|(source, target, mode)| MidiBinding { device: Some(DEV.into()), source, target, mode })
                .collect(),
            soft_takeover,
        }
    }

    fn gain() -> MidiTarget {
        MidiTarget::strip(MidiControl::Gain, 1)
    }

    fn levels(changes: &[(MidiTarget, ControlValue)]) -> Vec<f32> {
        changes.iter().map(|(_, v)| if let ControlValue::Level(x) = v { *x } else { f32::NAN }).collect()
    }

    #[test]
    fn fader_follows_without_takeover() {
        let c = config(vec![(src(MidiKind::Cc, 7), gain(), MidiMode::Absolute)], false);
        let mut m = Mapper::default();
        let got = m.handle(&c, DEV, &cc(7, 127), |_| Some(ControlValue::Level(-30.0)));
        assert_eq!(got, [(gain(), ControlValue::Level(12.0))]);
        assert_eq!(levels(&m.handle(&c, DEV, &cc(7, 0), |_| Some(ControlValue::Level(12.0)))), [-72.0]);
    }

    #[test]
    fn other_devices_channels_and_numbers_do_nothing() {
        let c = config(vec![(src(MidiKind::Cc, 7), gain(), MidiMode::Absolute)], false);
        let mut m = Mapper::default();
        let level = |_: &MidiTarget| Some(ControlValue::Level(0.0));
        assert!(m.handle(&c, "Other", &cc(7, 10), level).is_empty());
        assert!(m.handle(&c, DEV, &cc(8, 10), level).is_empty());
        assert!(m.handle(&c, DEV, &MidiEvent::Cc { channel: 1, number: 7, value: 10 }, level).is_empty());
        assert!(m.handle(&c, DEV, &MidiEvent::NoteOn { channel: 0, note: 7, velocity: 10 }, level).is_empty());
        assert!(m.handle(&c, DEV, &cc(7, 10), |_| None).is_empty(), "control gone");
    }

    /// The fader stands at 0 dB (position 0.78), the hardware at the bottom:
    /// moving up does nothing until it reaches 0 dB, then it follows.
    #[test]
    fn soft_takeover_from_below() {
        let c = config(vec![(src(MidiKind::Cc, 7), gain(), MidiMode::Absolute)], true);
        let mut m = Mapper::default();
        let cur = Cell::new(0.0f32);
        let mut feed = |v: u8| {
            let got = m.handle(&c, DEV, &cc(7, v), |_| Some(ControlValue::Level(cur.get())));
            for (_, value) in &got {
                if let ControlValue::Level(x) = value {
                    cur.set(*x);
                }
            }
            got.len()
        };
        assert_eq!(feed(0), 0);
        assert_eq!(feed(40), 0);
        assert_eq!(feed(90), 0);
        assert_eq!(feed(100), 1, "crossed 0 dB (≈ 99): taken over");
        assert!(cur.get() > 0.0);
        assert_eq!(feed(60), 1, "follows from now on, also downwards");
        assert!(cur.get() < -12.0);
    }

    #[test]
    fn soft_takeover_from_above_and_when_close() {
        let c = config(vec![(src(MidiKind::Cc, 7), gain(), MidiMode::Absolute)], true);
        let mut m = Mapper::default();
        let level = |_: &MidiTarget| Some(ControlValue::Level(0.0));
        assert!(m.handle(&c, DEV, &cc(7, 127), level).is_empty());
        assert_eq!(m.handle(&c, DEV, &cc(7, 98), level).len(), 1, "crossed from above");

        let mut m = Mapper::default();
        assert_eq!(m.handle(&c, DEV, &cc(7, 99), level).len(), 1, "first value right at the fader");
    }

    /// The mouse moves the fader after the controller took over: the
    /// controller has to catch up again.
    #[test]
    fn soft_takeover_lets_go_after_a_change_from_elsewhere() {
        let c = config(vec![(src(MidiKind::Cc, 7), gain(), MidiMode::Absolute)], true);
        let mut m = Mapper::default();
        let at = |db: f32| move |_: &MidiTarget| Some(ControlValue::Level(db));
        let got = m.handle(&c, DEV, &cc(7, 99), at(0.0));
        let ControlValue::Level(sent) = got[0].1 else { panic!() };
        assert_eq!(m.handle(&c, DEV, &cc(7, 100), at(sent)).len(), 1, "still ours");
        assert!(m.handle(&c, DEV, &cc(7, 101), at(-40.0)).is_empty(), "mouse moved it to −40 dB");
        assert!(m.handle(&c, DEV, &cc(7, 80), at(-40.0)).is_empty());
        assert_eq!(m.handle(&c, DEV, &cc(7, 20), at(-40.0)).len(), 1, "crossed −40 dB again");
    }

    #[test]
    fn toggle_on_presses() {
        let mute = MidiTarget::strip(MidiControl::Mute, 1);
        let c = config(
            vec![(src(MidiKind::Note, 36), mute, MidiMode::Toggle), (src(MidiKind::Cc, 20), mute, MidiMode::Toggle)],
            true,
        );
        let mut m = Mapper::default();
        let off = |_: &MidiTarget| Some(ControlValue::Switch(false));
        let on = |_: &MidiTarget| Some(ControlValue::Switch(true));
        let note_on = MidiEvent::NoteOn { channel: 0, note: 36, velocity: 100 };
        let note_off = MidiEvent::NoteOff { channel: 0, note: 36 };
        assert_eq!(m.handle(&c, DEV, &note_on, off), [(mute, ControlValue::Switch(true))]);
        assert!(m.handle(&c, DEV, &note_off, on).is_empty(), "release does nothing");
        assert_eq!(m.handle(&c, DEV, &note_on, on), [(mute, ControlValue::Switch(false))]);
        // CC button: 127 on press, 0 on release; only the rising edge flips.
        assert_eq!(m.handle(&c, DEV, &cc(20, 127), off), [(mute, ControlValue::Switch(true))]);
        assert!(m.handle(&c, DEV, &cc(20, 127), on).is_empty(), "repeated value: no edge");
        assert!(m.handle(&c, DEV, &cc(20, 0), on).is_empty());
        assert_eq!(m.handle(&c, DEV, &cc(20, 100), on), [(mute, ControlValue::Switch(false))]);
    }

    #[test]
    fn momentary_while_held() {
        let route = MidiTarget::route(1, BusId::B1);
        let c = config(vec![(src(MidiKind::Note, 40), route, MidiMode::Momentary), (src(MidiKind::Cc, 21), route, MidiMode::Momentary)], true);
        let mut m = Mapper::default();
        let off = |_: &MidiTarget| Some(ControlValue::Switch(false));
        let on = |_: &MidiTarget| Some(ControlValue::Switch(true));
        assert_eq!(m.handle(&c, DEV, &MidiEvent::NoteOn { channel: 0, note: 40, velocity: 1 }, off), [(route, ControlValue::Switch(true))]);
        assert_eq!(m.handle(&c, DEV, &MidiEvent::NoteOff { channel: 0, note: 40 }, on), [(route, ControlValue::Switch(false))]);
        assert_eq!(m.handle(&c, DEV, &cc(21, 127), off), [(route, ControlValue::Switch(true))]);
        assert_eq!(m.handle(&c, DEV, &cc(21, 0), on), [(route, ControlValue::Switch(false))]);
    }

    #[test]
    fn absolute_switch_follows_the_cc_value() {
        let sync = MidiTarget::strip(MidiControl::Sync, 1);
        let c = config(vec![(src(MidiKind::Cc, 22), sync, MidiMode::Absolute)], true);
        let mut m = Mapper::default();
        let state = |s: bool| move |_: &MidiTarget| Some(ControlValue::Switch(s));
        assert_eq!(m.handle(&c, DEV, &cc(22, 0), state(true)), [(sync, ControlValue::Switch(false))], "first value sets the state");
        assert!(m.handle(&c, DEV, &cc(22, 10), state(false)).is_empty(), "still below 64");
        assert_eq!(m.handle(&c, DEV, &cc(22, 64), state(false)), [(sync, ControlValue::Switch(true))]);
        assert!(m.handle(&c, DEV, &cc(22, 127), state(true)).is_empty());
    }

    /// A CC learned on a fader does not move a switch the other way round:
    /// notes on a fader binding are ignored.
    #[test]
    fn notes_do_not_move_faders() {
        let c = config(vec![(src(MidiKind::Note, 7), gain(), MidiMode::Absolute)], false);
        let mut m = Mapper::default();
        assert!(m.handle(&c, DEV, &MidiEvent::NoteOn { channel: 0, note: 7, velocity: 100 }, |_| Some(ControlValue::Level(0.0))).is_empty());
    }

    #[test]
    fn one_message_may_move_several_controls_of_any_device_bindings() {
        let mut c = config(vec![(src(MidiKind::Cc, 7), gain(), MidiMode::Absolute)], false);
        c.bindings.push(MidiBinding {
            device: None,
            source: src(MidiKind::Cc, 7),
            target: MidiTarget::bus(MidiControl::Gain, BusId::A1),
            mode: MidiMode::Absolute,
        });
        let mut m = Mapper::default();
        assert_eq!(m.handle(&c, DEV, &cc(7, 127), |_| Some(ControlValue::Level(0.0))).len(), 2);
        assert_eq!(m.handle(&c, "Other", &cc(7, 127), |_| Some(ControlValue::Level(0.0))).len(), 1);
    }
}
