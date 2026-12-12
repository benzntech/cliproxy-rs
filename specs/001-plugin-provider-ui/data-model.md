# Data Model: Plugin Management & Multi-Provider Routing UI

## Entities

### 1. PluginEntry (from `GET /v8/management/plugins`)
- `id`: string (e.g. `"tailscale-identity"`, `"omniroute-router"`, `"antigravity-priority"`, `"antigravity-prompt-bridge"`)
- `configured`: boolean
- `registered`: boolean
- `enabled`: boolean
- `effective_enabled`: boolean
- `supports_oauth`: boolean
- `oauth_provider`: string
- `supports_quota`: boolean
- `quota_provider`: string
- `config_fields`: `ConfigField[]` (`name`, `type`, `enum_values`, `description`)
- `menus`: `PluginMenu[]` (`path`, `menu`, `description`)
- `metadata`: `{ name, version, author, github_repository, logo }`

### 2. TailscaleIdentityConfig (`plugins/configs/tailscale-identity`)
- `enabled`: boolean
- `mode`: `"auto"` | `"local"` | `"header"` | string
- `listen_port`: number (default `8318`)
- `require_mapping`: boolean
- `principal_map`: `Record<string, string>` (Tailscale login/email -> CPA client API key; masked by default in UI)

### 3. OmniRouteConfig (`plugins/configs/omniroute-router`)
- `enabled`: boolean
- `strategy`: `"priority"` | `"round-robin"` | `"weighted"` | string
- `combos`: `ComboEntry[]`
  - `name`: string
  - `aliases`: `string[]`
  - `strategy`: string
  - `targets`: `{ provider: string, model: string }[]`

### 4. ProviderPreset (UI-side template for `api-keys/openai-compatibility`)
- `id`: string (e.g. `"anymodel"`, `"goedelmachines"`, `"openrouter"`, `"deepseek"`)
- `label`: string
- `name`: string (default group name)
- `baseUrl`: string (e.g. `"https://anymodel.org/v1"`)
- `sampleModel`: string
- `sampleAlias`: string
