# Tasks: Jailbreaks Mapping UI & Default Provider Mappings

**Input**: Design documents from `specs/007-jailbreaks-ui/`
**Prerequisites**: `spec.md`, `plan.md`

## Phase 1: Plugin — defaults and prefix matching

- [x] T001 Add `crates/cpa-jailbreaks/src/defaults.rs`: the static `DefaultRule` table from plan D5, with `rules()` accessor and a unit test asserting the table is non-empty, families/matches are unique, and every match parses via `config::split_match`
- [x] T002 Extend `MatchKind` in `crates/cpa-jailbreaks/src/config.rs` with `Prefix`; parse `prefix:<name>` in `split_match`; update `mapping_issues` text; add parse/issue tests
- [x] T003 Extend `crates/cpa-jailbreaks/src/mapping.rs`: prefix matching (Go-folded starts-with) and default resolution after explicit rows, with same-kind/name shadowing (disabled explicit row disables the default); unit tests for prefix hits/misses, default application, enabled override, disabled shadow, and first-match ordering
- [x] T004 Declare `mod defaults;` in `crates/cpa-jailbreaks/src/lib.rs` and keep `cargo fmt`/`clippy` clean for the crate

## Phase 2: Plugin — management data resource

- [x] T005 Add `management::data()` returning the JSON document from plan "Data Contracts"; add `handles_data_path`/strict `handles_path`; dispatch `/jailbreaks/data` vs `/jailbreaks` in `handler.rs`; register the menu-less `/jailbreaks/data` resource in `management::registration()`
- [x] T006 Extend the HTML page with the defaults table (family, match, prompt) and keep the existing counts/table; unit tests for JSON shape, unique-slug filtering, defaults, and both path matchers
- [x] T007 Extend `crates/cpa-jailbreaks/tests/manifest_integrity.rs`: every default rule's prompt exists, is non-blocked, and is not an alias-only slug

## Phase 3: UI — helpers and tests

- [x] T008 Add `core.ts` helpers: `parseJailbreakRows`, `serializeJailbreakRows`, `validJailbreakMatch`, `parseJailbreakData` (tolerant JSON normalization), and `jailbreakDefaultState` (mark defaults shadowed by an explicit row); export types
- [x] T009 Add `core.test.ts` cases: row parsing (missing/invalid/enabled default true), serialization trims, match validation (`model:`, `provider:`, `prefix:`, bad/empty), data parsing (blocked flag, aliases excluded, defaults), shadow detection (enabled and disabled explicit rows)

## Phase 4: UI — structured form

- [x] T010 Add the `jailbreaks` branch to `ui/src/pages/Plugins.svelte`: form state, concurrent config + data-resource load (`pluginRoute` on `/v0/resource/plugins/<id>/jailbreaks/data`), graceful notice + free-text prompt fallback
- [x] T011 Render explicit rows (match input, prompt select with blocked options disabled, enabled checkbox, remove) plus `replace_system`, inline validation errors, and a blocked save button; keep Raw JSON fallback
- [x] T012 Render the defaults table with one-click Override (adds an explicit row with the same match/prompt) and a note that an explicit row shadows the default
- [x] T013 `saveForm` for jailbreaks: preserve unknown keys, write only explicit rows + `replace_system`, duplicate-match confirm, then refresh plugins/config
- [x] T014 Run `npm test`, `npm run check`, `npm run build`; raise the `size.mjs` budget only if needed and document it; fix warnings

## Phase 5: Documentation and verification

- [x] T015 Update `docs/JAILBREAKS-PLUGIN.md`: `prefix:` kind, the full defaults table, per-provider override/shadow semantics, and the Plugins-page editor flow
- [x] T016 Build and reinstall the plugin artifact (`cargo build -p cpa-jailbreaks --release && cp … plugins/darwin/arm64/jailbreaks-v0.1.0.dylib`)
- [x] T017 Live verification: mock upstream + plugin config with only `enabled: true`; assert default injection for `deepseek-v4`; add an explicit `prefix:deepseek` override and assert it wins; assert an unmapped model is byte-identical; verify `/jailbreaks/data` JSON and the dashboard form renders (Chrome if available)
- [x] T018 Final gates: `cargo fmt -p cpa-jailbreaks --check`, `cargo clippy -p cpa-jailbreaks --all-targets -- -D warnings`, `cargo test -p cpa-jailbreaks`, UI tests/check/build; mark tasks complete

## Dependency notes

- T001–T004 before T005–T007 (management data reads the defaults table).
- T008–T009 before T010–T013 (form imports helpers).
- T016 before T017 (live run uses the installed dylib).
- T015 can run in parallel with Phase 3/4.
