# Feature Specification: Full OmniRoute Settings, Target Weights, Playground & Health Filters

**Feature Branch**: `003-omniroute-full-ui`

**Created**: 2026-12-09

**Status**: Draft

**Input**: User confirmed implementing Section 1 OmniRoute UI enhancements (`health-first` strategy, per-target `weight`, all 13 `omniroute-router` settings, combo target autocomplete, Test combo playground, and health table filters).

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Complete OmniRoute Plugin Settings & Weighted Combo Targets (Priority: P1)

As a `cliproxy-rs` operator, I want to configure `health-first` scheduling, per-target weights, cooldown/failure thresholds, Laya System 1 router settings, cloak/injection guards, and Antigravity safeguards directly in the UI so I never have to hand-edit YAML for `omniroute-router`.

**Independent Test**: Open **Routing & combos** -> **Edit combos** (or **Plugins** -> `omniroute-router` **Configure**), change `health-first`, `cooldown_seconds`, `max_failures`, Laya URL/timeout, guard toggles, and target weights, save, and verify all fields persist.

### User Story 2 - Combo Target Autocomplete & Test Combo Playground (Priority: P1)

As a `cliproxy-rs` operator, I want target provider/model suggestions drawn from my configured providers and a built-in **Test combo** runner so I can build and verify fallback chains in seconds.

**Independent Test**: Add a combo target using suggested provider/model options, then run **Test combo** with a client key and prompt to see the live response, resolved model, and latency.

### User Story 3 - Health Table Search & Status Filtering (Priority: P2)

As a `cliproxy-rs` operator, I want to filter the **Model health** and **Credential health** tables by name and status (`All`, `Ready`, `Cooling`) and copy combo aliases in one click.

**Independent Test**: Enter a search term or toggle `Cooling` in the health filter bar and verify only matching rows are shown.

## Requirements *(mandatory)*

- **FR-001**: `ComboTarget` MUST support optional `weight` (`number`), persisted only when `> 0` (or edited) and parsed cleanly from existing configs.
- **FR-002**: `strategy` dropdowns for `omniroute-router` MUST include `health-first`, `priority`, `round-robin`, and `weighted`.
- **FR-003**: `Routing.svelte` and `Plugins.svelte` MUST allow editing all `omniroute-router` settings: `cooldown_seconds`, `max_failures`, `stats_path`, `anti_model_fallback`, `laya_url`, `laya_timeout_ms`, `opencode_cloak`, `rephrase_coding_keywords`, `prompt_injection_guard`, `block_prompt_injection`, `strict_antigravity_project`, and `strip_antigravity_headers`.
- **FR-004**: `Routing.svelte` MUST provide `<datalist>` autocomplete suggestions for target providers and models derived from `store.config.data`.
- **FR-005**: `Routing.svelte` MUST include a **Test combo** playground sending a `/v1/chat/completions` request with a selected client key and displaying status, latency, and reply text.
- **FR-006**: `Routing.svelte` MUST include search + status (`All` / `Ready` / `Cooling`) filtering on Model & Credential health tables and one-click copy for combo names/aliases.
