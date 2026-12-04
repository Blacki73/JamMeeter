//! PipeWire audio engine for linuxmeeter.
//!
//! Everything in this crate runs on (or is driven from) a dedicated engine
//! thread that owns the PipeWire main loop. No GUI dependencies here so the
//! engine stays testable headless.

pub mod engine;
pub mod links;
pub mod meter;
pub mod mixer;
pub mod net;
pub mod params;
pub mod persist;
pub mod plugins;
pub mod registry;
pub mod stream_rules;
