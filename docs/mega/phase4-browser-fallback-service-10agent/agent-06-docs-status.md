# Agent 06 — Docs/status consistency audit for Phase 4 browser fallback service

## Scope and boundary

- Repo/workdir inspected: `/mnt/Personal/Nixe`.
- Phase audited: `phase4-browser-fallback-service` — Browser fallback service, reason-coded routing, and budgets.
- Report-only constraint honored: no shared source/docs/status files were edited. This report is the only file written by this pass.
- Forbidden work avoided: no live browser launch, no live external scraping/crawling, no HAR/screenshot/DOM capture, no secrets, no deploy/destructive/paid/Windows work.
- Current state observed: Phase 4 has started with `docs/mega/phase4-browser-fallback-service-10agent/README.md`, but `artifacts/phase4/` does not exist yet and no final Phase 4 acceptance/status packet exists yet.

## Summary verdict

The current shared docs are safe **before Phase 4 implementation**: they generally avoid production/live browser fallback readiness claims and keep browser fallback human-gated. The main consistency risk after implementation will be the opposite problem: leaving Phase 3/Phase 5-era wording in place, making the new Phase 4 local/non-live fallback service invisible or making it sound like the only next step is live fallback.

After implementation and final QA, update shared status docs to say Phase 4 proves only a **local/non-live browser fallback planner/service boundary** with reason-coded routing, budgets, artifact policy hooks, and fail-closed live behavior. Preserve explicit non-claims for live browser launch, live external scraping, HAR/screenshot/DOM capture against live targets, credential/session handoff, vault-backed auth, production compliance, benchmarks, deploys, and Windows.

## Current overclaim/staleness findings

### 1. `docs/browser-specs.md`

Current line of interest:

- `docs/browser-specs.md:3` is a strong Phase 3 non-claim notice and is still safe, but it will be stale after Phase 4: it mentions only Phase 3 WebSocket/non-live facade/fail-closed boundaries and does not mention a Phase 4 local/non-live fallback planner/service if one is accepted.

Residual overclaim risk remains in lower sections if quoted without the preamble. Examples seen during inspection include broad capability language such as real Chrome/authentic TLS, stealth by default, legal compliance/audit-ready, cross-platform, HAR/recording/auth/CAPTCHA/distributed/scheduler sections, and `Production axe-core v4.10.2`. These should remain guarded by a prominent status preamble or per-feature status labels.

Suggested post-Phase-4 wording for the top notice:

> **Phase 4 verification status (Linux/CachyOS, YYYY-MM-DD):** This document is a capability map, not a production readiness claim. Accepted evidence now covers Phase 3 browser contract/facade metadata and CDP pipe/fallback fail-closed boundaries plus Phase 4 local/non-live browser fallback planner/service behavior: reason-coded routing decisions, explicit budgets, artifact policy hooks, and fail-closed live behavior. It does not prove live browser launch, live external scraping/crawling, HAR/screenshot/DOM capture against live targets, credentialed sessions/cookie handoff, vault-backed auth, production fallback readiness, benchmark/performance readiness, production compliance, deploy readiness, or Windows support.

### 2. `docs/mega/tallow-1000x-system-map.md`

Current stale lines after Phase 4 acceptance would include:

- `:62` says browser capability has only a Phase 3 non-live facade and production/live fallback remains unproven.
- `:207` says `src/stdlib/browser.rs` provides non-live browser contract metadata and production/live fallback readiness is not claimed.
- `:214` says to make browser fallback reason-coded/artifact-backed/budgeted in a **later live/human-approved phase**.

Line `:214` is the key wording trap. Phase 4 is not a live/human-approved fallback phase; it is local/non-live. After implementation, change this concept to: Phase 4 has a local/non-live fallback planner/service proof, while live browser launch/live external fallback execution remain later/human-approved.

Suggested replacement concept:

> Browser fallback now has a Phase 4 local/non-live planner/service proof for reason-coded decisions, budgets, artifact policy hooks, and fail-closed live behavior. Live browser launch, live external scraping, HAR/screenshot/DOM capture, credential/session handoff, production fallback readiness, and benchmarks remain unproven and human-gated.

### 3. `docs/mega/tallow-1000x-capability-matrix.md`

Rows to update after Phase 4:

- Row `Browser fallback policy and session reuse` currently says `Partial / live deferred` and evidence is Phase 3-era. After Phase 4, this should become something like `Implemented for Phase 4 local/non-live planner/service; live/session deferred`, with evidence paths to Phase 4 tests/artifacts/reports.
- Row `Target manifest schema` currently says production live execution, vault auth, browser fallback execution, and Phase 9 compliance remain later phases. If Phase 4 wires request-plan/manifest fallback semantics into a local/non-live planner, update this row to distinguish **local/non-live fallback planning accepted** from **live execution still deferred**.
- Row `Compliance/privacy run gates` should be updated only if Phase 4 adds local/no-secret policy hooks; keep Phase 9 production compliance explicitly open.

Avoid changing any row to plain `Implemented` unless the description includes `local/non-live only` and `production/live deferred`.

Suggested row status for browser fallback:

> `Implemented for Phase 4 local/non-live planner/service; live/session deferred` — Phase 4 proves reason-coded fallback decisions, explicit budgets, artifact policy hooks, and fail-closed live behavior using local/non-live tests/artifacts. It does not launch a live browser, scrape external sites, capture HAR/screenshots/DOM from live targets, hand off real cookies/sessions, or prove production fallback readiness.

### 4. `docs/mega/tallow-1000x-blocker-register.md`

After Phase 4 implementation/final QA, add a Phase 4 status section and adjust these blocker rows without over-closing production/live work:

- `BLK-008`: update from Phase 2/3/5 follow-up language to include Phase 4 local/non-live browser fallback semantics if proven. Suggested status: `Phase 4 Local/Non-Live Fallback Complete / Production Deferred`.
- `BLK-011`: keep Phase 3 browser facade as the source of truth, but note Phase 4 uses/extends that boundary for local/non-live fallback planning. Do not claim live browser execution.
- `BLK-012`: keep `Unsupported Fail-Closed` unless Phase 4 explicitly implements and tests pipe transport. Based on the phase objective, it should remain fail-closed.
- `BLK-015`: if Phase 4 adds local/no-secret policy hooks, mention them, but keep Phase 9 production compliance open.

Suggested Phase 4 status paragraph:

> Phase 4 browser fallback service is accepted for the scoped local/non-live planner/service boundary only. Acceptance packet: `docs/mega/phase4-browser-fallback-service-10agent/final-integration-report.md` and `docs/mega/phase4-browser-fallback-service-10agent/final-independent-qa-report.md`. The accepted slice proves reason-coded fallback routing, explicit budgets, artifact policy hooks, and fail-closed live behavior without live browser launch or external scraping. Production/live fallback, HAR/screenshot/DOM capture against live targets, credential/session handoff, vault-backed auth, production compliance, benchmarks, deploys, and Windows support remain later/human-gated work.

### 5. `docs/mega/tallow-1000x-phase-execution-log.md`

Append a new Phase 4 section after final QA. Also update the current `Next integration steps` note that says the newly backfilled `phase4-browser-fallback-service` is pending.

Suggested gate result:

> Gate result: Phase 4 is accepted for local/non-live browser fallback planner/service behavior only: reason-coded routing, explicit budgets, artifact policy hooks, and fail-closed live behavior. This advances BLK-008/BLK-011/BLK-015 only within the local/non-live boundary and leaves BLK-012 as unsupported/fail-closed unless separately implemented. This does not claim live browser launch, live external scraping, HAR/screenshot/DOM capture against live targets, credential/session handoff, vault-backed auth, production browser fallback readiness, production compliance, benchmarks, deploys, or Windows support.

### 6. `docs/mega/phase-autopilot-runbook.md`

Current lines:

- `:179` says Phase 4 is `pending/backfilled`.
- `:181-183` correctly define the local/non-live goal and non-claims.

After implementation, change only the status to accepted and point to Phase 4 final reports. Preserve lines `:181-183` boundary language.

Suggested status wording:

> Status: accepted on YYYY-MM-DD for local/non-live browser fallback planner/service behavior only. Acceptance packet: `docs/mega/phase4-browser-fallback-service-10agent/final-integration-report.md` and `docs/mega/phase4-browser-fallback-service-10agent/final-independent-qa-report.md`.

### 7. `.hermes/project-memory.md`

Add a Phase 4 checkpoint and update `Current handoff` after implementation. The current handoff says the next pending phase is `phase4-browser-fallback-service`, which will become stale immediately after acceptance.

Suggested checkpoint boundary:

> Phase 4 is accepted for a local/non-live browser fallback planner/service boundary: reason-coded routing decisions, explicit budgets, artifact policy hooks, and fail-closed live behavior. It does not claim live browser launch, live external scraping, HAR/screenshot/DOM capture against live targets, real credential/session handoff, vault-backed auth, production compliance, benchmarks, deploys, or Windows support.

### 8. `docs/mega/tallow-1000x-docs-contract-map.md`

Current stale/soon-stale points:

- `:34` says target manifest v2 has browser fallback pending; after Phase 4, qualify that local/non-live fallback planning is accepted if proven, while live execution stays pending.
- `:57` says request-plan runner proves local/mock runtime only and browser fallback is still pending; if Phase 4 adds a separate service/planner rather than runner execution, say so explicitly instead of implying the existing runner now executes browser fallback.
- `:78` says `docs/browser-specs.md` overclaims CDP pipe transport. That is already stale from Phase 3: pipe is now documented as unsupported/fail-closed. Replace the caution with the broader, still-true risk: lower feature-count/feature-matrix sections can overclaim if read without the status preamble.

Suggested `docs/browser-specs.md` caution:

> Has a Phase 3/4 non-claim preamble; still drift-risk because lower feature sections are capability/spec language and need per-feature status labels before being treated as implemented production behavior.

### 9. Operations docs that may need scoped wording updates

These are not all in the current Phase 4 allowed edit scope unless the orchestrator explicitly permits them, but they are relevant consistency touchpoints:

- `docs/operations/troubleshooting.md:49` currently says `Phase 3+ browser-fallback gate`. After Phase 4, prefer `Phase 4 local/non-live fallback planner/service gate for triage; live fallback remains separately human-approved`.
- `docs/operations/tallow-request-plan-builder.md:120` and `docs/operations/tallow-request-plan-runner.md:137` say browser fallback execution/HAR screenshot capture remain pending. If Phase 4 proves only planning/service decisions, keep these execution/HAR lines pending but add a cross-reference to the Phase 4 local/non-live fallback planner/service proof.

## Non-claims to preserve after Phase 4

Do **not** claim any of the following from Phase 4 unless a later explicitly approved phase proves them:

- live browser launch readiness;
- live external website scraping/crawling;
- HAR/screenshot/DOM capture against live targets;
- production browser fallback readiness;
- credentialed browser sessions, cookie handoff, real secrets, or vault-backed auth;
- CAPTCHA solving/stealth/anti-bot production readiness;
- production legal/compliance enforcement or policy decisions;
- benchmark/performance readiness;
- deploy/package publication/remote service readiness;
- Windows support.

## Commands and exact outputs

### 1. Scoped git status

Command:

```bash
pwd && git status --short -- docs/browser-specs.md docs/operations/troubleshooting.md docs/operations/tallow-request-plan-builder.md docs/operations/tallow-request-plan-runner.md docs/mega/tallow-1000x-blocker-register.md docs/mega/tallow-1000x-capability-matrix.md docs/mega/tallow-1000x-docs-contract-map.md docs/mega/tallow-1000x-phase-execution-log.md docs/mega/tallow-1000x-system-map.md docs/mega/phase-autopilot-runbook.md docs/mega/phase4-browser-fallback-service-10agent .hermes/project-memory.md artifacts/phase4
```

Output:

```text
/mnt/Personal/Nixe
 M docs/browser-specs.md
?? .hermes/project-memory.md
?? docs/mega/phase-autopilot-runbook.md
?? docs/mega/phase4-browser-fallback-service-10agent/
?? docs/mega/tallow-1000x-blocker-register.md
?? docs/mega/tallow-1000x-capability-matrix.md
?? docs/mega/tallow-1000x-docs-contract-map.md
?? docs/mega/tallow-1000x-phase-execution-log.md
?? docs/mega/tallow-1000x-system-map.md
?? docs/operations/tallow-request-plan-builder.md
?? docs/operations/tallow-request-plan-runner.md
?? docs/operations/troubleshooting.md
```

### 2. Phase 4 artifact/report presence check

Command:

```bash
python3 - <<'PY'
from pathlib import Path
for p in [Path('artifacts/phase4'), Path('docs/mega/phase4-browser-fallback-service-10agent')]:
    print(f'## {p}')
    if not p.exists():
        print('(missing)')
        continue
    for child in sorted(p.rglob('*')):
        if child.is_file():
            print(child)
PY
```

Output:

```text
## artifacts/phase4
(missing)
## docs/mega/phase4-browser-fallback-service-10agent
docs/mega/phase4-browser-fallback-service-10agent/README.md
docs/mega/phase4-browser-fallback-service-10agent/preflight-git-status-short.txt
```

### 3. Docs/status claim scan

Command:

```bash
python3 - <<'PY'
from pathlib import Path
paths = [
    Path('docs/browser-specs.md'),
    Path('docs/operations/troubleshooting.md'),
    Path('docs/operations/tallow-request-plan-builder.md'),
    Path('docs/operations/tallow-request-plan-runner.md'),
    Path('docs/mega/tallow-1000x-blocker-register.md'),
    Path('docs/mega/tallow-1000x-capability-matrix.md'),
    Path('docs/mega/tallow-1000x-docs-contract-map.md'),
    Path('docs/mega/tallow-1000x-system-map.md'),
    Path('docs/mega/tallow-1000x-phase-execution-log.md'),
    Path('docs/mega/phase-autopilot-runbook.md'),
    Path('.hermes/project-memory.md'),
]
patterns = ['Phase 4', 'phase4-browser-fallback-service', 'Phase 3+', 'browser fallback', 'production browser fallback', 'live browser', 'live external scraping', 'reason-coded', 'budget', 'BLK-008', 'BLK-011', 'BLK-012', 'BLK-015', 'unsupported_fail_closed', 'human-gated']
for path in paths:
    if not path.exists():
        print(f'## {path} (missing)')
        continue
    hits=[]
    for i,line in enumerate(path.read_text(errors='replace').splitlines(),1):
        if any(p.lower() in line.lower() for p in patterns):
            hits.append((i,line))
    print(f'## {path} hits={len(hits)}')
    for i,line in hits[:20]:
        print(f'{i}: {line}')
    if len(hits)>20:
        print(f'... {len(hits)-20} more hits omitted')
PY
```

Output:

```text
## docs/browser-specs.md hits=1
3: > **Phase 3 verification status (Linux/CachyOS, 2026-06-12):** This document is a capability map, not a production readiness claim. Current accepted evidence is limited to WebSocket CDP contracts, non-live/mock browser-flow tests, a non-live stdlib browser facade manifest, and fail-closed CDP pipe/fallback boundaries. Live browser launch, live external scraping, credentialed sessions, screenshots/HAR capture, production browser fallback, and benchmark/performance claims remain human-gated or later-phase work unless separately approved and proven.
## docs/operations/troubleshooting.md hits=4
23: | `403 Forbidden` | Bot protection/WAF block, missing browser-like headers, or region/IP restrictions. | Use proper header/profile parity, valid session state, and proxy strategy. Browser fallback is not a default production remedy until a later live/human-approved fallback gate proves it for the target. |
25: | Frequent `429 Too Many Requests` | Per-host concurrency is too high; no throttling/backoff; bursty retries. | Add adaptive rate limiting, exponential backoff with jitter, per-host caps, and retry budgets. |
49: 3. If target is protected, capture the evidence and route it through the Phase 3+ browser-fallback gate. Do not auto-enable live browser fallback in production from this troubleshooting playbook alone.
70: 4. Track timeout and `429` rates per host; auto-reduce concurrency when error budgets are exceeded.
## docs/operations/tallow-request-plan-builder.md hits=5
3: Status: Phase 2 BLK-008 Linux/CachyOS launcher/injection adapter slice.
84: - non-`never` browser fallback defaults.
103: This moves BLK-008 further through producer migration:
116: Still pending before BLK-008 can close:
120: - browser fallback execution with screenshot/HAR artifacts;
## docs/operations/tallow-request-plan-runner.md hits=4
3: Status: Phase 2 BLK-008 Linux/CachyOS local/mock runtime slice.
7: This runner advances BLK-008 from producer-only request-plan generation toward runtime consumption, but it remains a bounded local/mock proof. It does not claim live external scraping, browser fallback execution, vault-backed auth, production compliance gates, benchmark readiness, or Windows/PowerShell support.
133: Still pending before BLK-008 can close:
137: - browser fallback execution and screenshot/HAR capture;
## docs/mega/tallow-1000x-blocker-register.md hits=10
16: Phase 2 contract consolidation is complete for Linux/CachyOS contract/local-native gates. Report-only reconnaissance lives under `docs/mega/phase2-contract-reports/`, producer/runtime sweeps under `docs/mega/phase2-producer-migration-10agent/`, `docs/mega/phase2-request-plan-runtime-10agent/`, and final completion sweep under `docs/mega/phase2-completion-10agent/`. Current Phase 2 accepted state: contract-defined, producer-migrated for target normalization/request-plan generation, local/mock runtime-verified for supported GET/POST JSON GraphQL/retry/redacted artifacts, zero-I/O live policy preflight verified, extraction/auth/browser unsupported semantics fail closed before network I/O, and stdlib drift is manifest-gated by `artifacts/phase2/stdlib_surface_manifest.json`. Production-live scraping, vault auth, browser fallback, schema-defined extraction rows, full stdlib parity, and Phase 9 compliance remain later-phase work.
20: Phase 3 browser contracts are accepted for the scoped contract/facade and fail-closed boundary. Acceptance packet: `docs/mega/phase3-browser-contracts-10agent/final-integration-report.md` and `docs/mega/phase3-browser-contracts-10agent/final-independent-qa-report.md`. The accepted slice adds a non-live `src/stdlib/browser.rs` metadata facade, TL contract declarations, browser contract tests, a Phase 3 browser surface manifest, and explicit CDP pipe/fallback non-claims. CDP pipe transport is not implemented; it is deliberately `unsupported_fail_closed`. Live browser launch, live external scraping, screenshots/HAR, credentialed sessions, production browser fallback readiness, and benchmark/performance claims remain later/human-gated work.
24: Phase 5 extraction rows are accepted for the scoped local/mock schema-defined row path. Acceptance packet: `docs/mega/phase5-extraction-rows-10agent/final-integration-report.md` and `docs/mega/phase5-extraction-rows-10agent/final-independent-qa-report.md`. The accepted slice adds `schemas/tallow/extraction-row.schema.json`, `schemas/tallow/extraction-row-validation-report.schema.json`, Linux-native `scripts/validate_extraction_rows.py`, contract-validator/index integration, a local/mock `SmartExtractor::extract_product_listing_row_from_html` adapter, tests, and hash-checked artifacts under `artifacts/phase5/extraction_rows/`. Production/live extraction, external production datasets, browser fallback/live DOM extraction, vault-backed auth, screenshots/HAR, production compliance, benchmarks, and Windows support remain later/human-gated work.
43: | BLK-005 | P1 | Browser runtime | Linux/CachyOS browser discovery/path proof needed verification. | Fresh-shell smoke and doctor reports passed `tallow browser path` with `/usr/bin/chromium`; doctor browser version probe returned `Chromium 149.0.7827.53 Arch Linux`. Default smoke ladder forces `TALLOW_RUN_BROWSER_LIVE_TESTS=0`; live browser launch remains an explicit later/opt-in gate. | Phase 1 Linux/CachyOS | Keep browser path/version discovery in smoke; schedule live browser proof only when explicitly required. | Closed |
45: | BLK-007 | P1 | Architecture / scheduling | Fixed parallel launch presets are not a production scheduler for large mixed target sets. | Current launcher stack exists, but task/docs indicate queue/adaptive concurrency is still needed; `scripts/queue_dispatcher.ps1` exists but is not the canonical production runner. | Phase 6 | Promote queue dispatcher into adaptive per-domain scheduler with durable workers, DLQ, budgets, and resume semantics. | Open |
46: | BLK-008 | P1 | Manifests / schemas | Target manifest schema is too narrow for the desired scraper architecture. | `configs/tallow/targets.schema.json` covers current URL/header/policy basics but lacks first-class method, body, GraphQL operation, extraction schema, browser fallback, artifact policy, retention, and legal metadata depth. Phase 2 added `schemas/tallow/target-manifest-v2.schema.json`, `configs/tallow/targets.v2.example.json`, Linux-native normalization, request-plan generation, guarded legacy TL downgrade, direct local/mock request-plan execution, zero-I/O live policy preflight, redacted artifacts, artifact manifests, sensitive-header fail-closed checks, and extraction/auth/browser unsupported-semantics fail-closed gates. Proofs include `artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof/execution_report.json` and `artifacts/phase2/request-plan-runs/live-policy-preflight-proof/execution_report.json`. | Phase 2 contract/local gates complete; Phase 3/5/9 follow-up | Continue live execution, vault auth, browser fallback, schema extraction rows, and production compliance in later dedicated phases; do not reopen Phase 2 for those production capabilities. | Phase 2 Complete / Production Deferred |
47: | BLK-009 | P1 | Extraction | Schema-first extraction and extraction-contract validation are not yet a production contract. | Phase 5 added `schemas/tallow/extraction-row.schema.json`, `schemas/tallow/extraction-row-validation-report.schema.json`, `scripts/validate_extraction_rows.py`, contract-index/validator integration, local/mock `SmartExtractor::extract_product_listing_row_from_html`, Python/Rust tests, and artifacts under `artifacts/phase5/extraction_rows/`. Evidence: normal validation passed with `rows=2 valid=1 quarantined=1`; `--fail-on-invalid` returned expected exit 1 with `required_field_null=1` and `row_confidence_below_min=1`; artifact manifest hashes matched final bytes; final independent QA PASS. This is local/mock only. | Phase 5 local/mock gate complete; production/live deferred | Continue production/live extractor wiring, external dataset governance, browser fallback/live DOM extraction, vault/auth, and production compliance in later human-gated phases. | Phase 5 Local/Mock Complete / Production Deferred |
49: | BLK-011 | P1 | Browser contracts | Browser capabilities needed a contract/facade boundary instead of being split only across declarations, interpreter wiring, and `src/browser`. | Phase 3 added non-live `src/stdlib/browser.rs`, registered `browser` stdlib dispatch in `src/stdlib/mod.rs`, added Phase 3 declarations in `stdlib/browser.tl`, generated `artifacts/phase3/browser_surface_manifest.json`, and passed `tests/browser_contracts.rs`. | Phase 3 | Keep the browser facade as the status/contract boundary; live browser fallback and production execution remain later/human-gated. | Phase 3 Complete / Live Deferred |
50: | BLK-012 | P1 | CDP transport | CDP pipe transport is documented/scaffolded but intentionally not implemented. | Phase 3 standardized pipe status as `unsupported_fail_closed`: `BrowserProcess::launch` rejects `use_pipe=true` before spawning Chrome; `CdpClient::connect_pipe` returns `pipe transport not yet available`; `tests/browser_contracts.rs` and `browser::cdp::tests::test_connect_pipe_returns_error` passed. | Phase 3 | Leave `browser.use_pipe=false` and WebSocket CDP as the supported transport unless a later phase explicitly implements and tests pipe. | Phase 3 Complete / Unsupported Fail-Closed |
53: | BLK-015 | P1 | Compliance | Production scraper runs do not yet have enforced legal metadata, credential vault, redaction, retention, and compliance report gates. | Phase 2 contracts define compliance/redaction/retention/replay concepts. The request-plan runner now emits `tallow.artifact_manifest.v1`, hash-verifies final artifacts, redacts plan/response artifacts, blocks literal sensitive headers, refuses unsupported auth/browser/HAR/screenshot/extraction semantics before network I/O, and has zero-I/O live policy preflight proof. This is not production Phase 9 compliance enforcement. | Phase 9 | Add production manifest/run-level compliance gates, retention purge, PII scanning, vault integration, audit reports, and producer enforcement across live runners. | Phase 2 Gate Complete / Phase 9 Open |
## docs/mega/tallow-1000x-capability-matrix.md hits=8
41: | Browser/CDP core | Browser/CDP | Partial | `src/browser/cdp.rs`; `process.rs`; `page.rs`; `element.rs`; `tests/browser_flow_runtime_integration.rs`; `tests/browser_contracts.rs`; `artifacts/phase3/browser_pipe_fallback_boundary_report.json`; Agent 03 report; `docs/mega/phase1-blk020-fix-report.md` | WebSocket CDP core, process launch, page APIs, sessions, pool stats, extraction, and governance modules exist. Non-live browser flow tests pass; live browser proof is still opt-in and was not run. Phase 3 adds explicit pipe/fallback boundaries. | Keep mock coverage green, then add live smoke, fallback/session, and throughput benchmarks only when explicitly approved. | High |
44: | HTTP-first/adaptive crawling | HTTP/scraper | Partial | `src/browser/adaptive_crawler.rs`; `src/browser/turbo_crawler.rs`; `src/browser/dual_mode.rs`; Agent 03 report | `dual_mode.rs` implements HTTP-first to browser fallback concepts; `turbo_crawler.rs` explicitly says its fallback path is stealth HTTP and reports `CrawlSource::Http`, not real rendering. | Harden canonical fetch engine, separate stealth HTTP from browser rendering claims, and prove workload-class benchmarks. | High |
45: | Browser fallback policy and session reuse | Browser/scraper | Partial / live deferred | `src/browser/dual_mode.rs`; `src/browser/session.rs`; `src/browser/pool.rs`; `src/stdlib/browser.rs`; `artifacts/phase3/browser_pipe_fallback_boundary_report.json`; `docs/tallow-scraper-full-task-list.md`; Agent 03 report | Browser/session primitives exist, and Phase 3 now exposes a non-live fallback boundary manifest. Production/live browser fallback remains unproven and is explicitly not claimed. | Add reason-coded fallback, artifact fields, HAR/screenshot capture, cookie handoff, session metrics, and compliance enforcement tests only under later human-approved live gates. | High |
48: | Target manifest schema | Manifests/schemas | Implemented for Phase 2 contract/local scope | `configs/tallow/targets.schema.json`; `configs/tallow/targets.example.json`; `schemas/tallow/target-manifest-v2.schema.json`; `configs/tallow/targets.v2.example.json`; `scripts/normalize_tallow_targets.py`; `scripts/build_tallow_request_plan.py`; `scripts/run_tallow_request_plan.py`; `tests/test_phase2_request_plan_builder.py`; `tests/test_phase2_request_plan_runner.py`; `artifacts/phase2/normalized-targets/targets.example.36b7ab6a20ea.target-manifest.v2.json`; `artifacts/phase2/request-plans/targets.example.36b7ab6a20ea.request-plan.v1.json`; `artifacts/phase2/request-plans/get-only-legacy-safe.legacy-http-batch.tl`; `artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof/execution_report.json`; `artifacts/phase2/request-plan-runs/live-policy-preflight-proof/execution_report.json`; `docs/mega/phase2-completion-10agent/final-independent-qa-report.md` | Phase 2 final QA accepted contract/local-native completion: v1/string targets normalize to v2; v2 builds request plans; safe legacy TL downgrade passes; lossy downgrade fails fast; local/mock runner executes GET, POST JSON, GraphQL metadata, retry, redacted artifacts, and artifact manifests; live policy preflight validates policy with zero network I/O. Production live execution, vault auth, browser fallback execution, and Phase 9 compliance remain later phases. | Promote later-phase production runtime features without reopening Phase 2: live execution, vault auth, browser fallback, schema extraction rows, and compliance enforcement. | High |
50: | Extraction schema contract | Extraction | Implemented for Phase 5 local/mock scope | `schemas/tallow/full-run.schema.json`; `schemas/tallow/extraction-schema.schema.json`; `schemas/tallow/examples/product-listing.extraction.schema.json`; `schemas/tallow/extraction-row.schema.json`; `schemas/tallow/extraction-row-validation-report.schema.json`; `scripts/validate_extraction_rows.py`; `scripts/validate_tallow_contracts.py`; `tests/test_phase5_extraction_rows.py`; `tests/extraction_rows.rs`; `artifacts/phase5/extraction_rows/artifact_manifest.json`; `docs/mega/phase5-extraction-rows-10agent/final-independent-qa-report.md`; `src/browser/smart_extract.rs` | Phase 5 final QA accepted the local/mock schema-defined extraction-row contract: rows bind to extraction schema IDs, per-field confidence/null reasons/selector provenance, row quality metadata, quarantine reasons, and explicit non-claims. Request-plan runtime still refuses `extraction_schema_ref`; live production extraction remains later. | Promote only in later human-gated phases: live extractor wiring, external dataset governance, browser/live DOM extraction, vault/auth, and production compliance. | High |
52: | Schema-first extraction and parser registry | Extraction | Partial / local mock accepted | `src/browser/smart_extract.rs`; `structured_data.rs`; `selector_chain.rs`; `schema_drift.rs`; `tests/extraction_rows.rs`; `artifacts/phase5/extraction_rows/local_mock_product_rows.jsonl`; `docs/mega/phase5-extraction-rows-10agent/final-integration-report.md` | Phase 5 adds a local/mock `SmartExtractor::extract_product_listing_row_from_html` adapter for product-listing rows and validates accepted/quarantined outputs. A production parser registry, live DOM/browser extraction, pagination/healing, and external dataset proof are still deferred. | Build production parser registry and live/external extraction only in later human-gated phases with compliance, artifact, and benchmark evidence. | High |
55: | Compliance/privacy run gates | Compliance/privacy | Partial | `scripts/policy_manifest_validate.ps1`; `scripts/cost_compliance_gate.ps1`; `docs/operations/target-policy.md`; `schemas/tallow/target-manifest-v2.schema.json`; `schemas/tallow/artifact-manifest.schema.json`; `scripts/run_tallow_request_plan.py`; `artifacts/phase2/request-plan-runs/live-policy-preflight-proof/execution_report.json`; `src/browser/compliance.rs`; `src/browser/privacy.rs`; `docs/mega/phase2-completion-10agent/final-independent-qa-report.md` | Phase 2 runner now has fail-closed sensitive-header/auth/browser/artifact/extraction gates, redacted plan/response artifacts, artifact manifests, and zero-I/O live policy preflight for allowlist/denylist/robots/rate-limit/compliance metadata. This is not production Phase 9 compliance enforcement. | Phase 9: enforce credential vault refs, live policy execution, PII scanning, retention purge, approval modes, cost budgets, and compliance reports per production run. | High |
57: | Toolchain and binary startup reliability | Toolchain blockers | Implemented | `docs/mega/tallow-1000x-blocker-register.md`; `scripts/phase1_smoke_ladder.py`; `docs/mega/phase1-linux-doctor-smoke-report.md`; `artifacts/phase1/phase1_smoke_ladder_report.json`; `artifacts/doctor/tallow_doctor_report.json` | Linux/CachyOS Phase 1 reliability is verified: locked cargo check/build/tests pass, native doctor passed `pass=12 warn=0 fail=0`, fresh-shell smoke passed `pass=17 warn=0 fail=0`, and `tallow browser path` resolved `/usr/bin/chromium`. Windows `0xC0000135`/PATH issues are deferred/non-target unless requested. | Keep as regression gate before Phase 2+ changes; do not promote live browser/performance/production claims from this alone. | High |
## docs/mega/tallow-1000x-docs-contract-map.md hits=3
34: | `schemas/tallow/target-manifest-v2.schema.json` | Contract | Phase 2 object-target manifest contract. | Contract-defined; Linux-native normalizer, request-plan artifacts, and local/mock request-plan runtime proof now exist, but live/external policy, auth, browser fallback, and production compliance remain pending. |
55: | `docs/operations/tallow-target-normalization.md` | Implemented helper | Documents the Linux-native BLK-008 v1/string-target to v2 object-target normalizer and its generated artifact boundary. | Proves normalization/validation only; launcher/runtime object-target execution remains pending. |
57: | `docs/operations/tallow-request-plan-runner.md` | Implemented helper | Documents the Linux-native local/mock request-plan runner, execution report, artifact manifest, supported GET/POST JSON/GraphQL/retry subset, and fail-closed boundaries. | Proves local/mock runtime semantics only; request-plan `extraction_schema_ref`, live/external policy, auth, browser fallback, and production compliance are still pending. |
## docs/mega/tallow-1000x-system-map.md hits=15
14: Phase 1 bootstrap implementation is scoped to Linux/CachyOS, Aamir's target environment. Existing Windows diagnostic artifacts are retained as historical/non-target evidence, but they do not block the current upgrade unless Windows support is explicitly requested later. The Phase 0/1 report-only batch found Linux compile blocker BLK-020; follow-up passes fixed it and then closed the Linux/CachyOS doctor/smoke gate. `cargo check --locked`, `cargo build --locked --bin tallow`, targeted non-live browser/compiler tests, native `tallow doctor`, canonical binary launch, `examples/hello_simple.tl` check/run, and `tallow browser path` now pass from a fresh shell. See `docs/mega/phase1-linux-doctor-smoke-report.md`.
62: - Browser capability now has a Phase 3 non-live contract/status facade in `src/stdlib/browser.rs`, but live browser launch, live external scraping, and production browser fallback remain unproven/human-gated.
63: - Phase 5 adds a local/mock schema-defined extraction-row path (`schemas/tallow/extraction-row.schema.json`, `scripts/validate_extraction_rows.py`, `SmartExtractor::extract_product_listing_row_from_html`, and `artifacts/phase5/extraction_rows/`), but live production extraction and external datasets remain unproven/human-gated.
65: - Local Linux/CachyOS verification is restored for Phase 1: BLK-002, BLK-004, BLK-005, BLK-006, and BLK-020 are closed by the fresh-shell smoke/doctor pass. Live browser launch remains an explicit later/opt-in gate.
127: - Linux cargo verification can now execute after the BLK-020 fix; targeted non-live browser/compiler tests pass, while canonical binary/runtime parity remains a later gate.
205: - Live browser proof is opt-in through `TALLOW_RUN_BROWSER_LIVE_TESTS=1` and was not run for Phase 3 acceptance.
207: - `src/stdlib/browser.rs` now provides non-live browser contract metadata; production/live browser fallback readiness is not claimed.
214: - Make browser fallback explicit, reason-coded, artifact-backed, and budgeted in a later live/human-approved phase.
269: - Expand target manifests to include method, payload, GraphQL operation, parser strategy, extraction schema, browser fallback policy, output policy, retention, legal metadata, credentials, and replay behavior.
292: - Linux cargo test/check evidence is no longer blocked by BLK-020 after the Phase 1 fix; targeted non-live browser/compiler tests now pass, while broader benchmark/live-browser claims remain gated.
300: - Benchmarks must report by workload class: static HTTP, API/GraphQL, JS/browser fallback, crawl/map, and structured extraction.
349: - It has policy modes, T1/T2/T3/T4 transport classes, dual-mode routing, browser budget gates, artifacts, Meilisearch indexing, and `routing_distribution_report.json`.
391:   -> browser fallback only when justified
404: 1. Keep BLK-020 closed: `cargo check --locked` and targeted non-live browser/compiler tests stay green.
407: 4. Keep `scripts/phase1_smoke_ladder.py` green from a fresh shell, including `tallow --version`, `tallow version`, `tallow doctor`, `tallow check examples/hello_simple.tl`, `tallow run examples/hello_simple.tl`, browser discovery, locked Cargo checks, and targeted non-live browser/compiler tests.
## docs/mega/tallow-1000x-phase-execution-log.md hits=27
72: - BLK-005: Linux/CachyOS browser discovery/path proof passed with `/usr/bin/chromium`; live browser launch remains explicit/opt-in outside the default Phase 1 gate.
83: - BLK-008: P1 target manifest schema too narrow for desired scraper architecture.
86: - BLK-011: P1 browser contracts split across declarations, interpreter wiring, and browser modules.
87: - BLK-012: P1 CDP pipe transport documented/scaffolded but not implemented.
90: - BLK-015: P1 production scraper compliance gates not complete.
120:   - `cargo test --test browser_flow_runtime_integration -- --nocapture --test-threads=1` -> 5 passed, 0 failed; live browser test self-skipped because `TALLOW_RUN_BROWSER_LIVE_TESTS` is not set.
131:   - `scripts/phase1_smoke_ladder.py`: added Linux/CachyOS smoke ladder with locked Cargo commands, canonical Tallow binary checks, targeted browser/compiler tests, default non-live browser-test environment, JSON report output, and blocker mapping.
140: - Gate result: BLK-002, BLK-004, BLK-005, BLK-006, and BLK-020 are closed for Linux/CachyOS Phase 1. Windows BLK-001/BLK-003 remain deferred/non-target. Live browser launch proof is an explicit later/opt-in gate, not part of the default Phase 1 smoke ladder.
176: - Gate result: Phase 2 has reached **contract-defined** for the initial spine. BLK-008, BLK-009, BLK-010, and BLK-015 remain open until producer/runtime migration and runtime verification prove the contracts are emitted/consumed.
196: - Gate result: Linux/CachyOS Phase 1 is finished and accepted. BLK-002, BLK-004, BLK-005, BLK-006, and BLK-020 remain closed. Live browser launch, benchmark/performance, production scraper readiness, Phase 2 producer migration, and Windows support remain outside Phase 1 claims.
198: ## Phase 2 follow-up — 10-agent producer-migration sweep and BLK-008 normalizer
227: - Gate result: BLK-008 has moved from contract-defined only to **partial producer migration** for Linux-native v1/string-target normalization and validation. It is not closed yet: launcher/injection/runtime execution of full object-target semantics remains pending. BLK-009, BLK-010, BLK-015, live browser, benchmarks, production readiness, and Windows support remain outside this claim.
233: - Continued BLK-008 after the normalizer checkpoint.
241:   - The request plan preserves target IDs, methods, merged headers, body/graphql/auth/extraction refs, browser fallback, artifact policy, retry, tags, and compliance metadata.
245:   - `artifacts/phase2/request-plans/targets.v2.example.request-plan.v1.json` from the canonical v2 example; legacy TL refused because default browser fallback is reasoned and the targets include retry/artifact policy plus GraphQL POST/body.
252: - Gate result: BLK-008 advanced within **Partial** producer migration. The pipeline now has Linux-native target normalization, target-manifest validation, request-plan generation, safe legacy TL emission, and fail-fast lossy-downgrade protection. BLK-008 is still not closed until a Linux-native launcher/runtime consumes request plans and executes full object-target semantics.
258: - Continued BLK-008 after the request-plan builder checkpoint.
280:   - The runner validates the whole plan before network I/O and exits `2` for unsupported semantics such as live/external URLs without loopback rewrite, `auth_ref`, reasoned browser fallback, screenshot/HAR capture, GraphQL mutation/query_ref, unsupported methods, unresolved-secret-looking headers, and non-JSON bodies.
291: - Gate result: BLK-008 advanced within **Partial** runtime migration. The pipeline now consumes request plans directly for a supported local/mock HTTP subset. BLK-008 is still not closed: live/external policy gates, vault-backed auth, browser fallback execution, production compliance, and broader runtime integration remain pending.
347:   - Added `src/stdlib/browser.rs` non-live browser contract/facade metadata dispatch.
... 7 more hits omitted
## docs/mega/phase-autopilot-runbook.md hits=9
34: An explicit skipped/backfilled browser fallback phase is now queued before later scheduler/compliance/benchmark phases:
36: - `phase4-browser-fallback-service`
98: The job processes exactly one pending phase per tick and stops on gate failure or human-gated work.
126: - live external scraping/crawling;
175: Acceptance is scoped to explicit, tested browser contract/facade behavior. Do not claim live browser fallback production readiness unless separately approved and verified.
177: ### phase4-browser-fallback-service
179: Status: pending/backfilled after Aamir asked what happened to Phase 4. This is the explicit browser fallback service phase that was previously partially folded into Phase 3.
181: Goal: local/non-live browser fallback planner/service boundary with reason-coded routing, budgets, artifact policy hooks, and fail-closed live behavior.
183: Acceptance is scoped to local/non-live fallback planning and policy enforcement. Live browser launch, live external scraping, HAR/screenshot/DOM capture against live targets, session/cookie handoff with real credentials, and production fallback readiness remain human-gated.
## .hermes/project-memory.md hits=29
22: - Browser fallback only when reason-coded and budgeted.
119: Closed for Linux/CachyOS Phase 1: BLK-002, BLK-004, BLK-005, BLK-006, and BLK-020. Live browser launch remains an explicit later/opt-in gate; default Phase 1 smoke stays non-live.
145: - Live browser launch, benchmark/performance claims, production scraper readiness, Phase 2 producer migration, and Windows support remain outside Phase 1 claims.
184: - BLK-008, BLK-009, BLK-010, and BLK-015 remain open because producers/runtime have not migrated to emit/consume these contracts.
191: Aamir requested a 10-agent pass to do Phase 2. The pass produced report-only audits under `docs/mega/phase2-producer-migration-10agent/`, then the serial integration implemented the first BLK-008 Linux-native producer-migration slice.
214: - BLK-008 is now **Partial**, not closed: Linux-native v1/string-target normalization and validation works, but launcher/injection/runtime execution of full object-target semantics remains pending.
215: - BLK-009, BLK-010, and BLK-015 remain open.
216: - Do not claim live browser, benchmark/performance, production scraper readiness, or Windows support from this checkpoint.
222: Continued BLK-008 with the next Linux-native launcher/injection adapter slice.
242: - Lossy legacy TL downgrade probes exited `2` while still writing request-plan JSON: normalized Apollo refused due per-target headers plus inherited retry/artifact policy; canonical v2 example refused due reasoned browser fallback plus POST/body/graphql/retry/artifact policy.
246: - BLK-008 remains **Partial**, but now includes: normalized v2 target artifacts, validator support, metadata-preserving request plans, safe legacy TL emission for GET/global-header-only plans, and fail-fast protection for lossy legacy downgrades.
247: - BLK-008 still cannot close until a Linux-native launcher/runtime consumes request plans and executes full method/body/graphql/auth/browser-fallback/artifact semantics.
248: - BLK-009, BLK-010, and BLK-015 remain open.
254: Continued BLK-008 with a Linux-native local/mock request-plan runtime slice. This moves BLK-008 beyond producer-only request-plan generation, but does not close it.
274: - Unsupported browser fallback/auth/HAR semantics fail closed before network I/O.
286: - BLK-008 remains **Partial**. It now includes local/mock runtime-verified request-plan consumption for supported GET/POST JSON/GraphQL/retry/artifact-manifest semantics.
287: - BLK-008 still cannot close until live/external policy gates, vault-backed auth, browser fallback execution, and production compliance enforcement are implemented and verified.
288: - BLK-009, BLK-010, and BLK-015 remain open.
314: - Sensitive literal headers, auth refs, browser fallback, HAR/screenshots/full capture, extraction schema refs, and unsupported semantics fail closed before network I/O.
333: - Still deferred to later phases: live external execution, vault-backed auth, browser fallback execution, screenshots/HAR capture, schema-defined extraction row production, full stdlib parity, Phase 9 production compliance enforcement, benchmarks/performance readiness, and Windows support.
... 9 more hits omitted
```
