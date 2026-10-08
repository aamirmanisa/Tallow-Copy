# Phase 1 BLK-020 Fix Report

Date: 2026-06-11
Status: Verified on Linux

## Summary

BLK-020 was closed for the inspected Linux environment. The root `tallow` crate now compiles, and the targeted non-live browser/compiler tests that previously exposed the Linux compile blocker now pass.

## Root causes fixed

1. `libc` was declared optional in `Cargo.toml`, but default Unix code in `src/browser/dpi_bypass.rs` and `src/browser/network_stealth.rs` used `libc::` unconditionally.
2. `src/stdlib/platform/unix/xattr.rs` iterated `&XAttrs`, but `xattr::XAttrs` implements iteration for the value, not `&XAttrs`.
3. Follow-up browser-flow verification exposed CDP test hangs:
   - `send_command_internal` held the response-map mutex across an awaited fallback path after timeout.
   - `read_loop` requeued the same `Target.receivedMessageFromTarget` wrapper frame, causing infinite reprocessing for wrapped target messages.

## Files changed

- `Cargo.toml`
  - Made `libc = "0.2"` a direct dependency.
  - Removed `dep:libc` from the `io-uring-backend` feature list.
- `src/stdlib/platform/unix/xattr.rs`
  - Iterate `attrs` by value and borrow each `attr` for `get`/`set`.
- `src/browser/cdp.rs`
  - Route nested `Target.receivedMessageFromTarget` responses directly instead of re-pushing the wrapper frame.
  - Release the response-map mutex before awaiting the session fallback path.

## Verification

Commands run from `/mnt/Personal/Nixe`:

```bash
cargo check
cargo test --test browser_codegen_integration codegen_emits_fetch_declaration -- --nocapture
cargo test --test browser_flow_runtime_integration cdp_timeout_diagnostics_include_method_session_and_id -- --nocapture --test-threads=1
cargo test --test browser_flow_runtime_integration cdp_wrapped_target_message_flow_handles_nested_responses -- --nocapture --test-threads=1
cargo test --test browser_flow_runtime_integration cdp_navigate_without_response_uses_event_fallback -- --nocapture --test-threads=1
cargo test --test browser_flow_runtime_integration -- --nocapture --test-threads=1
```

Results:

- `cargo check`: passed with warnings.
- `browser_codegen_integration::codegen_emits_fetch_declaration`: passed.
- Individual previously hanging browser-flow tests: passed.
- Full `browser_flow_runtime_integration`: 5 passed, 0 failed; live browser test self-skipped because `TALLOW_RUN_BROWSER_LIVE_TESTS` is not set.

## Review

Independent focused review verdict: PASS.

## Remaining Phase 1 blockers

BLK-020 is closed for Linux, but Phase 1 is not complete because other runtime/bootstrap blockers remain open, especially:

- BLK-001: Windows binary `0xC0000135` runtime dependency failure.
- BLK-002: Windows toolchain/PATH gaps and missing PowerShell on Linux for PowerShell script checks.
- BLK-006: Smoke ladder must pass from a fresh shell and cover all minimum rungs.
