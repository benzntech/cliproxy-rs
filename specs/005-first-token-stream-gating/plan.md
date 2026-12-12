# Implementation Plan: First-Token Stream Gating

## Changes
1. **`crates/cpa-server/src/dispatch.rs`**:
   - Add `StreamChunkKind` (`Preamble`, `Content`, `Error { status: u16, message: String }`) and `inspect_stream_chunk(bytes: &[u8]) -> StreamChunkKind` (plus `sse_error_from_json` helper) to classify incoming SSE chunks.
   - Update `finish()` for `ResponseBody::Stream(mut stream) if call.stream` to accumulate `Preamble` chunks in `preface: BytesMut` (capped at `1 MiB`) until `Content` arrives, returning `Err(bootstrap(...))` on `Error` or empty stream.
   - Add unit tests in `dispatch.rs` covering `inspect_stream_chunk` and `finish()` failing over on preamble + SSE `error`.
2. **Verify**:
   - Run `cargo test -p cpa-server` and `cargo build --release`.
   - Install to `/Users/developer/.local/bin/cliproxy`, restart `io.github.vayungodara.cliproxy-rs`, and verify live.
