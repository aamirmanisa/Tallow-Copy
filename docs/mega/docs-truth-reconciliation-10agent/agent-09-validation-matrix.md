# Agent 09 — docs-truth-continuous validation matrix

Phase: `docs-truth-continuous` — Docs truth reconciliation and aspirational-claim cleanup  
Role: report-only validation matrix  
Workspace: `/mnt/Personal/Nixe`  
Assigned output: `docs/mega/docs-truth-reconciliation-10agent/agent-09-validation-matrix.md`  
Write scope used: this file only

## Executive verdict

This phase is **not yet acceptable** at the time of this Agent 09 report. Only the phase `README.md` existed before I wrote this file, BLK-019 remains open, and high-risk docs still contain unlabeled or under-labeled aspirational/research claims.

The final integration can pass only if it produces a docs-only reconciliation packet that:

1. Preserves the report-only file boundary for Agents 01-09.
2. Labels or rewrites stale/aspirational docs so they cannot be mistaken for verified capability.
3. Keeps the contract/status map synchronized with verified Phase 1-11 evidence.
4. Updates allowed status docs without claiming new runtime, live scraper, benchmark, compliance, deploy, production, paid API, or Windows readiness.
5. Records exact local commands and outputs for final QA.

## Scope guard / non-actions

I did **not** edit shared docs, source code, artifacts, status ledgers, `.hermes/project-memory.md`, `.hermes/phase-autopilot.yaml`, secrets, vault files, credentials, deployment config, remote services, or generated runtime data. I did not run live scraping/crawling, paid APIs, deploy/publish/release commands, destructive migrations/deletes/purges, or Windows support work.

One scope note: the phase README lists `.hermes/phase-autopilot.yaml` among possible shared status updates after QA, but the delegated task context narrows later integration scope to `docs/**` and `.hermes/project-memory.md`. This matrix therefore treats `.hermes/phase-autopilot.yaml` as **read-only / not updated** unless the parent explicitly expands scope.

## Evidence inspected

Read/search tooling inspected these key files:

- Phase instructions: `docs/mega/docs-truth-reconciliation-10agent/README.md`.
- Contract/status ledgers:
  - `docs/mega/tallow-1000x-blocker-register.md`
  - `docs/mega/tallow-1000x-docs-contract-map.md`
  - `docs/mega/tallow-1000x-capability-matrix.md`
  - `docs/mega/tallow-1000x-phase-execution-log.md`
  - `docs/mega/tallow-1000x-system-map.md`
  - `.hermes/project-memory.md`
- Known drift-risk docs:
  - `docs/MEGA_SCRAPER_ENGINE_RESEARCH.md`
  - `docs/browser-specs.md`
  - `docs/tallow-scraper-full-task-list.md`
- Prior validation-matrix format reference: `docs/mega/phase11-proving-grounds-10agent/agent-09-validation-matrix.md`.

Observed facts:

- BLK-019 is still `Open` in `docs/mega/tallow-1000x-blocker-register.md`.
- `docs/mega/tallow-1000x-docs-contract-map.md` exists and has Contract, Implemented Helper, Roadmap, Research/Spec, Benchmark, External/Proving-Ground, and Operating Rule sections.
- `docs/mega/tallow-1000x-phase-execution-log.md` and `.hermes/project-memory.md` both identify `docs-truth-continuous` as the next phase after Phase 11.
- The current phase directory initially contained only `README.md`; Agent 09's report was absent before this write.
- `docs/MEGA_SCRAPER_ENGINE_RESEARCH.md`, `docs/browser-specs.md`, and `docs/tallow-scraper-full-task-list.md` had no early `Status:` header in the scanned first 500 characters; the research doc contains claims such as `all gaps fixed`, `Proven in Production`, and `production-ready`.

## Commands run and outputs observed

### Probe 1 — phase report/status-doc presence and BLK-019 marker

Command:

```bash
python3 - <<'PY'
from pathlib import Path
root = Path.cwd()
phase_dir = root / 'docs/mega/docs-truth-reconciliation-10agent'
print(f'pwd={root}')
print(f'phase_dir_exists={phase_dir.exists()}')
expected = ['README.md'] + [f'agent-{i:02d}-{name}.md' for i, name in [
    (1,'current-state'), (2,'contract-surface'), (3,'runtime-implementation'),
    (4,'test-plan'), (5,'compliance-security'), (6,'docs-status'),
    (7,'artifacts-observability'), (8,'integration-design'), (9,'validation-matrix')
]] + ['final-independent-qa-report.md', 'final-integration-report.md']
for name in expected:
    p = phase_dir / name
    print(f'{name}: exists={p.exists()} size={p.stat().st_size if p.exists() else 0}')
for rel, needles in {
    'docs/mega/tallow-1000x-blocker-register.md': ['BLK-019', '| BLK-019 | P2 | Docs truth |', '| Open |'],
    'docs/mega/tallow-1000x-docs-contract-map.md': ['## Contract Docs', '## Research And Spec Docs', 'Operating Rule'],
    'docs/mega/tallow-1000x-capability-matrix.md': ['## Required Evidence Rule', 'Phase 11 controlled local proof', 'production/live deferred'],
    'docs/mega/tallow-1000x-phase-execution-log.md': ['docs-truth-continuous', 'Phase 11 is accepted', 'Next integration steps'],
    '.hermes/project-memory.md': ['docs-truth-continuous', 'Current handoff', 'Do not claim live external scraping'],
}.items():
    text = (root / rel).read_text(errors='replace')
    print(f'{rel}: exists=True lines={text.count(chr(10))+1}')
    for needle in needles:
        print(f'  contains {needle!r}: {needle in text}')
PY

git status --short -- docs/mega/docs-truth-reconciliation-10agent docs/mega/tallow-1000x-blocker-register.md docs/mega/tallow-1000x-docs-contract-map.md docs/mega/tallow-1000x-capability-matrix.md docs/mega/tallow-1000x-phase-execution-log.md .hermes/project-memory.md
```

Workdir: `/mnt/Personal/Nixe`  
Exit code: `0`

Output:

```text
pwd=/mnt/Personal/Nixe
phase_dir_exists=True
README.md: exists=True size=3641
agent-01-current-state.md: exists=False size=0
agent-02-contract-surface.md: exists=False size=0
agent-03-runtime-implementation.md: exists=False size=0
agent-04-test-plan.md: exists=False size=0
agent-05-compliance-security.md: exists=False size=0
agent-06-docs-status.md: exists=False size=0
agent-07-artifacts-observability.md: exists=False size=0
agent-08-integration-design.md: exists=False size=0
agent-09-validation-matrix.md: exists=False size=0
final-independent-qa-report.md: exists=False size=0
final-integration-report.md: exists=False size=0
docs/mega/tallow-1000x-blocker-register.md: exists=True lines=111
  contains 'BLK-019': True
  contains '| BLK-019 | P2 | Docs truth |': True
  contains '| Open |': True
docs/mega/tallow-1000x-docs-contract-map.md: exists=True lines=118
  contains '## Contract Docs': True
  contains '## Research And Spec Docs': True
  contains 'Operating Rule': True
docs/mega/tallow-1000x-capability-matrix.md: exists=True lines=68
  contains '## Required Evidence Rule': True
  contains 'Phase 11 controlled local proof': True
  contains 'production/live deferred': False
docs/mega/tallow-1000x-phase-execution-log.md: exists=True lines=645
  contains 'docs-truth-continuous': True
  contains 'Phase 11 is accepted': True
  contains 'Next integration steps': True
.hermes/project-memory.md: exists=True lines=650
  contains 'docs-truth-continuous': True
  contains 'Current handoff': True
  contains 'Do not claim live external scraping': True
?? .hermes/project-memory.md
?? docs/mega/docs-truth-reconciliation-10agent/
?? docs/mega/tallow-1000x-blocker-register.md
?? docs/mega/tallow-1000x-capability-matrix.md
?? docs/mega/tallow-1000x-docs-contract-map.md
?? docs/mega/tallow-1000x-phase-execution-log.md
```

Interpretation:

- The current phase was only bootstrapped; final acceptance files were not present yet.
- BLK-019 is present and open.
- The status docs are untracked in this dirty worktree; final QA must distinguish pre-existing untracked/dirty status docs from phase edits.
- The capability matrix contains Phase 11 evidence but not the exact phrase `production/live deferred`; final truth checks should use semantic non-claims rather than one hard-coded phrase.

### Probe 2 — high-risk claim scan over markdown docs

Command:

```bash
python3 - <<'PY'
from pathlib import Path
import re
root = Path.cwd()
patterns = [
    ('all_gaps_fixed', re.compile(r'all\s+gaps\s+(?:fixed|closed)', re.I)),
    ('production_ready', re.compile(r'production[- ]ready|production readiness|ready for production', re.I)),
    ('live_rollout', re.compile(r'all[- ]sites|full[- ]catalog|broad rollout|live external scraping|live scraping|live browser launch', re.I)),
    ('performance_superiority', re.compile(r'\b(?:10x|50x|100x|1000x)\b|performance superiority|faster than|beats it|fundamentally superior', re.I)),
    ('windows_claim', re.compile(r'Windows support|PowerShell support|Windows setup|Windows release', re.I)),
]
skip_parts = {'docs-truth-reconciliation-10agent'}
files = [p for p in (root/'docs').rglob('*.md') if not any(part in skip_parts for part in p.parts)]
print(f'scanned_markdown_files={len(files)}')
for name, rx in patterns:
    hits = []
    for p in files:
        text = p.read_text(errors='replace')
        count = len(rx.findall(text))
        if count:
            hits.append((count, p.relative_to(root).as_posix()))
    hits.sort(key=lambda x:(-x[0], x[1]))
    print(f'{name}: files={len(hits)} hits={sum(c for c,_ in hits)}')
    for count, rel in hits[:8]:
        print(f'  {rel}: {count}')
for rel in ['docs/MEGA_SCRAPER_ENGINE_RESEARCH.md','docs/browser-specs.md','docs/tallow-scraper-full-task-list.md']:
    p = root / rel
    text = p.read_text(errors='replace')
    print(f'{rel}: lines={text.count(chr(10))+1} has_status_header={"Status:" in text[:500]}')
    for phrase in ['all gaps fixed', 'Proven in Production', 'CDP pipe', 'production-ready', '1000x']:
        print(f'  phrase {phrase!r}: {phrase.lower() in text.lower()}')
PY
```

Workdir: `/mnt/Personal/Nixe`  
Exit code: `0`

Output:

```text
scanned_markdown_files=300
all_gaps_fixed: files=2 hits=2
  docs/MEGA_SCRAPER_ENGINE_RESEARCH.md: 1
  docs/mega/tallow-1000x-docs-contract-map.md: 1
production_ready: files=45 hits=101
  docs/MEGA_SCRAPER_ENGINE_RESEARCH.md: 15
  docs/mega/phase3-browser-contracts-10agent/agent-05-compliance-security.md: 7
  docs/mega/phase3-browser-contracts-10agent/agent-06-docs-status.md: 7
  docs/mega/phase2-request-plan-runtime-10agent/agent-10-qa-status-boundary.md: 5
  docs/mega/phase4-browser-fallback-service-10agent/agent-06-docs-status.md: 5
  docs/mega/phase3-browser-contracts-10agent/agent-07-artifacts-observability.md: 4
  docs/mega/phase9-compliance-vault-retention-10agent/agent-06-docs-status.md: 4
  docs/mega/phase2-completion-10agent/agent-10-status-boundary.md: 3
live_rollout: files=133 hits=531
  docs/mega/phase4-browser-fallback-service-10agent/agent-06-docs-status.md: 34
  docs/mega/phase9-compliance-vault-retention-10agent/agent-06-docs-status.md: 33
  docs/mega/phase3-browser-contracts-10agent/agent-06-docs-status.md: 26
  docs/mega/phase11-proving-grounds-10agent/agent-06-docs-status.md: 23
  docs/mega/tallow-1000x-phase-execution-log.md: 17
  docs/mega/phase3-browser-contracts-10agent/agent-05-compliance-security.md: 14
  docs/mega/phase11-proving-grounds-10agent/agent-01-current-state.md: 12
  docs/mega/tallow-1000x-blocker-register.md: 10
performance_superiority: files=100 hits=833
  docs/mega/phase6-adaptive-scheduler-10agent/agent-06-docs-status.md: 46
  docs/mega/phase9-compliance-vault-retention-10agent/agent-06-docs-status.md: 44
  docs/mega/phase7-artifacts-replay-observability-10agent/agent-06-docs-status.md: 38
  docs/mega/phase5-extraction-rows-10agent/agent-06-docs-status.md: 37
  docs/mega/phase0-agent-reports/agent-10-integration-report.md: 32
  docs/mega/phase1-finalization-10agent/agent-04-blocker-register-consistency.md: 32
  docs/mega/phase10-benchmarks-firecrawl-10agent/agent-06-docs-status.md: 29
  docs/mega/phase2-request-plan-runtime-10agent/agent-10-qa-status-boundary.md: 29
windows_claim: files=104 hits=234
  docs/mega/phase4-browser-fallback-service-10agent/agent-06-docs-status.md: 13
  docs/mega/phase9-compliance-vault-retention-10agent/agent-06-docs-status.md: 13
  docs/mega/tallow-1000x-phase-execution-log.md: 12
  docs/mega/phase3-browser-contracts-10agent/agent-06-docs-status.md: 9
  docs/mega/tallow-1000x-blocker-register.md: 9
  docs/mega/phase1-finalization-10agent/agent-04-blocker-register-consistency.md: 7
  docs/mega/phase7-artifacts-replay-observability-10agent/agent-05-compliance-security.md: 7
  docs/operations/tallow-runtime-bootstrap.md: 6
docs/MEGA_SCRAPER_ENGINE_RESEARCH.md: lines=2064 has_status_header=False
  phrase 'all gaps fixed': True
  phrase 'Proven in Production': True
  phrase 'CDP pipe': False
  phrase 'production-ready': True
  phrase '1000x': False
docs/browser-specs.md: lines=1780 has_status_header=False
  phrase 'all gaps fixed': False
  phrase 'Proven in Production': False
  phrase 'CDP pipe': True
  phrase 'production-ready': False
  phrase '1000x': True
docs/tallow-scraper-full-task-list.md: lines=156 has_status_header=False
  phrase 'all gaps fixed': False
  phrase 'Proven in Production': False
  phrase 'CDP pipe': False
  phrase 'production-ready': False
  phrase '1000x': False
```

Interpretation:

- Keyword hits are not automatically failures because many accepted phase reports use these phrases as explicit non-claims. Final QA must classify context, not just count strings.
- The targeted drift-risk docs still need visible status/labelling treatment if they remain in authoritative docs navigation.
- The most important final check is that authoritative/operator/status docs do not present research or historical claims as current verified capability.

## Required gate matrix

Legend: **PASS** = required for phase acceptance; **BLOCKED** = acceptance blocker until fixed or explicitly deferred; **WARN** = acceptable only with documented rationale; **N/A** = not claimable in this phase.

| ID | Gate | Command / check | Expected output for acceptance | Current disposition from Agent 09 |
|---|---|---|---|---|
| G1 | Scope/write boundary | `git diff --name-only -- docs .hermes/project-memory.md` plus `git status --short -- docs/mega/docs-truth-reconciliation-10agent` | Agents 01-09 changed only their assigned report files. Serial integration, if any, changed only `docs/**` and `.hermes/project-memory.md` per delegated scope. | **BLOCKED until final**; only README and Agent 09 report exist in this directory now. |
| G2 | Required report files | Python existence check over `agent-01` through `agent-09`, `final-integration-report.md`, `final-independent-qa-report.md`, and `README.md` | All required reports exist and are non-empty. Final QA runs after serial integration only. | **BLOCKED now**; Probe 1 showed all agent/final files absent before this report. |
| G3 | BLK-019 handled truthfully | Inspect `docs/mega/tallow-1000x-blocker-register.md` for BLK-019 row and final phase status note | BLK-019 remains open/continuous unless final QA explicitly approves a bounded closure/reclassification; evidence says contract map must be maintained. | **OPEN**; Probe 1 confirmed BLK-019 is present and `Open`. |
| G4 | Contract map maintained | Inspect `docs/mega/tallow-1000x-docs-contract-map.md` | Map includes authoritative docs, research/aspirational docs, stale/historical docs, benchmark evidence, external/vendored baselines, and operating rule. New/changed classifications cite evidence. | Existing map present, but needs Phase 11/current docs reconciliation and possibly status-date update. |
| G5 | High-risk docs labeled | Targeted read of `docs/MEGA_SCRAPER_ENGINE_RESEARCH.md`, `docs/browser-specs.md`, `docs/tallow-scraper-full-task-list.md`, generated API/reference docs, transfer/browser guides | Each high-risk doc has a visible top-level status banner or section: authoritative / historical / research / aspirational / drift-risk. Research docs must say not to treat claims as current verified capability. | **BLOCKED now** for at least the three targeted docs: scan showed no early `Status:` header. |
| G6 | Aspirational claim cleanup | Run high-risk keyword/context scan, then manually classify hits in authoritative docs | No authoritative/operator/status doc asserts unverified production readiness, live scraping, live browser, benchmark superiority, real vault/secrets, deploy/release, paid API, all-sites/full-catalog rollout, or Windows support. Historical/research docs are explicitly labeled. | **BLOCKED until cleanup**; scan found many hits and research docs with unlabeled overclaims. |
| G7 | Status docs consistency | Read `tallow-1000x-blocker-register.md`, `tallow-1000x-capability-matrix.md`, `tallow-1000x-phase-execution-log.md`, `tallow-1000x-system-map.md`, `.hermes/project-memory.md` | All status docs agree on accepted Phase 1-11 scope and current `docs-truth-continuous` status; no status doc promotes this docs phase into runtime capability. | Mostly aligned before phase; final docs phase status not yet integrated. |
| G8 | Artifact/report existence references | Python path-existence check for every local path cited by the docs truth phase final reports and status docs, excluding historical/deleted/explicitly external/vendored paths | Existing local path references resolve, or the text explicitly marks the reference as historical, external, vendored, deferred, or deleted. | Not run globally by Agent 09; required for final QA. |
| G9 | Non-claims present | Read final integration/QA and edited high-risk docs | Explicit non-claims are present for: no new runtime, no production/live scraper readiness, no live browser launch, no live external scraping/crawling, no screenshots/HAR/DOM capture claims, no real vault/secrets, no production compliance/legal approval, no benchmarks/performance superiority, no deploy/release, no paid API, no Windows support. | Must be proven after integration. |
| G10 | No forbidden side effects | Review command log plus git status; verify no modified secret/vault/env/deploy/remote files | No secret/vault/credential files touched; no deploy/publish/release/remote modifications; no destructive operations; no live crawling/scraping; no paid APIs; no Windows support work. | Agent 09 complied; final integration must prove same. |
| G11 | Final independent QA | `docs/mega/docs-truth-reconciliation-10agent/final-independent-qa-report.md` | QA records exact commands, workdirs, outputs, dirty-worktree boundary, pass/fail verdict, and any unresolved BLK-019 follow-up. | **BLOCKED now**; final QA file absent before this report. |

## Docs truth check matrix

| Truth area | Required check | Suggested command / method | Expected pass condition |
|---|---|---|---|
| Authoritative docs list | Ensure each authoritative doc in `tallow-1000x-docs-contract-map.md` still exists and reflects current Phase 1-11 evidence. | Python parse/existence check for backticked local paths in the contract map, then manual review of each authoritative row. | All current authoritative docs exist; stale paths are marked historical/deferred/external. |
| Research/aspirational docs | `docs/MEGA_SCRAPER_ENGINE_RESEARCH.md`, `docs/browser-specs.md`, and similar docs must not read as current verified truth. | Targeted read plus keyword scan for `all gaps fixed`, `Proven in Production`, `production-ready`, `1000x`, `CDP pipe`, `all-sites`, `full-catalog`. | Docs have top-level status banners and claim boundaries; overclaims are rewritten or explicitly labeled research/historical. |
| Browser claims | Verify CDP pipe and browser fallback wording matches Phase 3/4: WebSocket source exists; pipe unsupported/fail-closed; local planner only; no live fallback readiness. | Search/read `docs/browser-specs.md`, `docs/operations/browser-fallback-service.md`, `docs/mega/tallow-1000x-system-map.md`. | No doc implies pipe transport works or live browser fallback is production-ready. |
| Extraction claims | Verify Phase 5 remains local/mock only. | Read `docs/qa/row-validation.md`, `docs/operations/tallow-request-plan-runner.md`, status docs. | No doc claims live production extraction, external dataset support, or live DOM/browser extraction from Phase 5 evidence. |
| Scheduler/observability claims | Verify Phase 6/7 remain local proofs only. | Read `docs/operations/queue-dispatcher.md`, `docs/operations/failure-replay.md`, `docs/operations/run-metrics.md`, `docs/operations/domain-dashboard.md`. | No production queue, live replay, incident automation, or production dashboard readiness claims. |
| Compliance/vault claims | Verify Phase 9 remains local/no-secret only. | Read `docs/operations/compliance-gate.md`, `docs/operations/target-policy.md`, status docs. | No real vault, secret resolution, production compliance/legal approval, or destructive retention purge claims. |
| Benchmark/Firecrawl claims | Verify Phase 10 remains local/offline/mock. | Read `docs/benchmarks/benchmark-protocol.md`, `docs/benchmarks/phase10-local-fixture-benchmark.md`, benchmark evidence docs. | No live benchmark, paid API, Firecrawl service readiness, large matrix, or performance superiority claim. |
| Proving-ground claims | Verify Phase 11 remains fixture-only. | Read `docs/operations/phase11-proving-grounds.md`, status docs, Phase 11 final reports. | No live/all-sites/full-catalog rollout, production DB/search-index writes, or production import/readiness claim. |
| Windows scope | Verify current target remains Linux/CachyOS. | Search/read Windows sections in operator docs and status docs. | Windows content is legacy/deferred/non-target unless explicitly requested. |
| Generated HTML/reference docs | Verify generated docs do not outrank current status docs. | Read/search `docs/api/*.html`, `docs/browser-reference.html`, transfer guides if modified. | Generated/reference docs are either current or explicitly marked generated/stale/drift-risk where necessary. |

## Status doc update matrix for serial integration

Agents 01-09 should not perform these updates. The serial integrator should update only if final evidence supports the change.

| File | Required final state | Acceptance notes |
|---|---|---|
| `docs/mega/tallow-1000x-docs-contract-map.md` | Updated classifications and cautions for authoritative, implemented-helper, roadmap, research/aspirational, evidence, drift-risk, benchmark, external/proving-ground docs. | This is the primary BLK-019 maintenance artifact. |
| `docs/mega/tallow-1000x-blocker-register.md` | BLK-019 row truthfully reflects the result: likely `Open / Continuous guard maintained` unless final QA approves bounded closure. | Do not erase BLK-019 if ongoing drift monitoring remains required. |
| `docs/mega/tallow-1000x-capability-matrix.md` | No capability status is promoted by docs-only work. Rows may cite doc cleanup as reduced drift risk only. | Docs cleanup is not runtime evidence. |
| `docs/mega/tallow-1000x-phase-execution-log.md` | Adds a `docs-truth-continuous` phase entry with reports produced, docs touched, checks run, and non-claims. | Must preserve dirty-worktree caution. |
| `docs/mega/tallow-1000x-system-map.md` | Updates doc-truth/current-problem sections only if durable architecture/status wording changed. | Avoid broad rewrites unrelated to docs truth. |
| `.hermes/project-memory.md` | Adds concise handoff/status checkpoint for docs-truth phase and next steps. | Allowed by delegated scope; do not edit other `.hermes` files from this phase unless parent expands scope. |
| `docs/mega/docs-truth-reconciliation-10agent/final-integration-report.md` | Describes serial reconciliation, files changed, exact commands/outputs, and unresolved issues. | Required before final QA. |
| `docs/mega/docs-truth-reconciliation-10agent/final-independent-qa-report.md` | Independent QA verdict after serial integration and gates pass. | Required acceptance artifact. |

## Artifact/report file existence gate

Minimum required phase report files after the 10-agent sweep and integration:

```text
docs/mega/docs-truth-reconciliation-10agent/README.md
docs/mega/docs-truth-reconciliation-10agent/agent-01-current-state.md
docs/mega/docs-truth-reconciliation-10agent/agent-02-contract-surface.md
docs/mega/docs-truth-reconciliation-10agent/agent-03-runtime-implementation.md
docs/mega/docs-truth-reconciliation-10agent/agent-04-test-plan.md
docs/mega/docs-truth-reconciliation-10agent/agent-05-compliance-security.md
docs/mega/docs-truth-reconciliation-10agent/agent-06-docs-status.md
docs/mega/docs-truth-reconciliation-10agent/agent-07-artifacts-observability.md
docs/mega/docs-truth-reconciliation-10agent/agent-08-integration-design.md
docs/mega/docs-truth-reconciliation-10agent/agent-09-validation-matrix.md
docs/mega/docs-truth-reconciliation-10agent/final-integration-report.md
docs/mega/docs-truth-reconciliation-10agent/final-independent-qa-report.md
```

Suggested final existence command:

```bash
python3 - <<'PY'
from pathlib import Path
root = Path('/mnt/Personal/Nixe')
phase_dir = root / 'docs/mega/docs-truth-reconciliation-10agent'
required = [
    'README.md',
    'agent-01-current-state.md',
    'agent-02-contract-surface.md',
    'agent-03-runtime-implementation.md',
    'agent-04-test-plan.md',
    'agent-05-compliance-security.md',
    'agent-06-docs-status.md',
    'agent-07-artifacts-observability.md',
    'agent-08-integration-design.md',
    'agent-09-validation-matrix.md',
    'final-integration-report.md',
    'final-independent-qa-report.md',
]
missing = []
empty = []
for name in required:
    p = phase_dir / name
    if not p.exists():
        missing.append(name)
    elif p.stat().st_size == 0:
        empty.append(name)
print(f'missing={missing}')
print(f'empty={empty}')
if missing or empty:
    raise SystemExit(1)
print('docs-truth report files present')
PY
```

Expected passing output:

```text
missing=[]
empty=[]
docs-truth report files present
```

## Suggested final QA command bundle

These are read-only or docs-scope checks suitable for final independent QA after integration. They intentionally avoid live external crawling, secrets, paid APIs, deploys, destructive operations, and Windows work.

### 1. Dirty-worktree scoped diff

```bash
git status --short -- docs .hermes/project-memory.md
git diff --name-only -- docs .hermes/project-memory.md
```

Expected:

- Only intended docs-truth phase reports, reconciled docs, allowed status docs, and `.hermes/project-memory.md` appear as phase changes.
- No source, secrets, vault, credential, deploy, artifact data rewrite, or unrelated path is modified by this phase.

### 2. Report existence gate

Use the existence command in the previous section.

Expected: `docs-truth report files present` and exit `0`.

### 3. Contract/status marker gate

```bash
python3 - <<'PY'
from pathlib import Path
root = Path('/mnt/Personal/Nixe')
checks = {
    'docs/mega/tallow-1000x-blocker-register.md': ['BLK-019', 'Docs truth'],
    'docs/mega/tallow-1000x-docs-contract-map.md': ['## Contract Docs', '## Research And Spec Docs', '## Operating Rule'],
    'docs/mega/tallow-1000x-capability-matrix.md': ['## Required Evidence Rule'],
    'docs/mega/tallow-1000x-phase-execution-log.md': ['docs-truth-continuous'],
    '.hermes/project-memory.md': ['docs-truth-continuous'],
}
for rel, needles in checks.items():
    text = (root / rel).read_text(errors='replace')
    for needle in needles:
        assert needle in text, (rel, needle)
print('status docs truth markers present')
PY
```

Expected passing output:

```text
status docs truth markers present
```

### 4. High-risk doc banner gate

```bash
python3 - <<'PY'
from pathlib import Path
root = Path('/mnt/Personal/Nixe')
required = [
    'docs/MEGA_SCRAPER_ENGINE_RESEARCH.md',
    'docs/browser-specs.md',
    'docs/tallow-scraper-full-task-list.md',
]
missing = []
for rel in required:
    text = (root / rel).read_text(errors='replace')[:1200].lower()
    if not any(token in text for token in ['status:', 'classification:', 'historical', 'research', 'aspirational', 'drift risk']):
        missing.append(rel)
print(f'missing_truth_banner={missing}')
if missing:
    raise SystemExit(1)
print('high-risk docs have truth labels')
PY
```

Expected passing output:

```text
missing_truth_banner=[]
high-risk docs have truth labels
```

### 5. Forbidden claim context gate

```bash
python3 - <<'PY'
from pathlib import Path
import re
root = Path('/mnt/Personal/Nixe')
# Review authoritative/status/operator docs, not historical agent reports.
paths = [
    root/'docs/mega/tallow-1000x-blocker-register.md',
    root/'docs/mega/tallow-1000x-capability-matrix.md',
    root/'docs/mega/tallow-1000x-docs-contract-map.md',
    root/'docs/mega/tallow-1000x-phase-execution-log.md',
    root/'docs/mega/tallow-1000x-system-map.md',
]
paths += sorted((root/'docs/operations').glob('*.md'))
paths += sorted((root/'docs/benchmarks').glob('*.md'))
patterns = {
    'production/live readiness': re.compile(r'production[- ]ready|production readiness|live external scraping|live scraping|live browser launch|all[- ]sites|full[- ]catalog', re.I),
    'benchmark superiority': re.compile(r'performance superiority|faster than|beats it|fundamentally superior', re.I),
    'windows readiness': re.compile(r'Windows support|PowerShell support', re.I),
}
# This gate prints hits for human review; final QA must fail any hit that is not an explicit non-claim, deferred status, or historical/reference note.
for label, rx in patterns.items():
    print(f'[{label}]')
    for p in paths:
        text = p.read_text(errors='replace')
        count = len(rx.findall(text))
        if count:
            print(f'{p.relative_to(root)}: {count}')
print('forbidden claim context scan complete; manually verify every hit is a non-claim/deferred/historical context')
PY
```

Expected acceptance condition:

- Command exits `0`.
- Final QA records the printed hit list.
- Every hit is manually classified as explicit non-claim, deferred/human-gated scope, or historical/reference text.
- Any active authoritative overclaim blocks acceptance.

### 6. Local path reference sanity for edited docs

```bash
python3 - <<'PY'
from pathlib import Path
import re
root = Path('/mnt/Personal/Nixe')
# Replace this list with final edited docs from git diff.
edited = [
    'docs/mega/tallow-1000x-docs-contract-map.md',
    'docs/mega/tallow-1000x-blocker-register.md',
    'docs/mega/tallow-1000x-capability-matrix.md',
    'docs/mega/tallow-1000x-phase-execution-log.md',
    'docs/mega/tallow-1000x-system-map.md',
]
missing = []
for rel in edited:
    p = root / rel
    if not p.exists():
        continue
    text = p.read_text(errors='replace')
    for match in re.findall(r'`([^`]+)`', text):
        candidate = match.strip()
        if not candidate or candidate.startswith(('-', '--', 'http:', 'https:', '/', '$')):
            continue
        if any(ch in candidate for ch in [' ', '*', '|', '\n']):
            continue
        if candidate.startswith(('docs/', 'schemas/', 'configs/', 'scripts/', 'tests/', 'artifacts/', 'src/', 'stdlib/', 'tallow-search/', 'hackthecart/', '.hermes/')):
            if not (root / candidate).exists():
                missing.append((rel, candidate))
print(f'missing_local_path_refs={missing[:50]}')
if missing:
    raise SystemExit(1)
print('edited-doc local path refs resolve')
PY
```

Expected passing output:

```text
missing_local_path_refs=[]
edited-doc local path refs resolve
```

## Stop rules

Do not accept the phase if any of these occur:

- Any required report file is missing or empty.
- Agents 01-09 edited anything other than their assigned report files.
- Final integration edits outside `docs/**` and `.hermes/project-memory.md` without explicit parent authorization.
- BLK-019/status docs imply a docs-only reconciliation created new runtime capability.
- `docs/MEGA_SCRAPER_ENGINE_RESEARCH.md` or other research docs still read as current authoritative implementation truth.
- Browser docs claim CDP pipe support, live browser fallback readiness, screenshots/HAR/DOM capture readiness, or credentialed session readiness beyond accepted Phase 3/4 local/fail-closed evidence.
- Benchmark docs claim live benchmark results, paid API comparison, Firecrawl service readiness, or performance superiority from Phase 10 local/offline fixtures.
- Compliance docs claim real vault/secret integration, legal approval, production compliance readiness, or destructive retention purge capability from Phase 9 local/no-secret proof.
- Phase 11 docs claim live/all-sites/full-catalog rollout, production DB/search-index writes, or production import readiness from fixture-only proofs.
- Any command requires live external scraping/crawling, secrets, paid APIs, deploy/publish/release, destructive operations, remote modifications, or Windows support work.

## Final acceptance matrix

| Acceptance item | Required evidence | Pass condition | Current status |
|---|---|---|---|
| Phase report packet | All Agent 01-09 reports plus final integration/QA reports | Files exist, non-empty, and respect assigned boundaries | **Incomplete now**; Agent 09 report created by this file only. |
| Contract map maintenance | Updated `tallow-1000x-docs-contract-map.md` | Every high-risk doc has a current class/caution; operating rule preserved | Existing map present; update required. |
| BLK-019 handling | Updated blocker row/status note | Open/continuous or closed/reclassified only with final QA rationale; no silent disappearance | Open now. |
| High-risk doc labels | Status banners / classification labels in drift-risk docs | Research/aspirational/historical docs cannot be mistaken for verified capability | Targeted docs currently lack early status headers. |
| Status doc consistency | Blocker register, capability matrix, execution log, system map, project memory | All agree on Phase 1-11 accepted scope and docs-truth status | Pre-phase status mostly aligned; docs-truth not integrated yet. |
| Non-claims | Final reports and edited docs | No new runtime/live/production/compliance/benchmark/deploy/paid/Windows claims | Must be verified after integration. |
| Dirty-worktree safety | `git status`/`git diff` scoped evidence | Only intended docs/project-memory changes; no unrelated reversions | Dirty baseline exists; final must record scope. |
| Final QA | `final-independent-qa-report.md` | Records exact commands/outputs and PASS verdict, or explicit blockers | Not present yet. |

## Bottom line for parent/integration agent

Treat this as a **docs truth / claim hygiene** phase, not an implementation phase. The highest-value closure slice is to update the docs contract map and add explicit truth labels to drift-risk docs such as `docs/MEGA_SCRAPER_ENGINE_RESEARCH.md`, `docs/browser-specs.md`, and `docs/tallow-scraper-full-task-list.md`, then synchronize the status ledgers without promoting any new capability. Final QA should fail active authoritative overclaims, not mere keyword presence in historical reports or explicit non-claims.
