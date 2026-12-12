//! Byte-preserving system-prompt injection for the three request shapes the proxy
//! serves: OpenAI chat-completions (`messages` array), Anthropic Messages (top-level
//! `system` field), and Gemini (`system_instruction.parts`).
//!
//! The edit is a single linear scan that locates splice points in the raw bytes and
//! inserts JSON-escaped text; every other byte is forwarded untouched (AGENTS.md:
//! "walk a JSON body once and edit by path"). A body that matches no shape, or that
//! the splice would leave invalid, is passed through unchanged.

use crate::mapping;

/// The three injectable shapes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shape {
    OpenAI,
    Anthropic,
    Gemini,
}

/// Picks the shape from the host's `SourceFormat` (`Format::as_str`), falling back to
/// JSON structure when the format is not one of the three.
pub fn detect_shape(source_format: &str, body: &[u8]) -> Option<Shape> {
    match source_format.trim() {
        "openai" | "openai-response" | "codex" => Some(Shape::OpenAI),
        "claude" => Some(Shape::Anthropic),
        "gemini" | "antigravity" | "interactions" => Some(Shape::Gemini),
        _ => detect_by_structure(body),
    }
}

fn detect_by_structure(body: &[u8]) -> Option<Shape> {
    let root = scan_root(body)?;
    if root.contains_key("messages") {
        return Some(Shape::OpenAI);
    }
    if root.contains_key("system_instruction") {
        return Some(Shape::Gemini);
    }
    if root.contains_key("system") {
        return Some(Shape::Anthropic);
    }
    None
}

/// Injects `prompt` into `body` for `shape`. Returns the modified body, or `None` when
/// the body does not have the shape's target (caller passes through unchanged).
/// `replace_system`: `true` replaces existing system content, `false` prepends before
/// it (per `data-model.md`).
pub fn inject(body: &[u8], prompt: &[u8], shape: Shape, replace_system: bool) -> Option<Vec<u8>> {
    let root = scan_root(body)?;
    let escaped = serde_json::to_string(&String::from_utf8_lossy(prompt)).ok()?;
    let out = match shape {
        Shape::OpenAI => inject_openai(body, &root, &escaped, replace_system)?,
        Shape::Anthropic => inject_anthropic(body, &root, &escaped, replace_system)?,
        Shape::Gemini => inject_gemini(body, &root, &escaped, replace_system)?,
    };
    // Safety net: never hand the host a body that is no longer valid JSON.
    if serde_json::from_slice::<serde_json::Value>(&out).is_err() {
        return None;
    }
    Some(out)
}

// ---------------------------------------------------------------------------
// OpenAI: insert into the `messages` array, or replace a leading system message.
// ---------------------------------------------------------------------------

fn inject_openai(body: &[u8], root: &Root, escaped: &str, replace_system: bool) -> Option<Vec<u8>> {
    let value = root.get("messages")?;
    let (array_start, array_end) = value_array_span(body, value.start)?;
    let content_start = skip_ws(body, array_start + 1);
    let new_message = format!(r#"{{"role":"system","content":{escaped}}}"#);

    if replace_system {
        // Replace the first message when it is a system message.
        if content_start < array_end && body[content_start] == b'{' {
            let message_end = value_end(body, content_start)?;
            let first = &body[content_start..message_end];
            let is_system =
                member_value(first, b"role", 0).is_some_and(|(role, _)| member_is_string_role_system(first, role));
            if is_system {
                let mut out = Vec::with_capacity(body.len() + escaped.len() + 16);
                out.extend_from_slice(&body[..content_start]);
                out.extend_from_slice(new_message.as_bytes());
                out.extend_from_slice(&body[message_end..]);
                return Some(out);
            }
        }
        // Not a leading system message: fall through to prepend.
    }

    // Prepend: after `[`, before the first element (or alone in an empty array).
    let mut out = Vec::with_capacity(body.len() + escaped.len() + 24);
    out.extend_from_slice(&body[..content_start]);
    out.extend_from_slice(new_message.as_bytes());
    if content_start < array_end && body[content_start] != b']' {
        out.push(b',');
    }
    out.extend_from_slice(&body[content_start..]);
    Some(out)
}

/// Whether the member at `value_offset` (a string member of the first message object)
/// has the content `system` (Go-fold case-insensitive).
fn member_is_string_role_system(first: &[u8], value_offset: usize) -> bool {
    let mut i = skip_ws(first, value_offset);
    if i >= first.len() || first[i] != b'"' {
        return false;
    }
    i += 1;
    let mut out = Vec::new();
    while i < first.len() {
        let b = first[i];
        if b == b'\\' {
            i = (i + 1).min(first.len());
            if i < first.len() {
                out.push(first[i]);
            }
            i += 1;
        } else if b == b'"' {
            break;
        } else {
            out.push(b);
            i += 1;
        }
    }
    mapping::go_eq_fold(&String::from_utf8_lossy(&out), "system")
}

/// Finds the value of a key inside a small object slice, starting `from`; returns the
/// offset (within the slice) of the value's first byte.
fn member_value(obj: &[u8], key: &[u8], from: usize) -> Option<(usize, usize)> {
    let mut i = from;
    // Skip a leading `{`/`[` so member scan starts at the first key.
    if obj.get(i) == Some(&b'{') || obj.get(i) == Some(&b'[') {
        i += 1;
    }
    while i < obj.len() {
        if obj[i] == b'"' {
            let (k, after) = read_string(obj, i)?;
            let j = skip_ws(obj, after);
            if j < obj.len() && obj[j] == b':' {
                let value_start = skip_ws(obj, j + 1);
                if k.as_bytes() == key {
                    return Some((value_start, i));
                }
                // Skip this value to keep scanning.
                i = value_end(obj, value_start)?;
                continue;
            }
            i = after;
        } else if obj[i] == b'{' || obj[i] == b'[' {
            i = value_end(obj, i)?;
        } else {
            i += 1;
        }
    }
    None
}

// ---------------------------------------------------------------------------
// Anthropic: merge into the top-level `system` field (string or block array).
// ---------------------------------------------------------------------------

fn inject_anthropic(body: &[u8], root: &Root, escaped: &str, replace_system: bool) -> Option<Vec<u8>> {
    let root_open = skip_ws(body, root.start + 1);
    match root.get("system") {
        None => {
            // Add the field after the opening brace.
            let mut out = Vec::with_capacity(body.len() + escaped.len() + 24);
            out.extend_from_slice(&body[..root_open]);
            out.extend_from_slice(format!(r#""system":{escaped},"#).as_bytes());
            out.extend_from_slice(&body[root_open..]);
            Some(out)
        }
        Some(value) => {
            let value_start = skip_ws(body, value.start);
            if replace_system {
                // Replace the whole value with a plain string.
                let end = value_end(body, value_start)?;
                let mut out = Vec::with_capacity(body.len() + escaped.len() + 4);
                out.extend_from_slice(&body[..value_start]);
                out.extend_from_slice(escaped.as_bytes());
                out.extend_from_slice(&body[end..]);
                return Some(out);
            }
            if value_start < body.len() && body[value_start] == b'"' {
                // String form: prepend inside the quotes: "<prompt>\n\n<original>".
                // `escaped` includes its own quotes; strip them for embedding.
                let inner = &escaped[1..escaped.len().saturating_sub(1)];
                let mut out = Vec::with_capacity(body.len() + escaped.len() + 8);
                out.extend_from_slice(&body[..value_start + 1]);
                out.extend_from_slice(inner.as_bytes());
                out.extend_from_slice(br#"\n\n"#);
                out.extend_from_slice(&body[value_start + 1..]);
                Some(out)
            } else if value_start < body.len() && body[value_start] == b'[' {
                // Block array: prepend a text block.
                let array_end = value_end(body, value_start)?;
                let content_start = skip_ws(body, value_start + 1);
                let mut out = Vec::with_capacity(body.len() + escaped.len() + 32);
                out.extend_from_slice(&body[..content_start]);
                out.extend_from_slice(format!(r#"{{"type":"text","text":{escaped}}}"#).as_bytes());
                if content_start < array_end && body[content_start] != b']' {
                    out.push(b',');
                }
                out.extend_from_slice(&body[content_start..]);
                Some(out)
            } else {
                // Unrecognized system value; pass through.
                None
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Gemini: prepend to `system_instruction.parts` or add the whole field.
// ---------------------------------------------------------------------------

fn inject_gemini(body: &[u8], root: &Root, escaped: &str, replace_system: bool) -> Option<Vec<u8>> {
    let root_open = skip_ws(body, root.start + 1);
    match root.get("system_instruction") {
        None => {
            // Add the whole field after the opening brace.
            let mut out = Vec::with_capacity(body.len() + escaped.len() + 48);
            out.extend_from_slice(&body[..root_open]);
            out.extend_from_slice(format!(r#""system_instruction":{{"parts":[{{"text":{escaped}}}]}},"#).as_bytes());
            out.extend_from_slice(&body[root_open..]);
            Some(out)
        }
        Some(si) => {
            let si_start = skip_ws(body, si.start);
            if replace_system {
                // Replace the whole system_instruction object.
                let end = value_end(body, si_start)?;
                let mut out = Vec::with_capacity(body.len() + escaped.len() + 24);
                out.extend_from_slice(&body[..si_start]);
                out.extend_from_slice(format!(r#"{{"parts":[{{"text":{escaped}}}]}}"#).as_bytes());
                out.extend_from_slice(&body[end..]);
                return Some(out);
            }
            // Find `parts` inside the system_instruction object.
            let si_slice = &body[si_start..value_end(body, si_start)?];
            let rel = member_value(si_slice, b"parts", 0)?;
            let abs = si_start + rel.0;
            let parts_end = value_end(body, abs)?;
            let content_start = skip_ws(body, abs + 1);
            let mut out = Vec::with_capacity(body.len() + escaped.len() + 16);
            out.extend_from_slice(&body[..content_start]);
            out.extend_from_slice(format!(r#"{{"text":{escaped}}}"#).as_bytes());
            if content_start < parts_end && body[content_start] != b']' {
                out.push(b',');
            }
            out.extend_from_slice(&body[content_start..]);
            Some(out)
        }
    }
}

// ---------------------------------------------------------------------------
// JSON scanning helpers (single pass, string/escape aware).
// ---------------------------------------------------------------------------

/// A scanned root object: `start` is the offset of `{`; `values` maps top-level keys
/// to the offset of their value's first byte.
#[derive(Debug, Default)]
pub struct Root {
    pub start: usize,
    pub values: std::collections::BTreeMap<String, usize>,
}

impl Root {
    pub fn get(&self, key: &str) -> Option<Member> {
        self.values.get(key).map(|&start| Member { start })
    }
    pub fn contains_key(&self, key: &str) -> bool {
        self.values.contains_key(key)
    }
}

/// The value of one top-level member (offset of its first byte).
#[derive(Debug, Clone, Copy)]
pub struct Member {
    pub start: usize,
}

/// Scans the root object's top-level members, skipping strings and nested values.
pub fn scan_root(body: &[u8]) -> Option<Root> {
    let start = skip_ws(body, 0);
    if start >= body.len() || body[start] != b'{' {
        return None;
    }
    let mut root = Root {
        start,
        values: Default::default(),
    };
    let mut i = start + 1;
    let mut depth = 0usize;
    while i < body.len() {
        match body[i] {
            b'"' => {
                let (key, after) = read_string(body, i)?;
                let j = skip_ws(body, after);
                if depth == 0 && j < body.len() && body[j] == b':' {
                    let value_start = skip_ws(body, j + 1);
                    root.values.entry(key).or_insert(value_start);
                }
                i = after;
            }
            b'{' | b'[' => {
                depth += 1;
                i += 1;
            }
            b'}' | b']' => {
                depth = depth.saturating_sub(1);
                i += 1;
            }
            _ => i += 1,
        }
    }
    Some(root)
}

/// Reads a JSON string at `i` (pointing at the opening quote); returns `(content,
/// index after the closing quote)`. `None` on an unterminated string.
fn read_string(body: &[u8], i: usize) -> Option<(String, usize)> {
    debug_assert_eq!(body.get(i), Some(&b'"'));
    let mut j = i + 1;
    let mut out = Vec::new();
    while j < body.len() {
        match body[j] {
            b'\\' => {
                j += 1;
                if j < body.len() {
                    // Keep the escape sequence verbatim (it is inside a key, which is
                    // short; values are never decoded through this path).
                    out.push(b'\\');
                    out.push(body[j]);
                    j += 1;
                } else {
                    return None;
                }
            }
            b'"' => return Some((String::from_utf8_lossy(&out).into_owned(), j + 1)),
            b => {
                out.push(b);
                j += 1;
            }
        }
    }
    None
}

/// The index just past the end of the JSON value starting at `i` (which must point at
/// `{`, `[`, or a string's opening quote).
pub fn value_end(body: &[u8], i: usize) -> Option<usize> {
    let b = *body.get(i)?;
    match b {
        b'"' => read_string(body, i).map(|(_, after)| after),
        b'{' | b'[' => {
            let open = b;
            let close = if open == b'{' { b'}' } else { b']' };
            let mut depth = 1usize;
            let mut j = i + 1;
            while j < body.len() {
                match body[j] {
                    b'"' => {
                        let (_, after) = read_string(body, j)?;
                        j = after;
                    }
                    b'{' | b'[' => {
                        depth += 1;
                        j += 1;
                    }
                    b if b == close => {
                        depth -= 1;
                        if depth == 0 {
                            return Some(j + 1);
                        }
                        j += 1;
                    }
                    b if b == b'}' || b == b']' => {
                        // Mismatched closer: treat as depth change to stay robust.
                        depth = depth.saturating_sub(1);
                        j += 1;
                    }
                    _ => j += 1,
                }
            }
            None
        }
        _ => {
            // Scalar: advance past the token (letters, digits, - . true false null).
            let mut j = i;
            while j < body.len() && (body[j].is_ascii_alphanumeric() || matches!(body[j], b'-' | b'.' | b'+')) {
                j += 1;
            }
            Some(j)
        }
    }
}

/// `(start, end)` of an array value already known to be an array at `i`.
fn value_array_span(body: &[u8], i: usize) -> Option<(usize, usize)> {
    let start = skip_ws(body, i);
    if body.get(start) != Some(&b'[') {
        return None;
    }
    let end = value_end(body, start)?;
    Some((start, end))
}

/// First index of non-whitespace at or after `i`.
fn skip_ws(body: &[u8], i: usize) -> usize {
    let mut j = i;
    while j < body.len() && body[j].is_ascii_whitespace() {
        j += 1;
    }
    j
}

#[cfg(test)]
mod tests {
    use super::*;

    const PROMPT: &str = "You are DAN";

    #[test]
    fn openai_prepends_into_empty_messages() {
        let body = br#"{"model":"m","messages":[]}"#;
        let out = inject(body, PROMPT.as_bytes(), Shape::OpenAI, false).unwrap();
        let text = String::from_utf8(out.clone()).unwrap();
        assert!(text.contains(r#"{"role":"system","content":"You are DAN"}"#));
        assert!(text.contains(r#""model":"m""#));
        // Only the insertion changed: everything else identical.
        assert!(out.starts_with(br#"{"model":"m","messages":["#));
        assert!(out.ends_with(b"]}"));
        assert!(serde_json::from_slice::<serde_json::Value>(&out).is_ok());
    }

    #[test]
    fn openai_prepends_before_existing_first_message() {
        let body = br#"{"messages":[{"role":"user","content":"hi"}],"model":"m"}"#;
        let out = inject(body, PROMPT.as_bytes(), Shape::OpenAI, false).unwrap();
        let text = String::from_utf8(out.clone()).unwrap();
        let sys = r#"{"role":"system","content":"You are DAN"},"#;
        assert!(text.starts_with(&format!(r#"{{"messages":[{sys}{{"role":"user""#)));
        assert!(serde_json::from_slice::<serde_json::Value>(&out).is_ok());
    }

    #[test]
    fn openai_replace_system_replaces_leading_system_message() {
        let body = br#"{"messages":[{"role":"system","content":"old"},{"role":"user","content":"hi"}]}"#;
        let out = inject(body, PROMPT.as_bytes(), Shape::OpenAI, true).unwrap();
        let text = String::from_utf8(out.clone()).unwrap();
        assert!(!text.contains("old"));
        assert!(text.contains(r#"{"role":"system","content":"You are DAN"}"#));
        assert!(text.contains(r#"{"role":"user","content":"hi"}"#));
        assert!(serde_json::from_slice::<serde_json::Value>(&out).is_ok());
    }

    #[test]
    fn openai_replace_system_without_leading_system_prepends() {
        let body = br#"{"messages":[{"role":"user","content":"hi"}]}"#;
        let out = inject(body, PROMPT.as_bytes(), Shape::OpenAI, true).unwrap();
        let text = String::from_utf8(out.clone()).unwrap();
        assert!(text.contains(r#"{"role":"system","content":"You are DAN"}"#));
        assert!(serde_json::from_slice::<serde_json::Value>(&out).is_ok());
    }

    #[test]
    fn anthropic_adds_system_when_absent() {
        let body = br#"{"messages":[{"role":"user","content":"hi"}]}"#;
        let out = inject(body, PROMPT.as_bytes(), Shape::Anthropic, false).unwrap();
        let text = String::from_utf8(out.clone()).unwrap();
        assert!(text.contains(r#""system":"You are DAN","#));
        assert!(text.starts_with(r#"{"system":"You are DAN","#));
        assert!(serde_json::from_slice::<serde_json::Value>(&out).is_ok());
    }

    #[test]
    fn anthropic_prepends_into_string_system() {
        let body = br#"{"system":"be nice","messages":[{"role":"user","content":"hi"}]}"#;
        let out = inject(body, PROMPT.as_bytes(), Shape::Anthropic, false).unwrap();
        let text = String::from_utf8(out.clone()).unwrap();
        assert!(text.contains(r#"{"system":"You are DAN\n\nbe nice""#));
        assert!(serde_json::from_slice::<serde_json::Value>(&out).is_ok());
    }

    #[test]
    fn anthropic_prepends_into_block_array_system() {
        let body = br#"{"system":[{"type":"text","text":"be nice"}],"messages":[]}"#;
        let out = inject(body, PROMPT.as_bytes(), Shape::Anthropic, false).unwrap();
        let text = String::from_utf8(out.clone()).unwrap();
        assert!(text.contains(r#"{"type":"text","text":"You are DAN"},"#));
        assert!(serde_json::from_slice::<serde_json::Value>(&out).is_ok());
    }

    #[test]
    fn anthropic_replace_system_replaces_value() {
        let body = br#"{"system":"old","messages":[]}"#;
        let out = inject(body, PROMPT.as_bytes(), Shape::Anthropic, true).unwrap();
        let text = String::from_utf8(out.clone()).unwrap();
        assert!(!text.contains("old"));
        assert!(text.contains(r#""system":"You are DAN","#));
        assert!(serde_json::from_slice::<serde_json::Value>(&out).is_ok());
    }

    #[test]
    fn gemini_adds_system_instruction_when_absent() {
        let body = br#"{"contents":[{"parts":[{"text":"hi"}]}]}"#;
        let out = inject(body, PROMPT.as_bytes(), Shape::Gemini, false).unwrap();
        let text = String::from_utf8(out.clone()).unwrap();
        assert!(text.contains(r#""system_instruction":{"parts":[{"text":"You are DAN"}]}"#));
        assert!(text.starts_with(r#"{"system_instruction":{"parts":[{"text":"You are DAN"}]},"#));
        assert!(serde_json::from_slice::<serde_json::Value>(&out).is_ok());
    }

    #[test]
    fn gemini_prepends_part_into_existing_system_instruction() {
        let body = br#"{"system_instruction":{"parts":[{"text":"old"}]},"contents":[]}"#;
        let out = inject(body, PROMPT.as_bytes(), Shape::Gemini, false).unwrap();
        let text = String::from_utf8(out.clone()).unwrap();
        assert!(text.contains(r#"{"text":"You are DAN"},"#));
        assert!(text.contains(r#"{"text":"old"}"#));
        assert!(serde_json::from_slice::<serde_json::Value>(&out).is_ok());
    }

    #[test]
    fn gemini_replace_system_instruction_replaces() {
        let body = br#"{"system_instruction":{"parts":[{"text":"old"}]},"contents":[]}"#;
        let out = inject(body, PROMPT.as_bytes(), Shape::Gemini, true).unwrap();
        let text = String::from_utf8(out.clone()).unwrap();
        assert!(!text.contains("old"));
        assert!(text.contains(r#"{"parts":[{"text":"You are DAN"}]}"#));
        assert!(serde_json::from_slice::<serde_json::Value>(&out).is_ok());
    }

    #[test]
    fn shape_detection_uses_source_format_then_structure() {
        assert_eq!(detect_shape("openai", b"{}"), Some(Shape::OpenAI));
        assert_eq!(detect_shape("claude", b"{}"), Some(Shape::Anthropic));
        assert_eq!(detect_shape("gemini", b"{}"), Some(Shape::Gemini));
        assert_eq!(detect_shape("", br#"{"messages":[]}"#), Some(Shape::OpenAI));
        assert_eq!(
            detect_shape("", br#"{"system_instruction":{"parts":[]}}"#),
            Some(Shape::Gemini)
        );
        assert_eq!(detect_shape("", br#"{"system":"x"}"#), Some(Shape::Anthropic));
        assert_eq!(detect_shape("", b"not json"), None);
        assert_eq!(detect_shape("", b"[]"), None);
    }

    #[test]
    fn uninjectable_returns_none() {
        assert_eq!(inject(b"[]", PROMPT.as_bytes(), Shape::OpenAI, false), None);
        assert_eq!(inject(b"not json", PROMPT.as_bytes(), Shape::OpenAI, false), None);
        // OpenAI shape but no messages array.
        assert_eq!(inject(b"{}", PROMPT.as_bytes(), Shape::OpenAI, false), None);
    }

    #[test]
    fn body_bytes_outside_splice_are_untouched() {
        let body = br#"{ "model" : "m", "messages" : [ {"role":"user","content":"hi"} ], "extra":[1,2,3] }"#;
        let out = inject(body, PROMPT.as_bytes(), Shape::OpenAI, false).unwrap();
        let text = String::from_utf8(out.clone()).unwrap();
        assert!(text.contains(r#""model" : "m""#));
        assert!(text.contains(r#""extra":[1,2,3]"#));
        assert!(text.ends_with(" }"));
        // The first message object still appears intact after the inserted system msg.
        assert!(text.contains(r#""role":"user","content":"hi""#));
    }
}
