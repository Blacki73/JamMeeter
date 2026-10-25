#[cfg(test)]
mod tests {
    use lm_protocol::{StripKind, Meter};
    use serde_json;

    #[test]
    fn serialize_strip_kind() {
        let kind = StripKind::Input(0);
        let json = serde_json::to_string(&kind).unwrap();
        assert_eq!(json, r#"{"Input":0}"#);
    }
}