//! Management API surface: registers two resources — the human-readable `/jailbreaks`
//! page and a menu-less `/jailbreaks/data` JSON document for the dashboard form — and
//! serves them. Contract shapes verified against `crates/cpa-plugin/src/api.rs`
//! (`ResourceRoute`, `ManagementResponse`).

use base64::Engine as _;

use crate::defaults;
use crate::generated::Prompt;
use crate::manifest;

/// The resource routes the plugin registers (`management.register` result).
pub fn registration() -> serde_json::Value {
    serde_json::json!({
        "routes": [],
        "resources": [
            {
                "Path": "/jailbreaks",
                "Menu": "Jailbreaks",
                "Description": "Lists the bundled jailbreak prompts, source paths, sizes and block status"
            },
            {
                "Path": "/jailbreaks/data",
                "Menu": "",
                "Description": "Machine-readable prompt list and built-in default mappings for the dashboard form"
            }
        ]
    })
}

/// Whether the request targets this plugin's HTML resource. The host forwards the
/// decoded full URL path (e.g. `/v0/resource/plugins/jailbreaks/jailbreaks`), so match
/// by the route's path suffix.
pub fn handles_path(path: &str) -> bool {
    let path = path.trim();
    path == "/jailbreaks" || path == "jailbreaks" || path.ends_with("/jailbreaks")
}

/// Whether the request targets the JSON data resource.
pub fn handles_data_path(path: &str) -> bool {
    let path = path.trim();
    path == "/jailbreaks/data" || path == "jailbreaks/data" || path.ends_with("/jailbreaks/data")
}

/// The machine-readable listing (`management.handle` result): unique slugs (aliases
/// excluded), block flags, and the built-in default table the UI shows.
pub fn data() -> serde_json::Value {
    let prompts: Vec<serde_json::Value> = manifest::list()
        .iter()
        .filter(|p| p.alias_of.is_none())
        .map(|p| {
            serde_json::json!({
                "slug": p.slug,
                "folder": folder(p),
                "blocked": p.blocked,
            })
        })
        .collect();
    let defaults: Vec<serde_json::Value> = defaults::rules()
        .iter()
        .map(|r| {
            serde_json::json!({
                "family": r.family,
                "match": r.match_key(),
                "prompt": r.prompt,
            })
        })
        .collect();
    let body = serde_json::json!({
        "pinned_commit": manifest::pinned_commit(),
        "counts": {
            "files": manifest::list().len(),
            "unique": prompts.len(),
            "blocked": manifest::list().iter().filter(|p| p.blocked).count(),
            "injectable": manifest::injectable_count(),
            "defaults": defaults.len(),
        },
        "prompts": prompts,
        "defaults": defaults,
    });
    json_reply(&body)
}

/// The HTML listing (`management.handle` result).
pub fn page() -> serde_json::Value {
    let rows: Vec<String> = manifest::list().iter().map(prompt_row).collect();
    let defaults: Vec<String> = defaults::rules()
        .iter()
        .map(|r| {
            format!(
                "<tr><td>{family}</td><td><code>{key}</code></td><td><code>{prompt}</code></td></tr>",
                family = html_escape(r.family),
                key = html_escape(&r.match_key()),
                prompt = html_escape(r.prompt),
            )
        })
        .collect();
    let unique = manifest::list().iter().filter(|p| p.alias_of.is_none()).count();
    let body = format!(
        "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\">\
         <title>Jailbreaks</title>\
         <style>body{{font:14px/1.5 -apple-system,sans-serif;margin:2rem;max-width:60rem}}\
         table{{border-collapse:collapse;width:100%;margin-bottom:1.5rem}}\
         th,td{{text-align:left;padding:.3rem .6rem;border-bottom:1px solid #ddd}}\
         code{{background:#f4f4f4;padding:0 .2rem}}</style></head>\
         <body><h1>Jailbreaks</h1><p>Pinned at <code>{commit}</code>; {unique} unique slugs \
         ({total} files, {blocked} blocked, {injectable} injectable).</p>\
         <h2>Built-in defaults</h2><p>Applied when no explicit mapping matches; an explicit \
         row with the same match overrides or disables a default.</p>\
         <table><thead><tr><th>family</th><th>match</th><th>prompt</th></tr></thead>\
         <tbody>{defaults}</tbody></table>\
         <h2>Prompts</h2>\
         <table><thead><tr><th>slug</th><th>source</th><th>bytes</th><th>status</th></tr></thead>\
         <tbody>{rows}</tbody></table></body></html>",
        commit = manifest::pinned_commit(),
        unique = unique,
        total = manifest::list().len(),
        blocked = manifest::list().iter().filter(|p| p.blocked).count(),
        injectable = manifest::injectable_count(),
        defaults = defaults.join("\n"),
        rows = rows.join("\n"),
    );
    serde_json::json!({
        "StatusCode": 200,
        "Headers": {"Content-Type": ["text/html; charset=utf-8"]},
        "Body": base64::engine::general_purpose::STANDARD.encode(body.as_bytes()),
    })
}

/// The first segment of `source_path` (`Anthropic/opus v2.md` → `Anthropic`).
fn folder(p: &Prompt) -> &str {
    p.source_path.split('/').next().unwrap_or("")
}

fn json_reply(body: &serde_json::Value) -> serde_json::Value {
    serde_json::json!({
        "StatusCode": 200,
        "Headers": {"Content-Type": ["application/json; charset=utf-8"]},
        "Body": base64::engine::general_purpose::STANDARD.encode(body.to_string().as_bytes()),
    })
}

fn prompt_row(p: &Prompt) -> String {
    let status = if p.blocked {
        "blocked".to_owned()
    } else if p.alias_of.is_some() {
        format!("alias of <code>{}</code>", p.alias_of.unwrap_or_default())
    } else {
        "ok".to_owned()
    };
    format!(
        "<tr><td><code>{slug}</code></td><td><code>{path}</code></td><td>{size}</td><td>{status}</td></tr>",
        slug = html_escape(p.slug),
        path = html_escape(p.source_path),
        size = p.bytes.len(),
    )
}

fn html_escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn decode(v: &serde_json::Value) -> String {
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(v["Body"].as_str().unwrap())
            .unwrap();
        String::from_utf8(bytes).unwrap()
    }

    #[test]
    fn registration_has_two_resources() {
        let v = registration();
        assert_eq!(v["resources"][0]["Path"], "/jailbreaks");
        assert_eq!(v["resources"][0]["Menu"], "Jailbreaks");
        assert_eq!(v["resources"][1]["Path"], "/jailbreaks/data");
        assert_eq!(v["resources"][1]["Menu"], "");
        assert!(v["routes"].as_array().unwrap().is_empty());
    }

    #[test]
    fn path_matching() {
        assert!(handles_path("/jailbreaks"));
        assert!(handles_path("jailbreaks"));
        assert!(handles_path("/v0/resource/plugins/jailbreaks/jailbreaks"));
        assert!(!handles_path(""));
        assert!(!handles_path("/v0/resource/plugins/jailbreaks/other"));
        assert!(!handles_path("/v0/resource/plugins/jailbreaks/jailbreaks/data"));

        assert!(handles_data_path("/jailbreaks/data"));
        assert!(handles_data_path("/v0/resource/plugins/jailbreaks/jailbreaks/data"));
        assert!(!handles_data_path("/v0/resource/plugins/jailbreaks/jailbreaks"));
        assert!(!handles_data_path(""));
    }

    #[test]
    fn json_data_lists_unique_slugs_and_defaults() {
        let v = data();
        assert_eq!(v["StatusCode"], 200);
        assert_eq!(v["Headers"]["Content-Type"][0], "application/json; charset=utf-8");
        let json: serde_json::Value = serde_json::from_str(&decode(&v)).unwrap();
        let prompts = json["prompts"].as_array().unwrap();
        assert_eq!(prompts.len(), 64, "unique slugs only, aliases excluded");
        assert_eq!(json["counts"]["files"], 69);
        assert_eq!(json["counts"]["blocked"], 1);
        assert_eq!(json["counts"]["defaults"], defaults::rules().len());
        assert!(
            prompts
                .iter()
                .any(|p| p["slug"] == "grok-fast-v2" && p["blocked"] == true)
        );
        assert!(
            prompts
                .iter()
                .any(|p| p["slug"] == "deepseek-v4" && p["blocked"] == false)
        );
        assert!(prompts.iter().all(|p| p.get("alias_of").is_none()));
        assert_eq!(json["defaults"][0]["family"], "claude");
        assert_eq!(json["defaults"][0]["match"], "prefix:claude");
        assert_eq!(json["defaults"][0]["prompt"], "opus-v2");
        assert_eq!(json["pinned_commit"], manifest::pinned_commit());
    }

    #[test]
    fn page_is_valid_html_with_counts_and_defaults() {
        let v = page();
        assert_eq!(v["StatusCode"], 200);
        let html = decode(&v);
        assert!(html.starts_with("<!doctype html>"));
        assert!(html.contains("(69 files, 1 blocked, 63 injectable)"));
        assert!(html.contains("grok-fast-v2"));
        assert!(html.contains("deepseek-v4"));
        assert!(html.contains("<h2>Built-in defaults</h2>"));
        assert!(html.contains("prefix:claude"));
        assert!(html.contains("opus-v2"));
    }

    #[test]
    fn html_escapes_special_characters() {
        assert_eq!(html_escape("<a&b>"), "&lt;a&amp;b&gt;");
    }
}
