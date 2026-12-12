//! The plugin RPC envelope (`pluginabi.Envelope`): `{"ok":true,"result":<json>}`
//! / `{"ok":false,"error":{"code","message"}}`. The host's parser (`crates/cpa-plugin/
//! src/abi.rs`) reads `ok` case-insensitively, embeds `result` as raw JSON (never a
//! string), and decodes the target type from it.

use base64::Engine as _;
use serde_json::{Map, Value};

/// `pluginabi.Error` on the wire.
#[derive(Debug, Clone, Default)]
pub struct EnvelopeError {
    pub code: String,
    pub message: String,
}

/// Builds `{"ok":true,"result":<result>}` with `result` embedded as raw JSON.
pub fn ok(result: &serde_json::Value) -> Vec<u8> {
    let mut out = Vec::with_capacity(256);
    out.extend_from_slice(br#"{"ok":true,"result":"#);
    serde_json::to_writer(&mut out, result).expect("serialize ok result");
    out.extend_from_slice(b"}");
    out
}

/// Builds `{"ok":true,"result":{}}` for methods with no meaningful result.
pub fn ok_empty() -> Vec<u8> {
    br#"{"ok":true,"result":{}}"#.to_vec()
}

/// Builds `{"ok":false,"error":{"code":..,"message":..}}`.
pub fn error(code: &str, message: &str) -> Vec<u8> {
    serde_json::to_vec(&serde_json::json!({
        "ok": false,
        "error": { "code": code, "message": message }
    }))
    .expect("serialize error envelope")
}

/// A decoded request: the envelope's request bodies arrive as plain JSON (the host
/// encodes `pluginapi.*Request` structs directly, not inside an envelope).
#[derive(Debug, Clone, Default)]
pub struct Request {
    pub json: Value,
}

impl Request {
    pub fn parse(raw: &[u8]) -> Result<Self, serde_json::Error> {
        let json = if raw.is_empty() {
            Value::Object(Map::new())
        } else {
            serde_json::from_slice(raw)?
        };
        Ok(Self { json })
    }

    /// Reads a field by Go wire name (`RequestID`, `Body`, `ConfigYAML`, ...).
    pub fn field(&self, name: &str) -> Option<&Value> {
        self.json.get(name)
    }

    /// Decodes a base64 wire `Bytes` field (Go encodes `[]byte` as base64).
    pub fn bytes(&self, name: &str) -> Option<Vec<u8>> {
        let value = self.field(name)?;
        let text = value.as_str()?;
        base64::engine::general_purpose::STANDARD.decode(text).ok()
    }

    pub fn text(&self, name: &str) -> Option<String> {
        self.field(name)?.as_str().map(str::to_owned)
    }

    pub fn boolean(&self, name: &str) -> Option<bool> {
        self.field(name)?.as_bool()
    }
}

/// Whether the request carries the `host_callback_id` field the host appends for
/// callback-capable calls; the plugin ignores it (no host callbacks are used).
pub fn has_host_callback_id(request: &Request) -> bool {
    request.field("host_callback_id").is_some()
}

/// Whether the response bytes are an error envelope (`{"ok":false,...}`).
pub fn is_error_envelope(raw: &[u8]) -> bool {
    serde_json::from_slice::<Value>(raw).is_ok_and(|v| v.get("ok").and_then(Value::as_bool) == Some(false))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ok_embeds_result_as_raw_json() {
        let value = serde_json::json!({"Body": "YQ=="});
        let raw = ok(&value);
        assert_eq!(&raw[..], br#"{"ok":true,"result":{"Body":"YQ=="}}"#);
    }

    #[test]
    fn error_envelope_shapes() {
        let raw = error("unknown_method", "unknown method: x");
        let value: Value = serde_json::from_slice(&raw).unwrap();
        assert_eq!(value["ok"], false);
        assert_eq!(value["error"]["code"], "unknown_method");
        assert_eq!(value["error"]["message"], "unknown method: x");
    }

    #[test]
    fn request_parses_bytes_base64_and_text() {
        let raw = br#"{"RequestID":"r","Body":"aGVsbG8=","ConfigYAML":"ZW5hYmxlZDogdHJ1ZQo=","Stream":true}"#;
        let req = Request::parse(raw).unwrap();
        assert_eq!(req.text("RequestID").as_deref(), Some("r"));
        assert_eq!(req.bytes("Body").unwrap(), b"hello");
        assert_eq!(req.bytes("ConfigYAML").unwrap(), b"enabled: true\n");
        assert_eq!(req.boolean("Stream"), Some(true));
    }

    #[test]
    fn empty_request_is_an_empty_object() {
        let req = Request::parse(b"").unwrap();
        assert!(req.field("anything").is_none());
    }

    #[test]
    fn escaping_keeps_json_valid() {
        let raw = error("q", "a \"quote\" \\ and \n newline");
        let value: Value = serde_json::from_slice(&raw).unwrap();
        assert_eq!(value["error"]["message"], "a \"quote\" \\ and \n newline");
    }
}
