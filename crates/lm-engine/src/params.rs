//! SPA pod construction for runtime parameter control.
//!
//! Filter-chain nodes expose every unlinked plugin control port through their
//! `Props` param as `"<plugin>:<port>" <value>` pairs inside the `params`
//! property. Volume/mute live in the same Props object under the standard
//! SPA_PROP keys.

use libspa::pod::serialize::PodSerializer;
use libspa::pod::{Object, Property, PropertyFlags, Value, ValueArray};

fn props_object(properties: Vec<Property>) -> Vec<u8> {
    let obj = Value::Object(Object {
        type_: libspa::sys::SPA_TYPE_OBJECT_Props,
        id: libspa::sys::SPA_PARAM_Props,
        properties,
    });
    let (cursor, _len) = PodSerializer::serialize(std::io::Cursor::new(Vec::new()), &obj)
        .expect("serializing a Props pod into a Vec cannot fail");
    cursor.into_inner()
}

/// Props pod setting filter-chain plugin control ports, e.g.
/// `[("gate:gt", 0.0631), ("comp:cr", 4.0)]`.
///
/// Values are the plugin's native port values — LSP thresholds are *linear
/// gain*, not dB; convert with [`db_to_linear`] first.
pub fn filter_params(pairs: &[(&str, f32)]) -> Vec<u8> {
    let mut fields = Vec::with_capacity(pairs.len() * 2);
    for (key, value) in pairs {
        fields.push(Value::String((*key).to_string()));
        fields.push(Value::Float(*value));
    }
    props_object(vec![Property {
        key: libspa::sys::SPA_PROP_params,
        flags: PropertyFlags::empty(),
        value: Value::Struct(fields),
    }])
}

/// Props pod setting per-channel linear volume (stereo).
pub fn channel_volumes(volume: f32) -> Vec<u8> {
    props_object(vec![Property {
        key: libspa::sys::SPA_PROP_channelVolumes,
        flags: PropertyFlags::empty(),
        value: Value::ValueArray(ValueArray::Float(vec![volume, volume])),
    }])
}

/// Props pod setting `channels` channels to the same linear volume.
pub fn channel_volumes_n(volume: f32, channels: usize) -> Vec<u8> {
    props_object(vec![Property {
        key: libspa::sys::SPA_PROP_channelVolumes,
        flags: PropertyFlags::empty(),
        value: Value::ValueArray(ValueArray::Float(vec![volume; channels.max(1)])),
    }])
}

/// `channelVolumes` of a Props pod: (mean linear volume, channel count).
pub fn parse_channel_volumes(pod: &libspa::pod::Pod) -> Option<(f32, usize)> {
    use libspa::pod::deserialize::PodDeserializer;
    let (_, value) = PodDeserializer::deserialize_any_from(pod.as_bytes()).ok()?;
    let Value::Object(obj) = value else { return None };
    obj.properties.iter().find_map(|p| match (&p.key, &p.value) {
        (&libspa::sys::SPA_PROP_channelVolumes, Value::ValueArray(ValueArray::Float(v))) if !v.is_empty() => {
            Some((v.iter().sum::<f32>() / v.len() as f32, v.len()))
        }
        _ => None,
    })
}

/// Props pod setting mute.
pub fn mute(muted: bool) -> Vec<u8> {
    props_object(vec![Property {
        key: libspa::sys::SPA_PROP_mute,
        flags: PropertyFlags::empty(),
        value: Value::Bool(muted),
    }])
}

/// dB → linear gain (LSP threshold/makeup ports take linear values).
pub fn db_to_linear(db: f32) -> f32 {
    10f32.powf(db / 20.0)
}

/// Linear gain → dB.
pub fn linear_to_db(linear: f32) -> f32 {
    if linear <= 0.0 { f32::NEG_INFINITY } else { 20.0 * linear.log10() }
}


// ---- LSP control maps -------------------------------------------------------
//
// One mapping from protocol params to LSP control symbols, used by both
// engines: filter-chain prefixes them (`gate:gt`), the single-node engine
// writes them straight into the plugin (`gt`). Thresholds/gains are LINEAR.

pub fn gate_controls(g: &lm_protocol::GateParams) -> Vec<(String, f32)> {
    vec![
        ("enabled".into(), g.enabled as u32 as f32),
        ("gt".into(), db_to_linear(g.threshold_db)),
        ("at".into(), g.attack_ms),
        ("rt".into(), g.release_ms),
        ("hold".into(), g.hold_ms),
    ]
}

pub fn comp_controls(c: &lm_protocol::CompParams) -> Vec<(String, f32)> {
    vec![
        ("enabled".into(), c.enabled as u32 as f32),
        ("al".into(), db_to_linear(c.threshold_db)),
        ("cr".into(), c.ratio),
        ("at".into(), c.attack_ms),
        ("rt".into(), c.release_ms),
        ("mk".into(), db_to_linear(c.makeup_db)),
    ]
}

pub fn limiter_controls(l: &lm_protocol::LimiterParams) -> Vec<(String, f32)> {
    vec![
        ("enabled".into(), l.enabled as u32 as f32),
        ("th".into(), db_to_linear(l.threshold_db)),
        ("rt".into(), l.release_ms),
    ]
}

/// Fixed on every limiter (user decision 2026-12-02): automatic level
/// regulation and gain boost off, so the output sits at the set ceiling.
/// filter-chain sets the same values in its node `control` block.
pub const LIMITER_FIXED: &[(&str, f32)] = &[("alr", 0.0), ("boost", 0.0)];

/// The first `bands` bands (8 for the x8 EQ of the filter-chain engine, 15
/// on x16 – band 15 stays at its default "Off"); `preamp` adds `g_in`.
pub fn eq_controls(e: &lm_protocol::EqParams, bands: usize, preamp: bool) -> Vec<(String, f32)> {
    let mut v = vec![("enabled".into(), e.enabled as u32 as f32)];
    if preamp {
        let db = e.preamp_db.clamp(lm_protocol::EQ_PREAMP_MIN_DB, lm_protocol::EQ_PREAMP_MAX_DB);
        v.push(("g_in".into(), db_to_linear(db)));
    }
    for (i, band) in e.bands.iter().enumerate().take(bands) {
        v.push((format!("ft_{i}"), band.kind.lsp_filter_type()));
        v.push((format!("f_{i}"), band.freq_hz.clamp(10.0, 24000.0)));
        v.push((format!("g_{i}"), db_to_linear(band.gain_db)));
        v.push((format!("q_{i}"), band.q.clamp(0.0, 100.0)));
    }
    v
}

#[cfg(test)]
mod tests {

    #[test]
    fn channel_volumes_round_trip() {
        let bytes = channel_volumes_n(0.25, 3);
        let pod = libspa::pod::Pod::from_bytes(&bytes).unwrap();
        assert_eq!(parse_channel_volumes(pod), Some((0.25, 3)));
        let pod_mute = mute(true);
        assert_eq!(parse_channel_volumes(libspa::pod::Pod::from_bytes(&pod_mute).unwrap()), None);
    }

    use super::*;
    use libspa::pod::deserialize::PodDeserializer;

    /// Decode a Props pod back into (id, properties) so tests assert on what
    /// the server would actually receive.
    fn decode(bytes: &[u8]) -> Object {
        let (_rest, value) =
            PodDeserializer::deserialize_any_from(bytes).expect("pod must deserialize");
        match value {
            Value::Object(o) => o,
            other => panic!("expected an Object pod, got {other:?}"),
        }
    }

    fn only_property(bytes: &[u8], key: u32) -> Value {
        let obj = decode(bytes);
        assert_eq!(obj.type_, libspa::sys::SPA_TYPE_OBJECT_Props);
        assert_eq!(obj.id, libspa::sys::SPA_PARAM_Props);
        let prop = obj
            .properties
            .iter()
            .find(|p| p.key == key)
            .unwrap_or_else(|| panic!("no property with key {key}"));
        prop.value.clone()
    }

    #[test]
    fn db_linear_roundtrip() {
        for db in [-60.0, -18.0, -6.0, -1.0, 0.0, 6.0, 12.0] {
            let back = linear_to_db(db_to_linear(db));
            assert!((back - db).abs() < 1e-3, "{db} dB roundtripped to {back}");
        }
    }

    #[test]
    fn db_to_linear_known_values() {
        assert!((db_to_linear(0.0) - 1.0).abs() < 1e-6);
        // -6 dB is very nearly half amplitude; -20 dB is exactly a tenth.
        assert!((db_to_linear(-6.0) - 0.501_187).abs() < 1e-5);
        assert!((db_to_linear(-20.0) - 0.1).abs() < 1e-6);
    }

    #[test]
    fn linear_to_db_handles_silence() {
        assert_eq!(linear_to_db(0.0), f32::NEG_INFINITY);
        assert_eq!(linear_to_db(-1.0), f32::NEG_INFINITY);
    }

    /// The filter-chain contract: `params` is a Struct of alternating
    /// String/Float. Getting this shape wrong silently no-ops every DSP knob.
    #[test]
    fn filter_params_alternates_string_and_float() {
        let bytes = filter_params(&[("gate:gt", 0.063), ("comp:cr", 4.0)]);
        let Value::Struct(fields) = only_property(&bytes, libspa::sys::SPA_PROP_params) else {
            panic!("params must be a Struct");
        };
        assert_eq!(fields.len(), 4);
        assert!(matches!(&fields[0], Value::String(s) if s == "gate:gt"));
        assert!(matches!(fields[1], Value::Float(v) if (v - 0.063).abs() < 1e-6));
        assert!(matches!(&fields[2], Value::String(s) if s == "comp:cr"));
        assert!(matches!(fields[3], Value::Float(v) if (v - 4.0).abs() < 1e-6));
    }

    #[test]
    fn filter_params_accepts_an_empty_set() {
        let bytes = filter_params(&[]);
        let Value::Struct(fields) = only_property(&bytes, libspa::sys::SPA_PROP_params) else {
            panic!("params must be a Struct");
        };
        assert!(fields.is_empty());
    }

    #[test]
    fn channel_volumes_is_stereo_and_linear() {
        let bytes = channel_volumes(db_to_linear(-6.0));
        let Value::ValueArray(ValueArray::Float(v)) =
            only_property(&bytes, libspa::sys::SPA_PROP_channelVolumes)
        else {
            panic!("channelVolumes must be a Float array");
        };
        assert_eq!(v.len(), 2, "both channels must be set");
        assert_eq!(v[0], v[1]);
        assert!((v[0] - 0.501_187).abs() < 1e-5, "must be linear gain, not dB");
    }

    #[test]
    fn mute_pod_carries_a_bool() {
        assert!(matches!(
            only_property(&mute(true), libspa::sys::SPA_PROP_mute),
            Value::Bool(true)
        ));
        assert!(matches!(
            only_property(&mute(false), libspa::sys::SPA_PROP_mute),
            Value::Bool(false)
        ));
    }

    /// Both engines use these maps; the symbols are the LSP control ports and
    /// must not drift (filter-chain prefixes them as `gate:gt` etc.).
    #[test]
    fn lsp_control_symbols_are_stable() {
        let keys = |v: Vec<(String, f32)>| v.into_iter().map(|(k, _)| k).collect::<Vec<_>>();
        assert_eq!(keys(gate_controls(&Default::default())), ["enabled", "gt", "at", "rt", "hold"]);
        assert_eq!(keys(comp_controls(&Default::default())), ["enabled", "al", "cr", "at", "rt", "mk"]);
        assert_eq!(keys(limiter_controls(&Default::default())), ["enabled", "th", "rt"]);
        let mixer_eq = keys(eq_controls(&Default::default(), lm_protocol::EQ_BAND_COUNT, true));
        assert_eq!(mixer_eq.len(), 2 + 15 * 4, "enabled + g_in + 15 bands");
        assert_eq!(mixer_eq[1], "g_in");
        assert_eq!(mixer_eq.last().map(String::as_str), Some("q_14"));
        let eq = keys(eq_controls(&Default::default(), 8, false));
        assert_eq!(eq.len(), 1 + 8 * 4, "enabled + 8 bands × (ft, f, g, q)");
        assert_eq!(&eq[1..5], ["ft_0", "f_0", "g_0", "q_0"]);
        assert_eq!(eq.last().map(String::as_str), Some("q_7"));
    }

    /// Thresholds and gains go to LSP as linear values, never dB.
    #[test]
    fn lsp_thresholds_are_linear() {
        let g = lm_protocol::GateParams { threshold_db: -20.0, ..Default::default() };
        let gt = gate_controls(&g).into_iter().find(|(k, _)| k == "gt").unwrap().1;
        assert!((gt - 0.1).abs() < 1e-6);
    }
}
