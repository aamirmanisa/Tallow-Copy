# Agent 06 — Docs/status consistency audit

Phase: `docs-truth-continuous`  
Role: docs/status consistency audit  
Workspace: `/mnt/Personal/Nixe`  
Assigned output: `docs/mega/docs-truth-reconciliation-10agent/agent-06-docs-status.md`

## Scope and non-actions

Audited current docs/status consistency for BLK-019, focusing on authoritative vs historical/research/aspirational labeling across `docs/**` plus `.hermes/project-memory.md` for status context.

I did **not** edit shared source/docs, run live external scraping/crawling, inspect secrets/vault/credential files, deploy/publish/release, modify remotes, perform destructive data work, use paid APIs, or do Windows support work. This assigned report is the only file I wrote.

## Bottom-line finding

The newest core status docs are broadly truthful: `docs/mega/tallow-1000x-blocker-register.md`, `docs/mega/tallow-1000x-capability-matrix.md`, `docs/mega/tallow-1000x-system-map.md`, `docs/mega/tallow-1000x-phase-execution-log.md`, and `.hermes/project-memory.md` consistently preserve the accepted boundaries through Phase 11: local/mock/offline/fixture proofs are accepted, while live external scraping, live browser launch, production crawler/fallback/extraction/compliance, real vault/secrets, paid benchmarks/APIs, deploy/release, destructive purge, production DB/search writes, all-sites/full-catalog rollout, and Windows support remain deferred/human-gated.

However, BLK-019 should remain open. The docs contract map is stale as a control plane and several high-risk docs still contain overbroad, generated, historical, or aspirational claims that future agents could misread as current evidence.

## Highest-priority reconciliation recommendations

### P0 — Refresh the docs contract map as the authoritative classification index

`docs/mega/tallow-1000x-docs-contract-map.md` is the right place to prevent stale claims from being resurrected, but its header still says:

- line 3: `Date: 2026-05-31`
- line 4: `Status: Phase 0 integrated baseline`

That is stale after accepted Phases 1, 2, 3, 4, 5, 6, 7, 9, 10, and 11. The map also says to update it when docs become authoritative/stale/superseded at line 116, but it is missing major current evidence/operator docs.

Recommended edits:

1. Update the header to current docs-truth reconciliation date/status.
2. Add an explicit “Current authoritative status packet” section naming:
   - `.hermes/project-memory.md`
   - `docs/mega/tallow-1000x-blocker-register.md`
   - `docs/mega/tallow-1000x-capability-matrix.md`
   - `docs/mega/tallow-1000x-phase-execution-log.md`
   - `docs/mega/tallow-1000x-system-map.md`
   - `docs/mega/docs-truth-reconciliation-10agent/README.md`
3. Add implemented-helper/evidence rows for current docs not in the map:
   - `docs/operations/browser-fallback-service.md` — Phase 4 local/non-live planner only.
   - `docs/operations/compliance-gate.md` — Phase 9 local/no-secret gate only.
   - `docs/operations/phase11-proving-grounds.md` — Phase 11 fixture-only proof only.
   - `docs/benchmarks/phase10-local-fixture-benchmark.md` — Phase 10 local/offline benchmark evidence only.
4. Add drift-risk rows for docs currently missing from the map:
   - `docs/TALLOW-CAPABILITIES.md`
   - `docs/getting-started.html`
   - `docs/tallow-complete-reference.html`
   - `docs/tallow-transfer-browser-guide.html`
   - `docs/transfer-reference.html`
   - `docs/mega/phase-autopilot-runbook.md`
   - `docs/codex/verification-tallowsearch-firecrawl.md`
   - `docs/codex/verification-root-hackthecart.md`
   - `docs/superpowers/plans/2026-04-18-tallow-scraper-dashboard.md`
   - `docs/superpowers/plans/2026-04-18-tallow-search-api.md`

### P0 — Add warning labels to `docs/TALLOW-CAPABILITIES.md`

This file is high-risk because it looks like a complete public reference, but it overclaims relative to the accepted status boundary.

Evidence:

- `docs/TALLOW-CAPABILITIES.md:1` — title is “Complete Capability Reference”.
- line 4 — “Single binary. 20.5 MB. Zero dependencies. 182K lines of Rust.”
- lines 12-14 — advertises `CLI Commands (70)`, `Cryptography (42+ Real Algorithms)`, `Browser Automation (270 Features)`.
- lines 72 and 89 — unqualified compiler/privacy/pass enforcement claims.
- lines 142 and 904 — Windows is treated as primary / supported despite current Linux/CachyOS-only target and Windows deferral.
- lines 184 and 239 — publish/live-view commands are presented as capability, touching release/live-browser risk areas.
- line 297 — “Every algorithm uses real cryptographic implementations”.
- lines 401 and 455-461 — browser automation / recording / HAR capabilities are advertised without the current non-live boundary.
- line 725 — “Tallow can compile itself” conflicts with current self-host prototype status in project memory.
- lines 846, 856, 921 — high numeric claims for tests/regulatory enforcement/real crypto.
- lines 860-895 — quickstart promotes PowerShell and broad commands.

Recommended edit: add a top warning block before line 1 or immediately after the title:

> **Status label:** Historical/generated capability reference and drift-risk inventory. Do not treat as current authoritative runtime, production, compliance, browser, transfer, crypto, Windows, packaging, publish, live-view, benchmark, or self-host parity evidence. Current authoritative status is the BLK-019 docs contract map plus the Phase 1-11 acceptance packets.

Then either downgrade or footnote rows that claim Windows primary, browser live recording/HAR, self-host compilation, publish/release, complete regulatory enforcement, and test totals unless verified by current gates.

### P0 — Keep `docs/MEGA_SCRAPER_ENGINE_RESEARCH.md` as research only; add a stronger top label

The contract map already flags this as `Research / drift risk`, but the file itself has no immediate warning before strong claims.

High-risk evidence:

- line 6 — “most powerful self-hosted scraping engine ever created”.
- lines 88-92 — “HackTheCart Pipeline (Proven in Production)”, “3 stores live”, and “10-100x faster”.
- lines 134, 138, 164, 196, 241 — competitor superiority and speed/cost claims.
- lines 1413-1421 — “STATUS: ALL 8 GAPS FIXED”, “ALL GAPS FIXED”, “Zero compilation errors. Zero stubs. All production-ready.”

Recommended edit: add a prominent label at the top stating it is a 2026-04-18 research/historical brainstorming document, not authoritative status, not benchmark evidence, not compliance/legal approval, and not proof of live/production readiness. Cross-link `docs/mega/tallow-1000x-docs-contract-map.md`, blocker register, capability matrix, and phase execution log.

### P1 — Reconcile `docs/plans/2026-05-31-tallow-1000x-scraper-upgrade.md` with current accepted phases

This plan remains useful, but mixed old status and future phase names can confuse agents.

Evidence:

- line 8 correctly frames production-grade as a future transformation, not current truth.
- line 10 correctly rejects universal “1000x faster” claims.
- line 37 still says local runtime/toolchain reliability is currently a blocker, including old PATH/Windows observations.
- line 151 says Phase 1 bootstrap implementation is in progress and not closed until doctor/smoke pass, but Phase 1 is now closed for Linux/CachyOS in current status docs.
- lines 201-205 list Phase 2 expected artifacts that do not match the actual accepted Phase 2 contract/local-native artifact packet.

Recommended edit: preserve as `Contract / roadmap / historical plan`, add a “Current reconciliation note” after the header, and direct implementation agents to the current blocker register/execution log for actual accepted phases. Update only status overlays; do not rewrite the whole plan unless doing a dedicated plan refresh.

### P1 — Fix stale `docs/mega/phase-autopilot-runbook.md`

This file is currently misleading relative to `.hermes/phase-autopilot.yaml` and current status docs.

Evidence:

- line 3 generated at `2026-06-12 18:39 CDT`.
- lines 30-36 say `phase5-extraction-rows` is being processed and Phase 4 is pending/backfilled.
- lines 83-96 record a cron job and `next run: 2026-06-12T18:45:11.518490-05:00`.
- lines 177-183 say Phase 4 is pending/backfilled.
- lines 257-259 recommend running Phase 3 next.

Current status evidence conflicts: `docs/mega/tallow-1000x-phase-execution-log.md:643` says Phases 3, 4, 5, 6, 7, 9, 10, and 11 are accepted and the next pending phase is `docs-truth-continuous`.

Recommended edit: either update the runbook to current state or mark it as historical/autopilot design notes and point to `.hermes/phase-autopilot.yaml` plus project memory as authoritative state.

### P1 — Label generated HTML/user-facing reference docs as generated/stale until regenerated

The docs contract map already marks `docs/browser-reference.html` and `docs/api/**` as docs-output drift risk, but more generated/user-facing HTML docs need labels.

Evidence:

- `docs/getting-started.html:153` claims standalone executables with no runtime/dependencies.
- `docs/getting-started.html:160-167` publishes Windows/Linux/macOS release download commands from `github.com/tallow-lang/tallow/releases/...`.
- `docs/getting-started.html:193` says built binaries are self-contained and require no runtime, which conflicts with the documented historical Windows `0xC0000135` runtime DLL issue and the current no-deploy/no-release boundary.
- `docs/browser-reference.html` includes live browser sharing navigation (`line 145`) and “Live Browser Sharing” section (`line 1152`) while current Phase 3/4/11 status keeps live browser/session readiness human-gated.
- `docs/api/index.html` and `docs/api/stdlib-browser.html` are tiny/generated-looking files (`53` lines each in the audit output) and remain unsuitable as current stdlib/browser surface truth without regeneration against `stdlib_surface_manifest`.

Recommended edit: add a standard generated-doc warning banner to HTML/reference docs saying they are generated/historical, may lag current runtime, and must not be used over current phase status docs or executable tests.

### P1 — Reconcile `docs/tallow-scraper-full-task-list.md` checkboxes

The task list is valuable as a roadmap but has completed boxes that now overstate accepted status.

Evidence:

- line 5 says scope is a production-grade engine.
- lines 102-107 mark benchmark corpus/protocol/baseline/monthly/no-regression tasks complete, but Phase 10 only accepted local/offline fixture protocol tooling and explicitly deferred live matrix/performance claims.
- lines 118-122 leave production compliance/vault/redaction/retention/report items open, which is correct and should be preserved.
- line 131 still has Windows/Linux CI matrix as an open task, which is correct for active Linux-only scope.
- line 134 marks “one command for production run with config file input” complete, which can be overread as production runner readiness.

Recommended edit: label this file as `Roadmap / checkbox ledger / drift risk`. Add a top note that `[x]` means task-list bookkeeping, not current accepted capability, unless the checkbox cites a Phase acceptance packet.

### P2 — Split legacy PowerShell operations docs from current Linux-native proofs

Many operation docs have already been improved with Linux/CachyOS status blocks. Remaining risk is mostly around older artifact-contract language and PowerShell examples.

Examples:

- `docs/operations/operator-checklist.md:3` says “every scraper batch run” but its artifact contract at lines 12-18 is the legacy fixed PowerShell launcher shape, not the current canonical Phase 2/5/7/9/10/11 artifact-manifest proof chain.
- `docs/operations/operator-checklist.md:75` labels quick verification commands as PowerShell.
- `docs/operations/quickstart.md:24-26` correctly labels PowerShell presets as legacy helpers; keep that pattern.
- `docs/operations/queue-dispatcher.md:3-18` correctly labels the Phase 6 Linux-native scheduler proof and non-claims; use this as the model for other operations docs.

Recommended edit: update operator checklist title/intro to “Legacy fixed-launcher operator checklist” or add a current Linux-native Phase 2+ preflight section. Do not mark legacy batch artifacts as the universal artifact contract.

### P2 — Add historical labels to `docs/codex/**` and `docs/superpowers/**` plans

These are useful historical process/evidence docs but not active product/runtime truth.

Evidence:

- `docs/codex/verification-tallowsearch-firecrawl.md:3` says verified from `E:\Nixe` on Windows/Codex.
- lines 5 and 12 clarify it only covered instruction resolution and no product tests, but the file is not in the contract map.
- `docs/superpowers/plans/2026-04-18-tallow-scraper-dashboard.md` and `docs/superpowers/plans/2026-04-18-tallow-search-api.md` appear high in keyword scans for production/ready/1000x-style wording.

Recommended edit: add contract-map rows classifying `docs/codex/**` as historical tool/process evidence and `docs/superpowers/**` as historical plans/specs unless explicitly reconciled.

## Authoritative/current docs that should be preserved

These are consistent with current status and should remain authoritative or implemented-helper evidence after normal header/date maintenance:

- `docs/mega/docs-truth-reconciliation-10agent/README.md` — current phase boundary.
- `docs/mega/tallow-1000x-blocker-register.md` — current blocker truth; BLK-019 open at line 77.
- `docs/mega/tallow-1000x-capability-matrix.md` — good local/proof/deferred phrasing for Phase 10/11 rows at lines 58-62.
- `docs/mega/tallow-1000x-phase-execution-log.md` — good Phase 11 and docs-truth handoff at lines 603-644, but header `Last integrated` line 4 should be updated after docs-truth final integration.
- `.hermes/project-memory.md` — current handoff lines 631-648 correctly identify `docs-truth-continuous` as next and list accepted phases.
- `docs/operations/compliance-gate.md` — clear Phase 9 local/no-secret proof and non-claims.
- `docs/operations/phase11-proving-grounds.md` — clear fixture-only proof and non-claims.
- `docs/operations/queue-dispatcher.md` — clear Phase 6 local/mock proof and non-claims.
- `docs/browser-specs.md` — already has a strong Phase 4 warning at line 3, but still needs either narrower inline caveats around cross-platform/stealth/runtime claims or stronger “capability map, not acceptance evidence” wording in the contract map.

## Suggested classification labels for final integration

Use consistent front-matter or warning blocks:

- `Authoritative status`: current blocker register, capability matrix, execution log, system map, project memory, docs-truth README.
- `Contract`: schemas and architecture docs that implementation should satisfy; must cite accepted phase scope.
- `Implemented helper`: current scripts/operator docs with local/mock/non-live/no-secret/non-claims explicit.
- `Evidence`: phase final reports/artifact docs/benchmark monthly reports; historical unless rerun.
- `Roadmap / plan`: plans and task lists; checkboxes are not proof.
- `Research / aspirational`: competitive research, superpowers plans, design briefs.
- `Generated / stale docs output`: HTML/API docs; not current unless regenerated from current contracts/manifests.
- `Historical tooling/process`: Codex verification docs, old Windows/PowerShell troubleshooting.
- `Drift risk`: docs with overbroad production/live/performance/compliance/Windows/publish claims.

## Commands run and exact outputs

### Command 1 — preflight and assigned report state

```bash
python3 - <<'PY'
from pathlib import Path
root=Path('/mnt/Personal/Nixe')
print('cwd=', Path.cwd(), sep='')
print('assigned_report_exists=', (root/'docs/mega/docs-truth-reconciliation-10agent/agent-06-docs-status.md').exists(), sep='')
print('docs_md_count=', sum(1 for _ in (root/'docs').rglob('*.md')), sep='')
PY
```

Output:

```text
cwd=/mnt/Personal/Nixe
assigned_report_exists=False
docs_md_count=301
```

### Command 2 — high-risk keyword inventory excluding phase-agent report dirs

```bash
python3 - <<'PY'
from pathlib import Path
root=Path('/mnt/Personal/Nixe')
terms=['production-ready','production ready','production readiness','all gaps fixed','all gaps','1000x','10,000x','release ready','launch-ready','live external','live browser','Firecrawl','Windows','PowerShell','complete','completed']
skip_parts={'phase0-agent-reports','phase1-finalization-10agent','phase2-contract-reports','phase2-producer-migration-10agent','phase2-request-plan-runtime-10agent','phase2-completion-10agent','phase3-browser-contracts-10agent','phase4-browser-fallback-service-10agent','phase5-extraction-rows-10agent','phase6-adaptive-scheduler-10agent','phase7-artifacts-replay-observability-10agent','phase9-compliance-vault-retention-10agent','phase10-benchmarks-firecrawl-10agent','phase11-proving-grounds-10agent','docs-truth-reconciliation-10agent'}
hits=[]
for p in sorted((root/'docs').rglob('*')):
    if p.is_file() and p.suffix.lower() in {'.md','.html'}:
        rel=p.relative_to(root)
        if any(part in skip_parts for part in rel.parts):
            continue
        text=p.read_text(errors='replace')
        low=text.lower()
        count=sum(low.count(t.lower()) for t in terms)
        if count:
            title=next((line.strip() for line in text.splitlines() if line.strip()), '')[:80]
            hits.append((count,str(rel),title))
print('non_phase_docs_with_keyword_hits=', len(hits), sep='')
for count,rel,title in sorted(hits, reverse=True)[:50]:
    print(f'{count:3d} {rel} :: {title}')
PY
```

Output:

```text
non_phase_docs_with_keyword_hits=109
 85 docs/mega/tallow-1000x-phase-execution-log.md :: # Tallow 1000x Phase Execution Log
 79 docs/mega/tallow-1000x-blocker-register.md :: # Tallow 1000x Blocker Register
 61 docs/superpowers/plans/2026-04-18-tallow-scraper-dashboard.md :: # Tallow Scraper Dashboard — Implementation Plan
 55 docs/mega/tallow-1000x-system-map.md :: # Tallow 1000x System Map
 46 docs/superpowers/plans/2026-04-18-tallow-search-api.md :: # Tallow Search Engine — API Backend Plan
 38 docs/plans/2026-05-12-tallow-ultrafast-copy-tool.md :: # Tallow Ultrafast Copy Tool Implementation Plan
 35 docs/plans/2026-05-12-tallow-copy-tauri-app.md :: # Tallow Copy Tauri App Implementation Plan
 33 docs/mega/tallow-1000x-capability-matrix.md :: # Tallow 1000x Capability Matrix
 32 docs/MEGA_SCRAPER_ENGINE_RESEARCH.md :: # TALLOW MEGA SCRAPER ENGINE — Full Research Briefing
 29 docs/codex/verification-tallowsearch-firecrawl.md :: # Codex Instruction Chain Verification: `tallow-search` and Firecrawl API
 28 docs/plans/2026-05-31-tallow-1000x-scraper-upgrade.md :: # Tallow 1000x-Class Scraper Upgrade Plan
 27 docs/operations/tallow-runtime-bootstrap.md :: # Tallow Runtime Bootstrap
 27 docs/operations/queue-dispatcher.md :: # Queue Dispatcher
 25 docs/benchmarks/phase10-local-fixture-benchmark.md :: # Phase 10 Local Fixture Benchmark
 23 docs/password-manager-research.md :: # Password Manager Deep Research: Bitwarden, KeePassXC, Passbolt
 22 docs/browser-reference.html :: <!DOCTYPE html>
 19 docs/codex/maintenance-commands.md :: ﻿# Maintenance Commands
 17 docs/mega/phase-autopilot-runbook.md :: # Nixe/Tallow Phase Autopilot Runbook
 17 docs/browser-specs.md :: # Tallow Browser System — Capability Specification
 16 docs/superpowers/plans/2026-04-06-hackthecart-search-engine.md :: # HackTheCart Search Engine Implementation Plan
 16 docs/mega/tallow-1000x-docs-contract-map.md :: # Tallow 1000x Docs Contract Map
 15 docs/transfer-reference.html :: <!DOCTYPE html>
 15 docs/tallow-complete-reference.html :: <!DOCTYPE html>
 15 docs/benchmarks/benchmark-protocol.md :: # Benchmark Protocol
 15 docs/TALLOW-CAPABILITIES.md :: # TALLOW v0.4.0 — Complete Capability Reference
 13 docs/operations/tallow-doctor.md :: # Tallow Doctor
 12 docs/operations/quickstart.md :: # Tallow Scraper Operator Quickstart
 12 docs/codex/verification-root-hackthecart.md :: # Codex CLI Verification: `E:\Nixe` and `E:\Nixe\hackthecart`
 11 docs/tallow-transfer-browser-guide.html :: <!DOCTYPE html>
 11 docs/operations/release-bootstrap-checklist.md :: # Release Bootstrap Checklist
 11 docs/compiler_parser_perf.md :: # Compiler/Parser Performance Harness
 11 docs/benchmarks/copy-benchmark-protocol.md :: # Tallow Copy Engine Benchmark Protocol
 10 docs/mockups/tallow-scraper-dashboard.html :: <!DOCTYPE html>
 10 docs/getting-started.html :: <!DOCTYPE html>
  9 docs/superpowers/specs/2026-04-06-hackthecart-search-engine-design.md :: # HackTheCart Search Engine — Design Spec
  9 docs/codex/full-workspace-optimization-phase1-2026-05-10.md :: # Full Workspace Optimization - Phase 1
  8 docs/qa/launcher-integration-tests.md :: ﻿# Launcher Integration Tests (TSK-1502)
  8 docs/operations/manifest-injection.md :: # Manifest Injection for Run-Local TL Scripts
  8 docs/benchmarks/monthly-report-2026-04.md :: # Monthly Benchmark Report - 2026-04
  8 docs/architecture/artifact-bundle.md :: # Artifact Bundle Specification
  7 docs/operations/target-policy.md :: # Target Policy
  7 docs/operations/failure-replay.md :: # Failure Replay Tool
  7 docs/mega/phase1-blk020-fix-report.md :: # Phase 1 BLK-020 Fix Report
  6 docs/superpowers/specs/2026-04-04-browser-gaps-tor-distributed-iouring-design.md :: # Browser System Gaps, Tor, Distributed Pool & io_uring — Design Spec
  6 docs/operations/domain-dashboard.md :: # Domain Dashboard
  6 docs/codex/workspace-optimization.md :: # Codex Workspace Optimization
  6 docs/architecture/ndjson-export.md :: # NDJSON Export (`TSK-1003`)
  5 docs/tallow-scraper-full-task-list.md :: # Tallow Scraper Full Task List
  5 docs/plans/2026-05-12-tallow-copy-tauri-app-design.md :: # Tallow Copy Tauri App Design
  5 docs/operations/phase1-smoke-ladder.md :: # Phase 1 Smoke Ladder
```

### Command 3 — contract-map coverage check for high-risk/current docs

```bash
python3 - <<'PY'
from pathlib import Path
root=Path('/mnt/Personal/Nixe')
contract=(root/'docs/mega/tallow-1000x-docs-contract-map.md').read_text(errors='replace')
candidates=[
'docs/TALLOW-CAPABILITIES.md',
'docs/getting-started.html',
'docs/tallow-complete-reference.html',
'docs/tallow-transfer-browser-guide.html',
'docs/transfer-reference.html',
'docs/operations/browser-fallback-service.md',
'docs/operations/compliance-gate.md',
'docs/operations/phase11-proving-grounds.md',
'docs/mega/phase-autopilot-runbook.md',
'docs/mega/release-readiness.md',
'docs/codex/verification-tallowsearch-firecrawl.md',
'docs/codex/verification-root-hackthecart.md',
'docs/superpowers/plans/2026-04-18-tallow-scraper-dashboard.md',
'docs/superpowers/plans/2026-04-18-tallow-search-api.md',
]
for rel in candidates:
    p=root/rel
    print(f'{rel}: exists={p.exists()} in_contract_map={rel in contract}')
PY
```

Output:

```text
docs/TALLOW-CAPABILITIES.md: exists=True in_contract_map=False
docs/getting-started.html: exists=True in_contract_map=False
docs/tallow-complete-reference.html: exists=True in_contract_map=False
docs/tallow-transfer-browser-guide.html: exists=True in_contract_map=False
docs/transfer-reference.html: exists=True in_contract_map=False
docs/operations/browser-fallback-service.md: exists=True in_contract_map=False
docs/operations/compliance-gate.md: exists=True in_contract_map=False
docs/operations/phase11-proving-grounds.md: exists=True in_contract_map=False
docs/mega/phase-autopilot-runbook.md: exists=True in_contract_map=False
docs/mega/release-readiness.md: exists=True in_contract_map=True
docs/codex/verification-tallowsearch-firecrawl.md: exists=True in_contract_map=False
docs/codex/verification-root-hackthecart.md: exists=True in_contract_map=False
docs/superpowers/plans/2026-04-18-tallow-scraper-dashboard.md: exists=True in_contract_map=False
docs/superpowers/plans/2026-04-18-tallow-search-api.md: exists=True in_contract_map=False
```

### Command 4 — focused line-reference extraction for priority docs

```bash
python3 - <<'PY'
from pathlib import Path
root=Path('/mnt/Personal/Nixe')
checks = {
'authority_map_header': ('docs/mega/tallow-1000x-docs-contract-map.md',[1,3,4,8,34,57,78,79,80,81,108,116]),
'autopilot_runbook_stale': ('docs/mega/phase-autopilot-runbook.md',[3,22,30,32,34,36,83,85,89,91,112,114,167,177,179,221,257,259]),
'execution_log_current': ('docs/mega/tallow-1000x-phase-execution-log.md',[4,12,18,92,93,94,603,637,639,643,644]),
'capability_reference_claims': ('docs/TALLOW-CAPABILITIES.md',[1,4,11,12,13,14,142,184,239,295,297,401,455,457,461,725,846,856,860,864,904,919,921]),
'browser_specs_boundary_and_claims': ('docs/browser-specs.md',[1,3,56,88,90,91,94,95,127,132,142]),
'mega_research_claims': ('docs/MEGA_SCRAPER_ENGINE_RESEARCH.md',[1,5,6,33,37,88,90,92,118,124,134,138,164,224,241,1413,1417,1421]),
'task_list_claims': ('docs/tallow-scraper-full-task-list.md',[1,3,5,7,8,21,78,101,102,103,104,105,106,107,117,118,119,120,121,122,131,134,141,145,147]),
'release_readiness_minimal': ('docs/mega/release-readiness.md',[1,3,5,16]),
'operator_checklist_legacy': ('docs/operations/operator-checklist.md',[1,3,12,13,21,25,75]),
}
for name,(rel,lines) in checks.items():
    p=root/rel
    print(f'## {name} :: {rel}')
    text=p.read_text(errors='replace').splitlines()
    for n in lines:
        if 1 <= n <= len(text):
            print(f'{n}: {text[n-1]}')
    print()
PY
```

Output was used for the line references above. Notable exact lines included:

```text
## authority_map_header :: docs/mega/tallow-1000x-docs-contract-map.md
3: Date: 2026-05-31
4: Status: Phase 0 integrated baseline
78: | `docs/browser-specs.md` | Research / spec / drift risk | Rich description of browser CLI and subsystem behavior. | Some features, such as CDP pipe transport, appear overclaimed relative to source. |
79: | `docs/MEGA_SCRAPER_ENGINE_RESEARCH.md` | Research / drift risk | Valuable architecture and comparison research. | Contains contradictory "gaps" and "all gaps fixed" style claims; verify before using. |
116: 5. Update this map when a document becomes authoritative, stale, or superseded.

## autopilot_runbook_stale :: docs/mega/phase-autopilot-runbook.md
30: The next pending phase in the autopilot manifest is currently being processed:
32: - `phase5-extraction-rows`
179: Status: pending/backfilled after Aamir asked what happened to Phase 4. This is the explicit browser fallback service phase that was previously partially folded into Phase 3.
259: Let cron run `phase3-browser-contracts` at the next scheduled tick, or manually run job `4453b1d5af88` if you want Phase 3 to start immediately.

## execution_log_current :: docs/mega/tallow-1000x-phase-execution-log.md
637: - Gate result: Phase 11 is accepted for fixture-only Tallow Search route-mix proof and fixture-only HackTheCart import contract proof. This does not claim live external scraping/crawling, production DB/search-index writes, all-sites/full-catalog rollout, production Tallow Search readiness, production HackTheCart import readiness, real secrets/vault readiness, legal/compliance approval, deploy/release readiness, paid benchmark/API readiness, or Windows support.
643: 3. Move to exactly one pending Phase Autopilot phase from `.hermes/phase-autopilot.yaml` on the next tick. As of this checkpoint Phases 3, 4, 5, 6, 7, 9, 10, and 11 are accepted; the next `pending` phase is `docs-truth-continuous` unless the manifest changes before the next run.

## capability_reference_claims :: docs/TALLOW-CAPABILITIES.md
1: # TALLOW v0.4.0 — Complete Capability Reference
4: > Single binary. 20.5 MB. Zero dependencies. 182K lines of Rust.
142: | x86-64 Windows | Primary |
184: | `tallow publish` | Publish package to registry |
239: | `tallow live-view` | Share live browser session for remote viewing |
297: Every algorithm uses **real cryptographic implementations** — zero simulations, zero BLAKE3 fakes.
401: ## 4. Browser Automation (270 Features)
725: Tallow can compile itself. The self-hosted compiler is 9,798 lines of Tallow:
846: | **Tests passing** | 4,633+ |
904: | **OS** | Windows 10/11 x64 (primary), Linux x64/ARM64, macOS ARM64 |

## mega_research_claims :: docs/MEGA_SCRAPER_ENGINE_RESEARCH.md
6: > **Purpose**: Foundation for building the most powerful self-hosted scraping engine ever created
88: ### 1.3 HackTheCart Pipeline (Proven in Production)
90: - **3 stores live**: H-E-B (44K products), Kroger (4.5K), Target (23K in progress)
92: - **TurboCrawler**: HTTP-first + browser fallback (10-100x faster on static pages)
241: **Bright Data charges $5-17/GB for what this engine does for $0.**
1413: > **STATUS: ALL 8 GAPS FIXED.** See Section 15 below.
1417: ## 15. IMPLEMENTATION REPORT — ALL GAPS FIXED
1421: > **Result**: 15,500+ lines of new code across 56 files. Zero compilation errors. Zero stubs. All production-ready.
```

## Files created or modified by this agent

- Created: `docs/mega/docs-truth-reconciliation-10agent/agent-06-docs-status.md`

No other files were modified.
