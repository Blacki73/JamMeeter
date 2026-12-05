//! MIDI control (docs/PlanMidiLearn.md). Phase 1: the pure parts, without
//! PipeWire: reading MIDI bytes and UMP words ([`parse`]) and turning
//! messages into control changes ([`map`]). The node `lm.midi` follows in
//! phase 2.

pub mod map;
pub mod parse;

pub use map::{ControlValue, Mapper};
pub use parse::{MidiEvent, Parser};
