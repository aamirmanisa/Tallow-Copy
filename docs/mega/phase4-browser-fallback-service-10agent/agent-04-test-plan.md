# Agent 04 — Phase 4 Browser Fallback Service TDD Test Plan and Regression Design

**Repo:** `/mnt/Personal/Nixe`  
**Phase:** `phase4-browser-fallback-service`  
**Agent:** 04 report-only TDD/regression design  
**Scope:** local/non-live planner/service boundary proof only  
**Report path:** `docs/mega/phase4-browser-fallback-service-10agent/agent-04-test-plan.md`

## Verdict

Phase 4 should be driven by RED tests that prove a **reason-coded, budgeted, fail-closed browser fallback planner/service boundary** without live browser launch, external scraping, HAR/screenshot/DOM capture, secrets/cookies, or production policy choices.

The smallest truthful GREEN target is **not** a production browser fallback runtime. It is a local/non-live fallback service boundary that:

1. routes fallback requests with stable reason codes;
2. refuses or downgrades when budget/domain caps are exhausted;
3. emits artifact-policy hook statuses without capturing HAR/screenshots/DOM by default;
4. refuses live launch and live external I/O by default;
5. preserves Phase 3 pipe fail-closed behavior; and
6. leaves a clear seam for a later approved live/browser executor.

## Existing baseline inspected

- `scripts/run_tallow_request_plan.py` currently rejects `browser_fallback.mode` other than absent/`never` with `unsupported_browser_fallback` before network I/O.
- `tests/test_phase2_request_plan_runner.py` already covers browser/auth/HAR fail-closed behavior, external-network default blocking, live-policy preflight zero-I/O behavior, retry, and local loopback HTTP execution.
- `src/stdlib/browser.rs`, `stdlib/browser.tl`, and `tests/browser_contracts.rs` provide the Phase 3 non-live browser contract facade and pipe/fallback boundary metadata.
- `src/browser/process.rs` rejects `BrowserConfig.use_pipe=true` before spawning Chrome.
- `src/browser/route_model.rs` already has route transport classes, route reasons, fallback-chain tags, and budget guardrails, but it is a generic route model rather than a Phase 4 browser fallback service boundary.
- Current docs/memory explicitly say Phase 3 is only contract/facade + fail-closed boundary; Phase 4 is pending.

## Recommended test files

### Rust integration tests

1. `tests/browser_fallback_service.rs`
   - Main Phase 4 RED/GREEN integration test file.
   - Uses only fake/local planner inputs and fake executor implementations.
   - Must not launch Chrome or call external URLs.

2. `tests/browser_fallback_artifact_policy.rs`
   - Focused tests for screenshot/HAR/DOM/body artifact hook statuses.
   - Validates that capture defaults to policy-skipped/refused and that manifests contain statuses only, not live artifacts.

3. Extend `tests/browser_contracts.rs`
   - Add Phase 4 stdlib facade assertions only if `src/stdlib/browser.rs` is extended with Phase 4 metadata such as `browser_fallback_service_status` or `browser_fallback_reason_catalog`.

### Rust unit tests

Add `#[cfg(test)]` modules in the new/modified Phase 4 service files under `src/browser/**`, preferably:

- `src/browser/fallback.rs` or `src/browser/fallback_service.rs`
- `src/browser/fallback_policy.rs`
- `src/browser/fallback_artifacts.rs`

Recommended unit groups:

- `reason_codes_are_stable_and_serializable`
- `planner_never_launches_browser`
- `budget_exhaustion_is_refusal_not_best_effort_launch`
- `artifact_policy_statuses_do_not_capture_by_default`
- `pipe_transport_is_rejected_before_executor`

### Optional Python/script tests

Only if Phase 4 adds a scoped helper under the allowed script naming pattern, for example `scripts/browser_fallback_plan_probe.py` or `scripts/run_browser_fallback_plan.py`:

- `tests/test_browser_fallback_service.py`

Do **not** edit `scripts/run_tallow_request_plan.py` in Phase 4 unless the integration owner confirms it is in-scope; the current phase allowed script scope is `scripts/*browser*` and `scripts/*fallback*`.

## RED/GREEN probe matrix

| Probe | Recommended test | Initial RED expectation | GREEN acceptance |
|---|---|---|---|
| Reason-coded routing to candidate browser fallback | `tests/browser_fallback_service.rs::reasoned_js_requirement_builds_browser_candidate_without_launch` | No Phase 4 planner/service API exists, or route lacks stable reason code. | Planner returns `status="planned"`, `reason_codes` includes `requires_javascript` or `http_static_insufficient_requires_js`, `transport="browser"/T4`, `browser_launched=false`. |
| Missing/unsupported reason refuses fallback | `reasoned_fallback_requires_allowed_reason_code` | Existing metadata accepts arbitrary reason or no reason. | `status="refused"`, code `missing_browser_fallback_reason` or `unsupported_browser_fallback_reason`, `executor_invocations=0`. |
| `mode=never` fail-closed | `mode_never_refuses_even_when_js_required` | Existing planner may ignore mode. | Refusal code `browser_fallback_disabled`, no HTTP escalation to live browser. |
| Domain fallback budget exhausted | `max_fallbacks_per_domain_zero_refuses_before_executor` | No domain budget tracking. | Refusal code `fallback_budget_exhausted`, budget fields show `remaining=0`, `executor_invocations=0`. |
| Cost budget exceeded | `cost_budget_below_browser_floor_refuses_or_downgrades_with_reason` | Existing route budget only generic. | `budget_within_cap=false`, guardrail code `browser_fallback_budget_exceeded`, no launch. |
| Artifact policy hooks: never | `artifact_policy_never_records_skipped_statuses` | No hook statuses. | `screenshots.status="skipped_by_policy"`, `har.status="skipped_by_policy"`, `dom.status="not_captured"`, no files written. |
| Artifact policy hooks: requested but unsupported | `artifact_policy_always_har_refuses_capture_without_live_capture_gate` | Phase 2 rejected HAR globally; Phase 4 may over-claim. | Planner/service returns `artifact_policy.har.status="refused_requires_live_capture_gate"`; no HAR/screenshot/DOM file. |
| Live launch refusal | `live_browser_launch_refused_by_default_even_for_reasoned_fallback` | Existing browser launch API can launch if called. | Service refuses with `live_browser_launch_refused` unless a future explicit approval fixture is added; fake launcher call count remains 0. |
| External URL default refusal | `external_url_refused_in_local_scope_before_any_request` | Existing request-plan runner already does this; Phase 4 service must preserve it. | Refusal code `external_network_disabled`, no loopback or external request. |
| Pipe fail-closed carryover | `pipe_transport_request_refused_before_browser_spawn` | Phase 3 has this, Phase 4 must not regress. | Code `pipe_transport_unsupported`, no executor call; existing `browser_process_rejects_pipe_before_spawning_chrome` remains green. |
| No live I/O by default | `default_service_mode_is_plan_only_no_live_io` | Risk of calling `BrowserProcess::launch` or network by default. | Fake executor/network counters remain zero; report says `execution_mode="plan_only"` or `"mock"`. |

## Detailed TDD design

### 1. Reason-code catalog

Define a closed enum/string catalog and test it before implementation. Suggested stable codes:

- `browser_fallback_disabled`
- `missing_browser_fallback_reason`
- `unsupported_browser_fallback_reason`
- `requires_javascript`
- `http_static_insufficient_requires_js`
- `rendered_http_insufficient`
- `fallback_budget_exhausted`
- `browser_fallback_budget_exceeded`
- `external_network_disabled`
- `live_execution_disabled`
- `live_browser_launch_refused`
- `pipe_transport_unsupported`
- `artifact_capture_skipped_by_policy`
- `artifact_capture_refused_requires_live_gate`

RED assertion shape:

```rust
assert_eq!(decision.status, BrowserFallbackStatus::Planned);
assert!(decision.reason_codes.contains(&BrowserFallbackReasonCode::RequiresJavascript));
assert_eq!(decision.observability.reason_code, "requires_javascript");
assert_eq!(decision.browser_launched, false);
```

GREEN requirement: every refusal/planned path emits both machine code and human-readable detail. Avoid free-form-only reasons.

### 2. Planner/service boundary

Use separate tests for planner and service:

- Planner: pure function, no I/O, accepts request metadata, policy, budget state, route context, and artifact policy.
- Service: accepts a plan and an injected executor trait/fake, but defaults to plan-only/mock and refuses live launch.

Acceptance invariants:

```rust
assert_eq!(fake_launcher.calls(), 0);
assert_eq!(fake_network.calls(), 0);
assert_eq!(result.browser_launched, false);
assert!(matches!(result.execution_mode, PlanOnly | MockRenderedFixture));
```

### 3. Budget tests

Budget tests should cover at least two dimensions:

- per-domain count budget: `max_fallbacks_per_domain` from request-plan/target metadata;
- cost budget: micro-USD or phase-local unit matching `RouteBudgetClass` conventions.

Required assertions:

```rust
assert_eq!(decision.status, BrowserFallbackStatus::Refused);
assert_eq!(decision.refusal_code, Some(BrowserFallbackReasonCode::FallbackBudgetExhausted));
assert_eq!(decision.budget.remaining_fallbacks_for_domain, 0);
assert!(!decision.budget.within_cap);
assert_eq!(fake_executor.calls(), 0);
```

Do not allow a budget-exhausted path to attempt a live browser and then report failure afterward.

### 4. Artifact-policy hook statuses

Phase 4 should prove hooks and statuses only, not real capture. Suggested model:

```json
{
  "artifact_policy": {
    "body": {"status":"redacted_capture_allowed"},
    "screenshots": {"status":"skipped_by_policy"},
    "har": {"status":"refused_requires_live_capture_gate"},
    "dom_snapshot": {"status":"not_captured_non_live_phase4"}
  }
}
```

RED/GREEN assertions:

- `screenshots=never` => `skipped_by_policy`
- `har=never` => `skipped_by_policy`
- `screenshots=always` or `har=always` in local/non-live mode => `refused_requires_live_capture_gate`
- no `.png`, `.har`, or raw DOM file paths appear in the artifact manifest
- artifact manifest redaction status remains `redacted`/`none`, never `raw_live_capture`

### 5. Live-launch refusal

Add a test that would fail if implementation calls `BrowserProcess::launch` directly instead of an injected fake/refusal gate.

Recommended pattern:

```rust
struct PanicLauncher;
impl BrowserFallbackLauncher for PanicLauncher {
    fn launch(&self, _: &BrowserFallbackLaunchRequest) -> Result<_, _> {
        panic!("live launch must not be attempted in default Phase 4 tests");
    }
}
```

The service should return a refusal before the panic launcher can be called.

### 6. Pipe fail-closed carryover

Keep the existing Phase 3 cargo test as a required regression and add a Phase 4 service-level test:

```rust
let request = fallback_request_with_transport(BrowserTransport::Pipe);
let result = service.plan(request, policy);
assert_eq!(result.status, Refused);
assert_eq!(result.refusal_code, Some(PipeTransportUnsupported));
assert_eq!(fake_launcher.calls(), 0);
```

This prevents Phase 4 from routing around the lower-level `BrowserProcess::launch(use_pipe=true)` guard.

### 7. No live I/O by default

Use both environment and URL tests:

- Explicitly unset `TALLOW_RUN_BROWSER_LIVE_TESTS` in cargo commands.
- Use external-looking URLs such as `https://example.com/needs-js` and require refusal in local scope.
- Use loopback URLs only for fake/mock/local HTTP probes.
- Never run `TALLOW_RUN_BROWSER_LIVE_TESTS=1` in Phase 4 report-only or default regression gates.

Required assertions:

```rust
assert_eq!(result.status, BrowserFallbackStatus::Refused);
assert_eq!(result.refusal_code, Some(BrowserFallbackReasonCode::ExternalNetworkDisabled));
assert_eq!(http_counter.requests(), 0);
assert_eq!(browser_launcher.calls(), 0);
```

## Recommended command ladder

### Initial RED commands

Run after adding tests but before implementation:

```bash
cargo test --test browser_fallback_service -- --nocapture
cargo test --test browser_fallback_artifact_policy -- --nocapture
cargo test browser_fallback --lib -- --nocapture
python3 -B -m unittest tests.test_browser_fallback_service -v
```

Expected RED: missing modules/types/functions or assertion failures for missing Phase 4 status fields. These failures should be recorded before implementation.

### Focused GREEN commands

```bash
env -u TALLOW_RUN_BROWSER_LIVE_TESTS cargo test --test browser_fallback_service -- --nocapture --test-threads=1
env -u TALLOW_RUN_BROWSER_LIVE_TESTS cargo test --test browser_fallback_artifact_policy -- --nocapture --test-threads=1
env -u TALLOW_RUN_BROWSER_LIVE_TESTS cargo test --test browser_contracts -- --nocapture
env -u TALLOW_RUN_BROWSER_LIVE_TESTS cargo test --test browser_flow_runtime_integration -- --nocapture --test-threads=1
cargo test browser_fallback --lib -- --nocapture
python3 -B -m unittest tests.test_browser_fallback_service -v
```

### Final regression gate

```bash
cargo check
python3 -B -m unittest tests.test_phase2_request_plan_runner -v
env -u TALLOW_RUN_BROWSER_LIVE_TESTS cargo test --test browser_contracts -- --nocapture
env -u TALLOW_RUN_BROWSER_LIVE_TESTS cargo test --test browser_flow_runtime_integration -- --nocapture --test-threads=1
python3 scripts/phase1_smoke_ladder.py --skip-build --skip-targeted-tests
```

## Commands run in this report-only pass

### 1. Scoped git status

Command:

```bash
git status --short docs/mega/phase4-browser-fallback-service-10agent/agent-04-test-plan.md src/browser src/stdlib/browser.rs stdlib/browser.tl scripts tests docs/browser-specs.md docs/operations .hermes/project-memory.md | sed -n '1,160p'
```

Output was limited to the first 160 lines by the command. Exact observed beginning:

```text
 M docs/browser-specs.md
 M src/browser/ab_detector.rs
 M src/browser/accessibility.rs
 M src/browser/adaptive_crawler.rs
 M src/browser/affiliate.rs
 M src/browser/ai_extract.rs
 M src/browser/antibot.rs
 M src/browser/auth.rs
 M src/browser/basket_optimizer.rs
 M src/browser/canary.rs
 M src/browser/captcha.rs
 M src/browser/cdp.rs
 M src/browser/circuit_breaker.rs
 M src/browser/compliance.rs
 M src/browser/config/browser_conf.rs
 M src/browser/config/loader.rs
 M src/browser/config/mod.rs
 M src/browser/config/stealth_conf.rs
 M src/browser/cookie_farm.rs
 M src/browser/crawl_queue.rs
 M src/browser/devices.rs
 M src/browser/distributed/coordinator.rs
 M src/browser/distributed/discovery.rs
 M src/browser/distributed/mod.rs
 M src/browser/distributed/registry.rs
 M src/browser/distributed/relay.rs
 M src/browser/distributed/scheduler.rs
 M src/browser/dlq.rs
 M src/browser/download.rs
 M src/browser/element.rs
 M src/browser/emulation.rs
 M src/browser/error.rs
 M src/browser/fingerprint_validator.rs
 M src/browser/frame.rs
 M src/browser/html_parser.rs
 M src/browser/http2_fingerprint.rs
 M src/browser/interaction.rs
 M src/browser/job_queue.rs
 M src/browser/markdown.rs
 M src/browser/ml/embeddings.rs
 M src/browser/ml/ml_matcher.rs
 M src/browser/ml/vector_store.rs
 M src/browser/mod.rs
 M src/browser/network.rs
 M src/browser/page.rs
 M src/browser/plugins.rs
 M src/browser/pool.rs
 M src/browser/price_history.rs
 M src/browser/privacy.rs
 M src/browser/process.rs
 M src/browser/product_matcher.rs
 M src/browser/provenance.rs
 M src/browser/proxy.rs
 M src/browser/quality_validator.rs
 M src/browser/ratelimit.rs
 M src/browser/recipe_parser.rs
 M src/browser/recording.rs
 M src/browser/resource_blocker.rs
 M src/browser/retry.rs
 M src/browser/robots.rs
 M src/browser/scheduler.rs
 M src/browser/schema_drift.rs
 M src/browser/search_engine.rs
 M src/browser/search_index.rs
 M src/browser/selector_chain.rs
 M src/browser/self_heal.rs
 M src/browser/session.rs
 M src/browser/shrinkflation.rs
 M src/browser/sitemap.rs
 M src/browser/smart_extract.rs
 M src/browser/snapshot_sampler.rs
 M src/browser/stealth.rs
 M src/browser/stealth_v2.rs
 M src/browser/structured_data.rs
 M src/browser/substitution.rs
 M src/browser/tor_stealth.rs
 M src/browser/trace.rs
 M src/browser/triangulation.rs
 M src/browser/typesense.rs
 M src/browser/visual.rs
 M src/browser/warmup.rs
 M src/browser/zip_rotation.rs
 M stdlib/browser.tl
 M tests/browser_codegen_integration.rs
 M tests/compiler_bench.rs
 M tests/fixtures/copy_dir.tl
 M tests/fixtures/copy_single.tl
 M tests/fixtures/filter_test.tl
 M tests/fixtures/stdlib_codegen_test.tl
 M tests/fuzz_safety.rs
 M tests/perf_binary_startup.rs
 M tests/perf_install.rs
 M tests/pkg_archive.rs
 M tests/pkg_cache.rs
 M tests/pkg_cli.rs
 M tests/pkg_import.rs
 M tests/pkg_lockfile.rs
 M tests/pkg_manifest.rs
 M tests/pkg_registry.rs
 M tests/pkg_resolver.rs
 M tests/stdlib_dispatch.rs
 M tests/stdlib_fs.rs
 M tests/stdlib_json.rs
 M tests/stdlib_math_env.rs
 M tests/stdlib_rand.rs
 M tests/stdlib_time_log.rs
?? .hermes/project-memory.md
?? docs/operations/
?? scripts/AGENTS.override.md
?? scripts/__pycache__/
?? scripts/alert_success_drop.ps1
?? scripts/analyze_route_distribution.ps1
?? scripts/apollo_turbo_max_parallel_graphql_json.tl
?? scripts/apollo_turbo_parallel_check.tl
?? scripts/benchmark_all_sites.ps1
?? scripts/benchmark_batch_http.tl
?? scripts/benchmark_compiler_parser.ps1
?? scripts/benchmark_copy_engine.ps1
?? scripts/benchmark_scaling_s0s1.ps1
?? scripts/build_domain_dashboard.ps1
?? scripts/build_phase7_baseline_uplift_evidence.ps1
?? scripts/build_phase8_expansion_evidence.ps1
?? scripts/build_scan_mega_rollup.ps1
?? scripts/build_site_profiles_mega_sheet.ps1
?? scripts/build_tallow_request_plan.py
?? scripts/check_tallow_search_policy.sh
?? scripts/classify_site_profiles.tl
?? scripts/codex/
?? scripts/collect_ci_required_checks.ps1
?? scripts/collect_release_signoff_gates.ps1
?? scripts/collect_release_signoff_gates.ps1
```

Interpretation: the worktree is already very dirty. I did not modify source/docs other than this assigned report.

### 2. Existing Phase 2 request-plan runner regression

Command:

```bash
python3 -B -m unittest tests.test_phase2_request_plan_runner -v
```

Exact output:

```text
test_dry_run_writes_report_without_hitting_local_server (tests.test_phase2_request_plan_runner.RequestPlanRunnerTests.test_dry_run_writes_report_without_hitting_local_server) ... ok
test_external_network_is_blocked_by_default_before_any_request (tests.test_phase2_request_plan_runner.RequestPlanRunnerTests.test_external_network_is_blocked_by_default_before_any_request) ... ok
test_extraction_schema_ref_fails_closed_until_extractor_is_wired (tests.test_phase2_request_plan_runner.RequestPlanRunnerTests.test_extraction_schema_ref_fails_closed_until_extractor_is_wired) ... ok
test_get_and_post_graphql_loopback_execution_records_semantics (tests.test_phase2_request_plan_runner.RequestPlanRunnerTests.test_get_and_post_graphql_loopback_execution_records_semantics) ... ok
test_live_policy_preflight_denylist_blocks_without_network_requests (tests.test_phase2_request_plan_runner.RequestPlanRunnerTests.test_live_policy_preflight_denylist_blocks_without_network_requests) ... ok
test_live_policy_preflight_passes_without_network_requests (tests.test_phase2_request_plan_runner.RequestPlanRunnerTests.test_live_policy_preflight_passes_without_network_requests) ... ok
test_retry_and_artifact_manifest_for_local_retryable_failure (tests.test_phase2_request_plan_runner.RequestPlanRunnerTests.test_retry_and_artifact_manifest_for_local_retryable_failure) ... ok
test_sensitive_literal_headers_fail_closed_and_snapshot_is_redacted (tests.test_phase2_request_plan_runner.RequestPlanRunnerTests.test_sensitive_literal_headers_fail_closed_and_snapshot_is_redacted) ... ok
test_unsupported_browser_auth_artifact_policy_fail_closed_without_requests (tests.test_phase2_request_plan_runner.RequestPlanRunnerTests.test_unsupported_browser_auth_artifact_policy_fail_closed_without_requests) ... ok

----------------------------------------------------------------------
Ran 9 tests in 4.674s

OK
```

Interpretation: the existing local-safe runner regression suite is green and already contains browser fallback fail-closed and no-live-I/O coverage that Phase 4 should preserve.

### 3. Existing Phase 3 browser contract regression

Command:

```bash
env -u TALLOW_RUN_BROWSER_LIVE_TESTS cargo test --test browser_contracts -- --nocapture
```

Output contained many pre-existing warnings from the dirty workspace. Exact terminal-reported result block:

```text
Running tests/browser_contracts.rs (target/debug/deps/browser_contracts-2f7a036f448e9d74)

running 4 tests
test browser_process_rejects_pipe_before_spawning_chrome ... ok
test stdlib_browser_facade_routes_contract_status ... ok
test stdlib_browser_facade_reports_pipe_fail_closed ... ok
test stdlib_browser_tl_declares_phase3_contract_facade ... ok

test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

Interpretation: Phase 3 facade and pipe fail-closed regressions remain green.

### 4. Existing non-live browser flow regression

Command:

```bash
env -u TALLOW_RUN_BROWSER_LIVE_TESTS cargo test --test browser_flow_runtime_integration -- --nocapture --test-threads=1
```

Output contained many pre-existing warnings from the dirty workspace. Exact terminal-reported result block:

```text
Running tests/browser_flow_runtime_integration.rs (target/debug/deps/browser_flow_runtime_integration-b56494589e67b158)

running 5 tests
test cdp_navigate_without_response_uses_event_fallback ... ok
test cdp_new_page_navigate_title_flow_tracks_goto_path ... ok
test cdp_timeout_diagnostics_include_method_session_and_id ... ok
test cdp_wrapped_target_message_flow_handles_nested_responses ... ok
test live_browser_launch_new_page_goto_title_data_url ... skipping live browser test; set TALLOW_RUN_BROWSER_LIVE_TESTS=1 to enable
ok

test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.42s
```

Interpretation: non-live browser-flow regression is green and live launch remains skipped by default.

## Phase 4 acceptance criteria for Agent 04 focus

Phase 4 should not be accepted from this perspective unless all of the following are true:

- RED evidence was captured for the new Phase 4 tests before implementation.
- GREEN evidence includes all recommended focused tests or equivalent coverage.
- No default test launches a live browser.
- No default test performs live external scraping/crawling.
- Browser fallback decisions include stable reason codes, not only prose.
- Budget refusals are fail-closed before executor/browser launch.
- Artifact-policy hooks report statuses without creating HAR/screenshot/DOM artifacts by default.
- Pipe transport remains unsupported/fail-closed.
- `tests.test_phase2_request_plan_runner`, `tests/browser_contracts.rs`, and non-live `tests/browser_flow_runtime_integration.rs` remain green.

## Issues and caveats

- The worktree is already very dirty, including many pre-existing modified/untracked files under `src/browser/**`, `tests/**`, `scripts/**`, docs, and `.hermes/project-memory.md`.
- Cargo emits numerous pre-existing warnings; they did not fail the focused tests run here.
- I did not implement tests or source changes; this is a report-only TDD/regression plan.
- I did not run live browser launch, live external scraping/crawling, HAR/screenshot/DOM capture, secret/cookie handling, deployment, destructive commands, or paid/Windows operations.
