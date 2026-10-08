# Agent 02 — Native Doctor Report Integrity and Implementation Review

Date: 2026-06-12
Workdir reviewed: `/mnt/Personal/Nixe`
Scope: report-only review of native Linux/CachyOS `tallow doctor` behavior, implementation, docs, and existing JSON report integrity.

## Commands run and outputs

### Relevant-file dirty status

Command:

```bash
git -C /mnt/Personal/Nixe status --short -- src/main.rs docs/operations/tallow-doctor.md artifacts/doctor/tallow_doctor_report.json docs/mega/phase1-linux-doctor-smoke-report.md docs/mega/phase1-finalization-10agent/agent-02-doctor-report-integrity.md
```

Output before this report file was written:

```text
M src/main.rs
?? docs/mega/phase1-linux-doctor-smoke-report.md
?? docs/operations/tallow-doctor.md
```

Notes:

- The broader worktree is very dirty; I did not attempt cleanup.
- `artifacts/doctor/tallow_doctor_report.json` was not listed by this scoped status command, so it was not modified relative to index at the time checked.
- This assigned report file did not exist before writing.

### Existing doctor JSON validation

Command:

```bash
python3 -m json.tool /mnt/Personal/Nixe/artifacts/doctor/tallow_doctor_report.json >/tmp/tallow_doctor_report_json_tool.out
```

Observed output from the wrapper command:

```text
json.tool exit=0 output_bytes=4509
```

Focused summary extraction command:

```bash
python3 - <<'PY'
import json
from pathlib import Path
p=Path('/mnt/Personal/Nixe/artifacts/doctor/tallow_doctor_report.json')
with p.open() as f: data=json.load(f)
print('schema_version=', data.get('schema_version'), sep='')
print('name=', data.get('name'), sep='')
print('target=', data.get('target'), sep='')
print('passed=', data.get('passed'), sep='')
print('summary=', data.get('summary'), sep='')
print('report_path=', data.get('report_path'), sep='')
print('repo_root=', data.get('repo_root'), sep='')
print('checks=', len(data.get('checks', [])), sep='')
for c in data.get('checks', []):
    print(f"{c.get('status')}\t{c.get('severity')}\t{c.get('name')}\tblockers={c.get('blocker_ids')}\tcmd={c.get('command')}\tout={c.get('output')!r}")
PY
```

Output:

```text
schema_version=1
name=tallow_doctor
target=linux-cachyos
passed=True
summary={'fail': 0, 'pass': 12, 'warn': 0}
report_path=/mnt/Personal/Nixe/artifacts/doctor/tallow_doctor_report.json
repo_root=/mnt/Personal/Nixe
checks=12
pass	info	platform	blockers=[]	cmd=None	out=''
pass	error	tool:cargo	blockers=[]	cmd=/usr/bin/cargo --version	out='cargo 1.96.0 (30a34c682 2026-05-25)'
pass	error	tool:rustc	blockers=[]	cmd=/usr/bin/rustc --version	out='rustc 1.96.0 (ac68faa20 2026-05-25)'
pass	error	tool:git	blockers=[]	cmd=/usr/bin/git --version	out='git version 2.54.0'
pass	warning	tool:node	blockers=[]	cmd=/usr/bin/node --version	out='v26.1.0'
pass	warning	tool:npm	blockers=[]	cmd=/usr/bin/npm --version	out='11.16.0'
pass	error	artifact-write	blockers=[]	cmd=None	out=''
pass	error	tallow:--version	blockers=[]	cmd=/mnt/Personal/Nixe/target/debug/tallow --version	out='tallow 0.4.0'
pass	error	tallow:version	blockers=[]	cmd=/mnt/Personal/Nixe/target/debug/tallow version	out='tallow 0.4.0\n  platform:    linux\n  arch:        x86_64\n  build:       dev\n  git:         unknown'
pass	error	tallow:browser-path	blockers=[]	cmd=/mnt/Personal/Nixe/target/debug/tallow browser path	out='/usr/bin/chromium'
pass	error	browser:resolver	blockers=[]	cmd=None	out=''
pass	warning	browser:version	blockers=[]	cmd=/usr/bin/chromium --version	out='Chromium 149.0.7827.53 Arch Linux'
```

Active-blocker extraction command:

```bash
python3 - <<'PY'
import json
from pathlib import Path
p=Path('/mnt/Personal/Nixe/artifacts/doctor/tallow_doctor_report.json')
data=json.loads(p.read_text())
active=[]
for c in data['checks']:
    if c['status'] != 'pass' or c.get('blocker_ids'):
        active.append((c['name'], c['status'], c.get('blocker_ids', []), c['message']))
print('active_blocker_checks=', len(active), sep='')
for row in active:
    print(row)
PY
```

Output:

```text
active_blocker_checks=0
```

### Native doctor execution without touching repo artifacts

I found `/mnt/Personal/Nixe/target/debug/tallow` and ran it from a temporary directory so the doctor report write would not alter `/mnt/Personal/Nixe/artifacts/doctor/tallow_doctor_report.json`.

Command:

```bash
set -euo pipefail
TMPDIR_RUN=$(mktemp -d /tmp/tallow-doctor-agent02.XXXXXX)
printf 'tmpdir=%s\n' "$TMPDIR_RUN"
cd "$TMPDIR_RUN"
/mnt/Personal/Nixe/target/debug/tallow doctor
printf 'doctor_exit=0\n'
python3 -m json.tool "$TMPDIR_RUN/artifacts/doctor/tallow_doctor_report.json" >/tmp/tallow_doctor_agent02_temp_json_tool.out
printf 'temp_report_json_tool_exit=0 output_bytes='
wc -c </tmp/tallow_doctor_agent02_temp_json_tool.out
python3 - <<'PY' "$TMPDIR_RUN/artifacts/doctor/tallow_doctor_report.json"
import json, sys
from pathlib import Path
p=Path(sys.argv[1])
data=json.loads(p.read_text())
print('temp_report_path=', data.get('report_path'), sep='')
print('temp_repo_root=', data.get('repo_root'), sep='')
print('temp_summary=', data.get('summary'), sep='')
print('temp_passed=', data.get('passed'), sep='')
print('temp_current_exe=', data.get('current_exe'), sep='')
PY
rm -rf "$TMPDIR_RUN"
```

Output:

```text
tmpdir=/tmp/tallow-doctor-agent02.SuoxOt
Tallow doctor — Linux/CachyOS Phase 1 diagnostics
[PASS] platform: linux-x86_64
[PASS] tool:cargo: found at /usr/bin/cargo
[PASS] tool:rustc: found at /usr/bin/rustc
[PASS] tool:git: found at /usr/bin/git
[PASS] tool:node: found at /usr/bin/node
[PASS] tool:npm: found at /usr/bin/npm
[PASS] artifact-write: writable: /tmp/tallow-doctor-agent02.SuoxOt/artifacts/doctor
[PASS] tallow:--version: current Tallow binary reports --version
[PASS] tallow:version: current Tallow binary reports detailed version
[PASS] tallow:browser-path: Tallow browser path resolved
[PASS] browser:resolver: found: /usr/bin/chromium
[PASS] browser:version: browser version reported
Summary: pass=12 warn=0 fail=0
Report: /tmp/tallow-doctor-agent02.SuoxOt/artifacts/doctor/tallow_doctor_report.json
doctor_exit=0
temp_report_json_tool_exit=0 output_bytes=4554
temp_report_path=/tmp/tallow-doctor-agent02.SuoxOt/artifacts/doctor/tallow_doctor_report.json
temp_repo_root=/tmp/tallow-doctor-agent02.SuoxOt
temp_summary={'fail': 0, 'pass': 12, 'warn': 0}
temp_passed=True
temp_current_exe=/mnt/Personal/Nixe/target/debug/tallow
pwd: error retrieving current directory: getcwd: cannot access parent directories: No such file or directory
```

The final `pwd` warning was caused by deleting the temporary current directory after the run; the command exit code was still `0`.

## Implementation findings

Source inspected: `src/main.rs` doctor implementation at lines 1783-2213, and browser path CLI at lines 6085-6092. Browser resolver implementation inspected in `src/browser/download.rs` lines 581-658.

### Bounded command probes, timeout, and kill handling

Finding: present for native non-Windows doctor command probes.

Evidence:

- `run_command_check` spawns the command with piped stdout/stderr and polls `child.try_wait()`.
- Timeout is checked with `started.elapsed() >= timeout`.
- On timeout it calls `child.kill()` and then `child.wait_with_output()` to collect remaining output.
- On wait errors it also attempts `child.kill()`.
- Tool probes (`cargo`, `rustc`, `git`, `node`, `npm`) use 30s timeouts.
- `tallow --version` and `tallow version` use 30s timeouts.
- `tallow browser path` uses a 60s timeout.
- Browser `--version` uses a 30s timeout.

Gaps / caveats:

- `child.kill()` result is intentionally ignored, and `wait_with_output()` after kill has no second timeout. This is probably acceptable for local probes, but it is not a fully hardened process-reaper abstraction.
- Windows PowerShell doctor path is outside current Linux/CachyOS target and does not use the native timeout wrapper.

### Temp-file plus rename report write

Finding: present.

Evidence from `src/main.rs`:

- Report path is `cwd/artifacts/doctor/tallow_doctor_report.json`.
- Temp path is `report_path.with_extension("json.tmp")`, which yields a same-directory temp file named like `tallow_doctor_report.json.tmp`.
- The code writes pretty JSON to the temp path, then renames it into place with `std::fs::rename(&report_tmp_path, &report_path)?`.
- `docs/operations/tallow-doctor.md` explicitly documents: “The report is written via a temporary same-directory JSON file and then renamed into place.”

Gaps / caveats:

- Temp filename is fixed, not unique per process. Concurrent `tallow doctor` invocations from the same cwd could race on `tallow_doctor_report.json.tmp`.
- No explicit fsync of file or containing directory before/after rename. This is acceptable for Phase 1 diagnostics but not a strongest-possible durability guarantee.

### Required vs advisory checks

Finding: implemented and reflected in report.

Required/failing checks map to `status=fail`, `severity=error`, and non-empty blocker IDs when failing:

- `tool:cargo`, `tool:rustc`, `tool:git` -> `BLK-002`
- `artifact-write` -> `BLK-004`
- `tallow:--version`, `tallow:version` -> `BLK-004`
- `tallow:browser-path`, `browser:resolver` -> `BLK-005`

Advisory checks map to warning status only on failure:

- `tool:node`, `tool:npm` are called with `required=false`.
- `browser:version` is called with `required=false`.

Existing report status:

- `passed=True`
- `summary={'fail': 0, 'pass': 12, 'warn': 0}`
- `active_blocker_checks=0`

Gaps / caveats:

- Passing advisory checks still carry `severity: "warning"`; passing required checks still carry `severity: "error"`. Status is correct, but consumers must not interpret severity alone as an active problem.
- Advisory `browser:version` carries `BLK-005` only when it fails/warns. Docs map BLK-005 to browser resolver or `tallow browser path`; the current behavior is conservative but could surprise consumers if they treat advisory blocker IDs as closure blockers.

### Browser resolver/version evidence

Finding: strong enough for Phase 1 browser-discovery proof.

Evidence:

- `tallow doctor` invokes `tallow:browser-path` by running the current executable with `browser path`.
- The `BrowserAction::Path` CLI path in `src/main.rs` calls `tallow::browser::download::find_installed_chrome()`.
- The doctor also directly calls `tallow::browser::download::find_installed_chrome()` for `browser:resolver`.
- `find_installed_chrome()` searches managed installs first, then system Chrome/Chromium. Linux candidates include `/usr/bin/google-chrome`, `/usr/bin/chromium-browser`, `/usr/bin/chromium`, and `/usr/bin/chromium-browser-stable`.
- Existing report contains:
  - `tallow:browser-path` output: `/usr/bin/chromium`
  - `browser:resolver` message: `found: /usr/bin/chromium`
  - `browser:version` command: `/usr/bin/chromium --version`
  - `browser:version` output: `Chromium 149.0.7827.53 Arch Linux`

Gap / caveat:

- The direct resolver proof stores the found path in `message`, not `output` or a dedicated structured field. This is readable, but a future schema could expose `resolved_browser_path` explicitly.

## Docs/report consistency findings

Files inspected:

- `docs/operations/tallow-doctor.md`
- `artifacts/doctor/tallow_doctor_report.json`
- `docs/mega/phase1-linux-doctor-smoke-report.md`

Findings:

- `docs/operations/tallow-doctor.md` matches implementation: native Linux/CachyOS doctor, report at `artifacts/doctor/tallow_doctor_report.json`, temp+rename write, command probes, required/advisory distinction, and blocker mapping.
- Existing JSON report is valid JSON per `python3 -m json.tool` and structurally consistent with implementation schema version `1`.
- `docs/mega/phase1-linux-doctor-smoke-report.md` matches the current report evidence for summary `pass=12 warn=0 fail=0`, report path, tool versions, browser path `/usr/bin/chromium`, and browser version `Chromium 149.0.7827.53 Arch Linux`.
- The smoke report says Phase 1 Linux/CachyOS runtime/toolchain verification is green and blockers `BLK-002`, `BLK-004`, and `BLK-005` are closed for Phase 1; this is consistent with the JSON report’s zero fail/warn summary and zero active blocker checks.

## Overall assessment

Result: PASS for report integrity and native Linux/CachyOS doctor implementation review.

Active blockers: none found in the checked doctor report.

Confidence: High for the inspected native doctor path, report JSON integrity, and docs/report consistency. Medium-high for process-timeout hardening because the implementation clearly bounds probes and kills on timeout, with the caveats noted above for ignored kill errors, no post-kill wait timeout, and fixed temp filename concurrency behavior.
