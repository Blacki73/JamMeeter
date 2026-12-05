//! MIDI control (docs/PlanMidiLearn.md): reading MIDI bytes and UMP words
//! ([`parse`]), turning messages into control changes ([`map`]), the node
//! `lm.midi` and a test source ([`node`]), and which controller ports to
//! listen to ([`sources`]).

pub mod map;
pub mod node;
pub mod parse;
pub mod sources;

pub use map::{ControlValue, Mapper};
pub use parse::{MidiEvent, Parser};
