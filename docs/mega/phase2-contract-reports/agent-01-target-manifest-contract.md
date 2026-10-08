# Agent 01 Phase 2 Report: Target Manifest Contract Truth and Migration Path

Date: 2026-06-12  
Scope: BLK-008 target manifest contract, producers, consumers, and Phase 2 migration path.  
Mode: report-only; no shared source/schema/script/docs edits made beyond this assigned report file.

## Executive summary

BLK-008 is real and still open: the current manifest contract is useful but transitional. The JSON Schema at `configs/tallow/targets.schema.json` only permits `targets` as an array of URL strings, plus global `headers`, inline `auth`, `retry`, `per_domain`, and a structural `policy` object. Several PowerShell consumers already accept richer target objects with `url`, `method`, and `payload`, but the schema rejects those objects and the main injection/runtime path discards method/payload semantics before execution.

The highest-risk drift is:

- Schema says `targets[]` is URL string only.
- `prepare_tallow_run_config.ps1`, `queue_dispatcher.ps1`, `policy_manifest_validate.ps1`, and `inject_manifest_into_tl.ps1` accept object targets with at least `url`.
- `prepare_tallow_run_config.ps1` and `queue_dispatcher.ps1` preserve `method` and `payload` into generated launch configs.
- `inject_manifest_into_tl.ps1` only injects URL strings into `let target_urls = [...]`, warns on non-GET/payload entries, and the TL template still runs `http.batch(urls, concurrency, headers)` with global headers.
- `launch_tallow_parallel.ps1` launches `tallow run <script>` and does not apply per-target method/payload from `ConfigPath` at runtime.
- `policy_manifest_validate.ps1` is a policy-shape and allow/deny/rate/robots structural gate, but it is standalone and not fail-closed in all run paths.

Phase 2 should define a versioned canonical manifest contract with first-class request, extraction, fallback, artifact, compliance, budget, and schedule metadata; then provide an explicit v0/v1 compatibility layer that coerces string URL targets into canonical target objects.

## Files inspected

Required files inspected:

- `AGENTS.md`
- `.hermes/project-memory.md`
- `docs/mega/tallow-1000x-blocker-register.md`
- `configs/tallow/targets.schema.json`
- `configs/tallow/targets.example.json`
- `scripts/inject_manifest_into_tl.ps1`
- `scripts/policy_manifest_validate.ps1`
- `docs/operations/target-policy.md`
- `docs/tallow-scraper-full-task-list.md`

Additional relevant producers/consumers/docs inspected:

- `configs/tallow/README.md`
- `scripts/prepare_tallow_run_config.ps1`
- `scripts/queue_dispatcher.ps1`
- `scripts/retry_budget_engine.ps1`
- `scripts/launch_tallow_parallel.ps1`
- `docs/operations/manifest-injection.md`
- `docs/operations/retry-budget.md`
- `docs/operations/queue-dispatcher.md`
- `docs/mega/tallow-1000x-system-map.md`
- `docs/mega/tallow-1000x-capability-matrix.md`

Workspace guidance from `AGENTS.md`: the workspace is dirty by design; avoid broad/noisy paths and do not revert unrelated edits. Project memory confirms Phase 2 is specifically contract consolidation for canonical target manifests, extraction schemas, artifact bundles, error taxonomy, compliance metadata, and related gates.

## Current contract truth

### Current schema shape

`configs/tallow/targets.schema.json` is Draft 2020-12 with:

- Top-level type: object.
- Top-level `additionalProperties: false`.
- Top-level required fields: `targets` only.
- Top-level properties:
  - `targets`
  - `headers`
  - `auth`
  - `retry`
  - `per_domain`
  - `policy`

Observed command summary:

```text
top_level=targets,headers,auth,retry,per_domain,policy
required=targets
targets_items={"$ref": "#/$defs/url"}
policy_required=allowlist,denylist,robots,rate_limits
auth_modes=none,bearer,basic,api_key,custom_headers
robots_modes=strict,advisory,off
rate_limit_fields=requests_per_second,requests_per_minute,burst,concurrent,cooldown_ms
```

Important details:

- `targets` is `array`, `minItems: 1`, `uniqueItems: true`, with each item `$ref: #/$defs/url`.
- `$defs.url` is string-only, `format: uri`, `pattern: ^https?://`, `minLength: 10`.
- `headers` is a string-to-string object.
- `auth` supports modes `none`, `bearer`, `basic`, `api_key`, `custom_headers`, with direct secret values such as `bearer_token`, `password`, and `api_key_value`.
- `retry` supports `max_attempts`, `wave_concurrency`, `retry_on_status`, `retry_on_transport_errors`, and `backoff_ms`.
- `per_domain` is keyed by hostname and may override `headers`, `auth`, `retry`, and `extra_targets`.
- `policy` is optional at the top schema level, but if present requires `allowlist`, `denylist`, `robots`, and `rate_limits`.
- `policy.allowlist` requires at least one domain or URL pattern. `policy.denylist` is structurally required by policy validator/docs, but can contain empty selectors.
- `policy.robots.mode` enum is `strict`, `advisory`, `off`.
- `policy.rate_limits` requires `per_domain` and `per_ip_pool`, each containing rate limit objects with at least one of `requests_per_second`, `requests_per_minute`, or `concurrent`.

### Current example shape

`configs/tallow/targets.example.json` is fully string-target based:

```text
target_count=5
target_entry_types=str
hosts=api.apollo.io,app.apollo.io,www.apollo.io
header_count=3
retry_wave_concurrency=[200, 80, 30]
per_domain_keys=app.apollo.io,api.apollo.io
policy_robots_mode=advisory
```

It includes:

- Five URL string targets, all Apollo-related.
- Global HTTP headers: `Accept`, `User-Agent`, `Referer`.
- Retry policy with three wave concurrency values.
- Per-domain retry/header overrides for `app.apollo.io` and `api.apollo.io`.
- Policy allowlist/denylist, robots advisory mode, per-domain and per-IP-pool rate limits.

### Current documentation contract

`configs/tallow/README.md` maps current manifest fields to the existing TL template:

- `targets` -> `target_urls`
- `headers` -> `headers`
- `retry.wave_concurrency[0..2]` -> `l1_concurrency`, `l2_concurrency`, `l3_concurrency`
- `retry.max_attempts` -> total waves you run
- `policy` -> pre-launch governance checked by `scripts/policy_manifest_validate.ps1`

`docs/operations/target-policy.md` defines the governed policy object and states the policy validator should be the pre-launch policy gate. It requires/validates:

- allowlist coverage for every target.
- denylist override blocking.
- robots mode shape and warning for non-`strict`.
- per-domain and per-IP-pool rate limit structure.

`docs/operations/manifest-injection.md` accurately documents the transitional limitation: injection only generates `target_urls`, global `headers`, and `l1/l2/l3` concurrency, while per-domain headers and non-GET/payload targets are warned but not represented in the global `http.batch(...)` template.

`docs/mega/tallow-1000x-blocker-register.md` records BLK-008 as open and says the schema lacks first-class method, body, GraphQL operation, extraction schema, browser fallback, artifact policy, retention, and legal metadata depth.

`docs/mega/tallow-1000x-system-map.md` independently confirms the same drift: target manifest schema is too narrow and disagrees with PowerShell behavior for object targets, method/payload, and per-domain headers.

## Current producer/consumer behavior vs schema behavior

### `policy_manifest_validate.ps1`

Current behavior:

- Accepts `-ManifestPath` or `-ManifestJson`.
- Parses JSON and normalizes targets through `Get-NormalizedTargets`.
- Accepts each target as either:
  - URL string, or
  - object with a `url` field.
- Ignores object fields beyond `url` for policy purposes.
- Requires a top-level `policy` object for governed runs.
- Validates allowlist, denylist, robots mode, rate limit shape, target host coverage, and denylist hits.
- Emits report schema `tallow.policy.validation.v1`.
- Exits nonzero when violations exist.

Schema mismatch:

- The JSON Schema rejects object targets because `targets.items` is only `#/$defs/url` string.
- The policy validator accepts object targets with `url`, but does not validate `method`, `payload`, `headers`, GraphQL fields, extraction strategy, fallback policy, artifact policy, retention/legal metadata, or per-target budgets.
- The schema makes `policy` optional; the policy validator makes `policy` required for governed runs.

### `prepare_tallow_run_config.ps1`

Current behavior:

- Requires `-ManifestPath` and `-OutputConfigPath`.
- Reads manifest JSON.
- Requires `targets` array.
- Accepts target entries as strings or objects.
- String target is normalized to `{ url, method: "GET" }`.
- Object target requires `url`, defaults empty/missing `method` to `GET`, uppercases method, and preserves `payload` if present.
- Emits launch config schema `tallow.launch.config.v1` with:
  - `manifest.source_path`, `manifest.source_sha256`, `target_count`, `header_count`
  - `defaults.method = GET`, request/connect timeouts, retries, redirects
  - `run.script_path`
  - `input.headers`
  - `input.targets` containing normalized objects
- Does not validate object target fields against JSON Schema.
- Does not invoke `policy_manifest_validate.ps1`.
- Does not carry GraphQL/extraction/browser/artifact/legal/schedule fields.

Schema/runtime mismatch:

- It supports object targets that the schema forbids.
- It preserves `method` and `payload` in config, but downstream injection/runtime does not fully execute them.

### `inject_manifest_into_tl.ps1`

Current behavior:

- Reads `-ManifestPath`, `-ConfigPath`, or config-linked `manifest.source_path`.
- Target source precedence:
  1. `config.input.targets` if present.
  2. otherwise `manifest.targets`.
  3. plus `manifest.per_domain.<host>.extra_targets` when present.
- Accepts target entries as strings or objects with `url`.
- Counts non-GET object targets and targets with `payload`.
- Builds only a string URL block: `let target_urls = [...]`.
- Builds one global `headers` object.
- Merges top-level `manifest.auth` into global headers, including bearer/basic/API key/custom headers.
- Maps only the first three `retry.wave_concurrency` values to `l1_concurrency`, `l2_concurrency`, `l3_concurrency`.
- Warns when per-domain header overrides exist because the TL template cannot represent them as per-target/per-domain headers.
- Warns when non-GET/payload targets exist because the current TL template uses `http.batch(urls, concurrency, headers)`.

Critical behavior vs schema:

- The injector accepts object targets that schema rejects.
- It detects `method` and `payload`, but drops them for execution.
- It turns auth secrets into generated TL header literals.
- It cannot apply per-domain header overrides despite the schema permitting them.
- It only maps concurrency globally, not per-domain retry behavior.

### `queue_dispatcher.ps1`

Current behavior:

- Reads a large target manifest.
- Accepts string targets or object targets with `url`, `method`, and optional `payload`.
- Preserves object target shape into shard manifests.
- Builds per-shard `tallow.launch.config.v1` files with normalized object targets.
- Emits queue state schema `tallow.queue.state.v1` and launch command scripts.
- Calls `inject_manifest_into_tl.ps1` and then `launch_tallow_parallel.ps1` for each shard.

Critical behavior vs schema/runtime:

- It supports object targets and sharding but still routes through injection, so method/payload semantics are still not executed by the current TL batch template.
- It does not run the policy validator as a mandatory precheck.
- It remains fixed-shard/serial command orchestration, not the canonical adaptive scheduler.

### `retry_budget_engine.ps1`

Current behavior:

- Accepts manifest-style config or launch config.
- Converts string/object targets to URL list for domain extraction.
- Reads global and per-domain `retry` fields.
- Supports optional `retry_budget_by_error_class`, `budget_by_error_class`, or `retry_budget` despite those not being in the current JSON Schema.
- Emits `tallow.retry.plan.v1` with domain policies, error-class retryability, budgets, and deterministic jitter/backoff schedule.

Schema/runtime mismatch:

- It recognizes retry-budget fields that the current schema does not define.
- It does not model request method/body/GraphQL/extraction/browser/artifact/legal schedule metadata.
- Its plan is currently launcher-hint oriented, not proven as mandatory runtime enforcement.

### `launch_tallow_parallel.ps1`

Current behavior:

- Reads `ConfigPath` mainly for `run.script_path`, `limits.workers`, and `limits.connections`.
- Launches worker processes with `tallow run <script>`.
- Applies connection hint environment variables.
- Emits `launch_report.json` with launch/run process metadata and presence/absence of summary/csv/full artifacts.

Contract implication:

- `ConfigPath.input.targets[].method` and `.payload` are not used by the launcher itself.
- Any target semantics must already have been rendered into the TL script, and the current injector renders only URL strings/global headers/concurrency.

## Current limitations relative to BLK-008

The current contract cannot safely express or enforce the target/run intent needed for the Phase 2+ architecture.

Missing or inadequate fields:

- Manifest versioning:
  - No top-level `schema_version` or `manifest_version`.
  - No manifest ID/name/owner/revision semantics.
- Target identity:
  - No per-target `id`, `group`, tags, dataset, priority, or correlation fields.
- Request method/body:
  - Schema lacks `method`, `body`/`payload`, content type, encoding, query params, redirects, timeout, max bytes, decompression policy, idempotency, and request fingerprint profile.
- GraphQL:
  - No operation name/type, query text/ref, variables/ref/template, persisted query hash, batching rules, pagination/cursor semantics, or response envelope path.
- Headers/auth/secrets:
  - Only global/per-domain string headers.
  - Auth values are inline secret material, not secret refs.
  - No per-target header merge/removal policy.
  - No vault provider/key ref, env ref, file ref, redaction class, or credential scope.
- Parser/extraction strategy:
  - No parser strategy registry (`json`, GraphQL envelope, HTML selectors, markdown, RSS, custom).
  - No `extraction_schema_ref`, output row schema, selector profile, JSONPath/JMESPath paths, confidence thresholds, null-reason policy, drift/healing/pagination settings, or quarantine policy.
- Browser fallback:
  - No HTTP-first vs browser fallback policy, reason codes, allowed triggers, session reuse, wait strategy, browser action script, screenshot/HAR capture, fallback budget, or live-browser gating.
- Artifact policy:
  - No per-run/per-target artifact capture matrix, raw response retention, request/response header capture, redaction rules, replay package requirements, compression, sampling, or artifact manifest linkage.
- Retention/legal metadata:
  - Policy has robots/rate shape but no legal basis, purpose, owner, jurisdiction, personal-data flag, PII classes, ToS review metadata, takedown contact, retention days, purge policy, audit trail, or compliance report requirement.
- Rate limits/robots:
  - Current rate limits are policy-shape only and not proven mandatory at runtime.
  - Robots mode is structural; no crawler user-agent, robots cache resolution, crawl-delay behavior, or fail-open/fail-closed semantics are in the manifest.
- Budgets:
  - Retry/backoff exists partially, but no target/run cost budgets, max bytes, max pages, max browser seconds, max failures, max retries per class in the schema, queue budget, or kill policy.
- Schedule/run metadata:
  - No run profile, campaign/job ID, schedule/cron/window, shard policy, resume policy, incremental/no-op fingerprint policy, dataset snapshot semantics, or SLA/priority.
- Validation lifecycle:
  - Schema validation, policy validation, run config preparation, injection, queue dispatch, retry planning, and launch are separate and not fail-closed as one canonical gate.
- Platform/tooling:
  - PowerShell scripts are current producers/consumers, but PowerShell is not installed in this Linux/CachyOS environment. Windows/PowerShell is legacy/deferred unless preserved for migration compatibility.

## Required Phase 2 canonical contract fields

Recommended canonical shape: keep top-level operational defaults and policies, but make `targets[]` canonical objects. String targets should be accepted only as legacy input and normalized before execution.

### Top-level fields

Required or strongly recommended top-level fields:

- `schema_version`: e.g. `tallow.target_manifest.v2`.
- `manifest_id`: stable ID for audit/replay.
- `name`, `description`, `owner`, `labels`/`tags`.
- `created_at`, `updated_at`, optional `revision`.
- `defaults`: request/extraction/fallback/artifact/budget defaults inherited by targets.
- `targets`: array of canonical target objects.
- `policy`: governed-run policy, expanded from today.
- `rate_limits`: may remain under `policy` or become `policy.rate_limits`; must be enforceable.
- `robots`: may remain under `policy.robots`; must include runtime resolution semantics.
- `artifacts`: global artifact policy.
- `retention`: global retention policy.
- `legal`: global legal/compliance metadata.
- `schedule`: schedule/run metadata for recurring/incremental jobs.
- `budgets`: global run budgets.
- `compat`: optional migration metadata for legacy manifests.

### Target object fields

Each canonical `targets[]` object should support:

- Identity:
  - `id` stable within manifest.
  - `url` absolute HTTP/HTTPS URL.
  - `group`, `dataset`, `tags`, `priority`.
- Request:
  - `method`: enum such as `GET`, `POST`, `PUT`, `PATCH`, `DELETE`, `HEAD`.
  - `query_params`.
  - `headers` with merge/remove behavior.
  - `auth_ref` or `auth` object with `secret_ref`, not inline secret values for production.
  - `body` or `payload` with `kind`/`encoding` (`json`, `form`, `text`, `bytes`, `template_ref`) and content/ref.
  - `content_type`, `accept`, `timeout_ms`, `connect_timeout_ms`, `max_response_bytes`, `redirect_policy`, `decompression_policy`.
  - `fingerprint_profile` / request profile.
- GraphQL:
  - `graphql.operation_name`.
  - `graphql.operation_type` (`query`, `mutation`, `subscription`).
  - `graphql.query` or `graphql.query_ref`.
  - `graphql.variables` or `graphql.variables_ref`.
  - `graphql.persisted_query_hash` when applicable.
  - `graphql.response_path`, pagination/cursor config, and batching policy.
- Extraction:
  - `extraction.strategy`: `json_path`, `graphql_json`, `html_selectors`, `structured_data`, `markdown`, `rss`, `custom`, etc.
  - `extraction.schema_ref` or inline schema ID.
  - `extraction.parser_ref`/version.
  - selectors/path maps, pagination, confidence threshold, null reasons, drift/healing policy, quarantine destination.
- Browser fallback:
  - `browser_fallback.mode`: `off`, `on_error`, `on_policy`, `always`, or similar.
  - allowed fallback reasons: JS required, challenge, auth flow, selector missing, unacceptable extraction confidence, explicit route class.
  - `browser_fallback.budget`: max sessions/seconds/pages/retries.
  - `browser_fallback.session_policy`: reuse/stickiness/cookie handoff.
  - `browser_fallback.wait`: selector/network-idle/timeout rules.
  - `browser_fallback.actions`: controlled click/type/scroll steps where needed.
  - `browser_fallback.artifacts`: screenshot, HAR, console log, DOM snapshot flags.
- Artifacts/replay:
  - capture raw request/response, redaction classes, compression, sampling, replay metadata, artifact retention class.
- Legal/retention:
  - target-specific legal basis/purpose overrides.
  - personal data flag/PII classes.
  - jurisdiction, ToS/robots review metadata.
  - retention days and purge policy.
- Rate limits/robots/budgets:
  - per-target overrides for concurrency, RPM/RPS, cooldown, retry budget, max attempts.
  - robots user agent and strict/advisory/off behavior.
  - cost/time/byte/browser budgets.
- Schedule/run metadata:
  - run window, cadence, priority, incremental fingerprint, no-op rules, stale-after, shard key.

## Backward compatibility and migration strategy

### Compatibility principles

- Do not break current `targets.example.json` or existing string-target manifests immediately.
- Treat legacy string target manifests as `v0/v1` input and canonicalize them to `v2` before execution.
- Ensure every script/runtime path consumes canonical target objects after normalization.
- Make validation layered:
  1. JSON Schema validation.
  2. Semantic manifest validation.
  3. Policy/legal validation.
  4. Runtime capability validation.
  5. Dry-run route/render plan validation.

### Proposed legacy coercion

For a legacy string target:

```json
"https://example.com/api"
```

Normalize to:

```json
{
  "id": "target_<stable_hash>",
  "url": "https://example.com/api",
  "method": "GET",
  "request": {
    "headers": { "$merge": "defaults.headers" }
  },
  "extraction": {
    "strategy": "legacy_auto"
  }
}
```

For current object targets:

```json
{ "url": "https://example.com/graphql", "method": "POST", "payload": { "query": "..." } }
```

Normalize to canonical fields:

- `url` remains `url`.
- `method` remains `method`.
- `payload` maps to `body` unless explicitly recognized as GraphQL, in which case migrate to `graphql.query`/`graphql.variables` and `body.kind=json`.
- Unknown object keys should be rejected or placed under `x_legacy` with warnings during an explicit migration command, not silently ignored.

### Migration phases

1. Add v2 schema and examples without deleting current schema.
2. Add a native Linux-friendly validator/migrator (`tallow manifest validate/migrate` or a Python/Rust script) that requires no PowerShell.
3. Update PowerShell scripts only as compatibility wrappers or keep them as legacy/deferred tooling.
4. Add a canonical normalization artifact, e.g. `target_manifest.normalized.json`, used by queue/run/launch.
5. Teach injection/runner to preserve and execute per-target method/body/headers, or stop using TL injection for non-GET targets and route through a canonical request runner.
6. Emit deprecation warnings for string targets and inline secrets, but allow them under a declared compatibility mode.
7. Eventually mark `configs/tallow/targets.schema.json` as alias/compat or replace it with v2 after all consumers are updated.

### Migration risks

- Silent downgrade is the main danger: accepting object targets but executing only `GET url` creates false confidence. Phase 2 must fail closed when a manifest uses fields the current runner cannot execute.
- Inline auth values must not be embedded in generated TL scripts for production manifests. Secret references and redaction must land with the schema, not later.
- Policy validation must become mandatory in the run path before production claims.
- Per-domain headers/retry/rate policy should not remain documentation-only.

## Proposed Phase 2 files to create/modify

Create:

- `configs/tallow/target-manifest.v2.schema.json` or `schemas/tallow/target-manifest.schema.json` as the canonical v2 schema.
- `configs/tallow/targets.v2.example.json` with:
  - one legacy-equivalent GET target,
  - one POST/JSON target,
  - one GraphQL target with operation/variables,
  - one HTML extraction target,
  - one browser fallback example.
- `configs/tallow/targets.legacy.example.json` if preserving the current shape separately.
- `docs/operations/target-manifest-contract.md` to supersede the scattered README/target-policy/manifest-injection descriptions.
- `schemas/tallow/manifest-validation-report.schema.json` for a unified validation report.
- `tests/fixtures/target-manifests/` with valid/invalid canonical and legacy manifests.
- Native validator/migrator, one of:
  - `scripts/validate_target_manifest.py` and `scripts/migrate_target_manifest.py`, or
  - Rust CLI subcommands: `tallow manifest validate`, `tallow manifest migrate`, `tallow manifest plan`.

Modify during implementation:

- `configs/tallow/targets.schema.json`: either upgrade in place to v2 after compatibility is ready, or mark as legacy and point to v2.
- `configs/tallow/targets.example.json`: update or split into legacy/v2 examples.
- `configs/tallow/README.md`: update field mapping and compatibility warnings.
- `docs/operations/target-policy.md`: expand from policy-only to policy section of canonical manifest, or link to the new contract doc.
- `docs/operations/manifest-injection.md`: document legacy-only limitations or replacement path.
- `docs/operations/queue-dispatcher.md` and `docs/operations/retry-budget.md`: require canonical validation and normalized manifest input.
- `scripts/policy_manifest_validate.ps1`: keep as legacy wrapper or align with v2 policy/legal fields.
- `scripts/prepare_tallow_run_config.ps1`: consume normalized canonical objects; fail on unsupported methods/bodies instead of preserving then dropping them.
- `scripts/inject_manifest_into_tl.ps1`: either support per-target requests or explicitly reject non-GET/body/GraphQL manifests before generation.
- `scripts/queue_dispatcher.ps1`: run validation/policy gates before sharding and shard normalized canonical manifests.
- `scripts/retry_budget_engine.ps1`: formalize retry-budget fields in schema and consume canonical budgets.
- `scripts/launch_tallow_parallel.ps1`: include canonical manifest validation/plan metadata in launch report.
- `docs/operations/quickstart.md`, `docs/operations/operator-checklist.md`, and `docs/tallow-scraper-full-task-list.md`: update after the contract lands.
- Rust/runtime files if Phase 2 implementation chooses native support:
  - a manifest model module such as `src/target_manifest.rs` or `crates/...` equivalent,
  - tests for manifest parsing/validation/planning,
  - runner integration for method/body/header/auth semantics.

## Validation commands actually run

### 1. Environment/tool availability and JSON syntax validation

Command:

```bash
set -o pipefail
cd /mnt/Personal/Nixe
printf 'pwd: '; pwd
printf 'pwsh: '; command -v pwsh || true
printf 'powershell: '; command -v powershell || true
python3 --version
python3 -m json.tool configs/tallow/targets.schema.json >/tmp/agent01_targets_schema.valid
python3 -m json.tool configs/tallow/targets.example.json >/tmp/agent01_targets_example.valid
wc -l /tmp/agent01_targets_schema.valid /tmp/agent01_targets_example.valid
```

Exact output:

```text
pwd: /mnt/Personal/Nixe
pwsh: powershell: Python 3.11.14
  425 /tmp/agent01_targets_schema.valid
  108 /tmp/agent01_targets_example.valid
  533 total
```

Notes:

- `pwsh` and `powershell` were not found on PATH; no PowerShell scripts were executed in this Linux/CachyOS environment.
- Both current manifest schema and example are syntactically valid JSON.

### 2. Schema shape summary

Command:

```bash
cd /mnt/Personal/Nixe && python3 -c 'import json, pathlib; s=json.load(open("configs/tallow/targets.schema.json")); props=s["properties"]; defs=s["$defs"]; print("top_level="+",".join(props.keys())); print("required="+",".join(s["required"])); print("targets_items="+json.dumps(props["targets"]["items"], sort_keys=True)); print("policy_required="+",".join(defs["policy"]["required"])); print("auth_modes="+",".join(defs["auth"]["properties"]["mode"]["enum"])); print("robots_modes="+",".join(defs["robotsPolicy"]["properties"]["mode"]["enum"])); print("rate_limit_fields="+",".join(defs["rateLimit"]["properties"].keys()))'
```

Exact output:

```text
top_level=targets,headers,auth,retry,per_domain,policy
required=targets
targets_items={"$ref": "#/$defs/url"}
policy_required=allowlist,denylist,robots,rate_limits
auth_modes=none,bearer,basic,api_key,custom_headers
robots_modes=strict,advisory,off
rate_limit_fields=requests_per_second,requests_per_minute,burst,concurrent,cooldown_ms
```

### 3. Example manifest summary

Command:

```bash
cd /mnt/Personal/Nixe && python3 -c 'import json, urllib.parse; m=json.load(open("configs/tallow/targets.example.json")); hosts=sorted({urllib.parse.urlparse(u).hostname for u in m["targets"]}); print("target_count="+str(len(m["targets"]))); print("target_entry_types="+",".join(sorted({type(x).__name__ for x in m["targets"]}))); print("hosts="+",".join(hosts)); print("header_count="+str(len(m.get("headers",{})))); print("retry_wave_concurrency="+json.dumps(m.get("retry",{}).get("wave_concurrency"))); print("per_domain_keys="+",".join(m.get("per_domain",{}).keys())); print("policy_robots_mode="+m["policy"]["robots"]["mode"])'
```

Exact output:

```text
target_count=5
target_entry_types=str
hosts=api.apollo.io,app.apollo.io,www.apollo.io
header_count=3
retry_wave_concurrency=[200, 80, 30]
per_domain_keys=app.apollo.io,api.apollo.io
policy_robots_mode=advisory
```

## Recommended validation commands for Phase 2 implementation

Run after v2 schema/validator implementation:

```bash
cd /mnt/Personal/Nixe
python3 -m json.tool configs/tallow/target-manifest.v2.schema.json >/tmp/target-manifest.v2.schema.valid
python3 -m json.tool configs/tallow/targets.v2.example.json >/tmp/targets.v2.example.valid
```

If using a Python validator:

```bash
cd /mnt/Personal/Nixe
python3 scripts/validate_target_manifest.py --schema configs/tallow/target-manifest.v2.schema.json --manifest configs/tallow/targets.v2.example.json
python3 scripts/migrate_target_manifest.py --input configs/tallow/targets.example.json --output /tmp/targets.normalized.json --check
python3 scripts/validate_target_manifest.py --manifest /tmp/targets.normalized.json --strict
```

If using native Rust CLI:

```bash
cd /mnt/Personal/Nixe
cargo test --locked target_manifest
cargo run --locked --bin tallow -- manifest validate configs/tallow/targets.v2.example.json
cargo run --locked --bin tallow -- manifest migrate configs/tallow/targets.example.json --output /tmp/targets.normalized.json
cargo run --locked --bin tallow -- manifest plan /tmp/targets.normalized.json --dry-run
```

Compatibility/fail-closed tests should include:

- Legacy string manifest validates in compatibility mode and normalizes to object targets.
- Object target with `method=POST` and `body` is accepted by schema and represented in the dry-run plan.
- Object target with `method=POST` fails closed if routed through the legacy `http.batch(urls, concurrency, headers)` injector.
- Inline secrets produce warnings or errors depending on production mode.
- `policy` missing fails in governed/production mode.
- `robots.mode=advisory` warns; `strict` requires runtime robots resolution plan.
- Per-domain rate limits are present and tied to runtime scheduler plan.
- Artifact/redaction/retention policy is present for production mode.

## Blockers and risks

Primary blockers:

- BLK-008 remains open: current schema is too narrow for the desired architecture.
- Schema/PowerShell drift is active: object targets are accepted by scripts but invalid per schema.
- Runtime semantic drop is active: method/payload can be normalized into configs but are not executed by the current injection + `http.batch` template path.
- PowerShell tooling is not available in the active Linux/CachyOS environment; Phase 2 should not depend solely on `.ps1` validators for active-platform gates.
- Policy validation is standalone and not mandatory in queue/prepare/inject/launch by default.
- Inline secret fields in the current `auth` schema are unsafe for production and can be rendered into generated TL.
- Current robots/rate-limit fields are structural and not proven as mandatory runtime enforcement in this path.

Secondary risks:

- Updating `targets.schema.json` in place could break current demos unless compatibility mode is explicit.
- Leaving both v1 and v2 schemas without a canonical selector will deepen drift.
- Extraction/browser/artifact/legal fields overlap with other Phase 2 contracts; ownership boundaries must be explicit to avoid incompatible schemas.
- Docs already mix implemented, transitional, and aspirational claims; Phase 2 docs should label legacy vs canonical paths clearly.

## Confidence

High confidence in the core findings because they are directly grounded in current schema, examples, scripts, and operations docs. Medium confidence in the proposed exact file names because Phase 2 may choose a Rust-native vs script-native implementation path, but the canonical fields and migration requirements are stable regardless of implementation language.
