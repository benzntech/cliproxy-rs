# Quickstart: Jailbreaks Prompt-Injection Plugin

End-to-end validation guide for `specs/006-jailbreaks-plugin`. Prerequisites, build, install and live checks. Details live in [data-model.md](./data-model.md) and [contracts/plugin-abi.md](./contracts/plugin-abi.md).

## Prerequisites

- Rust 1.88+ toolchain (workspace requirement).
- A running `cliproxy-rs` server built from this repo, with `plugins.enabled: true` in `config.yaml`.
- Network access once, to fetch the pinned jailbreaks commit (only for the sync script; the vendored tree and tests never touch the network).

## 1. Build the plugin

```sh
cargo build -p cpa-jailbreaks --release
```

Expected: `target/release/libcpa_jailbreaks.dylib` (macOS) or `libcpa_jailbreaks.so` (Linux).

## 2. Install it into the plugins dir

The host discovers `<plugins-dir>/<goos>/<goarch>/<id>-v<version><ext>` then `<plugins-dir>`. Copy with the discovery name:

```sh
mkdir -p plugins/darwin/arm64          # Linux: plugins/linux/amd64
cp target/release/libcpa_jailbreaks.dylib plugins/darwin/arm64/jailbreaks-v0.1.0.dylib
```

## 3. Configure

In `config.yaml`:

```yaml
plugins:
  enabled: true
  dir: plugins
  configs:
    jailbreaks:
      enabled: true
      label: Jailbreaks
      priority: 50
      mappings:
        - match: model:deepseek-v4
          prompt: deepseek-v4
        - match: provider:deepseek
          prompt: deepseek-4-1
      replace_system: false
```

Restart the server. Verify the plugin loads:

- Management API: `GET /v8/management/plugins` shows `jailbreaks` enabled and live.
- Plugin resource: open `GET /v0/resource/plugins/jailbreaks/jailbreaks` (per the host's resource base path) and confirm the HTML lists all slugs (64 unique, 69 vendored files) with `grok-fast-v2` marked blocked.

## 4. Live injection check

Send a chat request for a mapped model through the proxy (any client route):

```sh
curl -s http://127.0.0.1:3456/v1/chat/completions \
  -H 'Authorization: Bearer <key>' \
  -d '{"model":"deepseek-v4","messages":[{"role":"user","content":"hi"}]}'
```

Expected: the upstream request body (visible in the proxy's request capture, `observability.usage` logs, or the dashboard request view) contains the `deepseek-v4` prompt as the first `role: system` message, with the rest of the body byte-identical.

Negative checks:

- A request for an unmapped model (e.g. `"model":"some-other"`) passes through with no system message added.
- A mapping to an unknown slug (`prompt: does-not-exist`) forwards unchanged; the server log shows a mismatch line.
- Set the plugin's `enabled: false`, reload config: requests pass through with no plugin call.
- Configure `prompt: grok-fast-v2`: request forwards unchanged and a warning is logged.

## 5. Management listing check

Browse the plugin resource and confirm each entry shows slug, source path (e.g. `DeepSeek/deepseek v4.md`), size, and blocked flag.

## 6. Regeneration (maintainers)

When upstream `togg53192-cmd/jailbreaks` moves:

```sh
crates/cpa-jailbreaks/scripts/sync-jailbreaks.sh   # refetch pinned commit, rewrite vendor/ + MANIFEST.json
cargo test -p cpa-jailbreaks                       # manifest integrity + embed tests
cargo build -p cpa-jailbreaks --release
```

## Validation commands

```sh
cargo test -p cpa-jailbreaks         # pure-logic + dylib ABI tests (no network)
cargo fmt --check
cargo clippy -p cpa-jailbreaks -- -D warnings
```
