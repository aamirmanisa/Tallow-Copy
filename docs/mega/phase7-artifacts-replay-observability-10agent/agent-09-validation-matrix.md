# Phase 7 Agent 09 — Validation Matrix

Phase: `phase7-artifacts-replay-observability` — artifact bundles, replay, exports, dashboards, and observability  
Scope: report-only validation matrix.  
Repository: `/mnt/Personal/Nixe`  
Agent output: `docs/mega/phase7-artifacts-replay-observability-10agent/agent-09-validation-matrix.md`

## Executive verdict

**Phase 7 is not acceptance-ready in the current inspected state.** The repo currently has Phase 7-oriented PowerShell scripts for bundle packaging, failure replay, metrics extraction, and domain dashboards, plus architecture docs, but:

- the active platform is Linux/CachyOS and neither `pwsh` nor `powershell` is available;
- no `tests/**artifact**` or `tests/**replay**` files were found;
- no `artifacts/phase7/**` proof artifacts were found;
- `scripts/replay_failed_requests.ps1` contains a `-DryRun` switch but live `Invoke-WebRequest` is the non-dry-run path, so acceptance must prove dry-run/fail-closed replay is the default or otherwise strictly gated before any live replay can occur;
- shared status docs are present, but they do not yet mention Phase 7, as expected before serial integration/final QA.

A small amount of positive baseline evidence exists: the two Phase 2 request-plan run manifests hash-check clean, and both explicitly record `safe_to_replay=False` plus `requires_approval=True`. That is the right safety posture for replay inputs, but Phase 7 still needs local Linux-native proof artifacts/tests before acceptance.

## Commands run and exact outputs

All commands were local-only. I did **not** run live replay, scraping/crawling, secret/vault operations, destructive delete/purge, deployment, paid APIs, or Windows-support work.

### 1. CWD and scoped dirty state

Command:

```bash
pwd
printf '\n--- scoped status ---\n'
git status --short -- docs/mega/phase7-artifacts-replay-observability-10agent scripts/replay_failed_requests.ps1 scripts/extract_run_metrics.ps1 scripts/build_domain_dashboard.ps1 scripts/package_artifact_bundle.ps1 docs/architecture/artifact-bundle.md docs/architecture/launch-report-schema.md docs/operations tests artifacts/phase7 .hermes/project-memory.md docs/mega/tallow-1000x-blocker-register.md docs/mega/tallow-1000x-capability-matrix.md docs/mega/tallow-1000x-phase-execution-log.md
```

Output:

```text
/mnt/Personal/Nixe

--- scoped status ---
 M tests/browser_codegen_integration.rs
 M tests/compiler_bench.rs
 M tests/fixtures/copy_dir.tl
 M tests/fixtures/copy_single.tl
 M tests/fixtures/filter_test.tl
 M tests/fixtures/stdlib_codegen_test.tl
 M tests/fuzz_safety.rs
 M tests/perf_binary_startup.rs
 M tests/perf_install.rs
 M tests/pkg_archive.rs
 M tests/pkg_cache.rs
 M tests/pkg_cli.rs
 M tests/pkg_import.rs
 M tests/pkg_lockfile.rs
 M tests/pkg_manifest.rs
 M tests/pkg_registry.rs
 M tests/pkg_resolver.rs
 M tests/stdlib_dispatch.rs
 M tests/stdlib_fs.rs
 M tests/stdlib_json.rs
 M tests/stdlib_math_env.rs
 M tests/stdlib_rand.rs
 M tests/stdlib_time_log.rs
?? .hermes/project-memory.md
?? docs/architecture/artifact-bundle.md
?? docs/architecture/launch-report-schema.md
?? docs/mega/phase7-artifacts-replay-observability-10agent/
?? docs/mega/tallow-1000x-blocker-register.md
?? docs/mega/tallow-1000x-capability-matrix.md
?? docs/mega/tallow-1000x-phase-execution-log.md
?? docs/operations/
?? scripts/build_domain_dashboard.ps1
?? scripts/extract_run_metrics.ps1
?? scripts/package_artifact_bundle.ps1
?? scripts/replay_failed_requests.ps1
?? tests/AGENTS.override.md
?? tests/__pycache__/
?? tests/browser_contracts.rs
?? tests/browser_fallback_service.rs
?? tests/browser_flow_runtime_integration.rs
?? tests/copy_engine_basic.rs
?? tests/copy_engine_contract.rs
?? tests/extraction_rows.rs
?? tests/perf_copy_engine.rs
?? tests/test_phase2_request_plan_builder.py
?? tests/test_phase2_request_plan_runner.py
?? tests/test_phase2_stdlib_surface_manifest.py
?? tests/test_phase5_extraction_rows.py
?? tests/test_phase6_queue_scheduler.py
```

### 2. Tool availability and Phase 7 surface inventory

Command:

```bash
printf '%s\n' '--- tools ---'
python3 --version
cargo --version
rustc --version
printf '%s\n' '' '--- powershell availability ---'
command -v pwsh || command -v powershell || true
printf '%s\n' '' '--- phase7 surface inventory ---'
python3 - <<'PY'
from pathlib import Path
root=Path('/mnt/Personal/Nixe')
patterns={
 'replay_scripts': 'scripts/replay_*',
 'metrics_scripts': 'scripts/extract_run_metrics.*',
 'dashboard_scripts': 'scripts/build_domain_dashboard.*',
 'bundle_scripts': 'scripts/package_artifact_bundle.*',
 'artifact_tests': 'tests/**/*artifact*',
 'replay_tests': 'tests/**/*replay*',
 'phase7_artifacts': 'artifacts/phase7/**/*',
 'phase7_reports': 'docs/mega/phase7-artifacts-replay-observability-10agent/*',
}
for name, pat in patterns.items():
    matches=sorted(p for p in root.glob(pat) if p.is_file())
    print(f'{name}: {len(matches)}')
    for p in matches[:20]:
        print('  '+str(p.relative_to(root)))
PY
```

Output:

```text
--- tools ---
Python 3.11.14
cargo 1.96.0 (30a34c682 2026-05-25)
rustc 1.96.0 (ac68faa20 2026-05-25)

--- powershell availability ---

--- phase7 surface inventory ---
replay_scripts: 1
  scripts/replay_failed_requests.ps1
metrics_scripts: 1
  scripts/extract_run_metrics.ps1
dashboard_scripts: 1
  scripts/build_domain_dashboard.ps1
bundle_scripts: 1
  scripts/package_artifact_bundle.ps1
artifact_tests: 0
replay_tests: 0
phase7_artifacts: 0
phase7_reports: 2
  docs/mega/phase7-artifacts-replay-observability-10agent/README.md
  docs/mega/phase7-artifacts-replay-observability-10agent/preflight-git-status-short.txt
```

### 3. Existing Phase 2 artifact manifest hash checks

Command:

```bash
python3 - <<'PY'
import hashlib, json
from pathlib import Path
root=Path('/mnt/Personal/Nixe')
manifests=sorted(root.glob('artifacts/phase2/request-plan-runs/*/artifact_manifest.json'))
print(f'manifests_found={len(manifests)}')
for manifest in manifests:
    doc=json.loads(manifest.read_text())
    failed=[]
    checked=0
    for item in doc.get('files', []):
        if not item.get('exists'):
            continue
        rel=Path(item.get('path',''))
        candidates=[root/rel, manifest.parent/rel]
        path=next((p for p in candidates if p.exists()), None)
        if path is None:
            failed.append(f"missing:{item.get('path')}")
            continue
        actual=hashlib.sha256(path.read_bytes()).hexdigest()
        checked += 1
        if actual != item.get('sha256'):
            failed.append(f"hash:{item.get('path')}")
    replay=doc.get('replay', {})
    print(f"{manifest.relative_to(root)}: schema={doc.get('schema_version')} files_checked={checked} failures={len(failed)} replay_safe={replay.get('safe_to_replay')} requires_approval={replay.get('requires_approval')}")
    for f in failed[:10]:
        print('  '+f)
PY
```

Output:

```text
manifests_found=2
artifacts/phase2/request-plan-runs/live-policy-preflight-proof/artifact_manifest.json: schema=tallow.artifact_manifest.v1 files_checked=3 failures=0 replay_safe=False requires_approval=True
artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof/artifact_manifest.json: schema=tallow.artifact_manifest.v1 files_checked=12 failures=0 replay_safe=False requires_approval=True
```

### 4. Status-doc presence and Phase 7 update check

Command:

```bash
python3 - <<'PY'
from pathlib import Path
root=Path('/mnt/Personal/Nixe')
status_docs=[
 '.hermes/project-memory.md',
 'docs/mega/tallow-1000x-blocker-register.md',
 'docs/mega/tallow-1000x-capability-matrix.md',
 'docs/mega/tallow-1000x-phase-execution-log.md',
]
for rel in status_docs:
    p=root/rel
    text=p.read_text() if p.exists() else ''
    print(f'{rel}: exists={p.exists()} phase6_mentions={text.count("Phase 6") + text.count("phase6")} phase7_mentions={text.count("Phase 7") + text.count("phase7")} last_updated_line={next((line for line in text.splitlines()[:8] if "Last" in line or "Status" in line), "")[:120]}')
PY
```

Output:

```text
.hermes/project-memory.md: exists=True phase6_mentions=1 phase7_mentions=0 last_updated_line=Last updated: 2026-06-13 04:07 UTC
docs/mega/tallow-1000x-blocker-register.md: exists=True phase6_mentions=1 phase7_mentions=0 last_updated_line=Status: Phase 0/1 report-only batch integrated baseline
docs/mega/tallow-1000x-capability-matrix.md: exists=True phase6_mentions=0 phase7_mentions=0 last_updated_line=Status: Phase 0/1 report-only batch integrated baseline
docs/mega/tallow-1000x-phase-execution-log.md: exists=True phase6_mentions=1 phase7_mentions=0 last_updated_line=Last integrated: 2026-06-13 04:07 UTC
```

Common status-doc presence gate command:

```bash
python3 -c "from pathlib import Path; root=Path('/mnt/Personal/Nixe'); [(_ for _ in ()).throw(AssertionError(rel)) for rel in ['.hermes/project-memory.md','docs/mega/tallow-1000x-blocker-register.md','docs/mega/tallow-1000x-capability-matrix.md','docs/mega/tallow-1000x-phase-execution-log.md'] if not (root/rel).exists()]; print('status docs present')"
```

Output:

```text
status docs present
```

### 5. Phase 1 smoke gate feasibility check

I did not run the canonical Phase 1 smoke gate because this report-only agent is allowed to write only this report file and the smoke command writes a JSON report under `artifacts/phase1` by default. I inspected its CLI and existing report instead.

Command:

```bash
python3 scripts/phase1_smoke_ladder.py --help
```

Output:

```text
usage: phase1_smoke_ladder.py [-h] [--tallow-binary TALLOW_BINARY]
                              [--report-path REPORT_PATH] [--skip-build]
                              [--skip-targeted-tests]

Run Linux/CachyOS Phase 1 Tallow smoke ladder

options:
  -h, --help            show this help message and exit
  --tallow-binary TALLOW_BINARY
                        Tallow binary to smoke test
  --report-path REPORT_PATH
                        JSON report output path
  --skip-build          Do not run cargo build --bin tallow before binary
                        checks
  --skip-targeted-tests
                        Skip targeted browser/codegen regression tests
```

Command:

```bash
python3 - <<'PY'
import json
from pathlib import Path
p=Path('artifacts/phase1/phase1_smoke_ladder_report.json')
doc=json.loads(p.read_text())
print(f'exists={p.exists()}')
print(f'passed={doc.get("passed")}')
print(f'summary={doc.get("summary")}')
print(f'active_blockers={doc.get("active_blockers")}')
print(f'finished_at={doc.get("finished_at")}')
PY
```

Output:

```text
exists=True
passed=True
summary={'pass': 14, 'warn': 0, 'fail': 0}
active_blockers=[]
finished_at=2026-06-13T04:32:02.497780+00:00
```

### 6. Static probes for Phase 7 scripts

Command:

```bash
python3 - <<'PY'
from pathlib import Path
root=Path('/mnt/Personal/Nixe')
checks=[
 ('replay default dry-run switch only', 'scripts/replay_failed_requests.ps1', '[switch]$DryRun'),
 ('replay live invoke present', 'scripts/replay_failed_requests.ps1', 'Invoke-WebRequest'),
 ('bundle sha256 present', 'scripts/package_artifact_bundle.ps1', 'Get-FileHash'),
 ('bundle force delete guard', 'scripts/package_artifact_bundle.ps1', 'Refusing recursive delete outside safe root'),
 ('metrics schema output', 'scripts/extract_run_metrics.ps1', 'run-metrics.v1'),
 ('dashboard dry-run supported', 'scripts/build_domain_dashboard.ps1', '[switch]$DryRun'),
 ('dashboard schema output', 'scripts/build_domain_dashboard.ps1', 'tallow.domain.dashboard.v1'),
]
for label, rel, needle in checks:
    text=(root/rel).read_text()
    print(f'{label}: {rel}: contains={needle in text}')
PY
```

Output:

```text
replay default dry-run switch only: scripts/replay_failed_requests.ps1: contains=True
replay live invoke present: scripts/replay_failed_requests.ps1: contains=True
bundle sha256 present: scripts/package_artifact_bundle.ps1: contains=True
bundle force delete guard: scripts/package_artifact_bundle.ps1: contains=True
metrics schema output: scripts/extract_run_metrics.ps1: contains=True
dashboard dry-run supported: scripts/build_domain_dashboard.ps1: contains=True
dashboard schema output: scripts/build_domain_dashboard.ps1: contains=True
```

## Required gates from `.hermes/phase-autopilot.yaml`

Phase 7 objective: turn Phase 2 artifact manifests into replay/export/metrics/dashboard flows validated locally and compatible with later production phases.

Allowed Phase 7 scope from autopilot:

- `scripts/replay_*`
- `scripts/extract_run_metrics.*`
- `scripts/build_domain_dashboard.*`
- `scripts/package_artifact_bundle.*`
- `docs/operations/**`
- `docs/architecture/artifact-bundle.md`
- `docs/architecture/launch-report-schema.md`
- `tests/**artifact**`
- `tests/**replay**`
- `artifacts/phase7/**`
- `docs/mega/**`
- `.hermes/project-memory.md`

Preferred first slice from autopilot:

1. verify artifact manifest hashes after final report writes;
2. local replay dry-run default;
3. metrics extraction from Phase 2 proof reports;
4. dashboard/report fixture with no live I/O.

Required Phase 7 gate:

```bash
python3 scripts/phase1_smoke_ladder.py --skip-build --skip-targeted-tests
```

Common final gates:

```bash
python3 scripts/phase1_smoke_ladder.py --skip-build --skip-targeted-tests
python3 -c "from pathlib import Path; root=Path('/mnt/Personal/Nixe'); [(_ for _ in ()).throw(AssertionError(rel)) for rel in ['.hermes/project-memory.md','docs/mega/tallow-1000x-blocker-register.md','docs/mega/tallow-1000x-capability-matrix.md','docs/mega/tallow-1000x-phase-execution-log.md'] if not (root/rel).exists()]; print('status docs present')"
```

Human/stop gates that must block acceptance if required:

- live replay;
- live external scraping/crawling;
- data purge, retention deletion, destructive migration, destructive rewrite;
- secrets/vault/credential configuration;
- production legal/compliance policy choices;
- deployment, publishing, release tagging, package upload, remote service changes;
- paid API or large external service cost exposure;
- Windows support unless explicitly requested.

## Validation matrix

| ID | Requirement / acceptance target | Command / proof to run after serial integration | Expected output | Current observed output | Status / blocker |
|---|---|---|---|---|---|
| V-01 | Phase 7 remains local-only and no live replay/scraping occurs by default | Audit commands; inspect replay CLI; run replay only with fixture and explicit dry-run/default-local mode | No live network I/O; replay report says `dry_run=true`; any live mode requires human approval and a distinct command flag | This agent did not run replay. Static probe shows `scripts/replay_failed_requests.ps1` has `[switch]$DryRun` and `Invoke-WebRequest`; non-dry-run path can perform live HTTP | **Block acceptance unless replay defaults fail-closed/dry-run or final gates prove live replay cannot occur accidentally.** |
| V-02 | Active Linux/CachyOS platform has runnable Phase 7 tooling | `command -v pwsh || command -v powershell || true`; inventory script paths; run focused local proof commands | Either Linux-native scripts exist, or PowerShell runtime is an explicit available local dependency; Phase 7 proof commands run on `/mnt/Personal/Nixe` | PowerShell availability output was empty; only Phase 7 scripts found are `.ps1` | **Block acceptance** on Linux unless serial integration adds Linux-native equivalents or validated local runtime dependency. No Windows support claim. |
| V-03 | Artifact bundle packaging copies files and verifies SHA-256 | Proposed Linux-safe proof: package Phase 2 local proof into `artifacts/phase7/<bundle-proof>/`, then independently hash-check every manifest entry | `bundle_manifest.json` schema `tallow.artifact.bundle.v1`; `files_total > 0`; source/bundled hashes match; optional zip hash matches | Existing `package_artifact_bundle.ps1` contains `Get-FileHash` and copy hash comparison, but not executable here; no `artifacts/phase7/**` | **Pending / currently missing runnable proof.** |
| V-04 | Existing Phase 2 artifact manifests are valid replay/export inputs | Hash verifier over `artifacts/phase2/request-plan-runs/*/artifact_manifest.json` | Every listed file exists and SHA-256 matches; replay metadata blocks unsafe default replay | `manifests_found=2`; local proof checked 12 files with 0 failures; live-policy proof checked 3 files with 0 failures; both `safe_to_replay=False requires_approval=True` | **Pass for baseline input integrity; not sufficient for Phase 7 closure.** |
| V-05 | Artifact hashes are verified after final report writes | After serial integration and final reports, run an independent hash verifier over `artifacts/phase7/**/artifact_manifest.json` and any bundle manifests | `failures=0`; manifest includes final report/doc artifacts only after those files are complete; no stale hashes | No Phase 7 artifacts found | **Block acceptance until Phase 7 manifests exist and hash-check clean after final report writes.** |
| V-06 | Local replay dry-run default exists and is tested | Proposed: `python3 -m unittest discover -s tests -p '*replay*.py' -v`; plus local fixture replay command that writes report under `artifacts/phase7/replay-dry-run-proof/` | Tests pass; report schema like `tallow.failure_replay.v1`; `dry_run=true`; `replay_attempted` counts candidates without network; candidate URLs/headers are redacted/gated | `replay_tests: 0`; PS1 replay supports `-DryRun` but live path exists and cannot be executed here | **Missing / should block.** |
| V-07 | Replay refuses unsafe input metadata | Negative test using Phase 2 manifests where `safe_to_replay=false` and `requires_approval=true` | Non-zero or dry-run-only refusal unless explicit approval flag is passed; no network attempted | Phase 2 manifests correctly mark unsafe replay, but current replay script proof against those flags was not found/run | **Missing proof; should block if not enforced.** |
| V-08 | Metrics extraction from Phase 2 proof reports | Proposed local command/test over Phase 2 proof artifacts; output `run_metrics.json` / `.md` under `artifacts/phase7/metrics-proof/` | Schema `run-metrics.v1`; counts include local Phase 2 proof totals; latency unavailable/status fields are explicit, not fabricated; no live I/O | Static probe found `run-metrics.v1` in PS1; no Linux-run proof; no Phase 7 metrics artifacts | **Missing runnable proof.** |
| V-09 | Domain dashboard/report fixture with no live I/O | Proposed test/command over local fixture with CSV/full JSON artifacts; output `domain_dashboard.json` and `.csv` under `artifacts/phase7/dashboard-proof/` | Schema `tallow.domain.dashboard.v1`; domains/counts/status distribution deterministic; `--dry-run` preview does not write or fetch | Static probe found dashboard `-DryRun` and schema string; no tests/artifacts; PS1 not runnable here | **Missing runnable proof.** |
| V-10 | Focused artifact/replay tests exist | `python3 -m unittest discover -s tests -p '*artifact*.py' -v`; `python3 -m unittest discover -s tests -p '*replay*.py' -v` or equivalent local tests | Meaningful tests pass for bundling hash integrity, replay dry-run/refusal, metrics extraction, dashboard generation, path safety, redaction/non-secrets | Inventory: `artifact_tests: 0`, `replay_tests: 0` | **Block acceptance until tests/probes are added and pass.** |
| V-11 | Destructive delete/purge is absent or guarded | Static review plus tests around overwrite/force behavior | No recursive delete outside `artifacts/phase7/**` or controlled bundle root; `--force`/overwrite refuses unsafe paths | Bundle script contains safe-root guard string `Refusing recursive delete outside safe root`, but no runnable test here | **Partial static evidence; needs runnable test/proof.** |
| V-12 | Secrets and sensitive headers are not emitted in Phase 7 reports | Fixture with token-like headers/body; inspect output artifacts | Reports redact or omit secrets; no `Authorization`, `Bearer`, API key, cookie/session material in outputs | No Phase 7 output artifacts to inspect | **Pending; should block if unproven.** |
| V-13 | Status docs are updated only after QA PASS | Run status-doc presence gate; inspect Phase 7 status mentions after final QA | Docs present; after QA PASS they record Phase 7 acceptance packet, boundary, non-claims, artifact paths, and no live/production overclaims | Docs are present; current scan shows `phase7_mentions=0` in all four status docs | **Expected pre-integration; block final acceptance if still absent after QA PASS.** |
| V-14 | Common Phase 1 smoke regression passes after integration | `python3 scripts/phase1_smoke_ladder.py --skip-build --skip-targeted-tests` | Exit 0; output includes `Summary: pass=14 warn=0 fail=0`; report active blockers empty | Not run by this report-only agent due report write side effect. Existing report says `passed=True`, `pass=14 warn=0 fail=0`, `active_blockers=[]` | **Feasible but must be rerun by integration/final QA.** |
| V-15 | Final independent QA PASS exists | Inspect `docs/mega/phase7-artifacts-replay-observability-10agent/final-independent-qa-report.md` after serial integration | Verdict `PASS` for local artifact/replay/metrics proof only, with command outputs and non-claims | File not present in current Phase 7 report dir | **Block acceptance until present and PASS.** |

## Recommended focused local gate sequence after serial integration

Use Linux-native commands if available. If the implementation remains PowerShell-only, the final QA must either install/use an explicitly approved local PowerShell runtime or block acceptance for the Linux/CachyOS target. Replace fixture paths with the actual Phase 7 fixtures/artifact roots created by integration.

1. **Static/run-readiness inventory**

   ```bash
   command -v pwsh || command -v powershell || true
   python3 - <<'PY'
   from pathlib import Path
   root=Path('/mnt/Personal/Nixe')
   for pat in ['scripts/replay_*','scripts/extract_run_metrics.*','scripts/build_domain_dashboard.*','scripts/package_artifact_bundle.*','tests/**/*artifact*','tests/**/*replay*','artifacts/phase7/**/*']:
       matches=sorted(p for p in root.glob(pat) if p.is_file())
       print(pat, len(matches))
       for p in matches[:20]: print(' ', p.relative_to(root))
   PY
   ```

   Expected: runnable local tooling exists; tests/proof artifacts exist after integration.

2. **Focused unit tests**

   ```bash
   python3 -m unittest discover -s tests -p '*artifact*.py' -v
   python3 -m unittest discover -s tests -p '*replay*.py' -v
   ```

   Expected: all tests pass and cover bundle hash integrity, replay dry-run/refusal, metrics extraction, dashboard output, path safety, redaction, and no-live default behavior.

3. **Phase 2 manifest baseline hash check**

   ```bash
   python3 - <<'PY'
   import hashlib, json
   from pathlib import Path
   root=Path('/mnt/Personal/Nixe')
   failures=[]
   for manifest in sorted(root.glob('artifacts/phase2/request-plan-runs/*/artifact_manifest.json')):
       doc=json.loads(manifest.read_text())
       for item in doc.get('files', []):
           if not item.get('exists'): continue
           rel=Path(item.get('path',''))
           path=next((p for p in [root/rel, manifest.parent/rel] if p.exists()), None)
           if path is None or hashlib.sha256(path.read_bytes()).hexdigest()!=item.get('sha256'):
               failures.append(f'{manifest}:{item.get("path")}')
       replay=doc.get('replay', {})
       if replay.get('safe_to_replay') is not False or replay.get('requires_approval') is not True:
           failures.append(f'{manifest}: unsafe replay metadata')
   print(f'phase2_manifest_failures={len(failures)}')
   for f in failures: print(f)
   raise SystemExit(1 if failures else 0)
   PY
   ```

   Expected: `phase2_manifest_failures=0`.

4. **Bundle proof over a local fixture**

   Expected command shape, Linux-native preferred:

   ```bash
   python3 scripts/package_artifact_bundle.py \
     --launch-dir artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof \
     --output-root artifacts/phase7/bundle-proof \
     --bundle-name phase2-local-proof-bundle
   ```

   Expected: emits `bundle_manifest.json` with schema `tallow.artifact.bundle.v1`, copies only local files, and independent hash verification returns `failures=0`.

5. **Replay dry-run proof**

   Expected command shape, Linux-native preferred:

   ```bash
   python3 scripts/replay_failed_requests.py \
     --input-path artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof \
     --report-path artifacts/phase7/replay-dry-run-proof/failure_replay_report.json \
     --dry-run
   ```

   Expected: report schema `tallow.failure_replay.v1`; `dry_run=true`; no live network; no secrets; candidates counted deterministically. A negative test without dry-run or without approval should fail closed.

6. **Metrics extraction proof**

   ```bash
   python3 scripts/extract_run_metrics.py \
     --input-path artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof \
     --output-json-path artifacts/phase7/metrics-proof/run_metrics.json \
     --output-markdown-path artifacts/phase7/metrics-proof/run_metrics.md
   ```

   Expected: `schema_version=run-metrics.v1`, no fabricated latency/throughput values, local fixture counts are traceable to input files.

7. **Domain dashboard proof**

   ```bash
   python3 scripts/build_domain_dashboard.py \
     --input-path artifacts/phase2/request-plan-runs/local-get-post-graphql-runtime-proof \
     --output-directory artifacts/phase7/dashboard-proof
   ```

   Expected: `domain_dashboard.json` schema `tallow.domain.dashboard.v1`, deterministic `.csv`, no live I/O.

8. **Phase 7 artifact manifest final hash check**

   ```bash
   python3 - <<'PY'
   import hashlib, json
   from pathlib import Path
   root=Path('/mnt/Personal/Nixe')
   failures=[]
   manifests=sorted(root.glob('artifacts/phase7/**/artifact_manifest.json')) + sorted(root.glob('artifacts/phase7/**/bundle_manifest.json'))
   print(f'phase7_manifests={len(manifests)}')
   for manifest in manifests:
       doc=json.loads(manifest.read_text())
       files=doc.get('files', [])
       for item in files:
           rel=Path(item.get('relative_path') or item.get('path') or '')
           candidates=[root/rel, manifest.parent/rel]
           src=item.get('source', {}) if isinstance(item.get('source'), dict) else {}
           bundled=item.get('bundled', {}) if isinstance(item.get('bundled'), dict) else {}
           for label, path_text, sha in [
               ('source', src.get('path'), src.get('sha256')),
               ('bundled', bundled.get('path'), bundled.get('sha256')),
               ('plain', item.get('path'), item.get('sha256')),
           ]:
               if not path_text or not sha: continue
               p=Path(path_text)
               if not p.is_absolute(): p=root/p
               if not p.exists() or hashlib.sha256(p.read_bytes()).hexdigest()!=sha:
                   failures.append(f'{manifest}:{label}:{path_text}')
   print(f'phase7_hash_failures={len(failures)}')
   for f in failures: print(f)
   raise SystemExit(1 if failures else 0)
   PY
   ```

   Expected: `phase7_manifests >= 1`, `phase7_hash_failures=0`.

9. **Common final gates**

   ```bash
   python3 scripts/phase1_smoke_ladder.py --skip-build --skip-targeted-tests
   python3 -c "from pathlib import Path; root=Path('/mnt/Personal/Nixe'); [(_ for _ in ()).throw(AssertionError(rel)) for rel in ['.hermes/project-memory.md','docs/mega/tallow-1000x-blocker-register.md','docs/mega/tallow-1000x-capability-matrix.md','docs/mega/tallow-1000x-phase-execution-log.md'] if not (root/rel).exists()]; print('status docs present')"
   ```

   Expected: Phase 1 smoke exits 0 with `Summary: pass=14 warn=0 fail=0`; status-doc command prints `status docs present`.

## What should block Phase 7 acceptance

Acceptance should be withheld if any of the following are true:

1. The final proof requires live replay, live scraping/crawling, secrets, destructive deletion/purge, deployment, paid API usage, or Windows support.
2. Replay can perform live `Invoke-WebRequest`/HTTP by default without an explicit human-approved live flag and policy preflight.
3. The Phase 7 proof remains PowerShell-only on this Linux/CachyOS host with no available local runtime or Linux-native equivalent.
4. `tests/**artifact**` and `tests/**replay**` remain absent or do not exercise the local proof path.
5. `artifacts/phase7/**` remains absent, lacks manifests, or any manifest hash check fails after final report writes.
6. Metrics/dashboard outputs fabricate latency/throughput or omit explicit `unavailable`/reason fields when source data lacks samples.
7. Bundle packaging can overwrite/delete outside a controlled artifact root, or overwrite behavior is not tested.
8. Phase 2 replay metadata (`safe_to_replay=false`, `requires_approval=true`) is ignored by replay tooling.
9. Common final gates are not rerun after serial integration.
10. Status docs are not updated after final independent QA PASS to record Phase 7 acceptance boundary and non-claims.
11. `final-independent-qa-report.md` is absent or does not explicitly PASS the local-only Phase 7 packet.

## Non-claims preserved

This matrix does **not** claim:

- live replay readiness;
- live external scraping/crawling readiness;
- production incident automation;
- destructive retention/purge readiness;
- vault/secrets/auth readiness;
- production compliance/legal approval;
- benchmark/performance superiority;
- deploy/release readiness;
- Windows support.
