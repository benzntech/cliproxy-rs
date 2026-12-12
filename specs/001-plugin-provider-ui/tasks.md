# Tasks: Plugin Management & Multi-Provider Routing UI

**Input**: Design documents from `/specs/001-plugin-provider-ui/`
**Prerequisites**: `plan.md`, `spec.md`, `research.md`, `data-model.md`, `contracts/ui-management-contract.md`

## Format: `[ID] [P?] [Story] Description`

- **[P]**: Can run in parallel (different files, no dependencies)
- **[Story]**: Which user story this task belongs to (e.g., US1, US2, US3)
- Include exact file paths in descriptions

---

## Phase 1: Setup & Foundational Helpers

**Purpose**: Pure TypeScript helpers, API client support for plugin management routes, and unit tests.

- [x] T001 Add authenticated plugin management route fetch helper (`pluginEndpoint`, `fetchPluginRoute`) in `ui/src/api.ts` supporting HTML and JSON responses with in-memory Bearer auth
- [x] T002 [P] Add pure helpers for provider presets (`PROVIDER_PRESETS`), `tailscale-identity` config normalization/principal mapping, `omniroute-router` combo parsing/serialization, and `config_fields` defaults in `ui/src/core.ts`
- [x] T003 [P] Add unit tests covering provider presets, `tailscale-identity` principal map helpers, and `omniroute-router` combo normalization in `ui/src/core.test.ts`

---

## Phase 2: User Story 1 - Plugin Management Dashboards (Priority: P1) 🎯 MVP

**Goal**: Operators can open, view, refresh, and reset/interact with any active management-API plugin's dashboard (including `omniroute-router`) directly from the Plugins page.

**Independent Test**: Open Plugins page with `omniroute-router` active, click its menu/Dashboard button, verify HTML dashboard renders inside the console with Refresh and Back controls.

- [x] T004 [US1] Surface plugin `menus` badges/buttons on each active plugin row in `ui/src/pages/Plugins.svelte` (disabled with tooltip/hint when plugin is not `effective_enabled`)
- [x] T005 [US1] Implement in-page plugin dashboard viewer in `ui/src/pages/Plugins.svelte` using `fetchPluginRoute`, sandboxed `<iframe srcdoc>` for HTML, formatted JSON fallback, Refresh button, error/retry state, and Back navigation

---

## Phase 3: User Story 2 - Structured Plugin Configuration & Status (Priority: P1)

**Goal**: Operators can configure `tailscale-identity`, `antigravity-priority`, `antigravity-prompt-bridge`, and any `config_fields`-declared plugin via structured forms with masked secrets and Raw JSON fallback.

**Independent Test**: Click Configure on `tailscale-identity`, toggle `require_mapping`, add/reveal/remove a `principal_map` entry, save, and verify persistence.

- [x] T006 [US2] Add structured `tailscale-identity` form (`enabled`, `mode`, `listen_port`, `require_mapping`, masked `principal_map` key-value editor with Show/Hide toggle) in `ui/src/pages/Plugins.svelte`
- [x] T007 [US2] Add structured configuration form for `antigravity-priority`, `antigravity-prompt-bridge`, and generic schema-driven `config_fields` (`bool`, `enum`, `number`, `string`) in `ui/src/pages/Plugins.svelte` with a "Raw JSON" switch to `Editor.svelte`

---

## Phase 4: User Story 3 - Provider Presets & OmniRoute Combos UI (Priority: P2)

**Goal**: Operators can add third-party/compatible providers (AnyModel, GoedelMachines, OpenRouter, DeepSeek) via presets on `Providers.svelte` and manage `omniroute-router` combos/strategies/targets via a structured editor.

**Independent Test**: On Providers page -> OpenAI-compatibility, click AnyModel preset and verify form pre-fills; on Plugins -> `omniroute-router` Configure, add/reorder a combo and save.

- [x] T008 [P] [US3] Add OpenAI-compatible provider quick-presets (AnyModel, GoedelMachines, OpenRouter, DeepSeek) to the Add Group form in `ui/src/pages/Providers.svelte`
- [x] T009 [US3] Add structured `omniroute-router` combo & strategy editor (global `strategy`, list of combos with `name`, `aliases`, `strategy`, and `provider:model` targets) in `ui/src/pages/Plugins.svelte`
- [x] T010 [US3] Add quick navigation link from `ui/src/pages/Providers.svelte` to `Plugins` / `omniroute-router` dashboard & combo editor when `omniroute-router` is installed

---

## Phase 5: Polish & Verification

**Purpose**: Type check, unit tests, bundle build, and size budget check.

- [x] T011 Run `npm test` in `ui/` and verify all unit tests pass
- [x] T012 Run `npm run check` and `npm run build` in `ui/` (installing `node_modules` if absent, and adjusting `ui/scripts/size.mjs` budget only if needed and documented)
- [x] T013 Run `cargo check` / `cargo test -p cpa-server --no-run` if needed to confirm embedded `dist-panel/management.html` compiles cleanly
