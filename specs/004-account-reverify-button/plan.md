# Implementation Plan: Account Re-verify Button

## Architecture & Changes
1. **`ui/src/core.ts`**: Export `BUILT_IN_OAUTH_PROVIDERS` and `oauthProviders(plugins)` helper so `Accounts.svelte` and `Connect.svelte` share a single source of truth for OAuth-capable providers.
2. **`ui/src/pages/Accounts.svelte`**: In the expanded account detail `.row`, add a `Re-verify` button for non-`runtime_only` accounts whose `provider(a)` is in `oauthProviders(store.plugins.data)`. Clicking it navigates to `connect/${encodeURIComponent(p)}` via `store.go(...)`.
3. **`ui/src/pages/Connect.svelte`**: Use `oauthProviders(store.plugins.data)` and watch `store.route.arg` so navigating to `#connect/<provider>` automatically invokes `start(provider)` once (and clears the arg or guards with `autoStartedFor` to avoid duplicate calls).
4. **`ui/src/core.test.ts`**: Add unit test for `oauthProviders`.
5. **Build & Verify**: Run `npm run check`, `npm test`, `npm run build` in `ui/`, and rebuild the `cliproxy` binary so the embedded dashboard assets are updated.
