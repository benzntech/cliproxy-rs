# Feature Specification: OmniRoute-Style Combos, Routing & Multi-Provider Dashboard UI

**Feature Branch**: `002-omniroute-dashboard-ui`

**Created**: 2026-12-08

**Status**: Draft

**Input**: User description: "make the ui similare to omniroute with the feture that can be added"

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Dedicated OmniRoute-Style Combos & Routing Page (Priority: P1)

As a `cliproxy-rs` operator, I want a dedicated **Combos & Routing** page in the main navigation—modeled after OmniRoute's unified router dashboard—so I can see live routing KPIs, active combos, fallback chains, model/credential health, and reset cooldowns in one native view without digging into Plugins.

**Why this priority**: In OmniRoute, Combos & Routing is a primary workflow. Having a first-class navigation page with native cards, tables, and actions makes multi-provider routing immediately discoverable and usable.

**Independent Test**: Navigate to the Combos & Routing page in the web console; verify summary cards, configured combos with fallback target chains, and live metrics/actions render and update.

**Acceptance Scenarios**:

1. **Given** the operator opens the **Combos & Routing** page, **When** `omniroute-router` is active, **Then** they see live summary cards (scheduler strategy, combo count, total requests, failures, tokens, mismatches, soft cooldown, Laya/OpenCode counters) and a **Reset cooldowns** action.
2. **Given** combos are configured, **When** the operator views the Combos list, **Then** each combo shows its name, aliases, strategy, and ordered fallback chain (`provider:model -> provider:model`) with inline controls to add, edit, reorder targets (up/down), or delete combos.
3. **Given** `omniroute-router` is not active or not installed, **When** the operator opens the page, **Then** they still see global routing strategy, connected provider/account health from `cliproxy-rs`, and a clear prompt to enable/install `omniroute-router` for combo routing.

---

### User Story 2 - Live Model & Credential Routing Health Tables (Priority: P1)

As a `cliproxy-rs` operator, I want to inspect per-model and per-credential request counts, failures, token usage, and cooldown/ready status in native tables (matching OmniRoute's Models and Credentials tables), so I can spot failing or cooling-down upstreams at a glance.

**Why this priority**: Visibility into which model or credential is cooling down or failing is essential for operating multi-provider fallback chains.

**Independent Test**: Open Combos & Routing with recorded traffic or `omniroute-router` stats and verify Models and Credentials tables display accurate counts and status badges.

**Acceptance Scenarios**:

1. **Given** `omniroute-router` reports model and credential stats, **When** the operator views Combos & Routing, **Then** native tables display each model (Requests, Failures, Mismatches, Tokens, Status) and credential (Auth ID, Requests, Failures, Tokens, Status) with auto-refresh and manual refresh.
2. **Given** an operator clicks **Reset cooldowns & failures**, **When** the reset completes, **Then** the stats refresh immediately and cooldowns clear.

---

### User Story 3 - Richer Provider Management & Presets (Priority: P2)

As a `cliproxy-rs` operator, I want OmniRoute-style provider management on the **Provider keys** page—including broader presets (AnyModel, GoedelMachines, OpenRouter, DeepSeek, Groq, Together, Mistral, Nvidia NIM, Ollama) and the ability to add keys or models to an existing compatible group—so I do not have to delete and recreate groups to update them.

**Why this priority**: OmniRoute lets users manage multiple providers, keys, and models fluidly. Expanding presets and allowing in-place key/model additions eliminates repetitive manual config edits.

**Independent Test**: Select an existing OpenAI-compatible group on Provider keys, add a model alias or extra API key, save, and verify it persists.

**Acceptance Scenarios**:

1. **Given** the operator is on **Provider keys** -> **OpenAI-compatibility**, **When** they click a preset (e.g., AnyModel, Groq, Ollama, OpenRouter), **Then** the form pre-fills the provider name, base URL, and sample model/alias.
2. **Given** an existing provider group is listed, **When** the operator adds an API key (with weight) or a model/alias to that group, **Then** the group updates in place and persists to configuration.

---

### Edge Cases

- What happens if `omniroute-router` returns unexpected HTML or is temporarily unreachable? The page falls back gracefully to server-wide credential/key traffic and shows a non-blocking status note.
- What happens when reordering combo targets? Moving the first target up or last target down is a no-op; saving persists the exact new order.
- What happens when adding a duplicate combo name? The UI warns the operator before overwriting or saving.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: The web console navigation MUST include a dedicated **Routing** (Combos & Routing) page accessible from the sidebar.
- **FR-002**: The Routing page MUST display native summary cards for scheduler/global routing strategy, combo count, and live request/failure/token/cooldown metrics when `omniroute-router` is active, plus a **Reset cooldowns** action.
- **FR-003**: The Routing page MUST allow creating, editing, deleting, and reordering targets (up/down) for `omniroute-router` combos, persisting changes to `plugins/configs/omniroute-router`.
- **FR-004**: The Routing page MUST display native **Models** and **Credentials** health tables parsed from `omniroute-router` (or server credential/key traffic when `omniroute-router` is inactive), with refresh controls.
- **FR-005**: The **Provider keys** page MUST include presets for AnyModel, GoedelMachines, OpenRouter, DeepSeek, Groq, Together, Mistral, Nvidia NIM, and Ollama.
- **FR-006**: The **Provider keys** page MUST allow adding additional API keys and (for OpenAI-compatible groups) adding/removing model entries on existing groups in place.

### Key Entities *(include if feature involves data)*

- **OmniRouteSnapshot**: Parsed live metrics, model stats rows, and credential stats rows from `omniroute-router`'s management endpoint.
- **ComboEntry**: Named combo with aliases, strategy, and ordered `provider:model` targets.
- **ProviderPreset**: Template for third-party OpenAI-compatible providers.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: Operators can view OmniRoute live stats, combos, model health, and credential health in 1 click from the main sidebar.
- **SC-002**: Operators can create or reorder a combo fallback chain in under 30 seconds without editing raw JSON/YAML.
- **SC-003**: Operators can add a new API key or model to an existing provider group without deleting the group.
- **SC-004**: All existing unit tests, type checks, bundle budget checks, and Rust server checks pass.

## Assumptions

- `omniroute-router` exposes its management dashboard HTML at `/v0/management/plugins/omniroute-router` and accepts `POST /v0/management/plugins/omniroute-router?action=reset` to reset cooldowns/failures.
- Parsing the HTML table rows/cards from `omniroute-router` in a pure TypeScript helper avoids requiring any changes to the Go `omniroute-router` plugin binary.
