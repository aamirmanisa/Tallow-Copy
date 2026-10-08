# Agent 08 — Phase 1 JSON reports and artifact integrity validation

## Scope

Report-only validation of machine-readable Phase 1 reports and related operations docs.

Inspected paths:

- `artifacts/phase1/phase1_smoke_ladder_report.json`
- `artifacts/doctor/tallow_doctor_report.json`
- `docs/operations/tallow-doctor.md`
- `docs/operations/phase1-smoke-ladder.md`

## Commands and exact outputs

### JSON validity: Phase 1 smoke ladder report

Command:

```bash
python3 -m json.tool artifacts/phase1/phase1_smoke_ladder_report.json >/dev/null
```

Output:

```text

```

Exit code: `0`

Result: valid JSON.

### JSON validity: Tallow doctor report

Command:

```bash
python3 -m json.tool artifacts/doctor/tallow_doctor_report.json >/dev/null
```

Output:

```text

```

Exit code: `0`

Result: valid JSON.

### Requested key-field extraction

Command:

```bash
python3 - <<'PY'
import json
from pathlib import Path

paths = [
    Path('artifacts/phase1/phase1_smoke_ladder_report.json'),
    Path('artifacts/doctor/tallow_doctor_report.json'),
]
fields = ('schema_version', 'summary', 'active_blockers', 'report', 'generated_at', 'root', 'binary')
for path in paths:
    data = json.loads(path.read_text())
    print(f'## {path}')
    for field in fields:
        if field in data:
            value = data[field]
            print(f'{field}: {json.dumps(value, sort_keys=True)}')
    print()
PY
```

Output:

```text
## artifacts/phase1/phase1_smoke_ladder_report.json
schema_version: 1
summary: {"fail": 0, "pass": 17, "warn": 0}
active_blockers: []

## artifacts/doctor/tallow_doctor_report.json
schema_version: 1
summary: {"fail": 0, "pass": 12, "warn": 0}
```

Exit code: `0`

### Artifact identity / integrity summary

Command:

```bash
python3 - <<'PY'
import hashlib, json
from pathlib import Path

paths = [
    Path('artifacts/phase1/phase1_smoke_ladder_report.json'),
    Path('artifacts/doctor/tallow_doctor_report.json'),
]
for path in paths:
    raw = path.read_bytes()
    data = json.loads(raw)
    print(f'## {path}')
    print(f'size_bytes: {len(raw)}')
    print(f'sha256: {hashlib.sha256(raw).hexdigest()}')
    print(f'passed: {data.get("passed")}')
    print(f'name: {data.get("name")}')
    print(f'target: {data.get("target")}')
    print(f'report_path: {data.get("report_path")}')
    print(f'repo_root: {data.get("repo_root")}')
    print(f'tallow_binary: {data.get("tallow_binary")}')
    print(f'current_exe: {data.get("current_exe")}')
    print(f'started_at: {data.get("started_at")}')
    print(f'finished_at: {data.get("finished_at")}')
    print(f'check_count: {len(data.get("results", data.get("checks", [])))}')
    print()
PY
```

Output:

```text
## artifacts/phase1/phase1_smoke_ladder_report.json
size_bytes: 55794
sha256: f7ef4696a98dd737c9ef4283097c7386c764e27391344f62ef6f421c4aba122a
passed: True
name: phase1_smoke_ladder
target: linux-cachyos
report_path: /mnt/Personal/Nixe/artifacts/phase1/phase1_smoke_ladder_report.json
repo_root: /mnt/Personal/Nixe
tallow_binary: /mnt/Personal/Nixe/target/debug/tallow
current_exe: None
started_at: 2026-06-12T13:39:19.293174+00:00
finished_at: 2026-06-12T13:39:21.352700+00:00
check_count: 17

## artifacts/doctor/tallow_doctor_report.json
size_bytes: 3798
sha256: 0a1a36d825f51e5e849d9d3dd50d649b52eb9dbca8d0d7ef0b5bafdeb249d0b7
passed: True
name: tallow_doctor
target: linux-cachyos
report_path: /mnt/Personal/Nixe/artifacts/doctor/tallow_doctor_report.json
repo_root: /mnt/Personal/Nixe
tallow_binary: None
current_exe: /mnt/Personal/Nixe/target/debug/tallow
started_at: 2026-06-12T13:39:21.055794907+00:00
finished_at: 2026-06-12T13:39:21.320735272+00:00
check_count: 12
```

Exit code: `0`

## JSON validity and key fields

### `artifacts/phase1/phase1_smoke_ladder_report.json`

- JSON validity: valid (`json.tool` exit `0`).
- `schema_version`: `1`
- `name`: `phase1_smoke_ladder`
- `target`: `linux-cachyos`
- `passed`: `true`
- `summary`: `pass=17`, `warn=0`, `fail=0`
- `active_blockers`: `[]`
- `repo_root`: `/mnt/Personal/Nixe`
- `tallow_binary`: `/mnt/Personal/Nixe/target/debug/tallow`
- `report_path`: `/mnt/Personal/Nixe/artifacts/phase1/phase1_smoke_ladder_report.json`
- `started_at`: `2026-06-12T13:39:19.293174+00:00`
- `finished_at`: `2026-06-12T13:39:21.352700+00:00`
- Per-rung entries: `17`
- SHA-256: `f7ef4696a98dd737c9ef4283097c7386c764e27391344f62ef6f421c4aba122a`

### `artifacts/doctor/tallow_doctor_report.json`

- JSON validity: valid (`json.tool` exit `0`).
- `schema_version`: `1`
- `name`: `tallow_doctor`
- `target`: `linux-cachyos`
- `passed`: `true`
- `summary`: `pass=12`, `warn=0`, `fail=0`
- Top-level `active_blockers`: not present.
- Per-check `blocker_ids`: present on checks inspected; all observed arrays are empty.
- `repo_root`: `/mnt/Personal/Nixe`
- `current_exe`: `/mnt/Personal/Nixe/target/debug/tallow`
- `report_path`: `/mnt/Personal/Nixe/artifacts/doctor/tallow_doctor_report.json`
- `started_at`: `2026-06-12T13:39:21.055794907+00:00`
- `finished_at`: `2026-06-12T13:39:21.320735272+00:00`
- Check entries: `12`
- SHA-256: `0a1a36d825f51e5e849d9d3dd50d649b52eb9dbca8d0d7ef0b5bafdeb249d0b7`

## Expected report paths from operations docs

### `docs/operations/phase1-smoke-ladder.md`

The doc states that the script defaults to:

- `tallow binary: target/debug/tallow`
- `report path: artifacts/phase1/phase1_smoke_ladder_report.json`

The actual JSON report matches the expected relative path via absolute `report_path`:

- `/mnt/Personal/Nixe/artifacts/phase1/phase1_smoke_ladder_report.json`

The doc also says the JSON report includes schema/version metadata, fresh-shell metadata, pass/warn/fail summary, active blocker IDs, and per-rung command/exit/output/blocker mapping. The inspected report contains those categories.

### `docs/operations/tallow-doctor.md`

The doc states that `tallow doctor` writes a machine-readable report to:

- `artifacts/doctor/tallow_doctor_report.json`

The actual JSON report matches the expected relative path via absolute `report_path`:

- `/mnt/Personal/Nixe/artifacts/doctor/tallow_doctor_report.json`

The doc states the report is written via a temporary same-directory JSON file and then renamed into place. I did not rerun `tallow doctor`; this report validates the existing artifact only.

## Gaps / observations

- Both JSON files are syntactically valid and report successful Phase 1 status (`passed: true`, zero failures, zero warnings).
- The smoke ladder report has top-level `active_blockers: []`; the doctor report does not have a top-level `active_blockers` field, though each check has `blocker_ids` and the inspected summary has no failures/warnings.
- Neither report has top-level fields literally named `report`, `generated_at`, `root`, or `binary`. Existing equivalent fields are:
  - `report_path` for report location.
  - `started_at` / `finished_at` for timing; no single `generated_at` field.
  - `repo_root` for root.
  - `tallow_binary` in the smoke ladder report and `current_exe` in the doctor report.
- The smoke ladder report includes long captured cargo warning output in several result entries. That does not affect JSON validity or pass/fail status.
- No artifact path mismatch found between docs and reports.

## Confidence

High. The two assigned report artifacts were parsed by `json.tool`, key fields were extracted with Python, report paths were cross-checked against the operations docs, and SHA-256 digests were recorded for artifact identity.
