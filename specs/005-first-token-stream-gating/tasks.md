# Tasks: First-Token Stream Gating

- [x] T001 Implement `inspect_stream_chunk` and `StreamChunkKind` in `crates/cpa-server/src/dispatch.rs`
- [x] T002 Update `finish()` in `crates/cpa-server/src/dispatch.rs` to gate stream commit on first real content/tool chunk
- [x] T003 Add unit tests for `inspect_stream_chunk` and `finish()` pre-content SSE error handling
- [x] T004 Run `cargo test -p cpa-server` and `cargo build --release`
- [x] T005 Deploy `/Users/developer/.local/bin/cliproxy`, restart service, and verify live
