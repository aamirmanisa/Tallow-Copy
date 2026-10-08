# Agent 08 — integration design: smallest BLK-019 closure slice

Role: `integration-design-smallest-closure-slice`  
Phase: `docs-truth-continuous`  
Workspace: `/mnt/Personal/Nixe`  
Scope: report-only; no shared source/docs edits except this assigned report.

## Executive recommendation

Close BLK-019 with a **narrow docs-only truth-label baseline**, not a broad rewrite.

The smallest serial integration slice should:

1. Add explicit truth labels to the few direct-read docs most likely to resurrect stale claims.
2. Refresh `docs/mega/tallow-1000x-docs-contract-map.md` as the authoritative classification map.
3. Update the blocker register / execution log / project memory to record that BLK-019 is closed for the current truth-label baseline and must remain a continuous maintenance gate.
4. Run doc-only scope and label-presence gates; avoid live scraping, external crawling, source changes, deploys, secrets, Windows support work, and paid APIs.

Do **not** try to prove new runtime capability in this phase. The closure claim should be: **docs are labeled and mapped against already accepted evidence**, not that any new browser, benchmark, compliance, production, or Windows capability exists.

## Current state found

- `docs/mega/docs-truth-reconciliation-10agent/README.md` defines BLK-019 as open and restricts Agents 01-09 to report-only files.
- `docs/mega/tallow-1000x-docs-contract-map.md` already exists and is the right control point, but it still has Phase 0 wording and a stale `docs/browser-specs.md` caution focused on CDP pipe overclaiming even though current `docs/browser-specs.md` has corrected pipe wording and a Phase 4 non-claim banner.
- `docs/browser-specs.md` already has a strong top-of-file Phase 4 verification banner, but lower sections still contain broad feature-count/product-language claims; it needs map caution refresh more than a rewrite.
- `docs/MEGA_SCRAPER_ENGINE_RESEARCH.md`, `docs/TALLOW-CAPABILITIES.md`, and `docs/tallow-scraper-full-task-list.md` are the highest-risk direct-read Markdown docs because their headings/status lines do not clearly say “historical/research/roadmap/drift-risk” before broad capability, production, benchmark, Windows, anti-bot, and task-completion claims.
- Generated/reference HTML docs are drift-risk docs output. For this smallest closure slice, classify them in the map rather than hand-editing generated HTML unless final QA demands visible direct-reader banners.

## Proposed serial patch set

### Patch 1 — update the authoritative docs contract map

File:

- `docs/mega/tallow-1000x-docs-contract-map.md`

Exact changes:

- Update header metadata:
  - `Date: 2026-06-13`
  - `Status: Docs truth reconciliation baseline / continuous maintenance map`
- Add a short “Authoritative status order” section near the top:
  1. executable source/tests/scripts and generated proof artifacts for observed behavior;
  2. accepted phase final integration + final QA reports for scope boundaries;
  3. `docs/mega/tallow-1000x-capability-matrix.md`, blocker register, system map, phase log, and `.hermes/project-memory.md` for current status;
  4. operation/architecture docs for intended contracts;
  5. roadmap/research/generated docs only after reconciliation through this map.
- Extend the classification legend with explicit labels:
  - `Authoritative status`
  - `Historical roadmap`
  - `Aspirational / marketing reference`
  - `Generated docs output`
  - `Direct-reader label required`
- Update `docs/browser-specs.md` row:
  - Current class: `Research / spec / drift risk / direct-reader label present`
  - Current caution: pipe wording is now corrected as unsupported/fail-closed; remaining risk is broad feature-count, cross-platform, stealth, live browser/session/HAR/screenshot, distributed-pool, and Appendix/table claims if excerpted without the Phase 4 banner.
- Add or refresh rows for:
  - `docs/TALLOW-CAPABILITIES.md` — `Aspirational / marketing reference / drift risk / direct-reader label required`; caution: broad v0.4 capabilities, Windows/cross-platform, live-view, browser automation, crypto/compliance, and CLI-count claims are not current verified status unless matched by matrix/evidence.
  - `docs/tallow-scraper-full-task-list.md` — `Historical roadmap / task ledger / drift risk / direct-reader label required`; caution: checked boxes are not proof; Phase 2-11 accepted local scopes supersede broad production/benchmark task claims.
  - `docs/MEGA_SCRAPER_ENGINE_RESEARCH.md` — `Historical research / aspirational / drift risk / direct-reader label required`; caution: contains “arsenal”, anti-bot/DPI, production/HackTheCart, competitor, and “all gaps fixed” style claims; use only as research input.
  - `docs/browser-reference.html`, `docs/tallow-transfer-browser-guide.html`, `docs/transfer-reference.html`, `docs/api/index.html`, `docs/api/stdlib-browser.html` — `Generated docs output / drift risk`; caution: generated/reference output may lag stdlib/runtime/browser facade status; never use as current capability status without map + matrix + accepted phase evidence.
- Add a “Maintenance gate” section with the exact doc-only validation commands from this report.

### Patch 2 — add direct truth labels to the three highest-risk Markdown docs

Files:

- `docs/MEGA_SCRAPER_ENGINE_RESEARCH.md`
- `docs/TALLOW-CAPABILITIES.md`
- `docs/tallow-scraper-full-task-list.md`

Add a top-of-file blockquote immediately after the H1/title metadata.

Recommended text for `docs/MEGA_SCRAPER_ENGINE_RESEARCH.md`:

```md
> **Docs truth label (2026-06-13): Historical research / aspirational / drift-risk.** This briefing is not authoritative current implementation status and must not be used to claim production/live scraper, benchmark, anti-bot/DPI, credential/vault, compliance, Windows, or Firecrawl parity readiness. Treat it as research input only. Current verified status lives in `docs/mega/tallow-1000x-docs-contract-map.md`, `docs/mega/tallow-1000x-capability-matrix.md`, `docs/mega/tallow-1000x-blocker-register.md`, accepted phase final QA reports, and `.hermes/project-memory.md`.
```

Recommended text for `docs/TALLOW-CAPABILITIES.md`:

```md
> **Docs truth label (2026-06-13): Aspirational capability reference / drift-risk.** This document is not a verified current capability matrix. Broad CLI counts, Windows/cross-platform support, live browser/session features, transfer/browser integration, crypto/compliance, benchmark, and production-readiness claims must be checked against `docs/mega/tallow-1000x-capability-matrix.md`, `docs/mega/tallow-1000x-blocker-register.md`, accepted phase final QA reports, and executable tests before use.
```

Recommended text for `docs/tallow-scraper-full-task-list.md`:

```md
> **Docs truth label (2026-06-13): Historical roadmap / task ledger / drift-risk.** Checked boxes are not proof of current implementation or production readiness. Use this as historical planning context only; current phase status and non-claims are governed by `docs/mega/tallow-1000x-docs-contract-map.md`, `docs/mega/tallow-1000x-capability-matrix.md`, `docs/mega/tallow-1000x-blocker-register.md`, accepted phase final QA reports, and `.hermes/project-memory.md`.
```

Do not rewrite the bodies in this closure slice; the point is to prevent future agents from treating old claims as authoritative.

### Patch 3 — minimally strengthen `docs/browser-specs.md` without broad rewrite

File:

- `docs/browser-specs.md`

The current Phase 4 banner is already good. The smallest optional edit is to add one sentence to the existing banner or immediately after it:

```md
> Lower feature inventory sections remain a design/capability map and are not per-feature proof; when a lower section conflicts with accepted phase reports, the accepted phase reports and docs contract map win.
```

This is optional if the map row is updated, but recommended because this file is frequently read directly.

### Patch 4 — record BLK-019 closure boundary in status docs

Files:

- `docs/mega/tallow-1000x-blocker-register.md`
- `docs/mega/tallow-1000x-phase-execution-log.md`
- `docs/mega/tallow-1000x-capability-matrix.md`
- `.hermes/project-memory.md`

Exact changes:

1. `docs/mega/tallow-1000x-blocker-register.md`
   - Add a short “Docs Truth Status” section near the phase status sections.
   - Update BLK-019 row only after Patches 1-3 and gates pass:
     - Evidence: direct labels added to `docs/MEGA_SCRAPER_ENGINE_RESEARCH.md`, `docs/TALLOW-CAPABILITIES.md`, `docs/tallow-scraper-full-task-list.md`; `docs/browser-specs.md` already has / now has a direct Phase 4 non-claim banner; `docs/mega/tallow-1000x-docs-contract-map.md` updated with authoritative order, generated-doc classification, and maintenance gates.
     - Next action: keep map maintained on every phase that changes capability status.
     - Status: `Closed for current docs-truth baseline / Continuous maintenance`.
2. `docs/mega/tallow-1000x-phase-execution-log.md`
   - Add a `docs-truth-continuous` entry listing files patched and doc gates run.
3. `docs/mega/tallow-1000x-capability-matrix.md`
   - Add one row for “Docs truth / authority map” with status `Implemented for current baseline / continuous maintenance`, evidence pointing to the map and labels, and upgrade need “keep updated when accepted phase status changes.”
4. `.hermes/project-memory.md`
   - Add a checkpoint that docs truth reconciliation closed BLK-019 for the current baseline, with the same non-claims: no new runtime/live/production/benchmark/compliance/Windows readiness.
   - Update current handoff to keep docs map + project memory synchronized.

### Files intentionally not patched in the smallest closure slice

- No source files.
- No schemas/scripts/tests/artifacts.
- No secrets/vault/credential files.
- No generated HTML direct edits unless final QA requires visible banners in generated outputs. The smallest closure labels generated/reference HTML via the authoritative map because hand-editing generated docs is likely to drift again.
- No Windows support docs beyond marking Windows claims non-target/deferred in labels/maps.

## Proposed gates after serial integration

Run from `/mnt/Personal/Nixe`.

### Gate A — scope enforcement

```bash
git diff --name-only -- docs .hermes/project-memory.md | sort
```

Expected: only the serial integration files above plus final integration/QA reports for this phase. No `src/**`, `scripts/**`, `schemas/**`, `configs/**`, artifacts, secrets, deploy, or remote-service files.

### Gate B — whitespace / patch sanity

```bash
git diff --check -- docs .hermes/project-memory.md
```

Expected: exit `0`, no output.

### Gate C — direct label presence

```bash
python3 - <<'PY'
from pathlib import Path
required = {
    Path('docs/MEGA_SCRAPER_ENGINE_RESEARCH.md'): ['Docs truth label', 'Historical research', 'drift-risk'],
    Path('docs/TALLOW-CAPABILITIES.md'): ['Docs truth label', 'Aspirational capability reference', 'drift-risk'],
    Path('docs/tallow-scraper-full-task-list.md'): ['Docs truth label', 'Historical roadmap', 'Checked boxes are not proof'],
    Path('docs/browser-specs.md'): ['Phase 4 verification status', 'not a production readiness claim'],
}
failed = []
for path, needles in required.items():
    text = path.read_text(errors='replace')[:2000]
    missing = [needle for needle in needles if needle not in text]
    if missing:
        failed.append((str(path), missing))
if failed:
    for path, missing in failed:
        print(f'MISSING {path}: {missing}')
    raise SystemExit(1)
print('docs truth labels present')
PY
```

Expected:

```text
docs truth labels present
```

### Gate D — map coverage

```bash
python3 - <<'PY'
from pathlib import Path
text = Path('docs/mega/tallow-1000x-docs-contract-map.md').read_text(errors='replace')
required = [
    'Authoritative status order',
    'docs/MEGA_SCRAPER_ENGINE_RESEARCH.md',
    'docs/TALLOW-CAPABILITIES.md',
    'docs/tallow-scraper-full-task-list.md',
    'docs/browser-specs.md',
    'docs/browser-reference.html',
    'docs/tallow-transfer-browser-guide.html',
    'docs/transfer-reference.html',
    'docs/api/index.html',
    'docs/api/stdlib-browser.html',
    'Generated docs output',
    'Maintenance gate',
]
missing = [needle for needle in required if needle not in text]
if missing:
    print('missing map coverage:', missing)
    raise SystemExit(1)
print('docs contract map coverage present')
PY
```

Expected:

```text
docs contract map coverage present
```

### Gate E — BLK-019 status boundary

```bash
python3 - <<'PY'
from pathlib import Path
checks = {
    'docs/mega/tallow-1000x-blocker-register.md': ['BLK-019', 'Closed for current docs-truth baseline', 'Continuous maintenance'],
    'docs/mega/tallow-1000x-phase-execution-log.md': ['docs-truth-continuous', 'BLK-019'],
    'docs/mega/tallow-1000x-capability-matrix.md': ['Docs truth', 'tallow-1000x-docs-contract-map.md'],
    '.hermes/project-memory.md': ['docs truth', 'BLK-019'],
}
failed = []
for path, needles in checks.items():
    text = Path(path).read_text(errors='replace')
    missing = [needle for needle in needles if needle not in text]
    if missing:
        failed.append((path, missing))
if failed:
    for path, missing in failed:
        print(f'MISSING {path}: {missing}')
    raise SystemExit(1)
print('BLK-019 status boundary present')
PY
```

Expected:

```text
BLK-019 status boundary present
```

### Gate F — optional reduced runtime smoke

Because this phase is doc-only, this is optional. Run it only if the phase lead wants to preserve the usual regression rhythm:

```bash
python3 scripts/phase1_smoke_ladder.py --skip-build --skip-targeted-tests
```

Expected from recent project memory: `pass=14 warn=0 fail=0`. This command may update smoke artifacts, so it is not necessary for the smallest report-only/docs closure unless final QA requires it.

## Reconnaissance commands and outputs

### Command 1 — workspace and scoped dirty state

```bash
pwd && git status --short -- docs/mega/docs-truth-reconciliation-10agent docs/mega/tallow-1000x-docs-contract-map.md docs/mega/tallow-1000x-blocker-register.md docs/mega/tallow-1000x-capability-matrix.md docs/mega/tallow-1000x-phase-execution-log.md docs/mega/tallow-1000x-system-map.md .hermes/project-memory.md docs/browser-specs.md docs/MEGA_SCRAPER_ENGINE_RESEARCH.md docs/TALLOW-CAPABILITIES.md docs/tallow-scraper-full-task-list.md docs/operations/troubleshooting.md docs/transfer-reference.html docs/tallow-transfer-browser-guide.html docs/browser-reference.html docs/api/index.html docs/api/stdlib-browser.html
```

Output:

```text
/mnt/Personal/Nixe
 M docs/TALLOW-CAPABILITIES.md
 M docs/browser-specs.md
 M docs/tallow-transfer-browser-guide.html
 M docs/transfer-reference.html
?? .hermes/project-memory.md
?? docs/MEGA_SCRAPER_ENGINE_RESEARCH.md
?? docs/mega/docs-truth-reconciliation-10agent/
?? docs/mega/tallow-1000x-blocker-register.md
?? docs/mega/tallow-1000x-capability-matrix.md
?? docs/mega/tallow-1000x-docs-contract-map.md
?? docs/mega/tallow-1000x-phase-execution-log.md
?? docs/mega/tallow-1000x-system-map.md
?? docs/operations/troubleshooting.md
?? docs/tallow-scraper-full-task-list.md
```

Interpretation: worktree is intentionally dirty; integration must be additive and scoped. Do not revert unrelated edits.

### Command 2 — existing current-phase reports

```bash
python3 - <<'PY'
from pathlib import Path
report_dir=Path('docs/mega/docs-truth-reconciliation-10agent')
reports=sorted(p.name for p in report_dir.glob('agent-*.md'))
print('existing_agent_reports=' + (','.join(reports) if reports else 'none'))
PY
```

Output:

```text
existing_agent_reports=none
```

Interpretation: at Agent 08 reconnaissance time, no other current-phase agent reports had landed yet.

### Command 3 — high-risk doc status/risky-hit sampling

```bash
python3 - <<'PY'
from pathlib import Path
paths = [
'docs/mega/tallow-1000x-docs-contract-map.md',
'docs/mega/tallow-1000x-blocker-register.md',
'docs/browser-specs.md',
'docs/MEGA_SCRAPER_ENGINE_RESEARCH.md',
'docs/TALLOW-CAPABILITIES.md',
'docs/tallow-scraper-full-task-list.md',
'docs/operations/troubleshooting.md',
'.hermes/project-memory.md',
]
for path in paths:
    p=Path(path)
    text=p.read_text(errors='replace')
    lines=text.splitlines()
    title=lines[0] if lines else ''
    status=[(i+1,l) for i,l in enumerate(lines[:30]) if 'status' in l.lower() or 'scope' in l.lower()]
    risky=[]
    for i,l in enumerate(lines,1):
        low=l.lower()
        if any(t in low for t in ['production-ready','production grade','all gaps fixed','10,000x','cross-platform','windows', 'live browser', 'firecrawl', 'benchmark', 'stealth by default', 'dpi bypass', 'credential vault', 'pipe transport']):
            risky.append((i,l.strip()))
        if len(risky)>=6: break
    print(f'FILE {path}')
    print(f'  title: {title}')
    print(f'  lines: {len(lines)}')
    print(f'  early_status: {status[:3]}')
    print(f'  first_risky_hits: {risky[:6]}')
PY
```

Key output excerpts:

```text
FILE docs/mega/tallow-1000x-docs-contract-map.md
  title: # Tallow 1000x Docs Contract Map
  lines: 117
  early_status: [(4, 'Status: Phase 0 integrated baseline'), ...]
  first_risky_hits: [... (78, '| `docs/browser-specs.md` | Research / spec / drift risk | Rich description of browser CLI and subsystem behavior. | Some features, such as CDP pipe transport, appear overclaimed relative to source. |'), ...]

FILE docs/browser-specs.md
  title: # Tallow Browser System — Capability Specification
  lines: 1779
  early_status: [(3, '> **Phase 4 verification status (Linux/CachyOS, 2026-06-13):** This document is a capability map, not a production readiness claim. ...')]
  first_risky_hits: [... (90, '- **Stealth by default** — 20+ evasion vectors injected before page load'), (95, '- **Cross-platform** — Windows, macOS, Linux (x86-64, ARM64)'), (115, '| `use_pipe` | bool | `false` | Reserved for future pipe transport; currently not implemented |'), ...]

FILE docs/MEGA_SCRAPER_ENGINE_RESEARCH.md
  title: # TALLOW MEGA SCRAPER ENGINE — Full Research Briefing
  lines: 2063
  early_status: [(5, '> **Scope**: Complete codebase audit + competitive intelligence + state-of-the-art anti-bot research')]
  first_risky_hits: [(44, '| Anti-Detection & Stealth | 14 | 20+ evasion vectors, DPI bypass, traffic morphing, behavioral simulation |'), (61, '**DPI Bypass (Geneva Project)**:'), ...]

FILE docs/TALLOW-CAPABILITIES.md
  title: # TALLOW v0.4.0 — Complete Capability Reference
  lines: 921
  early_status: []
  first_risky_hits: [(142, '| x86-64 Windows | Primary |'), (216, '| `tallow speed-test` | Benchmark disk, BLAKE3, AES-GCM, zstd performance |'), (239, '| `tallow live-view` | Share live browser session for remote viewing |'), ...]

FILE docs/tallow-scraper-full-task-list.md
  title: # Tallow Scraper Full Task List
  lines: 155
  early_status: [(5, 'Scope: Build a production-grade, self-hosted scraping engine that can compete with managed scraping APIs on speed, reliability, and cost.'), ...]
  first_risky_hits: [(21, '- [x] TSK-0107 Document that "<1MB RAM" and "10,000x faster" are not v1 acceptance targets.'), (101, '## 12. Benchmarking Against Competitors'), ...]
```

Interpretation: the map is stale, browser specs are already labeled but still excerpt-risky, and the other three high-risk Markdown docs need direct-reader labels.

### Command 4 — broad unlabeled/high-risk Markdown sampling

```bash
python3 - <<'PY'
from pathlib import Path
root=Path('docs')
interesting=[]
for p in sorted(root.rglob('*.md')):
    if any(part in {'.git','node_modules','target'} for part in p.parts):
        continue
    text=p.read_text(errors='replace')
    first='\n'.join(text.splitlines()[:8])
    lower=first.lower()
    has_label=any(s in lower for s in ['status:', 'verification status', 'research', 'roadmap', 'contract', 'evidence', 'drift risk', 'phase'])
    hits=sum(text.lower().count(s) for s in ['production', 'live ', 'benchmark', 'firecrawl', 'browser fallback', 'stealth', 'vault', 'credential', 'windows', '1000x'])
    if hits>=3 and not has_label:
        interesting.append((hits,str(p),first.replace('\n',' | ')))
for hits,p,first in sorted(interesting, reverse=True)[:40]:
    print(f'{hits}\t{p}\t{first[:220]}')
PY
```

Top relevant output excerpts:

```text
29	docs/TALLOW-330-TOOLS.md	# 330 Tools You Can Build With Tallow |  | > Single binary. 20.5 MB. Zero dependencies. 42+ real crypto algorithms. | > Post-quantum by default. Legal compliance at compile time. |  | --- |  | ## 1. Cybersecurity — Offen
27	docs/benchmarks/benchmark-protocol.md	# Benchmark Protocol |  | ## Purpose | Define a repeatable, controlled benchmark for Tallow scraper performance so month-over-month and release-over-release comparisons are valid. |  | ## Scope | - In scope: throughput, 
23	docs/tallow-scraper-full-task-list.md	# Tallow Scraper Full Task List |  | Date: 2026-04-28 | Owner: Tallow scraper team | Scope: Build a production-grade, self-hosted scraping engine that can compete with managed scraping APIs on speed, reliability, and cos
22	docs/TALLOW-CAPABILITIES.md	# TALLOW v0.4.0 — Complete Capability Reference |  | > **Privacy-first systems language** | > Single binary. 20.5 MB. Zero dependencies. 182K lines of Rust. | > Post-quantum cryptography by default. Legal compliance at c
16	docs/benchmarks/competitor-references.md	# TSK-1204 Competitor Benchmark References |  | Last verified: 2026-04-27 (America/Chicago) |  | ## Bright Data | | URL | Metric/claim extracted | Benchmark use | | | --- | --- | --- | | | https://brightdata.com/pricing/
9	docs/benchmarks/benchmark-corpus.md	# Benchmark Corpus Specification |  | ## Purpose | Define a repeatable benchmark corpus for measuring scraper reliability, latency, retry behavior, and unit economics across target difficulty classes. |  | ## Target Diff
```

Interpretation: `docs/TALLOW-CAPABILITIES.md` and `docs/tallow-scraper-full-task-list.md` belong in the smallest direct-label patch. Other benchmark docs are already governed by Phase 10 and can be map-classified without broad rewrites in this slice.

## Risks / blockers for integration

- Dirty worktree is substantial and includes pre-existing modified/untracked docs. Serial integration must use scoped diffs and not revert unrelated work.
- Some generated HTML docs are already modified. Hand-editing generated docs may create future drift; classify them in the map unless QA requires direct visible banners.
- If final QA requires every high-risk direct doc to be individually labeled, add direct labels to `docs/TALLOW-330-TOOLS.md`, `docs/benchmarks/competitor-references.md`, and `docs/benchmarks/benchmark-corpus.md` as a follow-up, but do not expand the initial closure slice unless Agent 01/06/09 reports identify them as required.
- No live/runtime/production capability should be promoted from docs-only reconciliation.

## Bottom line

The smallest closure slice is **not** “clean all docs.” It is:

- map the authority hierarchy;
- label the three most dangerous unlabeled Markdown docs;
- refresh the already-labeled browser specs map caution;
- record BLK-019 as closed for the current baseline / continuous maintenance;
- run doc-only scope, label, map, and status-boundary gates.

That is enough to stop future agents from treating historical research, marketing-style capability references, generated HTML, or roadmap checkboxes as current production truth while preserving the broader docs for historical and planning value.
