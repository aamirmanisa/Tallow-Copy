# Phase 2 Contract Recon: Error Taxonomy, Retry Budget, and Observability Contract

Agent: 04  
Mode: report-only reconnaissance  
Date: 2026-06-12  
Workspace: `/mnt/Personal/Nixe`

## Scope and sources inspected

Required sources inspected:

- `AGENTS.md`
- `.hermes/project-memory.md`
- `docs/mega/tallow-1000x-blocker-register.md`
- `schemas/tallow/full-run.schema.json`
- `docs/operations/retry-budget.md`
- `docs/operations/troubleshooting.md`
- `docs/operations/quickstart.md`
- `docs/qa/row-validation.md`
- `scripts/retry_budget_engine.ps1`
- `scripts/extract_run_metrics.ps1`
- `src/browser/observability.rs`
- `src/browser/retry.rs`
- `src/browser/error.rs`
- `src/browser/dlq.rs`
- `src/browser/retry_intelligence.rs`
- `src/browser/config/retry_conf.rs`
- `docs/MEGA_SCRAPER_ENGINE_RESEARCH.md`

Additional relevant contract surfaces inspected:

- `docs/operations/failure-replay.md`
- `scripts/replay_failed_requests.ps1`
- `scripts/validate_rows_strict.ps1`
- `docs/benchmarks/benchmark-protocol.md`
- `docs/browser-specs.md`

## Executive findings

Phase 2 should treat the current error taxonomy as fragmented, not canonical. There are at least six active category systems:

1. Row/full-run `error_kind`: `none|transport|server|rate_limited|auth|other`.
2. Retry-budget error classes: `transport|timeout|rate_limited|server|auth|other`.
3. Benchmark `error_class`: `none|timeout|http_4xx|http_5xx|validation|other`.
4. Browser retry classifier over `BrowserError`/`NavigationError` variants.
5. DLQ `FailureCategory`: `NetworkError|Timeout|RateLimited|Blocked|CaptchaChallenge|SelectorBreak|ValidationFail|ServerError|Unknown`.
6. Retry intelligence `SmartFailureType`: fine-grained PascalCase categories for rate limits, challenges, TLS/H2/DNS, proxies, auth, content changes, server errors, timeouts, and unknown.

The biggest contract gap is not the absence of classification code; it is the absence of one canonical cross-layer enum with explicit `retryable`, `replayable`, and `policy_escalation` semantics. Rows, retry plans, replay reports, metrics, DLQ, and observability currently preserve or count different names.

## Current categories and where they appear

### Row/full-run `error_kind`

Canonical today only for strict row/full JSON artifacts:

- `schemas/tallow/full-run.schema.json` constrains row `error_kind` to:
  - `none`
  - `transport`
  - `server`
  - `rate_limited`
  - `auth`
  - `other`
- `docs/qa/row-validation.md` documents the same enum.
- `scripts/validate_rows_strict.ps1` enforces the same enum in `$AllowedErrorKinds`.
- `docs/operations/quickstart.md` failure inspection searches CSV rows ending in `transport|server|rate_limited|auth|other`, omitting `none` because it is a failure-only grep.
- `docs/architecture/full-json-schema.md`, `docs/architecture/ndjson-export.md`, `docs/qa/output-schema-validation.md`, and `docs/qa/csv-ordering.md` also refer to this row contract.

### Retry-budget classes

`docs/operations/retry-budget.md` and `scripts/retry_budget_engine.ps1` use:

- `transport`
- `timeout`
- `rate_limited`
- `server`
- `auth`
- `other`

Mapping in docs and script:

- `retry_on_transport_errors=true` -> `transport` retryable.
- `408` -> `timeout` retryable.
- `429` -> `rate_limited` retryable.
- `5xx` -> `server` retryable.
- `401/403` -> `auth` only if explicitly listed in `retry_on_status`.
- Any other listed status -> `other`.

The plan output is `tallow.retry.plan.v1` with `domains[].error_class.retryable` and `domains[].error_class.budget_per_request` maps.

### Failure replay categories

`docs/operations/failure-replay.md` defines `tallow.failure_replay.v1` report concepts using original/replay `error_kind` and `retryable` fields.

`src` not involved; script classifier in `scripts/replay_failed_requests.ps1` maps status to current row enum:

- `0` -> `transport`, retryable
- `429` -> `rate_limited`, retryable
- `401/403` -> `auth`, not retryable
- `>=500` -> `server`, retryable
- `2xx` -> `none`, not retryable
- all other statuses -> `other`, not retryable

Replay selects only artifact rows where `retryable` is truthy.

### Runtime/browser retry categories

`src/browser/error.rs` has typed runtime errors:

- `BrowserError`: includes `ConnectionFailed`, `NavigationFailed`, `Timeout`, `ElementNotFound`, `ContextClosed`, `ProcessCrashed`, `CdpError`, `DownloadFailed`, `RobotsTxtDisallowed`, `RateLimitExceeded`, `JsonError`, storage/session/auth/captcha/action/checksum variants, and more.
- `NavigationError`: includes `DnsFailure`, `SslError`, `Timeout`, `HttpError(u16)`, `ConnectionRefused`, and `ChromeNetError`.
- `map_chrome_net_error()` maps Chrome net strings into DNS, SSL/TLS, timeout, connection refused, or generic Chrome net error.

`src/browser/retry.rs` exposes `is_retryable(&BrowserError)`:

- Retryable: `ConnectionFailed`, `Timeout`, `ProcessCrashed`, `NavigationFailed(Timeout)`, `PoolError`, `PoolExhausted`.
- Non-retryable: `CdpError`, `ElementNotFound`, `ContextClosed`, `RobotsTxtDisallowed`, `RateLimitExceeded`, `DownloadFailed`, `JsonError`, `FileNotFound`, `ShadowRootNotFound`, `IframeAccessDenied`, `InterceptError`, `FetchDomainError`, `SessionError`, `StorageError`, `EncryptionError`, `AuthError`, CAPTCHA variants, `ActionFailed`, `ChecksumMismatch`, and navigation DNS/SSL/connection-refused.

`src/browser/config/retry_conf.rs` defines `retry.toml` shape and default `max_retries=3`, exponential `100ms * 2`, cap `5000ms`, robots respect by default, and default rate limit `2.0 rps`.

### Observability categories

`src/browser/observability.rs` is not wired to the row enum. It records:

- status-level counters:
  - `403` or `429` -> `blocked_requests`
  - `>=500` -> `server_errors`
- string `error_type` special cases:
  - `timeout` -> `timeout_count`
  - `captcha` -> `captcha_encounters`
  - `parse` -> `parse_failures`
- Prometheus exports only request totals, successes, latency p95, and health score; no `error_kind`/`error_class` label is exported.
- JSON export includes `blocked_requests`, `captcha_encounters`, `server_errors`, `timeout_count`, and `parse_failures`, but not canonical taxonomy counts.

### DLQ categories

`src/browser/dlq.rs` has nine PascalCase `FailureCategory` values:

- `NetworkError`
- `Timeout`
- `RateLimited`
- `Blocked`
- `CaptchaChallenge`
- `SelectorBreak`
- `ValidationFail`
- `ServerError`
- `Unknown`

`DeadLetterQueue::classify_error()` uses status/body/error-string heuristics:

- `429` -> `RateLimited`
- `403` + captcha/human verification text -> `CaptchaChallenge`
- plain `403` -> `Blocked`
- `5xx` -> `ServerError`
- text containing timeout -> `Timeout`
- text containing connection/dns/refused -> `NetworkError`
- text containing empty extraction/no fields/selector -> `SelectorBreak`
- text containing validation -> `ValidationFail`
- otherwise `Unknown`

### Retry intelligence categories

`src/browser/retry_intelligence.rs` has `SmartFailureType`, a richer taxonomy:

- Rate limiting: `RateLimitSoft`, `RateLimitHard`, `RateLimitGlobal`
- Anti-bot challenge: `ChallengeCloudflare`, `ChallengeAkamai`, `ChallengePerimeterX`, `ChallengeDataDome`, `ChallengeKasada`, `ChallengeGeneric`
- Technical: `TlsHandshakeFail`, `H2Mismatch`, `DnsFailure`, `ConnectionReset`
- Content/access: `ContentChanged`, `GeoBlocked`, `AuthRequired`
- Proxy: `ProxyDead`, `ProxyBanned`, `ProxySlowLeak`
- Server/network: `ServerError`, `Timeout`, `NetworkError`, `Unknown`

It has its own `is_retryable()` semantics, e.g. DNS and auth/content changes are non-retryable, rate limits/challenges/TLS/H2/proxy/server/timeout/network/unknown are retryable. It also separately recommends browser escalation and proxy changes.

### Benchmark taxonomy

`docs/benchmarks/benchmark-protocol.md` defines official benchmark JSONL row field:

- `error_class`: `none|timeout|http_4xx|http_5xx|validation|other`

Benchmark retry policy says retryable errors are network timeout, `429`, and `5xx`; non-retryable are `401`, `403`, validation-failed payloads, and malformed config.

### Research doc claims

`docs/MEGA_SCRAPER_ENGINE_RESEARCH.md` is useful but must be treated as aspirational/mixed-status per BLK-019. Relevant claims:

- Summary table claims scheduling/queue has “DLQ with 9 failure categories, retry with backoff”. This matches `src/browser/dlq.rs` for the nine DLQ categories, but it does not establish a cross-artifact taxonomy.
- Section 7.6 repeats DLQ categories exactly as in code.
- Section 7.7 claims observability has per-target SLIs, heatmap data, and Prometheus export. Code supports that, but not canonical error taxonomy labels.
- The document has broad implementation/completion claims elsewhere; for Phase 2, use it as evidence of intended direction, not as the canonical contract.

## Mismatches and contract gaps

### 1. Row enum lacks categories used elsewhere

Current row/full-run enum lacks:

- `dns`
- `tls`
- `timeout`
- `http_4xx` or specific 4xx subcategories
- `http_5xx` name; current `server` is equivalent but inconsistent with benchmark docs
- `rate_limit`; current name is `rate_limited`
- `robots_policy`
- `browser`
- `extraction`
- `validation`
- `storage`
- `internal`
- `unknown`

Result: runtime can know DNS/TLS/robots/storage, but artifact rows must collapse many failures into `transport`, `other`, or `server`.

### 2. Retry budget has `timeout`, rows do not

Retry-budget docs and script plan for a `timeout` class, but rows and strict validation do not allow `timeout`. A timeout can be budgeted separately before execution, but cannot be faithfully recorded in `*_full.json` without becoming `transport` or `other`.

### 3. `server` vs `http_5xx` naming drift

Rows/replay/retry budget use `server`. Benchmark protocol uses `http_5xx`. DLQ uses `ServerError`. Retry intelligence uses `ServerError`. Phase 2 needs one canonical name and compatibility aliases.

### 4. `rate_limited` vs `rate_limit` vs `RateLimited` drift

Rows/replay use `rate_limited`; retry budget uses `rate_limited`; DLQ uses `RateLimited`; retry intelligence splits soft/hard/global rate limits; browser code has `RateLimitExceeded` but marks it non-retryable in `retry.rs` while benchmark docs treat `429` as retryable. The difference is explainable (local limiter vs remote `429`), but the contract currently does not distinguish these cases.

### 5. Browser retry code conflicts with browser docs

`docs/browser-specs.md` says `is_retryable()` retryable includes `429/500/502/503/504`, but `src/browser/retry.rs` operates on `BrowserError`, marks `RateLimitExceeded` non-retryable, and has no status-code branch for `HttpError(429)` or `HttpError(5xx)` under `NavigationFailed`. If `NavigationError::HttpError` is used, it is currently non-retryable because only `NavigationError::Timeout` matches.

### 6. Observability does not expose canonical error labels

`src/browser/observability.rs` keeps separate counters (`blocked_requests`, `server_errors`, `timeout_count`, `parse_failures`, `captcha_encounters`) and accepts freeform `error_type`. Prometheus output lacks `error_kind`/`error_class` label counters. Dashboards cannot reconcile row/replay/retry-budget categories without a separate mapping.

### 7. DLQ and retry intelligence are richer but isolated

DLQ and retry intelligence can classify anti-bot, proxy, DNS/TLS/H2, selector/content, validation, and auth cases. That richness is not flowed back to rows, full-run manifests, retry budgets, or run metrics.

### 8. `extract_run_metrics.ps1` preserves arbitrary error names

`extract_run_metrics.ps1` counts whatever appears in CSV `error_kind`, defaulting blank to `unknown`, but it does not normalize or validate against any taxonomy. This is flexible but means metric output may not match schema/row validation.

### 9. Replay contract depends only on `retryable`

Failure replay filters by row `retryable=1`; it does not consult retry budget plans, canonical taxonomy flags, robots/policy constraints, or per-domain budgets. This is useful operationally but not yet a Phase 2 replay contract.

### 10. Policy/robots and compliance failures are not first-class rows

`BrowserError::RobotsTxtDisallowed` and robots config exist, but rows cannot record `robots_policy`. Blocked policy decisions are likely collapsed into `auth`, `other`, or never emitted as rows.

## Proposed Phase 2 canonical taxonomy

Recommendation: create a single canonical enum, use snake_case everywhere, and keep legacy aliases for ingestion only. Keep `none` for successful/no-error rows even though the task list focuses on failure categories.

### Canonical fields

Every attempt/terminal row should eventually carry:

- `error_kind`: canonical primary enum.
- `error_subkind`: optional, finer detail such as `dns_name_not_resolved`, `tls_cert_invalid`, `http_404`, `cloudflare_challenge`, `selector_not_found`, `sqlite_busy`.
- `status`: HTTP status or `0` for no HTTP response.
- `retryable`: whether automated retry is allowed now under policy and budget.
- `replayable`: whether operator/tooling may replay later from artifacts, subject to policy approval.
- `retry_after_ms`: optional for remote 429 or Retry-After.
- `retry_budget_class`: class used by budget engine, usually same as `error_kind` but may group subkinds.
- `policy_action`: optional `allow|defer|block|requires_operator`.
- `classification_source`: e.g. `http_status`, `browser_error`, `dlq`, `retry_intelligence`, `validator`, `operator`.

### Canonical primary enum and default flags

Proposed primary enum:

- `none`
  - Meaning: success/no failure.
  - Retryable: `false`.
  - Replayable: `false` by default.

- `transport`
  - Meaning: no HTTP response due to generic network/socket/connection failure not better classified as DNS/TLS/timeout.
  - Retryable: `true` by default.
  - Replayable: `true`.
  - Legacy aliases: DLQ `NetworkError`, current row `transport`, retry intelligence `NetworkError`/`ConnectionReset`.

- `dns`
  - Meaning: DNS resolution failed, NXDOMAIN, resolver timeout where distinguishable.
  - Retryable: `false` by default for permanent name failures; `true` only for resolver timeout/temporary failure subkind.
  - Replayable: `true` for diagnostic/manual replay.
  - Legacy aliases: `NavigationError::DnsFailure`, retry intelligence `DnsFailure`.

- `tls`
  - Meaning: TLS handshake, certificate, protocol, or fingerprint rejection.
  - Retryable: `false` for cert errors; `true` for fingerprint/proxy-strategy subkinds if policy allows alternate client/proxy.
  - Replayable: `true`.
  - Legacy aliases: `NavigationError::SslError`, retry intelligence `TlsHandshakeFail`, `H2Mismatch` may be subkind `http2_fingerprint_mismatch` under `tls` or `transport`.

- `timeout`
  - Meaning: connect/read/navigation/request deadline exceeded.
  - Retryable: `true`.
  - Replayable: `true`.
  - Legacy aliases: DLQ `Timeout`, retry intelligence `Timeout`, current retry-budget `timeout`.

- `http_4xx`
  - Meaning: client-status failure not better classified as `auth`, `rate_limit`, `robots_policy`, or policy/challenge subkind.
  - Retryable: `false` by default.
  - Replayable: `true` for diagnostics; automated replay should respect policy/budget.
  - Required subkinds: `http_400`, `http_404`, `http_410`, `http_422`, `http_451`, `http_403_blocked`, `http_407_proxy_auth`.
  - Legacy aliases: current row `other` for non-401/403/429 4xx, benchmark `http_4xx`, DLQ `Blocked` when not auth/challenge.

- `http_5xx`
  - Meaning: server 5xx failure. This is needed even though not named in the delegated prompt because current `server` and benchmark `http_5xx` need a canonical home.
  - Retryable: `true` for 500/502/503/504 by default; budgeted.
  - Replayable: `true`.
  - Legacy aliases: current `server`, DLQ `ServerError`, retry intelligence `ServerError`, benchmark `http_5xx`.

- `auth`
  - Meaning: missing/expired credentials, login wall, 401/403 auth-required, session/cookie invalid.
  - Retryable: `false` until credentials/session are refreshed; can become `true` for an explicit auth-refresh replay workflow.
  - Replayable: `requires_operator` unless replay can prove saved credentials are valid and policy allows.
  - Legacy aliases: current `auth`, `BrowserError::AuthError`, retry intelligence `AuthRequired`.

- `rate_limit`
  - Meaning: remote 429, Retry-After, target throttle, local policy rate cap if represented as failed/deferred attempt.
  - Retryable: `true` with delay and budget; for local limiter, better `policy_action=defer` than failed attempt.
  - Replayable: `true` after delay.
  - Legacy aliases: current `rate_limited`, DLQ `RateLimited`, retry intelligence `RateLimitSoft|RateLimitHard|RateLimitGlobal`, `BrowserError::RateLimitExceeded`.

- `robots_policy`
  - Meaning: robots.txt, crawl-delay, manifest legal/policy block, retention/purpose gate.
  - Retryable: `false` unless policy changes.
  - Replayable: `false` by automation; requires explicit operator/policy override if ever allowed.
  - Legacy aliases: `BrowserError::RobotsTxtDisallowed`; some current `other`/policy omissions.

- `browser`
  - Meaning: browser/CDP/process/session/context/interception failures not caused by target HTTP status.
  - Retryable: `true` for process crash, pool exhaustion, transient CDP transport; `false` for element not found/context closed unless subkind says transient.
  - Replayable: `true` if artifacts include enough browser/session context; otherwise `requires_operator`.
  - Legacy aliases: `BrowserError::ProcessCrashed`, `CdpError`, `ContextClosed`, `PoolError`, `PoolExhausted`, `FetchDomainError`, `InterceptError`, `CaptchaError` depending subkind.

- `extraction`
  - Meaning: parser/selector/schema extraction failed after fetch succeeded.
  - Retryable: `false` as raw retry; `true` only after schema regeneration/healing.
  - Replayable: `true` locally from saved body/snapshot; network replay not required if artifacts are complete.
  - Legacy aliases: DLQ `SelectorBreak`, retry intelligence `ContentChanged`, observability `parse`.

- `validation`
  - Meaning: row/schema/data-quality validation failure, malformed payload, contract mismatch.
  - Retryable: `false` as network retry; `true` after code/schema fix only.
  - Replayable: `true` locally from artifact if body is saved.
  - Legacy aliases: DLQ `ValidationFail`, benchmark `validation`, row-validation quarantine errors.

- `storage`
  - Meaning: artifact write, DB/storage, filesystem, session storage, encryption/checksum persistence failure.
  - Retryable: `true` for transient IO/lock/quota race after backoff; `false` for checksum mismatch unless re-download is allowed.
  - Replayable: `true` if original request metadata/body still exists.
  - Legacy aliases: `BrowserError::StorageError`, `FileNotFound`, `ChecksumMismatch`, `EncryptionError` where applicable.

- `internal`
  - Meaning: Tallow runtime/compiler/script/config/malformed manifest/internal invariant failure.
  - Retryable: `false` by default; `true` only for explicitly marked transient worker/pool cases.
  - Replayable: `requires_fix`; replay after code/config correction.
  - Legacy aliases: runtime undefined function/capability mismatch from troubleshooting, malformed configuration benchmark failures, some `ActionFailed`/`JsonError` cases.

- `unknown`
  - Meaning: classifier could not categorize.
  - Retryable: `false` for safety in production; optionally `true` in exploratory/manual mode with low budget.
  - Replayable: `requires_operator`.
  - Legacy aliases: current `other` when unclassified, DLQ `Unknown`, retry intelligence `Unknown`.

### Compatibility aliases

During migration, support ingest aliases but write canonical names:

- `server` -> `http_5xx`
- `rate_limited` -> `rate_limit`
- `other` -> `unknown` unless HTTP status proves `http_4xx` or another class
- `NetworkError` -> `transport`
- `RateLimited` -> `rate_limit`
- `Blocked` -> `http_4xx` with subkind `blocked`
- `CaptchaChallenge` -> `browser` or `http_4xx` with subkind `captcha_challenge` depending whether challenge was browser/runtime or HTTP response
- `SelectorBreak` -> `extraction`
- `ValidationFail` -> `validation`
- `ServerError` -> `http_5xx`
- `SmartFailureType::DnsFailure` -> `dns`
- `SmartFailureType::TlsHandshakeFail` -> `tls`
- `SmartFailureType::H2Mismatch` -> `tls` or `transport` with subkind `http2_fingerprint_mismatch`
- `SmartFailureType::AuthRequired` -> `auth`
- `SmartFailureType::ProxyDead|ProxyBanned|ProxySlowLeak` -> `transport` with proxy subkind, or `http_4xx` for proxy auth/status cases

## How taxonomy should flow through the system

### Rows and full-run artifacts

- Extend `schemas/tallow/full-run.schema.json` row contract to canonical `error_kind` and optional `error_subkind`, `retry_after_ms`, `replayable`, `classification_source`, `retry_budget_class`, and maybe `policy_action`.
- Maintain backward compatibility by accepting legacy enum values for one schema version if needed, but writers should emit canonical names.
- Success rows should use `error_kind=none`, `retryable=false`, `replayable=false`.
- `status=0` should no longer imply only `transport`; classify into `dns`, `tls`, `timeout`, `browser`, `storage`, or `internal` when known.

### CSV/NDJSON/report rows

- Align CSV ordering docs and NDJSON export docs to the same fields.
- If CSV width must stay stable, keep `error_kind` and add optional sidecar full JSON details; otherwise add `error_subkind` and `replayable` columns in a schema-versioned CSV contract.
- `extract_run_metrics.ps1` should normalize legacy names and output both canonical counts and legacy raw counts during migration.

### Retry budgets

- Change retry budget plan from hard-coded six classes to canonical budget classes.
- Default budgets should be per domain and per `error_kind`, with subkind overrides for `dns.temporary_failure`, `rate_limit.soft`, etc.
- Retry budget policy should define default `retryable` separately from actual remaining budget:
  - `retryable_by_class`: static policy default.
  - `budget_remaining`: runtime/decrementing state.
  - `next_allowed_at`: for rate limit/Retry-After.
- Keep aliases for `server` and `rate_limited` in input manifests but emit `http_5xx` and `rate_limit` in `tallow.retry.plan.v2`.

### Replay

- Replay candidate selection should use `replayable` plus policy approval, not only `retryable`.
- Network replay and local artifact replay should be separate:
  - `replay_mode=network` for transport/timeout/http/rate_limit/auth-after-refresh.
  - `replay_mode=local_artifact` for extraction/validation if body/snapshot is available.
- `robots_policy` should not be automatically replayed.
- Replay reports should carry canonical `original_error_kind`, `original_error_subkind`, `replay_error_kind`, `replay_error_subkind`, and `classification_source`.

### Artifact manifests

- Artifact manifests should include taxonomy schema version and classifier version:
  - `error_taxonomy_version: tallow.error_taxonomy.v1`
  - `classifier_version`
  - `retry_plan_ref`
  - `row_schema_ref`
  - `legacy_error_aliases_applied` counts
- Manifest summary should include `error_counts_by_kind`, `error_counts_by_subkind`, `retryable_counts_by_kind`, and `replayable_counts_by_kind`.

### Observability

- `RequestResult` should carry canonical `error_kind`, optional `error_subkind`, `retryable`, and `replayable`, not a freeform `error_type` only.
- Prometheus should expose bounded-label counters, e.g.:
  - `tallow_requests_total{target,error_kind,status_class}`
  - `tallow_request_failures_total{target,error_kind,retryable}`
  - `tallow_retries_total{target,error_kind,outcome}`
  - `tallow_retry_budget_remaining{domain,error_kind}`
  - `tallow_replay_candidates_total{error_kind}`
- Avoid high-cardinality labels such as URL, full subkind if unbounded, raw error message, or selector.
- JSON export should include canonical `error_counts_by_kind`, not only ad hoc counters.

### DLQ and retry intelligence

- DLQ should store both canonical and legacy/rich classification:
  - `error_kind`
  - `error_subkind`
  - `legacy_failure_category`
  - `smart_failure_type`
- Retry intelligence should classify into `SmartFailureType` but expose a canonical projection used by rows/retry budgets/metrics.
- Anti-bot/challenge details should usually be subkinds under `browser`, `http_4xx`, or `auth`, with separate escalation hints (`needs_browser`, `needs_proxy_change`, `use_cookie_farm`) rather than primary enum explosion.

## Proposed files to create/modify in Phase 2

No source/docs modifications were made by this report except this assigned report file. Proposed future changes:

### New files

- `schemas/tallow/error-taxonomy.schema.json`
  - Canonical enum, subkind pattern, flags, alias map, schema version.
- `docs/operations/error-taxonomy.md`
  - Human-readable contract and migration notes.
- `src/browser/error_taxonomy.rs` or `src/error_taxonomy.rs`
  - Rust enum + mapping from `BrowserError`, HTTP status, DLQ, retry intelligence.
- `scripts/error_taxonomy.ps1` or shared JSON-driven normalizer
  - PowerShell mapping for retry/replay/metrics scripts.
- `tests/error_taxonomy_contract.rs`
  - Rust contract tests for mappings.
- `schemas/tallow/retry-plan.schema.json`
  - Formalize `tallow.retry.plan.v2`.

### Modify existing files

- `schemas/tallow/full-run.schema.json`
  - Update row enum/fields and schema version.
- `scripts/validate_rows_strict.ps1`
  - Enforce canonical enum, accept legacy aliases under migration mode.
- `scripts/retry_budget_engine.ps1`
  - Switch classes to canonical names; emit `tallow.retry.plan.v2`; maintain alias input.
- `scripts/replay_failed_requests.ps1`
  - Use `replayable` and policy gates; normalize errors; output subkinds.
- `scripts/extract_run_metrics.ps1`
  - Normalize and summarize canonical error counts; report legacy raw counts.
- `src/browser/retry.rs`
  - Base retryability on canonical taxonomy and status mappings; clarify local rate limiter vs remote 429.
- `src/browser/error.rs`
  - Add taxonomy projection helpers or delegate to new module.
- `src/browser/observability.rs`
  - Record/export bounded canonical error counters.
- `src/browser/dlq.rs`
  - Add canonical fields while preserving existing `FailureCategory`.
- `src/browser/retry_intelligence.rs`
  - Add canonical projection and avoid becoming the artifact enum.
- `docs/operations/retry-budget.md`
  - Update taxonomy, retry flags, and plan shape.
- `docs/operations/troubleshooting.md`
  - Map common symptoms to canonical error kinds/subkinds.
- `docs/operations/quickstart.md`
  - Update failure inspection grep and stale Windows-only root note for Linux/CachyOS target.
- `docs/qa/row-validation.md`
  - Update row validation contract.
- `docs/benchmarks/benchmark-protocol.md`
  - Align `error_class` with canonical enum or document benchmark projection.
- `docs/browser-specs.md`
  - Fix retryability claim drift around 429/5xx vs current code.

## Validation commands run

### Command 1: schema parse and current enum extraction, plus attempted PowerShell dry run

Command:

```bash
set -e
pwd
python3 - <<'PY'
import json
from pathlib import Path
p = Path('schemas/tallow/full-run.schema.json')
doc = json.loads(p.read_text())
print('schema_ok', p)
print('error_kind_enum', '|'.join(doc['$defs']['row']['properties']['error_kind']['enum']))
PY
command -v pwsh || true
pwsh -NoProfile -ExecutionPolicy Bypass -File scripts/retry_budget_engine.ps1 -ConfigPath configs/tallow/targets.example.json -DryRun
```

Exact output:

```text
/mnt/Personal/Nixe
schema_ok schemas/tallow/full-run.schema.json
error_kind_enum none|transport|server|rate_limited|auth|other
/usr/bin/bash: line 14: pwsh: command not found
```

Exit code: `127` because `pwsh` is not installed on this Linux/CachyOS environment. The JSON schema parse and enum extraction completed before the missing-`pwsh` failure.

### Command 2: category term presence across key files

Command:

```bash
python3 - <<'PY'
from pathlib import Path
files = [
    'docs/operations/retry-budget.md',
    'docs/operations/quickstart.md',
    'docs/qa/row-validation.md',
    'scripts/retry_budget_engine.ps1',
    'scripts/validate_rows_strict.ps1',
    'scripts/extract_run_metrics.ps1',
    'src/browser/retry.rs',
    'src/browser/observability.rs',
    'src/browser/dlq.rs',
    'src/browser/retry_intelligence.rs',
]
terms = ['none','transport','timeout','server','rate_limited','auth','other','NetworkError','Timeout','RateLimited','Blocked','CaptchaChallenge','SelectorBreak','ValidationFail','ServerError','Unknown','SmartFailureType']
for f in files:
    text = Path(f).read_text(errors='ignore')
    hits = [t for t in terms if t in text]
    print(f + ': ' + ', '.join(hits))
PY
```

Exact output:

```text
docs/operations/retry-budget.md: transport, timeout, server, rate_limited, auth, other
docs/operations/quickstart.md: transport, server, rate_limited, auth, other
docs/qa/row-validation.md: none, transport, server, rate_limited, auth, other
scripts/retry_budget_engine.ps1: transport, timeout, server, rate_limited, auth, other
scripts/validate_rows_strict.ps1: none, transport, server, rate_limited, auth, other
scripts/extract_run_metrics.ps1: 
src/browser/retry.rs: Timeout
src/browser/observability.rs: timeout, server
src/browser/dlq.rs: timeout, NetworkError, Timeout, RateLimited, Blocked, CaptchaChallenge, SelectorBreak, ValidationFail, ServerError, Unknown
src/browser/retry_intelligence.rs: none, timeout, server, auth, other, NetworkError, Timeout, Blocked, ServerError, Unknown, SmartFailureType
```

Exit code: `0`.

## Validation commands recommended for Phase 2 implementation

Do not treat these as run in this reconnaissance unless separately executed by a future agent.

```bash
python3 -m json.tool schemas/tallow/full-run.schema.json >/tmp/full-run.schema.pretty.json
python3 -m json.tool schemas/tallow/error-taxonomy.schema.json >/tmp/error-taxonomy.schema.pretty.json
```

```bash
cargo test --locked error_taxonomy -- --nocapture
cargo test --locked browser::retry -- --nocapture
cargo test --locked browser::observability -- --nocapture
```

If PowerShell is available:

```bash
pwsh -NoProfile -ExecutionPolicy Bypass -File scripts/retry_budget_engine.ps1 -ConfigPath configs/tallow/targets.example.json -DryRun
pwsh -NoProfile -ExecutionPolicy Bypass -File scripts/validate_rows_strict.ps1 -InputPath <sample_full_json> -FailOnInvalid
pwsh -NoProfile -ExecutionPolicy Bypass -File scripts/replay_failed_requests.ps1 -InputPath <sample_launch_or_run> -DryRun
pwsh -NoProfile -ExecutionPolicy Bypass -File scripts/extract_run_metrics.ps1 -LaunchPath <sample_launch>
```

## Blockers and risks

- `pwsh` is missing in the active Linux environment, so PowerShell dry-run validation could not be completed here.
- No canonical taxonomy schema exists yet; each layer currently invents or preserves its own category names.
- Updating row enum is a breaking schema change unless migration aliases/versioning are handled deliberately.
- Metrics label design must avoid high-cardinality `error_subkind`/URL/raw-message labels.
- Retryability is context-sensitive. A static enum alone is not enough; Phase 2 needs policy + budget + current state. Example: `auth` is non-retryable until token refresh; `rate_limit` is retryable only after `Retry-After`/budget; `robots_policy` is not automatically replayable.
- Browser code and browser docs disagree on 429/5xx retryability because runtime errors are typed differently than HTTP status rows.
- `docs/MEGA_SCRAPER_ENGINE_RESEARCH.md` contains useful claims but is not reliable as a production contract without code/schema verification.

## Confidence

Confidence: high for identifying current drift and required contract shape; medium for exact future file boundaries because Phase 2 ownership may split taxonomy, artifact, replay, and observability work across multiple agents.

The report is based on direct inspection of required docs, scripts, schemas, and Rust source plus two validation commands. No shared source/schema/script/config docs were modified.
