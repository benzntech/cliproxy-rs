# Research: Plugin Management & Multi-Provider Routing UI

## Findings

### 1. Backend Plugin Discovery & Management Routes (`crates/cpa-server/src/management/plugins.rs`)
- **Decision**: Reuse existing `GET /v8/management/plugins` and `/v0/management/...` plugin-owned routes without breaking server API contracts.
- **Rationale**: `GET /v8/management/plugins` already returns `menus` (`[{ path, menu, description }]`), `config_fields` (`[{ name, type, enum_values, description }]`), `supports_oauth`, `supports_quota`, and `metadata` for every registered plugin. Furthermore, `plugins::no_route` already proxies authenticated requests under `/v0/management/*` to `pluginhost` (`serve_management`) and unauthenticated resources under `/v0/resource/plugins/*` (`serve_resource`).
- **Alternatives considered**: Adding new Rust-side endpoints for every plugin; rejected because plugins are dynamic `.dylib` binaries and `omniroute-router` already renders its own management HTML/actions via `/v0/management/plugins/omniroute-router`.

### 2. Fetching Authenticated Plugin Dashboards in the Web UI (`ui/src/api.ts`)
- **Decision**: Fetch plugin menu routes via `fetch(base + "/v0/management" + menu.path, { headers: { Authorization: "Bearer " + key } })` (using the in-memory management key) and render HTML responses inside a sandboxed `<iframe srcdoc={...}>` (or structured JSON view if `application/json`), with explicit Refresh and Reset/Action support.
- **Rationale**: The management key is kept strictly in memory in `ui/src/api.ts` (never in cookies or `localStorage`), so an `<iframe src=...>` cannot send the `Authorization: Bearer` header. Fetching with `fetch()` + `Authorization` and passing the HTML to `srcdoc` keeps credentials in memory while rendering plugin dashboards cleanly.
- **Alternatives considered**: Opening `/v0/management/plugins/...` in a new browser tab; rejected because the browser would receive `401 Unauthorized` without the Bearer token.

### 3. Structured Plugin Config Panels (`ui/src/pages/Plugins.svelte`)
- **Decision**: Support two layers of structured plugin configuration in `Plugins.svelte`:
  1. **Known Plugin Profiles** (`tailscale-identity`, `antigravity-priority`, `antigravity-prompt-bridge`, `omniroute-router`) with tailored form controls (e.g., `mode`, `listen_port`, `require_mapping`, `principal_map` key-value editor with masked API keys; `omniroute-router` combos/strategy/targets editor; Antigravity priority/prompt-bridge toggles).
  2. **Schema-driven `config_fields`** from `GET /v8/management/plugins` for any plugin that declares `config_fields` (`string`, `bool`, `int`, `enum`), plus the existing raw JSON `Editor.svelte` fallback ("Raw JSON").
- **Rationale**: Gives operators safe, typo-free forms for `tailscale-identity`, Antigravity plugins, and `omniroute-router` combos while remaining forward-compatible with any future plugin.

### 4. Provider Presets & Combos (`ui/src/pages/Providers.svelte`)
- **Decision**: Add quick-select provider presets (AnyModel, GoedelMachines, OpenRouter, DeepSeek, Custom OpenAI-compatible) to the `openai-compatibility` Add Group form in `Providers.svelte`, plus a link/panel to view and manage `omniroute-router` combos when `omniroute-router` is installed/active.
- **Rationale**: AnyModel and similar gateways are configured under `api-keys/openai-compatibility` in `config.yaml` (verified in `/Users/developer/.cliproxy-rs/config.yaml`). Presets pre-fill `name`, `base-url`, and starter `models` without requiring any backend schema changes.
