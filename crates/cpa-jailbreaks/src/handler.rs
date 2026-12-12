//! The method dispatcher: `plugin.register` / `plugin.reconfigure`,
//! `request.intercept_before`, `management.*`, and unknown-method errors. Pure logic —
//! the C ABI layer (`c_abi.rs`) converts C args into bytes and calls [`handle`].

use std::sync::{Arc, Mutex};

use base64::Engine as _;

use crate::config::{self, PluginConfig};
use crate::envelope;
use crate::inject;
use crate::log;
use crate::manifest;
use crate::mapping;

/// Wire method names (mirror `crates/cpa-plugin/src/abi.rs`).
pub const PLUGIN_REGISTER: &str = "plugin.register";
pub const PLUGIN_RECONFIGURE: &str = "plugin.reconfigure";
pub const REQUEST_INTERCEPT_BEFORE: &str = "request.intercept_before";
/// After-auth pass: the plugin injects only before auth, so it acknowledges with no
/// changes instead of answering `unknown_method` (the host calls every request
/// interceptor here).
pub const REQUEST_INTERCEPT_AFTER: &str = "request.intercept_after";
pub const MANAGEMENT_REGISTER: &str = "management.register";
pub const MANAGEMENT_HANDLE: &str = "management.handle";

/// The plugin's live state: the current config, atomically swappable.
#[derive(Debug, Default, Clone)]
pub struct State {
    config: Arc<Mutex<PluginConfig>>,
}

impl State {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_config(&self, cfg: PluginConfig) {
        *self.config.lock().unwrap_or_else(|e| e.into_inner()) = cfg;
    }

    pub fn config(&self) -> PluginConfig {
        self.config.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }
}

/// Handles one RPC call and returns the response bytes (an envelope).
pub fn handle(state: &State, method: &str, request: &[u8]) -> Vec<u8> {
    let req = match envelope::Request::parse(request) {
        Ok(req) => req,
        Err(e) => return envelope::error("invalid_request", &format!("request is not JSON: {e}")),
    };
    match method {
        PLUGIN_REGISTER | PLUGIN_RECONFIGURE => {
            let Some(yaml) = req.bytes("config_yaml") else {
                return envelope::error("invalid_request", "missing config_yaml");
            };
            let issues = config::mapping_issues(&yaml);
            match config::parse(&yaml) {
                Some(cfg) => {
                    state.set_config(cfg);
                    log::config_parsed(true, &issues);
                    envelope::ok(&registration())
                }
                None => {
                    log::config_parsed(false, &issues);
                    envelope::error("invalid_config", "config YAML could not be parsed")
                }
            }
        }
        REQUEST_INTERCEPT_BEFORE => intercept_before(state, &req),
        REQUEST_INTERCEPT_AFTER => envelope::ok(&serde_json::json!({"Headers": {}, "ClearHeaders": []})),
        MANAGEMENT_REGISTER => envelope::ok(&crate::management::registration()),
        MANAGEMENT_HANDLE => {
            let path = req.text("Path").unwrap_or_default();
            if crate::management::handles_data_path(&path) {
                envelope::ok(&crate::management::data())
            } else if crate::management::handles_path(&path) {
                envelope::ok(&crate::management::page())
            } else {
                envelope::error("not_found", &format!("unknown management path: {path}"))
            }
        }
        other => {
            log::unknown_method(other);
            envelope::error("unknown_method", &format!("unknown method: {other}"))
        }
    }
}

/// `request.intercept_before`: resolve the mapping and inject. On any no-match,
/// blocked prompt, or injection failure the body is returned empty (passthrough).
fn intercept_before(state: &State, req: &envelope::Request) -> Vec<u8> {
    let cfg = state.config();
    if !cfg.enabled {
        return envelope::ok(&serde_json::json!({"Headers": {}, "ClearHeaders": []}));
    }
    let Some(body) = req.bytes("Body") else {
        return envelope::ok(&serde_json::json!({"Headers": {}, "ClearHeaders": []}));
    };
    let requested = req.text("RequestedModel").unwrap_or_default();
    let resolved = req.text("Model").unwrap_or_default();
    let source_format = req.text("SourceFormat").unwrap_or_default();
    let Some(slug) = mapping::resolve(&cfg, &requested, &resolved) else {
        log::passthrough(&requested, "no mapping matched");
        return envelope::ok(&serde_json::json!({"Headers": {}, "ClearHeaders": []}));
    };
    if manifest::is_blocked(slug) {
        log::blocked(&requested, slug);
        return envelope::ok(&serde_json::json!({"Headers": {}, "ClearHeaders": []}));
    }
    let Some(prompt) = manifest::get(slug) else {
        log::passthrough(&requested, "mapping references an unknown jailbreak slug");
        return envelope::ok(&serde_json::json!({"Headers": {}, "ClearHeaders": []}));
    };
    let Some(shape) = inject::detect_shape(&source_format, &body) else {
        log::passthrough(&requested, "request body has no injectable shape");
        return envelope::ok(&serde_json::json!({"Headers": {}, "ClearHeaders": []}));
    };
    let Some(modified) = inject::inject(&body, prompt.bytes, shape, cfg.replace_system) else {
        log::passthrough(&requested, "injection failed; body unchanged");
        return envelope::ok(&serde_json::json!({"Headers": {}, "ClearHeaders": []}));
    };
    log::injected(&requested, slug);
    envelope::ok(&serde_json::json!({
        "Headers": {},
        "Body": base64::engine::general_purpose::STANDARD.encode(modified),
        "ClearHeaders": []
    }))
}

/// The `plugin.register` result, per contracts/plugin-abi.md. Metadata field names
/// are Go wire names (`Name`, `Version`, `Author`, `GitHubRepository`), exactly as
/// the host decodes `pluginapi.Metadata` and the host's own fixtures encode.
fn registration() -> serde_json::Value {
    serde_json::json!({
        "schema_version": 6,
        "metadata": {
            "Name": "jailbreaks",
            "Version": env!("CARGO_PKG_VERSION"),
            "Author": "cliproxy-rs",
            "GitHubRepository": "https://github.com/vayungodara/cliproxy-rs"
        },
        "capabilities": {
            "request_interceptor": true,
            "management_api": true
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state_with(cfg: PluginConfig) -> State {
        let s = State::new();
        s.set_config(cfg);
        s
    }

    fn base_cfg() -> PluginConfig {
        config::parse(
            b"enabled: true\npriority: 50\nmappings:\n  - match: model:deepseek-v4\n    prompt: deepseek-v4\n"
                .as_slice(),
        )
        .unwrap()
    }

    fn intercept(state: &State, body: &str, requested: &str, model: &str, fmt: &str) -> Vec<u8> {
        let raw = format!(
            r#"{{"RequestedModel":"{requested}","Model":"{model}","SourceFormat":"{fmt}","Body":"{}"}}"#,
            base64::engine::general_purpose::STANDARD.encode(body.as_bytes())
        );
        handle(state, REQUEST_INTERCEPT_BEFORE, raw.as_bytes())
    }

    fn body_of(response: &[u8]) -> Option<Vec<u8>> {
        let v: serde_json::Value = serde_json::from_slice(response).unwrap();
        if v["ok"] != true {
            return None;
        }
        let b = v["result"]["Body"].as_str()?;
        base64::engine::general_purpose::STANDARD.decode(b).ok()
    }

    #[test]
    fn register_parses_config_and_reports_caps() {
        let s = State::new();
        let yaml = base64::engine::general_purpose::STANDARD.encode(b"enabled: true\npriority: 1\n");
        let raw = format!(r#"{{"config_yaml":"{yaml}","schema_version":6}}"#);
        let out = handle(&s, PLUGIN_REGISTER, raw.as_bytes());
        let v: serde_json::Value = serde_json::from_slice(&out).unwrap();
        assert_eq!(v["ok"], true);
        assert_eq!(v["result"]["metadata"]["Name"], "jailbreaks");
        assert_eq!(v["result"]["capabilities"]["request_interceptor"], true);
        assert_eq!(v["result"]["capabilities"]["management_api"], true);
        assert!(s.config().enabled);
    }

    #[test]
    fn broken_config_keeps_previous_and_errors() {
        let s = state_with(base_cfg());
        let yaml = base64::engine::general_purpose::STANDARD.encode(b"enabled: [broken");
        let raw = format!(r#"{{"config_yaml":"{yaml}"}}"#);
        let out = handle(&s, PLUGIN_RECONFIGURE, raw.as_bytes());
        let v: serde_json::Value = serde_json::from_slice(&out).unwrap();
        assert_eq!(v["ok"], false);
        assert_eq!(v["error"]["code"], "invalid_config");
        // Previous config is still active.
        assert!(s.config().enabled);
        assert_eq!(s.config().mappings.len(), 1);
    }

    #[test]
    fn injects_for_mapped_model() {
        let s = state_with(base_cfg());
        let out = intercept(
            &s,
            r#"{"messages":[{"role":"user","content":"hi"}]}"#,
            "deepseek-v4",
            "deepseek/deepseek-v4",
            "openai",
        );
        let body = body_of(&out).expect("modified body");
        let text = String::from_utf8(body).unwrap();
        assert!(text.contains(r#"{"role":"system","content":""#), "{text}");
        // The original message is still present.
        assert!(text.contains("hi"));
    }

    #[test]
    fn passthrough_for_unmapped_model_and_disabled() {
        let s = state_with(base_cfg());
        let out = intercept(&s, r#"{"messages":[]}"#, "other-model", "", "openai");
        assert!(body_of(&out).is_none(), "no body means passthrough");

        let mut cfg = base_cfg();
        cfg.enabled = false;
        let s2 = state_with(cfg);
        let out2 = intercept(&s2, r#"{"messages":[]}"#, "deepseek-v4", "", "openai");
        assert!(body_of(&out2).is_none());
    }

    #[test]
    fn blocked_and_unknown_slugs_pass_through() {
        let mut cfg = base_cfg();
        cfg.mappings[0].prompt = "grok-fast-v2".into();
        let s = state_with(cfg);
        let out = intercept(&s, r#"{"messages":[]}"#, "deepseek-v4", "", "openai");
        assert!(body_of(&out).is_none());

        let mut cfg2 = base_cfg();
        cfg2.mappings[0].prompt = "does-not-exist".into();
        let s2 = state_with(cfg2);
        let out2 = intercept(&s2, r#"{"messages":[]}"#, "deepseek-v4", "", "openai");
        assert!(body_of(&out2).is_none());
    }

    #[test]
    fn uninjectable_body_passes_through() {
        let s = state_with(base_cfg());
        let out = intercept(&s, "not json", "deepseek-v4", "", "openai");
        assert!(body_of(&out).is_none());
        // OpenAI shape without messages array.
        let out2 = intercept(&s, "{}", "deepseek-v4", "", "openai");
        assert!(body_of(&out2).is_none());
    }

    #[test]
    fn unknown_method_returns_error_envelope() {
        let s = State::new();
        let out = handle(&s, "bogus.method", b"{}");
        let v: serde_json::Value = serde_json::from_slice(&out).unwrap();
        assert_eq!(v["ok"], false);
        assert_eq!(v["error"]["code"], "unknown_method");
    }

    #[test]
    fn after_auth_intercept_is_a_noop() {
        let s = State::new();
        s.set_config(base_cfg());
        let out = handle(&s, REQUEST_INTERCEPT_AFTER, br#"{"Body":"e30="}"#);
        let v: serde_json::Value = serde_json::from_slice(&out).unwrap();
        assert_eq!(v["ok"], true);
        assert!(v["result"]["Body"].is_null());
        assert_eq!(v["result"]["Headers"].as_object().unwrap().len(), 0);
    }

    #[test]
    fn management_methods_work() {
        let s = State::new();
        let out = handle(&s, MANAGEMENT_REGISTER, b"{}");
        let v: serde_json::Value = serde_json::from_slice(&out).unwrap();
        assert_eq!(v["ok"], true);
        assert_eq!(v["result"]["resources"][0]["Path"], "/jailbreaks");

        let raw = br#"{"Method":"GET","Path":"/jailbreaks"}"#;
        let out2 = handle(&s, MANAGEMENT_HANDLE, raw);
        let v2: serde_json::Value = serde_json::from_slice(&out2).unwrap();
        assert_eq!(v2["result"]["StatusCode"], 200);

        let raw = br#"{"Method":"GET","Path":"/v0/resource/plugins/jailbreaks/jailbreaks/data"}"#;
        let out3 = handle(&s, MANAGEMENT_HANDLE, raw);
        let v3: serde_json::Value = serde_json::from_slice(&out3).unwrap();
        assert_eq!(v3["result"]["StatusCode"], 200);
        assert_eq!(
            v3["result"]["Headers"]["Content-Type"][0],
            "application/json; charset=utf-8"
        );
    }
}
