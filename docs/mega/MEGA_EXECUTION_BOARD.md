# Mega Execution Board

Program: 10,000x System Improvement + Zacks Ratings Program
Updated: 2026-04-20

## Owner Placeholders
- Program Lead: `<OWNER_PROGRAM>`
- Platform/Infra: `<OWNER_PLATFORM>`
- Data Pipeline: `<OWNER_DATA_PIPELINE>`
- Extraction/ML: `<OWNER_EXTRACTION>`
- Search/Index: `<OWNER_SEARCH>`
- Compliance/Legal: `<OWNER_COMPLIANCE>`
- QA/Perf: `<OWNER_QA_PERF>`
- Product/UI: `<OWNER_PRODUCT_UI>`

## Priority Legend
- P0: Blocker / immediate
- P1: High impact near-term
- P2: Important scale-up
- P3: Optimization / hardening

## Phase A - Mobilize and Baseline (Week 1, P0)
- [ ] [P0] Create KPI contract (success rate, depth, recall, freshness, p95 latency, cost per 1k fetches). Owner: `<OWNER_PROGRAM>`
- [ ] [P0] Capture production baseline from current system and freeze as reference run. Owner: `<OWNER_QA_PERF>`
- [ ] [P0] Define L1-L5 measurable output contracts and acceptance criteria. Owner: `<OWNER_PRODUCT_UI>`
- [ ] [P0] Build master backlog with owner, estimate, dependency, due date. Owner: `<OWNER_PROGRAM>`
- [ ] [P0] Stand up dashboard v1 with hourly refresh for core KPIs. Owner: `<OWNER_PLATFORM>`
- [ ] [P0] Define incident severity and escalation matrix. Owner: `<OWNER_PLATFORM>`
- [ ] [P0] Establish legal/ToS gate policy for each data source. Owner: `<OWNER_COMPLIANCE>`

## Phase B - Core Reliability Pipeline (Weeks 2-4, P0/P1)
- [ ] [P0] Refactor runtime into stages: discover -> fetch -> render -> extract -> validate -> index -> export. Owner: `<OWNER_DATA_PIPELINE>`
- [ ] [P0] Add durable queue with visibility timeouts and retries. Owner: `<OWNER_PLATFORM>`
- [ ] [P0] Add idempotency keys for jobs and URL tasks. Owner: `<OWNER_DATA_PIPELINE>`
- [ ] [P1] Add per-domain concurrency limits and adaptive throttling. Owner: `<OWNER_PLATFORM>`
- [ ] [P1] Add circuit breakers on domain block/error spikes. Owner: `<OWNER_PLATFORM>`
- [ ] [P1] Add DLQ + deterministic replay tooling. Owner: `<OWNER_DATA_PIPELINE>`
- [ ] [P1] Add checkpoint/resume for long-running jobs. Owner: `<OWNER_DATA_PIPELINE>`
- [ ] [P1] Add proxy health scoring and auto-eviction. Owner: `<OWNER_PLATFORM>`
- [ ] [P1] Add session/cookie lifecycle manager for domain reliability. Owner: `<OWNER_PLATFORM>`

## Phase C - Extraction Quality and Data Contracts (Weeks 3-6, P1)
- [ ] [P1] Standardize extraction schema (equities + ratings). Owner: `<OWNER_EXTRACTION>`
- [ ] [P1] Add field-level confidence scoring. Owner: `<OWNER_EXTRACTION>`
- [ ] [P1] Add schema validation and quarantine lane for malformed records. Owner: `<OWNER_DATA_PIPELINE>`
- [ ] [P1] Add dedupe across URL variants and ticker aliases. Owner: `<OWNER_DATA_PIPELINE>`
- [ ] [P1] Add ticker/company canonicalization pipeline. Owner: `<OWNER_DATA_PIPELINE>`
- [ ] [P1] Add field-level change detection and drift alerting. Owner: `<OWNER_EXTRACTION>`
- [ ] [P1] Implement domain-specific adapters for finance sites. Owner: `<OWNER_EXTRACTION>`

## Phase D - Zacks Ratings Program (Compliant Path, Weeks 2-6, P0/P1)
- [ ] [P0] Confirm licensed/entitled Zacks access and allowed usage scope. Owner: `<OWNER_COMPLIANCE>`
- [ ] [P0] Define stock universe scope and freeze universe snapshot (`as_of`, checksum). Owner: `<OWNER_PROGRAM>`
- [ ] [P0] Finalize rating contract: `ticker`, `rating_raw`, `rating_normalized`, `as_of`, `source_ref`, `fetched_at`, `run_id`, `status`. Owner: `<OWNER_EXTRACTION>`
- [ ] [P1] Create tables: `symbols`, `rating_snapshots`, `ingestion_runs`, `ingestion_errors`. Owner: `<OWNER_DATA_PIPELINE>`
- [ ] [P1] Implement Zacks ingestion client (auth/session, retry, rate limiting). Owner: `<OWNER_PLATFORM>`
- [ ] [P1] Build one-time full-universe snapshot command. Owner: `<OWNER_DATA_PIPELINE>`
- [ ] [P1] Build daily incremental refresh command. Owner: `<OWNER_DATA_PIPELINE>`
- [ ] [P1] Add coverage-gap report and rerun list generator. Owner: `<OWNER_QA_PERF>`
- [ ] [P1] Add publish gate: block release if coverage threshold missed. Owner: `<OWNER_PROGRAM>`
- [ ] [P1] Deliver export package: CSV/Parquet + summary JSON + signed manifest. Owner: `<OWNER_DATA_PIPELINE>`

## Phase E - Search and Index Intelligence (Weeks 5-8, P1/P2)
- [ ] [P1] Fix Meilisearch embedder configuration end-to-end. Owner: `<OWNER_SEARCH>`
- [ ] [P1] Add hybrid keyword+vector relevance evaluation set. Owner: `<OWNER_SEARCH>`
- [ ] [P2] Add ranking boosts for freshness, source trust, and completeness. Owner: `<OWNER_SEARCH>`
- [ ] [P2] Implement index versioning + blue/green swaps. Owner: `<OWNER_SEARCH>`
- [ ] [P2] Add TTL cleanup and scheduled reindex workflows. Owner: `<OWNER_SEARCH>`

## Phase F - Scale to 10,000x (Weeks 6-12, P2)
- [ ] [P2] Introduce distributed workers with autoscaling policies. Owner: `<OWNER_PLATFORM>`
- [ ] [P2] Isolate heavy workloads into dedicated worker pools. Owner: `<OWNER_PLATFORM>`
- [ ] [P2] Add storage tiers (raw HTML, rendered DOM, extracted JSON, audit logs). Owner: `<OWNER_PLATFORM>`
- [ ] [P2] Add cost attribution by domain, level, and run type. Owner: `<OWNER_PROGRAM>`
- [ ] [P2] Run load tests at 10x, 100x, 1,000x; stage plan for 10,000x. Owner: `<OWNER_QA_PERF>`
- [ ] [P2] Add benchmark regression checks in CI/CD. Owner: `<OWNER_QA_PERF>`

## Phase G - Governance, Security, and Productization (Weeks 4-12, P1/P2/P3)
- [ ] [P1] Add API versioning and compatibility checks. Owner: `<OWNER_PLATFORM>`
- [ ] [P1] Enforce strict request/response schemas. Owner: `<OWNER_PLATFORM>`
- [ ] [P1] Add end-to-end tracing and SLO alerts (success, latency, freshness, coverage). Owner: `<OWNER_PLATFORM>`
- [ ] [P2] Add RBAC and least-privilege secret management with rotation. Owner: `<OWNER_COMPLIANCE>`
- [ ] [P2] Add retention/purge policy automation. Owner: `<OWNER_COMPLIANCE>`
- [ ] [P2] Build UI controls for rerun/resume and coverage gaps. Owner: `<OWNER_PRODUCT_UI>`
- [ ] [P3] Add automated postmortem templates and weekly KPI movement reporting. Owner: `<OWNER_PROGRAM>`

## Immediate 7-Day Sprint (Start Now)
- [ ] Day 1: Assign real owners to placeholders and lock sprint scope. Owner: `<OWNER_PROGRAM>`
- [ ] Day 1: Freeze baseline run and publish baseline KPI report. Owner: `<OWNER_QA_PERF>`
- [ ] Day 1-2: Finalize L1-L5 acceptance contracts and test assertions. Owner: `<OWNER_PRODUCT_UI>`
- [ ] Day 2: Implement legal/ToS source gate skeleton in job creation path. Owner: `<OWNER_COMPLIANCE>`
- [ ] Day 2-3: Add idempotency keys + durable queue backlog design doc and RFC signoff. Owner: `<OWNER_DATA_PIPELINE>`
- [ ] Day 3: Create Zacks rating schema and DB migrations. Owner: `<OWNER_DATA_PIPELINE>`
- [ ] Day 3-4: Build Zacks client scaffold (auth/session/retry/rate-limit). Owner: `<OWNER_PLATFORM>`
- [ ] Day 4: Build one-time snapshot command skeleton and dry-run mode. Owner: `<OWNER_DATA_PIPELINE>`
- [ ] Day 4-5: Add coverage-gap report and failure taxonomy output. Owner: `<OWNER_QA_PERF>`
- [ ] Day 5: Fix Meili embedder config in non-prod and validate hybrid search smoke test. Owner: `<OWNER_SEARCH>`
- [ ] Day 5-6: Implement dashboard v1 with hourly KPI refresh. Owner: `<OWNER_PLATFORM>`
- [ ] Day 6: Define release gate thresholds (coverage, null rate, error budget). Owner: `<OWNER_PROGRAM>`
- [ ] Day 7: Sprint review, unblock list, and next 14-day execution lock. Owner: `<OWNER_PROGRAM>`

## Exit Criteria
- [ ] L1-L5 contracts pass acceptance tests in CI.
- [ ] Zacks one-time snapshot pipeline completes with target coverage.
- [ ] KPI dashboard reflects live hourly metrics.
- [ ] Reliability SLOs and alerting are active.
- [ ] Phase B and D critical path tasks are closed.
