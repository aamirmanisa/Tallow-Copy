# Agent 04 — TDD Test Plan and Regression Design

Role: `tdd-test-plan-and-regression-design`  
Phase: `docs-truth-continuous` — docs truth reconciliation and aspirational-claim cleanup  
Scope: report-only; no shared source/docs edits.

## Executive summary

Design target: a smallest local verification set that prevents future agents from promoting research, roadmap, or stale docs into authoritative capability claims.

Recommended gate after serial integration:

1. **Docs contract map presence + label coverage** — `docs/mega/tallow-1000x-docs-contract-map.md` exists, contains the classification legend and operating rule, and explicitly classifies every high-risk doc that integration changed or relied on.
2. **BLK-019 status consistency** — blocker register keeps BLK-019 open unless the integration actually reconciles stale/aspirational docs; if left open, it must name the contract map as the maintained guardrail.
3. **Status-doc consistency** — shared status docs agree on Linux/CachyOS Phase 1 closed, Windows deferred/non-target, live browser/production/benchmark claims not promoted, and Phase 10/11 local-only proof boundaries preserved.
4. **Phase 1 smoke regression** — run the canonical smoke ladder when integration is allowed to update artifacts; otherwise parse existing smoke/doctor artifacts as a write-free precheck.
5. **Aspirational-claim guard** — search high-risk docs for terms such as `all production-ready`, `production-ready`, `all gaps fixed`, `not aspirational`, `live benchmark`, and `performance superiority`; every remaining hit must either be negated/non-claim language or be classified as research/drift/evidence in the contract map.

No new repo code is necessary for this phase. Use inline Python/read-only shell probes during integration; promote them to a checked-in script only if this gate becomes recurring CI.

## Current observations from local probes

- The required report directory exists.
- The docs contract map exists at `docs/mega/tallow-1000x-docs-contract-map.md` and contains an `## Operating Rule` section.
- BLK-019 is currently **Open** and points at maintaining the docs contract map.
- The latest existing Phase 1 smoke artifact is green but is a **reduced** run (`pass=14 warn=0 fail=0`), not the earlier full `pass=17` gate cited by docs. This is acceptable as existing evidence only; after integration, run the canonical smoke command if artifact writes are allowed.
- Existing doctor artifact is green (`pass=12 warn=0 fail=0`).
- A naive status-keyword probe produced expected false positives where docs use equivalent wording (`complete`/`no active failure` instead of `closed`, `historical/non-target` instead of `deferred`, `separate explicit gate` instead of `later`). The final consistency probe should check semantic token groups, not a single literal word.
- High-risk aspirational wording still exists in research/evidence areas, notably `docs/MEGA_SCRAPER_ENGINE_RESEARCH.md` line 1421: `Zero compilation errors. Zero stubs. All production-ready.` This must stay classified as research/drift unless reconciled with verified code/tests.

## Smallest TDD probes

### Probe 1 — contract map and truth-label guard

Purpose: fail fast if the integration deletes or stops maintaining the central truth map.

Acceptance criteria:

- `docs/mega/tallow-1000x-docs-contract-map.md` exists.
- It contains:
  - classification legend entries for `Contract`, `Roadmap`, `Implemented helper`, `Research`, `Evidence`, and `Drift risk`;
  - `## Operating Rule`;
  - entries for known high-risk docs:
    - `docs/MEGA_SCRAPER_ENGINE_RESEARCH.md`
    - `docs/browser-specs.md`
    - `docs/tallow-scraper-full-task-list.md`
    - `docs/benchmarks/benchmark-protocol.md`
    - `docs/benchmarks/phase10-local-fixture-benchmark.md`
    - `docs/operations/phase1-smoke-ladder.md`
    - `docs/operations/tallow-runtime-bootstrap.md`
- Research/drift docs are not listed as plain `Contract` without a caution.

Exact command for integration:

```bash
python3 - <<'PY'
from pathlib import Path
root = Path('/mnt/Personal/Nixe')
path = root / 'docs/mega/tallow-1000x-docs-contract-map.md'
text = path.read_text(encoding='utf-8')
required_terms = [
    'Contract', 'Roadmap', 'Implemented helper', 'Research', 'Evidence', 'Drift risk',
    '## Operating Rule',
]
required_docs = [
    'docs/MEGA_SCRAPER_ENGINE_RESEARCH.md',
    'docs/browser-specs.md',
    'docs/tallow-scraper-full-task-list.md',
    'docs/benchmarks/benchmark-protocol.md',
    'docs/benchmarks/phase10-local-fixture-benchmark.md',
    'docs/operations/phase1-smoke-ladder.md',
    'docs/operations/tallow-runtime-bootstrap.md',
]
missing = [item for item in [*required_terms, *required_docs] if item not in text]
if missing:
    raise SystemExit('contract map missing required entries: ' + ', '.join(missing))
print('contract-map truth labels: ok')
PY
```

### Probe 2 — BLK-019 and contract-map consistency

Purpose: keep the phase blocker truthful until stale/aspirational docs are reconciled.

Acceptance criteria for this phase unless final integration truly closes the blocker:

- exactly one BLK-019 row exists;
- status is `Open` or a deliberately justified later status;
- next action references `docs/mega/tallow-1000x-docs-contract-map.md`;
- phase execution log mentions BLK-019 as docs truth/drift.

Exact command for integration:

```bash
python3 - <<'PY'
from pathlib import Path
root = Path('/mnt/Personal/Nixe')
register = (root / 'docs/mega/tallow-1000x-blocker-register.md').read_text(encoding='utf-8')
phase_log = (root / 'docs/mega/tallow-1000x-phase-execution-log.md').read_text(encoding='utf-8')
rows = [line for line in register.splitlines() if '| BLK-019 ' in line]
if len(rows) != 1:
    raise SystemExit(f'expected exactly one BLK-019 row, found {len(rows)}')
cols = [c.strip() for c in rows[0].strip('|').split('|')]
status = cols[-1]
next_action = cols[-2]
if status not in {'Open', 'Docs Truth Reconciled'}:
    raise SystemExit(f'unexpected BLK-019 status: {status}')
if status == 'Open' and 'docs/mega/tallow-1000x-docs-contract-map.md' not in next_action:
    raise SystemExit('open BLK-019 does not name docs contract map maintenance')
if 'BLK-019' not in phase_log:
    raise SystemExit('phase execution log does not mention BLK-019')
print(f'BLK-019 consistency: ok status={status}')
PY
```

### Probe 3 — status-doc semantic consistency

Purpose: prevent shared docs from disagreeing about the currently verified boundary.

Acceptance criteria:

- These docs agree that Linux/CachyOS Phase 1 is closed/accepted/no-active-failure:
  - `docs/mega/tallow-1000x-blocker-register.md`
  - `docs/mega/tallow-1000x-capability-matrix.md`
  - `docs/mega/tallow-1000x-phase-execution-log.md`
  - `docs/operations/tallow-runtime-bootstrap.md`
  - `docs/mega/phase1-linux-doctor-smoke-report.md`
- They preserve non-claims:
  - Windows remains deferred/historical/non-target unless explicitly requested.
  - Live browser launch is separate/later/opt-in and not part of default Phase 1.
  - Production/live benchmark/performance superiority claims remain deferred/human-gated/local-only where applicable.

Exact command for integration:

```bash
python3 - <<'PY'
from pathlib import Path
root = Path('/mnt/Personal/Nixe')
files = {
    'blocker_register': root/'docs/mega/tallow-1000x-blocker-register.md',
    'capability_matrix': root/'docs/mega/tallow-1000x-capability-matrix.md',
    'phase_execution_log': root/'docs/mega/tallow-1000x-phase-execution-log.md',
    'runtime_bootstrap': root/'docs/operations/tallow-runtime-bootstrap.md',
    'phase1_gate_report': root/'docs/mega/phase1-linux-doctor-smoke-report.md',
}
# semantic groups: any term in each group is acceptable
must_have = {
    'linux_target': ['linux/cachyos'],
    'phase1_closed_semantic': ['phase 1 is complete', 'phase 1 is finished', 'phase 1 runtime/toolchain verification is now green', 'no active linux/cachyos phase 1'],
    'windows_non_target_semantic': ['deferred/non-target', 'historical/non-target', 'unless windows support is explicitly requested'],
    'live_browser_non_claim_semantic': ['live browser launch remains', 'separate explicit gate', 'explicit later/opt-in gate', 'not part of the default phase 1'],
}
failures = []
for name, path in files.items():
    text = path.read_text(encoding='utf-8').lower()
    for label, options in must_have.items():
        if not any(opt in text for opt in options):
            failures.append(f'{name}:{label}')
if failures:
    raise SystemExit('status consistency failures: ' + ', '.join(failures))
print('status-doc semantic consistency: ok')
PY
```

Note: this probe intentionally uses synonym groups; a literal-only check gave false positives during this report-only pass.

### Probe 4 — write-free Phase 1 artifact precheck

Purpose: verify existing smoke/doctor evidence without modifying repo artifacts during report-only or dirty-worktree-sensitive phases.

Acceptance criteria:

- `artifacts/phase1/phase1_smoke_ladder_report.json` parses as JSON, `passed=true`, `fail=0`, and `active_blockers=[]`.
- `artifacts/doctor/tallow_doctor_report.json` parses as JSON and has `fail=0`.
- If the latest smoke summary is `pass=14`, treat it as reduced-smoke evidence; require a canonical full smoke run before final gate closure if integration changed executable/runtime-adjacent docs.

Exact command:

```bash
python3 - <<'PY'
import json
from pathlib import Path
root = Path('/mnt/Personal/Nixe')
smoke = json.loads((root/'artifacts/phase1/phase1_smoke_ladder_report.json').read_text(encoding='utf-8'))
doctor = json.loads((root/'artifacts/doctor/tallow_doctor_report.json').read_text(encoding='utf-8'))
if not smoke.get('passed') or smoke.get('summary', {}).get('fail') != 0 or smoke.get('active_blockers'):
    raise SystemExit(f'smoke artifact not green: summary={smoke.get("summary")} active={smoke.get("active_blockers")}')
if doctor.get('summary', {}).get('fail') != 0:
    raise SystemExit(f'doctor artifact not green: summary={doctor.get("summary")}')
print(f'phase1 artifacts: ok smoke_summary={smoke.get("summary")} doctor_summary={doctor.get("summary")}')
PY
```

### Probe 5 — canonical Phase 1 smoke regression after integration

Purpose: catch accidental regression of the Phase 1 substrate after docs/status integration.

Run only when it is acceptable for the smoke runner to update repo artifacts under `artifacts/phase1` and `artifacts/doctor`:

```bash
env -i HOME="$HOME" USER="$USER" PATH="/usr/local/sbin:/usr/local/bin:/usr/bin:/bin" SHELL="/bin/bash" TERM="${TERM:-dumb}" \
  bash --noprofile --norc -lc 'cd /mnt/Personal/Nixe && python3 scripts/phase1_smoke_ladder.py'
```

Expected result for full gate: exit `0`, `Summary: pass=17 warn=0 fail=0`, `active_blockers=[]`.

If integration is docs-only and a shorter local regression is acceptable, run:

```bash
python3 scripts/phase1_smoke_ladder.py --skip-build --skip-targeted-tests
```

Expected reduced result based on current artifact: exit `0`, approximately `Summary: pass=14 warn=0 fail=0`.

### Probe 6 — aspirational/stale claim search

Purpose: make stale claims visible and require a classification/non-claim decision.

Exact command:

```bash
python3 - <<'PY'
import re
from pathlib import Path
root = Path('/mnt/Personal/Nixe')
patterns = re.compile(r'(?i)(all production-ready|production-ready|all gaps fixed|zero stubs|not aspirational|live benchmark|performance superiority|1000x faster)')
allowed_context_markers = re.compile(r'(?i)(not a production readiness claim|not claimed|does not mean|no claim|research / drift risk|historical|non-target|deferred|human-gated|local/offline)')
hits = []
for path in (root/'docs').rglob('*'):
    if path.suffix.lower() not in {'.md', '.html'}:
        continue
    text = path.read_text(encoding='utf-8', errors='replace')
    for lineno, line in enumerate(text.splitlines(), 1):
        if patterns.search(line) and not allowed_context_markers.search(line):
            hits.append(f'{path.relative_to(root)}:{lineno}: {line[:180]}')
if hits:
    print('aspirational/stale claim review required:')
    for hit in hits[:80]:
        print(hit)
    raise SystemExit(1)
print('aspirational/stale claim scan: ok')
PY
```

Expected initially: this may fail until integration either edits/labels affected docs or adds them to an explicit allowed research/evidence list. That is desirable TDD behavior: red first for unresolved stale claims, green only after reconciliation.

## Command probes run during this report

### Probe A — prerequisite file presence

Command:

```bash
python3 - <<'PY'
from pathlib import Path
root = Path('/mnt/Personal/Nixe')
checks = {
    'repo_exists': root.is_dir(),
    'assigned_report_parent_exists': (root/'docs/mega/docs-truth-reconciliation-10agent').is_dir(),
    'contract_map_exists': (root/'docs/mega/tallow-1000x-docs-contract-map.md').is_file(),
    'blocker_register_exists': (root/'docs/mega/tallow-1000x-blocker-register.md').is_file(),
    'capability_matrix_exists': (root/'docs/mega/tallow-1000x-capability-matrix.md').is_file(),
    'phase_execution_log_exists': (root/'docs/mega/tallow-1000x-phase-execution-log.md').is_file(),
    'phase1_smoke_script_exists': (root/'scripts/phase1_smoke_ladder.py').is_file(),
    'phase1_smoke_artifact_exists': (root/'artifacts/phase1/phase1_smoke_ladder_report.json').is_file(),
    'doctor_artifact_exists': (root/'artifacts/doctor/tallow_doctor_report.json').is_file(),
}
for k, v in checks.items():
    print(f'{k}={v}')
PY
```

Output:

```text
repo_exists=True
assigned_report_parent_exists=True
contract_map_exists=True
blocker_register_exists=True
capability_matrix_exists=True
phase_execution_log_exists=True
phase1_smoke_script_exists=True
phase1_smoke_artifact_exists=True
doctor_artifact_exists=True
```

### Probe B — BLK-019, contract map, smoke, and doctor summaries

Command:

```bash
python3 - <<'PY'
import json, re
from pathlib import Path
root=Path('/mnt/Personal/Nixe')
blockers=(root/'docs/mega/tallow-1000x-blocker-register.md').read_text(encoding='utf-8')
phase_log=(root/'docs/mega/tallow-1000x-phase-execution-log.md').read_text(encoding='utf-8')
contract=(root/'docs/mega/tallow-1000x-docs-contract-map.md').read_text(encoding='utf-8')
smoke=json.loads((root/'artifacts/phase1/phase1_smoke_ladder_report.json').read_text(encoding='utf-8'))
doctor=json.loads((root/'artifacts/doctor/tallow_doctor_report.json').read_text(encoding='utf-8'))
blk19_lines=[line for line in blockers.splitlines() if '| BLK-019 ' in line]
print('BLK-019 lines:', len(blk19_lines))
for line in blk19_lines:
    cols=[c.strip() for c in line.strip('|').split('|')]
    print('BLK-019 severity/status/next_action:', cols[1], '/', cols[7], '/', cols[6])
print('contract_map_contains_operating_rule=', '## Operating Rule' in contract)
classes=['Contract','Roadmap','Implemented helper','Research','Evidence','Drift risk']
for cls in classes:
    print(f'contract_map_class_{cls.replace(" ","_").lower()}=', contract.count(cls))
print('phase_log_BLK019_mentions=', phase_log.count('BLK-019'))
print('smoke_passed=', smoke.get('passed'), 'summary=', smoke.get('summary'), 'active_blockers=', smoke.get('active_blockers'))
print('doctor_passed=', doctor.get('passed'), 'summary=', doctor.get('summary'), 'active_blockers=', doctor.get('active_blockers'))
PY
```

Output:

```text
BLK-019 lines: 1
BLK-019 severity/status/next_action: P2 / Open / Maintain `docs/mega/tallow-1000x-docs-contract-map.md` and reconcile stale/aspirational docs.
contract_map_contains_operating_rule= True
contract_map_class_contract= 28
contract_map_class_roadmap= 7
contract_map_class_implemented_helper= 20
contract_map_class_research= 5
contract_map_class_evidence= 3
contract_map_class_drift_risk= 1
phase_log_BLK019_mentions= 1
smoke_passed= True summary= {'pass': 14, 'warn': 0, 'fail': 0} active_blockers= []
doctor_passed= True summary= {'fail': 0, 'pass': 12, 'warn': 0} active_blockers= None
```

### Probe C — exploratory status-word check

Command:

```bash
python3 - <<'PY'
from pathlib import Path
root=Path('/mnt/Personal/Nixe')
files={
 'blocker_register': root/'docs/mega/tallow-1000x-blocker-register.md',
 'capability_matrix': root/'docs/mega/tallow-1000x-capability-matrix.md',
 'phase_execution_log': root/'docs/mega/tallow-1000x-phase-execution-log.md',
 'runtime_bootstrap': root/'docs/operations/tallow-runtime-bootstrap.md',
 'phase1_smoke_doc': root/'docs/operations/phase1-smoke-ladder.md',
 'phase1_gate_report': root/'docs/mega/phase1-linux-doctor-smoke-report.md',
}
needles={
 'phase1_closed': ['Phase 1', 'closed'],
 'linux_target': ['Linux/CachyOS'],
 'windows_deferred': ['Windows', 'deferred'],
 'live_browser_not_claimed': ['live browser', 'later'],
 'smoke_command': ['scripts/phase1_smoke_ladder.py'],
}
for name,path in files.items():
    text=path.read_text(encoding='utf-8')
    print(f'[{name}]')
    for label,words in needles.items():
        ok=all(w.lower() in text.lower() for w in words)
        print(f'  {label}={ok}')
PY
```

Output:

```text
[blocker_register]
  phase1_closed=True
  linux_target=True
  windows_deferred=True
  live_browser_not_claimed=True
  smoke_command=True
[capability_matrix]
  phase1_closed=True
  linux_target=True
  windows_deferred=True
  live_browser_not_claimed=True
  smoke_command=True
[phase_execution_log]
  phase1_closed=True
  linux_target=True
  windows_deferred=True
  live_browser_not_claimed=True
  smoke_command=True
[runtime_bootstrap]
  phase1_closed=False
  linux_target=True
  windows_deferred=True
  live_browser_not_claimed=False
  smoke_command=True
[phase1_smoke_doc]
  phase1_closed=False
  linux_target=True
  windows_deferred=False
  live_browser_not_claimed=False
  smoke_command=True
[phase1_gate_report]
  phase1_closed=True
  linux_target=True
  windows_deferred=False
  live_browser_not_claimed=True
  smoke_command=True
```

Interpretation: do not use this literal probe as a gate. It is useful only as proof that semantic/synonym-based checks are needed.

### Probe D — scoped git status before writing this report

Command:

```bash
git status --short -- docs/mega/docs-truth-reconciliation-10agent/agent-04-test-plan.md docs/mega/docs-truth-reconciliation-10agent/README.md docs/mega/tallow-1000x-docs-contract-map.md docs/mega/tallow-1000x-blocker-register.md artifacts/phase1/phase1_smoke_ladder_report.json artifacts/doctor/tallow_doctor_report.json
```

Output:

```text
?? docs/mega/docs-truth-reconciliation-10agent/README.md
?? docs/mega/tallow-1000x-blocker-register.md
?? docs/mega/tallow-1000x-docs-contract-map.md
```

## Notes for the serial integrator

- Keep this phase docs-only. Do not add a new script unless the inline probes become too hard to maintain.
- If the aspirational scan fails, prefer labeling/classifying docs over broad deletion. This phase objective is truth reconciliation, not erasing useful research.
- Do not close BLK-019 just because this report exists. Close or downgrade it only after the contract map and stale-claim reconciliation have been integrated and independently QA'd.
- Because `scripts/phase1_smoke_ladder.py` invokes `tallow doctor`, it writes repo artifacts even when `--report-path` is changed. I did not run it in this report-only pass; I inspected existing JSON artifacts instead.
