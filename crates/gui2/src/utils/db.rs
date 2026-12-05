//! Fader taper. It lives in `lm_protocol::midi`, because MIDI faders (engine)
//! have to move exactly like the on-screen fader.

pub use lm_protocol::midi::{db_to_pos, pos_to_db, FADER_MAX_DB, FADER_MIN_DB};
