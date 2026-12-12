# Tasks: Jailbreaks Prompt-Injection Plugin

**Input**: Design documents from `specs/006-jailbreaks-plugin/`

**Prerequisites**: plan.md, spec.md, research.md, data-model.md, contracts/plugin-abi.md, quickstart.md

**Tests**: Included. This repo's AGENTS.md requires every change to be verified; the plan mandates pure-logic unit tests plus a dylib ABI smoke test (network-free).

**Organization**: Tasks are grouped by user story so each story is independently implementable and testable.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: Can run in parallel (different files, no dependencies)
- **[Story]**: Which user story this task belongs to (US1 = inject, US2 = config, US3 = collection)

---

## Phase 1: Setup (Shared Infrastructure)

**Purpose**: Crate skeleton, vendored prompt tree, workspace wiring.

- [x] T001 Create `crates/cpa-jailbreaks/` crate skeleton: `Cargo.toml` with `[lib] crate-type = ["cdylib", "rlib"]`, name `cpa-jailbreaks`, edition 2024, workspace inheritance; `src/lib.rs` placeholder
- [x] T002 Add `cpa-jailbreaks` deps in `Cargo.toml`: `libc` (workspace), `serde_json` (workspace), `serde_yaml_ng` (workspace); dev-deps `libloading = "0.8"`; add to workspace by path (glob `crates/*` already covers it — verify `cargo metadata` lists it)
- [x] T003 [P] Add `crates/cpa-jailbreaks/scripts/sync-jailbreaks.sh` that fetches the pinned commit `06bb71360bab77294a08be44ee22106e32bedd1f` of `togg53192-cmd/jailbreaks` (raw.githubusercontent.com), writes files under `vendor/jailbreaks/`, and regenerates `vendor/jailbreaks/MANIFEST.json` (slug, source_path, size, blocked flag; `grok-fast-v2` blocked; duplicate slugs keep first occurrence, aliases recorded)
- [x] T004 [P] Create `vendor/jailbreaks/` with the 69-file prompt tree at the pinned commit (fetch via the sync script or GitHub API; do NOT hand-write prompts) and `MANIFEST.json` listing every file with `slug`, `source_path`, `size`, `blocked`, `alias_of` — 64 unique slugs, 5 `rfhwef/` mirror duplicates as aliases, `grok-fast-v2` blocked
- [x] T005 Add `crates/cpa-jailbreaks/src/manifest.rs` embedding the collection: load prompt bytes via `include_bytes!` from the generated `src/generated.rs` table, expose `list()`, `get(slug)` (aliases resolve to the owning occurrence), `is_blocked`, and `injectable_count`

---

## Phase 2: Foundational (Blocking Prerequisites)

**Purpose**: Envelope codec, config parsing, matching engine, splice injector — everything the C ABI layer will call. MUST be complete before any user story.

**⚠️ CRITICAL**: No user story work can begin until this phase is complete.

- [x] T006 Create `crates/cpa-jailbreaks/src/envelope.rs`: encode/decode `{"ok":true,"result":...}` / `{"ok":false,"error":{"code","message"}}` per contracts/plugin-abi.md; unit tests round-trip both shapes
- [x] T007 Create `crates/cpa-jailbreaks/src/config.rs`: parse the plugin YAML subtree (`enabled`, `priority`, `mappings[]`, `replace_system`) delivered on `plugin.register`/`reconfigure`; validation per data-model.md — `match` MUST be exactly `model:<name>` or `provider:<name>` (else entry skipped + logged), `prompt` non-empty slug, `enabled` default true; a parse failure keeps the previous config and logs (never unloads/fuses self)
- [x] T008 Create `crates/cpa-jailbreaks/src/mapping.rs`: resolve first-match per data-model.md — requested model (fallback resolved model) matched with Go fold semantics (`cpa_core::gostr::GoStr` style: case-insensitive, rune-wise); provider match = text before first `/` or `.`; disabled mappings skipped; unit tests cover exact model, provider prefix, no-separator model never matching provider, empty-requested fallback, first-match-wins
- [x] T009 Create `crates/cpa-jailbreaks/src/inject.rs`: single linear scan of the raw request body locating the splice point (skip JSON strings/escapes), then byte-preserving splice of the JSON-escaped jailbreak — per data-model.md shape table: OpenAI `messages` (insert `{"role":"system","content":...}` at index 0, or replace first system message content when `replace_system`), Anthropic `system` (prepend text block to array form / join string form / add when absent), Gemini `system_instruction.parts` (prepend part / add whole field when absent); bodies matching no shape pass through untouched
- [x] T010 [US1] Add unit tests for the splice injector in `crates/cpa-jailbreaks/src/inject.rs` (test module at the bottom of the file): every shape × (`replace_system` false/true) × (existing system present/absent), asserting the injected bytes are exactly the escaped prompt and all other bytes are identical to the input (byte-for-byte diff); non-JSON / uninjectable bodies returned unchanged
- [x] T011 Add `crates/cpa-jailbreaks/src/log.rs`: `tracing`-based logging helpers — config parse result (debug), injection decision with model + slug (info), blocked prompt attempt (warn), unknown slug / unmatchable body (debug); never accepts or formats request bodies, headers, credentials, or keys
- [x] T012 Add `crates/cpa-jailbreaks/src/management.rs`: `management.register` returns one resource `{"Path":"/jailbreaks","Menu":"Jailbreaks","Description":"..."}`; `management.handle` returns an HTML page (status 200, `text/html; charset=utf-8`) listing slugs, source paths, sizes, blocked flags from `manifest.rs`; unit tests on the HTML builder

**Checkpoint**: Foundation ready — `cargo test -p cpa-jailbreaks` (lib only) passes; user story implementation can begin.

---

## Phase 3: User Story 1 - Inject a configured jailbreak into matching requests (Priority: P1) 🎯 MVP

**Goal**: A loadable plugin that, on `request.intercept_before`, injects the mapped jailbreak as the first system message.

**Independent Test**: Drive the built dylib's call table (via the T015 ABI test): register, then send a `request.intercept_before` with an OpenAI body for a mapped model and assert the returned body contains the jailbreak as the first system message; a non-mapped model returns an empty body (passthrough).

- [x] T013 [US1] Create `crates/cpa-jailbreaks/src/handler.rs`: the method dispatcher — `plugin.register`/`reconfigure` (parse config → swap atomically), `request.intercept_before` (resolve mapping → inject → return modified body base64, or empty body on no-match/error/blocked), `management.*`, unknown method → error envelope `unknown_method`; all per contracts/plugin-abi.md
- [x] T014 [P] [US1] Create `crates/cpa-jailbreaks/src/c_abi.rs`: `#[no_mangle] extern "C" fn cliproxy_plugin_init` filling the `cliproxy_plugin_api` table (abi_version 1, call/free_buffer/shutdown); `call` converts C args → bytes, dispatches through `handler.rs`, writes the response with `libc::malloc`; `free_buffer` calls `libc::free`; return 0 on success, 1 with an error envelope on RPC failure
- [x] T015 [US1] Add `crates/cpa-jailbreaks/tests/abi_smoke.rs`: `libloading` loads the built cdylib (built via `cargo build -p cpa-jailbreaks` in the test), calls `cliproxy_plugin_init` with a stub host API (host_call returns a canned failure, free_buffer no-op), then drives `call` with real envelope bytes for `plugin.register`, `request.intercept_before` (mapped + unmapped + unknown slug + malformed body), and an unknown method — asserting the envelope `ok`/`result` shapes and base64 body handling per contracts/plugin-abi.md
- [x] T016 [US1] Wire `lib.rs` to expose the pure modules (`envelope`, `config`, `mapping`, `inject`, `manifest`, `management`, `log`, `handler`) for unit tests and the `c_abi` entry point; ensure `cargo build -p cpa-jailbreaks --release` produces `libcpa_jailbreaks.dylib`/`.so` and `cargo test -p cpa-jailbreaks` passes (lib + abi smoke)

**Checkpoint**: User Story 1 fully functional — plugin builds, registers, injects on matching requests, passes through on everything else.

---

## Phase 4: User Story 2 - Manage the mapping through the standard plugin config (Priority: P1)

**Goal**: Activation, priority, and per-model/provider mappings flow through `plugins.configs.jailbreaks` with reconfigure support.

**Independent Test**: Unit-level: parse a config YAML exactly as the host sends it (with `enabled`/`priority` filled in), assert mappings and `replace_system` load; reconfigure with a changed mapping swaps the active config; a broken YAML keeps the previous config.

- [x] T017 [US2] Extend `crates/cpa-jailbreaks/src/config.rs` (built in T007) with reconfigure semantics: parse failure keeps the previous config (already required) — add explicit tests for "broken YAML after a good one keeps serving the good config" and "unknown `prompt` slug at request time → passthrough + debug log" per FR-006
- [x] T018 [US2] Add config unit tests in `crates/cpa-jailbreaks/src/config.rs` (test module at the bottom of the file): fixture configs mirroring `plugins.configs.jailbreaks` (from quickstart.md §3): `model:` exact match, `provider:` prefix match, disabled mapping skipped, `replace_system: true/false`, invalid `match` value skipped + logged, host-fill of `enabled`/`priority` accepted

**Checkpoint**: User Story 2 complete — config-driven activation matches the standard plugin workflow, reconfigure works, nothing breaks requests.

---

## Phase 5: User Story 3 - Full collection available out of the box (Priority: P2)

**Goal**: All 69 prompts addressable by stable slug; blocked prompts refuse injection; offline-safe.

**Independent Test**: `manifest.rs` tests: `list()` returns 69 entries with expected slugs/sizes/blocked flags; `get("grok-fast-v2")` is blocked; a regeneration with a changed upstream commit updates the manifest consistently.

- [x] T019 [P] [US3] Complete `crates/cpa-jailbreaks/src/manifest.rs` (built in T005): add unit tests asserting `list().len() == 69`, 64 unique slugs, every slug matches `^[a-z0-9-]+$` and ≤ 128 chars, `grok-fast-v2` is the only blocked entry, duplicate-slug aliases resolve to the owning occurrence, and embedded bytes for three sampled slugs equal the vendored file contents byte-for-byte
- [x] T020 [US3] Add `crates/cpa-jailbreaks/tests/manifest_integrity.rs`: build-time check that every `MANIFEST.json` entry has a corresponding vendored file (via `include_bytes!` availability) and that no vendored `.md` prompt file is missing from the manifest — prevents drift between tree and manifest
- [x] T021 [US3] Extend `handler.rs` (T013) with the blocked-prompt rule: mapping resolves to a blocked slug → inject nothing, log warning (FR-005); add a unit test through `request.intercept_before` with `prompt: grok-fast-v2`

**Checkpoint**: All user stories independently functional — 68 prompts embedded, addressable, protected against blocked/unknown references.

---

## Phase 6: Polish & Cross-Cutting Concerns

**Purpose**: Documentation, hygiene, and end-to-end validation.

- [x] T022 [P] Document the plugin in `docs/CONFIGURATION.md` (or a new `docs/JAILBREAKS-PLUGIN.md` referenced from it): config block, build/install steps (copy to `plugins/<goos>/<goarch>/jailbreaks-v0.1.0.dylib`), regeneration instructions, and the research/educational notice consistent with the upstream repo's disclaimer
- [x] T023 Run `cargo fmt --check` and `cargo clippy -p cpa-jailbreaks -- -D warnings`; fix any findings
- [x] T024 Run full `cargo test -p cpa-jailbreaks` and the quickstart.md live validation (build → install → configure → injection check → negative checks) against a local server; confirm SC-002/SC-003/SC-004

---

## Dependencies & Execution Order

### Phase Dependencies

- **Setup (Phase 1)**: No dependencies — starts immediately
- **Foundational (Phase 2)**: Depends on Setup — BLOCKS all user stories
- **User Stories (Phase 3+)**: All depend on Foundational completion; then sequential in priority order (US1 → US2 → US3), with US3 mostly parallel to US1/US2 (T019–T020 touch only `manifest.rs`/tests)
- **Polish (Phase 6)**: Depends on all user stories

### User Story Dependencies

- **US1 (P1)**: After Foundational; no dependency on US2/US3 (uses a default empty config in T013–T015; `manifest.rs` provides slugs)
- **US2 (P1)**: After Foundational; extends `config.rs` from T007 — no dependency on US1's handler
- **US3 (P2)**: After Foundational; `handler.rs` extension (T021) depends on T013, so run T021 after US1's T013 completes

### Within Each User Story

- Pure logic before C ABI (T013 before T014); ABI smoke test (T015) after both
- Tests before/with implementation per task (repo requires verification with each change)

### Parallel Opportunities

- T003 and T004 (vendored tree + sync script) in parallel
- T005 and T006–T011 after those; T006–T011 (envelope/config/mapping/inject/log/management) are independent files — parallelizable
- T014 and T019 can run before/parallel to T013's handler (different files)
- T019/T020 (manifest tests) parallel to US1/US2 work

---

## Parallel Example: Foundational Phase

```bash
Task: "T006 envelope.rs"      Task: "T007 config.rs"     Task: "T008 mapping.rs"
Task: "T009 inject.rs"        Task: "T011 log.rs"        Task: "T012 management.rs"
```

---

## Implementation Strategy

### MVP First (User Story 1 Only)

1. Complete Phase 1: Setup (T001–T005)
2. Complete Phase 2: Foundational (T006–T012) — CRITICAL, blocks everything
3. Complete Phase 3: User Story 1 (T013–T016)
4. **STOP and VALIDATE**: `cargo test -p cpa-jailbreaks`, build the dylib, run the quickstart injection check
5. Deliver MVP

### Incremental Delivery

1. Setup + Foundational → foundation ready
2. US1 → test independently → MVP (injection works)
3. US2 → test independently (config/reconfigure semantics)
4. US3 → test independently (collection + blocked rule)
5. Polish → docs + clippy/fmt + live validation

---

## Notes

- Every test is network-free with private fixtures (AGENTS.md); the dylib ABI test uses `libloading` on a locally built artifact.
- Request bodies stay byte-for-byte except the injected splice; credentials/content never logged.
- No host-side changes (`cpa-server`, `cpa-plugin`) — the feature is purely additive.
