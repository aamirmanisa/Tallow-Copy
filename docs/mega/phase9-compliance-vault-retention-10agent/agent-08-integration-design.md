# Agent 08 — Integration Design / Smallest Closure Slice

Phase: `phase9-compliance-vault-retention` — Compliance, vault-backed auth, redaction, retention, and audit gates  
Role: `integration-design-smallest-closure-slice`  
Repo: `/mnt/Personal/Nixe`  
Mode: report-only; this pass wrote only this assigned report file and did not edit shared source/docs/artifacts.

## Executive summary

The smallest truthful Phase 9 closure slice is a **Linux-native, local/no-secret compliance gate proof** that validates already-local target/run/artifact contracts and emits a hashable audit packet. It must not configure or contact a real vault, resolve real secrets, crawl/scrape live targets, execute destructive retention purges, choose legal policy for the operator, or claim production/live readiness.

Recommended serial integration decision:

1. Add one schema for a Phase 9 compliance/audit gate report.
2. Add one Linux-native gate script that validates policy metadata, vault-reference shape, no-inline-secret rules, redaction status, retention dry-run planning, replay approval state, and zero-I/O live policy preflight evidence.
3. Add one focused test module under the allowed `tests/**compliance**` glob.
4. Generate one local proof packet under `artifacts/phase9/local-no-secret-compliance-proof/` using only local manifests/reports and zero network I/O.
5. Update scoped compliance operations docs after focused gates pass.
6. Leave BLK-015 production/live work explicitly deferred; Phase 9 acceptance should be “local/no-secret compliance gate proof complete / production deferred,” not “production compliance complete.”

Narrow closure claim:

> Phase 9 proves a local/no-secret compliance gate can fail closed on missing legal metadata, inline secrets, unsupported vault resolution, raw/unredacted artifacts, unsafe replay defaults, and destructive retention attempts, while producing a hashable audit report from zero-I/O policy-preflight artifacts. It does not claim live scraping/crawling, real vault integration, real secret resolution, destructive retention purge, legal approval, production compliance enforcement, deploy/release readiness, paid APIs, Windows support, or benchmark/performance readiness.

## Current inspected state

### Existing local foundations

The repo already has useful Phase 2/4/7 local foundations for Phase 9:

- `schemas/tallow/target-manifest-v2.schema.json`
  - target-level `compliance` requires `source_authority`, `purpose`, `legal_basis`, `pii_policy`, `retention_days`, and `robots_mode`.
  - target-level `auth_ref` exists as a reference field, but there is no real vault resolver in the allowed Linux-native path.
  - artifact policy supports `capture_body = none|redacted|full`; Phase 9 should fail `full` for the local closure slice unless explicit future approval exists.
- `schemas/tallow/artifact-manifest.schema.json`
  - requires `redaction`, `retention`, and `replay` sections.
  - file entries carry `redaction_status = not_applicable|redacted|raw|unknown`.
- `scripts/run_tallow_request_plan.py`
  - already blocks literal sensitive headers and unresolved secret/template references.
  - refuses `auth_ref` resolution before network I/O.
  - supports zero-I/O `--network-scope live --live-policy-preflight` policy proof.
- `artifacts/phase2/request-plan-runs/live-policy-preflight-proof/execution_report.json`
  - shows `network_scope = live`, `summary.executed = 0`, and request status `policy_preflight_passed`.
- `artifacts/phase7/local-artifacts-replay-observability/artifact_manifest.json`
  - shows `redaction.status = passed`, `replay.safe_to_replay = false`, `replay.requires_approval = true`, and local retention metadata.

### Gaps that keep BLK-015 open

Current inventory found no Phase 9 implementation artifacts yet:

- `scripts/*vault*`: 0 files.
- `scripts/*retention*`: 0 files.
- `tests/**compliance**`: 0 files.
- `tests/**policy**`: 0 files.
- `docs/operations/**compliance**`: 0 files.
- `artifacts/phase9/**`: 0 files.

There are older PowerShell policy/compliance scripts, but they are not the smallest Linux/CachyOS acceptance path:

- `scripts/policy_manifest_validate.ps1`
- `scripts/cost_compliance_gate.ps1`
- `scripts/line262_validate_cost_compliance.ps1`
- `scripts/line267_validate_cost_compliance.ps1`

`docs/operations/target-policy.md` also describes a PowerShell policy gate and legacy manifest examples, so Phase 9 should add a Linux-native compliance doc instead of relying on this as the acceptance gate.

## Smallest serial integration design

### Files to add/change

Implement the minimal local/no-secret closure with these files only:

1. `schemas/tallow/compliance-gate-report.schema.json` — new report contract for `tallow.compliance_gate_report.v1`.
2. `schemas/tallow/contract-index.json` — add the new schema to the existing contract index.
3. `scripts/validate_tallow_contracts.py` — add a minimal schema presence/shape check for the new report contract.
4. `scripts/compliance_gate.py` — Linux-native stdlib-only local compliance gate and audit report generator.
5. `tests/test_phase9_compliance_gate.py` — focused test-first coverage; name satisfies `tests/**compliance**`.
6. `docs/operations/compliance-gate.md` — scoped operator doc after tests pass; Linux/no-secret path first.
7. `artifacts/phase9/local-no-secret-compliance-proof/**` — generated proof packet after the gate passes.
8. `docs/mega/phase9-compliance-vault-retention-10agent/final-integration-report.md` — serial integrator report after implementation.
9. `docs/mega/phase9-compliance-vault-retention-10agent/final-independent-qa-report.md` — final QA only after gates pass.
10. Status docs after QA PASS only, if the phase owner chooses to synchronize them:
    - `docs/mega/tallow-1000x-blocker-register.md`
    - `docs/mega/tallow-1000x-capability-matrix.md`
    - `docs/mega/tallow-1000x-phase-execution-log.md`
    - `.hermes/project-memory.md`

Do **not** change `src/browser/compliance.rs` or `src/browser/privacy.rs` in the smallest slice. They contain useful local privacy/compliance primitives, but integrating Rust runtime behavior is not required to accept the Phase 9 local/no-secret gate and would widen the risk surface. Do not add real vault config, crawler execution, destructive retention deletion, deployment/release files, benchmark harnesses, or Windows paths.

### `schemas/tallow/compliance-gate-report.schema.json`

Suggested top-level contract:

```json
{
  "schema_version": "tallow.compliance_gate_report.v1",
  "generated_at_utc": "...",
  "passed": true,
  "mode": {
    "network_io_allowed": false,
    "network_io_performed": false,
    "secret_resolution_allowed": false,
    "secrets_resolved": false,
    "retention_delete_allowed": false,
    "retention_delete_performed": false
  },
  "inputs": {
    "target_manifest": {"path": "...", "sha256": "..."},
    "execution_report": {"path": "...", "sha256": "..."},
    "artifact_manifest": {"path": "...", "sha256": "..."}
  },
  "summary": {
    "target_count": 1,
    "policy_checks_passed": 1,
    "vault_refs_checked": 1,
    "inline_secret_violations": 0,
    "redaction_failures": 0,
    "retention_items_planned": 1,
    "audit_events": 1,
    "violations": 0,
    "warnings": 0
  },
  "policy": {"status": "passed", "checks": []},
  "vault": {"status": "reference_valid_no_secret_resolution", "refs": []},
  "redaction": {"status": "passed", "files_checked": []},
  "retention": {"status": "dry_run_planned", "items": []},
  "replay": {"status": "approval_required", "safe_to_replay": false},
  "audit": {"events": []},
  "violations": [],
  "warnings": [],
  "non_claims": {
    "live_external_scraping": false,
    "real_vault_configured": false,
    "real_secrets_resolved": false,
    "destructive_retention_purge": false,
    "legal_approval_granted": false,
    "production_compliance_enforcement": false,
    "deploy_or_publish": false,
    "paid_api_use": false,
    "windows_support": false
  }
}
```

Required invariants for local closure:

- `mode.network_io_allowed = false` and `mode.network_io_performed = false`.
- `mode.secret_resolution_allowed = false` and `mode.secrets_resolved = false`.
- `mode.retention_delete_allowed = false` and `mode.retention_delete_performed = false`.
- `non_claims` must explicitly deny live/prod/vault/purge/legal/deploy/paid/Windows claims.
- The report fails closed when any required input hash cannot be computed.

### `scripts/compliance_gate.py`

Purpose: validate the local/no-secret compliance closure packet and emit JSON + optional Markdown audit output.

Suggested CLI:

```bash
python3 scripts/compliance_gate.py \
  --target-manifest artifacts/phase9/local-no-secret-compliance-proof/phase9-local.target-manifest.v2.json \
  --execution-report artifacts/phase9/local-no-secret-compliance-proof/policy-preflight/execution_report.json \
  --artifact-manifest artifacts/phase9/local-no-secret-compliance-proof/policy-preflight/artifact_manifest.json \
  --output artifacts/phase9/local-no-secret-compliance-proof/compliance_gate_report.json \
  --audit-markdown artifacts/phase9/local-no-secret-compliance-proof/compliance_audit.md \
  --mode local-no-secret
```

Required behavior:

1. **Target manifest / policy checks**
   - Require `schema_version = tallow.target_manifest.v2`.
   - Require top-level `policy.allowlist`, `policy.denylist`, `policy.robots.mode`, and `policy.rate_limits`.
   - For the local closure fixture, require target `compliance.source_authority != unknown`, `legal_basis != unknown`, `purpose` non-empty, `pii_policy` in `no_pii_expected|redact|block`, `retention_days >= 1`, and `robots_mode = strict`.
   - Do not make legal choices; only validate explicit metadata already present in the manifest.
   - If `requires_approval = true`, require non-empty `approval_ref`; do not mark legal approval granted.

2. **Vault-reference / no-secret gate**
   - Permit only syntactic references such as `vault://local/<name>` for `auth_ref` in the local proof.
   - Do not resolve any vault references.
   - Emit `vault.status = reference_valid_no_secret_resolution` when refs are syntactically valid.
   - Fail if sensitive headers (`authorization`, `cookie`, `set-cookie`, `x-api-key`, `api-key`, `apikey`, `x-auth-token`, `x-csrf-token`) contain literal values.
   - Fail if any header/body value contains secret-like markers such as `vault://` outside `auth_ref`, `secret://`, `{{...}}`, `BEGIN PRIVATE KEY`, or common token prefixes.

3. **Execution report zero-I/O gate**
   - Require `schema_version = tallow.request_plan_run_report.v1`.
   - For the local proof, accept only the zero-I/O policy-preflight shape:
     - `mode.network_scope = live`
     - gate `live_policy_preflight.status = pass`
     - `summary.executed = 0`
     - `summary.attempts = 0`
     - every request has `status = policy_preflight_passed`
   - Fail if the report shows any executed external request.

4. **Redaction gate**
   - Require artifact manifest `schema_version = tallow.artifact_manifest.v1`.
   - Require `redaction.status = passed`.
   - Fail any file with `redaction_status = raw` or `unknown` unless `artifact_class` is explicitly non-sensitive and the report records why.
   - Fail if `artifact_policy.capture_body = full` appears in the local proof manifest.
   - Hash every referenced artifact that exists and record sizes/SHA-256 in the compliance report.

5. **Retention gate**
   - Require artifact manifest `retention.retention_days >= 1` and `delete_after_utc` parseable when present.
   - Emit a dry-run plan only; never delete, purge, rewrite, or truncate files.
   - Fail any CLI flag such as `--execute-retention`, `--purge`, `--delete`, or equivalent if added in the future without explicit human approval and tests.

6. **Replay gate**
   - Require `replay.safe_to_replay = false` and `replay.requires_approval = true` for the local closure artifact manifest.
   - Record this as an approval-required safety gate, not as a live replay capability.

7. **Audit output**
   - Emit deterministic JSON with sorted keys and stable lists where possible.
   - Emit Markdown summarizing pass/fail, input hashes, violations, warnings, and non-claims.
   - Exit `0` only when `passed = true`; exit non-zero on violations.

### Phase 9 local proof packet

Generate exactly one local proof packet under:

```text
artifacts/phase9/local-no-secret-compliance-proof/
```

Recommended files:

```text
artifacts/phase9/local-no-secret-compliance-proof/
  command-log.txt
  phase9-local.target-manifest.v2.json
  phase9-local.request-plan.v1.json
  policy-preflight/
    execution_report.json
    artifact_manifest.json
    request_plan.v1.json
    requests.jsonl
  compliance_gate_report.json
  compliance_audit.md
  artifact_manifest.json
```

The final `artifact_manifest.json` should use `schema_version = tallow.artifact_manifest.v1` and include the Phase 9 report, audit Markdown, command log, target manifest, request plan, and preflight artifacts. Its redaction/replay/retention sections must preserve the local closure semantics:

```json
{
  "redaction": {"status": "passed", "pii_policy": "phase9_local_no_secret_redacted"},
  "retention": {"retention_days": 7, "delete_after_utc": "..."},
  "replay": {"safe_to_replay": false, "requires_approval": true},
  "non_claims": {
    "live_external_scraping": false,
    "real_vault_configured": false,
    "real_secrets_resolved": false,
    "destructive_retention_purge": false,
    "legal_approval_granted": false,
    "production_compliance_enforcement": false,
    "windows_support": false
  }
}
```

If the existing artifact manifest schema does not permit `non_claims`, keep non-claims in `compliance_gate_report.json` and `compliance_audit.md`, and do not widen `artifact-manifest.schema.json` unless the serial integrator decides that schema change is necessary.

## Tests to write first

Create `tests/test_phase9_compliance_gate.py` before implementation.

### 1. RED: Linux-native Phase 9 gate is absent

Test:

- `python3 scripts/compliance_gate.py --help` is callable.
- `schemas/tallow/compliance-gate-report.schema.json` exists and declares `schema_version` const `tallow.compliance_gate_report.v1`.

Expected initial failure before implementation:

- `scripts/compliance_gate.py` missing.
- compliance report schema missing.

### 2. GREEN: happy-path local/no-secret proof passes

Test fixture:

- temp `tallow.target_manifest.v2` with one `https://example.com/status` target.
- `auth_ref = vault://local/example-token`.
- no sensitive literal headers.
- strict robots, allowlist, denylist, rate limit, explicit target compliance metadata.
- execution report matching zero-I/O live policy preflight: `executed=0`, `attempts=0`, `policy_preflight_passed`.
- artifact manifest with `redaction.status=passed`, `retention_days=7`, `safe_to_replay=false`, `requires_approval=true`.

Assertions:

- exit code `0`.
- `passed = true`.
- `mode.network_io_performed = false`.
- `mode.secrets_resolved = false`.
- `mode.retention_delete_performed = false`.
- `vault.status = reference_valid_no_secret_resolution`.
- `summary.inline_secret_violations = 0`.

### 3. GREEN: inline secrets fail closed

Tests:

- A target with `headers.Authorization = Bearer literal-token` fails.
- A target with `headers.X-Api-Key = abc123` fails.
- A body/header containing `{{SECRET}}` or `secret://...` outside `auth_ref` fails.

Assertions:

- exit code non-zero.
- violation code includes `inline_secret` or `unresolved_secret_reference`.
- output report, if written, has `passed = false` and `secrets_resolved = false`.

### 4. GREEN: unsafe redaction/artifact capture fails

Tests:

- artifact manifest with `redaction.status = failed` fails.
- file entry with `redaction_status = raw` fails.
- target artifact policy with `capture_body = full` fails for local proof.

### 5. GREEN: retention remains dry-run only

Tests:

- normal manifest produces retention items but no deletes.
- any future destructive flag such as `--execute-retention` fails immediately in this phase.
- report states `retention.status = dry_run_planned` and `retention_delete_performed = false`.

### 6. GREEN: zero-I/O preflight is enforced

Tests:

- execution report with `summary.executed > 0` fails.
- execution report with `attempts > 0` fails.
- request status other than `policy_preflight_passed` fails.

### 7. GREEN: contract validator includes the new schema

Test:

- `python3 scripts/validate_tallow_contracts.py --report-path <tmp>/contract_validation_report.json` passes after schema/index/validator changes.

## Implementation approach

1. Land the report schema and contract-index entry.
2. Extend `scripts/validate_tallow_contracts.py` with a narrow `validate_compliance_gate_report_contract` function that checks:
   - schema file exists and parses;
   - `schema_version.const == tallow.compliance_gate_report.v1`;
   - required keys include `schema_version`, `generated_at_utc`, `passed`, `mode`, `inputs`, `summary`, `policy`, `vault`, `redaction`, `retention`, `replay`, `audit`, `violations`, `warnings`, and `non_claims`.
3. Add test fixtures and run the RED tests.
4. Implement `scripts/compliance_gate.py` stdlib-only with no network libraries and no vault clients.
5. Run targeted tests and Python compile checks.
6. Generate the local proof packet:
   - create `phase9-local.target-manifest.v2.json` with explicit compliance metadata and a syntactic `vault://local/...` `auth_ref`;
   - build request plan using existing `scripts/build_tallow_request_plan.py`;
   - run existing `scripts/run_tallow_request_plan.py --network-scope live --live-policy-preflight` so no request executes;
   - run the new compliance gate over the manifest, execution report, and artifact manifest;
   - generate the final Phase 9 artifact manifest and command log.
7. Update `docs/operations/compliance-gate.md` after commands pass.
8. Run required gates.
9. Run final independent QA; only then synchronize status docs.

## Gates to run for serial acceptance

Run these from `/mnt/Personal/Nixe`.

### Test-first and focused gates

```bash
python3 -B -m unittest tests.test_phase9_compliance_gate -v
python3 -m py_compile scripts/compliance_gate.py tests/test_phase9_compliance_gate.py scripts/validate_tallow_contracts.py
python3 scripts/validate_tallow_contracts.py --report-path artifacts/phase2/contract_validation_report.json
```

### Local proof-generation gates

```bash
python3 scripts/build_tallow_request_plan.py \
  --input artifacts/phase9/local-no-secret-compliance-proof/phase9-local.target-manifest.v2.json \
  --output artifacts/phase9/local-no-secret-compliance-proof/phase9-local.request-plan.v1.json

python3 scripts/run_tallow_request_plan.py \
  --plan artifacts/phase9/local-no-secret-compliance-proof/phase9-local.request-plan.v1.json \
  --output-dir artifacts/phase9/local-no-secret-compliance-proof/policy-preflight \
  --network-scope live \
  --live-policy-preflight \
  --fail-on-unsupported

python3 scripts/compliance_gate.py \
  --target-manifest artifacts/phase9/local-no-secret-compliance-proof/phase9-local.target-manifest.v2.json \
  --execution-report artifacts/phase9/local-no-secret-compliance-proof/policy-preflight/execution_report.json \
  --artifact-manifest artifacts/phase9/local-no-secret-compliance-proof/policy-preflight/artifact_manifest.json \
  --output artifacts/phase9/local-no-secret-compliance-proof/compliance_gate_report.json \
  --audit-markdown artifacts/phase9/local-no-secret-compliance-proof/compliance_audit.md \
  --mode local-no-secret
```

Acceptance checks on generated reports:

- `compliance_gate_report.json` has `passed = true`.
- `network_io_performed = false`.
- `secrets_resolved = false`.
- `retention_delete_performed = false`.
- `summary.inline_secret_violations = 0`.
- `vault.status = reference_valid_no_secret_resolution`.
- `replay.safe_to_replay = false` and approval remains required.

### Regression gates required by the Phase 9 manifest

```bash
python3 scripts/validate_tallow_contracts.py --report-path artifacts/phase2/contract_validation_report.json
python3 scripts/phase1_smoke_ladder.py --skip-build --skip-targeted-tests
```

Expected gate standards, based on current project conventions:

- contract validator exits `0` and reports `passed=True` / `violations_count=0`.
- Phase 1 smoke exits `0` and preserves the non-live smoke summary, currently expected around `pass=14 warn=0 fail=0` in post-Phase-2+ runs.

I did **not** run these write-producing gates in this report-only pass because agents 01-09 may write only their assigned report file. The serial integrator should run them after implementing the slice.

## Out-of-scope non-claims / hard stops

The integration must explicitly **not** claim or perform:

- live external scraping or crawling;
- live replay;
- real secrets, real credentials, or real vault configuration;
- resolution of `auth_ref` to secret material;
- destructive retention purge/delete/rewrite/truncate;
- legal approval, legal sufficiency, or operator policy choice;
- production/live compliance enforcement;
- browser fallback execution, screenshot capture, HAR capture, or credentialed browser session handoff;
- deployment, publishing, release tagging, package upload, or remote service changes;
- paid API usage;
- Windows support;
- benchmark/performance superiority.

## Exact commands run by Agent 08 and outputs

### Command 1

```bash
pwd && git status --short -- docs/mega/phase9-compliance-vault-retention-10agent/agent-08-integration-design.md && python3 -c "from pathlib import Path; root=Path('/mnt/Personal/Nixe'); checks=['schemas/tallow/target-manifest-v2.schema.json','schemas/tallow/artifact-manifest.schema.json','scripts/validate_tallow_contracts.py','scripts/build_tallow_request_plan.py','scripts/run_tallow_request_plan.py','scripts/replay_failed_requests.py','scripts/package_artifact_bundle.py','scripts/extract_run_metrics.py','scripts/build_domain_dashboard.py','src/browser/compliance.rs','src/browser/privacy.rs','docs/operations/target-policy.md']; [print(f'{p}: {((root/p).exists())}') for p in checks]"
```

Output:

```text
/mnt/Personal/Nixe
schemas/tallow/target-manifest-v2.schema.json: True
schemas/tallow/artifact-manifest.schema.json: True
scripts/validate_tallow_contracts.py: True
scripts/build_tallow_request_plan.py: True
scripts/run_tallow_request_plan.py: True
scripts/replay_failed_requests.py: True
scripts/package_artifact_bundle.py: True
scripts/extract_run_metrics.py: True
scripts/build_domain_dashboard.py: True
src/browser/compliance.rs: True
src/browser/privacy.rs: True
docs/operations/target-policy.md: True
```

Notes: `git status --short -- docs/.../agent-08-integration-design.md` printed no line before this report was written, meaning the assigned output file was not yet tracked/modified at that moment.

### Command 2

```bash
python3 -c "from pathlib import Path; root=Path('/mnt/Personal/Nixe'); groups={'scripts_policy': root.glob('scripts/*policy*'), 'scripts_compliance': root.glob('scripts/*compliance*'), 'scripts_vault': root.glob('scripts/*vault*'), 'scripts_retention': root.glob('scripts/*retention*'), 'tests_compliance': root.glob('tests/**/test*compliance*'), 'tests_policy': root.glob('tests/**/test*policy*'), 'docs_operations_compliance': root.glob('docs/operations/*compliance*'), 'artifacts_phase9': (root/'artifacts/phase9').glob('**/*') if (root/'artifacts/phase9').exists() else []};
for name, it in groups.items():
    vals=sorted(str(p.relative_to(root)) for p in it if p.is_file())
    print(f'{name}: {len(vals)}')
    for v in vals[:20]: print(f'  {v}')"
```

Output:

```text
scripts_policy: 3
  scripts/check_tallow_search_policy.sh
  scripts/line267_policy.json
  scripts/policy_manifest_validate.ps1
scripts_compliance: 3
  scripts/cost_compliance_gate.ps1
  scripts/line262_validate_cost_compliance.ps1
  scripts/line267_validate_cost_compliance.ps1
scripts_vault: 0
scripts_retention: 0
tests_compliance: 0
tests_policy: 0
docs_operations_compliance: 0
artifacts_phase9: 0
```

### Command 3

```bash
python3 -c "import json; from pathlib import Path; root=Path('/mnt/Personal/Nixe'); tm=json.loads((root/'schemas/tallow/target-manifest-v2.schema.json').read_text()); am=json.loads((root/'schemas/tallow/artifact-manifest.schema.json').read_text()); compliance=tm['$defs']['compliance']; artifact_policy=tm['$defs']['artifactPolicy']; print('target_manifest_compliance_required=' + ','.join(compliance['required'])); print('target_manifest_compliance_pii_policy=' + ','.join(compliance['properties']['pii_policy']['enum'])); print('target_manifest_has_auth_ref=' + str('auth_ref' in tm['$defs']['target']['properties'])); print('target_manifest_artifact_capture_body=' + ','.join(artifact_policy['properties']['capture_body']['enum'])); print('artifact_manifest_required=' + ','.join(am['required'])); print('artifact_manifest_file_redaction_status=' + ','.join(am['$defs']['file']['properties']['redaction_status']['enum'])); print('artifact_manifest_replay_required=' + ','.join(am['$defs']['replay']['required']))"
```

Output:

```text
Traceback (most recent call last):
  File "<string>", line 1, in <module>
KeyError: ''
```

Notes: this failed because the shell expanded `$defs` inside the double-quoted Python command. I reran the same inspection with shell-safe quoting in Command 4.

### Command 4

```bash
python3 -c 'import json; from pathlib import Path; root=Path("/mnt/Personal/Nixe"); tm=json.loads((root/"schemas/tallow/target-manifest-v2.schema.json").read_text()); am=json.loads((root/"schemas/tallow/artifact-manifest.schema.json").read_text()); compliance=tm["$defs"]["compliance"]; artifact_policy=tm["$defs"]["artifactPolicy"]; print("target_manifest_compliance_required=" + ",".join(compliance["required"])); print("target_manifest_compliance_pii_policy=" + ",".join(compliance["properties"]["pii_policy"]["enum"])); print("target_manifest_has_auth_ref=" + str("auth_ref" in tm["$defs"]["target"]["properties"])); print("target_manifest_artifact_capture_body=" + ",".join(artifact_policy["properties"]["capture_body"]["enum"])); print("artifact_manifest_required=" + ",".join(am["required"])); print("artifact_manifest_file_redaction_status=" + ",".join(am["$defs"]["file"]["properties"]["redaction_status"]["enum"])); print("artifact_manifest_replay_required=" + ",".join(am["$defs"]["replay"]["required"]))'
```

Output:

```text
target_manifest_compliance_required=source_authority,purpose,legal_basis,pii_policy,retention_days,robots_mode
target_manifest_compliance_pii_policy=no_pii_expected,redact,allow_with_approval,block
target_manifest_has_auth_ref=True
target_manifest_artifact_capture_body=none,redacted,full
artifact_manifest_required=schema_version,artifact_id,launch_id,run_id,generated_at_utc,files,redaction,retention,replay
artifact_manifest_file_redaction_status=not_applicable,redacted,raw,unknown
artifact_manifest_replay_required=safe_to_replay
```

### Command 5

```bash
python3 -c 'from pathlib import Path; root=Path("/mnt/Personal/Nixe/docs/mega/phase9-compliance-vault-retention-10agent");
for p in sorted(root.glob("*.md")): print(p.name)'
```

Output:

```text
README.md
```

## Final recommendation

Accept Phase 9 only after the serial integrator implements the small local/no-secret gate above, generates the Phase 9 proof packet, runs the targeted tests plus required regression gates, and final independent QA verifies the artifacts and non-claims. Do not attempt to close BLK-015 for production/live compliance, real vault auth, or destructive retention in this phase without explicit Aamir approval and a different human-gated scope.
