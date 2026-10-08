# Agent 02 — Contract / Schema / API Surface Audit

Phase: `docs-truth-continuous`  
Role: `contract-schema-api-surface-audit`  
Workspace: `/mnt/Personal/Nixe`  
Report-only boundary: wrote only this assigned report. I did not edit shared docs/source, did not run live external scraping/crawling, did not touch secrets/vault files, did not deploy/publish, and did not perform destructive actions.

## Executive verdict

Authoritative status docs are mostly conservative: the accepted evidence is **contract/local/offline/local-mock scoped**, with production/live/API readiness repeatedly deferred. However, several older contract/operations/benchmark docs still read like active production contracts or current launcher/API readiness when compared with the accepted evidence in the blocker register, capability matrix, phase execution log, docs contract map, and current `schemas/tallow/*` contract spine.

Highest-risk drift is concentrated in:

1. legacy scraper output contracts (`full-json-schema`, `output-convention`, `output-migration`, operator checklist),
2. PowerShell-era production operations docs (`incident-runbook`, `alerting-thresholds`, `retry-budget`, `no-regression-thresholds`),
3. benchmark docs that describe an official live matrix and absent live target manifest while Phase 10 only accepted local/offline fixture proof,
4. stale Phase 2 contract-spine docs that underreport later accepted schema additions and could confuse future agents about the current contract index.

## Accepted evidence boundary used for this audit

Authoritative/status baseline:

- `docs/mega/tallow-1000x-capability-matrix.md`
  - Target manifest: “Implemented for Phase 2 contract/local scope”.
  - Launch/report/artifact schemas: “Implemented for local Phase 7 proof / production partial”.
  - Extraction schema contract: “Implemented for Phase 5 local/mock scope”.
  - Compliance/privacy gates: “Implemented for Phase 9 local/no-secret proof / production deferred”.
  - Benchmarks/release gates: “Implemented for Phase 10 local/offline protocol tooling / live matrix deferred”.
- `docs/mega/tallow-1000x-blocker-register.md`
  - BLK-008/009/013/015 remain production/live deferred or human-gated.
  - BLK-019 remains open for docs truth/drift.
- `docs/mega/tallow-1000x-docs-contract-map.md`
  - `schemas/tallow/full-run.schema.json` caution: writer/schema drift observed around `schema_version`.
  - `docs/architecture/launch-report-schema.md` caution: must stay aligned with launcher output.
  - benchmark protocol local/offline artifacts are protocol/tooling proof only; official live matrix/performance claims remain gated.
- `schemas/tallow/contract-index.json`
  - Currently indexes Phase 2 plus later additions: extraction-row, extraction-row-validation-report, and compliance-gate-report schemas.

## Findings: contract/schema/API readiness overclaims or drift risks

| ID | Doc path | Risk | Why this exceeds or blurs accepted evidence | Recommended reconciliation |
| --- | --- | --- | --- | --- |
| A02-F01 | `docs/architecture/full-json-schema.md` | **High** | Line 3 says “Canonical full-run schema”; line 14 says it is “aligned to the current runtime shape”; lines 22-24 add required `schema_version`. The docs contract map explicitly warns writer/schema drift around `schema_version`, and the capability matrix scopes extraction/full-run evidence to local/mock/legacy fetch rows, not production run alignment. | Keep as an intended/legacy full-run contract, but label current status as “contract schema; producer drift around `schema_version`; not proof that all launchers emit this shape.” |
| A02-F02 | `docs/architecture/output-convention.md` and `docs/architecture/output-migration.md` | **High** | `output-convention.md` says every launch “must” create canonical launch folders and mandatory per-run `artifact_manifest.json`; `output-migration.md` says the project “now treats the launcher output layout as the canonical format.” Capability/status docs say production launch reports and broader launcher stack still do not emit all required v1 artifacts on Linux. | Add a top status note: canonical target contract only; legacy/PowerShell launchers are transitional; Phase 7 proof is local artifact-bundle proof, not full production launcher conformance. |
| A02-F03 | `docs/operations/operator-checklist.md` | **High** | Starts with “Use this checklist for every scraper batch run” and defines artifacts for `artifacts/scraper_runs/<batch_id>/` without the Phase 2/5/7/9/10 local-only boundaries. It also uses PowerShell quick checks. This can be read as an active production/live operator contract, but accepted evidence is Linux/CachyOS local/offline/local-mock with production/live deferred. | Mark as legacy/transitional batch checklist. Add a Linux/current path pointer to Phase 1 smoke, request-plan runner, Phase 7 artifact bundle, Phase 9 compliance gate, and Phase 10 local/offline benchmark docs. |
| A02-F04 | `docs/operations/incident-runbook.md` | **High** | Uses production/provider language: “Complete production outage,” provider fallback, full-scale launch resume criteria, provider status checks. No accepted phase proves production incident automation, provider fallback readiness, live scraping, or live replay. | Label as aspirational/production-runbook draft until a human-approved live/production gate exists. Explicitly state it is not evidence of live provider/API readiness. |
| A02-F05 | `docs/operations/alerting-thresholds.md`, `docs/operations/retry-budget.md`, `docs/benchmarks/no-regression-thresholds.md` | **Medium/High** | These docs say PowerShell helpers “implement” alerting/retry/release gating and mention production gating/release promotion. Phase 6/7/10 accepted only local scheduler, local metrics/dashboard, and local/offline benchmark proof; production CI/release gating remains deferred. | Classify as implemented helper / legacy PowerShell contract, not active Linux/CachyOS production API. Add non-claims: not CI-enforced release gating, not production scheduler enforcement, not live benchmark approval. |
| A02-F06 | `docs/benchmarks/benchmark-protocol.md` | **Medium** | The doc defines an official live matrix and requires `benchmarks/targets/v1-targets.json`, but that file was not found in the repo. The doc does include a good Phase 10 local/offline boundary at lines 132-163, but the missing official live manifest means official live benchmark readiness is not actually present. | Keep the live matrix as aspirational/official target protocol. Add a visible note near the top that only `1.0-local-offline` has accepted proof; official live target manifest is absent/not accepted. |
| A02-F07 | `docs/benchmarks/competitor-references.md` | **Medium** | Records external pricing/API/concurrency facts as “Last verified: 2026-04-27”. This audit did not re-scrape by instruction, and Phase 10 accepted only offline/mock Firecrawl comparison, no hosted/paid/vendor API comparison. | Mark as historical external-cost reference, not current benchmark evidence or vendor API readiness. Require explicit re-verification before use in live cost/performance claims. |
| A02-F08 | `docs/architecture/tallow-phase2-contracts.md` | **Medium drift, mostly underclaim** | Status line still says “initial contract spine”; line 22 says `contract-index.json` is an index of Phase 2 contract files, while current `contract-index.json` includes Phase 5 extraction-row schemas and Phase 9 compliance-gate-report schema. It also says artifact manifest producer status is pending, although Phase 2/7/9 local proof artifacts now exist. | Refresh to “contract spine plus later local proof additions”; preserve production/live deferred language. This is not an overclaim, but stale contract-map text can mislead future agents. |
| A02-F09 | `docs/mega/phase-autopilot-runbook.md` | **Low/Medium status drift** | “Current accepted baseline” still lists only Phases 1-3 and says the next pending phase is `phase5-extraction-rows`, while the phase execution log says Phases 3,4,5,6,7,9,10,11 are accepted and `docs-truth-continuous` is next. | Update during serial integration as status drift, not contract readiness. |
| A02-F10 | `docs/mega/MEGA_EXECUTION_BOARD.md` | **Low if classified correctly; high if treated as current truth** | This is a broad unchecked roadmap with production baseline, KPI contracts, L1-L5 contracts, CI, API versioning, and 10,000x/load-test goals. Its checkboxes are open, so it is not itself an overclaim, but it must remain classified as roadmap/aspirational. | Add or preserve a visible “historical roadmap / not current accepted capability” label in docs truth map. |

## Contract/schema surface notes

- `schemas/tallow/full-run.schema.json` is internally coherent JSON Schema, but the accepted docs warn that producers may not emit `schema_version=1.0.0`. Therefore docs should not say current runtime is fully aligned unless a producer artifact is validated.
- `schemas/tallow/artifact-manifest.schema.json` requires `schema_version=tallow.artifact_manifest.v1`, `generated_at_utc`, `files`, `redaction`, `retention`, and `replay`. Older architecture docs still show `schema_version: "1.0.0"` per-run artifact manifests, which should be clearly separated from the newer `tallow.artifact_manifest.v1` schema.
- `schemas/tallow/target-manifest-v2.schema.json` is a contract with rich fields (`body`, `graphql`, `auth_ref`, `extraction_schema_ref`, `browser_fallback`, `artifact_policy`, `compliance`, `retry`), but accepted runtime support remains local/mock and fail-closed for live/auth/browser/extraction request-plan semantics.
- `schemas/tallow/contract-index.json` is no longer purely Phase 2 despite its `generated_for_phase: phase2-contract-consolidation`; it indexes Phase 5 and Phase 9 schemas. Docs should describe it as an additive contract index.

## Exact commands and outputs recorded

### 1. Scoped preflight/status

Command:

```bash
pwd && git status --short -- docs/mega/docs-truth-reconciliation-10agent/agent-02-contract-surface.md docs/architecture docs/operations docs/benchmarks docs/mega/tallow-1000x-docs-contract-map.md docs/mega/tallow-1000x-capability-matrix.md docs/mega/tallow-1000x-blocker-register.md docs/mega/tallow-1000x-phase-execution-log.md docs/mega/tallow-1000x-system-map.md schemas/tallow configs/tallow | head -120
```

Output:

```text
/mnt/Personal/Nixe
?? configs/tallow/
?? docs/architecture/
?? docs/benchmarks/
?? docs/mega/tallow-1000x-blocker-register.md
?? docs/mega/tallow-1000x-capability-matrix.md
?? docs/mega/tallow-1000x-docs-contract-map.md
?? docs/mega/tallow-1000x-phase-execution-log.md
?? docs/mega/tallow-1000x-system-map.md
?? docs/operations/
?? schemas/tallow/
```

Interpretation: the audited doc/schema/status trees are already untracked in this worktree. I did not normalize/revert unrelated state.

### 2. Contract validator smoke

Command:

```bash
python3 scripts/validate_tallow_contracts.py --report-path /tmp/agent02-contract-validation-report.json && python3 - <<'PY'
import json
p='/tmp/agent02-contract-validation-report.json'
d=json.load(open(p))
print('passed=', d.get('passed'))
print('violations_count=', len(d.get('violations', [])))
print('contracts_checked=', len(d.get('contracts', [])) if isinstance(d.get('contracts'), list) else 'n/a')
print('checks=', sorted(d.keys()))
PY
```

Output:

```text
contract validation passed
passed= True
violations_count= 0
contracts_checked= n/a
checks= ['checked_compliance_gate_reports', 'checked_files', 'checked_stdlib_surface_manifests', 'checked_target_manifests', 'generated_at_utc', 'passed', 'schema_version', 'violations', 'violations_count']
```

Interpretation: the local targeted validator passes, but it is not a full JSON Schema validator and does not prove production producer/runtime conformance.

### 3. Schema inventory

Command:

```bash
python3 - <<'PY'
import json
from pathlib import Path
for p in sorted(Path('schemas/tallow').glob('*.json')):
    try:
        d=json.loads(p.read_text())
    except Exception as e:
        print(f'{p}: parse_error={e}')
        continue
    print(f'{p}: title={d.get("title")} schema_version={d.get("schema_version")} $id={d.get("$id")} required_count={len(d.get("required",[])) if isinstance(d.get("required"),list) else "-"}')
PY
```

Output:

```text
schemas/tallow/artifact-manifest.schema.json: title=Tallow Run Artifact Manifest schema_version=None $id=https://nixe.local/schemas/tallow/artifact-manifest.schema.json required_count=9
schemas/tallow/capability-status.schema.json: title=Tallow Capability Status Record schema_version=None $id=https://nixe.local/schemas/tallow/capability-status.schema.json required_count=11
schemas/tallow/compliance-gate-report.schema.json: title=Tallow Compliance Gate Report schema_version=None $id=https://nixe.local/schemas/tallow/compliance-gate-report.schema.json required_count=14
schemas/tallow/contract-index.json: title=None schema_version=tallow.contract_index.v1 $id=None required_count=-
schemas/tallow/error-taxonomy.schema.json: title=Tallow Canonical Error Taxonomy schema_version=None $id=https://nixe.local/schemas/tallow/error-taxonomy.schema.json required_count=2
schemas/tallow/error-taxonomy.v1.json: title=None schema_version=tallow.error_taxonomy.v1 $id=None required_count=-
schemas/tallow/extraction-row-validation-report.schema.json: title=Tallow Extraction Row Validation Report schema_version=None $id=https://nixe.local/schemas/tallow/extraction-row-validation-report.schema.json required_count=14
schemas/tallow/extraction-row.schema.json: title=Tallow Extraction Row schema_version=None $id=https://nixe.local/schemas/tallow/extraction-row.schema.json required_count=16
schemas/tallow/extraction-schema.schema.json: title=Tallow Extraction Schema schema_version=None $id=https://nixe.local/schemas/tallow/extraction-schema.schema.json required_count=5
schemas/tallow/full-run.schema.json: title=Tallow Full Run Artifact schema_version=None $id=https://nixe.local/schemas/tallow/full-run.schema.json required_count=8
schemas/tallow/target-manifest-v2.schema.json: title=Tallow Target Manifest v2 schema_version=None $id=https://nixe.local/schemas/tallow/target-manifest-v2.schema.json required_count=4
```

### 4. Targeted docs claim scan

Command:

```bash
python3 - <<'PY'
from pathlib import Path
checks={
'docs/architecture/full-json-schema.md':['Status: Canonical','aligned to the current runtime shape','schema_version'],
'docs/architecture/output-convention.md':['must include','artifact_manifest.json is mandatory','Windows-normalized'],
'docs/architecture/tallow-phase2-contracts.md':['Producer status: pending','initial contract spine','contract-index.json'],
'docs/operations/operator-checklist.md':['Use this checklist for every scraper batch run','Artifact Contract','PowerShell'],
'docs/operations/incident-runbook.md':['Complete production outage','provider','full-scale launch'],
'docs/operations/alerting-thresholds.md':['alerting is implemented','production gating'],
'docs/benchmarks/benchmark-protocol.md':['benchmarks/targets/v1-targets.json','official live benchmark matrix','human-gated'],
'docs/mega/phase-autopilot-runbook.md':['Current accepted baseline','phase5-extraction-rows','phase11-proving-grounds'],
'docs/mega/MEGA_EXECUTION_BOARD.md':['Production baseline','L1-L5','Exit Criteria'],
}
for rel, needles in checks.items():
    p=Path(rel)
    print(f'## {rel}')
    lines=p.read_text(errors='replace').splitlines()
    for i,line in enumerate(lines,1):
        for n in needles:
            if n.lower() in line.lower():
                print(f'{i}: {line.strip()}')
                break
PY
```

Output excerpt used for findings:

```text
## docs/architecture/full-json-schema.md
3: Status: Canonical full-run schema for `<pipeline>_full.json` (`schema_version=1.0.0`).
14: It is aligned to the current runtime shape:
24: - `schema_version` (`"1.0.0"`)
...
## docs/architecture/output-convention.md
63: `artifact_manifest.json` is mandatory and must include file metadata (paths, sizes, hashes, timestamps, existence flags).
67: Launch-level metadata must include:
79: Run-level metadata must include:
101: - If absolute paths are included, they must be Windows-normalized (`E:\\...`) and accompanied by relative path fields.
## docs/architecture/tallow-phase2-contracts.md
3: Status: initial contract spine for Phase 2 consolidation.
22: - `schemas/tallow/contract-index.json` — index of Phase 2 contract files.
39: - Producer status: pending; current full-run rows are fetch/probe rows, not normalized extraction rows
46: - Producer status: pending; current rows still use legacy `none|transport|server|rate_limited|auth|other`
53: - Producer status: pending; current launcher/artifact scripts do not emit this v1 shape on Linux
## docs/operations/operator-checklist.md
3: Use this checklist for every scraper batch run. Check each box as completed.
12: ## Artifact Contract (must exist after run)
75: ## Quick Verification Commands (PowerShell)
## docs/operations/incident-runbook.md
17: | `SEV-1` | Complete production outage or severe data loss risk | `>=80%` unresolved across active batch, all providers failing, run pipeline halted | Triage start in 5 min, status updates every 15 min |
114: Resume full-scale launch only when all are true:
## docs/operations/alerting-thresholds.md
3: `TSK-1104` alerting is implemented in `scripts/alert_success_drop.ps1`.
86: For tighter production gating:
## docs/benchmarks/benchmark-protocol.md
14: - Use the same target manifest file for all official runs: `benchmarks/targets/v1-targets.json`.
134: The official live benchmark matrix above remains unchanged and still requires
163: official monthly matrix execution remains a human-gated follow-up.
## docs/mega/phase-autopilot-runbook.md
22: ## Current accepted baseline
32: - `phase5-extraction-rows`
185: ### phase5-extraction-rows
215: ### phase11-proving-grounds
## docs/mega/MEGA_EXECUTION_BOARD.md
24: - [ ] [P0] Capture production baseline from current system and freeze as reference run. Owner: `<OWNER_QA_PERF>`
25: - [ ] [P0] Define L1-L5 measurable output contracts and acceptance criteria. Owner: `<OWNER_PRODUCT_UI>`
90: - [ ] Day 1-2: Finalize L1-L5 acceptance contracts and test assertions. Owner: `<OWNER_PRODUCT_UI>`
102: ## Exit Criteria
103: - [ ] L1-L5 contracts pass acceptance tests in CI.
```

### 5. Missing official live benchmark target manifest check

Tool query:

```text
search_files(pattern="v1-targets.json", target="files", path="/mnt/Personal/Nixe")
```

Output:

```json
{"total_count":0}
```

Interpretation: `docs/benchmarks/benchmark-protocol.md` references `benchmarks/targets/v1-targets.json`, but that official live target manifest was not found locally.

## Suggested serial-integration priority

1. Add explicit truth labels to F01-F06 before any future agent uses those docs as current producer/runtime/API truth.
2. Split old output schema docs into:
   - legacy launcher/full-run contract,
   - current `tallow.artifact_manifest.v1` contract,
   - Phase 7 local artifact-bundle proof,
   - future production launcher conformance target.
3. Mark production/live ops docs as runbook drafts until a human-approved live/production phase exercises them.
4. Update `tallow-phase2-contracts.md` and contract-map language to reflect the additive Phase 5/9 contract index without implying production runtime coverage.
