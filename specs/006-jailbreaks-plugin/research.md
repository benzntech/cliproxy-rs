# Research: Jailbreaks Prompt-Injection Plugin

Phase 0 research for `specs/006-jailbreaks-plugin`. Every decision below was verified against the cliproxy-rs source tree and the Go reference at `ae3ee3be` (frozen CLIProxyAPI v8.0.35).

## Decision: Plugin ABI and loading

- **Decision**: Implement the plugin as a c-shared library exporting `cliproxy_plugin_init`, filling the `cliproxy_plugin_api` table (`call`, `free_buffer`, `shutdown`) exactly as the Go test plugins do (`crates/cpa-plugin/tests/goplugins/examples/simple/main.go`).
- **Rationale**: The Rust host (`crates/cpa-plugin/src/native.rs`) `dlsym`s `cliproxy_plugin_init`, requires ABI version 1, and calls the plugin's `call(method, request, len, response)` synchronously. A Rust `cdylib` with `#[no_mangle] extern "C"` exports satisfies this without any host change. Verified: `native.rs` lines 195–254 (init symbol, ABI check, table completeness check) and `native.rs` lines 263–305 (call convention, malloc'd response buffers freed through the plugin's `free_buffer`).
- **Alternatives considered**: (a) writing the plugin in Go like the reference test plugins — rejected: the workspace is Rust-only, Go is a heavy extra toolchain requirement for one plugin; (b) host-side config-only injection in `cpa-server` — rejected by the user (wants a plugin crate; keeps host untouched).

## Decision: Which hook and where injection runs

- **Decision**: Register capability `request_interceptor: true` and handle `request.intercept_before` (the before-auth hook).
- **Rationale**: `cpa-server/src/plugins/interceptors.rs` calls `intercept_request_before_auth` on every client-route request (OpenAI, Anthropic, Gemini, and OpenAI-compatible groups) before translation; the body handed to the plugin is the client's original JSON. The response's `body` field replaces the request body only when non-empty (`interceptors.rs` lines 89–127), so a passthrough is just an empty body. Hook order is snapshot order (priority, then ID), so priority in config controls interaction with other interceptors.
- **Alternatives considered**: `request.intercept_after` (after auth) — deferred to v1; before-auth covers all client routes uniformly and matches the spec's assumption.

## Decision: Matching keys and provider derivation

- **Decision**: Mapping keys match `RequestedModel` (the alias the client sent) with fallback to `Model` (resolved upstream ID) when the requested name is empty; provider-level matches derive the provider as the requested-model text before the first `/` or `.` (clarified with the user).
- **Rationale**: `RequestInterceptRequest` carries both `RequestedModel` and `Model` (`crates/cpa-plugin/src/api.rs` lines 633–645) and has no separate provider field — the prefix derivation is the only signal available to an interceptor without host callbacks.
- **Alternatives considered**: `SourceFormat` as provider (coarse: all Anthropic-format traffic maps to one provider); model-only matching (rejected by the user).

## Decision: Request shape detection and splice technique

- **Decision**: Detect the shape by `SourceFormat` (`openai`, `anthropic`, `gemini`) plus JSON-structural fallback (presence of `messages` / `system` / `system_instruction` / `contents`). Inject by locating the exact splice point in the raw body bytes (a single linear scan) and splicing JSON-escaped prompt text; never re-serialize the whole body.
- **Rationale**: The repo rule "Request bodies are forwarded byte for byte unless a ported rule rewrites them" and "walk a JSON body once and edit by path" (`AGENTS.md`) require byte-for-byte preservation of untouched content. A `serde_json::Value` round-trip would re-serialize and could reorder/reformat the body, violating FR-003 and the parity posture. Splicing preserves everything except the inserted characters.
- **Alternatives considered**: parse + reserialize (rejected: byte preservation); naive `str::find` (rejected: must skip strings/comments; needs a small state machine respecting JSON string escapes — the same technique `crates/cpa-exec/src/claude/signals.rs` uses for path edits).

## Decision: Embedding the prompt collection

- **Decision**: Vendor the pinned tree (`togg53192-cmd/jailbreaks` at `06bb71360bab77294a08be44ee22106e32bedd1f`, the current `main` at creation) under `crates/cpa-jailbreaks/vendor/jailbreaks/`, embed via `include_bytes!` driven by a generated `MANIFEST.json`, and regenerate with `scripts/sync-jailbreaks.sh`.
- **Rationale**: The GitHub tree API shows 68 prompt blobs (one per file; some folders also carry a `README.md`/`AGENTS.md` that are excluded as non-prompts). Slug names derive from file names (`deepseek v4.md` → `deepseek-v4`). `grok-fast-v2.md` (721 bytes) is the withdrawn quarantine stub and is marked blocked. The rfhwef/ duplicates share hashes with other folders' files; the manifest keeps provenance (source path) per slug so operators see the original location.
- **Alternatives considered**: fetch at build time (rejected: offline builds, supply-chain); ship as loose files next to the dylib (rejected: self-containment, the store layout expects a single library).

## Decision: Config schema and reconfigure flow

- **Decision**: The plugin parses the YAML the host delivers on `plugin.register` / `plugin.reconfigure` (the plugin's subtree from `plugins.configs.<id>` with `enabled`/`priority` filled in; `crates/cpa-plugin/src/config.rs` lines 287–327). The config adds `mappings` (list of `{match: model:<name>|provider:<name>, prompt: <slug>, enabled?}`) and `replace_system` (bool, default false).
- **Rationale**: `DEFAULT_CONFIG_YAML` is `enabled: false\npriority: 0\n`; the host sends the item's YAML on every register/reconfigure, so config changes apply without restart (spec FR-003 acceptance scenario 2). No host change needed.
- **Alternatives considered**: a separate config file path (rejected: standard plugin config is the repo contract).

## Decision: Management resource

- **Decision**: Register capability `management_api: true`; answer `management.register` with one resource route (`/jailbreaks`, menu "Jailbreaks") and `management.handle` with an HTML page listing slugs, source paths, sizes, and blocked flags.
- **Rationale**: `pluginapi.ResourceRoute` and `ManagementResponse` shapes verified in `crates/cpa-plugin/src/api.rs` lines 828–878; the Go example serves a browser-navigable resource under `/v0/resource/plugins/<id>/`. FR-009 requires discoverability of valid names.
- **Alternatives considered**: no management surface (rejected: spec FR-009); serving raw JSON instead of HTML (the host renders resources in the dashboard, HTML is the established shape).

## Decision: Testing without network

- **Decision**: Pure-logic unit tests in the rlib (config parse, mapping resolution, provider-prefix derivation, splice injection across the three shapes, passthrough cases, blocked prompt), plus one `libloading` integration test that loads the built `cdylib`, calls `cliproxy_plugin_init`, and drives `call` with real envelope bytes for `plugin.register`, `request.intercept_before`, and `management.handle`.
- **Rationale**: AGENTS.md forbids network tests and requires private fixtures; the repo's own plugin tests either build Go plugins or use the in-process `cpa_plugin::testing::scripted` host. A dylib-drive test keeps the ABI honest without the server. `libloading` is dev-only.
- **Alternatives considered**: full `cpa-server` integration test loading the dylib from `plugins/` (deferred to quickstart's manual validation; the server fixture for plugins requires a compiled artifact and is heavier than a unit-level dylib test).
