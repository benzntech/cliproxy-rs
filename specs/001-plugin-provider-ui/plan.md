# Implementation Plan: Plugin Management & Multi-Provider Routing UI

**Branch**: `001-plugin-provider-ui` | **Date**: 2026-12-08 | **Spec**: [spec.md](./spec.md)
**Input**: Feature specification from `specs/001-plugin-provider-ui/spec.md`

## Summary

Extend the `cliproxy-rs` Svelte 5 web management console (`ui/src/`) so operators can:
1. Open and interact with management dashboards exposed by any management-API plugin (such as `omniroute-router`) directly inside the `Plugins` page via authenticated fetch + sandboxed `srcdoc` rendering.
2. Configure `tailscale-identity` (`enabled`, `mode`, `listen_port`, `require_mapping`, masked `principal_map`), `antigravity-priority`, `antigravity-prompt-bridge`, and schema-declared `config_fields` plugins through structured forms, while preserving the raw JSON editor fallback.
3. Add third-party OpenAI-compatible providers (AnyModel, GoedelMachines, OpenRouter, etc.) using one-click presets on the `Providers` page, and view/edit `omniroute-router` combos (name, aliases, strategy, ordered `provider:model` targets) in a dedicated structured UI.

## Technical Context

**Language/Version**: TypeScript 5.9, Svelte 5.39, Vite 7.1 (frontend in `ui/`); Rust backend (`crates/cpa-server`) already exposes required endpoints
**Primary Dependencies**: Existing `ui/` toolchain (zero new npm runtime dependencies to respect bundle budget)
**Storage**: Server-side `config.yaml` via `/v8/management/config/*` and `/v0/management/plugins/{id}/config`
**Testing**: `node --experimental-strip-types --test src/core.test.ts scripts/private-auth-dir.test.mjs`, `svelte-check`, `vite build` + `scripts/size.mjs`, plus `cargo test` if any Rust changes are needed
**Target Platform**: Embedded single-file management panel (`ui/dist-panel/management.html`) served by `cpa-server`
**Project Type**: Web UI inside Rust workspace (`cliproxy-rs`)
**Constraints**: `ui/scripts/size.mjs` enforces gzipped JS/CSS budgets (currently 53,800 B JS / 6,853 B CSS; if exceeded by new UI features, budget must be reviewed/updated intentionally alongside keeping code minimal)

## Constitution Check

*Note: `.specify/memory/constitution.md` is currently the uncustomized template; applying standard engineering gates:*
- No new runtime npm dependencies.
- Reuse existing `api.ts` auth & `store.svelte.ts` state/mutation patterns (`store.act`, `store.call`, `configValue`).
- Secrets (`principal_map` keys, provider `api-key`) masked by default with explicit reveal toggle.
- All existing unit tests pass without regression.

## Project Structure

### Documentation (this feature)

```text
specs/001-plugin-provider-ui/
├── plan.md
├── research.md
├── data-model.md
├── quickstart.md
├── contracts/
│   └── ui-management-contract.md
└── tasks.md
```

### Source Code (repository root)

```text
ui/
├── src/
│   ├── api.ts                 # Add authenticated plugin management route helper (text/html/json)
│   ├── core.ts                # Add provider presets & plugin config helpers (pure functions, unit-tested)
│   ├── core.test.ts           # Unit tests for presets & plugin config normalization
│   └── pages/
│       ├── Plugins.svelte     # Plugin menu launcher, dashboard viewer, structured plugin config forms (tailscale-identity, antigravity-*, omniroute-router combos, config_fields)
│       └── Providers.svelte   # Provider presets for openai-compatibility + quick link to routing/combos
└── scripts/
    └── size.mjs               # Bundle size verification
```

## Complexity Tracking

- No backend Rust changes are required unless `cpa-server` fails to forward a plugin menu route or `dist-panel/management.html` needs rebuilding.
- All UI additions are isolated to `ui/src/api.ts`, `ui/src/core.ts`, `ui/src/core.test.ts`, `ui/src/pages/Plugins.svelte`, and `ui/src/pages/Providers.svelte`.
