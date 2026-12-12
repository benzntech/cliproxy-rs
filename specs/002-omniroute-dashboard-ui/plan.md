# Implementation Plan: OmniRoute-Style Combos, Routing & Multi-Provider Dashboard UI

**Branch**: `002-omniroute-dashboard-ui` | **Date**: 2026-12-08 | **Spec**: [spec.md](./spec.md)

## Summary

Add a first-class **Routing** (`routing`) page to `cliproxy-rs` Web UI (`ui/src/pages/Routing.svelte`) modeled after OmniRoute's unified router dashboard, plus in-place key/model editing and expanded presets in `ui/src/pages/Providers.svelte`.

## Technical Context

- **Frontend**: Svelte 5, TypeScript, Vite (`ui/src/`), embedded into `crates/cpa-server` via `ui/dist-panel/management.html`.
- **Live OmniRoute Stats**: Fetched from `/v0/management/plugins/omniroute-router` via `pluginRoute()` and parsed with a pure DOM/string parser (`parseOmniRouteHTML`) into structured cards, model rows, and credential rows.
- **Combos Persistence**: Read/written via `configValue(fieldPath("plugins/configs/omniroute-router"))` and `api(..., "PUT", ...)`.
- **Fallback**: When `omniroute-router` is not installed/enabled, `Routing.svelte` still renders global `routing.strategy`, server-wide credential health (`store.creds.data`), and a direct link to `Plugins`.

## Project Structure

```text
ui/src/
├── App.svelte                 # Register Routing page
├── store.svelte.ts            # Add ["routing", "Routing"] to sidebar pages
├── core.ts                    # Expand PROVIDER_PRESETS; add parseOmniRouteHTML + moveTarget helper
├── core.test.ts               # Unit tests for parseOmniRouteHTML, moveTarget, expanded presets
└── pages/
    ├── Routing.svelte         # New OmniRoute-style dashboard: KPI cards, Combos builder, Models & Credentials tables, Reset cooldowns
    └── Providers.svelte       # In-place Add key & Add/Remove model on existing groups + expanded presets
```
