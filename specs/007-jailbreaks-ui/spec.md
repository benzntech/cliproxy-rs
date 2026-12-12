# Feature Specification: Jailbreaks Mapping UI & Default Provider Mappings

**Feature Branch**: `007-jailbreaks-ui`

**Created**: 2026-12-12

**Status**: Draft

**Input**: User description: "is there ui for this to map and update it in ui and add all the provider added in cliproxy enable by default" (clarified: a structured UI in the web console to manage the jailbreaks plugin's model/provider → jailbreak mappings and `replace_system` flag, plus a sensible default mapping for every provider cliproxy-rs supports, enabled by default)

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Structured jailbreak mapping editor (Priority: P1)

As a `cliproxy-rs` operator, I want a dedicated, form-based editor for the jailbreaks plugin instead of the raw JSON editor, so I can see, add, remove and update model/provider → jailbreak mappings and the `replace_system` flag with validation, without hand-writing YAML or JSON.

**Why this priority**: Today the plugin config lands in the generic raw-JSON editor; the user explicitly asked for a UI to map and update it. A structured editor is the core of the request.

**Independent Test**: Can be fully tested by opening the Plugins page, configuring the `jailbreaks` plugin, adding a mapping row, saving, and verifying the config persists and the plugin still injects (matching the quickstart check).

**Acceptance Scenarios**:

1. **Given** the jailbreaks plugin is installed and configured, **When** the operator opens its configuration, **Then** they see a structured form listing each mapping (match, prompt, enabled) and the `replace_system` toggle — not the raw JSON editor.
2. **Given** the operator adds a new mapping row, picks a jailbreak from the bundled collection, and saves, **When** the plugin is reloaded, **Then** the mapping is active for matching requests and the config persists in `plugins.configs.jailbreaks`.
3. **Given** the operator edits or removes a mapping and saves, **When** the plugin is reloaded, **Then** the change takes effect and the raw JSON remains editable as a fallback.
4. **Given** the operator enters an invalid mapping (empty match, no prompt), **When** they try to save, **Then** the form prevents saving and shows an inline error naming the bad row.

---

### User Story 2 - Default mappings for every cliproxy-rs provider, enabled (Priority: P1)

As a `cliproxy-rs` operator, I want the jailbreaks plugin to ship with a default mapping for every provider the proxy supports — enabled by default — so the plugin works out of the box for all providers without manual configuration.

**Why this priority**: The user asked to "add all the provider added in cliproxy enable by default". This makes the plugin immediately useful.

**Independent Test**: Can be tested by enabling the plugin with an empty `plugins.configs.jailbreaks` config (only `enabled`/`priority`), confirming the plugin applies its built-in default mappings, and verifying each supported provider family has a mapping in the UI.

**Acceptance Scenarios**:

1. **Given** the plugin is enabled with no `mappings` key in its config, **When** the plugin registers, **Then** it serves requests using its built-in default mappings for every provider cliproxy-rs supports natively.
2. **Given** the operator opens the jailbreaks UI with no explicit mappings, **When** the form loads, **Then** it shows the default provider mappings pre-populated, each enabled, and saving without edits keeps them active.
3. **Given** the operator explicitly sets a mapping for a provider, **When** saving, **Then** the explicit mapping wins for that provider while other providers keep their defaults.
4. **Given** a provider has no matching jailbreak in the bundled collection, **When** defaults are applied, **Then** that provider is left unmapped (documented) rather than mapped to a wrong prompt.

---

### User Story 3 - Mapping list discoverable from the plugin itself (Priority: P2)

As a `cliproxy-rs` operator, I want the UI to learn the available jailbreak slugs and default mappings from the plugin rather than hard-coding them in the frontend, so the UI stays correct when the bundle is regenerated with a newer upstream commit.

**Why this priority**: The bundle is regenerable (`scripts/sync-jailbreaks.sh`); a hard-coded slug list in the Svelte app would drift. Reading the plugin's own listing keeps the UI and plugin in sync.

**Independent Test**: Can be tested by regenerating the bundle (adding a new prompt), reinstalling the plugin, and confirming the new slug appears in the UI's prompt picker without a frontend change.

**Acceptance Scenarios**:

1. **Given** the plugin serves its `/jailbreaks` listing resource, **When** the UI opens the mapping form, **Then** it fetches the listing and populates the prompt picker from it.
2. **Given** the listing marks a prompt blocked (e.g. `grok-fast-v2`), **When** the operator picks prompts, **Then** blocked prompts are shown as unavailable and cannot be assigned.
3. **Given** the plugin resource is unreachable, **When** the form loads, **Then** it still loads with an empty picker plus a clear notice, and never blocks the page.

---

### Edge Cases

- What happens when the plugin config has legacy/unknown keys? The structured form preserves them (raw JSON fallback remains), and only the known keys (`mappings`, `replace_system`) are form-editable.
- What happens when a mapping references a jailbreak that no longer exists after a bundle regeneration? The row still shows, flagged as missing, and passes through at runtime (existing plugin behavior).
- What happens when the user has 50+ mappings? The form stays usable: rows are compact, and the list is scrollable.
- What happens when two mappings target the same model/provider? The form warns about duplicates on save (first match wins at runtime, per the plugin's rules).
- What happens when the plugin is disabled? The form is still viewable but saving shows the existing "restart may be needed" behavior of the Plugins page.
- What happens when default mappings and explicit mappings mix? Explicit wins per provider; the UI shows which rows are explicit vs default so the operator isn't surprised.

## Clarifications

### Session 2026-12-12

- Q: Where should the jailbreak mapping editor live in the web console? → A: A structured form inside the existing Plugins page's Configure flow, matching the tailscale-identity / router-plugin form pattern.
- Q: Which jailbreak should each provider get by default? → A: Best-match per provider (full table approved in the plan before coding).
- Q: How should default and explicit mappings merge after the operator saves? → A: Per-provider override — defaults are a base layer, an explicit mapping for a provider overrides just that provider, others keep defaults; saving writes explicit rows only.
- Q: How can a default apply to every model of a provider when the interceptor only sees a model name? → A: Add a third mapping kind, `prefix:<text>` (case-folded model-name prefix). Native model IDs (`claude-opus-4-5`, `gpt-5`, `kimi-k2`) carry no provider path segment, and the existing provider derivation ("text before the first `/` or `.`") is unreliable on version dots (`gemini-2.5-pro` → `gemini`, `muse-wonder-1.0` → `muse-wonder-1`). `model:` and `provider:` semantics are unchanged; defaults use `prefix:` rows.
- Q: How does the UI learn the prompt list and defaults without parsing the HTML page? → A: The plugin registers a menu-less JSON resource `/jailbreaks/data` (same plugin, `application/json`) listing unique slugs, blocked flags, the default table, and the pinned commit. The HTML page stays the human-readable listing and also shows the defaults table.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: The web console MUST provide a structured editor for the `jailbreaks` plugin's configuration: a row per mapping (`match`, `prompt`, `enabled`) plus a `replace_system` toggle, replacing the raw-JSON fallback for this plugin (raw JSON stays available as a secondary mode).
- **FR-002**: The editor MUST validate on save: every mapping needs a non-empty `match` (`model:<name>`, `provider:<name>`, or `prefix:<text>`) and a non-empty `prompt`; invalid rows are highlighted inline and the save is blocked.
- **FR-003**: The editor MUST warn about duplicate `match` values (first match wins at runtime) but allow saving after confirmation.
- **FR-004**: The prompt picker MUST be populated from the plugin's own `/jailbreaks` listing resource (slug + blocked flag), not from a hard-coded list; a blocked prompt MUST be selectable-as-blocked/unavailable.
- **FR-005**: When the plugin's config has no `mappings` key, the plugin MUST apply built-in default mappings — one per provider family cliproxy-rs supports natively — enabled by default; explicit mappings MUST override the default for the same provider while leaving other providers' defaults intact.
- **FR-006**: The default mapping table MUST live in the plugin crate (so the UI reads it from the plugin), cover every native provider family the host recognizes (`claude`, `gemini`/`vertex`/`interactions`/`aistudio`, `codex`, `kimi`/`kimi-ai`/`kimi.ai`/`kimi.com`, `xai`, `meta`, `antigravity`, `openai`-compatible groups), and map each to the best-matching jailbreak slug from the bundled collection; providers with no sensible match stay unmapped.
- **FR-007**: The plugin's management listing MUST include the default mapping table (provider → slug) so the UI can display defaults alongside explicit rows.
- **FR-008**: The UI MUST load the plugin listing and config concurrently, show explicit rows first then default rows (clearly labeled), and degrade gracefully (empty picker + notice) when the plugin resource is unreachable.
- **FR-009**: All existing UI behaviors and tests MUST keep passing; the bundle budget (`ui/scripts/size.mjs`) MUST be respected, with any deliberate budget change documented.

### Key Entities *(include if feature involves data)*

- **JailbreakMappingRow**: A form row mapping `match` (`model:<name>` / `provider:<name>`) → `prompt` slug, with an `enabled` toggle and an `explicit` (user-set vs default) flag for display.
- **JailbreakOption**: A slug offered in the prompt picker, with `blocked` and `missing` (not in the current bundle) flags.
- **DefaultProviderMapping**: The plugin-embedded table mapping a provider family name to a default jailbreak slug, applied when no explicit mapping exists for that provider.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: An operator can add, edit, remove and save jailbreak mappings for the `jailbreaks` plugin from the web console in under 60 seconds, without opening the raw JSON editor.
- **SC-002**: Enabling the plugin with an empty `mappings` config results in every supported provider family having an active, enabled default mapping; a request to a mapped provider injects the default prompt (verified against the mock-upstream quickstart flow).
- **SC-003**: The prompt picker reflects the plugin's bundled collection (including a newly regenerated bundle) with zero frontend code changes.
- **SC-004**: `ui` tests, `svelte-check`, `vite build` + `size.mjs`, and `cargo test -p cpa-jailbreaks` all pass with the change.

## Assumptions

- The UI change is confined to `ui/src/` (a dedicated form in the Plugins page or a new page) plus the plugin crate's defaults and listing; no host (`cpa-server`/`cpa-plugin`) changes are needed because the plugin config and resource flows already exist.
- Default mappings are applied inside the plugin (host sends `enabled:false\npriority:0\n` when no config subtree exists; the plugin replaces the missing `mappings` with defaults at parse time), so no server-side default injection is needed.
- The provider families are those the host recognizes today: `claude`, `codex`, `gemini` (+ `vertex`, `interactions`, `aistudio`), `kimi` family, `xai`, `meta`, `antigravity`, and OpenAI-compatible groups (`openai-compatibility`); `deepseek` and other open-weight families arrive as OpenAI-compatible groups and get a default under that family plus a best-effort provider mapping.
- The UI's prompt picker reads the plugin's menu-less `/jailbreaks/data` JSON resource; the HTML `/jailbreaks` page stays the human-readable listing. No host (`cpa-server`/`cpa-plugin`) changes are needed.
- Default rules are `prefix:` mappings embedded in the plugin; explicit `model:`/`provider:`/`prefix:` rows are evaluated first, and a default rule is skipped when an explicit row declares the same kind and name (a disabled explicit row therefore disables that default).
- The Svelte app keeps its single-file bundle constraints; the new form reuses existing patterns (`Plugins.svelte` structured forms, `core.ts` parse/serialize helpers) to stay within budget.
