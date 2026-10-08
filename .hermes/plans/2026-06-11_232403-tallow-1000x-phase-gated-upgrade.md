# Tallow 1000x Phase-Gated Upgrade Implementation Plan

> **For Hermes:** Use subagent-driven-development skill to implement this plan task-by-task.

**Goal:** Turn Tallow/Nixe from a broad experimental language/runtime into a coherent, production-grade platform for high-throughput, privacy-safe, compliance-aware data automation and agent workflows.

**Architecture:** Use Superpowers-style phase-gated execution: contracts first, runtime stability second, implementation third, benchmarks last. Each phase has owned-file boundaries, explicit pre-flight/revision/abort gates, and a verification artifact before the next phase starts.

**Tech Stack:** Rust compiler/runtime (`src/`, `crates/`), Tallow stdlib (`stdlib/`), Tallow scripts (`*.tl`), docs/contracts (`docs/`, `configs/tallow/`, `schemas/tallow/`), PowerShell/Bash scripts, Cargo tests, generated manifests, browser/CDP subsystem, scraper artifact pipeline.

---

## Current Context

Existing grounding docs:

- `docs/plans/2026-05-31-tallow-1000x-scraper-upgrade.md`
- `docs/mega/tallow-1000x-system-map.md`
- `docs/mega/tallow-1000x-capability-matrix.md`
- `docs/mega/tallow-1000x-blocker-register.md`
- `self-host/README.md`
- `AGENTS.md`
- `.hermes/project-memory.md`

Important baseline conclusions:

- Tallow already has broad compiler/runtime/browser/scraper/privacy surfaces.
- The main blocker is not lack of code; it is contract drift and verification gaps.
- The credible 1000x path comes from avoiding work: HTTP-first routing, schema-first extraction, no-op/incremental crawls, adaptive queues, replayable failures, and enforced privacy/legal gates.
- Do not start with self-hosting, distributed mode, or low-level micro-optimization. Those come after stable contracts, runtime, and benchmarks.

---

## Global Operating Rules

1. **No broad edits.** Each agent gets owned paths.
2. **No implementation before contracts.** If a phase requires a schema/contract, write that first.
3. **No benchmark claims without artifacts.** Every speed claim needs command output and saved reports.
4. **No docs overclaiming.** Every capability must be labeled implemented, partial, stubbed, documented, missing, or unknown.
5. **No unsafe scraping defaults.** Production runs must enforce legal basis, retention, redaction, timeout, and rate policy.
6. **No browser-first default.** Browser fallback must be reason-coded, budgeted, and measurable.
7. **No self-hosting priority until parity.** Self-hosted compiler work waits until core Rust compiler/runtime contracts stabilize.

---

## Gate Taxonomy

Use these gates explicitly:

- **Pre-flight gate:** blocks phase entry if required files/tools/baseline checks are missing.
- **Revision gate:** routes artifacts back to the producing agent if spec/quality checks fail, max 3 loops.
- **Escalation gate:** ask Aamir only when requirements conflict or automated review cannot converge.
- **Abort gate:** stop and checkpoint if runtime/toolchain state is unsafe, context is overloaded, or a safety invariant is violated.

---

## Phase 0 — Reality Map and Truth Contracts

**Objective:** Make the current state honest and machine-checkable.

**Owned files:**

- Modify: `docs/mega/tallow-1000x-system-map.md`
- Modify: `docs/mega/tallow-1000x-capability-matrix.md`
- Modify: `docs/mega/tallow-1000x-blocker-register.md`
- Create: `docs/mega/tallow-1000x-phase-execution-log.md`
- Create: `schemas/tallow/capability-status.schema.json`

**Agent split:**

1. Compiler/runtime auditor: `src/lexer.rs`, `src/parser.rs`, `src/ast.rs`, `src/typeck.rs`, `src/interp.rs`, `src/codegen.rs`, `tests/`.
2. Stdlib auditor: `stdlib/`, `src/stdlib/`, dispatch paths in `src/interp.rs`.
3. Browser auditor: `src/browser/`, `stdlib/browser.tl`, browser tests/docs.
4. Scraper ops auditor: `scripts/`, `configs/tallow/`, `schemas/tallow/`, `docs/operations/`, `docs/architecture/`.
5. Self-host auditor: `self-host/` only.

**Steps:**

1. Confirm the repo status and avoid unrelated dirty files.
2. Update capability matrix rows only with concrete file/test/doc evidence.
3. Mark each capability as `implemented`, `partial`, `stubbed`, `documented`, `missing`, or `unknown`.
4. Add blocker IDs for any unverified production claim.
5. Write `schemas/tallow/capability-status.schema.json` to validate future matrix-derived machine output.
6. Write `docs/mega/tallow-1000x-phase-execution-log.md` with Phase 0 findings and next gate status.

**Verification:**

```bash
cd /mnt/Personal/Nixe
cargo check
cargo test --lib
```

If Cargo/toolchain is unavailable, record the exact blocker in `docs/mega/tallow-1000x-blocker-register.md` and the execution log.

**Exit gate:**

- Capability matrix has no ungrounded production claims.
- Blocker register is updated.
- Execution log exists.

---

## Phase 1 — Runtime and Toolchain Stabilization

**Objective:** Make Tallow start, check, run, test, and self-diagnose reliably.

**Owned files:**

- Modify: `scripts/tallow_doctor.ps1`
- Modify: `docs/operations/tallow-doctor.md`
- Modify: `docs/operations/tallow-runtime-bootstrap.md`
- Modify: `docs/operations/phase1-smoke-ladder.md`
- Modify/Create: `scripts/phase1_smoke_ladder.ps1`
- Modify/Create: `tests/perf_binary_startup.rs`

**Steps:**

1. Run current doctor/smoke commands if available.
2. Verify `tallow --version`, `tallow version`, `tallow check examples/hello_simple.tl`, and `tallow run examples/hello_simple.tl`.
3. Add checks for PATH, Cargo/Rust/Git/Node, runtime DLLs/shared libs, browser availability, writable artifact dirs, binary hash, and version.
4. Add Linux/macOS/Windows bootstrap notes.
5. Make failures actionable: every failure says exact missing dependency and next command.
6. Record results in `docs/mega/tallow-1000x-phase-execution-log.md`.

**Verification:**

```bash
cd /mnt/Personal/Nixe
cargo --version
rustc --version
git --version
cargo check
cargo test perf_binary_startup -- --nocapture
```

On Windows, also verify documented PowerShell bypass invocation:

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\tallow_doctor.ps1
powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\phase1_smoke_ladder.ps1
```

**Exit gate:**

- Tallow binary launches.
- Doctor gives pass/fail results with fixes.
- Basic check/run smoke path works or blocker is explicit.

---

## Phase 2 — Canonical Contracts

**Objective:** Define the production scraper/data automation contract before changing the engine.

**Owned files:**

- Create: `docs/architecture/tallow-scraper-runtime.md`
- Create: `docs/architecture/tallow-target-manifest.md`
- Create: `docs/architecture/tallow-extraction-schema.md`
- Create: `docs/architecture/tallow-scraper-artifact-bundle.md`
- Create: `docs/architecture/tallow-error-taxonomy.md`
- Create: `docs/architecture/tallow-compliance-policy.md`
- Modify: `configs/tallow/targets.schema.json`
- Create: `schemas/tallow/extraction.schema.json`
- Create: `schemas/tallow/artifact-bundle.schema.json`
- Create: `schemas/tallow/run-manifest.schema.json`

**Steps:**

1. Define one canonical run lifecycle: manifest -> policy gate -> planner -> fetch -> fallback -> extraction -> validation -> artifact -> export -> replay.
2. Expand target manifests with method, headers, body, GraphQL, auth mode, parser strategy, legal basis, robots policy, rate limits, browser fallback policy, artifact policy, and retention.
3. Define extraction schemas with required fields, optional fields, selectors, JSON paths, types, canonical keys, null reasons, confidence, and drift rules.
4. Define artifact bundle contents: run manifest, raw metadata, rows, invalid rows, logs, metrics, screenshots/HAR where allowed, replay packets, compliance report.
5. Define error classes: DNS, TCP, TLS, timeout, redirect, status, soft-block, challenge, login-required, body-too-large, parser failure, schema failure, write failure.
6. Add schema validation commands.

**Verification:**

```bash
cd /mnt/Personal/Nixe
python3 -m json.tool configs/tallow/targets.schema.json >/dev/null
python3 -m json.tool schemas/tallow/extraction.schema.json >/dev/null
python3 -m json.tool schemas/tallow/artifact-bundle.schema.json >/dev/null
python3 -m json.tool schemas/tallow/run-manifest.schema.json >/dev/null
```

**Exit gate:**

- Contracts exist and validate as JSON.
- Existing scripts have migration decisions.
- No production implementation starts until these docs are accepted.

---

## Phase 3 — HTTP-First Fetch Engine

**Objective:** Make static HTML, JSON APIs, GraphQL, feeds, and server-rendered pages fast without browser overhead.

**Owned files:**

- Modify: `src/stdlib/http.rs`
- Modify: `stdlib/http.tl`
- Modify: `src/browser/adaptive_crawler.rs`
- Modify/Create: `tests/http_fetch_contract.rs`
- Modify/Create: `tests/http_error_taxonomy.rs`
- Create: `examples/http_first_manifest.tl`

**Steps:**

1. Add one typed request/response contract.
2. Add connect/request/read/job timeouts.
3. Add redirect policy and max redirect depth.
4. Add compressed response handling with size limits.
5. Add GraphQL/POST templates from manifests.
6. Add normalized error taxonomy.
7. Add response classification for blocks/challenges/login-required.
8. Add connection reuse/DNS caching where supported.
9. Benchmark static/API targets.

**Verification:**

```bash
cd /mnt/Personal/Nixe
cargo test http_fetch_contract -- --nocapture
cargo test http_error_taxonomy -- --nocapture
```

**Exit gate:**

- HTTP fetch path is manifest-backed.
- Error classes are tested.
- Benchmark reports pages/sec, p50, p95, memory, retry rate, and success rate.

---

## Phase 4 — Browser Fallback Service

**Objective:** Use browser automation only when needed, with reason-coded fallback and session reuse.

**Owned files:**

- Modify: `src/browser/dual_mode.rs`
- Modify: `src/browser/session.rs`
- Modify: `src/browser/pool.rs`
- Modify: `src/browser/cdp.rs`
- Modify: `stdlib/browser.tl`
- Create: `src/stdlib/browser.rs`
- Modify/Create: `tests/browser_fallback_contract.rs`

**Steps:**

1. Add browser stdlib facade to stop declaration/runtime/docs drift.
2. Define fallback reason codes.
3. Add browser budget controls.
4. Add session reuse by domain/target group.
5. Add cookie/session handoff back to HTTP only when policy allows.
6. Add screenshot/HAR capture for fallback failures.
7. Add DOM extraction batching to reduce CDP round trips.
8. Add browser pool metrics.

**Verification:**

```bash
cd /mnt/Personal/Nixe
cargo test browser_fallback_contract -- --nocapture
cargo test browser_flow_runtime_integration -- --nocapture
```

**Exit gate:**

- Browser fallback is explicit, measured, and budgeted.
- Browser APIs have one facade and one support-status manifest.

---

## Phase 5 — Schema-First Extraction and Data Quality

**Objective:** Make extraction typed, deterministic, validated, and repairable.

**Owned files:**

- Modify: `src/browser/smart_extract.rs`
- Modify: `src/browser/structured_data.rs`
- Modify: `src/browser/selector_chain.rs`
- Modify: `src/browser/schema_drift.rs`
- Modify/Create: `src/stdlib/extract.rs`
- Modify/Create: `stdlib/extract.tl`
- Create: `tests/extraction_schema_contract.rs`
- Create: `tests/fixtures/extraction/`

**Steps:**

1. Create parser registry: JSON, GraphQL, HTML selectors, structured data, markdown, table, browser DOM.
2. Validate required/optional fields.
3. Add typed coercion.
4. Add null reasons.
5. Add confidence scores.
6. Add selector fallback/health metrics.
7. Add drift detection.
8. Add golden fixtures.
9. Restrict LLM usage to schema generation/repair, not per-page extraction.

**Verification:**

```bash
cd /mnt/Personal/Nixe
cargo test extraction_schema_contract -- --nocapture
cargo test stdlib_json -- --nocapture
```

**Exit gate:**

- Rows validate against schema.
- Bad rows quarantine instead of silently passing.
- Golden files are deterministic.

---

## Phase 6 — Adaptive Queue Dispatcher

**Objective:** Replace fixed waves with durable, adaptive scheduling and backpressure.

**Owned files:**

- Modify: `scripts/queue_dispatcher.ps1`
- Create/Modify: `src/runtime/queue.rs`
- Create/Modify: `src/runtime/scheduler.rs`
- Create: `schemas/tallow/queue-state.schema.json`
- Create: `tests/adaptive_queue_contract.rs`

**Steps:**

1. Add queue state schema.
2. Add per-domain concurrency.
3. Add adaptive concurrency based on latency, success rate, challenge rate, and error class.
4. Add retry budgets.
5. Add graceful cancellation.
6. Add checkpoint/resume.
7. Add dead-letter queue.
8. Add artifact writer backpressure.

**Verification:**

```bash
cd /mnt/Personal/Nixe
cargo test adaptive_queue_contract -- --nocapture
```

**Exit gate:**

- One failing domain does not poison a run.
- Cancel/resume works.
- DLQ captures exhausted failures.

---

## Phase 7 — Artifacts, Replay, and Exports

**Objective:** Make every run inspectable, replayable, and exportable.

**Owned files:**

- Modify: `scripts/package_artifact_bundle.ps1`
- Modify: `scripts/replay_failed_requests.ps1`
- Modify: `scripts/export_run_ndjson.ps1`
- Modify: `scripts/export_run_parquet.ps1`
- Modify: `docs/architecture/artifact-bundle.md`
- Create: `tests/artifact_bundle_contract.rs`

**Steps:**

1. Add run manifest with binary hash, config hash, script hash, target manifest hash, and launch metadata.
2. Emit valid rows, invalid rows, metrics, logs, compliance report, replay metadata.
3. Add deterministic CSV ordering.
4. Add NDJSON and Parquet validation.
5. Add replay packets for representative failures.

**Verification:**

```bash
cd /mnt/Personal/Nixe
cargo test artifact_bundle_contract -- --nocapture
```

If script-only validation is still canonical:

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\validate_output_schema.ps1
powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\validate_rows_strict.ps1
```

**Exit gate:**

- Every run emits required artifacts.
- Replay can reproduce representative failures.

---

## Phase 8 — Privacy, Legal, and Secret Safety

**Objective:** Convert Tallow’s privacy/compliance story into enforced production gates.

**Owned files:**

- Modify: `src/legal_pass.rs`
- Modify: `src/privacy_pass.rs`
- Modify: `src/safety_pass.rs`
- Modify: `src/browser/compliance.rs`
- Modify: `src/browser/privacy.rs`
- Modify/Create: `src/stdlib/privacy.rs`
- Modify/Create: `stdlib/privacy.tl`
- Create: `tests/production_compliance_gate.rs`
- Create: `tests/secret_redaction_contract.rs`

**Steps:**

1. Enforce legal basis for production network operations.
2. Add retention policy enforcement.
3. Add automatic purge hooks.
4. Add credential vault integration points.
5. Add log/artifact secret redaction tests.
6. Add PII detection/reporting for extracted fields.
7. Generate per-run compliance reports.

**Verification:**

```bash
cd /mnt/Personal/Nixe
cargo test production_compliance_gate -- --nocapture
cargo test secret_redaction_contract -- --nocapture
```

**Exit gate:**

- Missing legal metadata fails prod runs.
- Secrets do not appear in logs/artifacts.
- Retention and compliance report are included in artifacts.

---

## Phase 9 — Developer Experience and Package Surface

**Objective:** Make Tallow pleasant enough for real users.

**Owned files:**

- Modify: `editors/vscode/package.json`
- Modify/Create: `docs/quickstart.md`
- Modify/Create: `docs/language-reference.md`
- Modify/Create: `docs/stdlib-reference.md`
- Modify/Create: `docs/scraper-guide.md`
- Modify/Create: `examples/`
- Modify/Create: `src/pkg/`

**Steps:**

1. Create one perfect first-run tutorial.
2. Add `tallow new scraper <name>` template.
3. Add examples for HTTP-only, API/GraphQL, browser fallback, extraction schema, replay, export.
4. Improve diagnostics for privacy, legal, extraction, and manifest errors.
5. Add LSP/editor support for manifests and `.tl` capability status.
6. Define package metadata for capabilities, legal assumptions, secrets, retention, and benchmark status.

**Verification:**

```bash
cd /mnt/Personal/Nixe
cargo test -p tallow-package-tests -- --nocapture
```

If no package test target exists yet, create a focused package/manifest test before claiming completion.

**Exit gate:**

- A new user can create and run a tiny scraper from docs.
- Editor/CLI diagnostics are actionable.

---

## Phase 10 — Benchmarks and Performance Hot Paths

**Objective:** Optimize only after correctness and contracts are stable.

**Owned files:**

- Modify: `docs/benchmarks/benchmark-protocol.md`
- Modify: `docs/benchmarks/benchmark-corpus.md`
- Modify: `scripts/benchmark_all_sites.ps1`
- Modify/Create: `benches/`
- Modify/Create: `tests/perf_*.rs`

**Steps:**

1. Build mock target suite: static, JSON, GraphQL, JS-heavy, blocked, malformed, no-op, incremental, mixed.
2. Benchmark old Tallow baseline.
3. Benchmark upgraded Tallow.
4. Benchmark Firecrawl self-hosted.
5. Benchmark Scrapy/Crawlee/Playwright baseline.
6. Report by workload class only.
7. Optimize hot paths: parser CPU, allocations, buffer pools, SIMD JSON/HTML where useful, URL/content dedupe, batched writes, io_uring where proven.

**Verification:**

```bash
cd /mnt/Personal/Nixe
cargo bench
```

Benchmark reports must include:

- pages/sec
- p50/p95/p99
- memory
- CPU
- success rate
- valid row rate
- invalid row rate
- retry rate
- browser fallback percentage
- operator replay time
- cost per 1k valid pages

**Exit gate:**

- No 1000x claim without workload-class proof.
- Golden extraction files do not regress.

---

## Phase 11 — Agent Workflows

**Objective:** Make Tallow a safe substrate for typed, auditable agent tasks.

**Owned files:**

- Modify: `src/agent_pass.rs` if present, or create equivalent pass module.
- Modify/Create: `stdlib/agent.tl`
- Modify/Create: `src/stdlib/agent.rs`
- Create: `docs/architecture/tallow-agent-workflows.md`
- Create: `tests/agent_task_contract.rs`

**Steps:**

1. Define `@agent_task` contract.
2. Add typed inputs/outputs.
3. Add tool capability declarations.
4. Add privacy/secret boundary.
5. Add budget/timeout/cancellation.
6. Add audit log and replay packet.
7. Add approval/escalation gate support.
8. Add final report schema.

**Verification:**

```bash
cd /mnt/Personal/Nixe
cargo test agent_task_contract -- --nocapture
```

**Exit gate:**

- Agent tasks are capability-bounded, typed, replayable, and auditable.

---

## Phase 12 — Distributed Execution and v1 Release Gate

**Objective:** Scale beyond one machine only after single-node correctness is proven.

**Owned files:**

- Create: `docs/architecture/tallow-distributed-execution.md`
- Modify/Create: `src/runtime/distributed.rs`
- Modify/Create: `crates/tallow-protocol/`
- Create: `tests/distributed_queue_simulation.rs`
- Modify: `docs/mega/release-readiness.md`

**Steps:**

1. Define node protocol.
2. Add worker registration/heartbeat.
3. Add distributed queue sharding.
4. Add remote browser pool coordination.
5. Add per-node resource limits.
6. Add node failure handling.
7. Add cross-node artifact aggregation.
8. Add release readiness gate.

**Verification:**

```bash
cd /mnt/Personal/Nixe
cargo test distributed_queue_simulation -- --nocapture
```

**Exit gate:**

- Multi-node simulation passes.
- Two consecutive benchmark cycles pass.
- Release is blocked if runtime stability, extraction quality, compliance gates, or benchmark gates fail.

---

## Immediate Next Sprint: Phase 0/1 Only

Do not start all phases at once. Start with a 10-agent sprint limited to Phase 0/1.

### Agent 1 — Compiler/runtime truth

Owned files:

- `docs/mega/tallow-1000x-capability-matrix.md`
- `docs/mega/tallow-1000x-system-map.md`

Task:

- Audit compiler/runtime capability status and update matrix with evidence.

### Agent 2 — Stdlib truth

Owned files:

- `docs/mega/tallow-1000x-capability-matrix.md`
- future manifest draft notes only

Task:

- Classify stdlib `.tl` declarations versus `src/stdlib` and `src/interp.rs` behavior.

### Agent 3 — Browser truth

Owned files:

- `docs/mega/tallow-1000x-capability-matrix.md`
- `docs/mega/tallow-1000x-blocker-register.md`

Task:

- Classify browser/CDP/session/fallback capabilities.

### Agent 4 — Scraper ops truth

Owned files:

- `docs/mega/tallow-1000x-system-map.md`
- `docs/mega/tallow-1000x-blocker-register.md`

Task:

- Map existing scripts to canonical lifecycle and identify drift.

### Agent 5 — Self-host truth

Owned files:

- `docs/mega/tallow-1000x-capability-matrix.md`

Task:

- Audit self-hosted compiler subset and explicitly mark missing features.

### Agent 6 — Doctor/toolchain

Owned files:

- `scripts/tallow_doctor.ps1`
- `docs/operations/tallow-doctor.md`

Task:

- Improve doctor checks and docs.

### Agent 7 — Smoke ladder

Owned files:

- `scripts/phase1_smoke_ladder.ps1`
- `docs/operations/phase1-smoke-ladder.md`

Task:

- Ensure smoke ladder reports exact blockers and outputs artifact JSON.

### Agent 8 — Capability status schema

Owned files:

- `schemas/tallow/capability-status.schema.json`

Task:

- Draft machine-readable capability status schema.

### Agent 9 — Execution log

Owned files:

- `docs/mega/tallow-1000x-phase-execution-log.md`
- `.hermes/project-memory.md`

Task:

- Keep concise phase progress notes and gate status.

### Agent 10 — Final QA for Phase 0/1

Owned files:

- report-only unless fixing docs typos

Task:

- Run available checks, summarize failures, and recommend whether Phase 2 can start.

---

## Final Acceptance Criteria for the First Sprint

- `docs/mega/tallow-1000x-capability-matrix.md` is current and evidence-backed.
- `docs/mega/tallow-1000x-blocker-register.md` is current.
- `docs/mega/tallow-1000x-phase-execution-log.md` exists.
- `.hermes/project-memory.md` is updated with phase status.
- `scripts/tallow_doctor.ps1` and `scripts/phase1_smoke_ladder.ps1` either pass or fail with exact actionable blockers.
- No unrelated dirty files are touched.

---

## Handoff

Ready to execute with `subagent-driven-development`. The orchestrator should dispatch Phase 0/1 agents with owned-file boundaries, then run final QA before starting Phase 2.
