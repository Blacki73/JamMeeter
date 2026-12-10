//! PipeWire audio engine for jammeeter.
//!
//! Everything in this crate runs on (or is driven from) a dedicated engine
//! thread that owns the PipeWire main loop. No GUI dependencies here so the
//! engine stays testable headless.

/// Log target of the few status lines shown by default (profile, devices,
/// audio clock, plugins, network, start/stop). Everything else logs under its
/// module and appears only with `--verbose`/`--debug` or `RUST_LOG`.
pub const STATUS: &str = "jammeeter";

pub mod engine;
pub mod links;
pub mod meter;
pub mod midi;
pub mod mixer;
pub mod net;
pub mod net_guard;
pub mod params;
pub mod persist;
pub mod plugin_scan;
pub mod plugins;
pub mod registry;
pub mod stream_rules;
