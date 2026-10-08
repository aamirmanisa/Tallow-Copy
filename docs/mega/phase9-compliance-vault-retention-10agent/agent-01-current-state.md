# Agent 01 — Phase 9 Current-State and BLK-015 Audit

Phase: `phase9-compliance-vault-retention` — Compliance, vault-backed auth, redaction, retention, and audit gates  
Mode: report-only current-state audit  
Workspace: `/mnt/Personal/Nixe`  
Assigned output: `docs/mega/phase9-compliance-vault-retention-10agent/agent-01-current-state.md`

## Scope and safety boundary

This audit only read existing repository state and wrote this assigned report file. I did **not** run live external scraping/crawling, touch real secrets, configure a real credential vault, perform retention purge/delete/rewrite, make legal/compliance choices, deploy/publish, run paid APIs, or edit shared source/docs/artifacts.

Phase 9 is currently the next pending autopilot phase in `.hermes/phase-autopilot.yaml` and is explicitly bounded to local/no-secret compliance gate proof unless Aamir approves real vault or production policy work.

## Current BLK-015 state

**Status: BLK-015 remains open for Phase 9 production compliance enforcement.**

Authoritative status docs agree:

- `.hermes/phase-autopilot.yaml` marks `phase9-compliance-vault-retention` as `pending`, blockers `[BLK-015]`, with required gates:
  - `python3 scripts/validate_tallow_contracts.py --report-path artifacts/phase2/contract_validation_report.json`
  - `python3 scripts/phase1_smoke_ladder.py --skip-build --skip-targeted-tests`
- `docs/mega/tallow-1000x-blocker-register.md` records BLK-015 as: `Phase 7 Local Artifact/Replay Proof Complete / Phase 9 Open`.
- `docs/mega/tallow-1000x-capability-matrix.md` classifies compliance/privacy run gates as `Partial`, not production complete.
- `.hermes/project-memory.md` and `docs/mega/tallow-1000x-phase-execution-log.md` say Phase 2/4/7 provide local/non-live pieces only and keep production compliance, vault-backed auth, destructive retention purge, and live replay gated/deferred.

BLK-015 has advanced through prior local proofs, but the missing Phase 9 production-grade pieces are still: manifest/run compliance gates, vault-backed auth resolution, PII/redaction scanner, retention dry-run/purge controls, compliance audit report schema/output, and producer enforcement across runners.

## Already-proven local / non-live compliance pieces

### Phase 2 — contracts, fail-closed local runner, zero-I/O live preflight

Evidence inspected:

- `docs/mega/phase2-completion-10agent/final-integration-report.md`
- `docs/mega/phase2-completion-10agent/agent-03-auth-redaction.md`
- `docs/mega/phase2-completion-10agent/agent-07-artifact-compliance.md`
- `schemas/tallow/target-manifest-v2.schema.json`
- `schemas/tallow/artifact-manifest.schema.json`
- `artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof/artifact_manifest.json`
- `artifacts/phase2/request-plan-runs/live-policy-preflight-proof/artifact_manifest.json`

Proven local/non-live behaviors:

- `tallow.target_manifest.v2` has required target-level `compliance` metadata: `source_authority`, `purpose`, `legal_basis`, `pii_policy`, `retention_days`, and `robots_mode`.
- Target objects include `auth_ref` as a vault/secret reference string, while inline secrets are forbidden by convention/documentation; however, no resolver exists yet.
- Artifact policy models response body capture, screenshots, and HAR, and prior runner gates refuse unsupported capture modes before I/O.
- `tallow.artifact_manifest.v1` requires identity, file list, redaction, retention, and replay sections.
- The request-plan runner local proof emitted `tallow.artifact_manifest.v1` with `files=12`, `redaction=passed`, `retention_days=7`, and `safe_to_replay=False`.
- The live policy preflight proof emitted `tallow.artifact_manifest.v1` with `files=3`, `redaction=passed`, `retention_days=7`, `safe_to_replay=False`, and Phase 2 reports record `executed=0` / zero network requests.
- Phase 2 final report states sensitive literal headers, auth refs, browser fallback, HAR/screenshots/full capture, extraction refs, and unsupported semantics fail closed before network I/O in the local runner path.

Limits:

- Vault-backed auth execution is explicitly deferred.
- Live/external execution beyond zero-I/O policy preflight is deferred.
- Request-plan schema is still implicit in Python tooling; there is no standalone request-plan JSON Schema under `schemas/tallow/`.
- Phase 2 agent audits flagged historical redaction gaps around copied raw plan snapshots; final Phase 2 integration says these were tightened, but Phase 9 still needs a standalone compliance scanner to prove all current artifacts are secret/PII-safe.

### Phase 4 — browser fallback planner policy hooks and non-claims

Evidence inspected:

- `docs/mega/phase4-browser-fallback-service-10agent/final-integration-report.md`
- `docs/mega/phase4-browser-fallback-service-10agent/agent-05-compliance-security.md`
- `artifacts/phase4/browser-fallback-service-local/artifact_manifest.json`
- `src/browser/compliance.rs`
- `src/browser/privacy.rs`

Proven local/non-live behaviors:

- Phase 4 accepted only a pure local/non-live browser fallback planner.
- The planner emits reason-coded decisions, budget metadata, artifact-policy hook statuses, and pipe `unsupported_fail_closed` status.
- It does not launch Chrome, open CDP, perform network I/O, capture screenshots/HAR/DOM, reuse sessions/cookies, touch credentials, or claim production readiness.
- Phase 4 moved BLK-015 only for local/no-secret policy hooks and non-claims.

Important limits/risks found in Phase 4 evidence:

- `src/browser/compliance.rs` has useful auth-looking path denial for known retailer boundaries, DMCA/takedown queue handling, and image-hosting policy helpers, but it is not a manifest/run compliance gate.
- `ComplianceManager::is_scrape_allowed` allows unknown retailers as public data with a concern; Phase 4’s security audit explicitly says unknown external targets must fail closed in planner/proof mode.
- `src/browser/privacy.rs` has PII detection/redaction helpers and a `RetentionRegistry`, but these are not wired as artifact/run gates and do not purge data.
- The current Phase 4 artifact manifest declares `schema_version=tallow.artifact_manifest.v1` but lacks required `generated_at_utc`; this is a schema drift signal Phase 9 validation should catch or normalize.

### Phase 7 — artifact bundle, dry-run replay, metrics/dashboard

Evidence inspected:

- `docs/mega/phase7-artifacts-replay-observability-10agent/final-integration-report.md`
- `docs/mega/phase7-artifacts-replay-observability-10agent/agent-05-compliance-security.md`
- `artifacts/phase7/local-artifacts-replay-observability/artifact_manifest.json`

Proven local/non-live behaviors:

- Phase 7 added Linux-native metrics extraction, domain dashboard generation, dry-run failure replay planning, and artifact bundle packaging.
- Final Phase 7 proof artifact manifest has `schema=tallow.artifact_manifest.v1`, `files=7`, `redaction=passed`, `retention_days=7`, and `safe_to_replay=False`.
- Phase 7 replay planning defaults to dry-run/no-network and refuses live replay in the Linux-native proof path.
- Phase 7 final QA independently checked hashes for artifact manifest entries and bundle source/bundled pairs.

Limits:

- Phase 7 explicitly does not claim production incident automation, live replay, destructive retention purge/delete, or production compliance enforcement.
- Retention metadata exists, but no retention enforcement/purge exists.
- Artifact bundling is local proof only; Phase 9 still needs scanner/gate semantics before bundles can be treated as compliance-safe.

### Existing Rust helpers in scope

- `src/browser/privacy.rs` implements text PII scanning/redaction for email, phone, SSN, credit card, IP address, name, address, and date-of-birth-like patterns, plus content fingerprinting and a retention registry. Unit tests cover redaction, fingerprinting, and retention registry basics.
- `src/browser/compliance.rs` implements a `ComplianceManager` with retailer auth boundaries, auth-looking path denial, takedown queue processing, and image hosting policy decisions. Unit tests cover public product allow, authenticated path denial, DMCA auto-comply, and prohibited image brand.

These helpers are useful inputs, but Phase 9 must not treat them as production compliance gates until wired into manifest/run audit tooling with artifact-level proof.

## Existing files/surfaces relevant to Phase 9

Observed relevant in allowed/adjacent scope:

- Schemas:
  - `schemas/tallow/target-manifest-v2.schema.json`
  - `schemas/tallow/artifact-manifest.schema.json`
  - `schemas/tallow/error-taxonomy.schema.json`
  - `schemas/tallow/error-taxonomy.v1.json`
  - `schemas/tallow/contract-index.json`
- Existing scripts with policy/compliance names:
  - `scripts/policy_manifest_validate.ps1`
  - `scripts/cost_compliance_gate.ps1`
  - `scripts/line267_validate_cost_compliance.ps1`
  - `scripts/line262_validate_cost_compliance.ps1`
  - `scripts/validate_tallow_contracts.py` (not named policy/compliance, but central to Phase 9 required gate)
- Existing Phase 7 Linux-native scripts relevant to artifacts/replay:
  - `scripts/replay_failed_requests.py`
  - `scripts/package_artifact_bundle.py`
  - `scripts/extract_run_metrics.py`
  - `scripts/build_domain_dashboard.py`
- Rust helpers:
  - `src/browser/compliance.rs`
  - `src/browser/privacy.rs`
- Docs:
  - `docs/operations/target-policy.md`
  - `docs/operations/failure-replay.md`
  - `docs/operations/run-metrics.md`
  - `docs/operations/domain-dashboard.md`
  - `docs/architecture/artifact-bundle.md`
- Tests:
  - No `tests/**compliance**` files found by scoped search.
  - No root `tests/**policy**` files found by scoped search.
  - Existing relevant tests are mostly Phase 2/7 request-plan/artifact tests plus Rust unit tests inside `src/browser/privacy.rs` and `src/browser/compliance.rs`.
- Not found:
  - No `scripts/*vault*` files found in root `scripts/`.
  - No `scripts/*retention*` files found in root `scripts/`.

## Open Phase 9 gaps

1. **Vault-backed auth remains missing by design.**
   - `auth_ref` exists as metadata, but no fake/local resolver schema/tooling is present.
   - No real vault config should be added without Aamir approval.
   - Needed Phase 9-safe closure: a fake/local resolver that accepts only synthetic references and emits redacted audit records, never real secrets.

2. **Compliance audit report schema is missing.**
   - Artifact manifests carry redaction/retention/replay summaries, but there is no dedicated `tallow.compliance_audit_report.v1` schema/report tying together manifest policy, target compliance, redaction scan results, vault resolver status, retention plan, replay safety, and human-gate non-claims.

3. **PII/secret scanning is not a standalone gate.**
   - Rust text redaction helpers exist, but Phase 9 needs a local artifact scanner over JSON/text/NDJSON/CSV/metadata artifacts with deterministic findings and fail-closed behavior.
   - Binary/non-text captures such as screenshots/HAR/DOM/PDF should be denied or classified secret-bearing unless a later explicit redaction strategy exists.

4. **Retention is metadata-only; no dry-run plan gate exists.**
   - Artifact manifests include `retention_days` / `delete_after_utc`, but no Phase 9 retention planner exists.
   - Destructive purge/delete is forbidden for this phase unless Aamir explicitly approves. Closure should be a dry-run plan that lists would-delete candidates and refuses destructive execution by default.

5. **Policy docs/tooling are split and partially legacy.**
   - `docs/operations/target-policy.md` still documents PowerShell `scripts/policy_manifest_validate.ps1` as the pre-launch policy gate.
   - Phase 9 should prefer Linux-native tooling on CachyOS and can reuse/extend `scripts/validate_tallow_contracts.py` semantics rather than relying on PowerShell.

6. **Production legal choices remain human-gated.**
   - Manifest fields such as `legal_basis`, `source_authority`, `robots_mode`, `requires_approval`, and `approval_ref` can be validated for presence and safe defaults, but choosing/approving legal basis for real targets requires Aamir.

7. **Existing schema drift should be surfaced.**
   - Phase 4 artifact manifest has `schema_version=tallow.artifact_manifest.v1` but is missing required `generated_at_utc`; Phase 9 should include validation that catches missing required fields across proof manifests.

8. **Dirty-worktree collision risk is high.**
   - The repo has extensive pre-existing modified/deleted/untracked files across many areas. Phase 9 agents should preserve strict file ownership and avoid unrelated cleanup/reverts.

## Risks / blockers for Phase 9

- Accidentally converting local/no-secret gates into live execution or real vault work would violate the phase human gates.
- Retention purge/delete is explicitly forbidden; even a “cleanup” helper must default to dry-run and refuse destructive execution.
- Text-only redaction cannot make screenshots, HAR, DOM snapshots, PDFs, or full raw responses safe by itself.
- Legal/compliance acceptance criteria must be framed as schema/tooling gates, not legal advice or approval.
- Existing PowerShell policy scripts are not ideal for the default Linux/CachyOS target.
- The dirty worktree makes broad shared-source edits risky; the first closure slice should be small, additive, and testable.

## Recommended smallest Phase 9 closure slice

A safe Phase 9 close path should implement only local/no-secret proof, in this order:

1. **Schemas:** add local schemas under `schemas/tallow/**` for:
   - `vault-ref` / fake resolver input-output contract, with synthetic refs only;
   - `compliance-audit-report.v1`;
   - `retention-dry-run-plan.v1` if not embedded in the audit report.

2. **Linux-native scripts:** add stdlib-only Python tools under allowed names:
   - `scripts/vault_*` or `scripts/*vault*`: fake/local vault resolver that refuses real secret-looking refs and outputs only redacted hashes/status.
   - `scripts/compliance_*` or `scripts/*compliance*`: audit report generator that validates target manifests/artifact manifests, runs local PII/secret scans on safe proof artifacts, and emits `tallow.compliance_audit_report.v1`.
   - `scripts/retention_*` or `scripts/*retention*`: dry-run retention planner that emits candidate lists and refuses destructive purge unless a future human-approved flag/approval-ref path is added.

3. **Tests:** add `tests/**compliance**` and/or `tests/**policy**` local tests proving:
   - fake vault refs are accepted only when synthetic and never expose values;
   - literal secret/header/token patterns fail closed;
   - PII scanner catches representative local fixture data and emits redacted/hashes only;
   - retention planner dry-run lists expired candidates but performs no deletion;
   - compliance audit report includes explicit non-claims and preserves `safe_to_replay=false` unless a local fixture is truly replay-safe.

4. **Artifacts:** generate `artifacts/phase9/**` proof bundle using existing local Phase 2/7 artifacts as inputs. Do not scan large unrelated live scrape outputs.

5. **Docs:** update only scoped Phase 9/operations compliance docs after tests pass, preserving the boundary: no real vault config, no real secrets, no live scraping, no destructive purge, no legal approval.

6. **Gates:** run the Phase 9 required gates plus focused Phase 9 tests. Do not run live targets.

## Commands run and important outputs

### 1. Preflight worktree state

Command:

```sh
pwd && git status --short --branch
```

Important output:

```text
/mnt/Personal/Nixe
## master
 M .claude/commands/baseline-ui.md
 M .github/workflows/hackthecart-ci.yml
 M Cargo.lock
 M Cargo.toml
 ... many pre-existing modified/deleted/untracked files across .playwright-mcp/, crates/, docs/, scripts/, hackthecart/, tallow-search/, src/, tests/ ...
?? .hermes/
?? docs/mega/
?? docs/operations/
?? schemas/
?? scripts/...
?? src/browser/...
?? tests/...
```

Interpretation: the worktree is intentionally very dirty. I did not revert or modify unrelated files.

### 2. Read-only inventory and proof-manifest summary

Command:

```sh
python3 - <<'PY'
from pathlib import Path
import json
root=Path('/mnt/Personal/Nixe')
print('cwd', Path.cwd())
paths = [
 '.hermes/phase-autopilot.yaml',
 '.hermes/project-memory.md',
 'docs/mega/tallow-1000x-blocker-register.md',
 'docs/mega/tallow-1000x-capability-matrix.md',
 'docs/mega/tallow-1000x-phase-execution-log.md',
 'schemas/tallow/target-manifest-v2.schema.json',
 'schemas/tallow/artifact-manifest.schema.json',
 'scripts/validate_tallow_contracts.py',
 'scripts/run_tallow_request_plan.py',
 'scripts/replay_failed_requests.py',
 'scripts/package_artifact_bundle.py',
 'src/browser/compliance.rs',
 'src/browser/privacy.rs',
 'docs/operations/target-policy.md',
 'docs/mega/phase2-completion-10agent/final-integration-report.md',
 'docs/mega/phase4-browser-fallback-service-10agent/final-integration-report.md',
 'docs/mega/phase7-artifacts-replay-observability-10agent/final-integration-report.md',
]
for rel in paths:
    p=root/rel
    print(f'EXISTS {rel} {p.exists()}')
for rel in ['schemas/tallow/target-manifest-v2.schema.json','schemas/tallow/artifact-manifest.schema.json']:
    data=json.loads((root/rel).read_text())
    print(f'JSON_OK {rel} title={data.get("title")!r} required={data.get("required")}')
for rel in [
 'artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof/artifact_manifest.json',
 'artifacts/phase2/request-plan-runs/live-policy-preflight-proof/artifact_manifest.json',
 'artifacts/phase4/browser-fallback-service-local/artifact_manifest.json',
 'artifacts/phase7/local-artifacts-replay-observability/artifact_manifest.json',
]:
    p=root/rel
    if not p.exists():
        print(f'PROOF_MISSING {rel}')
        continue
    data=json.loads(p.read_text())
    files=data.get('files', [])
    print(f'PROOF {rel} schema={data.get("schema_version")} files={len(files)} redaction={data.get("redaction",{}).get("status")} retention_days={data.get("retention",{}).get("retention_days")} safe_to_replay={data.get("replay",{}).get("safe_to_replay")} generated_at_utc_present={"generated_at_utc" in data}')
PY
```

Output:

```text
cwd /mnt/Personal/Nixe
EXISTS .hermes/phase-autopilot.yaml True
EXISTS .hermes/project-memory.md True
EXISTS docs/mega/tallow-1000x-blocker-register.md True
EXISTS docs/mega/tallow-1000x-capability-matrix.md True
EXISTS docs/mega/tallow-1000x-phase-execution-log.md True
EXISTS schemas/tallow/target-manifest-v2.schema.json True
EXISTS schemas/tallow/artifact-manifest.schema.json True
EXISTS scripts/validate_tallow_contracts.py True
EXISTS scripts/run_tallow_request_plan.py True
EXISTS scripts/replay_failed_requests.py True
EXISTS scripts/package_artifact_bundle.py True
EXISTS src/browser/compliance.rs True
EXISTS src/browser/privacy.rs True
EXISTS docs/operations/target-policy.md True
EXISTS docs/mega/phase2-completion-10agent/final-integration-report.md True
EXISTS docs/mega/phase4-browser-fallback-service-10agent/final-integration-report.md True
EXISTS docs/mega/phase7-artifacts-replay-observability-10agent/final-integration-report.md True
JSON_OK schemas/tallow/target-manifest-v2.schema.json title='Tallow Target Manifest v2' required=['schema_version', 'manifest_id', 'targets', 'policy']
JSON_OK schemas/tallow/artifact-manifest.schema.json title='Tallow Run Artifact Manifest' required=['schema_version', 'artifact_id', 'launch_id', 'run_id', 'generated_at_utc', 'files', 'redaction', 'retention', 'replay']
PROOF artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof/artifact_manifest.json schema=tallow.artifact_manifest.v1 files=12 redaction=passed retention_days=7 safe_to_replay=False generated_at_utc_present=True
PROOF artifacts/phase2/request-plan-runs/live-policy-preflight-proof/artifact_manifest.json schema=tallow.artifact_manifest.v1 files=3 redaction=passed retention_days=7 safe_to_replay=False generated_at_utc_present=True
PROOF artifacts/phase4/browser-fallback-service-local/artifact_manifest.json schema=tallow.artifact_manifest.v1 files=5 redaction=not_required retention_days=30 safe_to_replay=True generated_at_utc_present=False
PROOF artifacts/phase7/local-artifacts-replay-observability/artifact_manifest.json schema=tallow.artifact_manifest.v1 files=7 redaction=passed retention_days=7 safe_to_replay=False generated_at_utc_present=True
```

### 3. Assigned Phase 9 report path pre-check

Command:

```sh
git status --short -- docs/mega/phase9-compliance-vault-retention-10agent/agent-01-current-state.md docs/mega/phase9-compliance-vault-retention-10agent
```

Output before this report was written:

```text
?? docs/mega/phase9-compliance-vault-retention-10agent/README.md
?? docs/mega/phase9-compliance-vault-retention-10agent/preflight-git-status-short.txt
```

Interpretation: the assigned report file did not exist yet; the Phase 9 directory already had untracked README/preflight files created by another process/agent. I left them unchanged.
