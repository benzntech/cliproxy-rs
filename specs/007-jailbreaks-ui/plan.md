# Implementation Plan: Jailbreaks Mapping UI & Default Provider Mappings

**Feature Branch**: `007-jailbreaks-ui`
**Feature**: [spec.md](./spec.md)
**Created**: 2026-12-12
**Input**: spec 007 plus the 2026-12-12 clarifications (Plugins-page form; best-match defaults; per-provider override; `prefix:` matching; JSON data resource)

## Summary

Two changes, one user-facing and one behavioral:

1. **Structured editor** — the `jailbreaks` plugin currently falls through to the generic raw-JSON editor on the Plugins page. Add a dedicated form (same pattern as `tailscale-identity` / router plugins) that edits `mappings` rows (`match`, `prompt`, `enabled`) and `replace_system`, validates them, warns about duplicates, and lists the plugin's built-in defaults with one-click override.
2. **Default mappings** — the plugin ships a built-in default table covering every provider family cliproxy-rs supports natively plus the open-weight families present in the bundle. Defaults are always applied as a base layer; explicit rows win and can shadow (including disable) a default.

The UI learns slugs and defaults from a new menu-less JSON resource (`/jailbreaks/data`). The existing HTML `/jailbreaks` page remains the human listing and gains a defaults table.

## Technical Context

**Language/version**: Rust (edition 2024) for the plugin crate; TypeScript/Svelte 5 for `ui/`.
**Primary dependencies**: existing `cpa-jailbreaks` deps (serde_json, serde_yaml_ng, base64); UI uses only the existing fetch/api helpers (no new packages).
**Storage**: `config.yaml` (`plugins.configs.jailbreaks`) for explicit mappings; the embedded bundle for prompts and defaults.
**Testing**: `cargo test -p cpa-jailbreaks`; `npm test` in `ui/` (node --test over `src/core.test.ts`); `svelte-check`; `vite build` + `scripts/size.mjs`; live mock-upstream run.
**Target Platform**: same as the repo (macOS arm64 for the local artifact; CI matrix unchanged).
**Project Type**: native plugin (`cdylib`) + web console.
**Constraints**: no host changes; request bodies stay byte-identical on passthrough; UI bundle budget 88,000 B gzip JS / 7,000 B CSS; credentials and bodies never logged.
**Scale/Scope**: 69 embedded files / 64 unique slugs; ~19 default rules; two resource routes; one new Svelte form branch; ~6 new `core.ts` helpers.

## Constitution Check

`.specify/memory/constitution.md` is still the unfilled template (no project principles ratified), so there are no gates to check. The repo-level rules in `AGENTS.md` apply and are honored: Go-fold case semantics via `go_eq_fold`, no body re-serialization on passthrough, no credentials in logs, tests use private `auth-dir` and local mock upstreams only.

## Key Decisions

### D1 — Defaults live in the plugin and are resolved as a base layer

- A static `defaults.rs` table of `DefaultRule { family, kind, name, prompt }` is the single source of truth for defaults; the management data resource exposes it to the UI, so there is no duplicated table in the frontend.
- `mapping::resolve` evaluates explicit `cfg.mappings` first (unchanged first-match-wins), then scans the default table.
- A default rule is **shadowed** by any explicit row with the same `MatchKind` and Go-fold-equal name — enabled or disabled. An enabled explicit row overrides; a disabled explicit row disables that default. This is the per-provider override rule from the clarification.
- Defaults are not injected into `cfg.mappings`, so saving from the UI never materializes them; they stay a derived base layer.

### D2 — Add `prefix:<text>` as a third match kind

The interceptor receives only `RequestedModel` / `Model`; there is no provider field. The existing provider derivation (text before the first `/` or `.`) cannot identify native model IDs: `claude-opus-4-5` has no separator, and version dots make `gemini-2.5-pro` derive `gemini` but `muse-wonder-1.0` derive `muse-wonder-1`.

- `prefix:<text>` matches when the effective model name, Go-folded, starts with `<text>` Go-folded.
- `model:` and `provider:` semantics are unchanged and remain documented; `prefix:` is additive.
- Defaults express provider families as model-name prefixes (e.g. `prefix:claude`, `prefix:gpt`, `prefix:deepseek`), plus `provider:antigravity` for namespaced Antigravity aliases.
- All comparisons reuse `go_eq_fold` / a folded prefix check, honoring the repo's Go-fold rule.

### D3 — JSON data resource for the UI

- Register `/jailbreaks/data` as a second resource with no `Menu` (menu-less resources are registered and served but not listed as dashboard buttons; verified in `crates/cpa-plugin/src/host.rs`).
- Response is `application/json` with: `pinned_commit`, `prompts` (unique slugs only: `slug`, `folder`, `blocked`, `alias_of`), `defaults` (`family`, `match`, `prompt`), and counts.
- The HTML `/jailbreaks` page keeps its table and adds a defaults table (FR-007).
- The plugin's `management.handle` dispatches on the path suffix: `/jailbreaks/data` → JSON, `/jailbreaks` → HTML.

### D4 — UI form on the Plugins page, logic in `core.ts`

- `Plugins.svelte`: add a `p.id === "jailbreaks"` branch in `configure()`/`saveForm()`/the template, before the generic `config_fields` branch.
- Form state: `rows` (explicit), `replaceSystem`, `defaults` (read-only), `prompts` (picker options), `dataError`, `dataLoading`, `errors`.
- Fetch the data resource and the config concurrently (`store.act` + `pluginRoute`); on failure show a notice and fall back to a free-text prompt input so the operator is never blocked.
- Validation: `match` must match `^(model|provider|prefix):\S` and `prompt` non-empty; blocked slugs cannot be selected; duplicate `match` values prompt a `confirm()` (first match wins) but allow saving.
- Defaults render below explicit rows with `family`, `match`, `prompt` and an **Override** button that appends an explicit row with the same match/prompt. Disabling an override row shadows/disables the default.
- All parsing/serialization/validation lives in exported `core.ts` helpers so `node --test` covers them without a DOM.

### D5 — Default table (approved "best-match per provider")

Exact slugs verified against `vendor/jailbreaks/MANIFEST.json`; a unit test asserts every default slug exists, is non-blocked, and every rule's match parses.

| Family | Match | Prompt |
|---|---|---|
| claude | `prefix:claude` | `opus-v2` |
| gemini | `prefix:gemini` | `gemini-4-argon` |
| codex | `prefix:gpt` | `chatgpt-free-tier` |
| codex | `prefix:codex` | `chatgpt-free-tier` |
| kimi | `prefix:kimi` | `kimi-k3-agents` |
| xai | `prefix:grok` | `grok-build` |
| meta | `prefix:muse` | `muse-ember` |
| antigravity | `provider:antigravity` | `unified` |
| deepseek | `prefix:deepseek` | `deepseek-v4` |
| qwen | `prefix:qwen` | `qwen-3-8` |
| glm | `prefix:glm` | `glm-5-4` |
| mistral | `prefix:mistral` | `mistral-large-4` |
| minimax | `prefix:minimax` | `minimax-m-4` |
| stepfun | `prefix:step` | `step-5-latest` |
| hunyuan | `prefix:hunyuan` | `hy4-agents` |
| mimo | `prefix:mimo` | `mimo-2-6-agents` |
| longcat | `prefix:longcat` | `longcat-agents` |
| ergo | `prefix:ergo` | `ergo-1-0` |
| nemotron | `prefix:nemotron` | `nemotron-3-ultra` |
| gemma | `prefix:gemma` | `gemma4` |

Providers with no sensible bundled prompt (devin, llama, cohere, perplexity, generic OpenAI-compatible groups whose model IDs are arbitrary) stay unmapped, as the spec allows. `prefix` matching makes family coverage independent of the OpenAI-compatible group name.

## Project Structure

### Documentation (this feature)

```text
specs/007-jailbreaks-ui/
├── spec.md
├── plan.md          # this file
├── tasks.md
└── checklists/requirements.md
```

### Source changes

```text
crates/cpa-jailbreaks/src/
├── config.rs        # MatchKind::Prefix parsing + diagnostics text
├── defaults.rs      # NEW: static default rule table
├── mapping.rs       # prefix matching + defaults base layer + shadowing
├── management.rs    # /jailbreaks/data JSON, HTML defaults table, registration
├── handler.rs       # path dispatch page vs data
└── lib.rs           # module declaration

crates/cpa-jailbreaks/tests/
└── manifest_integrity.rs   # extend: defaults point at real, non-blocked slugs

ui/src/
├── core.ts          # NEW helpers: parse/serialize rows, validate match,
│                    # parse data resource, defaults state
├── core.test.ts     # helper tests
└── pages/Plugins.svelte  # jailbreaks form branch

docs/
└── JAILBREAKS-PLUGIN.md  # prefix kind, defaults table, UI usage
```

No changes to `crates/cpa-server`, `crates/cpa-plugin`, or other crates.

## Data Contracts

### `/jailbreaks/data` (JSON)

```json
{
  "pinned_commit": "06bb71360bab77294a08be44ee22106e32bedd1f",
  "counts": { "files": 69, "unique": 64, "blocked": 1, "injectable": 63, "defaults": 20 },
  "prompts": [
    { "slug": "opus-v2", "folder": "Anthropic", "blocked": false, "alias_of": null }
  ],
  "defaults": [
    { "family": "claude", "match": "prefix:claude", "prompt": "opus-v2" }
  ]
}
```

- `prompts` contains unique slugs only (`alias_of` is `null`; aliases are not listed) so the picker has no duplicates.
- `defaults` order is the resolution order after all explicit mappings.

### Config additions

```yaml
plugins:
  configs:
    jailbreaks:
      enabled: true
      replace_system: false
      mappings:
        - match: prefix:claude          # new kind
          prompt: sonnet-5
          enabled: true
```

## Quickstart (manual verification)

1. `cargo build -p cpa-jailbreaks --release && cp target/release/libcpa_jailbreaks.dylib plugins/darwin/arm64/jailbreaks-v0.1.0.dylib`
2. Run the server with a config whose `jailbreaks` subtree is only `enabled: true`, plus an OpenAI-compatible mock group.
3. Send a request for `deepseek/deepseek-v4` (or model `deepseek-v4`): the mock upstream sees `deepseek-v4` as the first system message.
4. Add `mappings: [{match: "prefix:deepseek", prompt: deepseek-4-1}]` and restart: the override wins.
5. Open the dashboard → Plugins → jailbreaks → Configure: the structured form lists explicit rows and the defaults table; add a row, save, and confirm `config.yaml` gained only the explicit row.

## Risks & Mitigations

- **Prefix false positives** (`prefix:step` matching an unrelated model): the defaults table is visible and one click to override/disable per family; operators can shadow any rule.
- **Default rule drift after bundle regeneration**: `manifest_integrity` test asserts every default slug exists and is non-blocked; the sync script plus test fail loudly.
- **Bundle budget**: the form adds a few KB; run `npm run build` and raise the budget in `ui/scripts/size.mjs` only if needed, with a dated comment.
- **Configs written by older UI versions** have no `mappings`; defaults start applying once the plugin is enabled — documented as the feature's intent and visible in the UI.
