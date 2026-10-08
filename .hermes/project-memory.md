# Tallow/Nixe Project Memory

Last updated: 2026-06-13 16:40 UTC

## Durable direction

Aamir wants Tallow/Nixe upgraded using a Superpowers-style, phase-gated process rather than ad hoc feature work.

The working north star from the 1000x strategy discussion:

> Tallow should become the typed automation language/runtime for high-throughput, privacy-safe, compliance-aware data collection and agent workflows.

## Current strategic conclusion

The 1000x upgrade is not mainly about micro-optimizing one parser or one HTTP request. The credible 1000x path is compound leverage:

- HTTP-first execution instead of unnecessary browser rendering.
- Schema-first deterministic extraction instead of per-page AI/manual parsing.
- Incremental/no-op crawls instead of full recrawls.
- Duplicate/content fingerprint skipping before network fetches.
- Adaptive queues instead of fixed parallel waves.
- Browser fallback only when reason-coded and budgeted.
- Replayable failures instead of manual debugging.
- Privacy/legal gates enforced at compile and runtime.
- Artifact bundles, metrics, dashboards, and compliance reports generated automatically.

## Known baseline from repo/docs

Important existing docs:

- `docs/plans/2026-05-31-tallow-1000x-scraper-upgrade.md`
- `docs/mega/tallow-1000x-system-map.md`
- `docs/mega/tallow-1000x-capability-matrix.md`
- `docs/mega/tallow-1000x-blocker-register.md`
- `self-host/README.md`
- `AGENTS.md`

Current reality:

- Root Tallow compiler/runtime exists in Rust under `src/`, `crates/`, `stdlib/`, and `tests/`.
- Self-hosted compiler exists under `self-host/`, but supports only a subset and lacks imports, structs/methods, enums/match, generics, annotations, privacy codegen enforcement, Result/Option, traits, and full stdlib parity.
- Browser/scraper system is broad under `src/browser/`, but capability/docs/runtime contracts need consolidation.
- Main problem identified by existing docs and current analysis: contract drift across `.tl` declarations, Rust dispatch, interpreter inline behavior, codegen support, generated docs, examples, tests, and scraper scripts.

## Active process decision

Use Superpowers-style process:

1. Write/update a concrete plan before implementation.
2. Split work into phases with gates.
3. Use subagent-driven-development for execution.
4. Give agents owned file boundaries.
5. Run revision/spec/quality gates between phases.
6. Keep project progress notes updated here.
7. Avoid broad parallel edits until contracts and ownership boundaries exist.

## Phase 0/1 progress checkpoint

Last updated: 2026-06-12 00:32 CDT

Superpowers Phase 0/1 report batch has been executed, integrated, QA-reviewed, and followed by a Phase 1 Linux compile fix.

Artifacts:

- Phase-gated plan: `.hermes/plans/2026-06-11_232403-tallow-1000x-phase-gated-upgrade.md`
- Project memory: `.hermes/project-memory.md`
- Agent reports: `docs/mega/phase0-agent-reports/`
- Capability status schema: `schemas/tallow/capability-status.schema.json`
- BLK-020 fix report: `docs/mega/phase1-blk020-fix-report.md`
- Integrated docs:
  - `docs/mega/tallow-1000x-capability-matrix.md`
  - `docs/mega/tallow-1000x-blocker-register.md`
  - `docs/mega/tallow-1000x-system-map.md`
  - `docs/mega/tallow-1000x-phase-execution-log.md`

Gate status:

- Phase 0 report integration is complete.
- Final QA accepted the integration.
- `schemas/tallow/capability-status.schema.json` validates as JSON.
- BLK-020 is closed on Linux: `cargo check` passes, `browser_codegen_integration::codegen_emits_fetch_declaration` passes, and full non-live `browser_flow_runtime_integration` passes.
- Phase 1 Linux/CachyOS doctor/smoke validation, browser discovery, and canonical binary checks are now closed by the 2026-06-12 fresh-shell smoke pass.
- Windows support is not part of the active target unless Aamir explicitly requests it; Windows BLK-001/PowerShell issues are deferred/non-target.

Phase 1 fix details:

- `libc` is now a direct dependency instead of feature-only optional dependency.
- Unix xattr copying now iterates `xattr::XAttrs` by value and borrows attrs for get/set.
- CDP mock-test hangs were fixed by releasing the response-map mutex before awaited session fallback and by not requeueing the same `Target.receivedMessageFromTarget` wrapper frame forever.
- Independent focused review verdict: PASS.

Historical next phase action from the 00:32 checkpoint was to replace Windows/bootstrap gating with Linux/CachyOS fresh-shell checks. That action is now complete; keep the Phase 1 smoke ladder green as regression protection.

## Phase 1 Linux/CachyOS gate checkpoint

Last updated: 2026-06-12 05:12 CDT

Linux/CachyOS Phase 1 runtime/toolchain/smoke stabilization is now closed.

New/updated artifacts:

- Native Linux/CachyOS `tallow doctor` in `src/main.rs`.
- Linux/CachyOS smoke ladder: `scripts/phase1_smoke_ladder.py`.
- Doctor report: `artifacts/doctor/tallow_doctor_report.json`.
- Smoke report: `artifacts/phase1/phase1_smoke_ladder_report.json`.
- Phase report: `docs/mega/phase1-linux-doctor-smoke-report.md`.
- Updated docs: `docs/operations/tallow-doctor.md`, `docs/operations/phase1-smoke-ladder.md`.

Verified from a fresh shell:

- `cargo check --locked` passed.
- `cargo build --locked --bin tallow` passed.
- Targeted browser/codegen tests passed.
- `target/debug/tallow --version`, `version`, `doctor`, `check examples/hello_simple.tl`, `run examples/hello_simple.tl`, and `browser path` passed.
- `tallow browser path` resolved `/usr/bin/chromium`.
- Smoke report summary: `pass=17 warn=0 fail=0`.
- Doctor report summary: `pass=12 warn=0 fail=0`.

Closed for Linux/CachyOS Phase 1: BLK-002, BLK-004, BLK-005, BLK-006, and BLK-020. Live browser launch remains an explicit later/opt-in gate; default Phase 1 smoke stays non-live.

## Phase 1 finalization sweep checkpoint

Last updated: 2026-06-12 08:38 CDT

Aamir requested a 10-agent pass to continue finishing Phase 1. The sweep is complete and final QA approved Linux/CachyOS Phase 1 closure.

Artifacts:

- Report directory: `docs/mega/phase1-finalization-10agent/`.
- Final integration report: `docs/mega/phase1-finalization-10agent/final-integration-report.md`.
- Final QA report: `docs/mega/phase1-finalization-10agent/agent-10-final-qa-gate.md`.

Final evidence:

- Full fresh-shell Phase 1 smoke rerun passed: `pass=17 warn=0 fail=0`, `active_blockers=[]`.
- Doctor report passed: `pass=12 warn=0 fail=0`.
- Browser path proof remains `/usr/bin/chromium`.
- Operator docs were updated to put Linux/CachyOS doctor/smoke first.
- Stale historical status wording was qualified so live docs no longer appear to reopen Phase 1.

Accepted boundary:

- Linux/CachyOS Phase 1 is finished and accepted.
- BLK-002, BLK-004, BLK-005, BLK-006, and BLK-020 remain closed.
- Live browser launch, benchmark/performance claims, production scraper readiness, Phase 2 producer migration, and Windows support remain outside Phase 1 claims.

## Phase 2 contract checkpoint

Last updated: 2026-06-12 08:02 CDT

Phase 2 contract consolidation has started and reached **contract-defined** for the initial spine.

Artifacts:

- Report-only reconnaissance: `docs/mega/phase2-contract-reports/`.
- Integration report: `docs/mega/phase2-contract-reports/agent-07-phase2-integration-plan.md`.
- Implementation plan: `.hermes/plans/2026-06-12_080245-tallow-phase2-contract-consolidation.md`.
- Contract docs: `docs/architecture/tallow-phase2-contracts.md`, `docs/operations/tallow-contract-validation.md`.
- Linux-native validator: `scripts/validate_tallow_contracts.py`.
- Validator report: `artifacts/phase2/contract_validation_report.json`.
- Contract index: `schemas/tallow/contract-index.json`.

Initial contract files:

- `schemas/tallow/target-manifest-v2.schema.json`
- `configs/tallow/targets.v2.example.json`
- `schemas/tallow/extraction-schema.schema.json`
- `schemas/tallow/examples/product-listing.extraction.schema.json`
- `schemas/tallow/error-taxonomy.schema.json`
- `schemas/tallow/error-taxonomy.v1.json`
- `schemas/tallow/artifact-manifest.schema.json`

Verification:

- All new schema/example/index JSON files parse with `python3 -m json.tool`.
- `python3 scripts/validate_tallow_contracts.py --report-path artifacts/phase2/contract_validation_report.json` passed.
- Validation report summary: `passed=True violations=0`.
- Independent review verdict: APPROVED.
- Phase 2 QA report: `docs/mega/phase2-contract-reports/agent-08-phase2-qa-report.md`.
- Reduced Phase 1 regression smoke after Phase 2 additions: `pass=14 warn=0 fail=0`.

Status boundary:

- BLK-008, BLK-009, BLK-010, and BLK-015 remain open because producers/runtime have not migrated to emit/consume these contracts.
- Current status is contract-defined, not producer-migrated or runtime-verified.

## Phase 2 producer migration checkpoint

Last updated: 2026-06-12 12:10 CDT

Aamir requested a 10-agent pass to do Phase 2. The pass produced report-only audits under `docs/mega/phase2-producer-migration-10agent/`, then the serial integration implemented the first BLK-008 Linux-native producer-migration slice.

Artifacts:

- 10-agent report directory: `docs/mega/phase2-producer-migration-10agent/`.
- Final integration report: `docs/mega/phase2-producer-migration-10agent/final-integration-report.md`.
- Post-integration QA report: `docs/mega/phase2-producer-migration-10agent/post-integration-qa-report.md` (APPROVED).
- Normalizer: `scripts/normalize_tallow_targets.py`.
- Extended validator: `scripts/validate_tallow_contracts.py` with `--target-manifest`.
- Generated normalized v2 manifest: `artifacts/phase2/normalized-targets/targets.example.36b7ab6a20ea.target-manifest.v2.json`.
- Normalization report: `artifacts/phase2/normalized-targets/targets.example.36b7ab6a20ea.normalization-report.json`.
- Operator doc: `docs/operations/tallow-target-normalization.md`.

Verification:

- `python3 -m py_compile scripts/validate_tallow_contracts.py scripts/normalize_tallow_targets.py` passed.
- `python3 scripts/normalize_tallow_targets.py --input configs/tallow/targets.example.json --write-report-default` generated the v2 manifest with expected compatibility warnings.
- `python3 scripts/validate_tallow_contracts.py --target-manifest artifacts/phase2/normalized-targets/targets.example.36b7ab6a20ea.target-manifest.v2.json --report-path artifacts/phase2/contract_validation_report.json` passed.
- JSON parse checks passed for the generated v2 manifest, normalization report, and contract validation report.
- Strict-mode fail-closed probe returned `strict_exit=1` for the legacy example because target-level compliance is missing without explicit synthesis permission.

Status boundary:

- BLK-008 is now **Partial**, not closed: Linux-native v1/string-target normalization and validation works, but launcher/injection/runtime execution of full object-target semantics remains pending.
- BLK-009, BLK-010, and BLK-015 remain open.
- Do not claim live browser, benchmark/performance, production scraper readiness, or Windows support from this checkpoint.

## Phase 2 request-plan checkpoint

Last updated: 2026-06-12 12:39 CDT

Continued BLK-008 with the next Linux-native launcher/injection adapter slice.

Artifacts:

- Request-plan builder: `scripts/build_tallow_request_plan.py`.
- Request-plan tests: `tests/test_phase2_request_plan_builder.py`.
- Request-plan operator doc: `docs/operations/tallow-request-plan-builder.md`.
- Normalized Apollo request plan: `artifacts/phase2/request-plans/targets.example.36b7ab6a20ea.request-plan.v1.json`.
- Canonical v2 example request plan: `artifacts/phase2/request-plans/targets.v2.example.request-plan.v1.json`.
- Safe GET/global-header fixture + generated TL proof:
  - `artifacts/phase2/request-plans/get-only-legacy-safe.target-manifest.v2.json`
  - `artifacts/phase2/request-plans/get-only-legacy-safe.request-plan.v1.json`
  - `artifacts/phase2/request-plans/get-only-legacy-safe.legacy-http-batch.tl`

Verification:

- Test-first RED run failed before `scripts/build_tallow_request_plan.py` existed; QA follow-up RED reproduced the inherited/default retry downgrade hole before the fix.
- `python3 -m unittest tests.test_phase2_request_plan_builder -v` passed: 4 tests OK.
- `python3 -m py_compile scripts/build_tallow_request_plan.py` passed.
- `./target/debug/tallow check artifacts/phase2/request-plans/get-only-legacy-safe.legacy-http-batch.tl` passed with 0 warnings.
- Lossy legacy TL downgrade probes exited `2` while still writing request-plan JSON: normalized Apollo refused due per-target headers plus inherited retry/artifact policy; canonical v2 example refused due reasoned browser fallback plus POST/body/graphql/retry/artifact policy.

Status boundary:

- BLK-008 remains **Partial**, but now includes: normalized v2 target artifacts, validator support, metadata-preserving request plans, safe legacy TL emission for GET/global-header-only plans, and fail-fast protection for lossy legacy downgrades.
- BLK-008 still cannot close until a Linux-native launcher/runtime consumes request plans and executes full method/body/graphql/auth/browser-fallback/artifact semantics.
- BLK-009, BLK-010, and BLK-015 remain open.

## Phase 2 request-plan runtime checkpoint

Last updated: 2026-06-12 15:07 CDT

Continued BLK-008 with a Linux-native local/mock request-plan runtime slice. This moves BLK-008 beyond producer-only request-plan generation, but does not close it.

Artifacts:

- 10-agent report-only sweep: `docs/mega/phase2-request-plan-runtime-10agent/`.
- Final integration report: `docs/mega/phase2-request-plan-runtime-10agent/final-integration-report.md`.
- Runner: `scripts/run_tallow_request_plan.py`.
- Runner tests: `tests/test_phase2_request_plan_runner.py`.
- Runner operator doc: `docs/operations/tallow-request-plan-runner.md`.
- Runtime fixture manifest: `artifacts/phase2/request-plans/local-get-post-graphql-runtime.target-manifest.v2.json`.
- Runtime fixture request plan: `artifacts/phase2/request-plans/local-get-post-graphql-runtime.request-plan.v1.json`.
- Runtime proof report: `artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof/execution_report.json`.
- Runtime proof artifact manifest: `artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof/artifact_manifest.json`.

Verified behavior:

- The runner consumes `tallow.request_plan.v1` directly, not legacy TL downgrade output.
- Local/mock `GET` executes with per-target header propagation.
- Local/mock `POST` JSON GraphQL executes with GraphQL metadata retained and raw query text omitted from the report JSON.
- Retry proof executes HTTP 500 then HTTP 200 with `attempts=2` for the retried request.
- Unsupported browser fallback/auth/HAR semantics fail closed before network I/O.
- External URLs are blocked by default before any local request can run unless rewritten to loopback with `--mock-base-url`.
- Runtime proof summary: `runner_passed=True executed=3 succeeded=3 attempts=4`, `server_requests=4`, artifact manifest schema `tallow.artifact_manifest.v1`, and manifest report hash matches the final report.

Verification:

- `python3 -B -m unittest tests.test_phase2_request_plan_runner -v` passed: 5 tests OK.
- `python3 -m py_compile scripts/run_tallow_request_plan.py tests/test_phase2_request_plan_runner.py` passed.
- Builder + local/mock runtime proof passed with runner exit 0.

Status boundary:

- BLK-008 remains **Partial**. It now includes local/mock runtime-verified request-plan consumption for supported GET/POST JSON/GraphQL/retry/artifact-manifest semantics.
- BLK-008 still cannot close until live/external policy gates, vault-backed auth, browser fallback execution, and production compliance enforcement are implemented and verified.
- BLK-009, BLK-010, and BLK-015 remain open.

## Phase 2 completion checkpoint

Last updated: 2026-06-12 16:53 CDT

Aamir asked to use all 10 agents and continue Phase 2 until completed. The 10-agent Phase 2 completion sweep and final independent QA are complete.

Artifacts:

- Final 10-agent report directory: `docs/mega/phase2-completion-10agent/`.
- Final integration report: `docs/mega/phase2-completion-10agent/final-integration-report.md`.
- Final independent QA report: `docs/mega/phase2-completion-10agent/final-independent-qa-report.md`.
- Revalidated request-plan runtime QA report: `docs/mega/phase2-request-plan-runtime-10agent/post-integration-qa-report.md`.
- Live policy preflight fixture: `artifacts/phase2/request-plans/live-policy-preflight.target-manifest.v2.json`.
- Live policy preflight request plan: `artifacts/phase2/request-plans/live-policy-preflight.request-plan.v1.json`.
- Live policy preflight proof: `artifacts/phase2/request-plan-runs/live-policy-preflight-proof/execution_report.json`.
- Stdlib surface manifest: `artifacts/phase2/stdlib_surface_manifest.json`.

Implemented/accepted Phase 2 contract/local-native scope:

- Contract spine validates target manifests, extraction schema examples, error taxonomy, artifact manifest schema, and stdlib surface manifests.
- Legacy string targets normalize to `tallow.target_manifest.v2`.
- V2 target manifests build metadata-preserving `tallow.request_plan.v1` artifacts.
- Safe GET/global-header plans can emit legacy `http.batch` TL; lossy downgrades fail fast.
- Request-plan runtime executes supported local/mock GET, POST JSON, GraphQL metadata, retry, redacted response artifacts, and `tallow.artifact_manifest.v1` output.
- Sensitive literal headers, auth refs, browser fallback, HAR/screenshots/full capture, extraction schema refs, and unsupported semantics fail closed before network I/O.
- `--network-scope live --live-policy-preflight` performs zero-I/O source-manifest policy validation for source-manifest hash, allowlist, denylist, robots mode, rate limits, and compliance metadata.
- Stdlib drift is now explicit and gateable: current manifest reports `modules=43 aligned=19 open_gaps=14`; `--fail-on-drift` intentionally exits `2` until later stdlib parity work closes gaps.

Final QA evidence:

- Targeted Phase 2 tests passed: 16 tests OK.
- Python compile gate passed.
- Contract validation passed with `violations_count=0` across 3 target manifests and 1 stdlib surface manifest.
- `./target/debug/tallow check artifacts/phase2/request-plans/get-only-legacy-safe.legacy-http-batch.tl` passed.
- Phase 1 smoke regression passed: `pass=14 warn=0 fail=0`.
- Local runtime proof passed: `executed=3`, `succeeded=3`, `attempts=4`, artifact manifest files hash-check clean.
- Live policy preflight proof passed with `executed=0` and `status=policy_preflight_passed`.
- Independent QA found no scoped blockers.

Accepted boundary:

- Phase 2 is complete for Linux/CachyOS contract consolidation, producer migration, local/native request-plan runtime, zero-I/O live policy preflight, fail-closed safety gates, artifact integrity, and visible stdlib drift classification.
- Do not claim production/live scraper readiness from Phase 2.
- Still deferred to later phases: live external execution, vault-backed auth, browser fallback execution, screenshots/HAR capture, schema-defined extraction row production, full stdlib parity, Phase 9 production compliance enforcement, benchmarks/performance readiness, and Windows support.

## Phase 3 browser contract checkpoint

Last updated: 2026-06-12 18:39 CDT

The Phase Autopilot processed `phase3-browser-contracts` with the 10-agent report-only sweep, serial integration, required gates, and final independent QA. Phase 3 is accepted for the scoped browser contract/facade and fail-closed boundary only.

Artifacts:

- Report directory: `docs/mega/phase3-browser-contracts-10agent/`.
- Final integration report: `docs/mega/phase3-browser-contracts-10agent/final-integration-report.md`.
- Final independent QA report: `docs/mega/phase3-browser-contracts-10agent/final-independent-qa-report.md`.
- Browser surface manifest: `artifacts/phase3/browser_surface_manifest.json`.
- Pipe/fallback boundary report: `artifacts/phase3/browser_pipe_fallback_boundary_report.json`.
- Phase 3 artifact manifest: `artifacts/phase3/artifact_manifest.json`.

Implemented/accepted Phase 3 scope:

- Added `src/stdlib/browser.rs` as a non-live browser contract/facade metadata layer.
- Registered `browser` stdlib dispatch in `src/stdlib/mod.rs`.
- Added Phase 3 contract structs/functions to `stdlib/browser.tl`.
- Added `tests/browser_contracts.rs` for facade routing, TL declarations, and pipe fail-closed behavior.
- Standardized CDP pipe status as `unsupported_fail_closed`: `BrowserProcess::launch` rejects `use_pipe=true` before spawning Chrome, and `CdpClient::connect_pipe` reports `pipe transport not yet available`.
- Updated browser/troubleshooting docs to avoid treating browser fallback as production-ready.

Final evidence:

- `cargo test --test browser_contracts -- --nocapture` passed: 4 tests.
- `cargo test test_connect_pipe_returns_error --lib -- --nocapture` passed: 1 test.
- `cargo check` passed.
- `cargo test --test browser_codegen_integration codegen_emits_fetch_declaration -- --nocapture` passed.
- `env -u TALLOW_RUN_BROWSER_LIVE_TESTS cargo test --test browser_flow_runtime_integration -- --nocapture` passed: 5 tests; live browser test skipped by default.
- `python3 scripts/phase1_smoke_ladder.py --skip-build --skip-targeted-tests` passed: `pass=14 warn=0 fail=0`.
- Phase 3 stdlib surface manifest reports `modules=43 aligned=20 open_gaps=13`.
- Final independent QA verdict: PASS.

Accepted boundary:

- Phase 3 closes/reclassifies BLK-011 for the non-live browser stdlib facade/contract layer.
- Phase 3 closes/reclassifies BLK-012 as explicitly unsupported/fail-closed pipe transport.
- Do not claim live browser launch, live external scraping, production browser fallback readiness, screenshots/HAR, credentialed browser sessions, stealth/anti-bot readiness, benchmarks, production compliance, or Windows support from this checkpoint.

## Phase 4 browser fallback service checkpoint

Last updated: 2026-06-13 04:07 UTC

The Phase Autopilot processed `phase4-browser-fallback-service` with the 10-agent report-only sweep, serial integration, required gates, and final independent QA. Phase 4 is accepted for the scoped local/non-live browser fallback planner/service boundary only.

Artifacts:

- Report directory: `docs/mega/phase4-browser-fallback-service-10agent/`.
- Final integration report: `docs/mega/phase4-browser-fallback-service-10agent/final-integration-report.md`.
- Final independent QA report: `docs/mega/phase4-browser-fallback-service-10agent/final-independent-qa-report.md`.
- Local planner artifact bundle: `artifacts/phase4/browser-fallback-service-local/`.

Implemented/accepted Phase 4 scope:

- Added `src/browser/fallback.rs` with a pure local `BrowserFallbackPlanner` plus request/decision/report/metrics/non-claim types.
- The planner emits reason codes, D/T route metadata, budget guardrails/refusals, artifact-policy hook statuses, and `unsupported_fail_closed` pipe status.
- The planner never launches Chrome, opens CDP, performs network I/O, captures screenshots/HAR/DOM, or touches sessions/credentials.
- Added `browser_fallback_service_status` to the browser stdlib facade and `stdlib/browser.tl` declarations.
- Added tests and docs for the local/non-live boundary.

Final evidence:

- Test-first RED run failed before `tallow::browser::fallback` existed.
- `TALLOW_RUN_BROWSER_LIVE_TESTS=0 cargo test --test browser_fallback_service -- --nocapture` passed: 5 tests.
- `TALLOW_RUN_BROWSER_LIVE_TESTS=0 cargo test --test browser_contracts -- --nocapture` passed: 5 tests.
- `cargo check` passed with existing warnings.
- `TALLOW_RUN_BROWSER_LIVE_TESTS=0 cargo test --test browser_flow_runtime_integration -- --nocapture` passed: 5 tests; live browser test skipped by default.
- `python3 scripts/phase1_smoke_ladder.py --skip-build --skip-targeted-tests` passed: `pass=14 warn=0 fail=0`.
- Phase 4 artifact manifest hash-check passed for 5 files.
- Final independent QA verdict: PASS.

Accepted boundary:

- Phase 4 advances BLK-008/BLK-011/BLK-012/BLK-015 only for local/non-live browser fallback planning, status, policy hooks, and fail-closed proof.
- Do not claim live browser launch, live external scraping/crawling, screenshots/HAR/DOM capture against live targets, credential/session handoff, vault-backed auth, production compliance, production fallback readiness, benchmarks, deploy/release readiness, or Windows support from this checkpoint.

## Phase 5 extraction row checkpoint

Last updated: 2026-06-12 22:37 CDT

The Phase Autopilot processed `phase5-extraction-rows` with the 10-agent report-only sweep, serial integration, required gates, and final independent QA. Phase 5 is accepted for the scoped local/mock schema-defined extraction row path only.

Artifacts:

- Report directory: `docs/mega/phase5-extraction-rows-10agent/`.
- Final integration report: `docs/mega/phase5-extraction-rows-10agent/final-integration-report.md`.
- Final independent QA report: `docs/mega/phase5-extraction-rows-10agent/final-independent-qa-report.md`.
- Row schema: `schemas/tallow/extraction-row.schema.json`.
- Validation report schema: `schemas/tallow/extraction-row-validation-report.schema.json`.
- Validator: `scripts/validate_extraction_rows.py`.
- Local/mock artifacts: `artifacts/phase5/extraction_rows/`.

Implemented/accepted Phase 5 scope:

- Added `tallow.extraction_row.v1` with row identity, schema linkage, per-field values/confidence/null reasons/selector provenance, quality metadata, and explicit non-claims.
- Added `tallow.extraction_row_validation_report.v1` and extended `scripts/validate_tallow_contracts.py` / `schemas/tallow/contract-index.json` to include the Phase 5 contracts.
- Added `SmartExtractor::extract_product_listing_row_from_html` as a local/mock, in-memory HTML row producer that emits normalized product-listing rows without live I/O or raw HTML retention.
- Added Python and Rust tests for valid rows, malformed rows, required-field quarantine, and local/mock artifact generation.
- Generated proof artifacts with one accepted row and one quarantined row; the manifest hash-checks final artifact bytes.

Final evidence:

- `python3 -m unittest tests.test_phase5_extraction_rows -v` passed: 4 tests.
- `cargo test --test extraction_rows -- --nocapture` passed: 3 tests.
- Normal row validation passed: `rows=2 valid=1 quarantined=1`.
- `--fail-on-invalid` returned expected exit 1 and recorded `required_field_null=1`, `row_confidence_below_min=1`.
- `python3 scripts/validate_tallow_contracts.py --report-path artifacts/phase2/contract_validation_report.json` passed.
- `cargo check` passed with existing warnings.
- `python3 scripts/phase1_smoke_ladder.py --skip-build --skip-targeted-tests` passed: `pass=14 warn=0 fail=0`.
- Final independent QA verdict: PASS; agent-10 QA ran at `2026-06-13T03:33:43Z` and verified artifact byte sizes/SHA-256 hashes plus local/mock non-claims.

Accepted boundary:

- Phase 5 closes/reclassifies BLK-009 for local/mock schema-defined row production, validation, quarantine, and artifact proof.
- Do not claim live website extraction, external production dataset support, production crawler/extractor readiness, browser fallback/live DOM extraction, screenshots/HAR, vault-backed auth, production compliance, benchmarks, or Windows support from this checkpoint.

## Phase 6 adaptive scheduler checkpoint

Last updated: 2026-06-13 08:29 UTC

Phase 6 is accepted for the scoped local durable scheduler proof after retrying final independent QA. The earlier `blocked_qa_failure` was an infrastructure/provider 429 blocker, not an implementation failure; the fresh QA retry passed.

Artifacts:

- Report directory: `docs/mega/phase6-adaptive-scheduler-10agent/`.
- Final integration report: `docs/mega/phase6-adaptive-scheduler-10agent/final-integration-report.md`.
- Final independent QA report: `docs/mega/phase6-adaptive-scheduler-10agent/final-independent-qa-report.md`.
- Local proof artifacts: `artifacts/phase6/adaptive-scheduler-local/`, `artifacts/phase6/resume-proof/`, `artifacts/phase6/dlq-proof/`, and `artifacts/phase6/blocked-proof/`.

Implemented/accepted Phase 6 scope:

- Added Linux-native `scripts/queue_scheduler.py`.
- Added `tests/test_phase6_queue_scheduler.py`.
- Proved local durable queue state, adaptive/per-domain budget state, checkpoint/resume with plan-hash protection, retry exhaustion to DLQ, and blocked-target classification before execution.
- Verified 10 Phase 6 artifact manifests with byte-accurate SHA-256/size checks.

Final evidence:

- `python3 -m py_compile scripts/*.py` passed.
- `python3 -B -m unittest tests.test_phase6_queue_scheduler -v` passed: 7 tests OK.
- `python3 -B -m unittest discover -s tests -p '*queue*.py' -v` passed: 7 tests OK.
- `python3 -B -m unittest discover -s tests -p '*scheduler*.py' -v` passed: 7 tests OK.
- `python3 scripts/phase1_smoke_ladder.py --skip-build --skip-targeted-tests` passed: `pass=14 warn=0 fail=0`.
- Final independent QA verdict: PASS.

Accepted boundary:

- Phase 6 proves the local/mock durable scheduler gate for BLK-007.
- Do not claim production queue execution/readiness against real external targets, live scraping/crawling, real secrets/vault work, destructive purge behavior, deploy/release readiness, benchmarks/performance superiority, or Windows support from this checkpoint.

## Phase 7 artifact/replay/observability checkpoint

Last updated: 2026-06-13 08:18 UTC

The Phase Autopilot processed `phase7-artifacts-replay-observability` with the 10-agent report-only sweep, serial integration, required gates, and final independent QA. Phase 7 is accepted for the scoped local artifact/replay/metrics proof only.

Artifacts:

- Report directory: `docs/mega/phase7-artifacts-replay-observability-10agent/`.
- Final integration report: `docs/mega/phase7-artifacts-replay-observability-10agent/final-integration-report.md`.
- Final independent QA report: `docs/mega/phase7-artifacts-replay-observability-10agent/final-independent-qa-report.md`.
- Local proof bundle: `artifacts/phase7/local-artifacts-replay-observability/`.

Implemented/accepted Phase 7 scope:

- Added Linux-native `scripts/extract_run_metrics.py`, `scripts/build_domain_dashboard.py`, `scripts/replay_failed_requests.py`, and `scripts/package_artifact_bundle.py`.
- Added `tests/test_phase7_artifacts_replay.py` covering CLI help, metrics/dashboard output, dry-run replay/live-refusal behavior, and bundle/artifact-manifest hash checks.
- Generated local metrics, dashboard, dry-run replay, bundle manifest, and `tallow.artifact_manifest.v1` proof artifacts from the Phase 2 local/mock request-plan runner proof.
- Updated scoped operations/architecture docs to put Linux-native Phase 7 usage first and keep live replay/production automation human-gated.

Final evidence:

- Test-first RED run failed before Phase 7 Python tools existed.
- `python3 -m py_compile scripts/extract_run_metrics.py scripts/build_domain_dashboard.py scripts/replay_failed_requests.py scripts/package_artifact_bundle.py tests/test_phase7_artifacts_replay.py` passed.
- `python3 -B -m unittest tests.test_phase7_artifacts_replay -v` passed: 4 tests OK.
- `artifacts/phase7/local-artifacts-replay-observability/artifact_manifest.json` hash-check passed for 7 files, and final QA independently verified 13 bundle source/bundled file pairs.
- `python3 scripts/phase1_smoke_ladder.py --skip-build --skip-targeted-tests` passed: `pass=14 warn=0 fail=0`.
- Final independent QA verdict: PASS.

Accepted boundary:

- Phase 7 proves local artifact bundle packaging, dry-run replay planning, metrics extraction, domain dashboard output, and hash-checked artifacts.
- Do not claim production incident automation, live replay, live external scraping/crawling, destructive retention purge/delete, production compliance enforcement, benchmark/performance superiority, deploy/release readiness, or Windows support from this checkpoint.

## Phase 9 compliance/vault/retention checkpoint

Last updated: 2026-06-13 09:00 UTC

The Phase Autopilot processed `phase9-compliance-vault-retention` with the 10-agent report-only sweep, serial integration, required gates, and final independent QA. Phase 9 is accepted for the scoped local/no-secret compliance gate proof only.

Artifacts:

- Report directory: `docs/mega/phase9-compliance-vault-retention-10agent/`.
- Final integration report: `docs/mega/phase9-compliance-vault-retention-10agent/final-integration-report.md`.
- Final independent QA report: `docs/mega/phase9-compliance-vault-retention-10agent/final-independent-qa-report.md`.
- Local proof bundle: `artifacts/phase9/local-no-secret-compliance-proof/`.

Implemented/accepted Phase 9 scope:

- Added `schemas/tallow/compliance-gate-report.schema.json` and indexed it in `schemas/tallow/contract-index.json`.
- Extended `scripts/validate_tallow_contracts.py` with `--compliance-gate-report` validation.
- Added Linux-native `scripts/compliance_gate.py` for local/no-secret compliance audit, fake/local vault reference checks, sensitive-header/inline-secret fail-closed gates, redaction scanning without raw-value emission, retention dry-run planning, destructive purge refusal, and hash-checked proof artifacts.
- Added `tests/test_phase9_compliance_gate.py` and `docs/operations/compliance-gate.md`; updated `docs/operations/target-policy.md` to put the Linux/CachyOS Phase 9 gate before legacy PowerShell policy validation.

Final evidence:

- Test-first RED run failed before `scripts/compliance_gate.py` existed.
- `python3 -m py_compile scripts/compliance_gate.py scripts/validate_tallow_contracts.py tests/test_phase9_compliance_gate.py` passed.
- `python3 -B -m unittest tests.test_phase9_compliance_gate -v` passed: 4 tests OK.
- `python3 scripts/compliance_gate.py --target-manifest artifacts/phase9/local-no-secret-compliance-proof/phase9-local.target-manifest.v2.json --output-dir artifacts/phase9/local-no-secret-compliance-proof --scan-path artifacts/phase9/local-no-secret-compliance-proof/scan-input/redacted-response.txt` passed.
- Contract validation passed for the Phase 9 target manifest and compliance report; baseline contract validation passed.
- Phase 9 artifact manifest hash-check passed for 6 files.
- `python3 scripts/phase1_smoke_ladder.py --skip-build --skip-targeted-tests` passed: `pass=14 warn=0 fail=0`.
- Final independent QA verdict: PASS.

Accepted boundary:

- Phase 9 advances BLK-015 for local/no-secret compliance gate proof only.
- Do not claim production/live compliance readiness, live external scraping/crawling, real vault/secret integration, legal approval, destructive retention purge/delete, deploy/release readiness, paid API readiness, or Windows support from this checkpoint.

## Phase 10 benchmark/Firecrawl checkpoint

Last updated: 2026-06-13 09:27 UTC

The Phase Autopilot processed `phase10-benchmarks-firecrawl` with the 10-agent report-only sweep, serial integration, required gates, and final independent QA. Phase 10 is accepted for scoped local/mock/offline benchmark protocol tooling and Firecrawl fixture-comparison scaffolding only.

Artifacts:

- Report directory: `docs/mega/phase10-benchmarks-firecrawl-10agent/`.
- Final integration report: `docs/mega/phase10-benchmarks-firecrawl-10agent/final-integration-report.md`.
- Final independent QA report: `docs/mega/phase10-benchmarks-firecrawl-10agent/final-independent-qa-report.md`.
- Local fixture benchmark artifacts:
  - `artifacts/phase10/local-fixture-benchmark/tallow-local/artifact_manifest.json`
  - `artifacts/phase10/local-fixture-benchmark/firecrawl-mock/artifact_manifest.json`
  - `artifacts/phase10/local-fixture-comparison/artifact_manifest.json`

Implemented/accepted Phase 10 scope:

- Added `docs/benchmarks/fixtures/phase10-local-corpus.json`, a `fixture://`-only corpus with two passing validation fixtures and one expected validation failure.
- Added `scripts/benchmark_phase10_fixture.py`, a stdlib-only Linux-native generator that emits the official benchmark artifact names and refuses non-fixture URLs before writing run artifacts.
- Added `scripts/compare_tallow_firecrawl_offline.py`, a fail-closed offline comparator for `tallow-local` and `firecrawl-mock` outputs that verifies input manifests, matching corpus/manifest/target IDs, and non-claims.
- Added `tests/test_phase10_benchmark_protocol.py` and `docs/benchmarks/phase10-local-fixture-benchmark.md`; updated `docs/benchmarks/benchmark-protocol.md` with the `1.0-local-offline` closure profile.

Final evidence:

- Test-first RED run failed before the Phase 10 scripts/corpus existed.
- `python3 -m py_compile scripts/benchmark_phase10_fixture.py scripts/compare_tallow_firecrawl_offline.py tests/test_phase10_benchmark_protocol.py` passed.
- `python3 -B -m unittest tests.test_phase10_benchmark_protocol -v` passed: 6 tests OK.
- Fixture benchmark generation passed for `tallow-local` and `firecrawl-mock`; both reports recorded `network_io=none` and `performance_claim=not_claimed`.
- Offline comparison passed with `comparison_mode=offline_fixture`, `firecrawl_mode=mock_fixture_projection`, and 3/3 validation/field/error-class parity.
- Artifact manifests hash-verified for both benchmark runs and the comparison bundle.
- `./target/debug/tallow check scripts/benchmark_batch_http.tl` passed with existing warnings.
- `python3 scripts/phase1_smoke_ladder.py --skip-build --skip-targeted-tests` passed: `pass=14 warn=0 fail=0`.
- Final independent QA verdict: PASS.

Accepted boundary:

- Phase 10 advances BLK-013/BLK-014/BLK-016 for local/offline protocol tooling, fixture validation-quality accounting, and offline/mock Firecrawl comparison scaffolding only.
- Do not claim live external scraping/crawling, Firecrawl service startup/readiness, hosted or paid API comparison, large benchmark execution, production scraper readiness, performance superiority, deploy/release readiness, or Windows support from this checkpoint.

## Phase 11 controlled proving-ground checkpoint

Last updated: 2026-06-13 13:56 UTC

The Phase Autopilot processed `phase11-proving-grounds` with the 10-agent report-only sweep, serial integration, required gates, and final independent QA. Phase 11 is accepted for scoped local/fixture proving-ground contract proof only.

Artifacts:

- Report directory: `docs/mega/phase11-proving-grounds-10agent/`.
- Final integration report: `docs/mega/phase11-proving-grounds-10agent/final-integration-report.md`.
- Final independent QA report: `docs/mega/phase11-proving-grounds-10agent/final-independent-qa-report.md`.
- Operator doc: `docs/operations/phase11-proving-grounds.md`.
- Controlled proof manifest: `artifacts/phase11/controlled-local-proof/phase11-controlled-local-proof-001/artifact_manifest.json`.

Implemented/accepted Phase 11 scope:

- Added Tallow Search route-mix local proof code and contract tests: `tallow-search/api/src/phase11_route_mix.rs`, `tallow-search/api/tests/phase11_route_mix_artifact_contract.rs`.
- Added HackTheCart artifact-to-product import preview code and contract tests: `hackthecart/api/src/phase11_tallow_import.rs`, `hackthecart/api/tests/phase11_tallow_import_contract.rs`.
- Generated hash-checked local proof artifacts with `network_io=none`, `target_scope=fixture-only`, `transport_distribution.T4=0`, `browser_budget_used_count=0`, and HackTheCart side effects all false.
- Fixed exposed Tallow Search test-gate regressions so the full `cargo test -p tallow-search-api` required gate passes.

Final evidence:

- `python3 scripts/phase1_smoke_ladder.py --skip-build --skip-targeted-tests` passed: `pass=14 warn=0 fail=0`.
- `cd tallow-search && cargo test -p tallow-search-api` passed; Phase 11 route-mix contract test passed: `4 passed`.
- `cd hackthecart && cargo test -p hackthecart-api` passed; Phase 11 import contract test passed: `3 passed`.
- Artifact manifest/integrity check passed for 8 files; route hash `8ed1cb7bb599d2568e2cfaa2933a110f7bf4d0e3c9d9ec2fe42f0214be9f8f59`.
- Final independent QA verdict: PASS.

Accepted boundary:

- Phase 11 closes BLK-017/BLK-018 for controlled local proving-ground proof only.
- Do not claim live external scraping/crawling, production Tallow Search readiness, production HackTheCart import readiness, production DB/search-index writes, all-sites/full-catalog rollout, real credentials/vault readiness, legal/compliance approval, deploy/release readiness, paid benchmark/API readiness, or Windows support from this checkpoint.

## Docs truth reconciliation checkpoint

Last updated: 2026-06-13 14:27 UTC

The Phase Autopilot processed `docs-truth-continuous` with the 10-agent report-only sweep, serial docs integration, required gates, and final independent QA. The phase is accepted for scoped docs truth reconciliation only.

Artifacts:

- Report directory: `docs/mega/docs-truth-reconciliation-10agent/`.
- Final integration report: `docs/mega/docs-truth-reconciliation-10agent/final-integration-report.md`.
- Final independent QA report: `docs/mega/docs-truth-reconciliation-10agent/final-independent-qa-report.md`.
- Refreshed docs contract map: `docs/mega/tallow-1000x-docs-contract-map.md`.

Implemented/accepted docs-truth scope:

- Refreshed the docs contract map with a 2026-06-13 truth boundary and accepted phase packets through Phase 11.
- Added top truth labels to `docs/MEGA_SCRAPER_ENGINE_RESEARCH.md`, `docs/TALLOW-CAPABILITIES.md`, and `docs/tallow-scraper-full-task-list.md`.
- Updated `docs/mega/phase-autopilot-runbook.md` so it no longer points future agents at stale accepted/pending phase state.

Final evidence:

- Truth-label probe passed.
- Status docs presence gate passed.
- `python3 scripts/phase1_smoke_ladder.py --skip-build --skip-targeted-tests` passed: `pass=14 warn=0 fail=0`.
- Final independent QA verdict: PASS.

Accepted boundary:

- BLK-019 is closed for the scoped docs-truth baseline.
- Do not claim production/live scraper readiness, live browser fallback, all-sites rollout, real credentials/vault readiness, legal/compliance approval, paid/live benchmark superiority, deploy/release readiness, or Windows support from this checkpoint.

## Phase A checkpoint hygiene package

Last updated: 2026-06-13 15:24 UTC

Aamir requested the lean post-autopilot roadmap. Phase A is complete for safe packaging/checkpoint hygiene without broad commit/stash or unrelated dirty-worktree cleanup.

Artifacts:

- Phase A report: `docs/mega/phaseA-checkpoint-hygiene/phaseA-checkpoint-report.md`.
- Accepted baseline hash manifest: `artifacts/phaseA/accepted-baseline-checkpoint-20260613/accepted-baseline-manifest.json`.
- Accepted baseline bundle: `artifacts/phaseA/accepted-baseline-checkpoint-20260613/nixe-tallow-accepted-baseline-20260613.tar.gz`.

Final evidence:

- Package manifest integrity check passed.
- Tarball member check passed.
- `git diff --check` was clean.
- Phase 1 smoke remained green from the safe-all checkpoint: `pass=14 warn=0 fail=0`.

Accepted boundary:

- Phase A is packaging/checkpoint hygiene only; it does not claim production/live scraper readiness, live browser fallback, broad repository cleanup, or a release/deploy.

## Phase B runtime/stdlib parity checkpoint

Last updated: 2026-06-13 15:48 UTC

Phase B is complete for a focused scraper-critical runtime/stdlib parity slice, not a full stdlib rewrite.

Artifacts:

- Phase B report: `docs/mega/phaseB-runtime-stdlib-parity/phaseB-runtime-stdlib-parity-report.md`.
- Stdlib surface manifest: `artifacts/phaseB/runtime-stdlib-parity/stdlib_surface_manifest.json`.
- Contract validation report: `artifacts/phaseB/runtime-stdlib-parity/contract-validation-report.json`.
- Machine-readable summary: `artifacts/phaseB/runtime-stdlib-parity/phaseB-runtime-stdlib-parity-summary.json`.

Implemented Phase B scope:

- `src/stdlib/http.rs`: runtime `Response` values now include the declared `time_ms` field for `get`, `post`, `put`, and `delete` responses.
- `src/stdlib/html.rs`: `HtmlDocument` dispatch now implements declared `select_one`, `title`, and `links` helpers.
- `src/stdlib/html.rs`: `HtmlElement` dispatch now implements declared `inner_html`, `outer_html`, `has_attr`, and `id` helpers.
- `src/stdlib/html.rs`: `attr`/`id`/`has_attr`/`classes` inspect the selected element rather than descendants, and `inner_html` returns only selected-element children.

Final evidence:

- RED tests reproduced the prior drift: HTTP lacked `time_ms`; HTML lacked declared helper dispatch methods.
- Independent review initially found two semantic HTML bugs; both were fixed before closure: `inner_html` no longer returns the selected element wrapper, and attribute helpers no longer read descendant attributes.
- `cargo test --lib stdlib::html::tests::test_html_declared -- --nocapture` passed: 2 passed.
- `cargo test --lib stdlib::html::tests::test_html_element_helpers_do_not_read_descendant_attrs -- --nocapture` passed: 1 passed.
- `cargo test --lib stdlib::http::tests::response_value_includes_declared_time_ms_field -- --nocapture` passed.
- `cargo test --test stdlib_dispatch -- --nocapture` passed: 17 passed.
- `cargo check` passed.
- `python3 scripts/phase1_smoke_ladder.py --skip-build --skip-targeted-tests` passed: `pass=14 warn=0 fail=0`.
- `python3 scripts/generate_stdlib_surface_manifest.py --output artifacts/phaseB/runtime-stdlib-parity/stdlib_surface_manifest.json` passed: `modules=43 aligned=20 open_gaps=13`.
- `python3 scripts/validate_tallow_contracts.py --stdlib-surface-manifest artifacts/phaseB/runtime-stdlib-parity/stdlib_surface_manifest.json --report-path artifacts/phaseB/runtime-stdlib-parity/contract-validation-report.json` passed.
- Scoped `git diff --check` was clean.

Accepted boundary:

- Phase B closes only the focused HTTP/HTML parity slices above.
- The generated stdlib surface manifest still reports open gaps: `modules=43 aligned=20 open_gaps=13`.
- Remaining known non-blocking drift includes full `stdlib/html.tl` helper parity outside this slice and the existing HTTP `Response.body` declaration/runtime type mismatch.
- Do not claim live external scraping/crawling, production browser fallback, real credential/vault integration, destructive retention purge, paid benchmark/API comparison, deploy/release, or Windows support from this checkpoint.

## Phase B2 runtime/stdlib parity follow-up

Last updated: 2026-06-13 16:40 UTC

Phase B2 is complete for a focused follow-up parity slice after Phase B. It is still local/offline/runtime parity hardening, not live production crawling.

Artifacts:

- Phase B2 report: `docs/mega/phaseB2-runtime-stdlib-parity/phaseB2-runtime-stdlib-parity-report.md`.
- Machine-readable summary: `docs/mega/phaseB2-runtime-stdlib-parity/phaseB2-runtime-stdlib-parity-summary.json`.
- Stdlib surface manifest: `artifacts/phaseB2/runtime-stdlib-parity/stdlib_surface_manifest.json`.
- Contract validation report: `artifacts/phaseB2/runtime-stdlib-parity/contract-validation-report.json`.

Implemented Phase B2 scope:

- `src/stdlib/html.rs`: implements declared `html.parse_bytes`, `HtmlElement.select`, `HtmlElement.parent`, `HtmlElement.children`, and `HtmlElement.attrs` runtime behavior.
- `src/stdlib/http.rs`: `Response.body` is represented as `Bytes` for scoped runtime constructors, with `Response.text()` and `Response.json()` helpers for textual/JSON access.
- `src/stdlib/mod.rs`: top-level stdlib method dispatch now routes `Response` methods through HTTP dispatch.
- `src/interp.rs`: scoped interpreter `Response` constructors and the legacy `http_response_ok` test were updated for byte-body semantics.
- `src/stdlib/net.rs`: only Response body-type alignment hunks are in Phase B2 scope; the file also contains large unrelated dirty churn that should not be swept into the B2 commit.

Final evidence:

- `cargo test --lib interp::tests::http_response_ok -- --nocapture` passed.
- `cargo test --lib stdlib::http::tests::response_value_uses_declared_bytes_body_and_text_methods -- --nocapture` passed.
- `cargo test --lib stdlib::html::tests::test_html_b2_declared_parse_bytes_and_element_navigation_helpers -- --nocapture` passed.
- `cargo test --test stdlib_dispatch -- --nocapture` passed: 17 passed.
- `cargo check` passed before the final test-only expectation update; focused tests recompiled after that update.
- `python3 scripts/generate_stdlib_surface_manifest.py --output artifacts/phaseB2/runtime-stdlib-parity/stdlib_surface_manifest.json` passed: `modules=43 aligned=20 open_gaps=13`.
- `python3 scripts/validate_tallow_contracts.py --stdlib-surface-manifest artifacts/phaseB2/runtime-stdlib-parity/stdlib_surface_manifest.json --report-path artifacts/phaseB2/runtime-stdlib-parity/contract-validation-report.json` passed.
- `python3 scripts/phase1_smoke_ladder.py --skip-build --skip-targeted-tests` passed: `pass=14 warn=0 fail=0`.
- Scoped `git diff --check` was clean.
- Exact staged-tree temporary worktree verification was attempted, but current `HEAD` without unrelated dirty workspace changes does not compile due pre-existing/unscoped compile dependencies outside Phase B2; Phase B2 verification is therefore grounded in the live working tree gates above and a narrowly staged B2 commit.

Accepted boundary:

- Phase B2 does not claim full stdlib parity; manifest still reports open gaps.
- Phase B2 does not claim live network/browser proof, real vault/secrets integration, destructive retention, deploy/release, or Windows support.

## Current handoff

Last updated: 2026-06-13 16:40 UTC

- Linux/CachyOS Phase 1 remains accepted; keep the Phase 1 smoke ladder green as regression protection.
- Phase 2 is accepted for contract/local-native scope; use `docs/mega/phase2-completion-10agent/final-integration-report.md` and `docs/mega/phase2-completion-10agent/final-independent-qa-report.md` as the authoritative Phase 2 acceptance packet.
- Phase 3 is accepted for browser stdlib facade/contract metadata plus CDP pipe/fallback fail-closed boundaries; use `docs/mega/phase3-browser-contracts-10agent/final-integration-report.md` and `docs/mega/phase3-browser-contracts-10agent/final-independent-qa-report.md` as the authoritative Phase 3 acceptance packet.
- Phase 4 is accepted for local/non-live browser fallback planner/service semantics; use `docs/mega/phase4-browser-fallback-service-10agent/final-integration-report.md` and `docs/mega/phase4-browser-fallback-service-10agent/final-independent-qa-report.md` as the authoritative Phase 4 acceptance packet.
- Phase 5 is accepted for local/mock schema-defined extraction row production, validation, quarantine, and artifact proof; use `docs/mega/phase5-extraction-rows-10agent/final-integration-report.md` and `docs/mega/phase5-extraction-rows-10agent/final-independent-qa-report.md` as the authoritative Phase 5 acceptance packet.
- Phase 6 is accepted for local durable queue scheduler proof; use `docs/mega/phase6-adaptive-scheduler-10agent/final-integration-report.md` and `docs/mega/phase6-adaptive-scheduler-10agent/final-independent-qa-report.md` as the authoritative Phase 6 acceptance packet.
- Phase 7 is accepted for local artifact/replay/metrics proof; use `docs/mega/phase7-artifacts-replay-observability-10agent/final-integration-report.md` and `docs/mega/phase7-artifacts-replay-observability-10agent/final-independent-qa-report.md` as the authoritative Phase 7 acceptance packet.
- Phase 9 is accepted for local/no-secret compliance gate proof; use `docs/mega/phase9-compliance-vault-retention-10agent/final-integration-report.md` and `docs/mega/phase9-compliance-vault-retention-10agent/final-independent-qa-report.md` as the authoritative Phase 9 acceptance packet.
- Phase 10 is accepted for local/offline benchmark protocol tooling and Firecrawl fixture-comparison scaffolding; use `docs/mega/phase10-benchmarks-firecrawl-10agent/final-integration-report.md` and `docs/mega/phase10-benchmarks-firecrawl-10agent/final-independent-qa-report.md` as the authoritative Phase 10 acceptance packet.
- Phase 11 is accepted for controlled local Tallow Search route-mix and HackTheCart import proof; use `docs/mega/phase11-proving-grounds-10agent/final-integration-report.md` and `docs/mega/phase11-proving-grounds-10agent/final-independent-qa-report.md` as the authoritative Phase 11 acceptance packet.
- `docs-truth-continuous` is accepted for BLK-019 docs truth reconciliation; use `docs/mega/docs-truth-reconciliation-10agent/final-integration-report.md` and `docs/mega/docs-truth-reconciliation-10agent/final-independent-qa-report.md` as the authoritative acceptance packet.
- Phase A checkpoint hygiene is complete; use `docs/mega/phaseA-checkpoint-hygiene/phaseA-checkpoint-report.md` and `artifacts/phaseA/accepted-baseline-checkpoint-20260613/accepted-baseline-manifest.json` as the packaging/checkpoint packet.
- Phase B runtime/stdlib parity hardening is complete for the focused HTTP/HTML slice; use `docs/mega/phaseB-runtime-stdlib-parity/phaseB-runtime-stdlib-parity-report.md` and `artifacts/phaseB/runtime-stdlib-parity/phaseB-runtime-stdlib-parity-summary.json` as the authoritative packet.
- Phase B2 runtime/stdlib parity follow-up is complete for `html.parse_bytes`, element navigation/attrs helpers, and HTTP `Response.body` bytes/text/json parity; use `docs/mega/phaseB2-runtime-stdlib-parity/phaseB2-runtime-stdlib-parity-report.md` and `docs/mega/phaseB2-runtime-stdlib-parity/phaseB2-runtime-stdlib-parity-summary.json` as the authoritative packet.
- The next autopilot tick should read `.hermes/phase-autopilot.yaml`; as of this checkpoint there are no remaining `status: pending` phases.
- Keep all future broad Nixe/Tallow work synchronized with this project memory file plus the blocker register, execution log, capability matrix, system map, and `.hermes/phase-autopilot.yaml`.
- Phase Autopilot remains configured for one pending phase per tick via `.hermes/phase-autopilot.yaml`, `.hermes/prompts/nixe-phase-autopilot.md`, and `docs/mega/phase-autopilot-runbook.md`. Do not create or update cron jobs from inside an autopilot tick.

Do not jump directly into low-level io_uring/SIMD/distributed work until runtime, contracts, and benchmarks are stable.

## 2026-09-05 checkpoint — Aug/Sep audits + multi-wave upgrade (C1 docs wave)

Last updated: 2026-09-05 (appended by the C1 docs wave; all prior sections preserved verbatim). Tree is
intentionally dirty; all Aug/Sep work is uncommitted on master (HEAD bf505a8, 2026-08-18; 796 porcelain
entries per CAP10).

### Audits since the June baseline
- **2026-08-13 ground-truth audit** — `docs/mega/tallow-1000x-upgrade-2026/GROUND-TRUTH.md` (+ 10 subsystem
  reports in the same dir): 10 read-only agents; verdict "far more real than the 'mostly stubbed' assumption";
  REAL/STUB/ORPHANED/GATED map per subsystem; zero todo!/unimplemented! in OSINT stdlib; JIT + PQC flagged
  real-but-dead; SM2 = Ed25519 stand-in STUB.
- **2026-08-18 P0 actual-state audit** — `docs/mega/tallow-p0-audit-actual-state-2026-08-18.md`: verified
  sticky-session + Tor-fingerprint skill claims already fixed; http2-fingerprint = deliberate design;
  corrected P0 list = interpreter stack overflow (VM trampoline) P0, TrafficShaper wiring P1,
  http2-fingerprint decision P1. Supersedes skill line refs where stale.

### 2026-09-04 stdlib additions + roadmap
- `recordlink`/`sourcegrade`/`geocode` native modules + `.tl` decls + dispatch + typeck wired (26 tests green).
- `artifacts/tallow/roadmap-2026-09.md` — 10 ranked items; #1 = .tl namespace-case gap (now fixed, see below).

### 2026-09-05 multi-wave upgrade (reports under /home/aamir/nixe-upgrade-2026-09/ and /home/aamir/nixe-audit-2026-09/)
- **Wave 1:** A1 namespace-case fix — lowercase `is_registered_module` fallback arm `src/interp.rs:2000-2005` +
  W0102 suppression `src/typeck.rs:1717` + regression tests (capitalized spellings now reachable). A2
  `tallow.provenance` collection provenance/grading module (`src/stdlib/provenance.rs`, 22/22 tests). A3
  `tallow.entity` record-linkage module (`entity.rs`, 12/12). A4 `tallow doctor --capabilities json|text`
  classifier (src/main.rs, `capabilities_report_tests`); A4FIX fixed its probe ICE (algos.rs zero-arg guard)
  and in-process hang (static-only default, guarded `--probe` opt-in; CLI 2.5s, 105 modules).
- **Wave 2:** A5 Tor egress — managed-Tor control-port auth fix (instance data-dir cookie) + real circuit
  rotation (SIGNAL NEWNYM, live-proven against /tmp/tor_data); A6 per-call egress/stealth map arg on
  `BrowserPool.create`/`Page.goto_antibot` (43 pool tests); A8 `jobs` stdlib module stage 1 (13 tests,
  ScheduleStore-backed, max-concurrency caps incl. per-job max_parallel); S5 vault PQC-hybrid REAL at rest
  (`.twv` v2 when `pqc_enabled`, `src/vault/db.rs`, 170 vault tests); S6 signaling client real TCP transport
  (10/10); SEC1 honesty sweep S1-S4 (gama_api brute-force gated, Tpm.seal no plaintext echo, copy_engine real fs
  engine, agent Playbook.execute honest dispatch).
- **Wave 3 (in flight at checkpoint):** browser glue (CDP form arms, Antibot.resolve, relaunch stealth/egress),
  reliability (retry_intelligence wiring, delta-crawl consumer, benches), browser-core (viewport restore, CDP pipe).
- **Wave 4 (in flight):** CLI/daemon/audit truth (job contract, .tl drift checker, legal.rs backend, advisory
  feed, CLI --max-concurrent) + docs/CI truth (this file, ci-full.yml, scripts/INDEX.md, self-host counts).
- Master ledger: `/home/aamir/nixe-audit-2026-09/MASTER-GAPS-2026-09-05.md` (S/B/C items + roadmap wave
  status). Blocker register 2026-09-05 appendix + capability-matrix live-truth annotation + this checkpoint
  = C1 closure. CI + hygiene work = C2/C6 (ci-full.yml, scripts/INDEX.md, self-host README counts).

### Verification honesty
- Checkpoint test counts are as-reported by wave agents (verified spot-checks by parent: jobs 13, vault 170,
  pool 43, gama_api 6, algos 4, capabilities 25+15). Full-suite cargo test --lib still has a pre-existing hang;
  use targeted module filters. No live/production claims added.
