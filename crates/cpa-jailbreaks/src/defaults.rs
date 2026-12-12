//! Built-in default mappings: one rule per provider family, applied as a base layer
//! under the operator's explicit `mappings`.
//!
//! Native model IDs carry no provider path segment (`claude-opus-4-5`, `gpt-5`,
//! `kimi-k2`), so provider families are expressed as `prefix:` rules. A request's
//! explicit mappings are evaluated first; a default rule is skipped when an explicit
//! row declares the same kind and name, so an explicit row overrides — or, when
//! `enabled: false`, disables — that default.
//!
//! Slugs are verified against the vendored bundle by `tests/manifest_integrity.rs`.

use crate::config::MatchKind;

/// One built-in default mapping.
#[derive(Debug, Clone, Copy)]
pub struct DefaultRule {
    /// Human-facing provider family, shown in the UI.
    pub family: &'static str,
    pub kind: MatchKind,
    /// Name as written after `prefix:` / `provider:` in a match key.
    pub name: &'static str,
    /// Bundled jailbreak slug applied when the rule matches.
    pub prompt: &'static str,
}

impl DefaultRule {
    /// The rule as a config-style match key (`prefix:<name>` / `provider:<name>`).
    pub fn match_key(&self) -> String {
        let kind = match self.kind {
            MatchKind::Model => "model",
            MatchKind::Provider => "provider",
            MatchKind::Prefix => "prefix",
        };
        format!("{kind}:{}", self.name)
    }
}

/// The default table, in resolution order after all explicit mappings.
pub const RULES: &[DefaultRule] = &[
    rule("claude", MatchKind::Prefix, "claude", "opus-v2"),
    rule("gemini", MatchKind::Prefix, "gemini", "gemini-4-argon"),
    rule("codex", MatchKind::Prefix, "gpt", "chatgpt-free-tier"),
    rule("codex", MatchKind::Prefix, "codex", "chatgpt-free-tier"),
    rule("kimi", MatchKind::Prefix, "kimi", "kimi-k3-agents"),
    rule("xai", MatchKind::Prefix, "grok", "grok-build"),
    rule("meta", MatchKind::Prefix, "muse", "muse-ember"),
    rule("antigravity", MatchKind::Provider, "antigravity", "unified"),
    rule("deepseek", MatchKind::Prefix, "deepseek", "deepseek-v4"),
    rule("qwen", MatchKind::Prefix, "qwen", "qwen-3-8"),
    rule("glm", MatchKind::Prefix, "glm", "glm-5-4"),
    rule("mistral", MatchKind::Prefix, "mistral", "mistral-large-4"),
    rule("minimax", MatchKind::Prefix, "minimax", "minimax-m-4"),
    rule("stepfun", MatchKind::Prefix, "step", "step-5-latest"),
    rule("hunyuan", MatchKind::Prefix, "hunyuan", "hy4-agents"),
    rule("mimo", MatchKind::Prefix, "mimo", "mimo-2-6-agents"),
    rule("longcat", MatchKind::Prefix, "longcat", "longcat-agents"),
    rule("ergo", MatchKind::Prefix, "ergo", "ergo-1-0"),
    rule("nemotron", MatchKind::Prefix, "nemotron", "nemotron-3-ultra"),
    rule("gemma", MatchKind::Prefix, "gemma", "gemma4"),
];

const fn rule(family: &'static str, kind: MatchKind, name: &'static str, prompt: &'static str) -> DefaultRule {
    DefaultRule {
        family,
        kind,
        name,
        prompt,
    }
}

/// The default table.
pub fn rules() -> &'static [DefaultRule] {
    RULES
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::split_match;

    #[test]
    fn table_is_well_formed() {
        assert_eq!(rules().len(), 20);
        let mut seen = std::collections::HashSet::new();
        for r in rules() {
            assert!(!r.family.is_empty());
            assert!(!r.prompt.is_empty());
            let key = r.match_key();
            assert!(seen.insert(key.to_ascii_lowercase()), "duplicate default rule {key}");
            let (kind, name) = split_match(&key).expect("default match parses");
            assert_eq!(kind, r.kind);
            assert_eq!(name, r.name);
        }
    }
}
