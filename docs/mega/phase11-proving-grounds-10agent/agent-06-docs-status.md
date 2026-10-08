# Agent 06 — Docs/status consistency audit for Phase 11 proving grounds

Report-only docs/status consistency audit for Phase 11 `phase11-proving-grounds` — Tallow Search and HackTheCart controlled proving grounds.

## Scope and boundary

- Allowed inspection scope used: `docs/mega/**`, `docs/operations/**`, `tallow-search/**`, and `hackthecart/**`.
- Write boundary honored: this report is the only file written by this agent.
- I did **not** edit shared docs/source, run live scraping/crawling, use secrets/vaults, write to any database, deploy/publish, call paid APIs, test Windows support, or perform all-sites rollout work.
- Audit method was scoped: top-level Markdown inventories plus targeted string probes for Phase 11 blockers, route proof, product-contract, live/production, and fixture/non-claim language.

## Executive finding

Docs/status are consistent at the shared Phase 11 boundary: Phase 11 is still a controlled proving-ground contract proof, not production/live acceptance. `BLK-017` and `BLK-018` are still open in the blocker register, Tallow Search and HackTheCart are still `Partial` in the capability matrix, and the Phase 11 README limits completion to one tiny route-mix proof plus one HackTheCart import-contract fixture.

The main risk is stale or aspirational wording in older product/runbook/marketing docs. Tallow Search has production/all-sites/runbook language and a KPI dashboard that says `PASS` despite zero throughput and skipped exports. HackTheCart has strict product-data checklist docs that are useful as contracts, but also marketing/legal/import docs that mention live data, live APIs, DB imports, and launch claims. Final Phase 11 docs must preserve fixture/local/controlled wording and must not inherit these broader claims.

A current `gate-failure-report.md` in the Phase 11 report directory also states the earlier 10-agent sweep did not reach serial integration, gates, final QA, or acceptance. That reinforces that this agent-06 report should not close blockers by itself.

## Status consistency observations

### Shared mega/status docs

- `docs/mega/phase11-proving-grounds-10agent/README.md` is the correct Phase 11 scope anchor:
  - objective is controlled downstream product contract proof;
  - blockers under review are `BLK-017` and `BLK-018`;
  - forbidden actions include live external scraping/crawling, production DB writes, deploy/publish, paid APIs, Windows support, and all-sites rollout;
  - completion boundary is exactly one tiny Tallow Search route-mix artifact proof and one HackTheCart artifact-to-product import contract fixture.
- `docs/mega/tallow-1000x-blocker-register.md` keeps:
  - `BLK-017` open with the warning that full all-sites rollout is too broad for first proof;
  - `BLK-018` open with the warning that HackTheCart product shapes must be mapped deliberately;
  - `BLK-019` open for docs truth/drift.
- `docs/mega/tallow-1000x-capability-matrix.md` marks both proving grounds as `Partial`, not production-ready.
- `docs/mega/tallow-1000x-system-map.md` correctly says Tallow Search is the first execution/platform proof and HackTheCart is the second strict product-data proof.
- `docs/mega/tallow-1000x-docs-contract-map.md` already flags `tallow-search/docs/zacks_pipeline_runbook.md` as roadmap/evidence with “Do not run broad rollout as first proof,” and flags HackTheCart product config as the second-stage product contract.
- `docs/mega/phase11-proving-grounds-10agent/gate-failure-report.md` says Phase 11 did not reach serial integration/gates/final QA/acceptance and explicitly preserves non-claims. This must remain true unless a later serial integration and final QA actually pass.

### Operations docs

- No operations doc found in the scoped probe makes a direct Phase 11 acceptance claim.
- `docs/operations/tallow-request-plan-runner.md` is useful background and correctly preserves local/mock boundaries: it says the runner is a bounded Linux/CachyOS local/mock proof, does not claim live external scraping, and fails closed on unsupported semantics before network I/O.
- No operation doc update is required solely from this report. If serial Phase 11 creates a durable repeatable workflow, add/update an operations runbook only with explicit local/fixture/controlled wording.

### Tallow Search docs

Tallow Search docs are useful for route tags, route-mix reporting, and quality-gate vocabulary, but several files are unsafe to cite as Phase 11 proof without strict qualification.

Stale/aspirational or overbroad wording found:

| File | Evidence | Risk | Required interpretation/action |
|---|---|---|---|
| `tallow-search/docs/zacks_pipeline_runbook.md` | Production decision rule, repeated `NO-GO`, many “Current reality” sections, and line reporting no production routing distribution artifact. | Production runbook language can be mistaken for Phase 11 proof. | Treat as historical/production roadmap. Do not cite as controlled proof unless Phase 11 adds a new tiny artifact and records its path. |
| `tallow-search/docs/signoff/section9_wave2_evidence.md` | Says production routing-distribution evidence is missing, pilot rollout KPI readiness is failing, and quality-threshold policy alignment remains open. | Green rows elsewhere could be cherry-picked while blockers are ignored. | Preserve blockers beside any green evidence. This supports keeping `BLK-017` open until controlled proof exists. |
| `tallow-search/docs/signoff/section9_pilot_kpi_dashboard_latest.md` | Says `Overall status: PASS`, but also `weighted_avg_urls_per_min=0`, `weighted_avg_records_per_min=0`, and `status=SKIPPED_NO_EXPORTS`. | High stale/status ambiguity. | Do not cite as successful pilot crawl/data proof. If updated later, split “dashboard generation passed” from “pilot data quality/performance passed.” |
| `tallow-search/docs/route_model_dxt.md` | Says router consults live budget state and production fallback ladder is enforced; also defines `route_depth` and `routing_distribution_report.json`. | Contract/spec wording can be overread as executed production behavior. | Use route tags/artifact names as desired contract only; require Phase 11 controlled artifact evidence. |
| Top-level Tallow Search checklists | Include all-sites / 10,000x / 14,400+ expansion framing. | Directly conflicts with Phase 11 no-broad-rollout boundary. | Do not update or cite for Phase 11 unless explicitly scoped down to controlled fixtures. |

Phase 11-safe wording: “tiny controlled Tallow Search route-mix artifact proof with `T1/T2/T3/T4` evidence,” not “production fallback ladder complete,” “all-sites rollout,” or “pilot KPI readiness.”

### HackTheCart docs

HackTheCart has strong product-contract material, but docs include product/launch/marketing/live-data claims that must remain non-evidence for Phase 11.

Stale/aspirational or overbroad wording found:

| File | Evidence | Risk | Required interpretation/action |
|---|---|---|---|
| `hackthecart/config/default_product_store_config.checklist.md` | All product checklist items are unchecked; includes live API search and live web product-card verification. | Strong contract could be mistaken for completed QA. | Use as target contract/checklist only. Phase 11 may validate a fixture mapping against checklist concepts, not full catalog readiness. |
| `hackthecart/api/README.md` | Says DB layer is currently a stub and handlers return placeholder data. | Directly limits API/product integration claims. | Do not claim production API readiness from fixture proof. If serial integration touches API docs, state fixture-only/placeholder limits. |
| `hackthecart/web/README.md` | Says “real grocery prices” and Cloudflare deployment; also notes `PriceChart.svelte` is a stub. | Product-facing wording conflicts with fixture-only proof. | Treat as product intent unless local fixture evidence proves a specific UI/API path. |
| `hackthecart/importers/README.md` | Mentions `--db`, browser-scraped pages, retailer APIs, live SPARQL, and live BLS API. | Phase 11 forbids production DB writes, live scraping/crawling, secrets, and paid APIs. | Use only dry-run/synthetic/reduced local fixtures for Phase 11. |
| `hackthecart/import/AGENTS.override.md` | Says prefer small fixtures/reduced fixtures and do not pull/process large upstream dumps unless explicitly required. | This is a good boundary, not a problem. | Preserve as an operative non-claim. |
| `hackthecart/growth/CONTENT_PIPELINE.md` | Claims “pulls live data from 50+ retailers daily,” “auto-detects shrinkflation across 50,000 SKUs every week,” and “first production app written in Tallow.” | High-risk marketing/launch claims. | Do not cite as evidence. If docs-contract map is updated, classify as draft/marketing/aspirational. |
| `hackthecart/legal/SCRAPING_LEGAL_BASIS.md` | Contains general live/public crawling policy language, robots, Tallow legal basis, and stop-crawling runbook language. | Can imply broader crawling/legal approval than Phase 11 has. | Preserve legal/compliance non-claims; Phase 11 did not approve live crawling or production legal posture. |

Phase 11-safe wording: “HackTheCart artifact-to-product import contract fixture with formal field mapping,” not “full product catalog validated,” “live API/web verified,” “50+ retailers daily,” or “production app readiness.”

## Exact doc updates needed if serial integration succeeds

Only after serial implementation, required gates, and final independent QA accept Phase 11, update docs with scoped status. Exact updates needed:

1. `docs/mega/tallow-1000x-phase-execution-log.md`
   - Add a Phase 11 section with exact artifact paths, reports, tests/gates, and final QA verdict.
   - State that the accepted proof is controlled/local/fixture-only unless a live gate was explicitly approved and run.
2. `docs/mega/tallow-1000x-blocker-register.md`
   - For `BLK-017`, close or downgrade only as “tiny controlled Tallow Search route-mix artifact proof accepted,” not production route proof.
   - For `BLK-018`, close or downgrade only as “formal HackTheCart artifact-to-product import contract fixture accepted,” not full HackTheCart data-quality readiness.
   - Keep `BLK-019` open unless stale docs are also reconciled.
3. `docs/mega/tallow-1000x-capability-matrix.md`
   - Change Tallow Search/HackTheCart rows from `Partial` only to a scoped phrase such as “Implemented for Phase 11 controlled local proof / production deferred,” if supported by final artifacts.
4. `docs/mega/tallow-1000x-system-map.md`
   - Add Phase 11 controlled proving-ground artifact flow and accepted evidence paths.
   - Preserve the “multiple product shapes must be mapped deliberately” HackTheCart caution.
5. `docs/mega/tallow-1000x-docs-contract-map.md`
   - Add Phase 11 reports/artifacts as evidence docs.
   - Annotate older Tallow Search production runbooks/KPI dashboards and HackTheCart growth/legal/product docs as roadmap/marketing/draft/drift-risk where appropriate.
6. `docs/operations/**`
   - Update only if Phase 11 creates a durable operator workflow. Title it local/fixture/controlled unless approved live/product gates actually ran.
7. `tallow-search/docs/*`
   - If a new route-mix artifact is created, add a small controlled-proof note or runbook section that points to the exact artifact and says it is not all-sites/pilot/live production proof.
   - Clarify any “PASS with zero throughput/skipped exports” dashboard wording before citing it in shared status.
8. `hackthecart/config/default_product_store_config.checklist.md` and nearby HackTheCart docs
   - Do not mark unchecked product QA boxes complete unless those checks actually ran.
   - If a Phase 11 fixture maps fields to product-contract concepts, add a separate fixture-proof note rather than changing all-product rollout status.
9. `.hermes/project-memory.md`
   - If final QA accepts Phase 11, add a concise memory entry preserving local/controlled/fixture boundaries. This report did not edit memory.

## Non-claims final docs must preserve

Final docs must preserve these non-claims unless separately approved and verified:

- No live external scraping or crawling.
- No all-sites rollout.
- No production DB writes or destructive migrations.
- No real secrets, vault resolution, remote credentials, or credential setup.
- No deploy, publish, release tagging, package upload, or remote service modification.
- No paid APIs or large cost-bearing benchmark execution.
- No Windows support.
- No production/live scraper readiness claim.
- No production Tallow Search route/fallback readiness claim unless a real approved production/live route artifact exists.
- No HackTheCart full catalog, live API/web, price integrity, nutrition, allergen, dietary, or cross-store-equivalence readiness claim unless those gates actually pass.
- No legal/compliance approval claim for live crawling or launch.

Recommended exact phrasing:

- “Tiny controlled Tallow Search route-mix artifact proof.”
- “HackTheCart artifact-to-product import contract fixture.”
- “Local/temp fixture only; no remote credentials, no real vault/secret resolution, no paid APIs, no deploy/publish.”
- “This does not claim production/live scraper readiness, production product-data readiness, broad all-sites rollout readiness, or Windows support.”

## Commands and outputs

### Command 1 — confirm workdir and assigned-file status before rewrite

```bash
pwd && git status --short -- docs/mega/phase11-proving-grounds-10agent/agent-06-docs-status.md
```

Output:

```text
/mnt/Personal/Nixe
?? docs/mega/phase11-proving-grounds-10agent/agent-06-docs-status.md
```

### Command 2 — scoped Markdown inventory

```bash
python3 - <<'PY'
from pathlib import Path
roots = [
    Path('docs/mega/phase11-proving-grounds-10agent'),
    Path('docs/mega'),
    Path('docs/operations'),
    Path('tallow-search'),
    Path('tallow-search/docs'),
    Path('tallow-search/docs/signoff'),
    Path('hackthecart'),
    Path('hackthecart/config'),
    Path('hackthecart/import'),
    Path('hackthecart/importers'),
    Path('hackthecart/api'),
    Path('hackthecart/web'),
    Path('hackthecart/legal'),
    Path('hackthecart/growth'),
]
for root in roots:
    if not root.exists():
        continue
    print(f'## {root}')
    files = sorted(root.glob('*.md'))
    if root == Path('docs/mega'):
        files = [p for p in files if p.name.startswith('tallow-1000x-')]
    for p in files:
        title = ''
        try:
            for line in p.read_text(errors='replace').splitlines():
                if line.strip():
                    title = line.strip()[:120]
                    break
        except Exception as exc:
            title = f'<read error: {exc}>'
        print(f'{p}: {title}')
PY
```

Output:

```text
## docs/mega/phase11-proving-grounds-10agent
docs/mega/phase11-proving-grounds-10agent/README.md: # Phase 11 Autopilot Report Directory
docs/mega/phase11-proving-grounds-10agent/agent-01-current-state.md: # Agent 01 — Phase 11 current-state and blocker audit
docs/mega/phase11-proving-grounds-10agent/agent-02-contract-surface.md: # Agent 02 — Contract / Schema / API Surface Audit
docs/mega/phase11-proving-grounds-10agent/agent-04-test-plan.md: # Agent 04 — Phase 11 TDD test plan and regression design
docs/mega/phase11-proving-grounds-10agent/agent-05-compliance-security.md: # Agent 05 — Compliance/Security/Privacy Audit
docs/mega/phase11-proving-grounds-10agent/agent-06-docs-status.md: # Agent 06 — Docs/status consistency audit for Phase 11 proving grounds
docs/mega/phase11-proving-grounds-10agent/agent-07-artifacts-observability.md: # Agent 07 — Artifacts / Observability / Reporting Audit
docs/mega/phase11-proving-grounds-10agent/agent-09-validation-matrix.md: # Agent 09 — Phase 11 validation matrix
docs/mega/phase11-proving-grounds-10agent/gate-failure-report.md: # Phase 11 Gate Failure Report — 10-agent sweep incomplete
## docs/mega
docs/mega/tallow-1000x-blocker-register.md: # Tallow 1000x Blocker Register
docs/mega/tallow-1000x-capability-matrix.md: # Tallow 1000x Capability Matrix
docs/mega/tallow-1000x-docs-contract-map.md: # Tallow 1000x Docs Contract Map
docs/mega/tallow-1000x-phase-execution-log.md: # Tallow 1000x Phase Execution Log
docs/mega/tallow-1000x-system-map.md: # Tallow 1000x System Map
## docs/operations
docs/operations/alerting-thresholds.md: # Alerting Thresholds
docs/operations/browser-fallback-service.md: # Browser Fallback Service — Local/Non-Live Phase 4
docs/operations/compliance-gate.md: # Phase 9 Compliance Gate
docs/operations/domain-dashboard.md: # Domain Dashboard
docs/operations/failure-replay.md: # Failure Replay Tool
docs/operations/incident-runbook.md: ﻿# Incident Runbook (TSK-1106)
docs/operations/manifest-injection.md: # Manifest Injection for Run-Local TL Scripts
docs/operations/operator-checklist.md: # Operator Checklist
docs/operations/phase1-smoke-ladder.md: # Phase 1 Smoke Ladder
docs/operations/queue-dispatcher.md: # Queue Dispatcher
docs/operations/quickstart.md: # Tallow Scraper Operator Quickstart
docs/operations/release-bootstrap-checklist.md: # Release Bootstrap Checklist
docs/operations/retry-budget.md: # Retry Budget Engine
docs/operations/run-metrics.md: # Run Metrics Extraction
docs/operations/tallow-contract-validation.md: # Tallow Contract Validation
docs/operations/tallow-doctor.md: # Tallow Doctor
docs/operations/tallow-request-plan-builder.md: # Tallow Request Plan Builder
docs/operations/tallow-request-plan-runner.md: # Tallow Request Plan Runner
docs/operations/tallow-runtime-bootstrap.md: # Tallow Runtime Bootstrap
docs/operations/tallow-target-normalization.md: # Tallow Target Manifest Normalization
docs/operations/target-policy.md: # Target Policy
docs/operations/troubleshooting.md: # Tallow Scraper Troubleshooting Guide
## tallow-search
tallow-search/AGENTS.md: # AGENTS.md
tallow-search/DEEP_RESEARCH_14400_SCAN_PLAN.md: # Deep Research Plan: 14,400+ Site Scan, Level Refresh, Mega Sheet
tallow-search/DEPLOYMENT_VERIFICATION_CHECKLIST.md: # Deployment Verification Checklist
tallow-search/FULL_TASKLIST_ADD_FIX_NOW.md: # Task A11 - FULL TASKLIST ADD/FIX NOW
tallow-search/FULL_TASKLIST_EXECUTION_NOW.md: # FULL TASKLIST EXECUTION NOW
tallow-search/FULL_TASK_CHECKLIST.md: # Full Task Checklist (Current State)
tallow-search/FULL_TASK_CHECKLIST_10000X_ALL_SITES.md: ﻿# 10,000x Upgrade Checklist (All Sites, Tallow-First)
tallow-search/FULL_TASK_CHECKLIST_IN_DEPTH.md: ﻿# Full Task Checklist (In-Depth)
tallow-search/MEGA_REMAINING_TASKS_CHECKLIST.md: # Mega Remaining Tasks Checklist
tallow-search/MEMORY.md: ## 2026-04-21
tallow-search/PENDING_FIXES_CHECKLIST.md: # Pending Task Checklist (Full In-Depth)
tallow-search/PENDING_REMAINING_72.md: ﻿# Pending Remaining Checklist Items
## tallow-search/docs
tallow-search/docs/finance_contracts.md: # Finance API/UI Contract
tallow-search/docs/hetzner_parity_20260421_214441.md: ﻿# Hetzner Parity Check Report
tallow-search/docs/hetzner_parity_report.md: ﻿# Hetzner Parity Report
tallow-search/docs/hetzner_parity_report_template.md: # Hetzner Production Parity Report Template
tallow-search/docs/hetzner_remote_runner_repro.md: # Hetzner Remote Runner Repro Commands
tallow-search/docs/ideabrowser_deep_research_notes_2026-04-24.md: # IdeaBrowser Deep Research Notes (2026-04-24)
tallow-search/docs/mega_sheet_contract.md: # Mega-Sheet Merge Contract
tallow-search/docs/metrics_kpi_spec.md: # Route Metrics KPI Spec
tallow-search/docs/phase7_baseline_uplift_runbook.md: # Phase 7 Baseline/Uplift Evidence Runbook
tallow-search/docs/phase8_expansion_evidence_runbook.md: # Phase 8 Expansion Evidence Runbook
tallow-search/docs/rating_snapshot_once.md: # `rating_snapshot_once` Operational Runbook
tallow-search/docs/release_signoff_gate_automation.md: # Section 10 Release Sign-Off Gate Automation
tallow-search/docs/route_model_dxt.md: # Route Model DXT
tallow-search/docs/section5_reliability_wave2_evidence.md: # Section 5 Wave-2 Reliability Evidence (Worker2)
tallow-search/docs/zacks_canonical_schema.md: # Zacks Canonical Schema Contract
tallow-search/docs/zacks_pipeline_runbook.md: # Zacks Pipeline Production Runbook
## tallow-search/docs/signoff
tallow-search/docs/signoff/checklist_reconcile_wave3_latest.md: ﻿# Wave-3 Checklist Reconciliation (Latest)
tallow-search/docs/signoff/hetzner_parity_latest.md: ﻿# Hetzner Parity Check Report
tallow-search/docs/signoff/section9_pilot_kpi_dashboard_latest.md: ﻿# Pilot Domain-Class KPI Dashboard
tallow-search/docs/signoff/section9_wave2_evidence.md: ﻿# Section 9 Wave-2 Evidence (Now/Next/Later)
## hackthecart
hackthecart/AGENTS.md: # AGENTS.md
## hackthecart/config
hackthecart/config/default_product_store_config.checklist.md: # HackTheCart All-Products Master Checklist
## hackthecart/import
hackthecart/import/AGENTS.override.md: ﻿# AGENTS.override.md
hackthecart/import/DEPRECATED.md: # DEPRECATED — use `hackthecart/importers/` instead
hackthecart/import/README.md: # hackthecart-import
## hackthecart/importers
hackthecart/importers/README.md: # hackthecart-importers
## hackthecart/api
hackthecart/api/AGENTS.override.md: # AGENTS.override.md
hackthecart/api/README.md: # hackthecart-api
## hackthecart/web
hackthecart/web/AGENTS.override.md: # AGENTS.override.md
hackthecart/web/MAP_ATTRIBUTION_CHECKLIST.md: # Map Attribution Coverage Checklist (Web)
hackthecart/web/README.md: # HackTheCart Web
## hackthecart/legal
hackthecart/legal/ACCEPTABLE_USE.md: # HackTheCart Acceptable Use Policy
hackthecart/legal/BRAND_STYLE_GUIDE.md: # HackTheCart Brand Style Guide (Internal)
hackthecart/legal/CEASE_AND_DESIST_RUNBOOK.md: # Cease-and-Desist Response Runbook
hackthecart/legal/COOKIE_POLICY.md: # HackTheCart Cookie Policy
hackthecart/legal/DATA_RETENTION_SCHEDULE.md: # Data Retention Schedule
hackthecart/legal/DATA_SOURCES.md: # Open Data Sources and Licenses
hackthecart/legal/DMCA.md: # DMCA Copyright Policy
hackthecart/legal/DMCA_RUNBOOK.md: # DMCA Response Runbook
hackthecart/legal/FTC_DISCLOSURE.md: # FTC Affiliate Disclosure
hackthecart/legal/INBOX_ROUTING.md: # Inbox Routing and Monitoring
hackthecart/legal/INCIDENT_RESPONSE_PLAN.md: # Incident Response Plan
hackthecart/legal/LAUNCH_CHECKLIST.md: # HackTheCart Pre-Launch Legal & Compliance Checklist
hackthecart/legal/MAP_POLICY.md: # Minimum Advertised Price (MAP) Policy
hackthecart/legal/MAP_TAKEDOWN_RUNBOOK.md: # MAP Takedown Runbook
hackthecart/legal/PRIVACY_POLICY.md: # HackTheCart Privacy Policy
hackthecart/legal/README.md: # HackTheCart Legal Documentation
hackthecart/legal/SCRAPING_LEGAL_BASIS.md: # Scraping Legal Basis
hackthecart/legal/SECURITY_ONCALL_ROTATION.md: # Security On-Call Rotation
hackthecart/legal/SUPPORT_INBOX_MONITORING_RUNBOOK.md: # Support Inbox Monitoring Runbook
hackthecart/legal/TERMS_OF_SERVICE.md: # HackTheCart Terms of Service
hackthecart/legal/TRADEMARK_SEARCH.md: # Trademark Search: "HackTheCart"
## hackthecart/growth
hackthecart/growth/COMMUNITY_PLAYBOOK.md: # HackTheCart Community Playbook
hackthecart/growth/CONTENT_PIPELINE.md: # HackTheCart Content Pipeline
hackthecart/growth/EMAIL_SEQUENCES.md: # HackTheCart Email Sequences
hackthecart/growth/LAUNCH_PLAN.md: # HackTheCart Launch Plan
hackthecart/growth/METRICS_FRAMEWORK.md: # HackTheCart Metrics Framework
hackthecart/growth/PARTNERSHIPS.md: # HackTheCart Partnerships
hackthecart/growth/PRESS_LIST.md: # HackTheCart Press List
hackthecart/growth/PRODUCT_HUNT_SUBMISSION.md: # HackTheCart Product Hunt Submission
hackthecart/growth/README.md: # HackTheCart Growth Playbook
hackthecart/growth/REDDIT_STRATEGY.md: # HackTheCart Reddit Strategy
hackthecart/growth/REFERRAL_MECHANICS.md: # HackTheCart Referral Mechanics
hackthecart/growth/SEO_STRATEGY.md: # HackTheCart Programmatic SEO Strategy
hackthecart/growth/SHOW_HN_POST.md: # Show HN Post Template
hackthecart/growth/TIKTOK_CONTENT.md: # HackTheCart TikTok Content Strategy
```

### Command 3 — targeted claim/status probe

```bash
python3 - <<'PY'
from pathlib import Path
checks = [
('phase11_readme', 'docs/mega/phase11-proving-grounds-10agent/README.md', ['Objective','Forbidden actions','Completion boundary','Do not claim production/live readiness','one tiny Tallow Search route-mix artifact proof','one HackTheCart artifact-to-product import contract fixture']),
('blockers_phase11', 'docs/mega/tallow-1000x-blocker-register.md', ['BLK-017','BLK-018','BLK-019']),
('capability_rows', 'docs/mega/tallow-1000x-capability-matrix.md', ['Tallow Search integration/proving ground','HackTheCart integration/proving ground']),
('system_proving', 'docs/mega/tallow-1000x-system-map.md', ['Tallow Search Proving Ground','HackTheCart Proving Ground','First proving slice','Key caution','Downstream proving grounds']),
('docs_contract_map', 'docs/mega/tallow-1000x-docs-contract-map.md', ['tallow-search/docs/zacks_pipeline_runbook.md','hackthecart/config/default_product_store_config.toml','Operating Rule']),
('operations_phase11_terms', 'docs/operations/tallow-request-plan-runner.md', ['local/mock','No live','unsupported']),
('tallow_zacks_runbook', 'tallow-search/docs/zacks_pipeline_runbook.md', ['Production decision rule','Current reality','routing distribution report','all-sites quality gate','NO-GO']),
('tallow_wave2', 'tallow-search/docs/signoff/section9_wave2_evidence.md', ['Production routing-distribution evidence artifact is missing','Pilot rollout KPI readiness is failing','Quality-threshold policy alignment remains open']),
('tallow_pilot_dashboard', 'tallow-search/docs/signoff/section9_pilot_kpi_dashboard_latest.md', ['Overall status','status=SKIPPED_NO_EXPORTS','weighted_avg_urls_per_min','weighted_avg_records_per_min']),
('tallow_route_model', 'tallow-search/docs/route_model_dxt.md', ['router consults live budget state','Production fallback ladder is enforced','route_depth','routing_distribution_report']),
('hack_contract_checklist', 'hackthecart/config/default_product_store_config.checklist.md', ['Every product has','Run product data validation','Verify live API search results','Store-By-Store Rollout Tracker','Verify live web product cards']),
('hack_api_readme', 'hackthecart/api/README.md', ['DB layer is currently a stub','Handlers return placeholder data']),
('hack_web_readme', 'hackthecart/web/README.md', ['real grocery prices','stub','deploy']),
('hack_importers_readme', 'hackthecart/importers/README.md', ['queried live','--db','scraped','retailer_api']),
('hack_import_guidance', 'hackthecart/import/AGENTS.override.md', ['Prefer small fixtures','synthetic or reduced fixtures','Do not pull or process large upstream dumps']),
('hack_growth_claims', 'hackthecart/growth/CONTENT_PIPELINE.md', ['pulls live data from 50+ retailers daily','first production app written in Tallow','auto-detects shrinkflation across 50,000 SKUs']),
('hack_legal_scraping', 'hackthecart/legal/SCRAPING_LEGAL_BASIS.md', ['Public data only','Robots.txt respected','Tallow basis','Stop crawling']),
]
for label, rel, needles in checks:
    p = Path(rel)
    print(f'## {label}: {rel}')
    if not p.exists():
        print('(missing)')
        continue
    lines = p.read_text(errors='replace').splitlines()
    hits = []
    for i,line in enumerate(lines,1):
        low = line.lower()
        for n in needles:
            if n.lower() in low:
                hits.append((i,line.strip()))
                break
    if not hits:
        print('(no hits)')
    for i,line in hits[:14]:
        print(f'{i}: {line[:240]}')
PY
```

Output:

```text
## phase11_readme: docs/mega/phase11-proving-grounds-10agent/README.md
7: ## Objective
34: ## Forbidden actions / human gates
79: ## Completion boundary
83: - one tiny Tallow Search route-mix artifact proof;
84: - one HackTheCart artifact-to-product import contract fixture;
## blockers_phase11: docs/mega/tallow-1000x-blocker-register.md
75: | BLK-017 | P2 | Tallow Search proving | Tallow Search is the best first proving ground, but full all-sites rollout is too broad for first proof. | `tallow-search` has T1/T2/T3/T4, policy gates, route artifacts, indexing, and tests; docs no
76: | BLK-018 | P2 | HackTheCart proving | HackTheCart has strict data contracts, but multiple product data shapes must be mapped deliberately. | Contracts exist in config/schema/API/web/pipeline; risks include OpenAPI drift, placeholder fronte
77: | BLK-019 | P2 | Docs truth | Some docs are authoritative contracts while others are research, stale, or contradictory. | `docs/MEGA_SCRAPER_ENGINE_RESEARCH.md` contains aspirational and contradictory completion claims; task list/docs/scrip
## capability_rows: docs/mega/tallow-1000x-capability-matrix.md
61: | Tallow Search integration/proving ground | Integration/proving ground | Partial | `tallow-search/api/src/db/postgres.rs`; `tallow-search/config/site_registry.schema.json`; `tallow-search/api/src/policy/mod.rs`; `tallow-search/api/src/rout
62: | HackTheCart integration/proving ground | Integration/proving ground | Partial | `hackthecart/config/default_product_store_config.toml`; `hackthecart/schema/postgres/`; `hackthecart/pipeline_process.mjs`; `hackthecart/import/tallow/`; `hac
## system_proving: docs/mega/tallow-1000x-system-map.md
55: - Downstream proving grounds: Tallow Search for execution/platform proof and HackTheCart for strict product-data correctness proof.
338: ## Tallow Search Proving Ground
357: First proving slice:
364: ## HackTheCart Proving Ground
385: Key caution:
## docs_contract_map: docs/mega/tallow-1000x-docs-contract-map.md
104: | `tallow-search/docs/zacks_pipeline_runbook.md` | Roadmap / evidence | Documents Zacks quality gates and current gaps. | Do not run broad rollout as first proof. |
106: | `hackthecart/config/default_product_store_config.toml` | Contract | Product index and quality contract. | Excellent second-stage proof after platform route proof. |
108: ## Operating Rule
## operations_phase11_terms: docs/operations/tallow-request-plan-runner.md
3: Status: Phase 2 BLK-008 Linux/CachyOS local/mock runtime slice.
5: `scripts/run_tallow_request_plan.py` consumes `tallow.request_plan.v1` JSON directly. It is a stdlib-only Linux-native runner for local/mock verification of request-plan semantics. It does not use the legacy TL `http.batch` downgrade path.
7: This runner advances BLK-008 from producer-only request-plan generation toward runtime consumption, but it remains a bounded local/mock proof. It does not claim live external scraping, browser fallback execution, vault-backed auth, producti
12: - Local/mock-only network execution by default.
25: The runner validates the whole plan before network I/O. If unsupported semantics exist, it writes a report, exits `2`, and makes no requests.
27: Unsupported now:
38: - `extraction_schema_ref` in request plans (Phase 5 proves a separate local/mock row adapter and validator, not request-plan-runner extraction execution);
54: Local/mock execution:
76: Local/mock runtime proof:
131: This slice is runtime-verified only for local/mock HTTP request-plan semantics listed above.
## tallow_zacks_runbook: tallow-search/docs/zacks_pipeline_runbook.md
6: Production decision rule:
8: - Any gate failure is an immediate `NO-GO` until corrected and rerun.
61: - Any failure is `NO-GO`.
126: - keep `NO-GO` until both pass
234: Current reality:
259: Current reality:
290: Current reality:
320: Current reality:
347: Current reality:
374: Current reality:
408: Current reality:
435: Current reality:
460: Current reality:
461: - Router/fallback contract exists in code/docs, but no routing distribution report artifact is present from production job outputs.
## tallow_wave2: tallow-search/docs/signoff/section9_wave2_evidence.md
46: 3. Production routing-distribution evidence artifact is missing.
48: 4. Pilot rollout KPI readiness is failing on current all-sites gate.
50: 5. Quality-threshold policy alignment remains open for production sign-off (`missing_rank_pct=59.2833` passes current gate at 60, not section-2 production target 35).
## tallow_pilot_dashboard: tallow-search/docs/signoff/section9_pilot_kpi_dashboard_latest.md
5: Overall status: PASS
14: - weighted_avg_urls_per_min=0
15: - weighted_avg_records_per_min=0
26: - status=SKIPPED_NO_EXPORTS
## tallow_route_model: tallow-search/docs/route_model_dxt.md
109: - router consults live budget state
163: "route_depth": "D3",
195: - `route_depth`
220: - Production fallback ladder is enforced as `T1 -> T2 -> T3 -> T4` (`api -> static -> rendered -> browser`) with policy-based step skipping.
222: - `route_depth`
229: - `data/artifacts/<job_id>/routing_distribution_report.json`
## hack_contract_checklist: hackthecart/config/default_product_store_config.checklist.md
7: - [ ] Every product has a valid image URL
8: - [ ] Every product has the correct display name
9: - [ ] Every product has correct weight value
10: - [ ] Every product has correct quantity value
11: - [ ] Every product has correct unit (`oz`, `lb`, `ct`, `fl oz`, etc.)
12: - [ ] Every product has clean and correct ingredients text
13: - [ ] Every product has correct nutrition facts
14: - [ ] Every product has correct allergen tags
15: - [ ] Every product has correct dietary tags
16: - [ ] Every product has correct department
17: - [ ] Every product has correct category path
18: - [ ] Every product has correct brand
19: - [ ] Every product has correct UPC/GTIN when available
23: - [ ] Every product has valid `min_price_cents`
## hack_api_readme: hackthecart/api/README.md
45: DB layer is currently a stub (`src/db.rs`). Handlers return placeholder data
## hack_web_readme: hackthecart/web/README.md
3: Astro 5 + Svelte 5 frontend for HackTheCart — real grocery prices, no paid placements.
7: - **Astro 5** — static + SSR hybrid, deployed to Cloudflare
35: PriceChart.svelte        # chart island (uPlot stub)
## hack_importers_readme: hackthecart/importers/README.md
27: | `retailer_api`    | 0.95  | varies       | First-party APIs (separate importer)   |
28: | `scraped`         | 0.70  | varies       | Browser-scraped pages                  |
41: All importers expect a Postgres connection string via `--db`. Pass `--dry-run`
50: - Wikidata: queried live via SPARQL (no download)
51: - BLS CPI: queried live via API v2 (no download, no key required)
## hack_import_guidance: hackthecart/import/AGENTS.override.md
14: - Prefer small fixtures and targeted samples over full external dataset runs.
15: - Do not pull or process large upstream dumps unless the task explicitly requires it.
20: - Prefer synthetic or reduced fixtures when writing or debugging tests.
## hack_growth_claims: hackthecart/growth/CONTENT_PIPELINE.md
128: > I built HackTheCart, a grocery price tracker that pulls live data from 50+ retailers daily. Right now we're showing real grocery inflation at [X]% this week — that's [+/-Y] percentage points from BLS's last reading.
144: > HackTheCart auto-detects shrinkflation across 50,000 SKUs every week. Here are 12 new cases from the last 7 days, with photos:
159: > I built a grocery price tracker. The interesting part: it's the first production app written in Tallow, a language where GDPR compliance and post-quantum crypto are compile-time enforced.
## hack_legal_scraping: hackthecart/legal/SCRAPING_LEGAL_BASIS.md
23: 1. **Public data only.** We never log in, never bypass paywalls, never circumvent technical access controls.
24: 2. **Robots.txt respected.** Our crawler honors `Disallow` directives by default.
40: - **Tallow basis:** `.public_data`
48: - **Tallow basis:** `.api_terms` (sub-case of `.contract`)
56: - **Tallow basis:** `.public_data`
65: - **Tallow basis:** `.public_data`
73: - **Tallow basis:** `.api_terms` + `.public_data`
81: - **Tallow basis:** `.public_data`
89: - **Tallow basis:** `.public_data`
107: 1. Stop crawling that source within 24 hours.
```

### Command 4 — assigned-file status after final write

```bash
git status --short -- docs/mega/phase11-proving-grounds-10agent/agent-06-docs-status.md
```

Output:

```text
?? docs/mega/phase11-proving-grounds-10agent/agent-06-docs-status.md
```

Interpretation: scoped status shows only the assigned report path in this check.
