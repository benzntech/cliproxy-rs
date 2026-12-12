# Feature Specification: Plugin Management & Multi-Provider Routing UI

**Feature Branch**: `001-plugin-provider-ui`

**Created**: 2026-12-08

**Status**: Draft

**Input**: User description: "add the ui related to other provide similar to omniroute in cliproxy-rs" (clarified: both plugin management UI for management-API plugins including tailscale-identity, antigravity-priority, antigravity-prompt-bridge, and any management-API plugin, plus OmniRoute-style multi-provider presets/combos/routing UI for other providers such as AnyModel)

## User Scenarios & Testing *(mandatory)*

### User Story 1 - View and Interact with Plugin Management Dashboards (Priority: P1)

As a `cliproxy-rs` operator, I want to open and interact with the management dashboard of any installed plugin that exposes a management interface (such as `omniroute-router` or any other management-API plugin) directly from the web management console, so I can inspect live routing stats, status, and plugin-specific controls without manually crafting URLs or editing raw configuration files.

**Why this priority**: Plugins like `omniroute-router` already expose rich management interfaces, while other plugins only show an enable/disable toggle and raw JSON editor. Surfacing plugin management UIs in one place delivers immediate operational visibility.

**Independent Test**: Can be tested by opening the Plugins section when at least one management-API plugin is loaded, clicking its dashboard/panel action, and verifying its live status, metrics, and actions render and work inside the web console.

**Acceptance Scenarios**:

1. **Given** an installed, enabled plugin registers a management interface, **When** the operator views the Plugins page, **Then** the plugin entry displays a direct action to open its management dashboard/panel.
2. **Given** the operator opens a plugin's management view, **When** the plugin serves a custom management page or resource, **Then** the web console displays it seamlessly within the console and allows refreshing or navigating back to the plugin list.
3. **Given** a plugin is disabled or not yet loaded (restart required), **When** the operator views the Plugins page, **Then** the management dashboard action is clearly indicated as unavailable until the plugin is active.

---

### User Story 2 - Structured Configuration & Status for Installed Plugins (Priority: P1)

As a `cliproxy-rs` operator, I want dedicated, human-friendly status and configuration panels for `tailscale-identity`, `antigravity-priority`, `antigravity-prompt-bridge`, and other installed plugins—rather than only a raw JSON editor—so I can safely manage Tailscale identity mappings, listener mode/port, and Antigravity plugin settings without syntax errors.

**Why this priority**: Operators frequently need to check whether `tailscale-identity` is listening and inspect/update `principal_map`, `mode`, `listen_port`, and `require_mapping`, or toggle Antigravity plugin behaviors without risking malformed configuration.

**Independent Test**: Can be tested by opening the plugin details for `tailscale-identity` and `antigravity-priority` / `antigravity-prompt-bridge`, modifying a setting via form controls, saving, and verifying the updated configuration persists and reflects in the UI.

**Acceptance Scenarios**:

1. **Given** `tailscale-identity` is installed, **When** the operator opens its plugin panel, **Then** they see its enabled state, mode (`auto`/etc.), listen port, `require_mapping` toggle, and an editable list of Tailscale principal-to-API-key mappings (with keys masked by default and toggleable).
2. **Given** `antigravity-priority` or `antigravity-prompt-bridge` is installed, **When** the operator opens its plugin panel, **Then** they see its structured settings and current runtime state, with an option to fall back to the raw configuration editor for advanced fields.
3. **Given** any other plugin with schema-free configuration is installed, **When** the operator opens its configuration, **Then** they can still view and edit all fields safely with validation feedback.

---

### User Story 3 - OmniRoute-Style Provider Presets & Multi-Provider Routing UI (Priority: P2)

As a `cliproxy-rs` operator, I want an OmniRoute-inspired provider management experience in the web console that includes quick presets for additional providers (such as AnyModel, GoedelMachines, Kimi, and custom OpenAI-compatible endpoints) as well as a visual view of model combos, fallback chains, and per-provider/per-model request health, so I can configure and monitor multi-provider routing without hand-editing YAML.

**Why this priority**: Configuring OpenAI-compatible and delegated providers currently requires manually typing group names, base URLs, and model aliases. Adding presets and a combo/routing overview brings `cliproxy-rs` to parity with OmniRoute's multi-provider ergonomics.

**Independent Test**: Can be tested by opening the Providers page, selecting a provider preset (e.g., AnyModel) to add a provider group with pre-filled defaults, and viewing/managing combos or routing rules when `omniroute-router` is active.

**Acceptance Scenarios**:

1. **Given** the operator is on the Providers page, **When** they choose to add a new provider, **Then** they can pick from built-in presets for common third-party/compatible providers (e.g., AnyModel, GoedelMachines, OpenRouter, custom OpenAI-compatible) that pre-fill the base URL and common settings while remaining editable.
2. **Given** `omniroute-router` (or another routing plugin) is active with configured combos and fallback targets, **When** the operator views the Routing / Combos view, **Then** they see each combo name, routing strategy, ordered fallback targets, and per-model/per-account request, failure, and token metrics.
3. **Given** the operator wants to add, reorder, or update a combo or routing strategy, **When** they submit changes in the UI, **Then** the changes are validated, saved, and immediately reflected in the routing view.

---

### Edge Cases

- What happens when a plugin is enabled in configuration but not yet loaded in memory (e.g., newly installed and awaiting server restart)? The UI clearly states that a restart is required and disables live-only actions.
- What happens when a management-API plugin returns an error or times out when rendering its dashboard? The UI displays a clear, non-destructive error message with a retry button without breaking navigation.
- What happens when `principal_map` or provider API keys contain sensitive secrets? Secrets are masked by default in the UI with an explicit reveal toggle, and never exposed in plain text unintentionally.
- What happens when `omniroute-router` is not installed or disabled? The provider presets and standard provider key management still work normally, and the combos/routing section gracefully indicates that no routing plugin is active (with a link to Plugins).

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: The web management console MUST discover and display all plugins that register management interfaces/resources, providing a direct entry point to open each plugin's management UI.
- **FR-002**: The web management console MUST render plugin-provided management views (such as `omniroute-router`'s dashboard) inside the console with navigation back to the Plugins list and refresh controls.
- **FR-003**: The web management console MUST provide a structured configuration and status panel for `tailscale-identity`, displaying and allowing edits to `enabled`, `mode`, `listen_port`, `require_mapping`, and `principal_map` (with secret masking).
- **FR-004**: The web management console MUST provide structured configuration and status panels for `antigravity-priority` and `antigravity-prompt-bridge`, while retaining access to the raw configuration editor for arbitrary fields.
- **FR-005**: The web management console MUST continue to support generic raw configuration editing for any plugin without a dedicated form.
- **FR-006**: The Providers section MUST offer quick-add presets for additional providers (such as AnyModel, GoedelMachines, and other OpenAI-compatible providers) that pre-populate sensible defaults (name, prefix, base URL, model entries) while allowing full customization.
- **FR-007**: The web management console MUST provide an OmniRoute-style Combos & Routing overview that displays configured model combos, routing strategies, fallback target chains, and live per-model/per-account health and usage metrics when a routing plugin is active.
- **FR-008**: Operators MUST be able to create, edit, and save routing/combo configurations from the UI with validation feedback.

### Key Entities *(include if feature involves data)*

- **Plugin Management Resource**: A management route/interface exposed by an active plugin (e.g., `omniroute-router`), identified by plugin ID, route path, and display metadata.
- **Plugin Configuration Profile**: Structured settings for a specific plugin (`tailscale-identity`, `antigravity-priority`, `antigravity-prompt-bridge`, etc.), including enabled state, mode, ports, and key-value mappings.
- **Provider Preset**: A reusable template for an upstream provider (display name, prefix, default base URL, sample models/aliases) used to streamline adding OpenAI-compatible or third-party providers.
- **Model Combo / Route**: A named virtual model target mapped to a routing strategy and an ordered list of upstream provider/model targets with associated request, failure, and token statistics.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: Operators can open any active management-API plugin's dashboard in 1 click from the Plugins page without leaving the web console.
- **SC-002**: Operators can view and update `tailscale-identity` settings (including adding/removing a principal mapping) in under 30 seconds without editing raw YAML or JSON.
- **SC-003**: Operators can add a new compatible provider (such as AnyModel) using a preset in under 30 seconds with zero manual URL lookup.
- **SC-004**: 100% of existing provider key, account, and plugin management workflows remain functional with zero regressions.

## Assumptions

- The `cliproxy-rs` web management console is the primary target UI for this feature (terminal TUI parity is out of scope unless requested separately).
- Management-API plugins expose their routes/resources through the existing `cliproxy-rs` plugin host and management API mechanisms.
- Sensitive values (such as API keys in `principal_map` or provider keys) follow the same masking conventions already used on the Providers/Keys pages.
