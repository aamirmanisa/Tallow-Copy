# Tallow 1000x System Map

Date: 2026-06-11
Status: Phase 0/1 report-only batch integrated baseline

## Purpose

This document is the Phase 0 system map for the Tallow 1000x-class scraper, browser, and data automation upgrade. It records what exists now, where the implementation lives, what appears production-ready, and what must be upgraded before Tallow can be treated as a production platform rather than a powerful experimental stack.

This is not a replacement for the execution plan in `docs/plans/2026-05-31-tallow-1000x-scraper-upgrade.md`. It is the evidence map that should drive Phase 1 and keep later work from drifting into guesses.

## Phase 1 Status

Phase 1 bootstrap implementation is scoped to Linux/CachyOS, Aamir's target environment. Existing Windows diagnostic artifacts are retained as historical/non-target evidence, but they do not block the current upgrade unless Windows support is explicitly requested later. The Phase 0/1 report-only batch found Linux compile blocker BLK-020; follow-up passes fixed it and then closed the Linux/CachyOS doctor/smoke gate. `cargo check --locked`, `cargo build --locked --bin tallow`, targeted non-live browser/compiler tests, native `tallow doctor`, canonical binary launch, `examples/hello_simple.tl` check/run, and `tallow browser path` now pass from a fresh shell. See `docs/mega/phase1-linux-doctor-smoke-report.md`.

## Phase 0/1 Report Batch Integration

Integrated reports consumed from `docs/mega/phase0-agent-reports/`:

- Agent 01: compiler/runtime truth.
- Agent 02: stdlib truth.
- Agent 03: browser truth.
- Agent 04: scraper operations truth.
- Agent 05: self-host truth.
- Agent 06: doctor/toolchain truth.
- Agent 07: smoke ladder truth.
- Agent 08: capability status schema.
- Agent 09: execution log scaffold.

This integration is report-only. It does not convert source-present capabilities into runtime-verified capabilities when the reports show compile, launch, smoke, or live-browser verification did not run or failed before tests executed.

## Scope

Included:

- Root Tallow language, compiler, interpreter, codegen, runtime, stdlib, package, browser, scraper, transfer, policy, test, and benchmark surfaces.
- Self-hosted Tallow bootstrap compiler under `self-host/`, scoped as a prototype unless executable parity is proven.
- Scraper launch/config/artifact systems under `scripts/`, `configs/tallow/`, `schemas/tallow/`, `docs/operations/`, `docs/architecture/`, and `docs/qa/`.
- Product or consumer systems that can prove the upgraded scraper: `tallow-search/` and `hackthecart/`.
- `firecrawl-self-hosted/` as a vendored comparison baseline and possible fallback/reference service.

Excluded by default:

- Generated/noisy paths such as `target/`, `dist/`, `node_modules/`, `tmp/`, `artifacts/`, `.playwright-mcp/`, and cache directories.
- Auxiliary roots unless directly connected to the scraper/browser/data automation upgrade.

## Executive Baseline

Tallow already has a broad platform foundation:

- A Rust language/compiler/runtime stack with lexer, parser, AST, typechecker, policy passes, interpreter, codegen, runtime FFI, package manager, copy/transfer crates, and many tests.
- A large native browser subsystem under `src/browser` with CDP automation, page/session/pool control, adaptive/dual-mode crawling, extraction, network handling, stealth/fingerprint modules, queues, distributed pool concepts, observability, privacy, and compliance primitives.
- A rich stdlib declaration/runtime surface for HTTP, HTML, JSON, filesystem, process, env, time, regex, docs/export, transfer, crypto, OSINT, and browser contract declarations/facade metadata.
- A scraper operations layer with PowerShell launchers plus Phase 7 Linux-native local artifact/replay/metrics tools, Phase 10 local/offline benchmark protocol tooling, target manifests, policy validation, output conventions, run metrics, dashboard scripts, replay, validators, NDJSON/Parquet exporters, artifact bundles, and operator docs.
- Downstream proving grounds: Phase 11 has a controlled local Tallow Search route-mix artifact proof and a controlled local HackTheCart artifact-to-product import proof; live/production rollout remains gated.
- Firecrawl self-hosted as a mature API-shaped scraper baseline with Docker Compose, queues, Playwright service, OpenAPI, SDKs, load-test hooks, and a Phase 10 offline/mock comparison scaffold.

The current problem is not lack of ambition or code. The current problem is contract drift:

- Docs sometimes overstate implementation status.
- `.tl` stdlib declarations, Rust dispatch, interpreter inline behavior, generated docs, examples, and tests are not always synchronized; Phase 2/3 manifests now make the drift visible (`artifacts/phase3/stdlib_surface_manifest.json` reports `modules=43 aligned=20 open_gaps=13`).
- Browser capability now has a Phase 3 non-live contract/status facade in `src/stdlib/browser.rs`, but live browser launch, live external scraping, and production browser fallback remain unproven/human-gated.
- Phase 5 adds a local/mock schema-defined extraction-row path (`schemas/tallow/extraction-row.schema.json`, `scripts/validate_extraction_rows.py`, `SmartExtractor::extract_product_listing_row_from_html`, and `artifacts/phase5/extraction_rows/`), but live production extraction and external datasets remain unproven/human-gated.
- Phase 7 adds Linux-native local metrics/dashboard/dry-run replay/artifact-bundle proof (`scripts/extract_run_metrics.py`, `scripts/build_domain_dashboard.py`, `scripts/replay_failed_requests.py`, `scripts/package_artifact_bundle.py`, and `artifacts/phase7/local-artifacts-replay-observability/`). Phase 9 adds a local/no-secret compliance gate proof (`scripts/compliance_gate.py`, `schemas/tallow/compliance-gate-report.schema.json`, `tests/test_phase9_compliance_gate.py`, and `artifacts/phase9/local-no-secret-compliance-proof/`), but live replay, real vault/secret integration, destructive retention purge, production incident automation, and production compliance enforcement remain unproven/human-gated.
- Scraper scripts and docs contain a real production skeleton. Phase 10 now proves the local/offline benchmark artifact contract and fixture comparison scaffold, but live benchmark matrices, production launchers, and resource-bearing Firecrawl comparisons remain human-gated.
- Local Linux/CachyOS verification is restored for Phase 1: BLK-002, BLK-004, BLK-005, BLK-006, and BLK-020 are closed by the fresh-shell smoke/doctor pass. Live browser launch remains an explicit later/opt-in gate.

## Major Systems

| System | Role | Primary Paths | Current Status | Upgrade Interpretation |
| --- | --- | --- | --- | --- |
| Tallow compiler/language | Typed language front end, syntax, semantic analysis, policy annotations | `src/lexer.rs`, `src/parser.rs`, `src/ast.rs`, `src/typeck.rs`, `src/legal_pass.rs`, `src/privacy_pass.rs`, `tests/`, `examples/` | Source-present and broad; Linux root compile now passes | Re-run parser/typecheck/compiler-specific regression suites before promoting broader compiler claims to current runtime evidence. |
| Interpreter/runtime | Executes `.tl`, owns much stdlib behavior, bridges to runtime modules | `src/interp.rs`, `src/stdlib/mod.rs`, `src/runtime/` | Source-present, large, partial operational status | Audit dispatch parity and split scraper-critical contracts into smaller tested surfaces after compile green. |
| Native codegen/runtime FFI | Compiled execution path and native runtime ABI | `src/codegen.rs`, `src/runtime/`, `tests/browser_codegen_integration.rs` | Partial | Prove interpreted/compiled parity for HTTP, browser, extraction, and artifact APIs. |
| Stdlib data APIs | HTTP, HTML, JSON, FS, process, env, regex, time, docs/export, transfer, crypto, OSINT, browser metadata | `src/stdlib/`, `stdlib/`, `src/stdlib/browser.rs` | Broad but uneven; HTTP/HTML/JSON are partial due declaration/runtime drift; browser facade metadata is Phase 3 accepted | Keep using the stdlib surface manifest as a drift gate, then close remaining parity gaps in focused follow-up phases. |
| Browser system | CDP automation, page/session/pool, HTTP/browser routing, extraction, stealth, compliance, observability | `src/browser/`, `src/stdlib/browser.rs`, `stdlib/browser.tl`, `docs/browser-specs.md`, `artifacts/phase3/`, `artifacts/phase5/extraction_rows/` | Large and partially integrated; WebSocket CDP source is real; pipe transport is explicitly unsupported/fail-closed; non-live mock browser-flow and contract tests pass; Phase 5 local/mock extraction-row adapter and validator pass | Maintain the non-live contract facade and fail-closed pipe/fallback boundary; keep the schema-defined row path local/mock until later live/compliance gates approve production extraction. |
| Scraper operations | Launch/config/output/replay/metrics/compliance workflow | `scripts/*.ps1`, `scripts/*.tl`, `scripts/extract_run_metrics.py`, `scripts/build_domain_dashboard.py`, `scripts/replay_failed_requests.py`, `scripts/package_artifact_bundle.py`, `scripts/compliance_gate.py`, `scripts/benchmark_phase10_fixture.py`, `scripts/compare_tallow_firecrawl_offline.py`, `configs/tallow/`, `schemas/tallow/`, `docs/operations/`, `docs/architecture/`, `docs/qa/`, `artifacts/phase7/local-artifacts-replay-observability/`, `artifacts/phase9/local-no-secret-compliance-proof/`, `artifacts/phase10/` | Real but transitional; Phase 7 local artifact/replay/metrics proof, Phase 9 local/no-secret compliance gate proof, and Phase 10 local/offline benchmark protocol proof are accepted, production/live workflow still deferred | Promote one canonical path: manifest -> policy/compliance validation -> config -> planner -> canonical scheduler/queue -> validators/exporters/artifact bundles/benchmark reports, then gate live replay/real vault/retention/compliance/benchmark execution explicitly. |
| Tests and benchmarks | Regression, integration, browser protocol, copy, package, fuzz, perf, scraper benchmark evidence | `tests/`, `src/*` inline tests, `src/browser/*` inline tests, `docs/benchmarks/`, `scripts/benchmark_*.ps1`, `scripts/benchmark_phase10_fixture.py`, `scripts/compare_tallow_firecrawl_offline.py`, `tests/test_phase10_benchmark_protocol.py`, `scripts/phase1_smoke_ladder.py`, `artifacts/phase10/` | Strong code tests; Linux/CachyOS Phase 1 local verification passes; Phase 10 local/offline benchmark artifacts and fixture comparison are accepted | Keep Phase 1 smoke green, keep Phase 10 protocol artifacts hash-checkable, and require explicit human approval before live/large/paid benchmarks or Firecrawl service/API runs. |
| Tallow self-host compiler | Bootstrap compiler written in Tallow | `self-host/README.md`, `self-host/src/*.tl`, `self-host/tests/*.tl` | Partial/bootstrap prototype, not root parity | Add executable self-host smoke tests and keep claims scoped to lex/parse/typecheck/emit/link/run evidence. |
| Firecrawl self-hosted | Vendored scraping API baseline | `firecrawl-self-hosted/README.md`, `SELF_HOST.md`, `docker-compose.yaml`, `apps/api/`, `apps/playwright-service-ts/`, `apps/test-suite/`, `scripts/compare_tallow_firecrawl_offline.py`, `artifacts/phase10/local-fixture-comparison/` | Mature API baseline, vendor-like; Phase 10 adds offline/mock comparison scaffolding only, not live Firecrawl evidence | Use for future apples-to-apples scraper/API/queue/browser/SDK comparison only under explicit live/resource/secrets approval. Do not treat as core Tallow or claim hosted Firecrawl parity from the offline fixture proof. |
| Tallow Search | First execution/platform proving ground | `tallow-search/api/`, `tallow-search/config/site_registry.schema.json`, `tallow-search/docs/`, `tallow-search/web/`, `artifacts/phase11/controlled-local-proof/phase11-controlled-local-proof-001/tallow-search/route_mix_report.json` | Phase 11 controlled local route-mix proof accepted; live/all-sites rollout deferred | Use later approved gates for live external targets, production DB/index writes, route quality SLOs, and all-sites rollout. |
| HackTheCart | Second strict data-quality proving ground | `hackthecart/api/`, `hackthecart/schema/`, `hackthecart/config/`, `hackthecart/import/tallow/`, `hackthecart/web/`, `artifacts/phase11/controlled-local-proof/phase11-controlled-local-proof-001/hackthecart/tallow_import_preview.json` | Phase 11 controlled local import contract accepted; production import deferred | Use later approved gates for production import execution, search-index writes, full-catalog proof, and UI/API product rollout. |

## Root Tallow Stack

### Language And Compiler

Evidence:

- `src/lexer.rs`, `src/parser.rs`, `src/ast.rs`, `src/typeck.rs`
- `src/legal_pass.rs`, `src/privacy_pass.rs`, `src/safety_pass.rs`, `src/ai_act_pass.rs`, `src/sast_pass.rs`
- `tests/compiler_bench.rs`, `tests/fuzz_safety.rs`, package-manager tests, stdlib dispatch tests

Current read:

- Lexer/parser/typechecker are source-present and broad; Linux root compile now passes, but parser/typechecker-specific regression promotion still needs focused reruns.
- Policy/compliance passes exist and are important differentiators for Tallow.
- `src/main.rs`, `src/interp.rs`, and `src/codegen.rs` are very large, which increases regression risk.

Upgrade target:

- Preserve the language foundation.
- Make scraper/browser capabilities explicit language/runtime contracts instead of scattered behavior.
- Make legal/privacy policy enforcement a runtime run gate, not only a compile/check-time concept.

### Interpreter, Runtime, And Codegen

Evidence:

- `src/interp.rs`
- `src/stdlib/mod.rs`
- `src/codegen.rs`
- `src/runtime/`
- `tests/browser_codegen_integration.rs`

Current read:

- Interpreter and native stdlib dispatch are implemented.
- Some compiled stdlib behavior is stubbed or incomplete.
- Some stdlib behavior is inline in the interpreter instead of routed through `src/stdlib`.
- Compiled and interpreted paths need explicit parity for scraper-critical APIs.

Known risks:

- `http.post()` and broader HTTP behavior need stronger compiled/runtime verification.
- Codegen emits `tallow_fetch_method` for some HTTP methods, but Agent 01 found no matching runtime definition under `src/runtime/`.
- Async compiled support and runtime FFI need scraper-oriented smoke tests.
- Linux cargo verification can now execute after the BLK-020 fix; targeted non-live browser/compiler tests pass, while canonical binary/runtime parity remains a later gate.
- Windows binary failures are deferred/non-target unless Windows support is explicitly requested.

### Self-Hosted Bootstrap Compiler

Evidence:

- `self-host/README.md`
- `self-host/src/types.tl`, `lexer.tl`, `parser.tl`, `typeck.tl`, `codegen.tl`, `main.tl`, `stdlib.tl`
- `self-host/tests/*.tl`
- Agent 05 report

Current read:

- The self-host tree is a real Tallow-written bootstrap compiler with lexer, parser, type checker, LLVM IR emitter, CLI commands, and tests.
- It is a partial prototype, not root compiler/runtime/stdlib/pass parity.
- `self-host/README.md` is stale relative to source breadth and line counts.
- Local execution was not verified because `tallow` was not on PATH in the Agent 05 shell.

Upgrade target:

- Define self-host milestones as `lexes`, `parses`, `typechecks`, `emits IR`, `links`, and `runs correctly` instead of one parity claim.
- Add a reproducible self-host smoke ladder before using it as evidence for Tallow 1000x capability.

## Stdlib And Data Automation Surface

Evidence:

- `src/stdlib/http.rs`, `html.rs`, `json.rs`, `fs.rs`, `process.rs`, `env.rs`, `log.rs`, `regex.rs`, `time.rs`, `docs.rs`, `transfer.rs`, `crypto.rs`, `osint.rs`
- `stdlib/http.tl`, `html.tl`, `json.tl`, `fs.tl`, `browser.tl`, `transfer.tl`, `crypto.tl`, `osint.tl`
- `tests/stdlib_dispatch.rs`, `tests/stdlib_json.rs`

Current read:

- HTTP exists but is not yet production-scraper-grade, and Agent 02 found declaration/runtime response-shape drift.
- HTML/JSON primitives exist and can become the base of schema-first extraction, but Agent 02 found declared APIs missing/renamed relative to inspected runtime dispatch.
- Docs/export tooling is substantial and should become the reporting/export backend for scraper runs.
- Transfer/copy/crypto are broad and powerful but should remain infrastructure, not leak into the simple public scraper API.
- Generated API docs undercount large declaration files such as browser, transfer, crypto, net, and OSINT.

Main drift:

```text
stdlib/*.tl declarations
  != always equal to generated docs
  != always equal to src/stdlib/* dispatch
  != always equal to src/interp.rs inline behavior
  != always equal to tests/examples
```

Upgrade target:

- Phase 2/3 built `stdlib_surface_manifest.json` artifacts and a manifest validator path.
- Add conformance tests for declared/routed/documented APIs.
- Keep the new browser stdlib facade as the `stdlib/browser.tl` ↔ `src/browser` ↔ interpreter/status boundary while closing remaining stdlib parity gaps.

## Browser And Scraper Engine

Evidence:

- `src/browser/mod.rs`
- `src/browser/cdp.rs`, `process.rs`, `page.rs`, `element.rs`, `frame.rs`
- `src/browser/pool.rs`, `session.rs`, `devices.rs`, `emulation.rs`
- `src/browser/turbo_crawler.rs`, `adaptive_crawler.rs`, `dual_mode.rs`, `route_model.rs`, `router.rs`, `io_uring_http.rs`, `perf_engine.rs`
- `src/browser/smart_extract.rs`, `llm_extract.rs`, `structured_data.rs`, `html_parser.rs`, `selector_chain.rs`, `self_heal.rs`, `schema_drift.rs`
- `src/browser/network.rs`, `resource_blocker.rs`, `http2_fingerprint.rs`, `network_stealth.rs`
- `src/browser/compliance.rs`, `privacy.rs`, `observability.rs`, `robots.rs`, `ratelimit.rs`
- `tests/browser_flow_runtime_integration.rs`, `tests/browser_codegen_integration.rs`, `tests/browser_contracts.rs`, `tests/extraction_rows.rs`
- `tests/test_phase5_extraction_rows.py`
- `src/stdlib/browser.rs`, `stdlib/browser.tl`
- `schemas/tallow/extraction-row.schema.json`, `schemas/tallow/extraction-row-validation-report.schema.json`, `scripts/validate_extraction_rows.py`
- `artifacts/phase3/browser_surface_manifest.json`, `artifacts/phase3/browser_pipe_fallback_boundary_report.json`
- `artifacts/phase5/extraction_rows/artifact_manifest.json`

Current read:

- The browser system is real and large, not a toy wrapper.
- Mock CDP integration tests and browser contract facade tests pass for the non-live target after the BLK-020, CDP deadlock/infinite-loop, and Phase 3 browser facade/fail-closed work.
- Live browser proof is opt-in through `TALLOW_RUN_BROWSER_LIVE_TESTS=1` and was not run for Phase 3 acceptance.
- WebSocket CDP core is implemented in source; CDP pipe transport is deliberately unsupported/fail-closed and `use_pipe=true` is rejected before launch.
- `src/stdlib/browser.rs` now provides non-live browser contract metadata; production/live browser fallback readiness is not claimed.
- Phase 5 local/mock extraction-row proof is accepted: `SmartExtractor::extract_product_listing_row_from_html` emits schema-linked product-listing rows from in-memory fixtures, `scripts/validate_extraction_rows.py` validates confidence/null reasons/selector provenance/quarantine behavior, and `artifacts/phase5/extraction_rows/` is hash-checked. This is not live production extraction.
- Browser/browser-like capabilities include high-risk stealth/anti-bot areas that need governance and default-safe modes.

Upgrade target:

- Make HTTP-first routing the default speed path.
- Make browser fallback explicit, reason-coded, artifact-backed, and budgeted in a later live/human-approved phase.
- Capture HAR/screenshot/DOM artifacts only when policy allows and diagnostics require them.
- Add session reuse and cookie handoff only under compliant manifest rules.
- Turn extraction into schema-first output with confidence, null reasons, drift signals, and quarantine.

## Scraper Operations And Artifacts

Canonical current path:

```text
configs/tallow/targets.example.json
  -> scripts/policy_manifest_validate.ps1
  -> scripts/prepare_tallow_run_config.ps1
  -> scripts/inject_manifest_into_tl.ps1
  -> scripts/launch_tallow_parallel.ps1
  -> validators/exporters/replay/dashboard scripts
```

Key evidence:

- `scripts/launch_tallow_parallel.ps1`
- `scripts/prepare_tallow_run_config.ps1`
- `scripts/inject_manifest_into_tl.ps1`
- `scripts/policy_manifest_validate.ps1`
- `scripts/tallow_doctor.ps1`
- `scripts/validate_output_convention.ps1`
- `scripts/validate_output_schema.ps1`
- `scripts/validate_rows_strict.ps1`
- `scripts/export_run_ndjson.ps1`
- `scripts/export_run_parquet.ps1`
- `scripts/package_artifact_bundle.ps1`
- `scripts/extract_run_metrics.ps1`
- `scripts/build_domain_dashboard.ps1`
- `scripts/replay_failed_requests.ps1`
- `docs/architecture/output-convention.md`
- `docs/architecture/launch-report-schema.md`
- `docs/architecture/full-json-schema.md`
- `docs/architecture/artifact-bundle.md`
- `docs/operations/target-policy.md`
- `docs/operations/operator-checklist.md`

Current read:

- There is a real operations system here.
- Many scripts are useful and should be kept.
- Many `.tl` scripts are target-specific probes and should be migrated into fixtures, benchmarks, domain packages, or retired history.
- Target manifest schema is still partial for the final platform, but Phase 2 now has v2 object-target contracts, Linux-native normalization, request-plan generation, guarded legacy TL downgrade, and local/mock request-plan runtime proof.
- Target manifest schema and current PowerShell behavior disagree for object targets, method/payload, and per-domain header handling; `scripts/run_tallow_request_plan.py` bypasses the legacy TL path for a supported local/mock HTTP subset but is not yet the production launcher.
- The fixed launcher supports 10x/50x/100x-style operation, but there is no canonical 1000x orchestrator and current output does not emit the strict `v1.0.0` launch report/per-run `artifact_manifest.json` contract.
- Output docs and validators have naming/schema drift.

Upgrade target:

- Promote the current canonical path into a typed runner.
- Replace fixed `10x/50x/100x` presets for production with adaptive queue dispatch.
- Expand target manifests to include method, payload, GraphQL operation, parser strategy, extraction schema, browser fallback policy, output policy, retention, legal metadata, credentials, and replay behavior.
- Make artifact bundle layout the only production output contract.
- Make policy validation fail-closed in the run path instead of relying on manual pre-launch invocation.

## Tests, Benchmarks, And Verification

Evidence:

- `tests/` has about 23 Rust integration/perf/fuzz-safety files and about 230 explicit tests.
- Root `src/*.rs` contains substantial inline tests.
- `src/browser/*.rs` contains substantial inline tests.
- `docs/benchmarks/benchmark-protocol.md`
- `docs/benchmarks/benchmark-corpus.md`
- `docs/benchmarks/monthly-report-2026-04.md`
- `scripts/benchmark_batch_http.tl`
- `scripts/benchmark_phase10_fixture.py`
- `scripts/compare_tallow_firecrawl_offline.py`
- `tests/test_phase10_benchmark_protocol.py`
- `artifacts/phase10/local-fixture-comparison/artifact_manifest.json`
- `scripts/benchmark_all_sites.ps1`
- `scripts/benchmark_scaling_s0s1.ps1`
- `scripts/run_e2e_mock_targets.ps1`

Current read:

- Code-level test coverage is much deeper than it first appears.
- Browser protocol coverage has deterministic mock tests.
- Linux cargo test/check evidence is no longer blocked by BLK-020 after the Phase 1 fix; targeted non-live browser/compiler tests now pass, while broader benchmark/live-browser claims remain gated.
- Scraper benchmark docs are more mature than the legacy live/PowerShell benchmark scripts, but Phase 10 now adds a Linux-native local/offline protocol artifact generator and offline Firecrawl fixture comparator.
- A recorded April calibration had 10 parallel runs complete but 0 percent JSON/GraphQL success, so historical live-like benchmark signal proves launch mechanics more than extraction quality; Phase 10 fixture proof records validation pass/failure explicitly but does not claim live performance.

Upgrade target:

- Phase 1 must repair local verification before architecture changes.
- The accepted local/offline benchmark path produces the official protocol artifacts: `config.json`, `summary.json`, `kpi.csv`, `errors.csv`, `raw.jsonl`, and `system-metrics.json`.
- Future live/official benchmarks must report by workload class: static HTTP, API/GraphQL, JS/browser fallback, crawl/map, and structured extraction, and must remain human-gated for live/paid/resource-heavy execution.

## Firecrawl Self-Hosted Baseline

Evidence:

- `firecrawl-self-hosted/README.md`
- `firecrawl-self-hosted/SELF_HOST.md`
- `firecrawl-self-hosted/docker-compose.yaml`
- `firecrawl-self-hosted/apps/api/src/routes/v2.ts`
- `firecrawl-self-hosted/apps/api/src/controllers/v2/`
- `firecrawl-self-hosted/apps/playwright-service-ts/`
- `firecrawl-self-hosted/apps/api/openapi.json`
- `firecrawl-self-hosted/apps/test-suite/`

What it is:

- A vendored Firecrawl monorepo with Express/TypeScript API, queue workers, Playwright browser microservice, Redis, RabbitMQ, Postgres, SDKs, OpenAPI, tests, and load-test helpers.

Useful comparison dimensions:

- API product surface
- Versioned endpoints
- Docker Compose local deployment
- Queue/admin ergonomics
- Fetch vs Playwright fallback
- OpenAPI and SDK packaging
- Load-test and benchmark setup

Important limitation:

- Self-hosted Firecrawl does not include the hosted Fire-engine anti-blocking layer unless the operator wires external services. Treat it as a strong self-hosted API baseline, not a magic hosted-equivalent competitor.

## Tallow Search Proving Ground

Evidence:

- `tallow-search/api/src/db/postgres.rs`
- `tallow-search/config/site_registry.schema.json`
- `tallow-search/api/src/policy/mod.rs`
- `tallow-search/api/src/routes/execute.rs`
- `tallow-search/api/src/routes/search.rs`
- `tallow-search/web/src/lib/api.ts`
- `tallow-search/docs/zacks_canonical_schema.md`
- `tallow-search/docs/zacks_pipeline_runbook.md`

Why first:

- It is already shaped around scraper/browser execution.
- It has policy modes, T1/T2/T3/T4 transport classes, dual-mode routing, browser budget gates, artifacts, Meilisearch indexing, and `routing_distribution_report.json`.
- It has focused tests for policy routing, fallback escalation, concurrency, runtime wiring, and preset/level endpoints.

Accepted Phase 11 proving slice:

1. Generate a fixture-only route-mix report with `network_io=none`, `target_scope=fixture-only`, `transport_distribution.T4=0`, and `browser_budget_used_count=0`.
2. Validate and hash-check the route artifact under `artifacts/phase11/controlled-local-proof/phase11-controlled-local-proof-001/`.
3. Run `cargo test -p tallow-search-api`; the Phase 11 route-mix contract test passed with `4 passed`.
4. Keep live external targets, production DB/index writes, broad route-quality SLOs, and all-sites rollout gated for later approval.

## HackTheCart Proving Ground

Evidence:

- `hackthecart/AGENTS.md`
- `hackthecart/config/default_product_store_config.toml`
- `hackthecart/schema/postgres/01_canonical_product_pg.sql`
- `hackthecart/schema/postgres/25_pipeline_tables.sql`
- `hackthecart/schema/postgres/27_scraper_source_failures.sql`
- `hackthecart/pipeline_process.mjs`
- `hackthecart/import/tallow/price_crawler_common.tl`
- `hackthecart/import/tallow/fallback_scraper.tl`
- `hackthecart/import/tallow/store_sources.tl`
- `hackthecart/api/src/routes/search.rs`
- `hackthecart/web/src/components/SearchResults.svelte`

Why second:

- HackTheCart is the stronger product-data correctness proof.
- It will expose whether scraper output is trustworthy enough for product cards, price integrity, store breakdowns, equivalence groups, SNAP/allergen/department filters, and UI/API search.

Key caution:

- Multiple product shapes coexist: canonical Postgres schema, raw pipeline tables, `pipeline_process.mjs` docs, API result groups, and web card models. Phase 11 deliberately maps one fixture-only Tallow artifact into one import preview contract with strict validation, quarantine behavior, provenance hash linking, and no writes/remote calls.
- Production import execution, search-index writes, full-catalog proof, and UI/API product rollout remain later approved gates.

## Current Integration Model

```text
Target manifest
  -> policy validator
  -> route planner
  -> HTTP-first fetch
  -> browser fallback only when justified
  -> extraction schema registry
  -> row validation and quarantine
  -> artifact bundle and replay package
  -> metrics, dashboards, compliance report
  -> Tallow Search route proof
  -> HackTheCart data-quality proof
```

## Phase 1 Gate

Linux/CachyOS Phase 1 is closed. Regression gate:

1. Keep BLK-020 closed: `cargo check --locked` and targeted non-live browser/compiler tests stay green.
2. Keep Linux/CachyOS fresh-shell PATH/toolchain checks green for Rust, Cargo, Git, Node/npm, browser discovery, and the canonical Tallow binary.
3. Keep native `tallow doctor` green and writing `artifacts/doctor/tallow_doctor_report.json`.
4. Keep `scripts/phase1_smoke_ladder.py` green from a fresh shell, including `tallow --version`, `tallow version`, `tallow doctor`, `tallow check examples/hello_simple.tl`, `tallow run examples/hello_simple.tl`, browser discovery, locked Cargo checks, and targeted non-live browser/compiler tests.
5. Treat Windows `0xC0000135` and PowerShell execution-policy work as deferred/non-target unless Windows support is explicitly requested.
6. Do not promote live-browser, benchmark, or production scraper claims from this gate alone; those are later explicit gates.
