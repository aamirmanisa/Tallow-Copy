# Agent 07 — Targeted Phase 1 Regression Evidence Review

Reviewed: 2026-06-12T08:40:33-05:00
Workdir: `/mnt/Personal/Nixe`
Scope: report-only review for BLK-020 and Phase 1 Linux/CachyOS smoke evidence. No full smoke rerun.

## Verdict

PASS for the targeted Linux/CachyOS evidence reviewed.

- BLK-020 regression evidence is sufficient for the Linux target.
- Latest Phase 1 smoke ladder artifact is green: `pass=17`, `warn=0`, `fail=0`, `active_blockers=[]`.
- Latest doctor artifact is green: `pass=12`, `warn=0`, `fail=0`.
- No new active Linux/CachyOS blocker is visible in the reviewed artifacts.

## Evidence reviewed

Primary reports/artifacts:

- `docs/mega/phase1-blk020-fix-report.md`
- `docs/mega/phase1-linux-doctor-smoke-report.md`
- `artifacts/phase1/phase1_smoke_ladder_report.json`
- `artifacts/doctor/tallow_doctor_report.json`

Targeted code/config spot-checks:

- `Cargo.toml`
- `src/browser/cdp.rs`
- `src/stdlib/platform/unix/xattr.rs`

## BLK-020 evidence

The BLK-020 report documents the original Linux compile/runtime-test blockers and records the targeted fix verification:

- `cargo check`: passed with warnings.
- `browser_codegen_integration::codegen_emits_fetch_declaration`: passed.
- Previously hanging browser-flow tests passed individually.
- Full `browser_flow_runtime_integration`: `5 passed, 0 failed`; live browser test self-skipped because `TALLOW_RUN_BROWSER_LIVE_TESTS` was not set.

Targeted source/config spot-checks match the documented fixes:

- `Cargo.toml` has `libc = "0.2"` as a direct dependency and `io-uring-backend = ["dep:io-uring"]`, so `libc` is no longer only an optional feature dependency.
- `src/stdlib/platform/unix/xattr.rs` uses `for attr in attrs` and borrows each attr for `xattr::get(src, &attr)` / `xattr::set(dst, &attr, &value)`, matching the xattr iterator fix.
- `src/browser/cdp.rs` contains nested CDP target-message handling:
  - `extract_nested_from_target_event` decodes `Target.receivedMessageFromTarget` payloads and preserves/injects `sessionId`.
  - In the read loop, nested messages with an `id` are routed via `route_cdp_response(nested, &responses).await` instead of re-pushing the wrapper frame.
- `src/browser/cdp.rs` also releases the response-map mutex before awaiting the fallback path on timeout:
  - Timeout path removes the pending `id` inside a scoped block.
  - Only after that block does it call `.send_command_via_target_send_message(...).await`.

Assessment: the documented BLK-020 fixes exist in the current tree, and existing targeted verification artifacts support closure for Linux/CachyOS.

## Phase 1 smoke / doctor evidence

`docs/mega/phase1-linux-doctor-smoke-report.md` records:

- `python3 -m py_compile scripts/phase1_smoke_ladder.py && cargo check --locked`: exit `0`.
- `cargo build --locked --bin tallow && ./target/debug/tallow doctor`: exit `0`.
- Fresh-shell smoke ladder with `TALLOW_RUN_BROWSER_LIVE_TESTS=1` deliberately set to prove default non-live suppression: exit `0`.
- Smoke summary: `pass=17 warn=0 fail=0`.
- Doctor summary: `pass=12 warn=0 fail=0`.

`artifacts/phase1/phase1_smoke_ladder_report.json` confirms:

- `passed: true`
- `summary: { pass: 17, warn: 0, fail: 0 }`
- `active_blockers: []`
- Required targeted rungs passed, including:
  - `cargo check --locked`, exit `0`
  - `cargo build --locked --bin tallow`, exit `0`
  - `cargo test --locked --test browser_codegen_integration codegen_emits_fetch_declaration -- --nocapture`, exit `0`
  - `cargo test --locked --test browser_flow_runtime_integration -- --nocapture --test-threads=1`, exit `0`
  - `/mnt/Personal/Nixe/target/debug/tallow doctor`, exit `0`
  - `/mnt/Personal/Nixe/target/debug/tallow check /mnt/Personal/Nixe/examples/hello_simple.tl`, exit `0`
  - `/mnt/Personal/Nixe/target/debug/tallow run /mnt/Personal/Nixe/examples/hello_simple.tl`, exit `0`, output `30\nbig`
  - `/mnt/Personal/Nixe/target/debug/tallow browser path`, exit `0`, output `/usr/bin/chromium`

`artifacts/doctor/tallow_doctor_report.json` confirms:

- `passed: true`
- `summary: { pass: 12, warn: 0, fail: 0 }`
- Cargo, rustc, git, node, npm probes all pass.
- Current tallow binary version probes pass.
- Browser path/resolver/version probes pass, including Chromium at `/usr/bin/chromium` and version `Chromium 149.0.7827.53 Arch Linux`.

## Active blockers

Latest Linux/CachyOS artifacts show no active blockers:

- Smoke artifact: `active_blockers: []`.
- Reviewed doctor checks have empty `blocker_ids`.

Historical/phase-scope notes:

- The older BLK-020 fix report listed remaining Phase 1 blockers at that time: BLK-001, BLK-002, and BLK-006.
- The newer Linux doctor/smoke report supersedes that Linux gate state and marks BLK-002, BLK-004, BLK-005-for-Phase-1, BLK-006, and BLK-020 closed for Linux/CachyOS.
- Windows BLK-001 is outside this targeted Linux/CachyOS evidence review and is not validated by these artifacts.

## Gaps / limitations

- I did not run a new `cargo check --locked`. This was intentionally skipped to respect report-only/dirty-worktree constraints and avoid unnecessary build-output churn; the smoke artifact already records `cargo check --locked` exit `0` and targeted test exits `0`.
- Smoke artifact command outputs are truncated by the smoke ladder due warning volume, so test pass detail is primarily evidenced by recorded `status=pass` and `exit_code=0`, plus the human smoke/BLK reports.
- Default Phase 1 smoke is explicitly non-live. Live browser launch remains a later/opt-in gate and is not proven here.
- This review is Linux/CachyOS-targeted; it does not validate Windows runtime/toolchain blockers.

## Confidence

High for Linux/CachyOS BLK-020 closure and Phase 1 smoke gate health based on reviewed reports, green JSON artifacts, and targeted code/config spot-checks.

Moderate-to-low outside the Linux/CachyOS scope, especially for Windows/runtime packaging items not exercised by the reviewed evidence.
