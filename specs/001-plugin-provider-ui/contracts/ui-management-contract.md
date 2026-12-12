# UI & Management API Contract

## 1. Plugin Discovery
- **Endpoint**: `GET /v8/management/plugins`
- **Used Fields**: `plugins[].id`, `plugins[].effective_enabled`, `plugins[].registered`, `plugins[].enabled`, `plugins[].menus[]`, `plugins[].config_fields[]`, `plugins[].metadata`

## 2. Plugin Management Dashboard Route
- **Endpoint**: `<METHOD> /v0/management{menu.path}` (e.g. `GET /v0/management/plugins/omniroute-router`, `POST /v0/management/plugins/omniroute-router?action=reset`)
- **Auth**: `Authorization: Bearer <management-key>`
- **Handling**:
  - When `Content-Type` includes `text/html`, render inside a sandboxed `<iframe srcdoc={html}>` with `sandbox="allow-scripts allow-same-origin"` or form-free view + explicit Refresh and Reset buttons in the parent UI.
  - When `Content-Type` includes `application/json`, pretty-print in a structured panel.

## 3. Plugin Configuration Read/Write
- **Read**: `GET /v8/management/config/plugins/configs/{id}` (via `configValue`)
- **Write**: `PUT /v8/management/config/plugins/configs/{id}` (or `PUT /v0/management/plugins/{id}/config`)

## 4. Provider Group Write (`openai-compatibility`)
- **Read**: `GET /v8/management/config/api-keys/openai-compatibility`
- **Write**: `PUT /v8/management/config/api-keys/openai-compatibility`
