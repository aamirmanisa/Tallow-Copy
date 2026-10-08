# M1-M5 Release Plan (Planning Only)

Date: 2026-04-28
Scope source: `docs/tallow-scraper-full-task-list.md` (current state snapshot: `22` checked, `90` open)
Status: Planning baseline for `TSK-1701` through `TSK-1705` only. No completion claims.

## Planning Rules
- Milestones are gated: `M(n)` entry requires `M(n-1)` exit evidence.
- A milestone is not considered "ready to close" unless every Primary TSK is checked in the master checklist.
- Supporting TSKs can remain open only if explicitly documented as deferred risk with owner and date.

## TSK-1701 - Milestone M1
Goal: Runtime stability plus reproducible parallel launcher.

Entry criteria:
- Checklist confirms these are already checked: `TSK-0001`, `TSK-0002`, `TSK-0003`, `TSK-0004`, `TSK-0401`, `TSK-1601`, `TSK-1602`, `TSK-1603`.
- A runnable launcher command exists for at least one preset (`10x`) and one custom-connections run (`500`).

Exit criteria:
- `TSK-0005`, `TSK-0201`, `TSK-0202`, `TSK-0203`, `TSK-0204` are checked.
- Runtime capability check is automated and blocks launch when required stdlib features are missing.
- Reproducibility gate passes: 3 consecutive `10x` launches produce `100%` run artifact completeness (`summary_exists`, `csv_exists`, `full_exists` true for all runs).
- Metadata gate passes: every `launch_report.json` contains non-empty `launched_at_utc`, `binary_path`, `script_path`, `workers`, `connections`, `config_hash`.

Mapped TSK IDs:
- Primary: `TSK-0005`, `TSK-0201`, `TSK-0202`, `TSK-0203`, `TSK-0204`, `TSK-0401`, `TSK-1601`, `TSK-1602`, `TSK-1603`.
- Supporting: `TSK-0205`, `TSK-1502`.

## TSK-1702 - Milestone M2
Goal: Target manifest system plus extraction schemas.

Entry criteria:
- M1 exit criteria satisfied.
- Config schema foundation is in place (`TSK-0306` checked).

Exit criteria:
- `TSK-0301`, `TSK-0302`, `TSK-0303`, `TSK-0304`, `TSK-0305`, `TSK-0506`, `TSK-0801`, `TSK-0802` are checked.
- Hardcoded target URL gate: `0` production scraping URLs remain hardcoded in scripts designated for operations.
- Manifest coverage gate: `100%` of production run targets are loaded from versioned manifest files.
- Extraction contract gate: each target dataset has a declared schema and parser strategy with validation pass/fail output.
- GraphQL payload gate: manifest-driven POST templates run in integration flow with deterministic request body rendering.

Mapped TSK IDs:
- Primary: `TSK-0301`, `TSK-0302`, `TSK-0303`, `TSK-0304`, `TSK-0305`, `TSK-0306`, `TSK-0506`, `TSK-0801`, `TSK-0802`.
- Supporting: `TSK-0803`, `TSK-0901`, `TSK-0902`, `TSK-1002`, `TSK-1802`, `TSK-1803`.

## TSK-1703 - Milestone M3
Goal: Adaptive concurrency plus observability dashboard.

Entry criteria:
- M2 exit criteria satisfied.
- Baseline launcher and manifest flows are stable enough to generate comparable run metrics.

Exit criteria:
- `TSK-0402`, `TSK-0403`, `TSK-0404`, `TSK-0405`, `TSK-0406`, `TSK-1101`, `TSK-1102`, `TSK-1103`, `TSK-1104` are checked.
- Control-loop gate: adaptive concurrency responds to elevated error/latency signals and adjusts effective concurrency within one control window.
- Retry policy gate: domain/error-class retry budgets are enforced with jittered backoff and no infinite retry loops.
- Telemetry gate: `>=99.5%` of requests have correlation IDs and structured error class fields.
- Dashboard gate: run-level and domain-level metrics are queryable for throughput, success rate, retry rate, and `p95` latency.

Mapped TSK IDs:
- Primary: `TSK-0402`, `TSK-0403`, `TSK-0404`, `TSK-0405`, `TSK-0406`, `TSK-1101`, `TSK-1102`, `TSK-1103`, `TSK-1104`.
- Supporting: `TSK-0501`, `TSK-0505`, `TSK-1303`, `TSK-1503`.

## TSK-1704 - Milestone M4
Goal: Benchmark suite plus release gating.

Entry criteria:
- M3 exit criteria satisfied.
- Benchmark corpus/protocol foundation exists (`TSK-1201` and `TSK-1202` checked).

Exit criteria:
- `TSK-1203`, `TSK-1204`, `TSK-1205`, `TSK-1206` are checked.
- Benchmark completeness gate: each run publishes raw artifacts and normalized KPI outputs for easy/medium/hard target classes.
- Competitor reference gate: monthly comparison includes Tallow and documented competitor reference points for success, latency, and cost per 1k successes.
- Regression gate: automated release block triggers when KPI thresholds regress beyond policy (success rate, `p95` latency, or cost per 1k success).
- Trend gate: at least one completed monthly report with baseline vs current deltas and release decision outcome.

Mapped TSK IDs:
- Primary: `TSK-1201`, `TSK-1202`, `TSK-1203`, `TSK-1204`, `TSK-1205`, `TSK-1206`.
- Supporting: `TSK-0905`, `TSK-1102`, `TSK-1306`, `TSK-1706`.

## TSK-1705 - Milestone M5
Goal: Production hardening and onboarding docs.

Entry criteria:
- M4 exit criteria satisfied.
- Release-gating policy is active and benchmark outputs are stable enough to enforce.

Exit criteria:
- Security/compliance gate: `TSK-1401`, `TSK-1402`, `TSK-1403`, `TSK-1404`, `TSK-1405`, `TSK-1406` are checked.
- Operational hardening gate: `TSK-1001`, `TSK-1002`, `TSK-1003`, `TSK-1004`, `TSK-1005`, `TSK-1006`, `TSK-1105`, `TSK-1106` are checked.
- Reliability QA gate: `TSK-1501`, `TSK-1502`, `TSK-1503`, `TSK-1504`, `TSK-1505`, `TSK-1506` are checked.
- Access/fallback hardening gate: `TSK-0601`..`TSK-0605` and `TSK-0701`..`TSK-0706` are checked.
- Operator readiness gate: onboarding and operations docs (`TSK-1604`, `TSK-1605`, `TSK-1606`) are current with command examples matching shipped CLI flags.

Mapped TSK IDs:
- Primary: `TSK-0601`, `TSK-0602`, `TSK-0603`, `TSK-0604`, `TSK-0605`, `TSK-0701`, `TSK-0702`, `TSK-0703`, `TSK-0704`, `TSK-0705`, `TSK-0706`, `TSK-1001`, `TSK-1002`, `TSK-1003`, `TSK-1004`, `TSK-1005`, `TSK-1006`, `TSK-1105`, `TSK-1106`, `TSK-1401`, `TSK-1402`, `TSK-1403`, `TSK-1404`, `TSK-1405`, `TSK-1406`, `TSK-1501`, `TSK-1502`, `TSK-1503`, `TSK-1504`, `TSK-1505`, `TSK-1506`, `TSK-1604`, `TSK-1605`, `TSK-1606`.
- Supporting: `TSK-1301`, `TSK-1302`, `TSK-1304`, `TSK-1305`.

## Milestone-to-TSK Rollup (Primary Scope)
- `TSK-1701` -> `TSK-0005`, `TSK-0201..TSK-0204`, `TSK-0401`, `TSK-1601..TSK-1603`
- `TSK-1702` -> `TSK-0301..TSK-0306`, `TSK-0506`, `TSK-0801..TSK-0802`
- `TSK-1703` -> `TSK-0402..TSK-0406`, `TSK-1101..TSK-1104`
- `TSK-1704` -> `TSK-1201..TSK-1206`
- `TSK-1705` -> `TSK-0601..TSK-0605`, `TSK-0701..TSK-0706`, `TSK-1001..TSK-1006`, `TSK-1105..TSK-1106`, `TSK-1401..TSK-1406`, `TSK-1501..TSK-1506`, `TSK-1604..TSK-1606`
