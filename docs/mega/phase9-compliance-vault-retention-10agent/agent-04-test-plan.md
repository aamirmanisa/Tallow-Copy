# Agent 04 — Phase 9 TDD Test Plan and Regression Design

Generated: `2026-06-13T08:39:12Z`

Phase: `phase9-compliance-vault-retention` — Compliance, vault-backed auth, redaction, retention, and audit gates  
Scope: report-only. I inspected relevant policy/compliance/vault/retention scripts, schemas, tests, and browser privacy/compliance sources. I did **not** edit tests/source and did **not** run live external scraping, real secrets/vault configuration, destructive retention purge, deploy/publish, paid APIs, or Windows gates.

## 1. Current test surface found

### Existing source/contract surfaces

- `docs/operations/target-policy.md` documents `scripts/policy_manifest_validate.ps1` and report contract `tallow.policy.validation.v1`.
- `schemas/tallow/target-manifest-v2.schema.json` already has per-target `compliance` fields: `source_authority`, `purpose`, `legal_basis`, `pii_policy`, `retention_days`, `robots_mode`, `requires_approval`, `approval_ref`, plus `auth_ref` with the note that inline secrets are forbidden.
- `schemas/tallow/artifact-manifest.schema.json` already requires `redaction`, `retention`, and `replay`, and file entries have `path`, `exists`, optional `size_bytes`, `sha256`, and `redaction_status`.
- `src/browser/privacy.rs` has PII redaction tests and a `RetentionRegistry`, but retention JSON is manually formatted and expiry is not clock-injectable.
- `src/browser/compliance.rs` has tests for public pages, authenticated paths, DMCA auto-comply, and prohibited image brands. Unknown retailers currently return `allowed: true` with a concern.
- `src/vault/audit.rs` exists for vault compliance auditing, but Phase 9 allowed scope does not include editing `src/vault/**`; use it as reference only unless scope changes.

### Existing Python regression tests that Phase 9 should preserve

- `tests/test_phase2_request_plan_builder.py`: target manifest → request plan contract, including compliance metadata preservation and lossy legacy TL refusal.
- `tests/test_phase6_queue_scheduler.py`: local/mock scheduler, fail-closed external URLs, unsupported `auth_ref`, sensitive header redaction, artifact hashes, resume hash checks, DLQ.
- `tests/test_phase7_artifacts_replay.py`: local artifacts/replay/observability, dry-run replay, artifact bundle hash checks. Full file includes one test that writes under `artifacts/phase7/tmp-tests`, so I only ran its CLI-help smoke test.

## 2. Commands run and observed output

### Workspace/status discovery

```bash
pwd
printf '\n--- git status selected paths ---\n'
git status --short -- docs/mega/phase9-compliance-vault-retention-10agent/agent-04-test-plan.md schemas/tallow scripts src/browser/compliance.rs src/browser/privacy.rs tests docs/operations/target-policy.md
printf '\n--- relevant tracked files (allowed scope subset) ---\n'
git ls-files 'schemas/tallow/**' 'scripts/*policy*' 'scripts/*compliance*' 'scripts/*vault*' 'scripts/*retention*' 'src/browser/compliance.rs' 'src/browser/privacy.rs' 'docs/operations/target-policy.md' 'docs/operations/**compliance**' 'tests/**compliance**' 'tests/**policy**' 'docs/mega/**phase6-adaptive-scheduler-10agent/agent-04-test-plan.md' 'docs/mega/**phase7-artifacts-replay-observability-10agent/agent-04-test-plan.md' | sort
```

Observed output excerpt:

```text
/mnt/Personal/Nixe

--- git status selected paths ---
 M src/browser/compliance.rs
 M src/browser/privacy.rs
 M tests/browser_codegen_integration.rs
 ...
?? docs/operations/target-policy.md
?? schemas/tallow/
?? scripts/check_tallow_search_policy.sh
?? scripts/cost_compliance_gate.ps1
?? scripts/policy_manifest_validate.ps1
?? tests/test_phase2_request_plan_builder.py
?? tests/test_phase6_queue_scheduler.py
?? tests/test_phase7_artifacts_replay.py

--- relevant tracked files (allowed scope subset) ---
src/browser/compliance.rs
src/browser/privacy.rs
```

Finding: most relevant schemas/scripts/tests/docs are currently untracked in this dirty worktree. Treat Phase 9 changes as additive and avoid reverting unrelated work.

### PowerShell policy validator availability

```bash
set -euo pipefail
printf '%s\n' '--- tool availability ---'
(command -v pwsh || true)
(command -v powershell || true)
printf '%s\n' '--- policy validator valid manifest ---'
pwsh -NoProfile -ExecutionPolicy Bypass -File scripts/policy_manifest_validate.ps1 -ManifestJson '{"targets":["https://example.com/a"],"policy":{"allowlist":{"domains":["example.com"]},"denylist":{"url_patterns":["https://example.com/private/*"]},"robots":{"mode":"strict"},"rate_limits":{"per_domain":{"example.com":{"concurrent":1}},"per_ip_pool":{"default":{"concurrent":1}}}}}'
```

Observed output:

```text
--- tool availability ---
--- policy validator valid manifest ---
/usr/bin/bash: line 8: pwsh: command not found
```

Finding: `scripts/policy_manifest_validate.ps1` cannot be exercised on this Linux/CachyOS environment without PowerShell. Phase 9 needs a Linux-native compliance/policy gate or a documented dependency gate.

### Existing help surfaces and policy gate

```bash
python3 scripts/phase1_smoke_ladder.py --help
python3 scripts/queue_scheduler.py --help
python3 scripts/package_artifact_bundle.py --help
python3 scripts/build_tallow_request_plan.py --help
bash scripts/check_tallow_search_policy.sh
```

Observed relevant output:

```text
usage: phase1_smoke_ladder.py [-h] [--tallow-binary TALLOW_BINARY]
                              [--report-path REPORT_PATH] [--skip-build]
                              [--skip-targeted-tests]
...
usage: queue_scheduler.py [-h] --plan PLAN --output-dir OUTPUT_DIR
                          [--state STATE] [--network-scope {local,live}]
                          [--mock-base-url MOCK_BASE_URL] [--dry-run]
                          [--resume] [--force] [--max-attempts MAX_ATTEMPTS]
...
usage: package_artifact_bundle.py [-h] --source-dir SOURCE_DIR --output-root
                                  OUTPUT_ROOT --bundle-name BUNDLE_NAME
...
usage: build_tallow_request_plan.py [-h] --manifest MANIFEST [--output OUTPUT]
                                    [--report-path REPORT_PATH]
...
Tallow policy gate passed.
exit=0
```

### Existing non-live tests run

```bash
PYTHONDONTWRITEBYTECODE=1 python3 -B -m unittest tests.test_phase2_request_plan_builder -v
PYTHONDONTWRITEBYTECODE=1 python3 -B -m unittest tests.test_phase6_queue_scheduler -v
PYTHONDONTWRITEBYTECODE=1 python3 -B -m unittest tests.test_phase7_artifacts_replay.Phase7ToolingTests.test_cli_help_exists_for_linux_native_phase7_tools -v
```

Observed output:

```text
--- phase2 request plan builder tests ---
test_default_retry_refuses_legacy_tl_without_losing_plan_metadata ... ok
test_get_only_manifest_writes_request_plan_and_legacy_tl ... ok
test_per_target_headers_refuse_legacy_tl_without_losing_plan_metadata ... ok
test_post_body_manifest_writes_plan_but_refuses_legacy_tl ... ok
Ran 4 tests in 0.152s
OK

--- phase6 queue scheduler tests ---
test_cli_help_exists ... ok
test_dry_run_writes_state_report_manifest_without_network ... ok
test_external_live_url_refused_without_mock_base_url ... ok
test_local_execution_adaptive_budget_retry_and_artifacts ... ok
test_resume_skips_completed_work_and_rejects_mutated_plan ... ok
test_retry_exhaustion_moves_job_to_dead_letter_queue ... ok
test_unsupported_and_sensitive_inputs_block_without_requests_or_secret_leak ... ok
Ran 7 tests in 2.447s
OK

--- phase7 CLI help smoke test only (no artifact writes) ---
test_cli_help_exists_for_linux_native_phase7_tools ... ok
Ran 1 test in 0.158s
OK
```

### Contract validation smoke

```bash
PYTHONDONTWRITEBYTECODE=1 python3 -B scripts/validate_tallow_contracts.py --report-path /tmp/phase9_agent04_contract_validation_report.json
```

Observed output:

```text
contract validation passed
exit=0
{
  "passed": true,
  "schema_version": "tallow.contract_validation.v1"
}
```

I wrote this report only under `docs/mega/...`; the contract validation report was directed to `/tmp` to avoid creating repository artifacts in this report-only task.

## 3. RED-first TDD plan

Create tests before implementation in an allowed path such as `tests/test_phase9_compliance_gate.py` or `tests/compliance/test_phase9_compliance_gate.py`. All tests must use temp directories, loopback/simulated responses only, no real secrets, and no destructive purge.

### RED-01 — Linux-native Phase 9 compliance gate CLI exists

Test to write:

```python
def test_phase9_compliance_gate_cli_help_exists():
    result = run([sys.executable, "-B", "scripts/compliance_vault_retention_gate.py", "--help"])
    assert result.returncode == 0
    assert "--plan" in result.stdout
    assert "--artifact-root" in result.stdout
    assert "--dry-run" in result.stdout
    assert "--network-scope" in result.stdout
    assert "--allow-secret-resolution" in result.stdout
```

Expected RED now:

```text
python3: can't open file '/mnt/Personal/Nixe/scripts/compliance_vault_retention_gate.py': [Errno 2] No such file or directory
```

Minimal GREEN target: add `scripts/compliance_vault_retention_gate.py` with argparse only, defaulting to `--network-scope local`, `--dry-run`, and no secret resolution.

### RED-02 — policy allowlist/denylist/robots/rate-limit proof is local and machine-readable

Test fixture: `tallow.target_manifest.v2` with one allowlisted URL and one denylisted URL.

Command under test:

```bash
python3 -B scripts/compliance_vault_retention_gate.py \
  --manifest /tmp/phase9/targets.json \
  --artifact-root /tmp/phase9/out \
  --dry-run \
  --network-scope local
```

Expected RED now: missing script. Expected post-stub RED if validation not implemented:

```text
AssertionError: expected violation code policy.target_denylisted in compliance report
```

Minimal GREEN target:

- Produce `compliance_gate_report.json` with `schema_version: tallow.compliance_gate_report.v1`.
- Exit `2` when violations exist.
- Include violation codes: `policy.target_not_allowlisted`, `policy.target_denylisted`, `policy.robots_not_strict` as warning, and `policy.rate_limit_missing`.
- Do not perform any network I/O.

### RED-03 — vault-backed auth is fail-closed without real secret resolution

Test fixture: request/target with `auth_ref: "vault://phase9/test-login"` and no secret material.

Expected RED now: missing script. Required GREEN behavior:

```json
{
  "passed": false,
  "non_claims": {
    "no_real_secret_resolution": true
  },
  "violations": [
    {"code": "vault.secret_resolution_disabled", "field": "auth_ref"}
  ]
}
```

Exit code: `2`. Assert no outbound requests and no attempt to read a real vault path. The gate may accept a mock fixture only behind an explicit `--mock-vault-fixture` flag, and the report must state `real_secret_resolution: false`.

### RED-04 — inline secrets and sensitive headers are rejected and redacted

Test fixture includes:

```json
"headers": {"Authorization": "Bearer phase9-secret-canary", "X-Api-Key": "phase9-key-canary"}
```

Expected RED after CLI stub:

```text
AssertionError: raw canary leaked into compliance_gate_report.json
```

Minimal GREEN target:

- Add sensitive-key detector for `authorization`, `cookie`, `x-api-key`, `api-key`, `token`, `secret`, `password`.
- Report `sensitive_header` and `inline_secret_prohibited` violations.
- Replace raw values with deterministic placeholders such as `<redacted:sha256:<hex>:bytes:<n>>`.
- Unit assertion: raw canaries absent from report, state files, artifact manifest, and blocked-target logs.

### RED-05 — PII body/response artifacts are redacted before any artifact manifest is written

Test fixture uses simulated local response text containing:

```text
alice@example.com 123-45-6789 4111-1111-1111-1111 192.168.1.100
```

Expected RED if current scheduler/package behavior is reused without Phase 9 PII pass:

```text
AssertionError: response artifact contains alice@example.com
```

Minimal GREEN target:

- Reuse or mirror `src/browser/privacy.rs` redaction classes in the Python gate or introduce a small local redaction module under `scripts/*compliance*`.
- Ensure artifacts contain `[EMAIL_REDACTED]`, `[SSN_REDACTED]`, `[CC_REDACTED]`, `[IP_REDACTED]` and never raw PII.
- Mark manifest file entries `redaction_status: redacted`.
- Report `redaction.status: passed` only after scanning persisted files.

### RED-06 — retention defaults to dry-run; destructive purge is human-gated

Test fixture: temp artifact manifest with one expired artifact and one fresh artifact.

Commands under test:

```bash
python3 -B scripts/retention_compliance_gate.py \
  --artifact-manifest /tmp/phase9/artifact_manifest.json \
  --report-path /tmp/phase9/retention_report.json

python3 -B scripts/retention_compliance_gate.py \
  --artifact-manifest /tmp/phase9/artifact_manifest.json \
  --purge
```

Expected RED now: missing script. Required GREEN behavior:

- Default dry-run exits `0` or `2` based on policy, but never deletes files.
- Report includes `expired_count`, `would_delete`, and `destructive_purge_performed: false`.
- `--purge` without approval exits `2` with `destructive_purge_requires_human_approval`; files still exist.
- Any real delete requires an explicit approval token/flag and remains a human gate outside this phase unless Aamir approves.

### RED-07 — artifact manifest integrity verifier detects tampering

Test flow:

1. Generate a local Phase 9 artifact set.
2. Verify all files listed in `artifact_manifest.json` exist and match `size_bytes` and `sha256`.
3. Mutate one file.
4. Re-run integrity verifier.

Command under test:

```bash
python3 -B scripts/compliance_artifact_integrity.py --manifest /tmp/phase9/out/artifact_manifest.json
```

Expected RED now: missing script. Required GREEN behavior after implementation:

```json
{"passed": false, "violations": [{"code": "artifact.sha256_mismatch", "path": "..."}]}
```

Exit code: `1` for tamper mismatch.

### RED-08 — schema contract for Phase 9 audit report

Add schema first: `schemas/tallow/compliance-gate-report.schema.json`.

Test to write:

```python
def test_compliance_gate_report_schema_validates_report():
    report = run_gate_and_read_report()
    validate_json_schema("schemas/tallow/compliance-gate-report.schema.json", report)
    assert report["schema_version"] == "tallow.compliance_gate_report.v1"
    assert report["non_claims"]["no_live_network"] is True
    assert report["non_claims"]["no_real_secrets"] is True
    assert report["non_claims"]["no_destructive_purge"] is True
```

Expected RED: schema and script missing.

Minimal GREEN target: schema plus report fields:

- `schema_version`
- `generated_at_utc`
- `passed`
- `input_refs` with path/sha256/schema_version
- `policy`, `vault`, `redaction`, `retention`, `artifacts`, `audit_events`, `violations`, `warnings`, `non_claims`

### RED-09 — Rust privacy/compliance unit hardening

Add Rust unit tests before modifying `src/browser/privacy.rs` / `src/browser/compliance.rs`:

1. `retention_export_json_escapes_values`: register URL/legal basis with quotes/backslashes, parse `export_json()` with `serde_json`, assert valid JSON.  
   Expected RED now: JSON parse failure due manual string formatting.
2. `retention_rejects_zero_days_or_reports_expired`: specify desired behavior for `retain_days == 0` before implementation.  
   Minimal GREEN: return `Result` or clamp/reject at caller; do not silently create ambiguous retention.
3. `unknown_retailer_denied_until_boundary_exists`: assert `ComplianceManager::is_scrape_allowed(..., "unknown")` is fail-closed.  
   Expected RED now: current code returns `allowed: true` for unknown retailer with a concern.
4. `auth_like_query_markers_denied`: URLs containing `?token=`, `session=`, `apikey=`, `access_token=` are denied even if path looks public.

GREEN command after source implementation:

```bash
cargo test --locked browser::privacy::tests::retention_export_json_escapes_values \
  browser::compliance::tests::unknown_retailer_denied_until_boundary_exists \
  -- --nocapture
```

I did not run cargo tests in this report-only pass to avoid build outputs and because this task asked for a design report, not source/test edits.

## 4. Minimal implementation sequence to get GREEN

1. **Schema first**: add `schemas/tallow/compliance-gate-report.schema.json` and register it in `schemas/tallow/contract-index.json`.
2. **Linux-native gate**: add `scripts/compliance_vault_retention_gate.py` with fail-closed defaults and no live/secret/destructive behavior.
3. **Policy validation parity**: port the usable logic from `scripts/policy_manifest_validate.ps1` to Python or call a shared Python module. Do not require PowerShell for Linux Phase 9 gates.
4. **Vault/auth gate**: accept `auth_ref` as metadata only; block real resolution by default; allow only explicit mock fixture mode for local tests.
5. **Redaction pass**: redact sensitive headers/body plus common PII before writing reports/artifacts; scan written files for raw canaries as a postcondition.
6. **Retention gate**: dry-run by default; emit candidates and audit events; never purge without human approval.
7. **Artifact integrity**: manifest writer must calculate sha256/size after redaction; verifier must fail on missing/mutated files.
8. **Rust hardening**: fix `RetentionRegistry::export_json` with serde serialization and decide fail-closed behavior for unknown retailers/auth-like query params.

## 5. GREEN command set for Phase 9 closure

Run from `/mnt/Personal/Nixe`, non-live/no-secrets only:

```bash
# New Phase 9 tests
PYTHONDONTWRITEBYTECODE=1 python3 -B -m unittest tests.test_phase9_compliance_gate -v

# Existing contract spine / Phase 1 required gates from Phase 9 README
PYTHONDONTWRITEBYTECODE=1 python3 -B scripts/validate_tallow_contracts.py --report-path artifacts/phase2/contract_validation_report.json
python3 scripts/phase1_smoke_ladder.py --skip-build --skip-targeted-tests

# Existing non-live regressions that should remain green
PYTHONDONTWRITEBYTECODE=1 python3 -B -m unittest tests.test_phase2_request_plan_builder -v
PYTHONDONTWRITEBYTECODE=1 python3 -B -m unittest tests.test_phase6_queue_scheduler -v
PYTHONDONTWRITEBYTECODE=1 python3 -B -m unittest tests.test_phase7_artifacts_replay.Phase7ToolingTests.test_cli_help_exists_for_linux_native_phase7_tools -v
bash scripts/check_tallow_search_policy.sh

# Optional Rust targeted tests after Rust test additions
cargo test --locked browser::privacy::tests::retention_export_json_escapes_values -- --nocapture
cargo test --locked browser::compliance::tests::unknown_retailer_denied_until_boundary_exists -- --nocapture
```

Notes:

- The Phase 1 gate writes `artifacts/phase1/phase1_smoke_ladder_report.json` by default; final integrator should run it when artifact writes are permitted.
- Full `tests.test_phase7_artifacts_replay` writes under `artifacts/phase7/tmp-tests`; keep that for integration/QA phases, not report-only agents.
- If PowerShell remains unavailable, do not make `scripts/policy_manifest_validate.ps1` the only Linux gate.

## 6. Regression gates and acceptance checks

### Policy/compliance gates

- All target manifests must be `tallow.target_manifest.v2` and pass contract validation.
- Allowlist required; every target covered.
- Denylist overrides allowlist.
- `robots.mode` must be `strict` for pass; `advisory`/`off` may be warnings or fail depending Phase 9 acceptance decision, but this choice must be documented.
- Per-domain and per-IP-pool rate limits required.
- `requires_approval: true` blocks local automated execution unless an explicit approval artifact is supplied; no legal approval choices are made by tests.

### Vault/no-secret gates

- Inline secrets in headers/body/query are violations.
- `auth_ref` is allowed as metadata but secret resolution is disabled by default and reported as a non-claim.
- Mock vault fixtures must be synthetic and local; never read real user vault config.
- Reports/artifacts must not contain canary secret strings.

### Redaction gates

- PII canaries for email, phone, SSN, card, IP, DOB, and address must be redacted before persistence.
- Sensitive request headers and body values must be hash-redacted.
- A post-write scan should fail if any raw canary appears in report/state/artifact files.

### Retention gates

- `retention_days >= 1` enforced at schema/gate level.
- Reports compute `delete_after_utc` and expired candidates deterministically.
- Default mode is dry-run; destructive purge remains human-gated and out of scope unless explicitly approved.

### Artifact integrity gates

- Every artifact manifest file entry must have `exists: true`, `size_bytes`, `sha256`, and `redaction_status`.
- Verifier recomputes sha256 and size from disk.
- Tampering/missing file exits non-zero and names the violated path/code.
- Artifact bundle/report should include `non_claims` for no live network, no real secrets, no destructive purge.

### Phase 1 smoke / contract validation gates

Required by Phase 9 README:

```bash
python3 scripts/validate_tallow_contracts.py --report-path artifacts/phase2/contract_validation_report.json
python3 scripts/phase1_smoke_ladder.py --skip-build --skip-targeted-tests
```

Design requirement: Phase 9 final QA must attach these outputs or mark exact blockers. In report-only mode I ran contract validation to `/tmp`, which passed, and only inspected Phase 1 help to avoid repository artifact writes.

## 7. Key risks / blockers for Agent 04 scope

- **BLK-015 remains open** until a Linux-native, local/no-secret compliance gate exists and is covered by failing-first tests.
- PowerShell policy validator is not runnable here (`pwsh: command not found`), so relying only on `.ps1` scripts is not sufficient for Linux/CachyOS Phase 9 proof.
- `src/browser/compliance.rs` currently allows unknown retailers; Phase 9 should decide and test fail-closed behavior.
- `src/browser/privacy.rs` retention export uses manual JSON formatting; add RED test before serde fix.
- Avoid running full Phase 7 artifact tests in report-only contexts because one test writes under `artifacts/phase7/tmp-tests`.
