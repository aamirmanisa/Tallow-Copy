# Agent 06 — Docs/status consistency audit for Phase 3 browser contracts

## Scope and boundary

- Repo/workdir inspected: `/mnt/Personal/Nixe`.
- Task: audit docs/status consistency for Phase 3 browser contracts after acceptance, especially `docs/browser-specs.md`, relevant `docs/operations/**`, `docs/mega/**` status files, `.hermes/project-memory.md`, `artifacts/phase3/**`, and this phase report directory.
- Report-only constraint honored: no shared source/docs/status files were edited. This report is the only file written by this Agent 06 pass.
- Forbidden work avoided: no live browser launch, no live external scraping/crawling, no secrets, no destructive/deploy/paid/Windows work.

## Summary verdict

Phase 3 docs/status are mostly consistent after acceptance:

- `BLK-011` is truthfully closed/reclassified for the **non-live browser stdlib facade/contract metadata layer** only.
- `BLK-012` is truthfully closed/reclassified as **CDP pipe transport unsupported/fail-closed**, not implemented.
- The accepted evidence consistently says **no live browser launch**, **no live external scraping**, **no production browser fallback readiness**, **no screenshot/HAR readiness**, **no credentialed session readiness**, and **no benchmark/performance or Windows claim**.

Remaining doc/status consistency issues to fix after acceptance:

1. `docs/operations/troubleshooting.md:26` still says to “enable browser fallback when JS challenge is required.” Nearby `:23` and `:49` correctly gate browser fallback, but line 26 should be reworded to route JS-challenge cases through the Phase 3+ live/human-approved browser-fallback gate instead of sounding operationally enabled now.
2. `docs/mega/tallow-1000x-docs-contract-map.md:77` is partly stale: it still says `docs/browser-specs.md` overclaims CDP pipe transport. Pipe wording in `docs/browser-specs.md` is now corrected; the docs-map should instead say browser specs have a Phase 3 non-claim notice and pipe is unsupported/fail-closed, while broader feature counts/feature-matrix sections remain drift-risk unless per-feature statuses are added.
3. `docs/browser-specs.md` now has a strong top-of-file Phase 3 verification/non-claim notice and corrected pipe wording, but lower feature sections and Appendix B still use broad product/spec language. This is acceptable as a capability-map document only if the preamble remains prominent; a later docs cleanup should add per-feature status tags to avoid excerpt-level overclaims.

## File-by-file audit notes

### `docs/browser-specs.md`

Current consistency: acceptable for Phase 3 with residual drift risk.

Good current lines:

- `docs/browser-specs.md:3` clearly states the document is a capability map, not production readiness; accepted evidence is limited to WebSocket CDP contracts, non-live/mock tests, a non-live stdlib facade manifest, and fail-closed pipe/fallback boundaries.
- `docs/browser-specs.md:113`, `:130`, `:140`, and `:151` consistently mark CDP pipe as reserved/not currently implemented and WebSocket as the current transport.

Residual risk:

- The lower feature sections still read like product capabilities if copied without the Phase 3 preamble. Examples include real Chrome/authentic TLS wording, stealth/privacy/legal-compliance design bullets, HAR/recording/auth/CAPTCHA/distributed-pool/scheduler sections, and Appendix B “Yes” cells.
- Recommended after acceptance: add per-feature status labels such as `source-present`, `non-live/mock-tested`, `contract metadata only`, `unsupported fail-closed`, `live-gated`, or `research/drift-risk`.

### `docs/operations/**`

Current consistency: mostly good, one wording fix recommended.

- `docs/operations/phase1-smoke-ladder.md` correctly says targeted browser tests force `TALLOW_RUN_BROWSER_LIVE_TESTS=0` and live browser launch proof is a separate explicit gate.
- `docs/operations/tallow-target-normalization.md`, `tallow-request-plan-builder.md`, and `tallow-request-plan-runner.md` continue to say browser fallback execution, screenshot/HAR capture, auth, and production/live gates remain unsupported/deferred.
- `docs/operations/troubleshooting.md:23` correctly says browser fallback is not a default production remedy until later live/human-approved fallback proof.
- `docs/operations/troubleshooting.md:49` correctly says protected targets must route through the Phase 3+ browser-fallback gate and must not auto-enable live production fallback from the troubleshooting playbook alone.
- Stale wording: `docs/operations/troubleshooting.md:26` says to “enable browser fallback when JS challenge is required.” Recommended replacement direction: “capture evidence and route JS-challenge cases through the Phase 3+ live/human-approved browser-fallback gate; do not enable production/live fallback by default.”

### `docs/mega/**` status files

Current consistency: mostly good.

- `docs/mega/tallow-1000x-blocker-register.md` is consistent with Phase 3 acceptance:
  - `BLK-011`: `Phase 3 Complete / Live Deferred`.
  - `BLK-012`: `Phase 3 Complete / Unsupported Fail-Closed`.
- `docs/mega/tallow-1000x-capability-matrix.md` is consistent:
  - Browser stdlib facade is `Implemented for Phase 3 contract metadata`.
  - CDP pipe transport is `Unsupported fail-closed`.
  - Browser fallback policy/session reuse remains `Partial / live deferred`.
- `docs/mega/tallow-1000x-system-map.md` is consistent: browser system is large/partial; WebSocket CDP source is real; pipe is unsupported/fail-closed; non-live tests pass; live browser/fallback/session evidence requires later human-approved gates.
- `docs/mega/tallow-1000x-phase-execution-log.md` is consistent in the new Phase 3 section: Phase 3 accepted only facade/metadata and fail-closed boundaries, with non-claims preserved.
- Stale wording: `docs/mega/tallow-1000x-docs-contract-map.md:77` should be refreshed. It still says CDP pipe transport appears overclaimed in `docs/browser-specs.md`; after Phase 3, the pipe claim is corrected. Keep `docs/browser-specs.md` as `Research / spec / drift risk`, but update the caution to focus on broad feature-count/feature-matrix sections rather than pipe.

### `.hermes/project-memory.md`

Current consistency: good.

- The Phase 3 checkpoint says Phase 3 is accepted only for browser contract/facade and fail-closed boundaries.
- It records BLK-011/BLK-012 closure/reclassification truthfully.
- It explicitly preserves non-claims for live browser launch, live external scraping, production browser fallback, screenshots/HAR, credentialed sessions, stealth/anti-bot readiness, benchmarks, production compliance, and Windows support.

### `artifacts/phase3/**`

Current consistency: good.

- `browser_surface_manifest.json` says `claims_live_browser_ready=false` and `claims_production_fallback_ready=false`.
- `browser_pipe_fallback_boundary_report.json` says pipe is `unsupported_fail_closed`, rejects before launch, launches no browser, and live/prod fallback is false.
- `browser_contract_validation_report.json` passed all listed checks, including `fallback-nonclaim` and `docs-overclaim-boundary`.
- `stdlib_surface_manifest.json` reports `browser` as aligned with `declared_function_count=164` and `rust_module=true`.
- `artifact_manifest.json` indexes the five Phase 3 JSON artifacts.

### Phase report directory

Current consistency: good if final reports are treated as authoritative.

- `final-integration-report.md` and `final-independent-qa-report.md` consistently state Phase 3 acceptance boundaries.
- Earlier per-agent reports are historical audit/design inputs from before or during integration; they should not override the final integration/QA packet.
- This Agent 06 report has been rewritten to reflect the post-acceptance state.

## Non-claims to preserve

Do **not** claim any of the following from Phase 3 evidence:

- live browser launch readiness;
- live external scraping/crawling readiness;
- production browser fallback readiness;
- credentialed browser sessions, secrets, or vault-backed auth readiness;
- screenshot/HAR/full-capture production readiness;
- CAPTCHA solving or stealth/anti-bot production readiness;
- benchmark/performance readiness;
- production compliance enforcement;
- Windows support.

## Commands and exact outputs

### 1. Workdir and scoped git status

Command:

```bash
pwd && git status --short -- docs/browser-specs.md docs/operations docs/mega/tallow-1000x-blocker-register.md docs/mega/tallow-1000x-capability-matrix.md docs/mega/tallow-1000x-docs-contract-map.md docs/mega/tallow-1000x-phase-execution-log.md docs/mega/tallow-1000x-system-map.md docs/mega/phase3-browser-contracts-10agent .hermes/project-memory.md artifacts/phase3
```

Output:

```text
/mnt/Personal/Nixe
 M docs/browser-specs.md
?? .hermes/project-memory.md
?? docs/mega/phase3-browser-contracts-10agent/
?? docs/mega/tallow-1000x-blocker-register.md
?? docs/mega/tallow-1000x-capability-matrix.md
?? docs/mega/tallow-1000x-docs-contract-map.md
?? docs/mega/tallow-1000x-phase-execution-log.md
?? docs/mega/tallow-1000x-system-map.md
?? docs/operations/
```

### 2. Docs/status claim scan

Command:

```bash
python3 - <<'PY'
from pathlib import Path
paths = [
    Path('docs/browser-specs.md'),
    Path('docs/operations/troubleshooting.md'),
    Path('docs/mega/tallow-1000x-blocker-register.md'),
    Path('docs/mega/tallow-1000x-capability-matrix.md'),
    Path('docs/mega/tallow-1000x-docs-contract-map.md'),
    Path('docs/mega/tallow-1000x-system-map.md'),
    Path('docs/mega/tallow-1000x-phase-execution-log.md'),
    Path('.hermes/project-memory.md'),
    Path('docs/mega/phase3-browser-contracts-10agent/final-integration-report.md'),
    Path('docs/mega/phase3-browser-contracts-10agent/final-independent-qa-report.md'),
]
patterns = [
    'Phase 3 verification status', 'capability map, not a production readiness claim',
    'use_pipe', 'Pipe |', 'CdpWriter', 'current implementation uses WebSocket',
    'BLK-011', 'BLK-012', 'Browser stdlib facade', 'CDP pipe transport',
    'browser fallback', 'production fallback', 'live browser', 'live external',
    'enable browser fallback when JS challenge is required',
    'Missing', 'Some features, such as CDP pipe transport, appear overclaimed',
    'Phase 3 is accepted', 'claims_live_browser_ready', 'unsupported_fail_closed',
]
for path in paths:
    if not path.exists():
        print(f'## {path} (missing)')
        continue
    print(f'## {path}')
    hits=[]
    for i,line in enumerate(path.read_text(encoding='utf-8', errors='replace').splitlines(),1):
        if any(p in line for p in patterns):
            hits.append((i,line))
    for i,line in hits[:80]:
        print(f'{i}: {line}')
    if len(hits)>80:
        print(f'... {len(hits)-80} more hits omitted')
PY
```

Output:

```text
## docs/browser-specs.md
3: > **Phase 3 verification status (Linux/CachyOS, 2026-06-12):** This document is a capability map, not a production readiness claim. Current accepted evidence is limited to WebSocket CDP contracts, non-live/mock browser-flow tests, a non-live stdlib browser facade manifest, and fail-closed CDP pipe/fallback boundaries. Live browser launch, live external scraping, credentialed sessions, screenshots/HAR capture, production browser fallback, and benchmark/performance claims remain human-gated or later-phase work unless separately approved and proven.
113: | `use_pipe` | bool | `false` | Reserved for future pipe transport; currently not implemented |
130: | Pipe | `--remote-debugging-pipe` | n/a | Reserved; not currently implemented |
132: ### CdpWriter Abstraction
135: pub enum CdpWriter {
140: The current implementation uses WebSocket transport. Pipe support is documented as a future option only.
151: use_pipe = false           # Reserved; no pipe transport is currently implemented
## docs/operations/troubleshooting.md
22: | `401 Unauthorized` | Missing/expired token, cookie, or signed header. | Refresh credentials, regenerate tokens, and verify auth headers/cookies are present on each request. |
26: | Read/connect timeouts | Aggressive timeout values, saturated network, overloaded target, or blocked challenge flow. | Separate connect/read timeouts, raise limits moderately, add retry with jitter, and enable browser fallback when JS challenge is required. |
31: ### 1) Missing Function Errors
49: 3. If target is protected, capture the evidence and route it through the Phase 3+ browser-fallback gate. Do not auto-enable live browser fallback in production from this troubleshooting playbook alone.
## docs/mega/tallow-1000x-blocker-register.md
16: Phase 2 contract consolidation is complete for Linux/CachyOS contract/local-native gates. Report-only reconnaissance lives under `docs/mega/phase2-contract-reports/`, producer/runtime sweeps under `docs/mega/phase2-producer-migration-10agent/`, `docs/mega/phase2-request-plan-runtime-10agent/`, and final completion sweep under `docs/mega/phase2-completion-10agent/`. Current Phase 2 accepted state: contract-defined, producer-migrated for target normalization/request-plan generation, local/mock runtime-verified for supported GET/POST JSON GraphQL/retry/redacted artifacts, zero-I/O live policy preflight verified, extraction/auth/browser unsupported semantics fail closed before network I/O, and stdlib drift is manifest-gated by `artifacts/phase2/stdlib_surface_manifest.json`. Production-live scraping, vault auth, browser fallback, schema-defined extraction rows, full stdlib parity, and Phase 9 compliance remain later-phase work.
20: Phase 3 browser contracts are accepted for the scoped contract/facade and fail-closed boundary. Acceptance packet: `docs/mega/phase3-browser-contracts-10agent/final-integration-report.md` and `docs/mega/phase3-browser-contracts-10agent/final-independent-qa-report.md`. The accepted slice adds a non-live `src/stdlib/browser.rs` metadata facade, TL contract declarations, browser contract tests, a Phase 3 browser surface manifest, and explicit CDP pipe/fallback non-claims. CDP pipe transport is not implemented; it is deliberately `unsupported_fail_closed`. Live browser launch, live external scraping, screenshots/HAR, credentialed sessions, production browser fallback readiness, and benchmark/performance claims remain later/human-gated work.
39: | BLK-005 | P1 | Browser runtime | Linux/CachyOS browser discovery/path proof needed verification. | Fresh-shell smoke and doctor reports passed `tallow browser path` with `/usr/bin/chromium`; doctor browser version probe returned `Chromium 149.0.7827.53 Arch Linux`. Default smoke ladder forces `TALLOW_RUN_BROWSER_LIVE_TESTS=0`; live browser launch remains an explicit later/opt-in gate. | Phase 1 Linux/CachyOS | Keep browser path/version discovery in smoke; schedule live browser proof only when explicitly required. | Closed |
42: | BLK-008 | P1 | Manifests / schemas | Target manifest schema is too narrow for the desired scraper architecture. | `configs/tallow/targets.schema.json` covers current URL/header/policy basics but lacks first-class method, body, GraphQL operation, extraction schema, browser fallback, artifact policy, retention, and legal metadata depth. Phase 2 added `schemas/tallow/target-manifest-v2.schema.json`, `configs/tallow/targets.v2.example.json`, Linux-native normalization, request-plan generation, guarded legacy TL downgrade, direct local/mock request-plan execution, zero-I/O live policy preflight, redacted artifacts, artifact manifests, sensitive-header fail-closed checks, and extraction/auth/browser unsupported-semantics fail-closed gates. Proofs include `artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof/execution_report.json` and `artifacts/phase2/request-plan-runs/live-policy-preflight-proof/execution_report.json`. | Phase 2 contract/local gates complete; Phase 3/5/9 follow-up | Continue live execution, vault auth, browser fallback, schema extraction rows, and production compliance in later dedicated phases; do not reopen Phase 2 for those production capabilities. | Phase 2 Complete / Production Deferred |
45: | BLK-011 | P1 | Browser contracts | Browser capabilities needed a contract/facade boundary instead of being split only across declarations, interpreter wiring, and `src/browser`. | Phase 3 added non-live `src/stdlib/browser.rs`, registered `browser` stdlib dispatch in `src/stdlib/mod.rs`, added Phase 3 declarations in `stdlib/browser.tl`, generated `artifacts/phase3/browser_surface_manifest.json`, and passed `tests/browser_contracts.rs`. | Phase 3 | Keep the browser facade as the status/contract boundary; live browser fallback and production execution remain later/human-gated. | Phase 3 Complete / Live Deferred |
46: | BLK-012 | P1 | CDP transport | CDP pipe transport is documented/scaffolded but intentionally not implemented. | Phase 3 standardized pipe status as `unsupported_fail_closed`: `BrowserProcess::launch` rejects `use_pipe=true` before spawning Chrome; `CdpClient::connect_pipe` returns `pipe transport not yet available`; `tests/browser_contracts.rs` and `browser::cdp::tests::test_connect_pipe_returns_error` passed. | Phase 3 | Leave `browser.use_pipe=false` and WebSocket CDP as the supported transport unless a later phase explicitly implements and tests pipe. | Phase 3 Complete / Unsupported Fail-Closed |
## docs/mega/tallow-1000x-capability-matrix.md
18: | Missing | Needed for the plan, but no implementation or doc owner was found. |
40: | Browser stdlib facade | Browser/developer experience | Implemented for Phase 3 contract metadata | `src/stdlib/browser.rs`; `src/stdlib/mod.rs`; `stdlib/browser.tl`; `tests/browser_contracts.rs`; `artifacts/phase3/browser_surface_manifest.json`; `docs/mega/phase3-browser-contracts-10agent/final-independent-qa-report.md` | Phase 3 final QA passed. The facade is non-live contract metadata only: `browser.surface_manifest`, `browser.pipe_transport_status`, and `browser.fallback_boundary` classify browser APIs and fail-closed boundaries without launching Chrome or doing network I/O. | Keep as the browser contract/status boundary; implement live fallback/runtime expansion only in later human-approved phases. | High |
41: | Browser/CDP core | Browser/CDP | Partial | `src/browser/cdp.rs`; `process.rs`; `page.rs`; `element.rs`; `tests/browser_flow_runtime_integration.rs`; `tests/browser_contracts.rs`; `artifacts/phase3/browser_pipe_fallback_boundary_report.json`; Agent 03 report; `docs/mega/phase1-blk020-fix-report.md` | WebSocket CDP core, process launch, page APIs, sessions, pool stats, extraction, and governance modules exist. Non-live browser flow tests pass; live browser proof is still opt-in and was not run. Phase 3 adds explicit pipe/fallback boundaries. | Keep mock coverage green, then add live smoke, fallback/session, and throughput benchmarks only when explicitly approved. | High |
42: | CDP pipe transport | Browser/CDP | Unsupported fail-closed | `src/browser/cdp.rs`; `src/browser/process.rs`; `tests/browser_contracts.rs`; `artifacts/phase3/browser_pipe_fallback_boundary_report.json`; `docs/browser-specs.md`; Agent 03 report | Phase 3 accepted the truthful boundary: `BrowserConfig::use_pipe=true` is rejected before spawning Chrome, `CdpClient::connect_pipe` returns `pipe transport not yet available`, and docs/artifacts mark pipe as unsupported. | Leave disabled (`browser.use_pipe=false`) unless a later phase explicitly implements platform pipe setup and tests it. | High |
44: | HTTP-first/adaptive crawling | HTTP/scraper | Partial | `src/browser/adaptive_crawler.rs`; `src/browser/turbo_crawler.rs`; `src/browser/dual_mode.rs`; Agent 03 report | `dual_mode.rs` implements HTTP-first to browser fallback concepts; `turbo_crawler.rs` explicitly says its fallback path is stealth HTTP and reports `CrawlSource::Http`, not real rendering. | Harden canonical fetch engine, separate stealth HTTP from browser rendering claims, and prove workload-class benchmarks. | High |
45: | Browser fallback policy and session reuse | Browser/scraper | Partial / live deferred | `src/browser/dual_mode.rs`; `src/browser/session.rs`; `src/browser/pool.rs`; `src/stdlib/browser.rs`; `artifacts/phase3/browser_pipe_fallback_boundary_report.json`; `docs/tallow-scraper-full-task-list.md`; Agent 03 report | Browser/session primitives exist, and Phase 3 now exposes a non-live fallback boundary manifest. Production/live browser fallback remains unproven and is explicitly not claimed. | Add reason-coded fallback, artifact fields, HAR/screenshot capture, cookie handoff, session metrics, and compliance enforcement tests only under later human-approved live gates. | High |
48: | Target manifest schema | Manifests/schemas | Implemented for Phase 2 contract/local scope | `configs/tallow/targets.schema.json`; `configs/tallow/targets.example.json`; `schemas/tallow/target-manifest-v2.schema.json`; `configs/tallow/targets.v2.example.json`; `scripts/normalize_tallow_targets.py`; `scripts/build_tallow_request_plan.py`; `scripts/run_tallow_request_plan.py`; `tests/test_phase2_request_plan_builder.py`; `tests/test_phase2_request_plan_runner.py`; `artifacts/phase2/normalized-targets/targets.example.36b7ab6a20ea.target-manifest.v2.json`; `artifacts/phase2/request-plans/targets.example.36b7ab6a20ea.request-plan.v1.json`; `artifacts/phase2/request-plans/get-only-legacy-safe.legacy-http-batch.tl`; `artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof/execution_report.json`; `artifacts/phase2/request-plan-runs/live-policy-preflight-proof/execution_report.json`; `docs/mega/phase2-completion-10agent/final-independent-qa-report.md` | Phase 2 final QA accepted contract/local-native completion: v1/string targets normalize to v2; v2 builds request plans; safe legacy TL downgrade passes; lossy downgrade fails fast; local/mock runner executes GET, POST JSON, GraphQL metadata, retry, redacted artifacts, and artifact manifests; live policy preflight validates policy with zero network I/O. Production live execution, vault auth, browser fallback execution, and Phase 9 compliance remain later phases. | Promote later-phase production runtime features without reopening Phase 2: live execution, vault auth, browser fallback, schema extraction rows, and compliance enforcement. | High |
53: | Failure replay | Operations | Partial | `scripts/replay_failed_requests.ps1`; `docs/operations/failure-replay.md`; Agent 04 report | Replay tool exists and supports dry-run, but live external replay is default unless `-DryRun` is set; no live command was run in this batch. | Keep as manual incident tool, prefer explicit execute gating/dry-run default, and integrate replay into artifact bundles/runbooks. | High |
57: | Toolchain and binary startup reliability | Toolchain blockers | Implemented | `docs/mega/tallow-1000x-blocker-register.md`; `scripts/phase1_smoke_ladder.py`; `docs/mega/phase1-linux-doctor-smoke-report.md`; `artifacts/phase1/phase1_smoke_ladder_report.json`; `artifacts/doctor/tallow_doctor_report.json` | Linux/CachyOS Phase 1 reliability is verified: locked cargo check/build/tests pass, native doctor passed `pass=12 warn=0 fail=0`, fresh-shell smoke passed `pass=17 warn=0 fail=0`, and `tallow browser path` resolved `/usr/bin/chromium`. Windows `0xC0000135`/PATH issues are deferred/non-target unless requested. | Keep as regression gate before Phase 2+ changes; do not promote live browser/performance/production claims from this alone. | High |
## docs/mega/tallow-1000x-docs-contract-map.md
34: | `schemas/tallow/target-manifest-v2.schema.json` | Contract | Phase 2 object-target manifest contract. | Contract-defined; Linux-native normalizer, request-plan artifacts, and local/mock request-plan runtime proof now exist, but live/external policy, auth, browser fallback, and production compliance remain pending. |
56: | `docs/operations/tallow-request-plan-runner.md` | Implemented helper | Documents the Linux-native local/mock request-plan runner, execution report, artifact manifest, supported GET/POST JSON/GraphQL/retry subset, and fail-closed boundaries. | Proves local/mock runtime semantics only; live/external policy, auth, browser fallback, and production compliance are still pending. |
77: | `docs/browser-specs.md` | Research / spec / drift risk | Rich description of browser CLI and subsystem behavior. | Some features, such as CDP pipe transport, appear overclaimed relative to source. |
## docs/mega/tallow-1000x-system-map.md
14: Phase 1 bootstrap implementation is scoped to Linux/CachyOS, Aamir's target environment. Existing Windows diagnostic artifacts are retained as historical/non-target evidence, but they do not block the current upgrade unless Windows support is explicitly requested later. The Phase 0/1 report-only batch found Linux compile blocker BLK-020; follow-up passes fixed it and then closed the Linux/CachyOS doctor/smoke gate. `cargo check --locked`, `cargo build --locked --bin tallow`, targeted non-live browser/compiler tests, native `tallow doctor`, canonical binary launch, `examples/hello_simple.tl` check/run, and `tallow browser path` now pass from a fresh shell. See `docs/mega/phase1-linux-doctor-smoke-report.md`.
126: - Linux cargo verification can now execute after the BLK-020 fix; targeted non-live browser/compiler tests pass, while canonical binary/runtime parity remains a later gate.
198: - Mock CDP integration tests exist and now pass for the non-live browser-flow target after the BLK-020 and CDP deadlock/infinite-loop fixes.
200: - WebSocket CDP core is implemented in source; CDP pipe transport is explicitly not implemented and `use_pipe=true` is rejected before launch.
207: - Make browser fallback explicit, reason-coded, artifact-backed, and budgeted.
262: - Expand target manifests to include method, payload, GraphQL operation, parser strategy, extraction schema, browser fallback policy, output policy, retention, legal metadata, credentials, and replay behavior.
285: - Linux cargo test/check evidence is no longer blocked by BLK-020 after the Phase 1 fix; targeted non-live browser/compiler tests now pass, while broader benchmark/live-browser claims remain gated.
293: - Benchmarks must report by workload class: static HTTP, API/GraphQL, JS/browser fallback, crawl/map, and structured extraction.
384:   -> browser fallback only when justified
397: 1. Keep BLK-020 closed: `cargo check --locked` and targeted non-live browser/compiler tests stay green.
400: 4. Keep `scripts/phase1_smoke_ladder.py` green from a fresh shell, including `tallow --version`, `tallow version`, `tallow doctor`, `tallow check examples/hello_simple.tl`, `tallow run examples/hello_simple.tl`, browser discovery, locked Cargo checks, and targeted non-live browser/compiler tests.
## docs/mega/tallow-1000x-phase-execution-log.md
61: - Integration result: shared docs now reflect Phase 0/1 report findings without promoting unverified claims. Capability statuses were downgraded or clarified where reports showed compile blockage, declaration/runtime drift, missing browser facade, unimplemented CDP pipe transport, self-host bootstrap/prototype status, and transitional scraper ops.
72: - BLK-005: Linux/CachyOS browser discovery/path proof passed with `/usr/bin/chromium`; live browser launch remains explicit/opt-in outside the default Phase 1 gate.
86: - BLK-011: P1 browser contracts split across declarations, interpreter wiring, and browser modules.
87: - BLK-012: P1 CDP pipe transport documented/scaffolded but not implemented.
120:   - `cargo test --test browser_flow_runtime_integration -- --nocapture --test-threads=1` -> 5 passed, 0 failed; live browser test self-skipped because `TALLOW_RUN_BROWSER_LIVE_TESTS` is not set.
131:   - `scripts/phase1_smoke_ladder.py`: added Linux/CachyOS smoke ladder with locked Cargo commands, canonical Tallow binary checks, targeted browser/compiler tests, default non-live browser-test environment, JSON report output, and blocker mapping.
227: - Gate result: BLK-008 has moved from contract-defined only to **partial producer migration** for Linux-native v1/string-target normalization and validation. It is not closed yet: launcher/injection/runtime execution of full object-target semantics remains pending. BLK-009, BLK-010, BLK-015, live browser, benchmarks, production readiness, and Windows support remain outside this claim.
241:   - The request plan preserves target IDs, methods, merged headers, body/graphql/auth/extraction refs, browser fallback, artifact policy, retry, tags, and compliance metadata.
245:   - `artifacts/phase2/request-plans/targets.v2.example.request-plan.v1.json` from the canonical v2 example; legacy TL refused because default browser fallback is reasoned and the targets include retry/artifact policy plus GraphQL POST/body.
280:   - The runner validates the whole plan before network I/O and exits `2` for unsupported semantics such as live/external URLs without loopback rewrite, `auth_ref`, reasoned browser fallback, screenshot/HAR capture, GraphQL mutation/query_ref, unsupported methods, unresolved-secret-looking headers, and non-JSON bodies.
291: - Gate result: BLK-008 advanced within **Partial** runtime migration. The pipeline now consumes request plans directly for a supported local/mock HTTP subset. BLK-008 is still not closed: live/external policy gates, vault-backed auth, browser fallback execution, production compliance, and broader runtime integration remain pending.
347:   - Added `src/stdlib/browser.rs` non-live browser contract/facade metadata dispatch.
351:   - Updated `src/browser/process.rs` and `src/browser/cdp.rs` so pipe transport is explicitly `unsupported_fail_closed` / `pipe transport not yet available`.
352:   - Updated `docs/browser-specs.md` and `docs/operations/troubleshooting.md` to avoid live/browser fallback overclaims.
359:   - `env -u TALLOW_RUN_BROWSER_LIVE_TESTS cargo test --test browser_flow_runtime_integration -- --nocapture` -> 5 tests passed; live browser test skipped.
364: - Gate result: Phase 3 is accepted for browser stdlib facade/contract metadata and CDP pipe/fallback fail-closed boundaries only. BLK-011 is complete for the non-live browser contract facade. BLK-012 is complete as an explicit unsupported/fail-closed boundary. This does not claim live browser launch, live external scraping, screenshots/HAR, credentialed browser sessions, production browser fallback readiness, benchmarks, production compliance, or Windows support.
## .hermes/project-memory.md
216: - Do not claim live browser, benchmark/performance, production scraper readiness, or Windows support from this checkpoint.
242: - Lossy legacy TL downgrade probes exited `2` while still writing request-plan JSON: normalized Apollo refused due per-target headers plus inherited retry/artifact policy; canonical v2 example refused due reasoned browser fallback plus POST/body/graphql/retry/artifact policy.
274: - Unsupported browser fallback/auth/HAR semantics fail closed before network I/O.
287: - BLK-008 still cannot close until live/external policy gates, vault-backed auth, browser fallback execution, and production compliance enforcement are implemented and verified.
314: - Sensitive literal headers, auth refs, browser fallback, HAR/screenshots/full capture, extraction schema refs, and unsupported semantics fail closed before network I/O.
333: - Still deferred to later phases: live external execution, vault-backed auth, browser fallback execution, screenshots/HAR capture, schema-defined extraction row production, full stdlib parity, Phase 9 production compliance enforcement, benchmarks/performance readiness, and Windows support.
339: The Phase Autopilot processed `phase3-browser-contracts` with the 10-agent report-only sweep, serial integration, required gates, and final independent QA. Phase 3 is accepted for the scoped browser contract/facade and fail-closed boundary only.
352: - Added `src/stdlib/browser.rs` as a non-live browser contract/facade metadata layer.
356: - Standardized CDP pipe status as `unsupported_fail_closed`: `BrowserProcess::launch` rejects `use_pipe=true` before spawning Chrome, and `CdpClient::connect_pipe` reports `pipe transport not yet available`.
357: - Updated browser/troubleshooting docs to avoid treating browser fallback as production-ready.
365: - `env -u TALLOW_RUN_BROWSER_LIVE_TESTS cargo test --test browser_flow_runtime_integration -- --nocapture` passed: 5 tests; live browser test skipped by default.
372: - Phase 3 closes/reclassifies BLK-011 for the non-live browser stdlib facade/contract layer.
373: - Phase 3 closes/reclassifies BLK-012 as explicitly unsupported/fail-closed pipe transport.
374: - Do not claim live browser launch, live external scraping, production browser fallback readiness, screenshots/HAR, credentialed browser sessions, stealth/anti-bot readiness, benchmarks, production compliance, or Windows support from this checkpoint.
382: - Phase 3 is accepted for browser stdlib facade/contract metadata plus CDP pipe/fallback fail-closed boundaries; use `docs/mega/phase3-browser-contracts-10agent/final-integration-report.md` and `docs/mega/phase3-browser-contracts-10agent/final-independent-qa-report.md` as the authoritative Phase 3 acceptance packet.
## docs/mega/phase3-browser-contracts-10agent/final-integration-report.md
11: - `BLK-011`: browser stdlib facade/contract is now present as a non-live metadata facade.
12: - `BLK-012`: CDP pipe transport is explicitly unsupported and fail-closed, with tests and docs reflecting that boundary.
30: - live browser launch readiness;
31: - live external website scraping/crawling;
32: - production browser fallback readiness;
63: - `src/stdlib/browser.rs` — added non-live browser contract/facade metadata functions:
70: - `src/browser/process.rs` — clarified that `use_pipe=true` fails closed before Chrome is spawned.
76: - `docs/operations/troubleshooting.md` — removed browser fallback as an automatic production remedy; routed protected targets through later live/human-approved fallback gates.
95: - `env -u TALLOW_RUN_BROWSER_LIVE_TESTS cargo test --test browser_flow_runtime_integration -- --nocapture` passed: 5 passed; live browser test skipped by default.
## docs/mega/phase3-browser-contracts-10agent/final-independent-qa-report.md
92: [tallow] warning: CDP pipe transport not yet implemented on unix; use WebSocket transport (BrowserConfig::use_pipe = false)
98: skipping live browser test; set TALLOW_RUN_BROWSER_LIVE_TESTS=1 to enable
117: print('browser_surface: schema=', manifest['schema_version'], 'phase=', manifest['phase'], 'live_ready=', manifest['claims_live_browser_ready'], 'prod_fallback=', manifest['claims_production_fallback_ready'], 'entries=', len(manifest['entries']))
137: entry_statuses= Browser.launch=implemented_non_live_contract_tested;Page.goto=implemented_mock_contract_tested;cdp.pipe=unsupported_fail_closed;request_plan.browser_fallback=unsupported_fail_closed_for_live_execution;stdlib.browser_facade=implemented_contract_metadata_only
138: pipe_boundary: status= unsupported_fail_closed rejects_before_launch= True launches_browser= False
139: fallback_boundary: status= unsupported_fail_closed_for_live_execution live_fallback_ready= False prod_claim= False
158: - `src/stdlib/browser.rs` implements a non-live browser contract/facade boundary only. It exposes:
165: - `src/browser/process.rs` fails closed when `BrowserConfig.use_pipe=true` before spawning Chrome.
166: - `src/browser/cdp.rs` returns a clear `CDP pipe transport not yet available` error for `connect_pipe`.
167: - `docs/browser-specs.md` now starts with an explicit Phase 3 verification-status boundary: current evidence is non-live/mock/fail-closed only, with live browser launch, live external scraping, production fallback, screenshots/HAR, and benchmark/performance claims human-gated or later phase.
168: - `docs/operations/troubleshooting.md` qualifies browser fallback guidance with the Phase 3+ gate and says not to auto-enable live browser fallback in production from the troubleshooting playbook alone.
174: This QA pass did **not** run a live browser launch.  
175: This QA pass did **not** run live external website scraping/crawling.  
181: skipping live browser test; set TALLOW_RUN_BROWSER_LIVE_TESTS=1 to enable
184: Phase 3 evidence supports only the tested contract/facade and fail-closed boundary. It does **not** prove live browser readiness, production browser fallback readiness, credentialed sessions, screenshot/HAR capture, CAPTCHA solving, or external scraping readiness.
190: - `docs/operations/troubleshooting.md` still contains generic wording to “enable browser fallback when JS challenge is required,” but nearby guidance explicitly routes such cases through the Phase 3+ browser-fallback gate and forbids auto-enabling live production fallback from the troubleshooting playbook alone. I do not consider this a scoped blocker.
194: **PASS** — Phase 3 browser contracts are acceptable within the scoped boundary: explicit browser capability metadata, stdlib facade routing, TL declarations, artifact integrity, and fail-closed pipe/fallback contracts are verified. No live browser or production fallback readiness is claimed or required.
```

### 3. Phase 3 artifact semantic summary

Command:

```bash
python3 - <<'PY'
import json, pathlib
repo=pathlib.Path('/mnt/Personal/Nixe')
for rel in [
    'artifacts/phase3/browser_surface_manifest.json',
    'artifacts/phase3/browser_pipe_fallback_boundary_report.json',
    'artifacts/phase3/browser_contract_validation_report.json',
    'artifacts/phase3/stdlib_surface_manifest.json',
    'artifacts/phase3/artifact_manifest.json',
]:
    p=repo/rel
    data=json.loads(p.read_text())
    print(f'## {rel}')
    print('schema_version=', data.get('schema_version'))
    if 'phase' in data: print('phase=', data.get('phase'))
    if rel.endswith('browser_surface_manifest.json'):
        print('completion_boundary=', data.get('completion_boundary'))
        print('claims_live_browser_ready=', data.get('claims_live_browser_ready'))
        print('claims_production_fallback_ready=', data.get('claims_production_fallback_ready'))
        print('entry_statuses=', ';'.join(f"{e['name']}={e['status']}" for e in data['entries']))
    if rel.endswith('browser_pipe_fallback_boundary_report.json'):
        print('pipe_status=', data['pipe_transport']['status'])
        print('pipe_rejects_before_launch=', data['pipe_transport']['rejects_before_launch'])
        print('pipe_launches_browser=', data['pipe_transport']['launches_browser'])
        print('fallback_status=', data['fallback_boundary']['status'])
        print('live_fallback_ready=', data['fallback_boundary']['http_to_live_browser_fallback_ready'])
        print('prod_fallback_claim=', data['fallback_boundary']['claims_production_fallback_ready'])
        print('non_claims=', '|'.join(data['non_claims']))
    if rel.endswith('browser_contract_validation_report.json'):
        print('passed=', data.get('passed'))
        print('checks=', ';'.join(f"{c['id']}={c['status']}" for c in data.get('checks', [])))
    if rel.endswith('stdlib_surface_manifest.json'):
        b=[m for m in data.get('modules', []) if m.get('name')=='browser'][0]
        print('summary=', data.get('summary'))
        print('browser_status=', b.get('status'), 'declared_function_count=', b.get('declared_function_count'), 'rust_module=', b.get('rust_module'))
    if rel.endswith('artifact_manifest.json'):
        print('item_count=', len(data.get('items', [])))
        print('items=', ';'.join(item['path'] for item in data.get('items', [])))
PY
```

Output:

```text
## artifacts/phase3/browser_surface_manifest.json
schema_version= tallow.browser_surface_manifest.v1
phase= phase3-browser-contracts
completion_boundary= contract_and_fail_closed_boundaries_only
claims_live_browser_ready= False
claims_production_fallback_ready= False
entry_statuses= Browser.launch=implemented_non_live_contract_tested;Page.goto=implemented_mock_contract_tested;cdp.pipe=unsupported_fail_closed;request_plan.browser_fallback=unsupported_fail_closed_for_live_execution;stdlib.browser_facade=implemented_contract_metadata_only
## artifacts/phase3/browser_pipe_fallback_boundary_report.json
schema_version= tallow.browser_pipe_fallback_boundary_report.v1
phase= phase3-browser-contracts
pipe_status= unsupported_fail_closed
pipe_rejects_before_launch= True
pipe_launches_browser= False
fallback_status= unsupported_fail_closed_for_live_execution
live_fallback_ready= False
prod_fallback_claim= False
non_claims= No live browser launch was run as part of Phase 3 acceptance.|No live external website scraping/crawling was run.|No credentialed session, screenshot, HAR, CAPTCHA solver, or production fallback readiness is claimed.
## artifacts/phase3/browser_contract_validation_report.json
schema_version= tallow.browser_contract_validation_report.v1
phase= phase3-browser-contracts
passed= True
checks= browser-stdlib-facade-file=pass;browser-stdlib-router=pass;browser-tl-contract-declarations=pass;cdp-pipe-fail-closed=pass;fallback-nonclaim=pass;docs-overclaim-boundary=pass
## artifacts/phase3/stdlib_surface_manifest.json
schema_version= tallow.stdlib_surface_manifest.v1
summary= {'aligned': 20, 'declared_files': 33, 'doc_pages': 33, 'modules': 43, 'open_gaps': 13, 'rust_modules': 30, 'test_files': 6}
browser_status= aligned declared_function_count= 164 rust_module= True
## artifacts/phase3/artifact_manifest.json
schema_version= tallow.phase3_artifact_manifest.v1
phase= phase3-browser-contracts
item_count= 5
items= artifacts/phase3/browser_surface_manifest.json;artifacts/phase3/browser_contract_validation_report.json;artifacts/phase3/browser_pipe_fallback_boundary_report.json;artifacts/phase3/stdlib_surface_manifest.json;artifacts/phase3/contract_validation_report.json
```

### 4. Relevant `docs/operations/**` browser/fallback scan

Command:

```bash
python3 - <<'PY'
from pathlib import Path
patterns = ['browser fallback','Browser fallback','live browser','production fallback','TALLOW_RUN_BROWSER_LIVE_TESTS','tallow browser path','screenshot','HAR','auth_ref','Phase 3+ browser-fallback gate','use_pipe','CDP pipe']
for path in sorted(Path('docs/operations').glob('*.md')):
    hits=[]
    for i,line in enumerate(path.read_text(encoding='utf-8', errors='replace').splitlines(),1):
        if any(p in line for p in patterns):
            hits.append((i,line))
    if hits:
        print(f'## {path}')
        for i,line in hits[:40]:
            print(f'{i}: {line}')
        if len(hits)>40:
            print(f'... {len(hits)-40} more hits omitted')
PY
```

Output:

```text
## docs/operations/phase1-smoke-ladder.md
58: - `target/debug/tallow browser path`
62: The default ladder is non-live. It explicitly sets `TALLOW_RUN_BROWSER_LIVE_TESTS=0` for targeted browser cargo tests, even if the caller's shell exported the live-test flag. Browser launch proof is a separate explicit gate; this ladder verifies resolver/path behavior only.
## docs/operations/release-bootstrap-checklist.md
10: - [ ] Tallow can report its selected browser path with `./target/debug/tallow browser path`.
12: - [ ] Targeted non-live browser/compiler tests pass through the smoke ladder.
28: ./target/debug/tallow browser path
52: - `tallow browser path` output, plus browser version/path reported by the doctor.
## docs/operations/tallow-doctor.md
38:   - `tallow browser path`
48: - `BLK-005`: browser resolver or `tallow browser path` fails.
## docs/operations/tallow-request-plan-builder.md
29: - `body`, `graphql`, `auth_ref`, `extraction_schema_ref` when present;
84: - non-`never` browser fallback defaults.
120: - browser fallback execution with screenshot/HAR artifacts;
## docs/operations/tallow-request-plan-runner.md
7: This runner advances BLK-008 from producer-only request-plan generation toward runtime consumption, but it remains a bounded local/mock proof. It does not claim live external scraping, browser fallback execution, vault-backed auth, production compliance gates, benchmark readiness, or Windows/PowerShell support.
19: - Artifact policy for redacted response body capture when `capture_body` is `redacted` and `screenshots`/`har` are `never`; sensitive JSON keys such as `query`, tokens, cookies, passwords, and secrets are hash-redacted in captured response snippets.
34: - `auth_ref`;
36: - screenshot or HAR artifact capture;
135: - vault-backed `auth_ref` resolution and redaction proof;
136: - browser fallback execution and screenshot/HAR capture;
## docs/operations/tallow-runtime-bootstrap.md
100: ./target/debug/tallow browser path
110: Managed browser installs live under Tallow's data directory at `data_dir/tallow/browsers`, not always under `~/.tallow/browsers`. `tallow browser path` may differ from the runtime launch resolver because the launch path can also consider Playwright/Patchright caches and config layering.
138: ./target/debug/tallow browser path
## docs/operations/tallow-target-normalization.md
7: It is intentionally a producer/contract adapter. By itself, it does not launch browsers, execute requests, or prove runtime support for POST bodies, GraphQL metadata, browser fallback, artifacts, or compliance enforcement. Later slices add request-plan generation and local/mock request-plan execution; see `docs/operations/tallow-request-plan-builder.md` and `docs/operations/tallow-request-plan-runner.md`.
66: The normalizer preserves target/object fields that already fit the v2 contract, including `headers`, `body`, `graphql`, `auth_ref`, `extraction_schema_ref`, `browser_fallback`, `artifact_policy`, `compliance`, `retry`, and `tags`.
104: - browser fallback execution;
## docs/operations/troubleshooting.md
23: | `403 Forbidden` | Bot protection/WAF block, missing browser-like headers, or region/IP restrictions. | Use proper header/profile parity, valid session state, and proxy strategy. Browser fallback is not a default production remedy until a later live/human-approved fallback gate proves it for the target. |
26: | Read/connect timeouts | Aggressive timeout values, saturated network, overloaded target, or blocked challenge flow. | Separate connect/read timeouts, raise limits moderately, add retry with jitter, and enable browser fallback when JS challenge is required. |
49: 3. If target is protected, capture the evidence and route it through the Phase 3+ browser-fallback gate. Do not auto-enable live browser fallback in production from this troubleshooting playbook alone.
```

### 5. Phase report directory inventory

Command:

```bash
python3 - <<'PY'
from pathlib import Path
phase=Path('/mnt/Personal/Nixe/docs/mega/phase3-browser-contracts-10agent')
print('phase_report_dir_exists=', phase.exists())
for p in sorted(phase.iterdir(), key=lambda p: p.name):
    if p.is_file():
        lines=p.read_text(encoding='utf-8', errors='replace').splitlines()
        first=lines[0] if lines else ''
        print(f'{p.name}: bytes={p.stat().st_size} lines={len(lines)} first={first[:90]}')
PY
```

Output:

```text
phase_report_dir_exists= True
README.md: bytes=4620 lines=85 first=# Phase 3 Browser Contracts Autopilot Workspace
agent-01-current-state.md: bytes=12370 lines=176 first=# Agent 01 — Current-state and blocker audit for Phase 3 browser contracts
agent-02-contract-surface.md: bytes=25962 lines=404 first=# Agent 02 - Contract/schema/API surface audit for Phase 3 browser contracts
agent-03-runtime-implementation.md: bytes=21628 lines=454 first=# Agent 03 Runtime Implementation Audit — Phase 3 Browser Contracts
agent-04-test-plan.md: bytes=13436 lines=243 first=# Agent 04 — Phase 3 TDD Test Plan and Regression Design
agent-05-compliance-security.md: bytes=17926 lines=382 first=# Agent 05 — Compliance / Security / Privacy Audit
agent-06-docs-status.md: bytes=24923 lines=361 first=# Agent 06 — Docs/status consistency audit for Phase 3 browser contracts
agent-07-artifacts-observability.md: bytes=22186 lines=475 first=# Agent 07 - Phase 3 artifacts / observability / reporting audit
agent-08-integration-design.md: bytes=20024 lines=364 first=# Agent 08 — Integration design for smallest Phase 3 closure slice
agent-09-validation-matrix.md: bytes=14767 lines=181 first=# Agent 09 — Validation Matrix for Phase 3 Browser Contracts
final-independent-qa-report.md: bytes=11421 lines=194 first=# Phase 3 Browser Contracts — Final Independent QA Report
final-integration-report.md: bytes=5527 lines=116 first=# Phase 3 Final Integration Report — Browser Contracts, Stdlib Facade, and Fallback Bounda
preflight-git-status.txt: bytes=58704 lines=1415 first= M .claude/commands/baseline-ui.md
```

Note: this inventory was captured before rewriting this report; `agent-06-docs-status.md` byte/line counts are expected to differ after this final write.

## Issues encountered

- The repository was already heavily dirty/untracked. I did not normalize, stage, revert, or edit unrelated work.
- No live verification was run by design; this was a docs/status consistency audit only.
- Two stale wording items remain for a later shared-doc update after acceptance: `docs/operations/troubleshooting.md:26` and `docs/mega/tallow-1000x-docs-contract-map.md:77`.
