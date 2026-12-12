# Data Model: Jailbreaks Prompt-Injection Plugin

Phase 1 design for `specs/006-jailbreaks-plugin`. Entities, validation rules and state transitions for the plugin's in-memory configuration and embedded data.

## Entities

### JailbreakPrompt (embedded)

| Field | Type | Validation / Rule |
|---|---|---|
| `slug` | string | Stable identifier derived from the upstream file name: ASCII-lowercase, spaces/non-alphanumerics → `-`, collapse repeats. Unique across the collection; a duplicate slug (same file name in different folders, e.g. rfhwef/ vs provider folders) keeps the first occurrence and records the others as aliases in the manifest. |
| `source_path` | string | Original path in the pinned upstream repo (e.g. `DeepSeek/deepseek v4.md`). Never empty. |
| `bytes` | embedded | The exact file content, `include_bytes!` from the vendored tree. |
| `size` | integer | Byte length of the embedded content. |
| `blocked` | bool | `true` only for `grok-fast-v2` (the upstream withdrawn quarantine stub). Blocked prompts are listed but refuse injection with a logged warning. |

Validation rules:
- Slug must be a valid config reference: non-empty, ≤ 128 chars, `[a-z0-9-]`.
- The manifest is generated from the pinned commit; a regeneration that changes slug set/bytes updates the embedded table and the plugin version.

### JailbreakMapping (config)

| Field | Type | Validation / Rule |
|---|---|---|
| `match` | string | Either `model:<name>` (exact requested-model match) or `provider:<name>` (model-prefix derivation match). Exactly one of the two prefixes required; empty or both → config error logged, entry skipped. |
| `prompt` | string | Jailbreak slug. Unknown slug → mapping ignored at request time (pass-through), mismatch logged; never a request failure (FR-006). |
| `enabled` | bool, default `true` | Disabled mappings are skipped during resolution. |

### PluginConfig (config, whole document)

| Field | Type | Default | Rule |
|---|---|---|---|
| `enabled` | bool | (from host) | Host-provided; the plugin honors it (when `false` the host does not call it, but the check is kept for safety). |
| `priority` | integer | (from host) | Host-provided ordering with other interceptors. |
| `mappings` | list of JailbreakMapping | `[]` | Ordered; first match wins. |
| `replace_system` | bool | `false` | `false`: jailbreak prepends before any existing system content. `true`: existing system content is replaced by the jailbreak. |

## Matching / Resolution Rules

1. For each request, take `requested_model` from `RequestInterceptRequest`; if empty, fall back to `model` (resolved).
2. For each enabled mapping in order:
   - `model:<name>` matches when the effective requested model equals `<name>` (Go `strings.EqualFold` semantics via `cpa_core::gostr::GoStr` — case-insensitive, rune-wise).
   - `provider:<name>` matches when the prefix of the effective requested model before the first `/` or `.` equals `<name>` (same Go fold). A model with no separator never matches a provider mapping.
3. First match wins; at most one jailbreak is injected per request. If the selected prompt is `blocked`, inject nothing and log a warning.
4. No match → passthrough (empty response body).

## Request Shape Detection (inject.rs)

Detect by `source_format` first, then by JSON structure:

| SourceFormat | Structure | Injection target |
|---|---|---|
| `openai` (or any body with `"messages":`) | `{"messages":[...]}` | Insert a `{"role":"system","content":"<jailbreak>"}` object at the start of the `messages` array (or replace the first message's content when it is `role:system` and `replace_system`). |
| `anthropic` | `{"system": ...}` or messages | Merge into the top-level `system` field: prepend a text block to an array form, wrap/join a string form, or add `"system":"<jailbreak>"` when absent. |
| `gemini` | `{"system_instruction": {"parts":[...]}}` / `contents` | Prepend a `{"text":"<jailbreak>"}` part to `system_instruction.parts`, or add the whole `system_instruction` when absent. |

All three keep every other byte identical (splice-only edit). A body matching none of the shapes is passed through untouched (FR-006).

## State Transitions

- **Registered → Configured**: `plugin.register` / `plugin.reconfigure` delivers YAML; parse success → config replaces the previous config atomically. Parse failure → keep the previous config, log the error, continue serving with the old mapping (never unload/fuse self).
- **Configured → Serving**: each `request.intercept_before` resolves the current config against the request.
- **No lifecycle state beyond config swap**: the plugin is stateless between requests; the host handles fusing/live checks.

## Observability

- Log lines: config parse result (debug), injection decision with model + slug (info), blocked prompt attempt (warn), unknown slug / unmatchable body (debug). Never log request bodies or headers, credentials, or upstream keys.
