# Agent 05 Phase 2 Contract Report: Compliance Policy Metadata and Gate Contract Truth

Date: 2026-06-12
Mode: report-only reconnaissance
Scope focus: BLK-015 and target manifest compliance/policy expansion
Workspace inspected: `/mnt/Personal/Nixe`
Assigned output: `docs/mega/phase2-contract-reports/agent-05-compliance-policy-contract.md`

## 1. Sources inspected

Required sources inspected:

- `AGENTS.md`
- `.hermes/project-memory.md`
- `docs/mega/tallow-1000x-blocker-register.md`
- `configs/tallow/targets.schema.json`
- `configs/tallow/targets.example.json`
- `docs/operations/target-policy.md`
- `scripts/policy_manifest_validate.ps1`
- `scripts/cost_compliance_gate.ps1`
- `src/browser/compliance.rs`
- `src/browser/privacy.rs`
- `src/legal_pass.rs`
- `src/privacy_pass.rs`
- `docs/tallow-scraper-full-task-list.md`
- `docs/strategy/goals-and-constraints.md`

Additional focused search:

- `src/**` for vault/secret-reference indicators. Result: vault modules exist under `src/vault/`, but the current target manifest `auth` and policy validator do not consume vault/secret references.

## 2. Current policy/compliance fields and validations

### 2.1 Workspace/process constraints relevant to this report

- `AGENTS.md` confirms the workspace is multi-project and dirty by design; no unrelated edits/reverts should be made.
- `.hermes/project-memory.md` sets the north star: privacy-safe, compliance-aware data collection and agent workflows, with privacy/legal gates enforced at compile and runtime.
- Phase 2 is explicitly for contract consolidation before feature/performance expansion.
- `docs/strategy/goals-and-constraints.md` makes compliance and target policy hard limits: “no bypass objectives are permitted.”

### 2.2 BLK-015 current truth

`docs/mega/tallow-1000x-blocker-register.md` has BLK-015 open:

- Severity: P1
- Area: Compliance
- Blocker: production scraper runs do not yet have enforced legal metadata, credential vault, redaction, retention, and compliance report gates.
- Evidence: `docs/tallow-scraper-full-task-list.md` leaves legal/privacy/security task cluster open; policy validator exists but is not a full production gate.
- Owner Phase: Phase 9
- Next action: add manifest/run-level compliance gates, retention purge, redaction, vault integration, and audit reports.

Important Phase 2 implication: BLK-015 implementation may be Phase 9, but the canonical contract must be designed in Phase 2 so schemas/artifacts/reports stop drifting.

### 2.3 Target manifest schema fields today

`configs/tallow/targets.schema.json` currently defines:

- Top-level:
  - `targets`: required array of unique absolute HTTP/HTTPS URL strings only.
  - `headers`: optional object of string headers.
  - `auth`: optional auth descriptor.
  - `retry`: optional retry policy.
  - `per_domain`: optional object keyed by hostnames, with overrides.
  - `policy`: optional by JSON schema, but required by `scripts/policy_manifest_validate.ps1` for governed runs.
- `auth`:
  - `mode`: required enum: `none`, `bearer`, `basic`, `api_key`, `custom_headers`.
  - Inline secret-bearing fields: `bearer_token`, `username`, `password`, `api_key_name`, `api_key_value`, `headers`.
  - Conditional requirements based on mode.
  - Schema description says “Keep secrets out of source control in real usage,” but the contract still permits inline secrets.
- `retry`:
  - `max_attempts`, `wave_concurrency`, `retry_on_status`, `retry_on_transport_errors`, `backoff_ms`.
- `per_domain` overrides:
  - `headers`, `auth`, `retry`, `extra_targets`.
- `policy`:
  - Required by schema when present: `allowlist`, `denylist`, `robots`, `rate_limits`.
  - `allowlist`: must include at least one `domains` or `url_patterns` selector.
  - `denylist`: selector object, can be empty.
  - `robots.mode`: enum `strict`, `advisory`, `off`.
  - `rate_limits.per_domain`: object keyed by `default` or domain pattern; each value must have at least one of `requests_per_second`, `requests_per_minute`, or `concurrent`.
  - `rate_limits.per_ip_pool`: object keyed by pool name; same rate-limit value shape.

Current schema gaps inside the manifest itself:

- `targets` cannot be first-class target objects in the schema, even though the PowerShell validator accepts target objects with a `url` field.
- No method/body/GraphQL/extraction/browser/artifact/retention/legal/source/cost/approval/redaction/audit contract.
- No canonical `policy.schema_version` or manifest `schema_version` field.

### 2.4 Target policy docs today

`docs/operations/target-policy.md` documents:

- `scripts/policy_manifest_validate.ps1` as a pre-launch policy gate.
- `policy.allowlist`, `policy.denylist`, `policy.robots`, and `policy.rate_limits` as required for governed runs.
- Validation behavior:
  - Every target must match allowlist.
  - Denylist overrides allowlist.
  - `robots.mode=strict` is intended for production; `advisory` and `off` are allowed but warned.
  - `rate_limits.per_domain` and `rate_limits.per_ip_pool` are required.
  - Process exits `1` when `violation_count > 0`; warnings do not fail.
- Report contract: `tallow.policy.validation.v1`, with fields `generated_at_utc`, `manifest_path`, `passed`, target/domain counts, `effective_policy`, violations, and warnings.

### 2.5 `scripts/policy_manifest_validate.ps1` actual behavior

The script is a structural and selector policy validator, not a full compliance gate.

Current validations:

- Reads either `-ManifestPath` or `-ManifestJson`, not both.
- Parses JSON with `ConvertFrom-Json`.
- Normalizes targets from either string entries or object entries with `url` field.
- Requires target URLs to be absolute `http` or `https`.
- Requires top-level `policy` object for governed runs.
- Rejects unknown properties under `policy`; currently only `allowlist`, `denylist`, `robots`, `rate_limits` are allowed.
- Validates allowlist/denylist selector object shapes and selector strings.
- Requires non-empty allowlist selector coverage.
- Checks every target matches allowlist.
- Checks no target matches denylist.
- Requires `robots.mode`; values outside `strict|advisory|off` are errors.
- Emits warning `policy.robots_not_strict` when mode is `advisory` or `off`.
- Validates rate-limit object shapes and positive values.
- Ensures each target host is covered by a per-domain rate limit or `default`.
- Emits warning `policy.rate_limit_burst_gt_minute` when burst exceeds requests/minute.
- Emits report schema `tallow.policy.validation.v1`.
- Hard-fails only when violation count is non-zero.

Notably absent:

- It does not invoke JSON Schema validation against `configs/tallow/targets.schema.json`.
- It does not verify robots.txt fetch/parse/allow decisions.
- It does not validate ToS/source authority or legal basis.
- It does not validate credential storage or secret references.
- It does not enforce redaction/PII/retention policy.
- It does not validate cost budgets, approval modes, or audit report presence.
- It does not validate that `robots.mode=strict` is mandatory for production; non-strict remains warning only.

### 2.6 `scripts/cost_compliance_gate.ps1` actual behavior

This script is a later-stage line-262 gate, not a target manifest compliance validator.

Current behavior:

- Defaults `RepoRoot` to Windows path `E:\Nixe`.
- Reads benchmark run report artifacts under `artifacts\bench\runs` by default.
- Looks for files named `benchmark_batch_http_t*_report.json`.
- Aggregates:
  - `metrics.estimated_cost_usd`
  - `metrics.expected_status_count`
  - `config.request_count`
- Computes:
  - `cost_per_1m_valid_records_usd`
  - baseline/latest measurable cost reduction percent
- Reads target table `artifacts\bench\targets\uplift_target_table_v1.json` and only checks whether serialized JSON mentions `cost|reduction`.
- Scans `tallow-search\docs\signoff` JSON files for line-262-ish compliance signoff entries.
- Declares pass when no blockers exist.
- Emits JSON fields including `cost_reduction_reference`, `target_has_cost_threshold`, `line262_signoff_entries`, `compliance_signoff_complete`, `blockers`, and `line262_gate_pass`.

Gaps:

- Cost thresholds are not represented in the target manifest.
- Per-run budget ceilings are not linked to manifest policy, domains, target classes, or fallback plans.
- Compliance signoff is discovered from docs/signoff JSON, not from a canonical run approval schema.
- Default paths are Windows-oriented while active platform is Linux/CachyOS.
- It writes an output JSON by default, so running it without explicit output path can mutate repo artifacts.

### 2.7 Rust compliance/runtime modules today

#### `src/browser/compliance.rs`

Current capabilities:

- Defines FTC affiliate disclosure constant.
- Defines DMCA/takedown structures:
  - `DmcaContact`, `TakedownReason`, `TakedownStatus`, `TakedownRequest`, `ProcessedTakedown`.
- Defines `AuthBoundary`:
  - `retailer`, `public_data_allowed`, `auth_bypass_prohibited`, `account_creation_prohibited`, `tos_url`, `last_reviewed`.
- Defines `LegalBasis` enum:
  - `PublicData`, `LegitimateInterest`, `Contract`, `NotAllowed`.
- Defines `ComplianceCheck` with `allowed`, `concerns`, `legal_basis`.
- Defines `ImagePolicy`:
  - `HotlinkOnly`, `HostThumbnail`, `Prohibited`.
- `ComplianceManager::new()` seeds default retailer auth boundaries for Amazon, Walmart, Target, Best Buy, Costco, Kroger.
- `is_scrape_allowed()` denies known authenticated-looking paths when auth bypass is prohibited.
- Unknown retailer returns `allowed=true` with a concern and `PublicData` basis.
- Takedowns auto-comply for DMCA/MAP/trademark/privacy reasons; ToS disputes go to review.
- Image policy prohibits some brand/image sources and otherwise hotlinks or permits thumbnails.

Gaps:

- Not connected to target manifest policy validation.
- Unknown retailers are allowed by default, which is unsafe for production policy.
- Auth boundaries are hardcoded defaults, not manifest/source-authority records.
- `tos_url` exists, but no `tos_reviewed_at`, `tos_status`, `source_authority`, reviewer, evidence hash, or expiry is enforced.
- No credential vault authorization model.
- No robots integration.
- No audit report schema emitted from these decisions.

#### `src/browser/privacy.rs`

Current capabilities:

- PII detection/redaction for:
  - Email, phone, SSN, credit card, IPv4, names, addresses, DOB.
- `scan_and_redact(text)` returns count, types found, redacted text, original length.
- Content fingerprinting via SimHash-like BLAKE3-derived fingerprint.
- In-memory `RetentionRegistry` with:
  - `content_hash`, `url`, `scraped_at`, `expires_at`, `legal_basis`, `retain_days`.
  - `register()`, `is_expired()`, `len()`, `is_empty()`, `export_json()`.

Gaps:

- PII redaction is not wired into target manifest or artifact bundle requirements.
- No redaction profile/policy in manifest.
- Retention registry is in-memory and can export JSON, but has no purge executor, no durable registry path, no artifact deletion policy, and no proof-of-purge report.
- Manual JSON string construction in `export_json()` is not an explicit schema-backed audit artifact contract.
- No configurable PII classes/sensitivity thresholds per target.

### 2.8 Compile-time legal/privacy passes today

#### `src/legal_pass.rs`

Current `@legal` annotation fields parsed:

- `basis`
- `purpose`
- `personal_data`
- `retain_for`
- `lia_completed`
- `consent_ref`
- `robots_txt`
- `rate_limit`

Current hard errors:

- `E0100`: network function has no `@legal`.
- `E0101`: missing `basis`.
- `E0102`: missing `purpose`.
- `E0103`: `personal_data: true` without `retain_for`.
- `E0104`: `retain_for: .forever` with `personal_data: true`.
- `E0105`: `legitimate_interest` without `lia_completed: true`.
- `E0106`: private return type without `personal_data: true`.
- `E0107`: unknown legal basis.
- `E0108`: `consent` basis without `consent_ref`.
- `E0109`: browser save/download operation without `retain_for`.

Current warning:

- `W0100`: `fetch()` with `personal_data: true` but no browser navigation operations.

Current audit entry:

- `BrowserAuditEntry` includes function name, legal basis, purpose, booleans for robots/rate limit config, and browser ops.

Gaps:

- `robots_txt` and `rate_limit` are presence/audit metadata, not resolved against manifest policy.
- No ToS/source authority fields.
- No credential/vault fields.
- No jurisdiction, data category, data subject, processor/controller, DPIA/LIA evidence reference, or approval reference.
- No emitted canonical compliance report schema for compile pass audit.

#### `src/privacy_pass.rs`

Current enforced privacy behavior:

- Private types cannot be logged/printed directly without `.redact()`, `.hash()`, or `.mask()`.
- Secret types cannot be logged/printed/serialized raw.
- Sensitive values in string interpolation are blocked.
- Module I/O sinks (`fs.write_file`, `http.post`, etc.) and logging functions are checked.
- Agent functions returning private data emit warning `W0210` pointing to agent safety pass.

Gaps:

- No manifest-level declaration of which fields in artifacts must be redacted, hashed, dropped, or quarantined.
- No artifact/report redaction proof.
- Comments mention storage without retention limits and zero-wipe codegen, but this report did not find a manifest/run contract tying those invariants to artifacts.

### 2.9 Task-list current truth

`docs/tallow-scraper-full-task-list.md` still marks the following Security/Legal/Compliance items open:

- TSK-1401: enforce `@legal` metadata for all production scraping scripts.
- TSK-1402: credential vault integration for authenticated targets.
- TSK-1403: secret redaction in logs and artifacts.
- TSK-1404: per-target data retention policy and automatic purge.
- TSK-1405: compliance report generator per run.
- TSK-1406: security review checklist before each major release.

Also relevant open items:

- TSK-0302: per-domain method/headers/payload/auth/parser strategy.
- TSK-0303: allowlist/denylist.
- TSK-0304: robots policy mode.
- TSK-0305: rate-limit config.
- TSK-0706: legal-safe handling for authenticated targets requiring credentials.

## 3. Gap inventory against requested dimensions

### 3.1 Legal metadata

Current:

- Compile-time `@legal` has basis/purpose/personal_data/retention/consent/LIA/robots/rate-limit hints.
- Runtime `AuthBoundary` has ToS URL and last-reviewed timestamp.

Gaps:

- No canonical manifest `legal` object.
- No required source authority fields per target/domain.
- No reviewer/approval reference.
- No legal basis evidence reference or expiry.
- No jurisdiction/data-category model.
- No ToS review state or source authority decision.
- No mapping between `.tl @legal` annotations and manifest policy.

### 3.2 Credential vault and secret references

Current:

- Target manifest `auth` allows inline `bearer_token`, `password`, `api_key_value`, and custom headers.
- Vault modules exist under `src/vault/`, but target manifest auth does not reference them.

Gaps:

- No `secret_ref`, `vault_ref`, `credential_ref`, scope, audience, rotation, expiry, or allowed-target binding.
- No hard fail for inline secrets.
- No audited credential access report.
- No per-domain credential authorization policy.

### 3.3 PII handling

Current:

- `src/browser/privacy.rs` can detect and redact common PII classes.
- `src/privacy_pass.rs` blocks raw private/secret values at compile-time in many logging/sink contexts.

Gaps:

- No manifest `pii`/`data_handling` declaration.
- No target-level expected PII class declaration.
- No policy for unknown PII hits: fail, quarantine, redact, hash, warn.
- No required proof in artifact bundle that raw artifacts were redacted or isolated.

### 3.4 Redaction

Current:

- Compile-time private/secret redaction is enforced at source level.
- Browser privacy scanner can produce redacted text.

Gaps:

- No redaction profile contract for logs/raw responses/normalized rows/screenshots/HAR/PDF/downloads.
- No secret redaction in artifacts guaranteed by manifest/report schema.
- No hash/salt policy for identifiers.
- No structured redaction counts in run reports.

### 3.5 Retention purge

Current:

- `RetentionRegistry` tracks expiry in memory and can export JSON.
- Legal pass enforces `retain_for` for personal data and browser save operations.

Gaps:

- No manifest retention object per target/artifact class.
- No purge command/gate/proof report.
- No durable retention registry schema.
- No default maximum retention.
- No distinction between raw, normalized, logs, screenshots, HAR, PDFs, downloads, and audit records.

### 3.6 Robots

Current:

- Manifest policy has only `robots.mode` (`strict|advisory|off`).
- Validator warns when not strict.
- Legal pass can record presence of `robots_txt` annotation.

Gaps:

- No robots fetch/parse/cache artifact.
- No per-target robots decision in validation report.
- No user-agent-specific rules.
- `robots.mode=off` and `advisory` are warnings, not hard production failures.
- No canonical bypass/override approval model.

### 3.7 ToS/source authority

Current:

- `AuthBoundary` stores hardcoded `tos_url` and `last_reviewed`.

Gaps:

- No manifest `source_authority`/`terms` contract.
- No ToS status enum such as `allowed`, `restricted`, `prohibited`, `unknown`, `requires_review`.
- No evidence URL/hash, reviewer, reviewed-at, expires-at, or citation field.
- No authority level: first-party API, public website, licensed dataset, user-provided account, research crawl, internal source.
- No hard fail for unknown/prohibited ToS state.

### 3.8 Audit reports

Current:

- `policy_manifest_validate.ps1` emits `tallow.policy.validation.v1`.
- Legal pass can collect browser audit entries, but no standalone report file schema is established.
- `cost_compliance_gate.ps1` emits a gate JSON for line-262 cost/compliance signoff.

Gaps:

- No canonical run compliance report schema.
- No field-level decisions, gate outcomes, evidence hashes, approvals, redaction counts, retention schedule, purge status, or secret access audit.
- No manifest-to-artifact traceability.

### 3.9 Cost budgets

Current:

- Strategy defines P0 budget `<= $3.50 / 1k successful results`.
- Cost compliance script computes benchmark cost per 1M valid records and reduction thresholds.

Gaps:

- No per-run/per-domain/per-target cost budgets in manifest.
- No fallback budget or browser escalation budget.
- No hard fail when estimated cost exceeds budget before launch.
- No canonical cost report fields in target manifest/artifact report schemas.

### 3.10 Approval modes

Current:

- Cost gate looks for line-262 signoff in `tallow-search/docs/signoff` JSON.
- No target manifest approval mode.

Gaps:

- No `approval.mode` contract (`automatic`, `manual_required`, `break_glass`, `disabled`, etc.).
- No approver identity/reference/expiry/scope.
- No override reason/evidence.
- No hard fail for manual-required approval missing.

## 4. Proposed canonical compliance policy contract fields

Recommended Phase 2 schema direction: add a versioned `compliance` object to the target manifest, and mirror the resolved/effective outcome in artifact and report schemas.

### 4.1 Manifest-level fields

```json
{
  "schema_version": "tallow.targets.v2",
  "manifest_id": "targets-example-001",
  "compliance": {
    "schema_version": "tallow.compliance.policy.v1",
    "profile": "production",
    "owner": "team-or-person",
    "approval": {
      "mode": "manual_required",
      "approval_ref": "approval://...",
      "approved_by": "...",
      "approved_at_utc": "...",
      "expires_at_utc": "...",
      "scope": ["manifest", "run", "domain", "target"],
      "override_reason": ""
    },
    "legal": {
      "basis": "public_data",
      "purpose": "price monitoring",
      "jurisdictions": ["US"],
      "personal_data_expected": false,
      "data_categories": ["product", "price"],
      "data_subject_categories": [],
      "lia_ref": null,
      "dpia_ref": null,
      "consent_ref": null,
      "contract_ref": null
    },
    "source_authority": {
      "authority_type": "public_web",
      "terms_url": "https://example.com/terms",
      "terms_status": "allowed",
      "reviewed_by": "...",
      "reviewed_at_utc": "...",
      "expires_at_utc": "...",
      "evidence_refs": ["artifact://tos-review.json"],
      "notes": ""
    },
    "robots": {
      "mode": "strict",
      "user_agent": "TallowBot/1.0",
      "cache_ttl_seconds": 86400,
      "required_decision": "allow",
      "override_ref": null
    },
    "auth": {
      "mode": "none",
      "credential_ref": null,
      "secret_refs": [],
      "inline_secrets_allowed": false,
      "account_creation_allowed": false,
      "auth_bypass_allowed": false
    },
    "pii": {
      "expected": false,
      "classes": [],
      "on_detected_unexpected": "hard_fail",
      "scanner_profile": "default"
    },
    "redaction": {
      "logs": "required",
      "raw_responses": "required_for_pii",
      "normalized_rows": "required_for_pii",
      "screenshots": "manual_review_required",
      "har": "required",
      "downloads": "manual_review_required",
      "secret_patterns": "required"
    },
    "retention": {
      "default_retain_days": 30,
      "max_retain_days": 365,
      "artifact_classes": {
        "raw_response": { "retain_days": 7, "purge": "automatic" },
        "normalized_row": { "retain_days": 90, "purge": "automatic" },
        "logs": { "retain_days": 30, "purge": "automatic" },
        "audit_report": { "retain_days": 365, "purge": "manual_review" }
      },
      "purge_report_required": true
    },
    "cost_budget": {
      "max_run_cost_usd": 10.0,
      "max_cost_per_1k_success_usd": 3.50,
      "max_browser_fallback_cost_usd": 2.0,
      "on_budget_exceeded": "hard_fail"
    },
    "audit": {
      "report_required": true,
      "include_policy_snapshot": true,
      "include_secret_access": true,
      "include_redaction_summary": true,
      "include_retention_schedule": true,
      "include_robots_decisions": true,
      "include_source_authority": true
    }
  }
}
```

### 4.2 Target/domain-level overrides

For Phase 2 target expansion, each target should become an object or support object form alongside legacy strings:

```json
{
  "id": "example-api-products",
  "url": "https://example.com/api/products",
  "method": "GET",
  "domain": "example.com",
  "compliance": {
    "legal": { "basis": "public_data", "purpose": "product catalog monitoring" },
    "source_authority": { "terms_status": "allowed" },
    "robots": { "mode": "strict" },
    "auth": { "mode": "none" },
    "pii": { "expected": false },
    "retention": { "default_retain_days": 30 }
  }
}
```

Rules:

- Manifest-level `compliance` supplies defaults.
- Domain-level overrides may only narrow or add evidence.
- Target-level overrides may be stricter than domain/manifest defaults.
- Overrides cannot weaken hard-fail requirements without `approval.override_ref`.

### 4.3 Artifact bundle fields

Every run artifact bundle should include:

- `manifest_snapshot_hash`
- `compliance_policy_snapshot`
- `effective_compliance_policy`
- `policy_validation_report_ref`
- `robots_decision_report_ref`
- `source_authority_report_ref`
- `secret_access_report_ref`
- `redaction_report_ref`
- `retention_schedule_ref`
- `purge_report_ref` when purge runs
- `cost_report_ref`
- `approval_report_ref`
- `compliance_gate_status`: `passed|warning|failed|not_run`

### 4.4 Run compliance report fields

Proposed `tallow.compliance.run_report.v1`:

- `schema_version`
- `generated_at_utc`
- `run_id`
- `manifest_path`
- `manifest_hash`
- `policy_profile`
- `passed`
- `gate_summary`: counts by `hard_fail`, `warning`, `info`
- `effective_policy`
- `targets_total`, `domains_total`
- `decisions[]`:
  - `target_id`, `url`, `domain`
  - `allowlist_decision`, `denylist_decision`
  - `robots_decision`
  - `tos/source_authority_decision`
  - `legal_basis_decision`
  - `auth/credential_decision`
  - `pii/redaction_decision`
  - `retention_decision`
  - `cost_budget_decision`
  - `approval_decision`
- `violations[]`
- `warnings[]`
- `evidence_refs[]`
- `audit_hashes`

## 5. Hard fail vs warning recommendations

### 5.1 Hard fail gates for production profiles

- Missing `compliance.schema_version` or unknown compliance profile.
- Missing `policy` object for governed run.
- Target URL invalid or unsupported scheme.
- Target not allowlisted.
- Target denylisted.
- Missing per-domain/per-IP-pool rate limit.
- Invalid rate-limit values.
- `robots.mode=off` in production without explicit approval override.
- `robots.mode=advisory` in production unless profile explicitly allows advisory.
- Robots decision is disallow in strict mode.
- Missing legal basis/purpose for network or browser target.
- Unknown/prohibited legal basis.
- `personal_data_expected=true` without finite retention.
- PII detected when `pii.expected=false` and `on_detected_unexpected=hard_fail`.
- Raw secret or inline secret present in manifest when `inline_secrets_allowed=false`.
- Auth mode requiring credentials without `credential_ref`/`secret_ref`.
- Auth bypass/account creation requested without approval.
- Missing source authority/ToS status for production target.
- `terms_status=prohibited` or `unknown` without review/approval.
- Missing required approval for `manual_required` or override modes.
- Missing redaction policy for logs/artifacts that may contain PII/secrets.
- Missing retention policy for raw/browser save/download artifacts.
- Cost budget absent for production if cost gate is enabled.
- Estimated cost exceeds budget and `on_budget_exceeded=hard_fail`.
- Compliance run report missing before production completion.

### 5.2 Warning gates

- `robots.mode=advisory` in development/research profiles.
- `robots.mode=off` only in local/mock/non-network profiles.
- Unknown retailer/source in non-production profile.
- `rate_limit.burst > requests_per_minute`.
- Missing optional reviewer notes when status is otherwise allowed.
- PII scanner inconclusive but no PII matched.
- Cost budget close to threshold, but not exceeded.
- Retention purge due soon but not overdue.
- Browser fallback used within budget but above expected rate.
- `@legal` browser audit entry has no robots/rate-limit annotation when manifest supplies equivalent policy; warn until manifest-annotation reconciliation exists.

## 6. Proposed files to create/modify in implementation phases

Report-only recommendation; no implementation files were changed.

### Create

- `schemas/tallow/compliance-policy.schema.json`
- `schemas/tallow/compliance-run-report.schema.json`
- `schemas/tallow/robots-decision-report.schema.json`
- `schemas/tallow/source-authority.schema.json`
- `schemas/tallow/secret-access-report.schema.json`
- `schemas/tallow/redaction-report.schema.json`
- `schemas/tallow/retention-schedule.schema.json`
- `schemas/tallow/purge-report.schema.json`
- `docs/operations/compliance-policy.md`
- `docs/operations/compliance-run-report.md`
- `scripts/compliance_manifest_validate.py` or Linux-first Rust/CLI equivalent
- `scripts/retention_purge.py` or Tallow CLI subcommand
- `tests/fixtures/compliance/` with valid/invalid manifests

### Modify

- `configs/tallow/targets.schema.json`
  - Add manifest `schema_version`.
  - Add object-form `targets[]` with legacy string compatibility.
  - Add `compliance` contract.
  - Replace inline secret auth fields with refs or mark them dev-only.
- `configs/tallow/targets.example.json`
  - Convert to canonical v2 example with compliance fields.
- `scripts/policy_manifest_validate.ps1`
  - Either deprecate in favor of Linux-first validator or make it call schema validation and compliance validation.
  - Stop accepting object targets that the JSON schema rejects, or update schema first.
- `scripts/cost_compliance_gate.ps1`
  - Make Linux paths first-class.
  - Consume manifest cost budgets and emit canonical cost/compliance gate report.
- `docs/operations/target-policy.md`
  - Update from narrow allow/deny/robots/rate policy to full compliance policy contract.
- `src/legal_pass.rs`
  - Add bridge/report output to canonical compliance schema.
  - Reconcile `@legal` annotations with manifest compliance policy.
- `src/privacy_pass.rs`
  - Connect privacy diagnostics to run/artifact redaction requirements.
- `src/browser/compliance.rs`
  - Replace/augment hardcoded retailer boundaries with manifest/source-authority records.
  - Deny unknown source in production.
- `src/browser/privacy.rs`
  - Add durable retention registry and purge proof integration.
- Artifact/report schemas under `schemas/tallow/` once the artifact owner finalizes names.
- `docs/tallow-scraper-full-task-list.md`
  - After implementation, update TSK-1401..1405 to point to concrete gates/reports.

## 7. Validation commands run and outputs

### 7.1 Tool availability check

Command:

```bash
printf 'pwsh='; command -v pwsh || true; printf 'powershell='; command -v powershell || true; printf 'python3='; command -v python3 || true
```

Exact output:

```text
pwsh=powershell=python3=/home/aamir/.hermes/hermes-agent/venv/bin/python3
```

Exit code: `0`

### 7.2 JSON parse check for current manifest schema and example

Command:

```bash
python3 - <<'PY'
import json
for path in ['configs/tallow/targets.schema.json','configs/tallow/targets.example.json']:
    with open(path, 'r', encoding='utf-8') as f:
        json.load(f)
    print(f'OK {path}')
PY

pwsh -NoProfile -File scripts/policy_manifest_validate.ps1 -ManifestPath configs/tallow/targets.example.json

pwsh -NoProfile -File scripts/cost_compliance_gate.ps1 -RepoRoot /mnt/Personal/Nixe -OutputJson /tmp/nixe-cost-compliance-gate.json
```

Exact output:

```text
OK configs/tallow/targets.schema.json
OK configs/tallow/targets.example.json
/usr/bin/bash: line 11: pwsh: command not found
/usr/bin/bash: line 13: pwsh: command not found
```

Exit code: `127`

Interpretation:

- The JSON files parse successfully.
- PowerShell-based policy/cost gates could not be executed on this active Linux/CachyOS environment because neither `pwsh` nor `powershell` is installed/resolved in PATH.
- This is a gate portability risk for Phase 2/production validation.

### 7.3 Cargo test command with invalid multi-filter invocation

Command:

```bash
cargo test --locked legal_pass::tests::browser_audit_entries_collected privacy_pass::tests::private_in_string_interpolation_caught browser::privacy::tests::test_retention_register_and_len browser::compliance::tests::authenticated_path_denied -- --nocapture
```

Exact output:

```text
error: unexpected argument 'privacy_pass::tests::private_in_string_interpolation_caught' found

Usage: cargo test [OPTIONS] [TESTNAME] [-- [ARGS]...]

For more information, try '--help'.
```

Exit code: `1`

Interpretation: Cargo accepts one positional test filter; the command was corrected by running focused filters separately.

### 7.4 Focused Rust compliance/privacy checks

Command:

```bash
cargo test --quiet --locked --lib legal_pass::tests::browser_audit_entries_collected -- --nocapture
cargo test --quiet --locked --lib privacy_pass::tests::private_in_string_interpolation_caught -- --nocapture
cargo test --quiet --locked --lib browser::privacy::tests::test_retention_register_and_len -- --nocapture
cargo test --quiet --locked --lib browser::compliance::tests::authenticated_path_denied -- --nocapture
```

Observed final result output for each of the four commands:

```text
running 1 test
.
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 6024 filtered out; finished in 0.00s
```

Overall exit code: `0`

Notes:

- The terminal output also included repeated pre-existing Rust warnings, including unused imports/variables and unexpected cfg `real-ml`; no test failure occurred.
- The tool output for an earlier non-quiet all-target run was very large and was truncated by the harness, but the corrected quiet `--lib` run above completed successfully.

## 8. Blockers, risks, and confidence

### Blockers

- BLK-015 remains open: no full production compliance gate contract exists yet.
- The current policy validator is PowerShell-only in practice; `pwsh`/`powershell` is not available in the inspected Linux/CachyOS shell.
- Current `targets.schema.json` and `policy_manifest_validate.ps1` disagree on target shape: schema requires URL strings; script accepts objects with `url`.
- Inline secret-bearing auth fields are still valid by schema.
- No canonical compliance run report schema exists.
- No manifest-level legal/source authority/redaction/retention/cost/approval contract exists.

### Key risks

- False production confidence: allowlist/denylist/robots-mode/rate-limit validation may pass while legal basis, ToS, vault references, redaction, retention purge, and audit reports are absent.
- Secrets can be accidentally committed because inline auth fields are schema-valid.
- Robots policy is mode-only and does not prove per-target allowance.
- Unknown retailer/source currently allows at runtime in `ComplianceManager`, which is not production-safe.
- Retention tracking exists only in memory and does not purge artifacts.
- Cost/compliance gate is detached from target manifest policy and line-262 signoff discovery is not a canonical approval contract.

### Confidence

- Confidence: high for current contract truth and gap inventory based on direct inspection of required files.
- Confidence: medium-high for proposed field set; final names should be reconciled with other Phase 2 agents covering target manifest, artifact bundle, extraction, and report schemas.
- Execution confidence: medium because PowerShell gates could not be run in the active Linux/CachyOS environment; Rust focused tests and JSON parse checks did run.

## 9. Recommended immediate Phase 2 decision

Adopt a versioned `compliance` object in the Phase 2 target manifest contract and require every production run to emit a `tallow.compliance.run_report.v1` report. Keep the current narrow `policy` validator as a compatibility gate only until the Linux-first canonical compliance validator exists.

Minimum Phase 2 acceptance for BLK-015 contract readiness:

- Schema has canonical fields for legal basis, source authority/ToS, robots decision policy, credential refs, PII/redaction, retention/purge, cost budgets, approval, and audit report requirements.
- Manifest validator can hard-fail missing/unsafe fields in production profile.
- Artifact/report schema can prove the policy snapshot and per-target decisions used during the run.
- PowerShell-only gates are either ported, wrapped, or marked non-canonical for Linux/CachyOS production.
