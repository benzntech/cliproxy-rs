# Feature Specification: First-Token Stream Gating

**Feature Branch**: `005-first-token-stream-gating`
**Created**: 2026-12-11
**Status**: Approved

## User Scenarios & Testing

### User Story 1 - Fall back on preamble-only SSE errors (Priority: P1)
When an upstream provider returns `HTTP 200` and emits SSE preamble chunks (such as `: keepalive`, `ping`, `message_start`, `content_block_start`, or an OpenAI role-only chunk) followed by an SSE `error` event (e.g. `server_error` / `"The upstream provider is temporarily unavailable. Try again shortly."`) before any real content, thinking, or tool-call delta is produced, `cliproxy-rs` must not commit the downstream `200` stream yet. Instead, it treats the pre-content SSE error as a retryable bootstrap failure (`503` / `429`) so `retry_bootstrap` and the combo fallback loop transparently fail over to the next target.

**Acceptance Criteria**:
1. Preamble-only SSE chunks (`: keepalive`, `ping`, `message_start`, empty `content_block_start`, role-only delta) are buffered in `finish()` until either a real content/thinking/tool-call delta (or terminal `message_stop`/`[DONE]`) arrives, an SSE `error` event arrives, the stream ends, or the `1 MiB` safety buffer cap is reached.
2. When an SSE `error` event arrives before any content/tool delta, `finish()` returns `Err(Fault { error, bootstrap: Some(headers) })` with a retryable status (`429` for rate-limit/overloaded, `503` for server/provider errors) so combo fallback triggers.
3. Once a real content/thinking/tool-call delta arrives, the buffered preamble + first content chunk are emitted together as `first: Some(preface.freeze())`, and subsequent chunks stream live without buffering.
4. Unit tests cover preamble buffering, mid-preamble SSE error detection, and normal streaming commit.
