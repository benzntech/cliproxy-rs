# Feature Specification: Account Re-verify Button in Management UI

**Feature Branch**: `004-account-reverify-button`
**Created**: 2026-12-10
**Status**: Approved

## User Scenarios & Testing

### User Story 1 - Re-verify an existing OAuth account from Accounts (Priority: P1)
An operator sees an account on the **Accounts** page (e.g. an Antigravity account returning `403 Verify your account to continue.`). When they expand the account's detail panel, they see a **Re-verify** button alongside `Check quota`, `Refresh token`, `Reset cooldown`, etc. Clicking **Re-verify** navigates to `#connect/<provider>` and automatically starts the OAuth sign-in flow (`GET /oauth/auth-url?provider=<provider>&is_webui=true`), displaying the verification link and callback handler.

**Acceptance Criteria**:
1. Accounts backed by an OAuth-capable provider (`claude`, `codex`, `antigravity`, `kimi`, `kimi-ai`, `xai`, `devin`, `meta`, or a plugin with `supports_oauth`) and not `runtime_only` show a **Re-verify** button in their detail action row.
2. The **Re-verify** button is disabled when `store.busy` is true or `!store.can("GET", "/oauth/auth-url")`.
3. Clicking **Re-verify** opens `#connect/<provider>` and starts the OAuth flow for `<provider>` once, without re-triggering on polling updates.
4. Unit tests cover the shared OAuth-provider helper.
