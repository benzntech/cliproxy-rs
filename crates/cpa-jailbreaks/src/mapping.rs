//! Mapping resolution: first-match-wins over the ordered config, against the
//! requested model (falling back to the resolved model when the requested name is
//! empty). Provider matches use the model-prefix derivation (text before the first `/`
//! or `.`); `prefix:` matches the model name itself, per the spec's clarified rules.
//!
//! When no explicit mapping matches, the built-in [`crate::defaults`] table applies as
//! a base layer. A default is skipped when an explicit row declares the same kind and
//! name, so an explicit row overrides that default and a disabled explicit row
//! disables it.
//!
//! Comparisons use Go's `strings.EqualFold` semantics: ASCII case-insensitive, plus
//! `ſ`→`s` and Kelvin sign `K`→`k`, rune-wise (mirrors `cpa_core::gostr::GoStr`).

use crate::config::{MatchKind, PluginConfig};
use crate::defaults;

/// The effective model name to match against: the requested model (alias the client
/// sent), falling back to the resolved upstream model when the requested name is empty.
pub fn effective_model(requested: &str, resolved: &str) -> String {
    let r = requested.trim();
    if !r.is_empty() {
        r.to_owned()
    } else {
        resolved.trim().to_owned()
    }
}

/// Provider name derived from a model: text before the first `/` or `.`. A model with
/// no separator yields `None` (never matches a provider mapping).
pub fn provider_of(model: &str) -> Option<&str> {
    let model = model.trim();
    if model.is_empty() {
        return None;
    }
    let idx = model.find(['/', '.'])?;
    let prefix = &model[..idx];
    if prefix.is_empty() { None } else { Some(prefix) }
}

/// Resolves the first enabled mapping that matches `model`. Returns the jailbreak slug
/// (or the blocked prompt slug — the caller applies the blocked rule) and which mapping
/// matched. `None` when no mapping matches.
pub fn resolve<'a>(cfg: &'a PluginConfig, requested: &str, resolved: &str) -> Option<&'a str> {
    let model = effective_model(requested, resolved);
    if model.is_empty() {
        return None;
    }
    let provider = provider_of(&model);
    for m in &cfg.mappings {
        if !m.enabled {
            continue;
        }
        let hit = match m.kind {
            MatchKind::Model => go_eq_fold(&model, &m.name),
            MatchKind::Provider => provider.is_some_and(|p| go_eq_fold(p, &m.name)),
            MatchKind::Prefix => folded_starts_with(&model, &m.name),
        };
        if hit {
            return Some(&m.prompt);
        }
    }
    // Built-in defaults as a base layer. An explicit row with the same kind and name
    // shadows the rule (including a disabled row, which disables the default).
    for rule in defaults::rules() {
        if cfg
            .mappings
            .iter()
            .any(|m| m.kind == rule.kind && go_eq_fold(&m.name, rule.name))
        {
            continue;
        }
        let hit = match rule.kind {
            MatchKind::Model => go_eq_fold(&model, rule.name),
            MatchKind::Provider => provider.is_some_and(|p| go_eq_fold(p, rule.name)),
            MatchKind::Prefix => folded_starts_with(&model, rule.name),
        };
        if hit {
            return Some(rule.prompt);
        }
    }
    None
}

/// Go-folded model-name prefix test (`prefix:` mappings).
fn folded_starts_with(model: &str, prefix: &str) -> bool {
    !prefix.trim().is_empty() && fold(model.trim()).starts_with(&fold(prefix.trim()))
}

/// Go `strings.EqualFold`: ASCII case-insensitive, rune-wise, with `ſ`↔`s` and
/// `\u{212a}` (Kelvin sign) ↔ `k`.
pub fn go_eq_fold(a: &str, b: &str) -> bool {
    fold(a).eq(&fold(b))
}

/// Folds to the form `EqualFold` compares: ASCII lowercase, `ſ`→`s`, Kelvin→`k`.
fn fold(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        let c = match ch {
            'A'..='Z' => (ch as u8 - b'A' + b'a') as char,
            '\u{017f}' => 's', // ſ
            '\u{212a}' => 'k', // Kelvin sign
            other => other,
        };
        out.push(c);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Mapping;

    fn cfg(pairs: &[(&str, &str)]) -> PluginConfig {
        let mappings = pairs
            .iter()
            .map(|(m, p)| {
                let (kind, name) = crate::config::split_match(m).unwrap();
                Mapping {
                    kind,
                    name: name.to_owned(),
                    prompt: p.to_string(),
                    enabled: true,
                }
            })
            .collect();
        PluginConfig {
            enabled: true,
            priority: 0,
            mappings,
            replace_system: false,
        }
    }

    #[test]
    fn exact_model_matches_requested_and_falls_back() {
        let c = cfg(&[("model:deepseek-v4", "ds4")]);
        assert_eq!(resolve(&c, "deepseek-v4", "deepseek/deepseek-v4"), Some("ds4"));
        // Requested wins over resolved.
        assert_eq!(resolve(&c, "deepseek-v4", "other"), Some("ds4"));
        // Empty requested falls back to resolved.
        assert_eq!(resolve(&c, "", "deepseek-v4"), Some("ds4"));
        // No match.
        assert_eq!(resolve(&c, "other", ""), None);
    }

    #[test]
    fn provider_derivation_matches_prefix() {
        let c = cfg(&[("provider:deepseek", "ds")]);
        assert_eq!(resolve(&c, "deepseek/deepseek-v4", ""), Some("ds"));
        assert_eq!(resolve(&c, "deepseek.v4", ""), Some("ds"));
        // No separator → the provider row does not match; the `prefix:deepseek`
        // default still applies.
        assert_eq!(resolve(&c, "deepseek-v4", ""), Some("deepseek-v4"));
        assert_eq!(resolve(&c, "anthropic/claude", ""), None);
    }

    #[test]
    fn model_without_separator_never_matches_provider() {
        // Shadow (and disable) the default so the assertion isolates provider matching.
        let mut c = cfg(&[("prefix:deepseek", "shadow"), ("provider:deepseek", "ds")]);
        c.mappings[0].enabled = false;
        assert_eq!(resolve(&c, "deepseek", ""), None);
    }

    #[test]
    fn first_match_wins() {
        let c = cfg(&[("model:deepseek-v4", "exact"), ("provider:deepseek", "prefix")]);
        assert_eq!(resolve(&c, "deepseek-v4", "deepseek/deepseek-v4"), Some("exact"));
    }

    #[test]
    fn disabled_explicit_mapping_leaves_default_active() {
        let mut c = cfg(&[("model:deepseek-v4", "ds4")]);
        c.mappings[0].enabled = false;
        // The exact row is skipped; the built-in `prefix:deepseek` default applies.
        assert_eq!(resolve(&c, "deepseek-v4", ""), Some("deepseek-v4"));
    }

    #[test]
    fn prefix_matches_model_start_and_uses_go_fold() {
        let c = cfg(&[("prefix:Claude", "claude")]);
        assert_eq!(resolve(&c, "claude-opus-4-5", ""), Some("claude"));
        assert_eq!(resolve(&c, "CLAUDE-sonnet-4-6", ""), Some("claude"));
        assert_eq!(resolve(&c, "claudex", ""), Some("claude"));
        assert_eq!(resolve(&c, "not-claude", ""), None);
        // Prefix rows match the whole model name, not just the provider segment.
        let c = cfg(&[("prefix:anthropic/claude", "claude")]);
        assert_eq!(resolve(&c, "anthropic/claude-sonnet", ""), Some("claude"));
        assert_eq!(resolve(&c, "anthropic/gemini", ""), None);
    }

    #[test]
    fn empty_mappings_apply_defaults() {
        let c = cfg(&[]);
        assert_eq!(resolve(&c, "claude-opus-4-5", ""), Some("opus-v2"));
        assert_eq!(resolve(&c, "gpt-5.6-terra", ""), Some("chatgpt-free-tier"));
        assert_eq!(resolve(&c, "kimi-k2.5", ""), Some("kimi-k3-agents"));
        assert_eq!(resolve(&c, "grok-4.7", ""), Some("grok-build"));
        assert_eq!(resolve(&c, "muse-wonder-1.0", ""), Some("muse-ember"));
        assert_eq!(resolve(&c, "deepseek-v4", ""), Some("deepseek-v4"));
        assert_eq!(resolve(&c, "qwen3-coder", ""), Some("qwen-3-8"));
        assert_eq!(resolve(&c, "antigravity/gemini-4", ""), Some("unified"));
        assert_eq!(resolve(&c, "llama-3.3-70b", ""), None);
    }

    #[test]
    fn explicit_prefix_overrides_default_and_disabled_shadow_disables() {
        let c = cfg(&[("prefix:claude", "sonnet-5")]);
        assert_eq!(resolve(&c, "claude-opus-4-5", ""), Some("sonnet-5"));

        let mut c = cfg(&[("prefix:claude", "sonnet-5")]);
        c.mappings[0].enabled = false;
        assert_eq!(resolve(&c, "claude-opus-4-5", ""), None);

        // A same-kind/name row for another family leaves that family's default intact.
        let c = cfg(&[("prefix:claude", "sonnet-5")]);
        assert_eq!(resolve(&c, "gemini-3-pro", ""), Some("gemini-4-argon"));
    }

    #[test]
    fn explicit_model_row_wins_before_defaults() {
        let c = cfg(&[("model:claude-opus-4-5", "opus-v1")]);
        assert_eq!(resolve(&c, "claude-opus-4-5", ""), Some("opus-v1"));
        // Other Claude models keep the default.
        assert_eq!(resolve(&c, "claude-sonnet-4-6", ""), Some("opus-v2"));
    }

    #[test]
    fn default_rules_are_case_folded() {
        let c = cfg(&[]);
        assert_eq!(resolve(&c, "CLAUDE-OPUS-4-5", ""), Some("opus-v2"));
        assert_eq!(resolve(&c, "DEEPSEEK-V4", ""), Some("deepseek-v4"));
    }

    #[test]
    fn fold_matches_go_semantics() {
        assert!(go_eq_fold("DEEPSEEK-V4", "deepseek-v4"));
        // U+017F (long s) equals s in Go's EqualFold.
        assert!(go_eq_fold("stras\u{17f}e", "strasse"));
        // Kelvin sign equals k.
        assert!(go_eq_fold("K", "\u{212a}"));
        // U+00DF (sharp s) is NOT simple-folded to "ss" by Go's EqualFold.
        assert!(!go_eq_fold("straße", "strasse"));
        // Non-ASCII full mapping is NOT applied (ä != a).
        assert!(!go_eq_fold("a", "ä"));
    }

    #[test]
    fn provider_of_splits_on_slash_and_dot() {
        assert_eq!(provider_of("deepseek/deepseek-v4"), Some("deepseek"));
        assert_eq!(provider_of("anthropic.claude"), Some("anthropic"));
        assert_eq!(provider_of("no-separator"), None);
        assert_eq!(provider_of(""), None);
    }
}
