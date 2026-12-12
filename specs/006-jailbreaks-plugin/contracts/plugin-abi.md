# Contract: Plugin ABI and RPC Envelopes (Jailbreaks Plugin)

The wire contract a native cliproxy-rs plugin implements. The host side is `crates/cpa-plugin` (C ABI 1, schema 6); the reference plugin side is the Go example at `crates/cpa-plugin/tests/goplugins/examples/simple/main.go` and the frozen CLIProxyAPI `sdk/pluginabi` + `sdk/pluginapi` at `ae3ee3be`.

## C ABI

The plugin library (`cdylib`) exports exactly one symbol the host `dlsym`s:

```c
int cliproxy_plugin_init(const cliproxy_host_api* host, cliproxy_plugin_api* plugin);
```

On success the plugin fills `plugin` and returns 0:

```c
typedef struct { uint32_t abi_version; void* host_ctx; host_call_fn call; host_free_fn free_buffer; } cliproxy_host_api;
typedef struct { uint32_t abi_version; plugin_call_fn call; plugin_free_fn free_buffer; plugin_shutdown_fn shutdown; } cliproxy_plugin_api;
```

- `plugin.abi_version` MUST be `1`.
- `plugin.call(method: char*, request: uint8_t*, len: size_t, response: cliproxy_buffer*) -> int`: `method` is NUL-terminated; `request` is host-owned for the call; a response buffer is `malloc`'d by the plugin and released by the host through `plugin.free_buffer`. Return `0` on success, `1` with an error envelope for a normal RPC failure.
- `plugin.free_buffer(ptr, len)`: `free()` the pointer the plugin allocated.
- `plugin.shutdown()`: optional; no-op is fine.
- The host never `dlclose`s the image; the plugin may keep allocations.

## Envelope

Every RPC response is a JSON envelope (field names and casing are exact):

```json
{"ok": true, "result": { ... }}
{"ok": false, "error": {"code": "plugin_error", "message": "..."}}
```

`result` embeds the method's response object directly (it is NOT a JSON string). Empty-body responses may return `{"ok": true, "result": {}}`.

## Methods the plugin must handle

### `plugin.register` / `plugin.reconfigure`

Request: `{"config_yaml": "<base64 of the plugin's YAML subtree>", "schema_version": 6}`

Result (registration):

```json
{
  "schema_version": 6,
  "metadata": {
    "Name": "jailbreaks",
    "Version": "0.1.0",
    "Author": "...",
    "GitHubRepository": "https://github.com/vayungodara/cliproxy-rs"
  },
  "capabilities": {
    "request_interceptor": true,
    "management_api": true
  }
}
```

Metadata field names are the Go wire names (`Name`, `Version`, `Author`,
`GitHubRepository`) — the host decodes `pluginapi.Metadata` exactly that way.
Required metadata: `Name`, `Version`, `Author`, `GitHubRepository` (host rejects
empty). Capabilities must include at least one; this plugin declares
`request_interceptor` and `management_api`.

### `request.intercept_before`

Request (`pluginapi.RequestInterceptRequest`):

```json
{
  "RequestID": "...",
  "TraceID": "...",
  "SourceFormat": "openai|anthropic|gemini",
  "ToFormat": "...",
  "Model": "resolved-upstream-id",
  "RequestedModel": "alias-client-sent",
  "Stream": false,
  "Headers": {"X-Forwarded-For": ["1.2.3.4"]},
  "Body": "<base64 of the client request JSON>",
  "Metadata": {}
}
```

Result (`pluginapi.RequestInterceptResponse`): `Body` is base64. An **empty `Body`** means "forward the original body unchanged". To modify, return the full modified body (base64) plus optionally updated `Headers`/`ClearHeaders` (the plugin leaves headers alone).

```json
{"Headers": {}, "Body": "<base64 modified JSON>", "ClearHeaders": []}
```

Rules: never fail the request — on any parse/mapping error return the empty body. Preserve all bytes except the injected splice. Never terminate (no `Terminate`, no `StatusCode`).

### `management.register`

Request: `{"Plugin": {...}, "BasePath": "...", "ResourceBasePath": "..."}` (fields may be empty in practice).

Result:

```json
{
  "routes": [],
  "resources": [
    {"Path": "/jailbreaks", "Menu": "Jailbreaks", "Description": "Lists bundled jailbreak prompts and block status"}
  ]
}
```

### `management.handle`

Request (`pluginapi.ManagementRequest`): `{"Method": "GET", "Path": "/jailbreaks", "Headers": {...}, "Query": {...}, "Body": "<base64>"}`

Result (`pluginapi.ManagementResponse`):

```json
{"StatusCode": 200, "Headers": {"Content-Type": ["text/html; charset=utf-8"]}, "Body": "<base64 HTML>"}
```

Serve an HTML page listing slugs, source paths, sizes and blocked flags.

## Unknown methods

Return `{"ok": false, "error": {"code": "unknown_method", "message": "unknown method: <method>"}}` (non-zero return with an error envelope is a normal RPC failure, per `native.rs` lines 295–303).

## Config YAML (delivered as `config_yaml`)

The host sends the plugin's subtree from `plugins.configs.jailbreaks`, with `enabled`/`priority` filled in. Plugin-specific fields:

```yaml
enabled: true
priority: 0
mappings:
  - match: model:deepseek-v4
    prompt: deepseek-v4
  - match: provider:deepseek
    prompt: deepseek-4-1
    enabled: true
replace_system: false
```

See `data-model.md` for field validation.
