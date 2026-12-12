# Implementation Plan: Jailbreaks Prompt-Injection Plugin

**Branch**: `006-jailbreaks-plugin` | **Date**: 2026-12-12 | **Spec**: [spec.md](./spec.md)

**Input**: Feature specification from `specs/006-jailbreaks-plugin/spec.md`

## Summary

Add a new plugin crate to the `cliproxy-rs` workspace that bundles the full 68-prompt `togg53192-cmd/jailbreaks` collection (pinned at commit `06bb7136`) as embedded data and, on the `request.intercept_before` hook, injects a configured jailbreak as the first system message of matching proxied requests. Activation is per-model / per-provider via the standard `plugins.configs.<id>` YAML; the plugin is a c-shared library (`cdylib`) exporting `cliproxy_plugin_init`, exactly like the Go test plugins the host already loads, so no host-side changes are needed. A management resource lists the bundled prompts.

## Technical Context

**Language/Version**: Rust 1.88 (workspace edition 2024), `crate-type = ["cdylib"]` for the loadable artifact plus an rlib for unit-testable pure logic.

**Primary Dependencies**: `libc` (C ABI buffer allocation), `serde_json` (envelope + config + body splice), `serde_yaml_ng` (config YAML) — all already workspace deps. Dev-only: `libloading` for the ABI smoke test. No tokio: the plugin is called synchronously and must not spin a runtime.

**Storage**: No host storage. The 68 prompts are embedded in the binary (`include_bytes!` from a vendored `vendor/jailbreaks/` tree); a regeneration script refetches the pinned commit.

**Testing**: `cargo test -p cpa-jailbreaks` (pure-logic unit tests: config parse, mapping resolution, splice injection for OpenAI/Anthropic/Gemini shapes, passthrough cases) plus a dev-dependency `libloading` test that dlopens the built dylib, calls `cliproxy_plugin_init`, and drives the exported call table with real envelopes. No network, private fixtures only, per AGENTS.md.

**Target Platform**: macOS arm64 and Linux (the platforms `plugins/` ships; the host's own loader only supports Unix). Build output copied to `plugins/<goos>/<goarch>/jailbreaks-v0.1.0.dylib`.

**Project Type**: Native plugin crate inside the Rust workspace.

**Performance Goals**: Injection is a single linear scan of the request body to locate the splice point (matching the repo rule "walk a JSON body once and edit by path"); no full re-serialization, so untouched bytes are forwarded byte-for-byte.

**Constraints**: Request bodies forwarded byte-for-byte except for the injected insertion; credentials never logged; plugin must never fail a request (pass-through on any parse/mapping error); Windows out of scope.

**Scale/Scope**: 68 embedded prompts, one plugin binary, three request shapes (OpenAI chat-completions, Anthropic Messages, Gemini), one interceptor hook.

## Constitution Check

*GATE: `.specify/memory/constitution.md` is the uncustomized template; applying the repo's own standards from AGENTS.md and the existing feature specs:*
- No network in tests; private `auth-dir`/fixture-only; no real provider traffic.
- No host-side changes (`cpa-server`, `cpa-plugin`) required; plugin is additive and isolated.
- Request bodies byte-for-byte except the documented injection; linear-in-body-size editing.
- Credentials and request content never logged; injection decisions logged only.
- `cargo fmt`, `clippy -D warnings`, and the crate's tests must pass before the feature is done.

## Project Structure

### Documentation (this feature)

```text
specs/006-jailbreaks-plugin/
├── plan.md              # This file
├── research.md          # Phase 0 output
├── data-model.md        # Phase 1 output
├── quickstart.md        # Phase 1 output
├── contracts/           # Phase 1 output
│   └── plugin-abi.md    # The C ABI + RPC envelopes the plugin implements
└── tasks.md             # Phase 2 output (created by /speckit.tasks)
```

### Source Code (repository root)

```text
crates/cpa-jailbreaks/
├── Cargo.toml           # cdylib + rlib; libc, serde_json, serde_yaml_ng; dev: libloading
├── vendor/
│   └── jailbreaks/      # Pinned 68-prompt tree + MANIFEST.json (generated)
├── scripts/
│   └── sync-jailbreaks.sh  # Refetch pinned commit, regenerate MANIFEST.json
└── src/
    ├── lib.rs           # Pure logic (unit-testable): config, mapping, splice, manifest
    ├── c_abi.rs         # #[no_mangle] cliproxy_plugin_init + exported call table
    ├── envelope.rs      # ok/error envelope encode/decode
    ├── config.rs        # YAML config parse (mappings, replace_system)
    ├── mapping.rs       # model/provider matching (requested model, prefix derivation)
    ├── inject.rs        # Splice injection for openai / anthropic / gemini shapes
    ├── manifest.rs      # Embedded jailbreak table (slugs, sizes, blocked flags)
    └── management.rs    # management.register + management.handle (prompt listing)
plugins/darwin/arm64/
└── jailbreaks-v0.1.0.dylib   # Built artifact (copied by build task)
```

**Structure Decision**: A single new crate under `crates/`, mirroring the workspace layout. The pure logic lives in the rlib part so unit tests run without loading the cdylib; the thin `c_abi.rs` layer is the only unsafe-adjacent code. The built dylib drops into the existing `plugins/<goos>/<goarch>/` convention the host discovers.

## Complexity Tracking

> No constitution violations. The cdylib+rlib split in one crate is the minimal structure that keeps the plugin testable without the host; the vendored prompt tree plus sync script is the standard embed-with-provenance pattern.
