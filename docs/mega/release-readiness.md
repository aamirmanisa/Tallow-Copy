# Release Readiness

> status: reviewed 2026-09-05 (C6 docs wave) — the `.ps1` invocation below is Windows-era/non-target. The current Linux/CachyOS release gate is `docs/operations/release-bootstrap-checklist.md` (+ `python3 scripts/phase1_smoke_ladder.py`); a Linux-native release-readiness runbook replacing this one-liner is still a documented gap (CAP10 2026-09-05 §K.9a).

Generate a milestone status report from the master checklist:

```powershell
.\scripts\release_readiness_report.ps1
```

Outputs:

```text
artifacts/release_readiness/release_readiness.json
artifacts/release_readiness/release_readiness.md
```

Milestones are only considered ready when their mapped checklist items are complete. The report does not mark milestone tasks complete by itself.

