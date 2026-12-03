#[cfg(test)]
mod tests {
    use lm_protocol::{BusId, StripKind};
    use serde_json;

    #[test]
    fn serialize_strip_kind() {
        // snake_case at the wire boundary
        assert_eq!(serde_json::to_string(&StripKind::Hardware).unwrap(), r#""hardware""#);
        assert_eq!(serde_json::to_string(&StripKind::Virtual).unwrap(), r#""virtual""#);
    }

    #[test]
    fn serialize_bus_id() {
        assert_eq!(serde_json::to_string(&BusId::A1).unwrap(), r#""A1""#);
        assert_eq!(serde_json::to_string(&BusId::B2).unwrap(), r#""B2""#);
    }
}
