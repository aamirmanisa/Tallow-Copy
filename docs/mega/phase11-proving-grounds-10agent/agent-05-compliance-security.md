# Agent 05 — Compliance / Security / Privacy Audit

Phase: `phase11-proving-grounds` — bounded local proof for BLK-017 / BLK-018.
Role: report-only audit. No source/docs were edited. No `.env`/secret files were read. No cargo tests or live network/scrape commands were run.

## Exact operations performed

No shell commands were run. Read-only tool operations, all against the explicitly allowed inspection list:

- `read_file /mnt/Personal/Nixe/docs/mega/phase11-proving-grounds-10agent/README.md limit=400` -> present, 87 lines; phase scope, forbidden actions, human gates, local completion boundary.
- `read_file /mnt/Personal/Nixe/tallow-search/AGENTS.md limit=400` -> present, 28 lines; route correctness priority; no unverified live-data claims.
- `read_file /mnt/Personal/Nixe/hackthecart/AGENTS.md limit=400` -> present, 39 lines; product correctness/provenance priority.
- `read_file /mnt/Personal/Nixe/tallow-search/api/src/config.rs limit=500` -> present, 122 lines; explicit dev-mode defaults and startup validation.
- `read_file /mnt/Personal/Nixe/tallow-search/api/src/routes/execute_policy_gate.rs limit=500` -> present, 358 lines; restricted/high-cost/browser gates and tests.
- `read_file /mnt/Personal/Nixe/tallow-search/api/src/routes/execute_artifacts.rs limit=500` and `offset=501 limit=500` -> present, 926 lines; HAR/screenshot/full-HTML artifact persistence.
- `read_file /mnt/Personal/Nixe/tallow-search/api/src/routes/execute.rs` with offsets `1,601,1301,2001,2701,3401,4101,4118,4801` -> present, 5319 lines; route execution, policy gates, route-mix tags, artifact writes, DB/index/webhook side effects.
- `read_file /mnt/Personal/Nixe/hackthecart/api/src/config.rs limit=500` -> present, 92 lines; release-required secrets and warnings.
- `read_file /mnt/Personal/Nixe/hackthecart/api/src/lib.rs limit=500` -> present, 346 lines; public/authed routes, CORS, query-string log sanitization, rate limits.
- `read_file /mnt/Personal/Nixe/hackthecart/api/src/routes/prime.rs limit=500` -> present, 142 lines; prime enqueue/poll contract and dev fallback.
- `read_file /mnt/Personal/Nixe/hackthecart/config/default_product_store_config.toml limit=500` -> present, 181 lines; product/store validation contract.
- `read_file /mnt/Personal/Nixe/hackthecart/schema/postgres/25_pipeline_tables.sql limit=600` -> present, 287 lines; pipeline/prime/legal audit tables.
- `read_file /mnt/Personal/Nixe/docs/operations/compliance-gate.md limit=500` -> present, 87 lines; local/no-secret fail-closed compliance-gate model.

## Findings

### Positive controls observed

- Phase README explicitly forbids live external scraping/crawling, real secrets/vault credentials, production legal/compliance choices, destructive migrations/deletes/purges, deploy/publish/remote modifications, cost APIs, non-local DB writes, remote credentials, and all-sites rollout.
- Tallow config fails closed outside explicit dev/test/local mode for missing/default `AUTH_SECRET` and `HTC_MEILI_KEY`; dev defaults are not silently accepted for non-dev startup.
- Tallow execute policy gate defaults to `enforce`, blocks `policy_mode=restricted`, and blocks high-cost runs unless preconditions or explicit override are set.
- Browser budget gate can disable browser transport when browser use is disallowed or global/domain caps are reached.
- Route-mix artifacts include route tags/distribution reporting, allowing a small local route-mix proof to make narrow claims without all-sites rollout.
- Artifact persistence rejects obvious stub markers, sanitizes capture path segments, validates HTTP status for normal captures, uses atomic writes, truncates HAR response body text to 128 KiB, and skips disabled artifact kinds.
- HackTheCart release config requires database/session/magic-link secrets; dev defaults are debug-only.
- HackTheCart request logging strips query strings (`sanitize_uri_for_logs`), reducing accidental leakage of search terms/tokens/emails in request spans.
- HackTheCart product/store config requires core product fields, rejects zero/negative prices, preserves store breakdown/provenance fields, and drops missing required fields/entries.
- Pipeline schema includes append-only legal audit intent and prime queue schema, but should not be migrated/applied during this phase without approval.
- Compliance gate documentation is explicitly local/no-secret/dry-run and lists fail-closed cases for inline auth, real vault refs, sensitive headers, live network scope, PII/secret scan findings, and destructive retention.

### Risks / gaps relevant to Phase 11 bounds

- `execute.rs` is a real live fetch runner with DB writes, Meili indexing, webhooks, price alerts, retries, robots fetching, and optional browser/dual-mode transports. It must not be used for Phase 11 except through a controlled local fixture/proof path.
- Tallow `policy_gate_mode='audit'` or `'off'`, `allow_high_cost=true`, or `policy_mode='public_html_allowed'` can bypass/blocking behavior. For Phase 11 these should be forbidden in fixtures unless explicitly asserted as negative tests.
- Artifact captures can contain raw headers, source URLs, full HTML, response bodies, and error strings. There is no visible redaction of `Authorization`, `Cookie`, set-cookie values, PII, or secret-like content before HAR/full-HTML persistence. Safe only with synthetic/local fixture content.
- Full HTML archives are not size-limited in the inspected code. Keep Phase 11 HTML fixtures tiny and synthetic.
- Failure-path HAR persistence passes status `0`, which normal validation rejects. That is fail-closed against fake HARs, but it may reduce failure evidence if relied on for proof artifacts.
- HackTheCart `/api/v1/prime/{id}` is mounted as a public POST and writes `prime_queue` when a DB pool/table exists; the file comment claims a route-layer 30/hour/IP limit, but inspected `lib.rs` shows only the public route plus general outer rate limiting. Do not use prime/T5 as a Phase 11 proof path.
- `prime_queue.requested_by_ip` exists in schema but the route does not populate it in inspected code.
- CORS defaults differ between `hackthecart/api/src/config.rs` (`https://hackthecart.app`) and `hackthecart/api/src/lib.rs` (`https://hackthecart.com`, `www`). This is not a local fixture blocker, but should not be used for production readiness claims.

## Human gates to retain

Stop and obtain explicit Aamir approval before any of the following:

- live external scraping/crawling or any all-sites rollout;
- real vault/credential/secret configuration or secret retrieval;
- production legal/compliance approval decisions;
- destructive migrations, deletes, purges, retention enforcement, or data rewrites;
- deploy/publish/release/package upload/remote-service modification;
- cost-bearing external API use;
- production DB writes or remote service credentials.

## Fail-closed recommendations for Phase 11 fixtures

- Use only local synthetic fixtures: localhost/file/temp directories, no external domains, no real customer/product/user data, no real auth headers/cookies/API keys.
- Force tiny scope: one Tallow route-mix artifact proof and one HackTheCart artifact-to-product import fixture only.
- Treat any live URL, non-local DB URL, real secret-looking token, unredacted PII, broad URL list, browser escalation, or high-cost setting as a hard failure.
- Require Tallow fixture config to use `policy_gate_mode='enforce'`, `allow_high_cost=false`, no `policy_mode='public_html_allowed'` for high-cost runs, minimal URL count, low concurrency, and browser disabled/capped unless the proof specifically asserts a local browser-budget gate.
- Keep artifact sample/capture inputs deterministic and synthetic; if HAR/full-HTML is emitted, scan fixture inputs for secret/PII markers before accepting the proof.
- Do not run HackTheCart `prime`/T5 or migrations for this phase; validate artifact-to-product import contract against local fixture data/config only.
- Do not claim production compliance, legal approval, live scraping readiness, or data-retention enforcement from this proof.

## Non-claims

This audit did not prove live crawler legality, production privacy compliance, real vault safety, production CORS/auth correctness, remote service safety, all-sites rollout readiness, or Windows support. It did not execute cargo tests, database migrations, live HTTP requests, or secret scans beyond the bounded file inspection above.

## Recommendation

**PASS for Phase 11 only as a controlled local proving-ground proof**, provided the two closure artifacts remain synthetic/local, tiny, fail-closed, and inside the stated scope.

**FAIL for any production/live/all-sites interpretation** until separate human-approved legal/compliance review, secret/vault validation, redaction/retention controls, production rate-limit/auth review, and live-network gates are completed.
