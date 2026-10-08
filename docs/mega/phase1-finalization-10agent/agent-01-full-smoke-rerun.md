# Agent 01 — Full Linux/CachyOS Phase 1 smoke rerun

## Scope

- Platform: Linux/CachyOS
- Repository/workdir: `/mnt/Personal/Nixe`
- Mode: report-only
- Live browser/scraper execution: not enabled; default smoke remained non-live

## Command 1: fresh-shell Phase 1 smoke ladder

```bash
env -i HOME="$HOME" USER="$USER" PATH="/usr/local/sbin:/usr/local/bin:/usr/bin:/bin" SHELL="/bin/bash" TERM="${TERM:-dumb}" bash --noprofile --norc -lc 'cd /mnt/Personal/Nixe && python3 scripts/phase1_smoke_ladder.py'
```

Exit code: `0`

Output:

```text
Tallow Phase 1 smoke ladder — Linux/CachyOS
Repo: /mnt/Personal/Nixe
Binary: /mnt/Personal/Nixe/target/debug/tallow
[PASS] platform:uname: command completed
[PASS] tool:cargo: command completed
[PASS] tool:rustc: command completed
[PASS] tool:git: command completed
[PASS] tool:node: command completed
[PASS] tool:npm: command completed
[PASS] cargo-check: command completed
[PASS] cargo-build-tallow: command completed
[PASS] tallow-binary-present: found executable: /mnt/Personal/Nixe/target/debug/tallow
[PASS] cargo-test-browser-codegen-fetch: command completed
[PASS] cargo-test-browser-flow-runtime: command completed
[PASS] tallow---version: command completed
[PASS] tallow-version: command completed
[PASS] tallow-doctor: command completed
[PASS] tallow-check-hello: command completed
[PASS] tallow-run-hello: command completed
[PASS] tallow-browser-path: command completed

Summary: pass=17 warn=0 fail=0
Report: /mnt/Personal/Nixe/artifacts/phase1/phase1_smoke_ladder_report.json
```

## Command 2: report JSON validation and compact summary

```bash
python3 -m json.tool artifacts/phase1/phase1_smoke_ladder_report.json >/dev/null && python3 - <<'PY'
import json
from pathlib import Path
p=Path('artifacts/phase1/phase1_smoke_ladder_report.json')
r=json.loads(p.read_text())
summary=r.get('summary', {})
print(f"pass={summary.get('pass')} warn={summary.get('warn')} fail={summary.get('fail')}")
print('active_blockers=')
blockers=r.get('active_blockers') or []
if blockers:
    for b in blockers:
        print(f"- {b}")
else:
    print('- none')
PY
```

Exit code: `0`

Output:

```text
pass=17 warn=0 fail=0
active_blockers=
- none
```

## Report path

- `/mnt/Personal/Nixe/artifacts/phase1/phase1_smoke_ladder_report.json`

## Summary from report

- pass: `17`
- warn: `0`
- fail: `0`
- active blockers: none
- report `passed`: `true`
- target: `linux-cachyos`
- started_at: `2026-06-12T13:39:19.293174+00:00`
- finished_at: `2026-06-12T13:39:21.352700+00:00`

## Full Phase 1 smoke status

Full Phase 1 smoke is green on Linux/CachyOS.

## Blockers, risks, confidence

- Blockers: none active.
- Risks: cargo/build/test steps emitted compiler warnings in captured command output, but the smoke ladder classified all checks as pass and reported `warn=0 fail=0`.
- Confidence: high; the ladder was run from a sanitized fresh shell with the requested environment, the generated JSON report validates with `python3 -m json.tool`, and the compact report summary confirms `pass=17 warn=0 fail=0` with no active blockers.
