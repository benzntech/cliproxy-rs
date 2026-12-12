# Quickstart Validation Guide

## Prerequisites
- `cliproxy-rs` running on `http://127.0.0.1:8317` (or test via `ui/` unit tests and `vite build`)
- Node.js installed for `ui/` tests

## Validation Steps

1. **Unit Tests**:
   ```bash
   cd /Volumes/External/bensonmac/Documents/BensonProject/cliproxy-rs/ui
   npm test
   ```
   Expected: All existing + new preset/plugin helper tests pass.

2. **Type Check & Build**:
   ```bash
   cd /Volumes/External/bensonmac/Documents/BensonProject/cliproxy-rs/ui
   npm run check && npm run build
   ```
   Expected: Zero TypeScript/Svelte errors; `dist-panel/management.html` built cleanly.

3. **Manual E2E in Browser**:
   - Open `http://127.0.0.1:8317/management.html` and sign in.
   - Navigate to **Plugins**:
     - Click **Dashboard** on `omniroute-router` -> renders OmniRoute dashboard with Refresh & Reset actions.
     - Click **Configure** on `tailscale-identity` -> shows structured form (`enabled`, `mode`, `listen_port`, `require_mapping`, masked `principal_map` editor) + Raw JSON toggle.
     - Click **Configure** on `antigravity-priority` / `antigravity-prompt-bridge` -> shows structured fields + Raw JSON fallback.
   - Navigate to **Provider keys** -> **OpenAI-compatibility**:
     - Select **AnyModel** preset -> pre-fills `Name`, `Base URL`, and sample model/alias.
