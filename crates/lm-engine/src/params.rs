//! SPA `Props` pods for the application streams' volume (`channelVolumes`),
//! plus the dB ↔ linear conversions. The mixer's own parameters do not travel
//! as pods: they are atomics shared with its RT thread (`mixer::dsp`,
//! `mixer::fx`).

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

/// dB → linear gain.
pub fn db_to_linear(db: f32) -> f32 {
    10f32.powf(db / 20.0)
}

/// Linear gain → dB.
pub fn linear_to_db(linear: f32) -> f32 {
    if linear <= 0.0 { f32::NEG_INFINITY } else { 20.0 * linear.log10() }
}


#[cfg(test)]
mod tests {

    #[test]
    fn channel_volumes_round_trip() {
        let bytes = channel_volumes_n(0.25, 3);
        let pod = libspa::pod::Pod::from_bytes(&bytes).unwrap();
        assert_eq!(parse_channel_volumes(pod), Some((0.25, 3)));
        let no_volume = props_object(vec![Property {
            key: libspa::sys::SPA_PROP_mute,
            flags: PropertyFlags::empty(),
            value: Value::Bool(true),
        }]);
        assert_eq!(parse_channel_volumes(libspa::pod::Pod::from_bytes(&no_volume).unwrap()), None);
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

    #[test]
    fn channel_volumes_is_per_channel_and_linear() {
        let bytes = channel_volumes_n(db_to_linear(-6.0), 2);
        let Value::ValueArray(ValueArray::Float(v)) =
            only_property(&bytes, libspa::sys::SPA_PROP_channelVolumes)
        else {
            panic!("channelVolumes must be a Float array");
        };
        assert_eq!(v.len(), 2, "both channels must be set");
        assert_eq!(v[0], v[1]);
        assert!((v[0] - 0.501_187).abs() < 1e-5, "must be linear gain, not dB");
    }
}
