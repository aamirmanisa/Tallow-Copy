# Agent 09 — Validation Matrix for Phase 3 Browser Contracts

Report-only scope: Phase 3 `phase3-browser-contracts` validation matrix and evidence. I did not edit shared source/docs, launch a live browser, scrape/crawl external sites, access secrets, deploy, run paid work, or do Windows work. I wrote only this assigned report file.

## Executive validation result

**Agent 09 result: PASS for the non-live Phase 3 acceptance boundary, with non-claims preserved.**

Required manifest gates were run from `/mnt/Personal/Nixe` and passed:

- `cargo check` → exit `0`.
- `cargo test --test browser_codegen_integration codegen_emits_fetch_declaration -- --nocapture` → exit `0`; `1 passed`.
- `env -u TALLOW_RUN_BROWSER_LIVE_TESTS cargo test --test browser_flow_runtime_integration -- --nocapture` → exit `0`; `5 passed`; output included the live-browser skip line.
- `python3 scripts/phase1_smoke_ladder.py --skip-build --skip-targeted-tests` → exit `0`; `pass=14 warn=0 fail=0`.

Additional safe probes/tests also passed:

- `cargo test --test browser_contracts -- --nocapture` → exit `0`; `4 passed`.
- `cargo test --test browser_codegen_integration browser -- --nocapture` → exit `0`; `14 passed`.
- Phase 3 JSON artifacts under `artifacts/phase3/*.json` parsed cleanly.
- Post-test browser process probe found no `chromium`, `chrome`, or `chromedriver` processes.

## Current closure/reclassification status

| Item | Validation status | Evidence | Acceptance statement |
| --- | --- | --- | --- |
| BLK-011 browser stdlib facade | **Accept as closed for Phase 3 contract metadata only** | `src/stdlib/browser.rs` exists; `src/stdlib/mod.rs` registers module dispatch and contract struct method dispatch; `stdlib/browser.tl` declares Phase 3 facade functions; `tests/browser_contracts.rs` passed. | The facade is a non-live contract/status surface (`surface_manifest`, `pipe_transport_status`, `fallback_boundary`). It is not proof of live browser runtime readiness. |
| BLK-012 CDP pipe transport | **Accept as truthfully reclassified/closed as unsupported fail-closed, not implemented** | `src/browser/process.rs` rejects `use_pipe=true` before browser spawn; `src/browser/cdp.rs` `connect_pipe` returns not-yet-available errors; `tests/browser_contracts.rs` passed. | Pipe transport remains unsupported. Acceptance requires docs/artifacts to keep saying `unsupported_fail_closed`; no lower-latency/pipe-ready claim is valid. |
| Browser fallback boundary | **Accept as non-live/fail-closed boundary only** | `src/stdlib/browser.rs` reports `http_to_live_browser_fallback_ready=false`; `artifacts/phase3/browser_pipe_fallback_boundary_report.json` states no live browser launch/scraping was run; browser-flow tests are mock CDP on loopback. | No production fallback readiness, live browser fallback, screenshots/HAR, live crawl, or credentialed session claim is accepted. |

## Validation matrix

| Gate ID | Purpose | Exact command | Actual result | Pass criteria | Fail/stop criteria | Status |
| --- | --- | --- | --- | --- | --- | --- |
| G0 | Scoped preflight and live env check | `cd /mnt/Personal/Nixe && printf 'pwd=%s\n' "$PWD" && printf 'TALLOW_RUN_BROWSER_LIVE_TESTS=%s\n' "${TALLOW_RUN_BROWSER_LIVE_TESTS-<unset>}" && git status --short -- src/browser src/stdlib stdlib/browser.tl tests/browser_*.rs tests/stdlib*.rs docs/browser-*.md docs/operations docs/mega .hermes/project-memory.md artifacts/phase3` | Workdir was `/mnt/Personal/Nixe`; parent env showed `TALLOW_RUN_BROWSER_LIVE_TESTS=<unset>`; scoped dirty state is confined to allowed paths but broad/pre-existing. | Correct repo; live test env not set; no forbidden path edited by this report. | Wrong repo, env set for live tests, or report agent edits shared source/docs. | PASS |
| G1 | Rust compile gate | `cargo check` | Exit `0`; finished dev profile; warnings only. | Exit 0. | Nonzero exit. | PASS |
| G2 | Required fetch/codegen boundary gate | `cargo test --test browser_codegen_integration codegen_emits_fetch_declaration -- --nocapture` | Exit `0`; `test codegen_emits_fetch_declaration ... ok`; `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 19 filtered out`. | Exit 0; confirms fetch declaration/call remains codegen-tested without Chrome/network. | Nonzero exit or live browser/network requirement. | PASS |
| G3 | Required non-live browser-flow runtime gate | `env -u TALLOW_RUN_BROWSER_LIVE_TESTS cargo test --test browser_flow_runtime_integration -- --nocapture` | Exit `0`; output included `skipping live browser test; set TALLOW_RUN_BROWSER_LIVE_TESTS=1 to enable`; `test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out`. | Exit 0; live test skipped while env explicitly unset; mock CDP tests pass. | Env set, missing skip line, browser process launch, external URL/network crawl, hang, or failure. | PASS |
| G4 | Required Phase 1 reduced smoke | `python3 scripts/phase1_smoke_ladder.py --skip-build --skip-targeted-tests` | Exit `0`; `Summary: pass=14 warn=0 fail=0`. | Exit 0 and no smoke failures. | Nonzero exit or failures. | PASS |
| G5 | Browser facade/pipe/fallback contract tests | `cargo test --test browser_contracts -- --nocapture` | Exit `0`; `test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out`. | Browser facade routes, pipe reports fail-closed, pipe launch rejects before spawn, `.tl` declarations exist. | Any facade routing failure; pipe claim reaches Chrome spawn; declarations missing. | PASS |
| G6 | Broader browser codegen/type boundary filter | `cargo test --test browser_codegen_integration browser -- --nocapture` | Exit `0`; `test result: ok. 14 passed; 0 failed; 0 ignored; 0 measured; 6 filtered out`. | Type/codegen browser tests pass without live browser. | Any browser test requires Chrome/network or collapses fetch/browser boundary. | PASS |
| G7 | Phase 3 artifact parse probe | Python JSON parse over `artifacts/phase3/*.json` | Exit `0`; all 6 JSON artifacts parsed. | Artifacts parse as JSON and expose expected schema/version keys. | Invalid/missing artifacts if acceptance depends on them. | PASS |
| G8 | Post-test live process sanity | `pgrep -a chromium || true; pgrep -a chrome || true; pgrep -a chromedriver || true` | Exit `0`; headings printed with no matching process lines. | No browser/chromedriver process observed after validation. | Browser/chromedriver process remains or evidence of live launch. | PASS |

## Exact command/output evidence

### E0 — scoped preflight / env / existence probes

Command:

```bash
set -o pipefail
cd /mnt/Personal/Nixe
printf 'pwd=%s\n' "$PWD"
printf 'TALLOW_RUN_BROWSER_LIVE_TESTS=%s\n' "${TALLOW_RUN_BROWSER_LIVE_TESTS-<unset>}"
git status --short -- src/browser src/stdlib stdlib/browser.tl tests/browser_*.rs tests/stdlib*.rs docs/browser-*.md docs/operations docs/mega .hermes/project-memory.md artifacts/phase3
for p in src/stdlib/browser.rs stdlib/browser.tl tests/browser_flow_runtime_integration.rs artifacts/phase3; do
  if [ -e "$p" ]; then printf '%s exists\n' "$p"; else printf '%s missing\n' "$p"; fi
done
```

Observed output summary, exact key lines:

```text
pwd=/mnt/Personal/Nixe
TALLOW_RUN_BROWSER_LIVE_TESTS=<unset>
 M docs/browser-specs.md
 M src/stdlib/mod.rs
 M stdlib/browser.tl
 M tests/browser_codegen_integration.rs
?? .hermes/project-memory.md
?? docs/mega/
?? docs/operations/
?? src/stdlib/browser.rs
?? tests/browser_contracts.rs
?? tests/browser_flow_runtime_integration.rs
src/stdlib/browser.rs exists
stdlib/browser.tl exists
tests/browser_flow_runtime_integration.rs exists
artifacts/phase3 exists
```

The full scoped status output contained many additional allowed `src/browser/**`, `src/stdlib/**`, `tests/stdlib*.rs`, `docs/mega/**`, and `docs/operations/**` dirty/untracked lines. I did not revert or normalize them.

### E1 — required compile gate

Command:

```bash
cd /mnt/Personal/Nixe
cargo check
```

Observed output tail, exact key lines:

```text
warning: `tallow-net` (lib) generated 1 warning (run `cargo fix --lib -p tallow-net` to apply 1 suggestion)
warning: `tallow` (lib) generated 31 warnings (run `cargo fix --lib -p tallow` to apply 16 suggestions)
warning: `tallow` (bin "tallow") generated 9 warnings (run `cargo fix --bin "tallow" -p tallow` to apply 5 suggestions)
warning: `tallow` (bin "simd_scrape") generated 2 warnings (run `cargo fix --bin "simd_scrape" -p tallow` to apply 2 suggestions)
warning: `tallow` (bin "categorize") generated 2 warnings (run `cargo fix --bin "categorize" -p tallow` to apply 1 suggestion)
warning: `tallow` (bin "kroger_prices") generated 2 warnings (run `cargo fix --bin "kroger_prices" -p tallow` to apply 2 suggestions)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 1.99s
```

Terminal exit code: `0`.

### E2 — required codegen/fetch gate

Command:

```bash
cd /mnt/Personal/Nixe
cargo test --test browser_codegen_integration codegen_emits_fetch_declaration -- --nocapture
```

Observed output tail, exact key lines:

```text
     Running tests/browser_codegen_integration.rs (target/debug/deps/browser_codegen_integration-a5c3cff743730279)

running 1 test
[tallow] compile error: function `main` makes network calls but has no @legal annotation
         All network-touching functions require @legal(basis: ..., purpose: "...").
test codegen_emits_fetch_declaration ... ok

test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 19 filtered out; finished in 0.00s
```

Terminal exit code: `0`. The printed `[tallow] compile error` is expected diagnostic text asserted/observed by the test path; it did not fail the test.

### E3 — required browser-flow runtime gate with live tests explicitly unset

Command:

```bash
cd /mnt/Personal/Nixe
printf 'parent TALLOW_RUN_BROWSER_LIVE_TESTS=%s\n' "${TALLOW_RUN_BROWSER_LIVE_TESTS-<unset>}"
env -u TALLOW_RUN_BROWSER_LIVE_TESTS cargo test --test browser_flow_runtime_integration -- --nocapture
```

Observed output tail, exact key lines:

```text
parent TALLOW_RUN_BROWSER_LIVE_TESTS=<unset>
     Running tests/browser_flow_runtime_integration.rs (target/debug/deps/browser_flow_runtime_integration-b56494589e67b158)

running 5 tests
skipping live browser test; set TALLOW_RUN_BROWSER_LIVE_TESTS=1 to enable
test live_browser_launch_new_page_goto_title_data_url ... ok
test cdp_new_page_navigate_title_flow_tracks_goto_path ... ok
test cdp_wrapped_target_message_flow_handles_nested_responses ... ok
test cdp_timeout_diagnostics_include_method_session_and_id ... ok
test cdp_navigate_without_response_uses_event_fallback ... ok

test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.19s
```

Terminal exit code: `0`. This is the decisive non-live boundary check: the command explicitly used `env -u TALLOW_RUN_BROWSER_LIVE_TESTS`, and the live test printed the skip line.

### E4 — required reduced Phase 1 smoke ladder

Command:

```bash
cd /mnt/Personal/Nixe
python3 scripts/phase1_smoke_ladder.py --skip-build --skip-targeted-tests
```

Observed output, exact lines:

```text
Tallow Phase 1 smoke ladder — Linux/CachyOS
Repo: /mnt/Personal/Nixe
Binary: /mnt/Personal/Nixe/target/debug/tallow
[PASS] platform:uname: command completed
[PASS] tool:cargo: command completed
[PASS] tool:rustc: command completed
[PASS] tool:git: command completed
[PASS] tool:node: command completed
[PASS] tool:npm: command completed
[PASS] cargo-check: command completed
[PASS] tallow-binary-present: found executable: /mnt/Personal/Nixe/target/debug/tallow
[PASS] tallow---version: command completed
[PASS] tallow-version: command completed
[PASS] tallow-doctor: command completed
[PASS] tallow-check-hello: command completed
[PASS] tallow-run-hello: command completed
[PASS] tallow-browser-path: command completed

Summary: pass=14 warn=0 fail=0
Report: /mnt/Personal/Nixe/artifacts/phase1/phase1_smoke_ladder_report.json
```

Terminal exit code: `0`.

### E5 — focused browser contract tests

Command:

```bash
cd /mnt/Personal/Nixe
cargo test --test browser_contracts -- --nocapture
```

Observed output tail, exact lines:

```text
     Running tests/browser_contracts.rs (target/debug/deps/browser_contracts-2f7a036f448e9d74)

running 4 tests
test stdlib_browser_facade_routes_contract_status ... ok
test stdlib_browser_facade_reports_pipe_fail_closed ... ok
test browser_process_rejects_pipe_before_spawning_chrome ... ok
test stdlib_browser_tl_declares_phase3_contract_facade ... ok

test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

Terminal exit code: `0`.

### E6 — browser codegen/type boundary filter

Command:

```bash
cd /mnt/Personal/Nixe
cargo test --test browser_codegen_integration browser -- --nocapture
```

Observed output tail, exact key lines:

```text
     Running tests/browser_codegen_integration.rs (target/debug/deps/browser_codegen_integration-a5c3cff743730279)

running 14 tests
test browser_handle_debug_format ... ok
test browser_goto_typechecks_as_browser_nav_function ... ok
test browser_object_clone_independence ... ok
test browser_object_display_element ... ok
test browser_launch_program_typechecks ... ok
test browser_object_display_page ... ok
test browser_object_display_browser ... ok
test w0100_not_emitted_with_browser_goto ... ok
test codegen_browser_element_click ... ok
test codegen_fetch_and_browser_coexist ... ok
test codegen_browser_element_attribute ... ok
test fetch_and_browser_are_distinct_code_paths ... ok
test codegen_browser_page_reload ... ok
test codegen_emits_browser_launch_declaration ... ok

test result: ok. 14 passed; 0 failed; 0 ignored; 0 measured; 6 filtered out; finished in 0.01s
```

Terminal exit code: `0`.

### E7 — Phase 3 artifact JSON parse probe

Command:

```bash
cd /mnt/Personal/Nixe
python3 - <<'PY'
import json
from pathlib import Path
root=Path('artifacts/phase3')
for p in sorted(root.glob('*.json')):
    with p.open('r', encoding='utf-8') as f:
        data=json.load(f)
    if isinstance(data, dict):
        schema=data.get('schema_version') or data.get('schema') or '<no-schema-key>'
        status=data.get('status') or data.get('phase_status') or data.get('overall_status') or '<no-status-key>'
    else:
        schema='<non-dict-json>'
        status='<non-dict-json>'
    print(f'{p}: ok schema={schema} status={status}')
PY
```

Observed output, exact lines:

```text
artifacts/phase3/artifact_manifest.json: ok schema=tallow.phase3_artifact_manifest.v1 status=<no-status-key>
artifacts/phase3/browser_contract_validation_report.json: ok schema=tallow.browser_contract_validation_report.v1 status=<no-status-key>
artifacts/phase3/browser_pipe_fallback_boundary_report.json: ok schema=tallow.browser_pipe_fallback_boundary_report.v1 status=<no-status-key>
artifacts/phase3/browser_surface_manifest.json: ok schema=tallow.browser_surface_manifest.v1 status=<no-status-key>
artifacts/phase3/contract_validation_report.json: ok schema=tallow.contract_validation.v1 status=<no-status-key>
artifacts/phase3/stdlib_surface_manifest.json: ok schema=tallow.stdlib_surface_manifest.v1 status=<no-status-key>
```

Terminal exit code: `0`.

### E8 — post-test process sanity check

Command:

```bash
cd /mnt/Personal/Nixe
printf '%s\n' 'chromium processes:'; pgrep -a chromium || true
printf '%s\n' 'chrome processes:'; pgrep -a chrome || true
printf '%s\n' 'chromedriver processes:'; pgrep -a chromedriver || true
```

Observed output, exact lines:

```text
chromium processes:
chrome processes:
chromedriver processes:
```

Terminal exit code: `0`.

## Acceptance criteria

Phase 3 browser contracts are acceptable only if all of the following remain true:

1. Required gates G1-G4 pass in this repo on Linux.
2. Browser-flow tests are run with `TALLOW_RUN_BROWSER_LIVE_TESTS` explicitly unset, and the output includes the skip line.
3. `src/stdlib/browser.rs` exists and is registered through `src/stdlib/mod.rs`.
4. `tests/browser_contracts.rs` or equivalent tests prove the stdlib browser facade, `.tl` declarations, pipe status, and pre-spawn pipe rejection.
5. BLK-011 is closed only as a **non-live browser contract metadata facade**, not as live browser readiness.
6. BLK-012 is closed/reclassified only as **unsupported fail-closed**, not as implemented pipe transport.
7. Artifacts/docs keep `claims_live_browser_ready=false`, `claims_production_fallback_ready=false`, and pipe status `unsupported_fail_closed` unless a future human-approved live/pipe implementation gate changes the evidence.
8. No command launches live Chrome/Chromium, scrapes/crawls live external websites, touches secrets, deploys, or produces live screenshots/HAR/crawl artifacts.

## Non-claims to preserve

This validation does **not** claim:

- Live browser launch works in this environment.
- Live external scraping/crawling was executed.
- CDP pipe transport is implemented.
- Browser fallback is production-ready.
- Stealth/anti-bot/CAPTCHA/session-pool/distributed-browser features are production proven.
- Screenshots, HAR capture, credentialed sessions, or live site artifacts are validated.
- Windows behavior is validated.

## Notes / issues encountered

- Cargo emitted existing warnings across `tallow-net`, `tallow` library, and several bins, but all required gates exited `0`.
- The worktree is intentionally dirty and broad. I did not clean, revert, normalize, or edit any shared source/docs.
- A first shell preflight used `printf '--- ...'` and Bash treated the leading dashes as an invalid `printf` option; I corrected subsequent probes with `printf '%s\n' ...`. No validation result depends on that formatting hiccup, and no files were changed by it.
