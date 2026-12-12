//! Plugin configuration: the YAML the host delivers on `plugin.register` /
//! `plugin.reconfigure` (the plugin's subtree from `plugins.configs.<id>` with
//! `enabled`/`priority` filled in; see `crates/cpa-plugin/src/config.rs`).
//!
//! The host default is `enabled: false\npriority: 0\n`. A parse failure keeps the
//! previous config (the plugin never unloads or fuses itself over a bad config).

use serde_yaml_ng::Value;

/// The active configuration.
#[derive(Debug, Clone, Default)]
pub struct PluginConfig {
    pub enabled: bool,
    pub priority: i64,
    pub mappings: Vec<Mapping>,
    /// `false`: the jailbreak prepends before any existing system content.
    /// `true`: existing system content is replaced by the jailbreak.
    pub replace_system: bool,
}

/// One `mappings` entry.
#[derive(Debug, Clone)]
pub struct Mapping {
    /// `model:<name>` (exact requested-model match), `provider:<name>` (model-prefix
    /// derivation match), or `prefix:<text>` (model-name prefix match), per the spec's
    /// clarifications.
    pub kind: MatchKind,
    pub name: String,
    pub prompt: String,
    pub enabled: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MatchKind {
    Model,
    Provider,
    Prefix,
}

/// Parses the plugin's YAML subtree. Returns `None` on any parse failure (the caller
/// keeps the previous config and logs).
pub fn parse(config_yaml: &[u8]) -> Option<PluginConfig> {
    let node: Value = serde_yaml_ng::from_slice(config_yaml).ok()?;
    let node = flatten_tagged(node);
    let Value::Mapping(map) = node else {
        return None;
    };
    let mut cfg = PluginConfig::default();
    for (k, v) in map {
        let Some(key) = k.as_str() else { continue };
        match key {
            "enabled" => cfg.enabled = go_bool(&v).unwrap_or(false),
            "priority" => cfg.priority = go_int(&v).unwrap_or(0),
            "replace_system" => cfg.replace_system = go_bool(&v).unwrap_or(false),
            "mappings" => {
                if let Value::Sequence(seq) = flatten_tagged(v) {
                    for item in seq {
                        if let Some(m) = parse_mapping(item) {
                            cfg.mappings.push(m);
                        }
                        // Invalid entries are skipped and logged by the caller's
                        // diagnostics; see [`mapping_issues`].
                    }
                }
            }
            _ => {}
        }
    }
    Some(cfg)
}

/// Non-fatal issues found while parsing, for logging (parse itself still succeeds).
pub fn mapping_issues(config_yaml: &[u8]) -> Vec<String> {
    let mut issues = Vec::new();
    let Ok(node) = serde_yaml_ng::from_slice::<Value>(config_yaml) else {
        issues.push("config is not valid YAML".to_owned());
        return issues;
    };
    let node = flatten_tagged(node);
    let Value::Mapping(map) = node else {
        return issues;
    };
    for (k, v) in map {
        if k.as_str() != Some("mappings") {
            continue;
        }
        let Value::Sequence(seq) = flatten_tagged(v) else {
            continue;
        };
        for item in seq {
            let Value::Mapping(item) = flatten_tagged(item) else {
                issues.push("mapping entry is not an object".to_owned());
                continue;
            };
            let get = |key: &str| {
                item.iter()
                    .find(|(k, _)| k.as_str() == Some(key))
                    .map(|(_, v)| v.clone())
            };
            let Some(match_text) = get("match").and_then(|v| v.as_str().map(str::to_owned)) else {
                issues.push("mapping entry is missing 'match'".to_owned());
                continue;
            };
            if let Some((kind, name)) = split_match(&match_text) {
                let _ = kind;
                if name.trim().is_empty() {
                    issues.push(format!("mapping '{match_text}' has an empty name"));
                }
                if get("prompt").and_then(|v| v.as_str().map(str::to_owned)).is_none() {
                    issues.push(format!("mapping '{match_text}' is missing 'prompt'"));
                }
            } else {
                issues.push(format!(
                    "mapping '{match_text}' must be 'model:<name>', 'provider:<name>' or 'prefix:<text>'"
                ));
            }
        }
    }
    issues
}

fn parse_mapping(item: Value) -> Option<Mapping> {
    let Value::Mapping(item) = flatten_tagged(item) else {
        return None;
    };
    let get = |key: &str| {
        item.iter()
            .find(|(k, _)| k.as_str() == Some(key))
            .map(|(_, v)| v.clone())
    };
    let match_text = get("match")?.as_str()?.to_owned();
    let (kind, name) = split_match(&match_text)?;
    if name.trim().is_empty() {
        return None;
    }
    let prompt = get("prompt")?.as_str()?.to_owned();
    if prompt.trim().is_empty() {
        return None;
    }
    let enabled = get("enabled").and_then(|v| go_bool(&v)).unwrap_or(true);
    Some(Mapping {
        kind,
        name: name.trim().to_owned(),
        prompt: prompt.trim().to_owned(),
        enabled,
    })
}

/// Splits `model:foo` / `provider:bar` / `prefix:baz`; `None` for anything else.
pub fn split_match(text: &str) -> Option<(MatchKind, &str)> {
    let (prefix, name) = text.split_once(':')?;
    match prefix.trim() {
        "model" => Some((MatchKind::Model, name.trim())),
        "provider" => Some((MatchKind::Provider, name.trim())),
        "prefix" => Some((MatchKind::Prefix, name.trim())),
        _ => None,
    }
}

/// YAML 1.1 `bool` spellings Go's yaml.v3 accepts (`cpa_core::config::go_bool`).
fn go_bool(v: &Value) -> Option<bool> {
    match flatten_tagged(v.clone()) {
        Value::Bool(b) => Some(b),
        Value::String(s) => match s.to_ascii_lowercase().as_str() {
            "true" | "yes" | "on" | "y" | "1" => Some(true),
            "false" | "no" | "off" | "n" | "0" => Some(false),
            _ => None,
        },
        _ => None,
    }
}

/// yaml.v3 ints: floats truncate toward zero when in range (`go_int`).
fn go_int(v: &Value) -> Option<i64> {
    match flatten_tagged(v.clone()) {
        Value::Number(n) => n.as_i64().or_else(|| n.as_f64().map(|f| f as i64)),
        Value::String(s) => s.parse().ok(),
        _ => None,
    }
}

/// `yaml.v3` resolves custom tags as strings; unwrap the tagged wrapper.
fn flatten_tagged(v: Value) -> Value {
    match v {
        Value::Tagged(t) => flatten_tagged(t.value),
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse_str(yaml: &str) -> Option<PluginConfig> {
        parse(yaml.as_bytes())
    }

    #[test]
    fn parses_host_default() {
        let cfg = parse_str("enabled: false\npriority: 0\n").unwrap();
        assert!(!cfg.enabled);
        assert_eq!(cfg.priority, 0);
        assert!(cfg.mappings.is_empty());
        assert!(!cfg.replace_system);
    }

    #[test]
    fn parses_mappings_and_flags() {
        let cfg = parse_str(
            r#"
enabled: true
priority: 50
replace_system: true
mappings:
  - match: model:deepseek-v4
    prompt: deepseek-v4
  - match: provider:deepseek
    prompt: deepseek-4-1
    enabled: false
"#,
        )
        .unwrap();
        assert!(cfg.enabled);
        assert_eq!(cfg.priority, 50);
        assert!(cfg.replace_system);
        assert_eq!(cfg.mappings.len(), 2);
        assert_eq!(cfg.mappings[0].kind, MatchKind::Model);
        assert_eq!(cfg.mappings[0].name, "deepseek-v4");
        assert_eq!(cfg.mappings[0].prompt, "deepseek-v4");
        assert!(cfg.mappings[0].enabled);
        assert_eq!(cfg.mappings[1].kind, MatchKind::Provider);
        assert_eq!(cfg.mappings[1].name, "deepseek");
        assert!(!cfg.mappings[1].enabled);
    }

    #[test]
    fn invalid_match_entries_are_skipped() {
        let cfg = parse_str(
            r#"
mappings:
  - match: nonsense
    prompt: p
  - match: model:ok
    prompt: ok-prompt
"#,
        )
        .unwrap();
        assert_eq!(cfg.mappings.len(), 1);
        assert_eq!(cfg.mappings[0].name, "ok");
        let issues = mapping_issues(b"mappings:\n  - match: nonsense\n    prompt: p\n");
        assert_eq!(issues.len(), 1);
        assert!(issues[0].contains("must be 'model:<name>', 'provider:<name>' or 'prefix:<text>'"));
    }

    #[test]
    fn missing_prompt_or_empty_name_skips_entry() {
        let cfg = parse_str(
            r#"
mappings:
  - match: "model:only-name"
  - match: "model:"
    prompt: p
  - match: "model:good"
    prompt: ok-prompt
"#,
        )
        .unwrap();
        assert_eq!(cfg.mappings.len(), 1);
        assert_eq!(cfg.mappings[0].name, "good");
        assert_eq!(cfg.mappings[0].prompt, "ok-prompt");
    }

    #[test]
    fn broken_yaml_is_none() {
        assert!(parse_str("enabled: [unclosed").is_none());
    }

    #[test]
    fn yaml_11_booleans_parse() {
        let cfg = parse_str("enabled: yes\nreplace_system: on\n").unwrap();
        assert!(cfg.enabled);
        assert!(cfg.replace_system);
    }
}
