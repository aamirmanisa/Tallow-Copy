# Agent 03 — Phase 9 Runtime Implementation Audit

Scope: report-only audit for `phase9-compliance-vault-retention` / BLK-015. I did not touch secrets, configure a real vault, run live scraping/crawling, perform destructive retention purge, deploy/publish, use paid APIs, or make network calls. This report is the only file written by this agent.

## Summary verdict

Phase 9 has useful primitives but not a complete local, Linux-native, fail-closed runtime compliance gate yet.

Existing coverage:
- `src/browser/compliance.rs` contains scrape authorization heuristics, takedown handling, FTC disclosure text, and image-hosting policy.
- `src/browser/privacy.rs` contains an in-memory PII redactor, content fingerprinting, and an in-memory retention registry with tests.
- `schemas/tallow/target-manifest-v2.schema.json` and `schemas/tallow/artifact-manifest.schema.json` already describe compliance, redaction, retention, and `auth_ref` concepts.
- `scripts/policy_manifest_validate.ps1` can emit a JSON policy validation report.
- `scripts/check_tallow_search_policy.sh` is Linux-native and passes locally, but it only checks a narrow `tallow-search` policy gate.

Main gaps for BLK-015 / Phase 9:
- No Linux-native local Phase 9 gate script exists.
- No script with `vault` or `retention` in the name exists under `scripts/`.
- PowerShell is not installed in this Linux environment, so the existing `*.ps1` gates are not directly runnable here.
- No fake/local vault resolver exists.
- No fail-closed inline real-secret refusal exists in the audited scripts.
- Redaction exists as Rust functions/FFI, but there is no local file/artifact redaction scanner gate script.
- Retention exists as an in-memory registry, but there is no dry-run retention purge plan generator.
- Audit report generation exists for older policy/cost gates, but not for a combined Phase 9 compliance/vault/redaction/retention gate.

## Audited files

Command:

```bash
python3 - <<'PY'
from pathlib import Path
root=Path('/mnt/Personal/Nixe')
paths=[root/'src/browser/compliance.rs', root/'src/browser/privacy.rs']
script_paths=[]
for p in (root/'scripts').iterdir():
    if p.is_file() and any(tok in p.name.lower() for tok in ('policy','compliance','vault','retention')):
        script_paths.append(p)
print('audited_files:')
for p in [paths[0], paths[1], *sorted(script_paths)]:
    print(f'- {p.relative_to(root)} lines={sum(1 for _ in p.open("rb"))} bytes={p.stat().st_size}')
PY
```

Output:

```text
audited_files:
- src/browser/compliance.rs lines=422 bytes=13129
- src/browser/privacy.rs lines=1187 bytes=40745
- scripts/check_tallow_search_policy.sh lines=50 bytes=1463
- scripts/cost_compliance_gate.ps1 lines=327 bytes=12965
- scripts/line262_validate_cost_compliance.ps1 lines=329 bytes=12259
- scripts/line267_policy.json lines=15 bytes=326
- scripts/line267_validate_cost_compliance.ps1 lines=479 bytes=19395
- scripts/policy_manifest_validate.ps1 lines=675 bytes=25043
```

Script-name discovery results:
- `*policy*`: `scripts/policy_manifest_validate.ps1`, `scripts/line267_policy.json`, `scripts/check_tallow_search_policy.sh`
- `*compliance*`: `scripts/cost_compliance_gate.ps1`, `scripts/line267_validate_cost_compliance.ps1`, `scripts/line262_validate_cost_compliance.ps1`
- `*vault*`: none
- `*retention*`: none

## Runtime implementation findings

### 1. `src/browser/compliance.rs`

What exists:
- `ComplianceManager::is_scrape_allowed(url, retailer)` denies URLs that look authenticated for configured retailers when `auth_bypass_prohibited` is true.
- Default retailer boundaries are seeded for Amazon, Walmart, Target, Best Buy, Costco, and Kroger.
- DMCA/takedown queue exists and auto-complies some takedown/privacy reasons.
- `image_hosting_policy` supports `HotlinkOnly`, `HostThumbnail`, and `Prohibited`.
- Tests cover public product pages, authenticated path denial, DMCA auto-comply, and prohibited image brands.

Important gaps:
- Unknown retailer currently returns `allowed: true` with a concern. For Phase 9 fail-closed behavior, unknown/unreviewed targets should block unless a local policy explicitly allows them.
- No secret/auth reference validation is present.
- No vault resolver integration is present.
- No audit record structure is emitted from `is_scrape_allowed`; callers get only `allowed`, `concerns`, and `legal_basis`.
- No target-manifest compliance metadata validation is wired into this module.

Static probe:

```bash
python3 - <<'PY'
from pathlib import Path
root=Path('/mnt/Personal/Nixe')
comp=(root/'src/browser/compliance.rs').read_text()
priv=(root/'src/browser/privacy.rs').read_text()
policy=(root/'scripts/policy_manifest_validate.ps1').read_text()
checks={}
checks['compliance_has_auth_marker_denial'] = 'URL looks authenticated' in comp and 'allowed: false' in comp
checks['compliance_unknown_retailer_allows_public_data'] = 'no auth boundary defined for retailer' in comp and 'allowed: true' in comp
checks['privacy_has_scan_and_redact'] = 'pub fn scan_and_redact' in priv
checks['privacy_has_retention_registry'] = 'pub struct RetentionRegistry' in priv
checks['privacy_has_purge_method'] = 'purge' in priv.lower() or 'delete' in priv.lower()
checks['policy_validator_mentions_auth_ref'] = 'auth_ref' in policy
checks['policy_validator_mentions_inline_secret'] = 'inline' in policy.lower() and 'secret' in policy.lower()
checks['policy_validator_mentions_redaction'] = 'redaction' in policy.lower()
checks['policy_validator_mentions_retention'] = 'retention' in policy.lower()
checks['policy_validator_generates_json_report'] = 'schema_version = "tallow.policy.validation.v1"' in policy and 'ConvertTo-Json' in policy
for k,v in checks.items(): print(f'{k}={v}')
PY
```

Output:

```text
compliance_has_auth_marker_denial=True
compliance_unknown_retailer_allows_public_data=True
privacy_has_scan_and_redact=True
privacy_has_retention_registry=True
privacy_has_purge_method=False
policy_validator_mentions_auth_ref=False
policy_validator_mentions_inline_secret=False
policy_validator_mentions_redaction=False
policy_validator_mentions_retention=False
policy_validator_generates_json_report=True
```

### 2. `src/browser/privacy.rs`

What exists:
- `scan_and_redact(text)` detects and redacts email, phone, SSN, credit-card, IPv4, name, address, and DOB-like patterns.
- Overlap resolution prioritizes more-specific PII patterns before phone/name/address heuristics.
- `ContentFingerprint` supports SimHash-like deduplication.
- `RetentionRegistry` supports `register`, `is_expired`, `len`, `is_empty`, and `export_json`.
- Tests cover redaction and retention basics.
- `src/runtime/enterprise_ffi.rs` exposes `tallow_pii_scan` and `tallow_pii_redact`, so the scanner is not purely internal.

Important gaps:
- No real-secret detector: API keys, bearer tokens, private keys, cloud keys, OAuth tokens, cookies, and high-entropy strings are not treated separately from PII.
- No file/artifact scanner exists; `scan_and_redact` is string-level only.
- No fail-closed policy decision exists for scanner hits.
- No retention dry-run or purge plan exists; the registry can tell if a hash is expired but cannot produce a deletion plan.
- `RetentionRegistry::export_json` manually formats JSON and does not escape fields. A URL or legal basis containing quotes/backslashes can produce invalid JSON.
- Retention state is in-memory only, so it is not yet a durable Phase 9 audit/control artifact.

### 3. Policy/compliance scripts

#### `scripts/check_tallow_search_policy.sh`

What exists:
- Linux-native Bash.
- Checks hardcoded `DEMO_KEY` in `tallow-search/**` source exclusions.
- Checks new `TODO`, `FIXME`, `HACK` markers in the diff.

Verification command:

```bash
bash scripts/check_tallow_search_policy.sh
```

Output:

```text
Tallow policy gate passed.
```

Limitations for Phase 9:
- It does not inspect target manifests, artifact manifests, `auth_ref`, redaction, retention, vault references, audit outputs, or inline secrets beyond literal `DEMO_KEY`.
- It is scoped to `tallow-search/**`, not the Phase 9 schemas/artifacts scope.

#### `scripts/policy_manifest_validate.ps1`

What exists:
- Reads `-ManifestPath` or `-ManifestJson`.
- Validates target URLs, allowlist/denylist selectors, robots mode, and rate limits.
- Emits `tallow.policy.validation.v1` JSON and exits nonzero on violations.

Limitations for Phase 9:
- It is PowerShell, and this Linux environment has no `pwsh`.
- It does not validate `target-manifest-v2` compliance metadata.
- It does not validate `auth_ref` or reject inline secrets.
- It does not validate artifact-manifest redaction or retention sections.
- It does not perform vault resolution, secret scanning, PII scanning, retention planning, or combined audit report generation.

PowerShell availability check:

```bash
if command -v pwsh >/dev/null 2>&1; then pwsh -NoProfile -Command '$PSVersionTable.PSVersion.ToString()'; else echo 'pwsh not found'; fi
```

Output:

```text
pwsh not found
```

#### `scripts/cost_compliance_gate.ps1`, `scripts/line262_validate_cost_compliance.ps1`, `scripts/line267_validate_cost_compliance.ps1`

What exists:
- These are cost/signoff gates for earlier checklist lines.
- They emit JSON/Markdown reports and inspect benchmark/signoff artifacts.

Limitations for Phase 9:
- PowerShell-only in a Linux environment without `pwsh`.
- Not focused on vault auth, redaction scanner, retention dry-run, or no-secret compliance proof.
- Existing defaults include Windows-style paths (`E:\Nixe`).
- `line267_validate_cost_compliance.ps1` invokes `cost_compliance_gate.ps1` with `-Line267ConfigPath`, but the audited `cost_compliance_gate.ps1` parameter block does not define `Line267ConfigPath`.

Parameter probe:

```bash
python3 - <<'PY'
from pathlib import Path
root=Path('/mnt/Personal/Nixe')
for name in ['cost_compliance_gate.ps1','line267_validate_cost_compliance.ps1','line262_validate_cost_compliance.ps1']:
    txt=(root/'scripts'/name).read_text()
    head=txt[txt.find('param('):txt.find(')', txt.find('param('))+1]
    params=[]
    for line in head.splitlines():
        line=line.strip().rstrip(',')
        if line.startswith('[') and '$' in line:
            params.append(line.split('$',1)[1].split()[0].split('=')[0])
    print(f'{name} params={",".join(params)}')
print('line267_calls_cost_with_Line267ConfigPath=' + str('-Line267ConfigPath' in (root/'scripts/line267_validate_cost_compliance.ps1').read_text()))
print('cost_accepts_Line267ConfigPath=' + str('$Line267ConfigPath' in (root/'scripts/cost_compliance_gate.ps1').read_text()[:500]))
PY
```

Output:

```text
cost_compliance_gate.ps1 params=RepoRoot,BenchRunsRoot,TargetTablePath,SignoffRoot,OutputJson,ReductionThresholdPercent
line267_validate_cost_compliance.ps1 params=RepoRoot,OutputRoot,OwnerReportPath,ReductionThresholdPercent,Line267ConfigPath
line262_validate_cost_compliance.ps1 params=RepoRoot,OutputRoot,SwarmReportPath
line267_calls_cost_with_Line267ConfigPath=True
cost_accepts_Line267ConfigPath=False
```

### 4. Schemas already point toward Phase 9, but scripts do not enforce them

Schema probe:

```bash
python3 - <<'PY'
import json
from pathlib import Path
root=Path('/mnt/Personal/Nixe')
t=json.loads((root/'schemas/tallow/target-manifest-v2.schema.json').read_text())
a=json.loads((root/'schemas/tallow/artifact-manifest.schema.json').read_text())
props=t['$defs']['target']['properties']
comp=t['$defs']['compliance']
print('target_schema_has_auth_ref=' + str('auth_ref' in props))
print('target_schema_compliance_required=' + ','.join(comp['required']))
print('target_schema_pii_policy_enum=' + ','.join(comp['properties']['pii_policy']['enum']))
print('target_schema_retention_days_min=' + str(comp['properties']['retention_days']['minimum']))
print('artifact_manifest_required=' + ','.join(a['required']))
print('artifact_redaction_required=' + ','.join(a['$defs']['redaction'].get('required', [])))
print('artifact_retention_required=' + ','.join(a['$defs']['retention'].get('required', [])))
PY
```

Output:

```text
target_schema_has_auth_ref=True
target_schema_compliance_required=source_authority,purpose,legal_basis,pii_policy,retention_days,robots_mode
target_schema_pii_policy_enum=no_pii_expected,redact,allow_with_approval,block
target_schema_retention_days_min=1
artifact_manifest_required=schema_version,artifact_id,launch_id,run_id,generated_at_utc,files,redaction,retention,replay
artifact_redaction_required=status
artifact_retention_required=retention_days
```

Interpretation:
- The schema layer is ahead of runtime enforcement.
- Phase 9 should not invent a new policy model; it should enforce these existing schema concepts with a local Linux-native gate.

## Minimal additions/updates recommended within allowed scope

These are implementation recommendations only; I did not create or modify them.

1. Add `scripts/compliance_phase9_gate.py`
   - Linux-native Python 3.11, no network, no paid API, no live target access.
   - Inputs: target manifest path, optional artifact manifest path(s), fake/local vault fixture path, output report path.
   - Validates `schemas/tallow/target-manifest-v2.schema.json` and `artifact-manifest.schema.json` using local JSON only.
   - Calls the modules below and emits one combined audit JSON/Markdown report under `artifacts/phase9/**` when not report-only.
   - Fails closed on any unknown policy state, invalid manifest, inline secret, unresolved auth ref, raw redaction status, missing retention, or non-dry-run purge request.

2. Add `scripts/vault_local_resolver.py`
   - Accepts only fake/local refs such as `fake://name`, `local://name`, or `vault://local/name` for Phase 9 proof.
   - Refuses real vault URLs, cloud KMS paths, environment-variable expansion, raw tokens, bearer strings, private keys, cookies, and high-entropy literals.
   - Returns only metadata/proof (`resolved: true`, `secret_value_printed: false`, hash of ref, allowed target binding), never secret material.
   - Hard-fails if a target requires auth but has no `auth_ref`, or if an inline secret-like field appears anywhere in the manifest.

3. Add `scripts/compliance_redaction_scan.py`
   - Local-only file scanner for JSON/NDJSON/text artifacts.
   - Detects PII plus real-secret patterns not covered by `src/browser/privacy.rs`.
   - Produces a redaction report with counts by pattern, file path, and redacted preview/hash only.
   - Fails closed when secrets are detected, when `pii_policy=block` and any PII is found, or when artifacts claim redaction success but raw findings remain.

4. Add `scripts/retention_dry_run.py`
   - Reads artifact manifests and target retention policies.
   - Emits a deletion/quarantine plan only; default and Phase 9 mode must be dry-run.
   - Refuses destructive purge unless a future human gate explicitly enables it outside this task.
   - Includes `would_delete`, `would_keep`, `expired`, `missing_policy`, and `retention_days_mismatch` sections.

5. Update or supplement `scripts/policy_manifest_validate.ps1` with a Linux-native equivalent
   - Because `pwsh` is not available here, a Python equivalent is needed for local proof.
   - It should preserve the existing allowlist/denylist/robots/rate-limit checks but add v2 compliance, `auth_ref`, inline-secret refusal, artifact redaction, artifact retention, and audit report checks.

6. Update `src/browser/compliance.rs`
   - Change unknown retailer/target behavior from `allowed: true` to fail-closed unless explicitly allowed by a local policy manifest.
   - Add structured audit decision output: `decision_id`, target, legal basis, policy version, reasons, and timestamps.
   - Add a pure local helper for auth/ref policy decisions if Rust runtime integration is required later.

7. Update `src/browser/privacy.rs`
   - Add secret-pattern detection distinct from PII.
   - Add structured scanner output suitable for audit artifacts.
   - Add retention dry-run plan data structures, but keep destructive purge out of scope.
   - Replace manual JSON construction in `RetentionRegistry::export_json` with proper JSON escaping/serialization.

## Command log

All commands were run from `/mnt/Personal/Nixe` and avoided live network/scraping.

Initial repo/status command:

```bash
pwd && git status --short
```

Output began with:

```text
/mnt/Personal/Nixe
 M .claude/commands/baseline-ui.md
 M .claude/commands/fixing-accessibility.md
 M .claude/commands/fixing-motion-performance.md
 ...
```

The full status output was very large and pre-existing; this report did not rely on or alter those unrelated changes.

Bash syntax and PowerShell availability:

```bash
command -v pwsh || true
bash -n scripts/check_tallow_search_policy.sh && echo 'bash syntax ok: scripts/check_tallow_search_policy.sh'
```

Output:

```text
bash syntax ok: scripts/check_tallow_search_policy.sh
```

```bash
if command -v pwsh >/dev/null 2>&1; then pwsh -NoProfile -Command '$PSVersionTable.PSVersion.ToString()'; else echo 'pwsh not found'; fi
```

Output:

```text
pwsh not found
```

Linux-native policy script execution:

```bash
bash scripts/check_tallow_search_policy.sh
```

Output:

```text
Tallow policy gate passed.
```

## Final notes

- I did not run Cargo tests because this was a report-only audit and Cargo would create build artifacts in the repository workspace.
- I did not execute PowerShell gates because `pwsh` is not installed.
- I did not run any live target, browser, crawler, vault, paid API, or destructive retention operation.

## Files created or modified by this agent

- `docs/mega/phase9-compliance-vault-retention-10agent/agent-03-runtime-implementation.md`
