# Agent 05 — Phase 9 Compliance/Security/Privacy Audit

Scope: report-only audit for `phase9-compliance-vault-retention` / BLK-015. I did **not** run live scraping/crawling, touch secrets, inspect `.env`/credential files, configure a real vault, or run destructive retention operations. Only this report was written.

## Executive summary

Phase 9 should remain **blocked / fail-closed** until local-only compliance gates exist and are exercised. The repository currently has useful Phase 2-era primitives for policy validation, redaction metadata, PII redaction, compliance checks, and retention metadata, but the Phase 9 surface is incomplete:

- No `scripts/*vault*` or `scripts/*retention*` files were present.
- No `artifacts/phase9` directory, Phase 9 compliance docs, or `tests/**compliance**` / `tests/**policy**` files were present.
- `pwsh` was not installed, so the PowerShell policy gate could not be executed in this environment.
- Existing contracts allow states that Phase 9 must treat as unsafe by default: `robots.mode = advisory/off`, artifact `body_capture = full`, redaction status `raw/unknown`, and arbitrary `auth_ref` strings.

Recommended Phase 9 gate posture: **offline/local only, no real secrets, no live target access, no destructive purge, fail on ambiguity, and emit only redacted/summarized evidence.**

## Exact commands and outputs

### 1) Phase 9 allowed-scope discovery and tool availability

Command:

```bash
printf 'PWD: '; pwd
printf '\nPhase 9 allowed file discovery (counts):\n'
printf 'vault scripts: '; compgen -G 'scripts/*vault*' | wc -l
printf 'retention scripts: '; compgen -G 'scripts/*retention*' | wc -l
printf 'phase9 artifacts: '; if [ -d artifacts/phase9 ]; then find artifacts/phase9 -type f | wc -l; else printf 'directory missing\n'; fi
printf 'compliance docs: '; compgen -G 'docs/operations/*compliance*' | wc -l
printf 'compliance tests: '; compgen -G 'tests/*compliance*' | wc -l
printf 'policy tests: '; compgen -G 'tests/*policy*' | wc -l
printf '\nPowerShell availability:\n'; if command -v pwsh >/dev/null 2>&1; then pwsh -NoProfile -Command '$PSVersionTable.PSVersion.ToString()'; else echo 'pwsh not found'; fi
```

Output:

```text
PWD: /mnt/Personal/Nixe

Phase 9 allowed file discovery (counts):
vault scripts: 0
retention scripts: 0
phase9 artifacts: directory missing
compliance docs: 0
compliance tests: 0
policy tests: 0

PowerShell availability:
pwsh not found
```

### 2) Schema surface summary

Command:

```bash
python3 - <<'PY'
import json, pathlib
root=pathlib.Path('/mnt/Personal/Nixe')
for rel in ['schemas/tallow/target-manifest-v2.schema.json','schemas/tallow/artifact-manifest.schema.json']:
    data=json.loads((root/rel).read_text())
    print(rel)
    if rel.endswith('target-manifest-v2.schema.json'):
        target=data['$defs']['target']; comp=data['$defs']['compliance']; artifact=data['$defs']['artifactPolicy']
        print(' target_required=', target['required'])
        print(' auth_ref_description=', target['properties']['auth_ref'].get('description',''))
        print(' compliance_required=', comp['required'])
        print(' pii_policy_enum=', comp['properties']['pii_policy']['enum'])
        print(' retention_min=', comp['properties']['retention_days']['minimum'])
        print(' robots_enum=', comp['properties']['robots_mode']['enum'])
        print(' body_redaction_enum=', data['$defs']['body']['properties']['redaction']['enum'])
        print(' artifact_capture_body_enum=', artifact['properties']['capture_body']['enum'])
    else:
        red=data['$defs']['redaction']; ret=data['$defs']['retention']; req=data['$defs']['request']; resp=data['$defs']['response']; filedef=data['$defs']['file']
        print(' manifest_required=', data['required'])
        print(' file_redaction_status_enum=', filedef['properties']['redaction_status']['enum'])
        print(' request_redaction_flags=', [k for k in req['properties'] if k.endswith('_redacted')])
        print(' response_body_capture_enum=', resp['properties']['body_capture']['enum'])
        print(' redaction_status_enum=', red['properties']['status']['enum'])
        print(' retention_required=', ret['required'])
        print(' retention_min=', ret['properties']['retention_days']['minimum'])
PY
```

Output:

```text
schemas/tallow/target-manifest-v2.schema.json
 target_required= ['id', 'url', 'method', 'compliance']
 auth_ref_description= Reference to a vault/secret entry; inline secrets are forbidden in v2 examples.
 compliance_required= ['source_authority', 'purpose', 'legal_basis', 'pii_policy', 'retention_days', 'robots_mode']
 pii_policy_enum= ['no_pii_expected', 'redact', 'allow_with_approval', 'block']
 retention_min= 1
 robots_enum= ['strict', 'advisory', 'off']
 body_redaction_enum= ['none', 'hash', 'omit']
 artifact_capture_body_enum= ['none', 'redacted', 'full']
schemas/tallow/artifact-manifest.schema.json
 manifest_required= ['schema_version', 'artifact_id', 'launch_id', 'run_id', 'generated_at_utc', 'files', 'redaction', 'retention', 'replay']
 file_redaction_status_enum= ['not_applicable', 'redacted', 'raw', 'unknown']
 request_redaction_flags= ['headers_redacted', 'body_redacted']
 response_body_capture_enum= ['none', 'snippet', 'redacted', 'full']
 redaction_status_enum= ['not_required', 'passed', 'failed', 'unknown']
 retention_required= ['retention_days']
 retention_min= 1
```

### 3) Static evidence line summary

Command:

```bash
python3 - <<'PY'
from pathlib import Path
root=Path('/mnt/Personal/Nixe')
checks=[
 ('scripts/policy_manifest_validate.ps1','exit_on_violations','if ($violations.Count -gt 0) {'),
 ('scripts/policy_manifest_validate.ps1','denylist_violation','policy.target_denylisted'),
 ('scripts/policy_manifest_validate.ps1','robots_warn_non_strict','policy.robots_not_strict'),
 ('scripts/policy_manifest_validate.ps1','report_targets_include_urls','Target $target.url'),
 ('src/browser/compliance.rs','auth_markers','/account'),
 ('src/browser/compliance.rs','unknown_retailer_allowed','allowed: true'),
 ('src/browser/privacy.rs','scan_returns_redacted_text','redacted_text: String'),
 ('src/browser/privacy.rs','retention_exports_url','\"url\":\"{}\"'),
 ('src/browser/privacy.rs','unknown_hash_expired','unwrap_or(true)'),
]
for rel,name,needle in checks:
    text=(root/rel).read_text()
    lines=[i+1 for i,l in enumerate(text.splitlines()) if needle in l]
    print(f'{rel}::{name} -> {lines[:8]}')
PY
```

Output:

```text
scripts/policy_manifest_validate.ps1::exit_on_violations -> [671]
scripts/policy_manifest_validate.ps1::denylist_violation -> [627]
scripts/policy_manifest_validate.ps1::robots_warn_non_strict -> [612]
scripts/policy_manifest_validate.ps1::report_targets_include_urls -> [537, 623, 627]
src/browser/compliance.rs::auth_markers -> [207, 392]
src/browser/compliance.rs::unknown_retailer_allowed -> [246, 267]
src/browser/privacy.rs::scan_returns_redacted_text -> [30]
src/browser/privacy.rs::retention_exports_url -> [893]
src/browser/privacy.rs::unknown_hash_expired -> [873]
```

## What must fail closed

| Area | Required fail-closed behavior | Evidence / current gap |
|---|---|---|
| Missing Phase 9 gate implementation | If Phase 9 scripts/tests/artifacts are absent, BLK-015 remains blocked. | Discovery found `0` vault scripts, `0` retention scripts, no `artifacts/phase9`, no matching compliance/policy tests. |
| Policy violations | Any violation count > 0 must exit non-zero. | `policy_manifest_validate.ps1` exits `1` when `$violations.Count -gt 0` at line 671. |
| Denylist override | Any target matching denylist must fail, even if allowlisted. | Existing script adds `policy.target_denylisted` at line 627. |
| Robots mode | For Phase 9 production/local proof, `strict` should be required; `advisory` and `off` should fail unless Aamir explicitly approves a local fixture exception. | Current script only warns for non-strict robots at line 612; target schema permits `strict`, `advisory`, `off`. |
| Unknown/ambiguous authority | `source_authority = unknown`, `legal_basis = unknown`, missing approval, unsupported method/body/auth policy, malformed manifest, unreadable files, and scanner errors should fail. | Schema permits `unknown` authority/legal basis; a Phase 9 gate must disallow these except explicit local negative fixtures. |
| Authenticated/private URLs | URLs containing auth/private/account markers must fail; unknown retailers/domains must fail. | `src/browser/compliance.rs` detects auth markers, but unknown retailer path returns `allowed: true` with a concern at line 267. Phase 9 should invert this to deny. |
| Artifact capture | `body_capture = full`, file `redaction_status = raw/unknown`, redaction `status = failed/unknown`, or request/response redaction flags not true for sensitive data must fail. | Artifact schema currently allows `full`, `raw`, and `unknown`. |
| Vault refs | Inline credentials, real vault config, or real secret resolution must fail. Only fake/local refs are acceptable. | Target schema has `auth_ref` as unconstrained string with descriptive text only. |
| PII scan uncertainty | Unsupported file type, oversized input, binary input, parse failure, scanner crash, or PII detected under `pii_policy = block/no_pii_expected` must fail. | `scan_and_redact` exists, but a Phase 9 gate is not present. |
| Retention destructive action | Any purge/delete/rewrite path must refuse to run in Phase 9. Dry-run should be the only permitted mode. | No retention script exists. `RetentionRegistry::is_expired` treats unknown content as expired, which is good for blocking access but unsafe if wired directly to deletion. |

## What must be redacted or never emitted

Phase 9 reports and gate logs should **never print raw matched secret/PII values**. Emit counts, types, file/path IDs, hashes, and redacted placeholders only.

Required redactions:

- URLs: remove userinfo, query strings, fragments, session IDs, tokens, emails, phone-like path segments, and account/order identifiers before stdout/report emission.
- Headers: redact `Authorization`, `Cookie`, `Set-Cookie`, `Proxy-Authorization`, `X-API-Key`, `X-Auth-*`, `X-CSRF-*`, bearer/basic tokens, and any header containing `token`, `secret`, `key`, `credential`, `password`, or `session`.
- Bodies/forms/GraphQL variables: omit or hash by default; never include full request/response bodies in gate output.
- Artifact manifests: `files[].path` can be emitted only if path is local and non-secret; `sha256`, sizes, counts, redaction status, and retention metadata are safer than snippets.
- PII categories: email, phone, SSN, credit card, IP address, names, addresses, DOB. `src/browser/privacy.rs` has detectors/redactors for these categories, but Phase 9 should not log the returned `redacted_text` unless it is a tiny local fixture intentionally designed for tests. Prefer `count`, `types_found`, and `original_length`.
- Policy validation targets: current policy script includes raw target URLs in violation messages/report fields (`Target $target.url` line references 537/623/627). Phase 9 should sanitize these before writing reports.

## Fake/local vault reference rules

No real credentials or real vault backends should be configured for Phase 9. A safe local proof should use inert reference strings, for example:

- `local-vault://fixture/<id>`
- `vaultref://phase9-local/<id>`
- `mock://vault/<id>`

Required validations:

1. `auth_ref` must match an approved fake/local scheme and strict character allowlist.
2. `auth_ref` must not contain whitespace, `=`, `{}`, JSON, URL query/fragment, `Bearer`, `Basic`, `token`, `secret`, `password`, `apikey`, or credential-looking delimiters.
3. Request headers with credential-bearing names must either be omitted from local fixtures or contain only approved vault-ref placeholders.
4. The gate must not resolve refs against OS keyrings, cloud vaults, browser stores, password managers, environment variables, or `.env` files.
5. Reports should include only a ref ID or hash, never the dereferenced value.
6. Any attempted real vault config path, cloud vault URI, env-var substitution, or credential-like inline value should fail closed.

## PII scanning without leaking contents

Safe scanner behavior for Phase 9:

- Do not scan `.env`, credential stores, private key files, browser profiles, keychains, or arbitrary user home paths.
- Restrict inputs to explicitly allowed local fixture/artifact paths.
- Do not print matching substrings. Print only `{file_id/path, pii_count, pii_types, redaction_status, content_hash}`.
- If the scanner needs samples for debugging, generate synthetic fixtures with obvious fake values and label them as such.
- Treat scanner exceptions, malformed UTF-8, binary input, over-size limits, and unknown artifact classes as a failed gate.
- If `pii_policy = redact`, require redaction status `passed` and deny `raw/unknown` artifacts.
- If `pii_policy = block` or `no_pii_expected`, any detected PII should fail.
- If `pii_policy = allow_with_approval`, require an explicit local approval reference from Aamir; otherwise fail.

## Retention dry-run requirements

Because Phase 9 is local/no-secret proof and destructive retention purge/delete/rewrite is a hard stop, the retention gate should be dry-run only:

- Require an explicit `--dry-run` mode; absence of `--dry-run` fails.
- Reject `--purge`, `--delete`, `--rewrite`, `--apply`, `--force`, or equivalent destructive flags.
- Never call filesystem delete APIs in Phase 9, even for expired items.
- Output only a candidate list: item ID/hash, sanitized path, retention policy, expiry timestamp, reason, and `would_delete: true/false`.
- Unknown retention state should block use/quarantine, not trigger deletion.
- Retention manifests should escape JSON safely; current `RetentionRegistry::export_json` builds JSON manually and includes raw URLs, so a Phase 9 implementation should use structured serialization and sanitize URLs.
- Enforce retention bounds: schema minimum is `1`, but Phase 9 should also define a maximum or require Aamir approval for excessive retention.

## Security/privacy risks found

1. **No Phase 9 gate artifacts/scripts/tests found.** This is the main blocker and keeps BLK-015 open.
2. **Robots non-strict currently warns instead of failing.** That is acceptable for earlier policy docs but not for a compliance gate proof unless explicitly waived.
3. **Unknown retailer allowed in `ComplianceManager::is_scrape_allowed`.** Unknown boundaries should deny by default.
4. **Raw/full artifact states are schema-valid.** Phase 9 must layer stricter gate rules over schemas.
5. **`auth_ref` is not structurally constrained.** The schema text says inline secrets are forbidden, but enforcement is absent.
6. **Policy reports can disclose raw target URLs.** Query strings/fragments may contain PII or tokens.
7. **PII redaction result includes redacted text.** Useful internally, but report output should not include full text because missed PII could still leak.
8. **Retention export includes raw URLs and manual JSON formatting.** This risks URL leakage and invalid JSON escaping.
9. **No destructive-retention guard exists.** A future retention script must be explicitly dry-run only for Phase 9.
10. **PowerShell unavailable in this environment.** Existing `.ps1` gate could not be run here; Phase 9 proof needs either `pwsh` availability documented or a cross-platform/local test path.

## Recommended Phase 9 pass criteria

A local/no-secret compliance gate should pass only when all of the following are true:

- All target manifests validate with allowlist, denylist, strict robots, rate limits, compliance metadata, safe artifact policy, and no unknown legal/authority fields.
- All auth material is represented only by approved fake/local vault refs; no real secret backends or inline credentials are present.
- PII scanner emits only summary evidence and all artifacts are redacted/omitted according to policy.
- Artifact manifests reject `full`, `raw`, and `unknown` for sensitive contexts.
- Retention gate runs dry-run only and proves it refuses destructive purge/delete/rewrite.
- Reports are sanitized and contain no raw secrets, no raw PII matches, and no sensitive URL query/fragment material.
- Negative tests prove fail-closed behavior for missing policy, denylisted target, non-strict robots, inline credential, PII under block/no-PII policy, unknown retailer/legal basis, and destructive retention flags.

## Audit conclusion

Phase 9 should remain **not complete** until a dedicated local compliance/vault/redaction/retention gate and negative-test artifact set are added. Existing code provides helpful primitives but does not yet satisfy the Phase 9 proof objective by itself.
