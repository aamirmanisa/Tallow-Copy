# Agent 10 QA status boundary: dirty worktree and final status semantics

Timestamp: 2026-06-12
Platform: Linux/CachyOS
Scope: report-only audit for the next BLK-008 slice. This report defines the dirty-worktree boundary, QA acceptance criteria, non-claims, and exact shared-doc/project-memory updates needed after serial implementation of Linux-native request-plan launcher/runtime consumption.

## Executive summary

- The current BLK-008 state is correctly bounded as Partial: Linux-native normalization and request-plan generation exist, but direct Linux-native launcher/runtime consumption of `tallow.request_plan.v1` is still pending.
- The next slice must not be accepted on source presence, dry-run output, or safe legacy `http.batch` TL downgrade alone. Acceptance requires a real Linux-native runtime path that consumes request-plan JSON directly and proves the object-target semantics that previously could not be represented in legacy URL-only flows.
- The worktree is intentionally dirty and mostly untracked in the relevant Phase 2 docs/script/test areas. Do not reset, stash, revert, broad-stage, or opportunistically edit unrelated files.
- The assigned report path did not exist before this audit. The only file this agent wrote is this report.
- Shared status docs and `.hermes/project-memory.md` should be updated only after serial implementation passes the gates below; this report does not update them.

## Scoped dirty-worktree evidence

Command:

```text
git status --short -- docs/mega/phase2-request-plan-runtime-10agent docs/project-memory.md
```

Exit code: 0

Output:

```text
?? docs/mega/phase2-request-plan-runtime-10agent/
```

Interpretation: the current request-plan-runtime report directory is untracked. `docs/project-memory.md` does not exist in this repo; the durable project memory file found by inspection is `.hermes/project-memory.md`.

Command:

```text
git status --short -- docs/mega/phase2-request-plan-runtime-10agent/README.md docs/mega/phase2-request-plan-runtime-10agent/agent-10-qa-status-boundary.md docs/mega/tallow-1000x-blocker-register.md docs/mega/tallow-1000x-phase-execution-log.md docs/mega/tallow-1000x-capability-matrix.md docs/mega/tallow-1000x-docs-contract-map.md .hermes/project-memory.md docs/operations/tallow-request-plan-builder.md scripts/build_tallow_request_plan.py tests/test_phase2_request_plan_builder.py artifacts/phase2/request-plans
```

Exit code: 0

Output:

```text
?? .hermes/project-memory.md
?? docs/mega/phase2-request-plan-runtime-10agent/README.md
?? docs/mega/tallow-1000x-blocker-register.md
?? docs/mega/tallow-1000x-capability-matrix.md
?? docs/mega/tallow-1000x-docs-contract-map.md
?? docs/mega/tallow-1000x-phase-execution-log.md
?? docs/operations/tallow-request-plan-builder.md
?? scripts/build_tallow_request_plan.py
?? tests/test_phase2_request_plan_builder.py
```

Interpretation: likely status/Phase 2 inputs for the next slice are untracked. Treat them as shared/concurrent work; do not overwrite without reading and preserving current content.

Command:

```text
git status --short --untracked-files=all -- artifacts/phase2/request-plans artifacts/phase2/normalized-targets artifacts/phase2/contract_validation_report.json
```

Exit code: 0

Output:

```text

```

Interpretation: scoped artifact paths produce no git status output, likely because generated artifacts are ignored or otherwise outside tracked status. Their presence can support local QA, but status docs should not imply they are tracked unless explicitly checked by the integrator.

Command:

```text
git diff --name-status -- docs/mega/tallow-1000x-blocker-register.md docs/mega/tallow-1000x-phase-execution-log.md docs/mega/tallow-1000x-capability-matrix.md docs/mega/tallow-1000x-docs-contract-map.md .hermes/project-memory.md docs/operations/tallow-request-plan-builder.md scripts/build_tallow_request_plan.py tests/test_phase2_request_plan_builder.py
```

Exit code: 0

Output:

```text

```

Command:

```text
git ls-files -- docs/mega/tallow-1000x-blocker-register.md docs/mega/tallow-1000x-phase-execution-log.md docs/mega/tallow-1000x-capability-matrix.md docs/mega/tallow-1000x-docs-contract-map.md .hermes/project-memory.md docs/operations/tallow-request-plan-builder.md scripts/build_tallow_request_plan.py tests/test_phase2_request_plan_builder.py docs/mega/phase2-request-plan-runtime-10agent/README.md
```

Exit code: 0

Output:

```text

```

Interpretation: the scoped files above are not tracked by the current git index. Absence from `git diff` is therefore not evidence that they are clean; use `git status --short --untracked-files=all -- <exact paths>` for this Phase 2 handoff.

## Current status semantics found

Reviewed files:

- `docs/mega/phase2-request-plan-runtime-10agent/README.md`
- `docs/mega/tallow-1000x-blocker-register.md`
- `docs/mega/tallow-1000x-phase-execution-log.md`
- `docs/mega/tallow-1000x-capability-matrix.md`
- `docs/mega/tallow-1000x-docs-contract-map.md`
- `docs/architecture/tallow-phase2-contracts.md`
- `docs/operations/tallow-request-plan-builder.md`
- `.hermes/project-memory.md`
- `scripts/prepare_tallow_run_config.ps1`
- `scripts/launch_tallow_parallel.ps1`
- `src/stdlib/http.rs`

Status boundary is internally consistent:

- Done:
  - `scripts/normalize_tallow_targets.py` normalizes legacy/string-target inputs to `tallow.target_manifest.v2` artifacts.
  - `scripts/build_tallow_request_plan.py` builds `tallow.request_plan.v1` artifacts and emits legacy TL only for downgrade-safe GET/global-header plans.
  - Request-plan QA already verified that inherited/default retry metadata is preserved and blocks lossy legacy TL emission.
- Not done:
  - No direct Linux-native launcher/runtime request-plan consumer was found in Rust source search or existing launcher scripts.
  - Existing `scripts/prepare_tallow_run_config.ps1` reads legacy-ish manifest targets and writes `tallow.launch.config.v1` with URL/method/payload plus global headers, not full v2/request-plan semantics.
  - Existing `scripts/launch_tallow_parallel.ps1` launches `tallow run <script>` workers and does not consume a request plan.
  - `src/stdlib/http.rs` has HTTP method primitives (`get`, `post`, `put`, `delete`) but that is source-present capability, not a request-plan runtime path.

Therefore the current correct claim remains:

```text
BLK-008 is Partial: normalized v2 target artifacts and request-plan artifacts exist, but direct Linux-native launcher/runtime consumption of request plans and runtime proof for full object-target semantics remain pending.
```

## QA acceptance criteria for the next BLK-008 slice

A serial implementation should be accepted only if all required criteria below are satisfied.

### Required implementation shape

1. Linux-native entry point exists.
   - Acceptable: Rust CLI subcommand, Rust integration path, or stdlib-only Python runner if explicitly framed as a transitional Linux-native runtime harness.
   - Not acceptable: Windows/PowerShell-only flow, legacy TL generation only, dry-run-only adapter, or broad benchmark/full scrape script.

2. The entry point consumes `tallow.request_plan.v1` JSON directly.
   - It must read `schema_version`, `source_manifest.path`, `source_manifest.sha256`, `request_count`, and `requests`.
   - It must fail closed for wrong schema version, missing fields, source hash mismatch where source file is available, duplicate target/request IDs, unsupported methods, malformed headers, and unsupported auth/browser/artifact modes.

3. Legacy `http.batch` downgrade is not the proof path.
   - Safe legacy TL can remain as backward compatibility evidence.
   - Runtime acceptance for this slice must exercise request-plan JSON directly, including at least one request that legacy TL would refuse.

4. The runner must preserve per-request identity and metadata.
   - Output rows/artifacts must carry `target_id` or request ID, URL, method, status/error, source request-plan path/hash, and enough metadata to prove which request-plan object was executed.

### Required semantic proof

Use a local/mock HTTP server; do not run live external scraping. The gate should include fixtures that prove at least:

1. GET with merged default + per-target headers.
   - Mock server observes expected method and headers.
   - Runtime output records the target/request ID and response status/body reference.

2. POST body execution.
   - Mock server observes `POST`, body bytes/string, and content-type/header behavior.
   - This must use a request plan that would be lossy through legacy `http.batch`.

3. GraphQL request semantics.
   - Either body generation from `graphql` metadata is executed and observed by the mock server, or unsupported GraphQL modes fail closed with a specific error before network execution.
   - If GraphQL is only fail-closed, BLK-008 must remain Partial for GraphQL runtime execution.

4. `auth_ref` handling.
   - Runner must not silently ignore `auth_ref`.
   - Acceptable first slice options: resolve a test-only auth ref from a local fixture/vault stub and prove the header/cookie was applied, or fail closed with a clear unsupported-auth error before network execution.
   - Do not put real secrets in fixtures or docs.

5. Browser fallback policy handling.
   - `browser_fallback.mode = never` must be honored.
   - `required`/reason-coded fallback must either route to an explicit non-live mocked browser/fallback hook or fail closed with a reason-coded unsupported-browser-fallback result.
   - Do not claim live browser execution unless an explicit live browser gate is run and recorded separately.

6. Artifact policy handling.
   - Runner must emit a per-run artifact or report showing whether raw body/HAR/screenshot/headers were captured, skipped, redacted, or unsupported according to `artifact_policy`.
   - If artifact capture is unsupported, it must fail closed or report unsupported explicitly; it must not silently drop policy fields.

7. Retry semantics.
   - Mock server should force a retryable response/error and verify max attempts/backoff classification at least in a fast/no-sleep test mode.
   - If retry is not implemented, request-plan entries with retry must fail closed rather than execute once and pretend success.

8. Compliance/policy metadata propagation.
   - Runner output must include compliance metadata sufficient to prove it read the request plan.
   - Full BLK-015 production compliance gates are not required for BLK-008, but silent compliance field loss is not acceptable.

### Required tests and commands

Minimum gate shape:

- Unit tests for request-plan validation and unsupported-field fail-closed behavior.
- Local/mock integration test proving at least one GET and one POST/body request from a request plan are executed.
- A GraphQL/auth/browser/artifact/retry fixture either executes semantics or proves specific fail-closed behavior.
- JSON parse/shape validation for generated runtime report/artifacts.
- Existing request-plan builder tests still pass.
- Phase 1 reduced smoke or targeted compile gate remains green if Rust/CLI code is touched.

### Required QA verdict rule

QA should approve only one of these exact outcomes:

1. `APPROVED — BLK-008 runtime slice accepted; BLK-008 remains Partial`
   - Use when the runner consumes request plans and proves only a subset, or when GraphQL/auth/browser/artifact/retry are fail-closed but not executed.

2. `APPROVED — BLK-008 Linux/CachyOS target-manifest/request-plan runtime migration closed`
   - Use only if the runtime directly consumes request plans and proves method, headers, body, GraphQL, auth handling, browser-fallback handling, artifact policy, retry, and compliance metadata behavior through local/mock gates.
   - This does not close BLK-009, BLK-010, BLK-011, BLK-012, BLK-015, benchmarks, live browser, Windows, or production readiness.

3. `REJECTED — status overclaim or missing runtime proof`
   - Use if the implementation only adds docs/source without executed gates, only generates legacy TL, silently ignores request-plan fields, or updates shared status docs beyond the evidence.

## Non-claims to preserve

The next BLK-008 slice must not claim any of the following unless separate explicit evidence is added:

- Live external scraping.
- Live browser launch/rendering/session reuse.
- Production compliance/privacy/vault/redaction enforcement beyond metadata propagation or local fail-closed stubs.
- BLK-009 extraction schema production readiness.
- BLK-010 stdlib surface parity.
- BLK-011 browser stdlib facade closure.
- BLK-012 CDP pipe transport closure.
- BLK-015 production compliance gate closure.
- Scheduler/adaptive queue production readiness.
- Benchmark/performance readiness or 1000x speedup.
- Windows/PowerShell support.
- Tracked/releasable artifact status for ignored generated files unless git tracking is explicitly verified.

## Exact shared docs and project-memory updates needed after serial implementation

Do not make these updates before the implementation and gates pass. When they do pass, update the following files in one serial integration pass.

### `docs/mega/tallow-1000x-blocker-register.md`

Update `## Phase 2 Status` to add one sentence for the runtime slice. Use one of these two forms.

If subset/fail-closed only:

```text
Current Phase 2 status is contract-defined plus BLK-008 Linux-native producer-migration/runtime-adapter slices: normalization and request-plan generation exist, and a Linux-native request-plan consumer has been introduced for the verified subset documented in the runtime QA report. BLK-008 remains partially open until all method/body/GraphQL/auth/browser-fallback/artifact/retry semantics are executed or explicitly fail-closed under the accepted contract.
```

If full accepted runtime semantics are proven:

```text
Current Phase 2 status is contract-defined plus BLK-008 Linux/CachyOS target-manifest/request-plan runtime migration complete: normalization, request-plan generation, direct request-plan consumption, and local/mock runtime proof for method/body/GraphQL/auth/browser-fallback/artifact/retry/compliance metadata are verified. BLK-009, BLK-010, BLK-011, BLK-012, BLK-015, live browser, benchmarks, production readiness, and Windows support remain separate.
```

Update BLK-008 row:

- Evidence: add the new runtime script/CLI path, tests, mock fixtures, runtime report artifact, and QA report path.
- Next Action:
  - subset: name the remaining semantics exactly.
  - full: `Keep request-plan runtime gates green; proceed to BLK-009/BLK-010/BLK-015 producer/runtime migrations.`
- Status:
  - subset: `Partial`
  - full: `Closed` or `Closed for Linux/CachyOS target-manifest/request-plan runtime migration` if the table can tolerate longer wording.

### `docs/mega/tallow-1000x-phase-execution-log.md`

Append a new section:

```text
## Phase 2 follow-up — request-plan runtime consumption

Timestamp: <actual timestamp>

- Continued BLK-008 after request-plan generation.
- Serial implementation:
  - Added/updated <runtime entry point path> to consume `tallow.request_plan.v1` directly on Linux/CachyOS.
  - Added <test path(s)> and <mock fixture/server path(s)>.
  - Generated <runtime report/artifact path(s)>.
- Verification:
  - `<exact command>` -> <exact result>.
  - `<exact command>` -> <exact result>.
- QA verdict: <APPROVED/REJECTED and report path>.
- Gate result: <use the accepted verdict wording from the QA verdict rule above>.
```

### `docs/mega/tallow-1000x-capability-matrix.md`

Update the `Target manifest schema` row only after gates pass.

- Evidence: add the new runtime consumer path, tests, mock fixtures, and runtime report artifact.
- Verification / Evidence:
  - subset: state exactly which request-plan semantics are runtime-verified and which are fail-closed/pending.
  - full: state that direct request-plan runtime consumption has local/mock proof for method, headers, body, GraphQL, auth handling, browser fallback handling, artifact policy, retry, and compliance metadata propagation.
- Current Status:
  - subset: keep `Partial`.
  - full: may move to `Implemented` for target-manifest/request-plan runtime migration, but only if the row text still states production/live-browser/compliance/benchmark claims remain out of scope.

### `docs/mega/tallow-1000x-docs-contract-map.md`

Update rows for:

- `schemas/tallow/target-manifest-v2.schema.json`
- `docs/operations/tallow-request-plan-builder.md`
- any new runtime operation doc if created.

Required wording:

- subset: `Direct request-plan consumption exists for the verified subset; remaining unsupported semantics are fail-closed and listed in the runtime QA report.`
- full: `Direct Linux-native request-plan consumption is runtime-verified under local/mock gates; live browser/production compliance/benchmark claims remain separate.`

### `docs/architecture/tallow-phase2-contracts.md`

Update the `Target manifest v2` status matrix:

- Validator status should not be overstated; keep the current targeted-validator caveat.
- Producer status should mention normalization, request-plan generation, and direct runtime consumption.
- Migration status must distinguish:
  - request-plan JSON consumed directly;
  - safe legacy TL remains only backward compatibility;
  - local/mock runtime-verified semantics;
  - remaining non-claims.

### `docs/operations/tallow-request-plan-builder.md` or a new runtime doc

If the runtime consumer is separate from the builder, prefer adding a new operation doc such as `docs/operations/tallow-request-plan-runtime.md`. If docs are kept in the builder doc, add a new section rather than rewriting history.

Required content:

- Command examples for the Linux-native request-plan runtime path.
- Mock/local validation recipe.
- Supported semantics matrix: executed, fail-closed unsupported, pending.
- Exact output artifacts and report fields.
- Explicit non-claims.

### `.hermes/project-memory.md`

The requested `docs/project-memory.md` path is not present. The repo's current durable memory file is `.hermes/project-memory.md`; update that file after gates pass.

Append or update the current handoff with one of these forms.

If subset/fail-closed only:

```text
Last updated: <actual timestamp>

- BLK-008 now includes a Linux-native request-plan runtime consumer for the verified subset: <list exact semantics>. Unsupported semantics are fail-closed and documented in <QA/report path>.
- BLK-008 remains Partial until <list remaining semantics> are executed and verified through local/mock gates.
- Continue to avoid live scraping, benchmark, production compliance, Windows, and unrelated source claims from this checkpoint.
```

If full accepted runtime semantics are proven:

```text
Last updated: <actual timestamp>

- BLK-008 Linux/CachyOS target-manifest/request-plan runtime migration is accepted: normalization, request-plan generation, direct request-plan consumption, and local/mock runtime proof for method/body/GraphQL/auth/browser-fallback/artifact/retry/compliance metadata are verified.
- Do not extend this to BLK-009 extraction, BLK-010 stdlib parity, BLK-011/012 browser platform closure, BLK-015 production compliance, live browser, benchmarks, production readiness, or Windows support.
- Next Phase 2 work should move to BLK-009/BLK-010/BLK-015 producer/runtime migrations while keeping the request-plan runtime gates green.
```

## Recommended serial edits

1. Add the smallest Linux-native request-plan runtime consumer first, preferably with tests written before the implementation.
2. Use local/mock HTTP fixtures only; do not run live scraping or benchmarks for this slice.
3. Make unsupported semantics fail closed before broadening execution.
4. Add a machine-readable runtime report/artifact that records request-plan path/hash, request IDs, executed method/body/header observations, fallback decisions, artifact-policy outcomes, and errors.
5. Run the gate commands below and preserve exact outputs.
6. Only after QA approves, update the shared docs and `.hermes/project-memory.md` using the wording boundaries above.

## Validation/gate commands

Suggested minimum commands for the serial implementer/QA to run after code lands:

```bash
git status --short --untracked-files=all -- <exact implementation paths> <exact test paths> docs/mega/tallow-1000x-blocker-register.md docs/mega/tallow-1000x-phase-execution-log.md docs/mega/tallow-1000x-capability-matrix.md docs/mega/tallow-1000x-docs-contract-map.md docs/architecture/tallow-phase2-contracts.md docs/operations .hermes/project-memory.md
python3 -m unittest tests.test_phase2_request_plan_builder -v
python3 -m py_compile scripts/build_tallow_request_plan.py <new-python-runtime-if-any>
<new local/mock request-plan runtime test command>
python3 -m json.tool <new runtime report/artifact json> >/dev/null
./target/debug/tallow check artifacts/phase2/request-plans/get-only-legacy-safe.legacy-http-batch.tl
```

If Rust source or CLI paths are touched, add:

```bash
cargo check --locked
cargo test --locked <targeted request-plan runtime test>
python3 scripts/phase1_smoke_ladder.py --skip-build --skip-targeted-tests
```

Do not treat these suggested commands as passed until actual output is recorded by the serial implementer/QA.

## Blockers / risks

- Relevant Phase 2 files are untracked in git, so `git diff` alone hides their content. Use scoped `git status --short --untracked-files=all` and direct file reads.
- Existing PowerShell launchers are evidence of older launcher behavior, not acceptable Linux-native proof for this slice.
- Existing Rust HTTP primitives are source-present but not a request-plan consumer.
- The biggest status risk is overclaiming BLK-008 closure after only adding a parser/adapter or after only proving GET behavior.
- Browser fallback and auth handling are likely to be the hardest semantics to prove safely without live secrets or live browser execution; fail-closed behavior is acceptable for a Partial slice but not for full BLK-008 closure if the closure claim says those semantics execute.
- Generated artifacts under `artifacts/phase2/` produced no scoped git status output; do not assume tracked/reproducible artifact status without explicit verification.

## Confidence

High for the current status boundary and dirty-worktree conclusion: scoped git status, current Phase 2 docs, project memory, request-plan builder docs, legacy launcher scripts, and HTTP stdlib source agree that BLK-008 is still Partial and direct request-plan runtime consumption is pending.

Medium-high for the proposed acceptance criteria: they are grounded in the documented pending semantics, but the exact implementation shape is intentionally left to the serial integrator.
