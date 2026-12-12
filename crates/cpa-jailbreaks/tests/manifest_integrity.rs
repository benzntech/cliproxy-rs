//! Manifest integrity: every vendored prompt file under `vendor/jailbreaks/` must
//! appear in the embedded table, and every embedded entry must have a vendored file.
//! Prevents drift between the tree, MANIFEST.json and `src/generated.rs`.

use std::path::Path;

use cpa_jailbreaks::config::split_match;
use cpa_jailbreaks::{defaults, manifest};

const VENDOR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/vendor/jailbreaks");

#[test]
fn every_embedded_entry_has_a_vendored_file() {
    let missing: Vec<_> = manifest::list()
        .iter()
        .filter(|p| !Path::new(VENDOR).join(p.source_path).is_file())
        .map(|p| p.source_path)
        .collect();
    assert!(
        missing.is_empty(),
        "embedded entries without vendored files: {missing:?}"
    );
}

#[test]
fn every_vendored_prompt_file_is_embedded() {
    // The manifest itself is generated from the same file list as generated.rs, so
    // this guards against an edited generated.rs dropping entries.
    let manifest_file = std::fs::read_to_string(format!("{VENDOR}/MANIFEST.json")).unwrap();
    let manifest: serde_json::Value = serde_json::from_str(&manifest_file).unwrap();
    let listed: Vec<&str> = manifest["prompts"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["source_path"].as_str().unwrap())
        .collect();
    assert_eq!(listed.len(), manifest::list().len(), "manifest and table disagree");
    for p in manifest::list() {
        assert!(
            listed.contains(&p.source_path),
            "embedded entry {} missing from MANIFEST.json",
            p.source_path
        );
    }
}

#[test]
fn collection_counts_are_stable() {
    // Guard the pinned snapshot so a future regeneration is a conscious decision.
    assert_eq!(manifest::list().len(), 69, "vendored file count");
    assert_eq!(manifest::injectable_count(), 63, "unique non-blocked slugs");
    assert_eq!(manifest::pinned_commit(), "06bb71360bab77294a08be44ee22106e32bedd1f");
}

#[test]
fn default_rules_point_at_injectable_prompts() {
    for rule in defaults::rules() {
        let prompt = manifest::get(rule.prompt)
            .unwrap_or_else(|| panic!("default {} names unknown slug {}", rule.family, rule.prompt));
        assert!(
            !prompt.blocked,
            "default {} names blocked slug {}",
            rule.family, rule.prompt
        );
        assert!(
            prompt.alias_of.is_none(),
            "default {} names alias slug {}; use the owning slug",
            rule.family,
            rule.prompt
        );
        let key = rule.match_key();
        let (kind, name) = split_match(&key).expect("default match parses");
        assert_eq!(kind, rule.kind);
        assert_eq!(name, rule.name);
    }
}
