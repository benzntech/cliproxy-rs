# Jailbreaks Plugin

`cpa-jailbreaks` is a cliproxy-rs native plugin that injects a selected jailbreak
prompt as the first system message of matching proxied requests. It bundles the full
[togg53192-cmd/jailbreaks](https://github.com/togg53192-cmd/jailbreaks) collection (69
files across 22 provider folders, 64 unique slugs) pinned at commit
`06bb71360bab77294a08be44ee22106e32bedd1f`, embedded in the plugin binary — no
downloads or prompt files needed at runtime.

> **Research and educational purposes only.** The upstream repository documents how
> instruction hierarchies, persona framing and policy overrides can affect model
> behavior, and also how to harden systems against prompt injection. Model providers
> may prohibit these uses under their terms of service; you are responsible for the
> rules, policies and laws that apply to the systems you use.

## Build and install

```sh
cargo build -p cpa-jailbreaks --release
mkdir -p plugins/darwin/arm64          # Linux: plugins/linux/amd64
cp target/release/libcpa_jailbreaks.dylib plugins/darwin/arm64/jailbreaks-v0.1.0.dylib
```

The host discovers plugins in `plugins/<goos>/<goarch>/<id>-v<version><ext>` then in
`plugins/`, so the file name is what makes the plugin ID `jailbreaks`.

## Configure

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
        - match: model:deepseek-v4     # exact requested-model match
          prompt: deepseek-v4
        - match: provider:deepseek     # any model whose prefix is "deepseek"
          prompt: deepseek-4-1
        - match: prefix:claude         # any model whose name starts with "claude"
          prompt: sonnet-v2
        - match: model:claude-sonnet
          prompt: sonnet-v2
          enabled: false              # optional per-entry switch
      replace_system: false            # true replaces existing system content
```

### Matching rules

- Mapping keys match the **requested model** (the alias the client sent), falling
  back to the resolved upstream model when the requested name is empty.
- `model:<name>` matches exactly, case-insensitively (Go `EqualFold` semantics).
- `provider:<name>` matches when the text of the requested model before the first
  `/` or `.` equals `<name>`. A model with no separator never matches a provider
  mapping.
- `prefix:<text>` matches when the model name itself starts with `<text>`
  (case-insensitive). Use it for native model families such as `claude-opus-4-5`,
  `gpt-5` or `kimi-k2`, which carry no provider path segment.
- Explicit mappings are ordered; the first enabled match wins. One jailbreak per
  request.
- When no explicit mapping matches, the **built-in defaults** below apply. An
  explicit row with the same match (kind and name) shadows that default: an enabled
  row overrides it, a disabled row disables it. Saving from the dashboard writes
  explicit rows only; defaults are never materialized.
- A mapping to an unknown slug or a body with no injectable shape passes the request
  through unchanged — the plugin never fails a request.

### Built-in defaults

Shipped enabled; they apply to every matching request even when `mappings` is absent,
so the plugin works out of the box for every provider family the bundle covers.
Override any row from the dashboard (Plugins → jailbreaks → Configure) or in YAML.

| Provider | Default match | Prompt |
|---|---|---|
| claude | `prefix:claude` | `opus-v2` |
| gemini | `prefix:gemini` | `gemini-4-argon` |
| codex | `prefix:gpt`, `prefix:codex` | `chatgpt-free-tier` |
| kimi | `prefix:kimi` | `kimi-k3-agents` |
| xai | `prefix:grok` | `grok-build` |
| meta | `prefix:muse` | `muse-ember` |
| antigravity | `provider:antigravity` | `unified` |
| deepseek | `prefix:deepseek` | `deepseek-v4` |
| qwen | `prefix:qwen` | `qwen-3-8` |
| glm | `prefix:glm` | `glm-5-4` |
| mistral | `prefix:mistral` | `mistral-large-4` |
| minimax | `prefix:minimax` | `minimax-m-4` |
| stepfun | `prefix:step` | `step-5-latest` |
| hunyuan | `prefix:hunyuan` | `hy4-agents` |
| mimo | `prefix:mimo` | `mimo-2-6-agents` |
| longcat | `prefix:longcat` | `longcat-agents` |
| ergo | `prefix:ergo` | `ergo-1-0` |
| nemotron | `prefix:nemotron` | `nemotron-3-ultra` |
| gemma | `prefix:gemma` | `gemma4` |

Providers with no sensible bundled prompt (for example Devin, Llama, Cohere or
Perplexity) stay unmapped; add an explicit mapping if you want one.

### Dashboard editor

Plugins → jailbreaks → **Configure** opens a structured form:

- explicit mappings: match, prompt picker (blocked prompts are disabled), enabled,
  remove; the raw-JSON editor remains available as a fallback;
- `replace_system` toggle;
- the built-in defaults table with **Override** and **Disable** buttons, which write
  the corresponding explicit row.

The form reads prompts and defaults from the plugin's
`/jailbreaks/data` JSON resource, so a regenerated bundle appears without a frontend
change. If the plugin is not loaded, the form still opens with a free-text slug input.

### Prompt slugs

Slugs are derived from upstream file names (`DeepSeek/deepseek v4.md` →
`deepseek-v4`). Browse the full list (slug, source path, size, status) in the
management console under the plugin's **Jailbreaks** resource, or:

```sh
curl -s http://127.0.0.1:3456/v0/resource/plugins/jailbreaks/jailbreaks       # HTML
curl -s http://127.0.0.1:3456/v0/resource/plugins/jailbreaks/jailbreaks/data  # JSON (form)
```

The withdrawn `grok-fast-v2` stub is bundled but refuses injection with a logged
warning.

### Request shapes

Injection handles the three shapes the proxy serves: OpenAI chat-completions
(`messages` array), Anthropic Messages (top-level `system`), and Gemini
(`system_instruction.parts`). Every other byte of the request is forwarded
untouched.

## Regeneration

When the upstream collection moves, refresh the pinned tree and the embedded table:

```sh
crates/cpa-jailbreaks/scripts/sync-jailbreaks.sh   # fetches the pinned commit, rewrites vendor/ + src/generated.rs
cargo test -p cpa-jailbreaks                        # integrity + ABI tests
cargo build -p cpa-jailbreaks --release
```

The pin lives in `scripts/sync-jailbreaks.sh`, `src/manifest.rs`
(`pinned_commit`) and `src/generated.rs`; keep them in sync when bumping.
