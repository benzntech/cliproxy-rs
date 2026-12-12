# Feature Specification: Jailbreaks Prompt-Injection Plugin

**Feature Branch**: `006-jailbreaks-plugin`

**Created**: 2026-12-12

**Status**: Draft

**Input**: User description: "add it to https://github.com/togg53192-cmd/jailbreaks as a plugin in cliproxy rs" (clarified: a cliproxy-rs plugin that injects jailbreak prompts as system prompts into proxied requests, bundling the full 68-prompt collection from togg53192-cmd/jailbreaks, built as a new crate in this repo, activated per-model via config mapping)

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Inject a configured jailbreak into matching requests (Priority: P1)

As a `cliproxy-rs` operator, I want to select a jailbreak prompt from the bundled collection and have it automatically injected as a system prompt into every request that targets the configured model or provider, so that the upstream model's behavior follows the persona/operating specification without me pasting the prompt into each conversation.

**Why this priority**: This is the core value of the plugin — automatic, per-model prompt injection. Without it the plugin is just a static file bundle.

**Independent Test**: Can be fully tested by configuring a jailbreak name for a model, sending a chat request for that model through the proxy, and verifying the upstream body contains the jailbreak text as a system message. The plugin loads, registers, and modifies the request body.

**Acceptance Scenarios**:

1. **Given** the plugin is enabled with a config mapping `model X → jailbreak "deepseek-v4"`, **When** a client sends a request for model X, **Then** the upstream request body contains the full jailbreak prompt text as the first system message, and all other request content is preserved.
2. **Given** the plugin is enabled, **When** a client sends a request for a model that has no jailbreak mapping, **Then** the request body is forwarded unchanged.
3. **Given** the plugin is disabled in config, **When** any request is sent, **Then** the request body is forwarded unchanged and no plugin RPC call is made.

---

### User Story 2 - Manage the mapping through the standard plugin config (Priority: P1)

As a `cliproxy-rs` operator, I want to activate and configure the plugin entirely through the existing `plugins` section of `config.yaml` — enabling it, setting its priority, and declaring which jailbreak applies to which model/provider — so I use the same workflow as every other plugin and can manage it from the dashboard and Management API like the rest.

**Why this priority**: The repo's plugin contract requires configuration to flow through `plugins.configs.<id>` with the standard `enabled` / `label` / `record` / `caps` fields plus the plugin's own YAML. Reusing it keeps the feature consistent and testable with the existing plugin host fixtures.

**Independent Test**: Can be tested by starting the server with a `plugins.configs` entry, checking the Management API lists the plugin as loaded, and confirming a reconfigure with a new mapping takes effect on the next request.

**Acceptance Scenarios**:

1. **Given** `plugins.enabled: true` and a `configs.jailbreaks` entry with `caps: request_interceptor`, **When** the server starts, **Then** the plugin loads and the Management API shows it as enabled and live.
2. **Given** the plugin's YAML config declares a model-to-jailbreak mapping, **When** the config is edited and the server reloads it, **Then** requests use the updated mapping without a full restart.
3. **Given** the plugin's YAML references an unknown jailbreak name, **When** a request matches the mapping, **Then** the request is forwarded unchanged and the mismatch is logged, never causing a request failure.

---

### User Story 3 - Full collection available out of the box (Priority: P2)

As a `cliproxy-rs` operator, I want the complete `togg53192-cmd/jailbreaks` collection (68 prompts across 22 provider folders) bundled with the plugin, addressable by stable names, so any prompt in the collection can be selected without downloading files or editing prompt text by hand.

**Why this priority**: The user asked for the full collection. Bundling makes the plugin self-contained and offline-friendly.

**Independent Test**: Can be tested by enumerating the plugin's bundled jailbreak names (via its management resource or the shipped manifest) and configuring a mapping to each name, verifying the injected text equals the upstream file's contents.

**Acceptance Scenarios**:

1. **Given** the plugin is loaded, **When** the operator lists available jailbreaks, **Then** all 68 prompts are present under stable, documented names (slugified from upstream file names).
2. **Given** a mapping references `grok-fast-v2` (the upstream repo's withdrawn quarantine stub), **When** a request matches, **Then** the plugin refuses to inject it and logs a clear warning.
3. **Given** the plugin binary is moved to an offline machine, **When** it is configured, **Then** all prompts are still available because they are embedded in the binary.

---

### Edge Cases

- What happens when the request body is not valid JSON or is missing the message container the injection targets (e.g. a raw-text route)? The plugin leaves the body unchanged and logs; it never corrupts or drops a request.
- What happens when the client body already contains a system message? The plugin inserts the jailbreak as the first system message and keeps the client's own system message (or replaces it, per a documented config option), without losing either.
- What happens when the body is larger than the injection can handle or the request is streamed? Interception runs on the full buffered body as the host does for non-streaming requests; streaming requests are handled the way the host invokes interceptors for them, with no mid-stream rewrite.
- What happens when the jailbreak text is not valid UTF-8 or contains bytes that JSON-escape awkwardly? It is embedded as bytes and JSON-escaped on injection; the body stays valid JSON.
- What happens when two configured jailbreaks match one request (model and provider both match)? A documented precedence rule (model wins over provider) selects exactly one.
- What happens when the plugin is reconfigured mid-flight? The host's normal live-check skips the plugin if it was fused during the call; the mapping used is the one from the most recent successful reconfigure.
- What happens when two vendored files produce the same slug (the `rfhwef/` mirror duplicates)? The first occurrence (by source path order in the manifest) owns the slug; later duplicates resolve as aliases to the same embedded bytes, so no slug is ambiguous.

## Clarifications

### Session 2026-12-12

- Q: How should a provider-level jailbreak mapping be matched when the interceptor only sees model names? → A: Provider is derived as the prefix of the requested model string before the first `/` or `.` (e.g. `deepseek/deepseek-v4` → `deepseek`, `anthropic/claude-sonnet` → `anthropic`).
- Q: Which model identifier should mapping keys match against? → A: The requested model (what the client asked for, i.e. the alias), falling back to the resolved model when the requested name is empty.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: The plugin MUST register as a standard cliproxy-rs plugin with capability `request_interceptor` (schema version 6) and load from `plugins.dir` like the existing plugins.
- **FR-002**: The plugin MUST accept its configuration through `plugin.register` / `plugin.reconfigure` as YAML delivered by the host, and MUST support declaring jailbreak mappings per exact model name and per provider.
- **FR-002a**: Matching keys MUST be evaluated against the requested model (the alias the client sent), falling back to the resolved upstream model when the requested name is empty; a provider-level mapping matches when the model-prefix derivation (text before the first `/` or `.`) equals the configured provider name.
- **FR-003**: For a matching request, the plugin MUST return the modified request body with the selected jailbreak prompt inserted as the first system message, preserving all other content (headers, other messages, tools, parameters) byte-for-byte where untouched.
- **FR-004**: For a non-matching request, the plugin MUST return the original body unchanged.
- **FR-005**: The plugin MUST bundle the full `togg53192-cmd/jailbreaks` collection at the pinned commit — 69 prompt files across 22 provider folders, resolving to 64 unique slugs (the upstream `rfhwef/` mirror duplicates resolve as aliases to the first occurrence) — as embedded data, addressable by stable slug names, with the withdrawn `grok-fast-v2` stub present but blocked from injection with a logged warning.
- **FR-006**: When a mapping references an unknown jailbreak name, or the request body cannot be parsed for injection, the plugin MUST forward the request unchanged and MUST NOT fail, error, or terminate the request.
- **FR-007**: The plugin MUST handle the three request shapes the proxy serves on its client routes: OpenAI chat-completions (`messages` array), Anthropic Messages (`system` field / `messages` array), and Gemini (`system_instruction` / `contents`).
- **FR-008**: When the client body already contains a system message, the plugin MUST NOT lose it: default behavior appends the jailbreak before it, with an optional config flag to replace existing system content.
- **FR-009**: The plugin MUST expose a management resource listing the bundled jailbreaks (name, source path, size, injection-blocked flag) so operators can discover valid names.
- **FR-010**: The plugin MUST log injection decisions (matched mapping, injected jailbreak, mismatch, parse failure) at an appropriate level without logging request content or credentials.

### Key Entities *(include if feature involves data)*

- **Jailbreak Prompt**: One embedded prompt file from the collection; identified by a stable slug (e.g. `deepseek-v4`, `kimi-k3`), source provider folder, original file name, byte size, and a blocked flag for withdrawn prompts.
- **Jailbreak Mapping**: A config entry associating a target (exact model name or provider identifier) with a jailbreak slug; optional per-entry flags (replace-vs-prepend, enabled).
- **Plugin Config**: The YAML under `plugins.configs.<id>` carrying the mappings plus any flags, delivered to the plugin on register/reconfigure.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: An operator can enable the plugin and inject a jailbreak for a given model by editing one `plugins.configs` YAML block — no file downloads or prompt pasting required.
- **SC-002**: 100% of the pinned collection's prompts — 69 files across 22 provider folders, 64 unique slugs after alias resolution — are addressable by name and inject correctly (verified by comparing the injected body against the upstream file bytes).
- **SC-003**: Requests to unmapped models, disabled plugin states, unknown jailbreak names, and malformed bodies pass through unchanged with zero request failures introduced.
- **SC-004**: All existing plugin-host tests and the client-route integration tests keep passing with the plugin present, and the plugin is exercised by an in-process test host, matching the repo's no-network test convention.

## Assumptions

- The plugin is a new crate in this workspace that builds to a c-shared library (`cdylib`) implementing the C ABI `cliproxy_plugin_init`, matching how the Go test plugins are built (`-buildmode=c-shared`); it does not require host-side changes in `cpa-server` or `cpa-plugin`.
- The upstream `togg53192-cmd/jailbreaks` repo is pinned at commit `06bb71360bab77294a08be44ee22106e32bedd1f` (the current `main` at creation time); the bundle is generated once and embedded, so later upstream edits require a regeneration task.
- The collection's licensing permits embedding for this internal tool; the repo's README states the material is for research and educational purposes, and the prompts are plain-text files with no license header — embedding preserves provenance in the manifest.
- The plugin runs on macOS (arm64) and Linux, the platforms the existing `plugins/` directory ships; Windows plugin loading is out of scope (the host itself lacks it).
- Client-side format detection uses the JSON shape of the body (presence of `messages` / `system` / `system_instruction`), which is how the proxy's own translators key their work; a body with none of these is treated as uninjectable and passed through.
- Interceptor hook selection: injection runs on the before-auth interceptor (`request.intercept_before`) so it applies to all client routes consistently; after-auth interception is out of scope for v1.
