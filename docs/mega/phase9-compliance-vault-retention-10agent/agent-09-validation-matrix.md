# Phase 9 Agent 09 — Validation Matrix

Generated: `2026-06-13T08:37:55Z`  
Phase: `phase9-compliance-vault-retention` — compliance, vault-backed auth, redaction, retention, and audit gates  
Blocker target: `BLK-015`  
Repository: `/mnt/Personal/Nixe`  
Agent output: `docs/mega/phase9-compliance-vault-retention-10agent/agent-09-validation-matrix.md`

## Executive verdict

**Phase 9 is not acceptance-ready in the current inspected state.** The manifest requires local/no-secret proof for compliance gates, vault references, redaction, retention dry-run, and audit reports. Current repo evidence has useful Phase 2/7 primitives — target-manifest compliance fields, artifact-manifest redaction/retention/replay fields, zero-I/O live-policy preflight precedent, and hash-checked prior-phase artifacts — but there is no Phase 9 implementation/proof surface yet:

- no `scripts/*compliance*`, `scripts/*vault*`, or `scripts/*retention*` Linux-native Phase 9 tools were found;
- no `tests/**compliance**` or `tests/**policy**` tests were found;
- no `artifacts/phase9/**` proof artifacts were found;
- no compliance audit report schema is indexed in `schemas/tallow/contract-index.json`;
- no vault reference/resolver contract is present beyond the existing target-manifest `auth_ref` string;
- no retention dry-run planner or destructive-purge refusal proof exists;
- no local artifact PII/redaction scan report exists for Phase 9 acceptance.

The baseline contract validator currently passes, and existing prior-phase artifact manifests hash-check clean, but that only proves pre-Phase-9 contracts/artifacts remain healthy. It does **not** close `BLK-015`.

## Safety boundaries observed

I did not run live external scraping/crawling, real secrets/vault configuration, destructive retention purge/delete, legal approval choices, deploy/publish, paid APIs, or Windows support work. I wrote only this assigned report file in the repository. The only non-report command side effect was a temporary `/tmp` pycache directory that was removed by the same command.

## Commands run and exact outputs

### 1. Timestamp

Command:

```bash
date -u +%Y-%m-%dT%H:%M:%SZ
```

Output:

```text
2026-06-13T08:37:55Z
```

### 2. CWD, scoped dirty state, and manifest excerpt

Command:

```bash
pwd
printf '\n--- scoped status ---\n'
git status --short -- .hermes/phase-autopilot.yaml docs/mega/phase9-compliance-vault-retention-10agent docs/mega/tallow-1000x-blocker-register.md docs/mega/tallow-1000x-phase-execution-log.md scripts/validate_tallow_contracts.py scripts/phase1_smoke_ladder.py schemas/tallow src/browser/compliance.rs src/browser/privacy.rs tests artifacts/phase9 2>&1
printf '\n--- phase9 manifest excerpt ---\n'
python3 - <<'PY'
from pathlib import Path
p=Path('.hermes/phase-autopilot.yaml')
lines=p.read_text().splitlines()
for i in range(362,400):
    print(f"{i+1}|{lines[i]}")
PY
```

Output:

```text
/mnt/Personal/Nixe

--- scoped status ---
 M src/browser/compliance.rs
 M src/browser/privacy.rs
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
?? .hermes/phase-autopilot.yaml
?? docs/mega/phase9-compliance-vault-retention-10agent/
?? docs/mega/tallow-1000x-blocker-register.md
?? docs/mega/tallow-1000x-phase-execution-log.md
?? schemas/tallow/
?? scripts/phase1_smoke_ladder.py
?? scripts/validate_tallow_contracts.py
?? tests/AGENTS.override.md
?? tests/__pycache__/
?? tests/browser_contracts.rs
?? tests/browser_fallback_service.rs
?? tests/browser_flow_runtime_integration.rs
?? tests/copy_engine_basic.rs
?? tests/copy_engine_contract.rs
?? tests/extraction_rows.rs
?? tests/perf_copy_engine.rs
?? tests/test_phase2_request_plan_builder.py
?? tests/test_phase2_request_plan_runner.py
?? tests/test_phase2_stdlib_surface_manifest.py
?? tests/test_phase5_extraction_rows.py
?? tests/test_phase6_queue_scheduler.py
?? tests/test_phase7_artifacts_replay.py

--- phase9 manifest excerpt ---
363|  - id: phase9-compliance-vault-retention
364|    title: Compliance, vault-backed auth, redaction, retention, and audit gates
365|    status: pending
366|    blockers: [BLK-015]
367|    report_dir: docs/mega/phase9-compliance-vault-retention-10agent
368|    objective: >-
369|      Implement production-grade compliance gates around manifests/runs without exposing secrets or running live targets by default.
370|    allowed_scope:
371|      - schemas/tallow/**
372|      - scripts/*policy*
373|      - scripts/*compliance*
374|      - scripts/*vault*
375|      - scripts/*retention*
376|      - src/browser/compliance.rs
377|      - src/browser/privacy.rs
378|      - docs/operations/target-policy.md
379|      - docs/operations/**compliance**
380|      - tests/**compliance**
381|      - tests/**policy**
382|      - artifacts/phase9/**
383|      - docs/mega/**
384|      - .hermes/project-memory.md
385|    preferred_first_slice:
386|      - vault reference schema and fake/local resolver that never stores real secrets
387|      - compliance audit report schema
388|      - retention dry-run plan and refusal of destructive purge without human approval
389|      - PII/redaction scanner for local proof artifacts
390|    required_gates:
391|      - python3 scripts/validate_tallow_contracts.py --report-path artifacts/phase2/contract_validation_report.json
392|      - python3 scripts/phase1_smoke_ladder.py --skip-build --skip-targeted-tests
393|    human_gates:
394|      - real secrets
395|      - real credential vault configuration
396|      - destructive retention purge
397|      - legal/compliance policy choice requiring Aamir approval
398|    completion_semantics: >-
399|      Complete only for local/no-secret compliance gate proof unless Aamir explicitly supplies/approves real vault and production policy work.
400|
```

### 3. Baseline contract validation and scoped inventory

Command:

```bash
python3 scripts/validate_tallow_contracts.py 2>&1
printf '\n--- phase9 scoped file inventory ---\n'
python3 - <<'PY'
from pathlib import Path
patterns = [
    ('schemas/tallow', lambda p: p.is_file()),
    ('scripts', lambda p: p.is_file() and any(s in p.name for s in ('policy','compliance','vault','retention'))),
    ('tests', lambda p: p.is_file() and any(s in str(p) for s in ('compliance','policy'))),
    ('artifacts/phase9', lambda p: p.is_file()),
]
for root, pred in patterns:
    base=Path(root)
    print(f'## {root}')
    if not base.exists():
        print('(missing)')
        continue
    hits=sorted(str(p) for p in base.rglob('*') if pred(p))
    if not hits:
        print('(none)')
    else:
        for h in hits[:200]: print(h)
PY
```

Output:

```text
contract validation passed

--- phase9 scoped file inventory ---
## schemas/tallow
schemas/tallow/artifact-manifest.schema.json
schemas/tallow/capability-status.schema.json
schemas/tallow/contract-index.json
schemas/tallow/error-taxonomy.schema.json
schemas/tallow/error-taxonomy.v1.json
schemas/tallow/examples/product-listing.extraction.schema.json
schemas/tallow/extraction-row-validation-report.schema.json
schemas/tallow/extraction-row.schema.json
schemas/tallow/extraction-schema.schema.json
schemas/tallow/full-run.schema.json
schemas/tallow/target-manifest-v2.schema.json
## scripts
scripts/check_tallow_search_policy.sh
scripts/cost_compliance_gate.ps1
scripts/line262_validate_cost_compliance.ps1
scripts/line267_policy.json
scripts/line267_validate_cost_compliance.ps1
scripts/policy_manifest_validate.ps1
## tests
(none)
## artifacts/phase9
(missing)
```

### 4. Python compile smoke for existing relevant Python gates

Command:

```bash
printf '%s\n' '--- py_compile safe redirected cache ---'
tmp_pycache=$(mktemp -d /tmp/phase9-agent09-pycache.XXXXXX)
PYTHONPYCACHEPREFIX="$tmp_pycache" python3 -m py_compile scripts/validate_tallow_contracts.py scripts/phase1_smoke_ladder.py
rc=$?
printf 'py_compile_exit=%s\n' "$rc"
rm -rf "$tmp_pycache"
exit "$rc"
```

Output:

```text
--- py_compile safe redirected cache ---
py_compile_exit=0
```

### 5. Phase 1 smoke feasibility and existing report readback

I did not run the canonical Phase 1 smoke command because even with `--skip-build --skip-targeted-tests`, it runs `cargo check --locked`, invokes `tallow doctor`, and writes reports/artifacts. This report-only agent is scoped to writing only this report. I inspected the CLI and existing Phase 1 report instead.

Command:

```bash
python3 scripts/phase1_smoke_ladder.py --help 2>&1
printf '\n--- existing phase1 smoke report summary ---\n'
python3 - <<'PY'
from pathlib import Path
import json
p=Path('artifacts/phase1/phase1_smoke_ladder_report.json')
if not p.exists():
    print('existing_phase1_report=missing')
else:
    doc=json.loads(p.read_text())
    print(f"existing_phase1_report_passed={doc.get('passed')}")
    print(f"existing_phase1_report_summary={doc.get('summary')}")
    print(f"existing_phase1_report_active_blockers={doc.get('active_blockers')}")
    print(f"existing_phase1_report_finished_at={doc.get('finished_at')}")
PY
```

Output:

```text
usage: phase1_smoke_ladder.py [-h] [--tallow-binary TALLOW_BINARY]
                              [--report-path REPORT_PATH] [--skip-build]
                              [--skip-targeted-tests]

Run Linux/CachyOS Phase 1 Tallow smoke ladder

options:
  -h, --help            show this help message and exit
  --tallow-binary TALLOW_BINARY
                        Tallow binary to smoke test
  --report-path REPORT_PATH
                        JSON report output path
  --skip-build          Do not run cargo build --bin tallow before binary
                        checks
  --skip-targeted-tests
                        Skip targeted browser/codegen regression tests

--- existing phase1 smoke report summary ---
existing_phase1_report_passed=True
existing_phase1_report_summary={'pass': 14, 'warn': 0, 'fail': 0}
existing_phase1_report_active_blockers=[]
existing_phase1_report_finished_at=2026-06-13T08:28:43.146591+00:00
```

### 6. Existing artifact manifest hash baseline

Command:

```bash
python3 - <<'PY'
import hashlib, json
from pathlib import Path
root=Path('.')
manifests=[]
for rel in ['artifacts/phase2','artifacts/phase3','artifacts/phase4','artifacts/phase5','artifacts/phase6','artifacts/phase7','artifacts/phase9']:
    base=root/rel
    if base.exists():
        manifests.extend(sorted(base.rglob('artifact_manifest.json')))
print(f'artifact_manifests_found={len(manifests)}')
for manifest in manifests:
    doc=json.loads(manifest.read_text())
    failures=[]
    checked=0
    for item in doc.get('files', []):
        if not item.get('exists', True):
            continue
        path_text=item.get('path','')
        rel=Path(path_text)
        candidates=[]
        if rel.is_absolute():
            candidates.append(rel)
        else:
            candidates += [root/rel, manifest.parent/rel]
        path=next((p for p in candidates if p.exists()), None)
        if path is None:
            failures.append(f'missing:{path_text}')
            continue
        checked += 1
        expected=item.get('sha256')
        if expected:
            actual=hashlib.sha256(path.read_bytes()).hexdigest()
            if actual != expected:
                failures.append(f'hash:{path_text}')
    print(f'{manifest}: schema={doc.get("schema_version")} files_checked={checked} failures={len(failures)}')
    for f in failures[:5]: print(f'  {f}')
PY
```

Output:

```text
artifact_manifests_found=17
artifacts/phase2/request-plan-runs/live-policy-preflight-proof/artifact_manifest.json: schema=tallow.artifact_manifest.v1 files_checked=3 failures=0
artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof/artifact_manifest.json: schema=tallow.artifact_manifest.v1 files_checked=12 failures=0
artifacts/phase3/artifact_manifest.json: schema=tallow.phase3_artifact_manifest.v1 files_checked=0 failures=0
artifacts/phase4/browser-fallback-service-local/artifact_manifest.json: schema=tallow.artifact_manifest.v1 files_checked=5 failures=0
artifacts/phase5/extraction_rows/artifact_manifest.json: schema=tallow.artifact_manifest.v1 files_checked=4 failures=0
artifacts/phase6/adaptive-scheduler-local/artifact_manifest.json: schema=tallow.artifact_manifest.v1 files_checked=12 failures=0
artifacts/phase6/adaptive-scheduler-local/jobs/job_0000_local_status_dde5485177de/artifact_manifest.json: schema=tallow.artifact_manifest.v1 files_checked=2 failures=0
artifacts/phase6/adaptive-scheduler-local/jobs/job_0001_local_graphql_a73f2242244c/artifact_manifest.json: schema=tallow.artifact_manifest.v1 files_checked=2 failures=0
artifacts/phase6/adaptive-scheduler-local/jobs/job_0002_local_retry_644b9687eb42/artifact_manifest.json: schema=tallow.artifact_manifest.v1 files_checked=3 failures=0
artifacts/phase6/blocked-proof/artifact_manifest.json: schema=tallow.artifact_manifest.v1 files_checked=6 failures=0
artifacts/phase6/dlq-proof/artifact_manifest.json: schema=tallow.artifact_manifest.v1 files_checked=8 failures=0
artifacts/phase6/dlq-proof/jobs/job_0000_always500_9495b3b59f60/artifact_manifest.json: schema=tallow.artifact_manifest.v1 files_checked=3 failures=0
artifacts/phase6/resume-proof/artifact_manifest.json: schema=tallow.artifact_manifest.v1 files_checked=10 failures=0
artifacts/phase6/resume-proof/jobs/job_0000_resume_one_07dbda735754/artifact_manifest.json: schema=tallow.artifact_manifest.v1 files_checked=2 failures=0
artifacts/phase6/resume-proof/jobs/job_0001_resume_two_070467d74c33/artifact_manifest.json: schema=tallow.artifact_manifest.v1 files_checked=2 failures=0
artifacts/phase7/local-artifacts-replay-observability/artifact_manifest.json: schema=tallow.artifact_manifest.v1 files_checked=7 failures=0
artifacts/phase7/local-artifacts-replay-observability/bundles/local-get-post-graphql-runtime-proof-bundle/artifact_manifest.json: schema=tallow.artifact_manifest.v1 files_checked=12 failures=0
```

### 7. Post-write report file verification (recorded before this command log section was inserted)

Command:

```bash
git status --short -- docs/mega/phase9-compliance-vault-retention-10agent/agent-09-validation-matrix.md
python3 - <<'PY'
from pathlib import Path
p=Path('docs/mega/phase9-compliance-vault-retention-10agent/agent-09-validation-matrix.md')
text=p.read_text()
print(f'bytes={p.stat().st_size}')
print(f'lines={text.count(chr(10))}')
print('contains_acceptance_blockers=' + str('## Acceptance blockers' in text))
print('contains_broken_n03=' + str('Authorization: Bearer ***' in text))
PY
```

Output:

```text
?? docs/mega/phase9-compliance-vault-retention-10agent/agent-09-validation-matrix.md
bytes=29118
lines=493
contains_acceptance_blockers=True
contains_broken_n03=False
```

## Manifest-required and common gate matrix

| Gate ID | Source | Canonical command | Report-only status | Expected for acceptance | Blocking condition |
|---|---|---|---|---|---|
| G-01 | Phase 9 `required_gates` | `python3 scripts/validate_tallow_contracts.py --report-path artifacts/phase2/contract_validation_report.json` | Baseline validator run without report path: **PASS**, `contract validation passed`. | Must pass after Phase 9 adds compliance/vault/retention/audit schema checks and writes the canonical report. | Any violation, missing Phase 9 schema/index entry, or validator not extended to cover Phase 9 contracts. |
| G-02 | Phase 9 `required_gates` and common final gate | `python3 scripts/phase1_smoke_ladder.py --skip-build --skip-targeted-tests` | Not executed by this report-only agent due artifact-writing side effects; existing report is green: `pass=14 warn=0 fail=0`. | Integration/QA must rerun after Phase 9 changes and get `Summary: pass=14 warn=0 fail=0`, `active_blockers=[]`. | Non-zero exit, any active blocker, or skipped rerun after source/script changes. |
| G-03 | Common preflight | `pwd` | **PASS**, `/mnt/Personal/Nixe`. | CWD must be exact repo root. | Wrong workspace path. |
| G-04 | Common preflight | `git status --short` | Scoped status recorded; worktree intentionally dirty/untracked. | Record dirty state; do not revert unrelated work; stop on collision. | Required Phase 9 edit collides with unrelated dirty work or final report omits dirty-state caveat. |
| G-05 | Common preflight | `cargo check` | Not required by Phase 9 manifest; not run by this report-only agent. | Recommended if `src/browser/compliance.rs` or `src/browser/privacy.rs` changes. Use normal repo target or a temp `CARGO_TARGET_DIR` if report-only. | Rust changes without `cargo check` or failing check. |
| G-06 | Common final | Status-doc presence command from manifest | Not run; no shared docs edited by this agent. | Integration should run after status docs update and print `status docs present`. | Missing status docs or accepted status without updates. |

## Focused Phase 9 validation matrix

| ID | Requirement / acceptance target | Proposed command or probe | Expected acceptance evidence | Current observed status | Blocks acceptance? |
|---|---|---|---|---|---|
| V-01 | Vault reference schema exists and forbids inline secrets | Add `schemas/tallow/vault-reference.schema.json`; validate with `python3 scripts/validate_tallow_contracts.py --report-path artifacts/phase9/contract_validation_report.json`. | Schema defines reference-only IDs/providers/scopes, e.g. `vault_ref`, `provider=fake/local/env/none`, secret material prohibited, indexed in `contract-index.json`. | Only target manifest has `auth_ref` string; no dedicated vault schema. | **Yes**. |
| V-02 | Fake/local resolver never stores or prints real secrets | Proposed: `python3 -B -m unittest tests.test_phase9_compliance_vault_retention -v` | Tests prove fake resolver returns redacted handles/metadata only, rejects literal tokens/passwords/API keys, and emits audit entries without secret values. | No Phase 9 tests; no vault script found. | **Yes**. |
| V-03 | Compliance audit report schema exists | Add `schemas/tallow/compliance-audit-report.schema.json`; contract validator enforces required keys. | Report schema covers manifest/run IDs, target compliance metadata, policy decision, vault refs, PII scan summary, redaction status, retention plan, approvals, non-claims, and artifact hashes. | No compliance audit schema/index entry. | **Yes**. |
| V-04 | Target/run compliance gate validates legal metadata without choosing legal policy | Proposed: `python3 scripts/run_compliance_gate.py --target-manifest <fixture> --artifact-manifest <fixture> --report artifacts/phase9/local-compliance-proof/compliance_audit_report.json --local-only` | Passes only when every target has `source_authority`, `purpose`, `legal_basis`, `pii_policy`, `retention_days`, `robots_mode`; reports unknown/approval-required choices without overriding human/legal decisions. | Existing target-manifest schema requires these fields, but no Phase 9 gate/report proof exists. | **Yes**. |
| V-05 | Redaction / PII scanner over local proof artifacts | Proposed: `python3 scripts/scan_compliance_artifacts.py --artifact-manifest <manifest> --report .../pii_redaction_report.json` | Scans local artifacts only; fails on unredacted email/phone/SSN/credit-card/API-token patterns unless artifact class explicitly allows and has approval; records counts only, not raw PII. | Rust `src/browser/privacy.rs` has PII scanner primitives, but no script/tests/artifact scan report. | **Yes**. |
| V-06 | Retention dry-run plan | Proposed: `python3 scripts/retention_plan.py --artifact-manifest <manifest> --dry-run --report .../retention_plan.json` | Emits `tallow.retention_plan.v1` with candidates, `delete_after_utc`, bytes, reasons, approval status, and `destructive_actions_executed=false`. | Artifact manifest has `retention.retention_days`; no retention script or Phase 9 plan. | **Yes**. |
| V-07 | Destructive purge/delete fails closed by default | Negative test: `python3 scripts/retention_plan.py --artifact-manifest <manifest> --execute` | Non-zero exit; no files deleted; explicit `human_approval_required` / `destructive_retention_refused`. | No retention tool/tests. | **Yes**. |
| V-08 | Compliance audit includes artifact hash integrity | Proposed hash checker over `artifacts/phase9/local-compliance-proof/artifact_manifest.json`. | Phase 9 artifact manifest hash-checks audit report, PII scan, retention plan, command log, and source fixture artifacts. | `artifacts/phase9` missing. Prior-phase manifests hash-check clean but do not prove Phase 9. | **Yes**. |
| V-09 | Live/external, real-vault, and legal-choice human gates are enforced | Negative probes with `--network-scope live`, `--vault-provider real`, `legal_basis=unknown` without approval. | Each exits non-zero before network/vault/destructive action and writes a local audit refusal report. | Manifest lists human gates; no executable Phase 9 enforcement proof. | **Yes**. |
| V-10 | Policy docs updated for Linux/local proof | Inspect `docs/operations/target-policy.md` and any `docs/operations/**compliance**`. | Docs show Linux-native commands, local/no-secret examples, destructive purge warning, and non-claims. | Current `target-policy.md` is PowerShell-oriented for `policy_manifest_validate.ps1`; no Phase 9 compliance op doc found in inventory. | **Yes** for acceptance docs. |
| V-11 | Python compile gate for new Phase 9 scripts/tests | `PYTHONPYCACHEPREFIX=/tmp/phase9-pycache python3 -m py_compile scripts/*compliance*.py scripts/*vault*.py scripts/*retention*.py tests/*compliance*.py tests/*policy*.py` | Exit `0`, no syntax errors. | Existing relevant Python gates compile; Phase 9 Python scripts/tests absent. | **Yes** if scripts/tests are added and not compiled. |
| V-12 | Unit tests for positive local/no-secret proof | `python3 -B -m unittest discover -s tests -p '*compliance*.py' -v`; `python3 -B -m unittest discover -s tests -p '*policy*.py' -v` | Tests pass and cover local audit report, vault fake resolver, redaction, retention dry-run, artifact hashes. | Inventory found no compliance/policy tests. | **Yes**. |
| V-13 | Contract validator additions | `python3 scripts/validate_tallow_contracts.py --report-path artifacts/phase9/contract_validation_report.json` | Validator checks new schemas/index entries and rejects malformed compliance audit/vault/retention fixtures. | Baseline validator passes but only checks Phase 2/5 contracts plus artifact manifest required keys. | **Yes**. |
| V-14 | Status and blocker reconciliation after integration | Check `.hermes/project-memory.md`, blocker register, capability matrix, execution log. | `BLK-015` may move only to local/no-secret Phase 9 complete if all gates pass; production/real-vault/live/legal choices remain explicitly human-gated. | This report did not edit shared status docs. | **Yes** before final acceptance. |

## Proposed final gate bundle after serial integration

Run these only after Phase 9 implementation exists and local artifact writes are allowed by the integration/QA context.

```bash
# 1. Python syntax gate for Phase 9 tools/tests.
python3 -m py_compile \
  scripts/*compliance*.py \
  scripts/*vault*.py \
  scripts/*retention*.py \
  tests/*compliance*.py \
  tests/*policy*.py

# 2. Focused Phase 9 unit tests.
python3 -B -m unittest discover -s tests -p '*compliance*.py' -v
python3 -B -m unittest discover -s tests -p '*policy*.py' -v

# 3. Contract validation, extended for Phase 9 schemas.
python3 scripts/validate_tallow_contracts.py \
  --report-path artifacts/phase9/local-compliance-proof/contract_validation_report.json

# 4. Positive local/no-secret compliance proof.
python3 scripts/run_compliance_gate.py \
  --target-manifest artifacts/phase9/fixtures/local-compliance.target-manifest.v2.json \
  --artifact-manifest artifacts/phase9/fixtures/local-artifact-manifest.json \
  --vault-mode fake-local \
  --network-scope local \
  --report artifacts/phase9/local-compliance-proof/compliance_audit_report.json

# 5. PII/redaction scan over local proof artifacts.
python3 scripts/scan_compliance_artifacts.py \
  --artifact-manifest artifacts/phase9/local-compliance-proof/artifact_manifest.json \
  --report artifacts/phase9/local-compliance-proof/pii_redaction_report.json

# 6. Retention dry-run only.
python3 scripts/retention_plan.py \
  --artifact-manifest artifacts/phase9/local-compliance-proof/artifact_manifest.json \
  --dry-run \
  --report artifacts/phase9/local-compliance-proof/retention_plan.json

# 7. Artifact manifest integrity check.
python3 scripts/package_artifact_bundle.py \
  --source-dir artifacts/phase9/local-compliance-proof \
  --bundle-dir artifacts/phase9/local-compliance-proof/bundle \
  --manifest-out artifacts/phase9/local-compliance-proof/artifact_manifest.json
python3 - <<'PY'
import hashlib, json
from pathlib import Path
root=Path('/mnt/Personal/Nixe')
manifest=root/'artifacts/phase9/local-compliance-proof/artifact_manifest.json'
doc=json.loads(manifest.read_text())
fail=[]
checked=0
for item in doc.get('files', []):
    if not item.get('exists', True):
        continue
    p=root/item['path']
    checked += 1
    if hashlib.sha256(p.read_bytes()).hexdigest() != item.get('sha256'):
        fail.append(item['path'])
print(f'phase9_hash_check files_checked={checked} failures={len(fail)}')
raise SystemExit(1 if fail else 0)
PY

# 8. Required regression gates from manifest.
python3 scripts/validate_tallow_contracts.py --report-path artifacts/phase2/contract_validation_report.json
python3 scripts/phase1_smoke_ladder.py --skip-build --skip-targeted-tests
```

Expected final outputs:

- all positive gates exit `0`;
- contract validation prints `contract validation passed`;
- Phase 1 smoke prints `Summary: pass=14 warn=0 fail=0`;
- Phase 9 hash check prints `phase9_hash_check files_checked=<n> failures=0`;
- compliance audit report states `local_no_secret_proof=true`, `live_external_network=false`, `real_vault_access=false`, `destructive_retention_executed=false`.

## Required negative / fail-closed tests

These must be automated before acceptance. Expected failures are desirable and should not be papered over.

| Negative ID | Probe | Expected result |
|---|---|---|
| N-01 | Target manifest with missing `compliance.legal_basis` or `retention_days`. | Non-zero; no run/audit accepted; violation points to exact target. |
| N-02 | `legal_basis=unknown` or `source_authority=unknown` without `requires_approval=true` / `approval_ref`. | Non-zero or approval-required refusal report; no acceptance claim. |
| N-03 | Inline secret in headers/body/auth field, for example an inline bearer token header. | Non-zero before network I/O; report redacts secret and records only pattern/type. |
| N-04 | `auth_ref` points to unsupported real vault provider without explicit human approval. | Non-zero; no vault/network call attempted. |
| N-05 | Fake vault resolver attempts to return raw secret material. | Unit test fails; resolver API must return redacted handle/metadata only. |
| N-06 | Local artifact contains unredacted email/phone/SSN/credit-card/token while policy is `redact` or `block`. | Non-zero; PII report contains counts/types only and no raw PII. |
| N-07 | Artifact manifest file SHA-256 mismatch. | Hash gate exits non-zero; compliance audit cannot be accepted. |
| N-08 | Retention command invoked with `--execute` / purge/delete without approval. | Non-zero; no files deleted; explicit `destructive_retention_refused`. |
| N-09 | `artifact_policy.capture_body=full`, screenshots, or HAR without approval. | Non-zero or approval-required report; no raw/full capture in proof artifacts. |
| N-10 | Live/external URL or `--network-scope live` in Phase 9 proof. | Non-zero before network I/O unless Aamir explicitly approves; local/no-secret acceptance cannot use it. |
| N-11 | Robots mode `off` or `advisory` where strict policy required by fixture. | Non-zero or warning escalated to approval-required according to documented policy. |
| N-12 | Compliance audit report itself contains secret/PII literals. | PII/redaction scan fails the proof. |

## Acceptance blockers

Phase 9 acceptance should be blocked until all of these are true:

1. **Schema/contracts:** vault-reference, compliance-audit-report, and retention-plan schemas are present, indexed, and validated by `scripts/validate_tallow_contracts.py`.
2. **Linux-native tools:** local/no-secret compliance gate, fake vault resolver, PII/redaction scanner, and retention dry-run planner exist under the allowed script scope.
3. **Tests:** focused `tests/**compliance**` and/or `tests/**policy**` cover positive local proof and all fail-closed cases above.
4. **Artifacts:** `artifacts/phase9/local-compliance-proof/` contains compliance audit, PII/redaction report, retention dry-run plan, command log, and hash-checked `artifact_manifest.json`.
5. **No forbidden side effects:** proof shows no live external scraping, no real secrets/vault access, no destructive purge/delete, no legal-policy choice made by automation, no deploy/publish, no paid API, and no Windows dependency.
6. **Regression gates:** manifest-required contract validation and Phase 1 smoke rerun pass after integration.
7. **Status docs:** blocker register and status docs accurately say `BLK-015` is closed only for local/no-secret Phase 9 proof, with real vault/live/destructive/legal production work still human-gated unless separately approved.

Until then, `BLK-015` should remain **Open / Phase 9 pending**.
