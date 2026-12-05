//! MIDI 1.0 byte streams and UMP words to [`MidiEvent`]s. Only what a
//! control surface sends matters here: control change, note on and note off.
//! Everything else (pitch bend, aftertouch, SysEx, clock, …) is skipped.
//!
//! PipeWire delivers MIDI bytes (`SPA_CONTROL_Midi`) to an "8 bit raw midi"
//! port; from 1.4 on it converts UMP sources itself, on 1.0 a UMP sender's
//! words would pass unchanged (`SPA_CONTROL_UMP`), hence [`decode_ump`].

use lm_protocol::{MidiKind, MidiSource};

/// One message of interest.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MidiEvent {
    Cc { channel: u8, number: u8, value: u8 },
    NoteOn { channel: u8, note: u8, velocity: u8 },
    NoteOff { channel: u8, note: u8 },
}

impl MidiEvent {
    /// The controller element that sent it.
    pub fn source(&self) -> MidiSource {
        match *self {
            MidiEvent::Cc { channel, number, .. } => MidiSource { kind: MidiKind::Cc, channel, number },
            MidiEvent::NoteOn { channel, note, .. } | MidiEvent::NoteOff { channel, note } => {
                MidiSource { kind: MidiKind::Note, channel, number: note }
            }
        }
    }

    /// Whether learning may take this message: a CC (any value) or a key
    /// going down. A key going up is the tail end of the press just learned.
    pub fn learnable(&self) -> bool {
        !matches!(self, MidiEvent::NoteOff { .. })
    }

    /// From the three bytes of a channel message.
    fn from_bytes(status: u8, d1: u8, d2: u8) -> Option<MidiEvent> {
        let channel = status & 0x0f;
        let (d1, d2) = (d1 & 0x7f, d2 & 0x7f);
        match status & 0xf0 {
            0x80 => Some(MidiEvent::NoteOff { channel, note: d1 }),
            // Note on with velocity 0 is a note off (running-status idiom).
            0x90 if d2 == 0 => Some(MidiEvent::NoteOff { channel, note: d1 }),
            0x90 => Some(MidiEvent::NoteOn { channel, note: d1, velocity: d2 }),
            0xb0 => Some(MidiEvent::Cc { channel, number: d1, value: d2 }),
            _ => None,
        }
    }
}

/// Number of data bytes after a channel status byte.
fn data_len(status: u8) -> usize {
    match status & 0xf0 {
        0xc0 | 0xd0 => 1,
        _ => 2,
    }
}

/// A MIDI 1.0 byte stream reader with running status, per input port.
#[derive(Debug, Default)]
pub struct Parser {
    status: Option<u8>,
    data: [u8; 2],
    len: usize,
    sysex: bool,
}

impl Parser {
    /// Feeds bytes; every complete message of interest goes to `out`.
    pub fn feed(&mut self, bytes: &[u8], mut out: impl FnMut(MidiEvent)) {
        for &b in bytes {
            if b >= 0xf8 {
                continue; // real-time (clock, start, stop …): may appear anywhere
            }
            if b & 0x80 != 0 {
                self.len = 0;
                match b {
                    0xf0 => {
                        self.sysex = true;
                        self.status = None;
                    }
                    0xf1..=0xf7 => {
                        // System common and the end of SysEx cancel running status.
                        self.sysex = false;
                        self.status = None;
                    }
                    _ => {
                        self.sysex = false;
                        self.status = Some(b);
                    }
                }
                continue;
            }
            if self.sysex {
                continue;
            }
            let Some(status) = self.status else { continue };
            self.data[self.len] = b;
            self.len += 1;
            if self.len == data_len(status) {
                self.len = 0;
                if let Some(ev) = MidiEvent::from_bytes(status, self.data[0], self.data[1]) {
                    out(ev);
                }
            }
        }
    }

    /// Reads one message buffer from scratch (PipeWire puts one complete
    /// message into each control event).
    pub fn parse(bytes: &[u8]) -> Vec<MidiEvent> {
        let mut events = Vec::new();
        Parser::default().feed(bytes, |e| events.push(e));
        events
    }
}

/// Words of a UMP packet by message type (UMP spec, table 4).
fn ump_words(message_type: u32) -> usize {
    match message_type {
        0x0..=0x2 | 0x6 | 0x7 => 1,
        0x3 | 0x4 | 0x8..=0xa => 2,
        0xb | 0xc => 3,
        _ => 4,
    }
}

/// UMP words to events: MIDI 1.0 channel voice messages (type 2) and their
/// MIDI 2.0 form (type 4, values scaled down to 7 bits).
pub fn decode_ump(words: &[u32]) -> Vec<MidiEvent> {
    let mut events = Vec::new();
    let mut i = 0;
    while i < words.len() {
        let w = words[i];
        let message_type = w >> 28;
        let size = ump_words(message_type);
        let status = ((w >> 16) & 0xff) as u8;
        let (d1, d2) = (((w >> 8) & 0x7f) as u8, (w & 0x7f) as u8);
        match message_type {
            0x2 => events.extend(MidiEvent::from_bytes(status, d1, d2)),
            0x4 if i + 1 < words.len() => {
                let data = words[i + 1];
                let channel = status & 0x0f;
                let ev = match status & 0xf0 {
                    0x80 => Some(MidiEvent::NoteOff { channel, note: d1 }),
                    0x90 => {
                        // 16-bit velocity; 0 is allowed in MIDI 2.0 but means
                        // "off" to anything that thinks in MIDI 1.0.
                        let velocity = (data >> 25) as u8;
                        Some(if data >> 16 == 0 {
                            MidiEvent::NoteOff { channel, note: d1 }
                        } else {
                            MidiEvent::NoteOn { channel, note: d1, velocity: velocity.max(1) }
                        })
                    }
                    0xb0 => Some(MidiEvent::Cc { channel, number: d1, value: (data >> 25) as u8 }),
                    _ => None,
                };
                events.extend(ev);
            }
            _ => {}
        }
        i += size;
    }
    events
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cc(number: u8, value: u8) -> MidiEvent {
        MidiEvent::Cc { channel: 0, number, value }
    }

    #[test]
    fn channel_messages() {
        assert_eq!(Parser::parse(&[0xb0, 7, 100]), [cc(7, 100)]);
        assert_eq!(Parser::parse(&[0x99, 36, 90]), [MidiEvent::NoteOn { channel: 9, note: 36, velocity: 90 }]);
        assert_eq!(Parser::parse(&[0x82, 40, 64]), [MidiEvent::NoteOff { channel: 2, note: 40 }]);
        assert_eq!(Parser::parse(&[0x90, 40, 0]), [MidiEvent::NoteOff { channel: 0, note: 40 }], "velocity 0 = off");
    }

    #[test]
    fn running_status_and_split_buffers() {
        assert_eq!(Parser::parse(&[0xb0, 7, 1, 7, 2, 8, 3]), [cc(7, 1), cc(7, 2), cc(8, 3)]);
        let mut p = Parser::default();
        let mut got = Vec::new();
        p.feed(&[0xb0, 7], |e| got.push(e));
        p.feed(&[50, 7, 51], |e| got.push(e));
        assert_eq!(got, [cc(7, 50), cc(7, 51)]);
    }

    #[test]
    fn skips_what_is_not_a_control() {
        // Clock inside a message, pitch bend, program change, SysEx, aftertouch.
        let bytes = [0xb0, 7, 0xf8, 9, 0xe0, 0, 64, 0xc0, 5, 0xf0, 0x7e, 0x7f, 0xf7, 0xd0, 30, 0xb1, 1, 2];
        assert_eq!(Parser::parse(&bytes), [cc(7, 9), MidiEvent::Cc { channel: 1, number: 1, value: 2 }]);
        // Data bytes without a status (stream joined in the middle) are lost.
        assert_eq!(Parser::parse(&[7, 9, 0xb0, 1, 1]), [cc(1, 1)]);
        // SysEx ends running status: the data after it does not count.
        assert!(Parser::parse(&[0xb0, 1, 1, 0xf0, 1, 0xf7, 2, 2]).len() == 1);
    }

    #[test]
    fn ump_midi1_and_midi2() {
        // As the spike received it from a UMP sender on PipeWire 1.0.5.
        assert_eq!(decode_ump(&[0x20b0_0710, 0x2090_2464]), [cc(7, 16), MidiEvent::NoteOn { channel: 0, note: 36, velocity: 100 }]);
        // MIDI 2.0 CC with a 32-bit value: top 7 bits; note on 16-bit velocity.
        assert_eq!(decode_ump(&[0x40b0_0700, 0xffff_ffff]), [cc(7, 127)]);
        assert_eq!(
            decode_ump(&[0x4091_2400, 0x0001_0000]),
            [MidiEvent::NoteOn { channel: 1, note: 36, velocity: 1 }],
            "a tiny velocity is still a press"
        );
        assert_eq!(decode_ump(&[0x4091_2400, 0x0000_0000]), [MidiEvent::NoteOff { channel: 1, note: 36 }]);
        // Other message types are stepped over by their size.
        assert_eq!(decode_ump(&[0x1000_f800, 0x3000_0000, 0, 0x20b0_0105]), [cc(1, 5)]);
        // A truncated MIDI 2.0 message is dropped, not read out of bounds.
        assert!(decode_ump(&[0x40b0_0700]).is_empty());
    }

    #[test]
    fn learnable_and_source() {
        assert!(cc(7, 0).learnable());
        assert!(MidiEvent::NoteOn { channel: 0, note: 1, velocity: 1 }.learnable());
        assert!(!MidiEvent::NoteOff { channel: 0, note: 1 }.learnable());
        assert_eq!(
            MidiEvent::NoteOff { channel: 3, note: 60 }.source(),
            MidiSource { kind: MidiKind::Note, channel: 3, number: 60 }
        );
    }
}
