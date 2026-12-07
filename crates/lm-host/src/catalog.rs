//! Plugin catalog: what is installed, what fits into a strip, and how each
//! control input is to be shown (docs/PlanEigenePlugins.md, step 1).
//!
//! livi already leaves out plugins that need an LV2 feature it does not
//! provide or that have port types it cannot connect. The remaining checks are
//! ours: a strip insert is stereo (2 → 2) or mono (1 → 1, run as dual mono),
//! with no further audio or CV
//! inputs (side chains), and not an instrument. The port details livi does
//! not expose (toggled, integer, enumeration, logarithmic, units) are read
//! from lilv through `plugin.raw()`.

use lm_protocol::{ParamChoice, ParamInfo, ParamKind, PluginInfo};

use crate::Host;
use lm_i18n::tr;

const LV2: &str = "http://lv2plug.in/ns/lv2core#";
const PPROPS: &str = "http://lv2plug.in/ns/ext/port-props#";
const UNITS: &str = "http://lv2plug.in/ns/extensions/units#";

/// Display symbol for the common units of the LV2 units extension.
fn unit_symbol(uri: &str) -> Option<&'static str> {
    Some(match uri.strip_prefix(UNITS)? {
        "db" => "dB",
        "hz" => "Hz",
        "khz" => "kHz",
        "mhz" => "MHz",
        "ms" => "ms",
        "s" => "s",
        "min" => "min",
        "pc" => "%",
        "bpm" => "BPM",
        "cent" => "ct",
        "semitone12TET" => "st",
        "oct" => "oct",
        "m" => "m",
        "cm" => "cm",
        "mm" => "mm",
        "degree" => "°",
        "frame" => "frames",
        "beat" => "beats",
        "bar" => "bars",
        "coef" => "",
        _ => return None,
    })
}

/// Why a plugin with these audio/CV port counts cannot be a strip insert;
/// `None` = it can. Pure, so it is testable without plugins.
pub fn incompatibility(audio_in: usize, audio_out: usize, cv_in: usize, instrument: bool) -> Option<String> {
    if instrument {
        return Some(tr!("instrument, not an effect").into());
    }
    if cv_in > 0 {
        return Some(tr!("has CV inputs").into());
    }
    match (audio_in, audio_out) {
        // Mono runs as two instances, one per channel (dual mono).
        (2, 2) | (1, 1) => None,
        (i, _) if i > 2 => Some(tr!("{inputs} audio inputs (side-chain)", inputs = i)),
        (i, o) => Some(tr!("{inputs} audio inputs, {outputs} outputs (stereo 2 → 2 needed)", inputs = i, outputs = o)),
    }
}

/// Kind of a control port from its LV2 properties. Enumerations need named
/// values to be shown as a list; without them they fall back to integers.
pub fn param_kind(toggled: bool, enumeration: bool, has_choices: bool, integer: bool, logarithmic: bool) -> ParamKind {
    if toggled {
        ParamKind::Toggle
    } else if enumeration && has_choices {
        ParamKind::Enum
    } else if integer || enumeration {
        ParamKind::Int
    } else if logarithmic {
        ParamKind::Log
    } else {
        ParamKind::Float
    }
}

impl Host {
    /// Every plugin of this world, compatible or not (sorted by name).
    /// Reads metadata only; nothing is instantiated. Engine thread, not RT.
    pub fn catalog(&self) -> Vec<PluginInfo> {
        let lw = self.world.raw();
        let node = |base: &str, name: &str| lw.new_uri(&format!("{base}{name}"));
        let toggled = node(LV2, "toggled");
        let integer = node(LV2, "integer");
        let enumeration = node(LV2, "enumeration");
        let logarithmic = node(PPROPS, "logarithmic");
        let not_on_gui = node(PPROPS, "notOnGUI");
        let unit = node(UNITS, "unit");
        let unit_sym = node(UNITS, "symbol");

        let mut out: Vec<PluginInfo> = self
            .world
            .iter_plugins()
            .map(|p| {
                let counts = p.port_counts();
                let instrument = p.is_instrument();
                let reason = incompatibility(counts.audio_inputs, counts.audio_outputs, counts.cv_inputs, instrument);
                let raw = p.raw();
                let params = p
                    .ports_with_type(livi::PortType::ControlInput)
                    .filter_map(|port| {
                        let lp = raw.port_by_index(port.index.0)?;
                        if lp.has_property(&not_on_gui) {
                            return None;
                        }
                        let choices: Vec<ParamChoice> = lp
                            .scale_points()
                            .iter()
                            .filter_map(|sp| {
                                // Turtle writes whole numbers as xsd:integer, not as floats.
                                let v = sp.value();
                                let value = v.as_float().or_else(|| v.as_int().map(|i| i as f32))?;
                                Some(ParamChoice { value, label: sp.label().as_str()?.to_string() })
                            })
                            .collect();
                        let kind = param_kind(
                            lp.has_property(&toggled),
                            lp.has_property(&enumeration),
                            !choices.is_empty(),
                            lp.has_property(&integer),
                            lp.has_property(&logarithmic),
                        );
                        let unit = lp.get(&unit).and_then(|u| match u.as_uri() {
                            Some(uri) => unit_symbol(uri).map(str::to_string),
                            // A blank node describing its own unit (LSP: units:symbol "G").
                            None => lw.get(Some(&u), Some(&unit_sym), None).and_then(|s| s.as_str().map(str::to_string)),
                        });
                        let min = port.min_value.unwrap_or(0.0);
                        let max = port.max_value.unwrap_or(1.0).max(min);
                        Some(ParamInfo {
                            symbol: port.symbol.clone(),
                            name: port.name.clone(),
                            min,
                            max,
                            default: port.default_value.clamp(min, max),
                            kind,
                            choices: if kind == ParamKind::Enum { choices } else { Vec::new() },
                            unit: unit.filter(|u| !u.is_empty()),
                        })
                    })
                    .collect();
                PluginInfo {
                    uri: p.uri(),
                    name: p.name(),
                    author: raw.author_name().and_then(|n| n.as_str().map(str::to_string)),
                    class: p.classes().next().unwrap_or("Plugin").to_string(),
                    compatible: reason.is_none(),
                    reason,
                    params,
                    reports_latency: raw.latency_port_index().is_some(),
                    ui: self.has_x11_ui(raw),
                    mono: (counts.audio_inputs, counts.audio_outputs) == (1, 1),
                    format: lm_protocol::PluginFormat::Lv2,
                }
            })
            .collect();
        out.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()).then_with(|| a.uri.cmp(&b.uri)));
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_stereo_effects_without_side_chain_fit() {
        assert_eq!(incompatibility(2, 2, 0, false), None);
        assert!(incompatibility(4, 2, 0, false).unwrap().contains("side-chain"));
        assert_eq!(incompatibility(1, 1, 0, false), None, "mono: dual mono");
        assert!(incompatibility(1, 2, 0, false).is_some(), "mono → stereo: not yet");
        assert!(incompatibility(2, 2, 1, false).unwrap().contains("CV"));
        assert!(incompatibility(0, 2, 0, true).unwrap().contains("instrument"));
        assert!(incompatibility(2, 1, 0, false).is_some());
    }

    #[test]
    fn port_properties_decide_the_control() {
        assert_eq!(param_kind(true, false, false, false, false), ParamKind::Toggle);
        assert_eq!(param_kind(false, true, true, true, false), ParamKind::Enum);
        assert_eq!(param_kind(false, true, false, true, false), ParamKind::Int, "enumeration without names");
        assert_eq!(param_kind(false, false, false, false, true), ParamKind::Log);
        assert_eq!(param_kind(false, false, false, false, false), ParamKind::Float);
    }

    #[test]
    fn units_map_to_short_symbols() {
        assert_eq!(unit_symbol("http://lv2plug.in/ns/extensions/units#db"), Some("dB"));
        assert_eq!(unit_symbol("http://lv2plug.in/ns/extensions/units#pc"), Some("%"));
        assert_eq!(unit_symbol("http://example.org/other#db"), None);
    }
}
