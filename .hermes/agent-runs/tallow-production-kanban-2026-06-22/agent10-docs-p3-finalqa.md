# Agent 10 — P2-009 docs truth + P3 polish/reproducibility sweep + final integration QA

Date: 2026-06-22  
Repo: `/mnt/Personal/Nixe`  
Mode: report-only in main dirty worktree; no code/docs patch applied outside this report.

## 1. Scope and constraints observed

- Followed run rules from `.hermes/agent-runs/tallow-production-kanban-2026-06-22/README.md`: no live scraping, no real secrets, no paid APIs, no destructive retention, no deploys.
- Main worktree was already heavily dirty (`git status --short` showed many modified/deleted/untracked files), so I did not patch repository docs directly.
- Required artifact created: this report at `.hermes/agent-runs/tallow-production-kanban-2026-06-22/agent10-docs-p3-finalqa.md`.
- Patch path: **none**. Recommended patch targets are listed below for the integration owner or an isolated worktree worker.

## 2. Evidence reviewed / commands run

### Documents inspected

- Kanban plan: `docs/plans/2026-06-22-tallow-production-kanban-workflow.md`.
- Related repair plan: `docs/plans/2026-06-22-tallow-and-tl-full-fix-list.md`.
- Truth/control docs:
  - `docs/mega/tallow-1000x-capability-matrix.md`
  - `docs/mega/tallow-1000x-blocker-register.md`
  - `docs/mega/tallow-1000x-docs-contract-map.md`
  - `docs/tallow-scraper-full-task-list.md`
  - `docs/TALLOW-CAPABILITIES.md`
- Operations docs:
  - `docs/operations/source-backed-research-package.md`
  - `docs/operations/tallow-request-plan-builder.md`
  - `docs/operations/tallow-request-plan-runner.md`
  - `docs/operations/browser-fallback-service.md`
  - `docs/operations/compliance-gate.md`
- Self-host boundary doc: `self-host/README.md`.
- Source/test surfaces sampled:
  - `scripts/build_research_package.py`
  - `tests/test_research_package_init.py`
  - `src/request_plan.rs`
  - `scripts/run_tallow_request_plan.py`
  - `tests/request_plan_cli.rs`
  - `tests/test_phase2_request_plan_runner.py`

### Verification/probe output used

- `python3 -B -m unittest tests.test_research_package_init -v`
  - Result: `Ran 1 test ... OK`.
- `./target/debug/tallow doctor --stdlib-scraper`
  - Result: JSON report `passed: true`, `summary.pass=12`, `summary.fail=0`.
  - Confirms current local scraper-critical stdlib surface includes `http.get`, `http.post`, `http.batch`, `Response.text`, `Response.json`, `json.parse`, HTML selectors/text/attr, and `time.now` at the doctor gate.
- `./target/debug/tallow fmt --help`
  - Existing command accepts `tallow fmt <FILE>`; **no `--check` option** is advertised.
- `./target/debug/tallow lint --help`
  - Existing command accepts `tallow lint [--format text|json|sarif] <FILE>`; **no `--profile scraper` option** is advertised.
- Truth-label/status probe of sampled docs:
  - `docs/tallow-scraper-full-task-list.md` and `docs/TALLOW-CAPABILITIES.md` have top truth labels.
  - capability matrix, blocker register, docs contract map, operation docs, plan docs, and `self-host/README.md` mostly have status text but not the P2-009 truth-label taxonomy near top.

## 3. Current truth after P1-006..P1-008

### P1-006 — Canonical source-backed research package

Current evidence is coherent and should be treated as **accepted local/mock package initializer**, not production/live research extraction.

Observed evidence:

- `scripts/build_research_package.py` exists and describes P1-006 as a repeatable package initializer.
- `tests/test_research_package_init.py` passed locally.
- `docs/operations/source-backed-research-package.md` correctly states:
  - `--public-only` is required;
  - `browser_fallback.mode = never` is generated;
  - dry run writes `executed = 0`;
  - no live network, no credentials, no login/CAPTCHA/paywall bypass, no production extraction claim.

Docs truth update needed:

- Add the same truth label to the capability matrix/docs contract map: **accepted local proof / local mock initializer only**.
- Add P1-006 to `docs/mega/tallow-1000x-docs-contract-map.md` as an implemented helper doc row for `docs/operations/source-backed-research-package.md`.
- Do not use P1-006 to claim generated packages are fully reproducible per P3-004; the generated package artifacts still lack `generation_manifest.json`, `input_hashes.json`, `tallow_version.txt`, `git_status_summary.txt`, and `commands.sh`.

### P1-007 — POST/GraphQL no-lossy-downgrade guard

Current evidence supports **fail-closed guard behavior**, not general POST/GraphQL TL execution.

Observed evidence:

- `docs/operations/tallow-request-plan-builder.md` says unsafe/lossy legacy TL downgrade exits `2` and stale compatible TL is removed before returning.
- The request-plan builder preserves POST/body/GraphQL metadata in JSON and only emits legacy TL when semantics are representable by safe GET/global-header `http.batch`.
- The related repair plan still includes older phrasing around implementing GraphQL/POST support in `.tl`; this is now too ambiguous unless relabeled.

Docs truth update needed:

- In `docs/plans/2026-06-22-tallow-and-tl-full-fix-list.md`, mark the accepted P1-007 truth as: **lossy downgrade is blocked; POST/GraphQL TL execution remains not claimed unless a later card implements it**.
- In capability matrix/blocker register, distinguish:
  - request-plan JSON preserves POST/GraphQL metadata and local/mock runner can exercise POST JSON/GraphQL;
  - legacy TL downgrade remains GET/global-header only;
  - no silent stale TL artifact should survive a failed downgrade.

### P1-008 — Safe browser fallback boundaries

Current evidence supports **fail-closed live/browser artifact boundary**, not browser fallback execution.

Observed evidence:

- `docs/operations/tallow-request-plan-runner.md` documents P1-008 behavior: `reasoned` fallback is parsed and reported but blocks before network I/O in `live-preflight` and approved `live`; pipe is fail-closed; WebSocket CDP is listed as `not_implemented`; no stealth/CAPTCHA bypass claim.
- `src/request_plan.rs` emits `live_browser_fallback_not_enabled`, `browser_artifact_capture_not_enabled`, `browser_execution=false`, `vault_secret_resolution=false`, and `production_compliance=false` in non-claims.
- `tests/request_plan_cli.rs` includes no-network blocking tests for reasoned fallback and browser artifact capture.
- `docs/operations/browser-fallback-service.md` remains truthful for the older Phase 4 local planner boundary.

Docs truth update needed:

- Update `docs/mega/tallow-1000x-capability-matrix.md` browser fallback/request-plan rows to mention the P1-008 **native run-plan preflight/live fail-closed boundary** in addition to the Phase 4 local planner.
- Update `docs/mega/tallow-1000x-blocker-register.md` BLK-011/BLK-012/BLK-015 with the P1-008 request-plan live-preflight refusal evidence.
- Keep explicit non-claims: no live browser launch, no CDP/browser runtime fallback execution, no screenshots/HAR/DOM capture, no session/cookie handoff, no stealth/CAPTCHA bypass, no production fallback readiness.

## 4. Proposed P1-009/P1-010 truth boundary

### P1-009 — Vault-provider interface and fail-closed secret handling

Current repo truth remains **not implemented as a real provider interface** in the sampled main worktree.

Evidence:

- Python runner: `scripts/run_tallow_request_plan.py` still rejects any `auth_ref` with `unsupported_auth_ref`.
- Native run-plan: `src/request_plan.rs` rejects live `auth_ref` with `live_unresolved_auth_ref`; vault-looking header values are rejected as unresolved secrets.
- Compliance gate: `scripts/compliance_gate.py` supports fake/local references only and records hashes/status without secret material; non-local/real vault refs are human-gated violations.
- `docs/operations/compliance-gate.md` correctly says no real vault is contacted and no real secret is retrieved.

Docs truth language to use after P1-009 is implemented/proposed:

- Until an approved patch lands: **roadmap / not proof** for real vault/provider resolution.
- Accepted current state: **fake/local vault-reference validation and redacted reporting only**.
- Must preserve non-claims: no real vault contact, no real secret resolution, no secret serialization, no live credentialed scraping.

### P1-010 — Production compliance gate contract/enforcement scaffold

Current repo truth remains **local/no-secret compliance proof + partial native compliance reporting**, not production compliance enforcement.

Evidence:

- `docs/operations/compliance-gate.md` is scoped to Linux/CachyOS local/no-secret proof.
- Native live path writes a `compliance_report.json`, but `src/request_plan.rs` still sets `non_claims.production_compliance=false`.
- The current native sampled code does not require an external `tallow.compliance_gate_report.v1` input for every live run.

Docs truth language to use after P1-010 is implemented/proposed:

- Until accepted: **roadmap / not proof** for production compliance enforcement.
- Accepted current state: source-manifest policy/preflight and local/no-secret compliance artifacts; destructive purge and legal approval remain human-gated.
- If P1-010 lands, docs must require a valid compliance-gate report path/contract for live runs and must still not claim legal approval, destructive purge, or production compliance readiness by default.

## 5. P2-009 docs truth update candidates

Because I did not patch the dirty main worktree, these are recommended isolated-worktree edits.

### Highest priority docs to patch

1. `docs/mega/tallow-1000x-capability-matrix.md`
   - Date/status still say 2026-06-11 Phase 0/1 baseline despite newer docs and P1-006..P1-008 behavior.
   - Add rows or row updates for:
     - source-backed research package initializer: local/mock, no-network dry-run, no production extraction;
     - legacy TL downgrade guard: lossy/stale TL fails closed;
     - native run-plan browser fallback/artifact fail-closed boundary;
     - vault/provider: fake/local only until P1-009 accepted;
     - production compliance: local/no-secret only until P1-010 accepted;
     - generated package reproducibility: missing/roadmap;
     - self-host compiler: experiment/not production compiler.

2. `docs/mega/tallow-1000x-blocker-register.md`
   - Date/status still say 2026-06-11 Phase 0/1 baseline.
   - Add P1-006..P1-008 evidence to BLK-008/BLK-011/BLK-015/BLK-019.
   - Add/keep blockers for P1-009 and P1-010: real vault and production compliance enforcement remain open until approved patches/tests land.

3. `docs/mega/tallow-1000x-docs-contract-map.md`
   - Last reconciled 2026-06-13 and does not reflect the 2026-06-22 kanban P1-006..P1-008 state.
   - Add `docs/operations/source-backed-research-package.md` to implemented helper docs.
   - Update `tallow-request-plan-runner.md` row: it now has P1-008 fail-closed browser fallback/artifact capture boundary and local/mock extraction rows in docs; do not leave wording that implies all `extraction_schema_ref` remains pending if local/mock is accepted.
   - Add the 2026-06-22 kanban/repair plans as Roadmap docs and clearly label them **roadmap / not proof**.

4. `docs/plans/2026-06-22-tallow-and-tl-full-fix-list.md`
   - This plan is useful but stale relative to current doctor output: `doctor --stdlib-scraper` now passes 12/12 and `http.batch` is present in the scraper-critical surface.
   - Add a top truth label: **roadmap / not proof; some P0/P1 items may already be partially/locally implemented and must be reconciled against current tests/doctor before execution**.
   - Update P0-001/P0-002/P0-008 sections from current blocker wording to current accepted/remaining scope.

5. `self-host/README.md`
   - Needs P3-005 boundary banner. It currently says the self-hosted compiler "can lex, parse, type-check, and emit LLVM IR" and provides usage commands without warning that this is not the accepted production compiler.
   - Add: **Docs truth label: experiment / bootstrap prototype; not production compiler; parity target only after smoke/parity tests pass; Rust root compiler remains authoritative.**

### Medium priority docs to patch

- `docs/operations/tallow-request-plan-runner.md`
  - Already mostly truthful, but status still says Phase 2 local/mock slice while content now includes native live GET, P1 extraction rows, and P1-008 browser fallback boundary. Add a current status block distinguishing accepted local/mock, guarded native live GET, and fail-closed browser/vault/compliance non-claims.

- `docs/operations/compliance-gate.md`
  - Keep as local/no-secret. Add a note that P1-009/P1-010 are proposed/next gates and not yet accepted unless a later patch/report updates this file.

- `docs/operations/source-backed-research-package.md`
  - Add P3-004 non-claim: generated package currently does not emit full reproducibility artifact set.

- `docs/TALLOW-CAPABILITIES.md`
  - The top truth label is good, but specific self-host/compiler/browser/compliance quick-start sections remain high-risk if quoted out of context. Add local anchors near `Self-Hosted Compiler`, `Compliance & Audit`, and `Quick Start` pointing back to the truth label/non-claims.

## 6. P3-001..P3-005 sweep findings

### P3-001 — Generated TL fmt/lint checks

Status: **Backlog / partial command surface only**.

Findings:

- `tallow fmt` and `tallow lint` commands exist.
- Target P3 commands do not exist as specified:
  - `tallow fmt generated.tl --check` is not supported by help.
  - `tallow lint generated.tl --profile scraper` is not supported by help.
- `doctor --stdlib-scraper` is a useful adjacent gate but is not a generated TL linter.

Docs boundary needed:

- Do not claim deterministic generated TL lint/fmt gates until `--check`, `--profile scraper`, policy rules, and tests exist.

### P3-002 — TL package metadata

Status: **Backlog / not implemented in generated packages inspected**.

Findings:

- The kanban/repair plan defines target metadata annotations (`@package`, `@legal`, `@generated_by`), but generated package docs and sampled Ashraf package files do not show this as current accepted output.

Docs boundary needed:

- Label metadata annotations as roadmap until generator/tests enforce them.

### P3-003 — Better developer diagnostics

Status: **Backlog / partial adjacent diagnostics only**.

Findings:

- Request-plan/browser fallback errors have machine-readable reason codes (`live_browser_fallback_not_enabled`, `browser_artifact_capture_not_enabled`, etc.).
- The specific generated TL/runtime diagnostic example (`runtime error[E-stdlib-missing]... Suggested fixes`) should remain roadmap unless targeted tests prove it.

Docs boundary needed:

- Separate request-plan reason-code progress from broader compiler/interpreter diagnostic polish.

### P3-004 — Generated package reproducibility artifacts

Status: **Missing / roadmap**.

Findings:

- `personal_database/ashraf_ali_business_inquiry/` did not contain `generation_manifest.json`, `input_hashes.json`, or `commands.sh` in the file search.
- P1-006 docs list `run_notes.md` and `tallow_run_report.md`, but not the full P3-004 artifact set.

Docs boundary needed:

- Add explicit non-claim to generated package docs: package is repeatable local/mock but not yet fully reproducibility-complete per P3-004.

### P3-005 — Self-host compiler boundary

Status: **Docs patch needed**.

Findings:

- `self-host/README.md` has no truth label and can be read as current compiler capability proof.
- Capability matrix already says self-host is partial/bootstrap experiment, but the self-host README itself should be authoritative at point of use.

Docs boundary needed:

- Add top banner: experiment/bootstrap prototype; smoke/parity target, not production compiler; root Rust compiler acceptance is separate.

## 7. Final integration QA checklist for all agents

Use this before accepting any P1/P2/P3 agent patch into the main repo.

### A. Intake / worktree hygiene

- [ ] Agent reports the exact worktree path/branch.
- [ ] Agent did not patch dirty main worktree unless explicitly authorized; code/docs patches are in isolated worktree or a patch file.
- [ ] `git status --short --branch` captured before and after.
- [ ] Changed files are scoped to the assigned card; unrelated dirty files are not reverted or reformatted.
- [ ] No commit was made unless explicitly requested.

### B. Safety gates

- [ ] No live external scraping/crawling was run.
- [ ] No real secrets, API keys, paid APIs, vault tokens, cookies, or credentials were used.
- [ ] No destructive retention/delete/purge was run.
- [ ] No deploy/public exposure was performed.
- [ ] Any live/vault/destructive/deploy step remains a named human gate with exact unblock request.

### C. Card-specific acceptance evidence

For each card, require RED/GREEN/VERIFY evidence or an explicit report-only rationale.

- [ ] RED test/gap is documented, including observed failure or current missing behavior.
- [ ] GREEN implementation is minimal and fail-closed by default.
- [ ] Targeted tests pass with command output.
- [ ] Adjacent regression gates pass or blockers are explicitly recorded.
- [ ] Docs/capability labels are updated if behavior/claim boundaries changed.
- [ ] Focused review verdict exists; blockers are fixed or carried forward.

### D. Mandatory shared verification matrix before final integration

Run from an isolated integration worktree after all candidate patches are applied:

```bash
cargo check --locked
cargo test --locked --test request_plan_cli -- --nocapture
cargo test --locked --test browser_contracts -- --nocapture
python3 -B -m unittest tests.test_research_package_init -v
python3 -B -m unittest tests.test_phase2_request_plan_builder tests.test_phase2_request_plan_runner -v
python3 -B -m unittest tests.test_phase5_extraction_rows -v
python3 -B -m unittest tests.test_phase9_compliance_gate -v
python3 scripts/validate_tallow_contracts.py
./target/debug/tallow doctor --stdlib-scraper
```

If P1-009/P1-010 patches land, add their required card gates:

```bash
cargo test --test request_plan_cli auth vault compliance live -- --nocapture
python3 -B -m unittest tests.test_phase9_compliance_gate -v
python3 scripts/validate_tallow_contracts.py
```

### E. Docs truth QA

- [ ] Capability matrix updated for every behavior-changing card.
- [ ] Blocker register updated: closed/downgraded/open states match tests, not aspirations.
- [ ] Docs contract map has new/changed docs classified as Contract, Implemented helper, Roadmap, Evidence, Research, or Drift risk.
- [ ] Every high-risk doc has a top truth label or status boundary.
- [ ] Explicit non-claims are preserved for:
  - live browser execution;
  - real vault/secret resolution;
  - paid/live benchmarks and performance superiority;
  - Windows support;
  - destructive retention purge/delete;
  - deploy/release readiness.
- [ ] No plan/checklist checkbox is used as acceptance evidence without corresponding tests/artifacts.

### F. Artifact/reproducibility QA

- [ ] Artifacts include schema version, generated timestamp, command provenance, and non-claims where relevant.
- [ ] Artifact manifests hash final bytes, not pre-write content.
- [ ] Secret scans/redaction checks run on changed reports/artifacts.
- [ ] Generated package artifacts are checked for missing P3-004 files; if absent, docs say reproducibility is not complete.
- [ ] Any generated TL package records or links to source manifest, request plan, dry-run/live-preflight report, and validation report.

### G. Final go/no-go criteria

Do not call the release production-ready unless all are true:

- [ ] P1-009 accepted: vault provider interface exists, literal secrets fail closed, fake/local proof emits redacted vault reports, real vault contact remains explicitly gated.
- [ ] P1-010 accepted: live runs require valid compliance-gate report and fail before I/O if legal/source/retention/redaction metadata is missing.
- [ ] P2-006 CI gate or equivalent local matrix is repeatably green.
- [ ] P2-009 docs truth has been updated and reviewed.
- [ ] Dirty worktree is split into reviewable patches/commits or explicitly left as non-release state.
- [ ] No live/browser/vault/benchmark/Windows/destructive/deploy overclaim remains in high-level docs.

## 8. Issues encountered

- The main worktree is very dirty, so I kept the repo changes to this report file only.
- No other agent reports were present in the coordination directory besides a large `agent01-p1-009-worktree`; that worktree appeared detached with no scoped diff in the sampled P1-009 paths, so I treated P1-009/P1-010 as proposed/not accepted.
- Running `./target/debug/tallow doctor --stdlib-scraper` is a diagnostic command; it returned pass output. I did not intentionally stage or commit any generated diagnostic artifacts.
