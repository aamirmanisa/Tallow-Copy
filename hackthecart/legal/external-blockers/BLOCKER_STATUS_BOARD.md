# External Blocker Status Board

**Last refresh:** 2026-04-28  
**Source of truth:** `EXTERNAL_BLOCKERS_TRACKER.csv`

## Rollup

| Workstream | Blocking items | Open/In Progress/Blocked | Done | Owner |
|---|---:|---:|---:|---|
| Trademark clearance | 3 | 3 | 0 | Legal Lead |
| USPTO filing | 2 | 2 | 0 | Legal Lead + Counsel |
| Domains | 2 | 2 | 0 | Operations |
| App store accounts + name reservation | 3 | 3 | 0 | Operations + Product |
| Sign-off collection | 4 | 4 | 0 | Legal Lead + Founders/Counsel |

## This Week Execution Focus

1. Engage counsel and run name clearance kickoff (`TM-001`, `TM-002`).
2. Stand up registrar and developer account ownership under org control (`DOM-001`, `APP-001`, `APP-002`).
3. Prepare sign-off packet skeleton now so approvals can be collected immediately after filing (`SIG-001` to `SIG-004`).

## Risks To Escalate Immediately

- Counsel engagement delays beyond `2026-05-02` will push all downstream blockers.
- Apple Developer organization verification can exceed one week.
- Domain decisions cannot finalize before final mark selection.

## Update Cadence

- Update tracker rows at least once daily during launch prep.
- Run validator before each legal or launch-go/no-go meeting:

```powershell
powershell -ExecutionPolicy Bypass -File legal/external-blockers/scripts/validate_external_blockers.ps1
```

Use strict gate mode for launch approvals:

```powershell
powershell -ExecutionPolicy Bypass -File legal/external-blockers/scripts/validate_external_blockers.ps1 -FailOnOpenBlockers
```
