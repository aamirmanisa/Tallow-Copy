# Agent 09 — Phase 10 validation matrix and gate proposal

Phase: `phase10-benchmarks-firecrawl`  
Repo: `/mnt/Personal/Nixe`  
Agent: 09  
Scope: report-only validation matrix and gate proposal for benchmark protocol conformance, local/mock artifact integrity, benchmark truthfulness, Firecrawl comparison non-claims, and required gates.

## Executive verdict

**Current Phase 10 acceptance status: FAIL / not yet acceptable.**

The Linux/CachyOS Phase 1 smoke ladder is green, and the Tallow benchmark script parses with warnings, but Phase 10-specific benchmark acceptance is still blocked:

- `BLK-013` remains open: current benchmark scripts do not emit the official protocol artifact contract from `docs/benchmarks/benchmark-protocol.md` (`raw.jsonl`, `summary.json`, `kpi.csv`, `errors.csv`, `system-metrics.json`, per-row `protocol_version`, `manifest_version`, `window_id`, `validation_passed`, etc.).
- `BLK-014` remains open: historical evidence in `docs/benchmarks/monthly-report-2026-04.md` proves launcher/artifact completion with `0%` JSON success, not extraction-quality success.
- `BLK-016` remains open: there is no `scripts/compare_*` or offline Firecrawl comparison harness in `scripts/`; Firecrawl is present as a vendored/self-hosted baseline only.

**Acceptance boundary:** Phase 10 can be accepted only for reproducible benchmark protocol/tooling and local/mock/offline proof artifacts. It must not claim live benchmarking, Firecrawl service readiness, paid API comparison, production scraper readiness, deploy/release readiness, Windows support, or performance superiority without approved benchmark data.

## Evidence sources reviewed

- Phase 10 workspace rules and boundary: `docs/mega/phase10-benchmarks-firecrawl-10agent/README.md` lines 19-27, 42-55, 72-80.
- Official scraper benchmark protocol: `docs/benchmarks/benchmark-protocol.md` lines 13-24, 26-44, 46-81, 83-130.
- Corpus specification: `docs/benchmarks/benchmark-corpus.md` lines 6-18, 27-57.
- No-regression gate doc: `docs/benchmarks/no-regression-thresholds.md` lines 10-29, 52-66.
- Competitor references: `docs/benchmarks/competitor-references.md` lines 26-31 for Firecrawl pricing/concurrency reference use.
- Prior benchmark evidence: `docs/benchmarks/monthly-report-2026-04.md` lines 10-15, 56-67.
- Current Tallow benchmark runner: `scripts/benchmark_all_sites.ps1` lines 1-33, 407-425, 591-607, 1131-1187.
- Current Tallow benchmark workload: `scripts/benchmark_batch_http.tl` lines 1-198.
- Current no-regression script: `scripts/no_regression_gate.ps1` lines 125-237, 251-306.
- Firecrawl self-hosted notes: `firecrawl-self-hosted/SELF_HOST.md` lines 19-24, 131-140, 160-183.
- Firecrawl load test config: `firecrawl-self-hosted/apps/test-suite/load-test.yml` lines 1-27, 40-65.

## Exact commands run and observed outputs

### 1. Workspace/tool discovery

Command:

```bash
pwd && printf '\n--- git status assigned dir ---\n' && git status --short docs/mega/phase10-benchmarks-firecrawl-10agent docs/benchmarks scripts/benchmark_all_sites.ps1 scripts/benchmark_batch_http.tl scripts/no_regression_gate.ps1 scripts/compare_firecrawl_offline.py tests 2>&1 | head -200 && printf '\n--- powershell ---\n' && command -v pwsh || true && printf '\n--- python ---\n' && python3 --version
```

Output:

```text
/mnt/Personal/Nixe

--- git status assigned dir ---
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
?? docs/benchmarks/
?? docs/mega/phase10-benchmarks-firecrawl-10agent/
?? scripts/benchmark_all_sites.ps1
?? scripts/benchmark_batch_http.tl
?? scripts/no_regression_gate.ps1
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
?? tests/test_phase7_artifacts_replay.py
?? tests/test_phase9_compliance_gate.py

--- powershell ---

--- python ---
Python 3.11.14
```

### 2. Required Phase 1 smoke ladder gate

Command:

```bash
python3 scripts/phase1_smoke_ladder.py --skip-build --skip-targeted-tests
```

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
[PASS] tallow-binary-present: found executable: /mnt/Personal/Nixe/target/debug/tallow
[PASS] tallow---version: command completed
[PASS] tallow-version: command completed
[PASS] tallow-doctor: command completed
[PASS] tallow-check-hello: command completed
[PASS] tallow-run-hello: command completed
[PASS] tallow-browser-path: command completed

Summary: pass=14 warn=0 fail=0
Report: /mnt/Personal/Nixe/artifacts/phase1/phase1_smoke_ladder_report.json
```

Note: the smoke ladder writes/updates its Phase 1 report as part of normal execution. That is outside this agent's assigned report path, so final Phase 10 QA should account for this side effect separately from the assigned report file.

### 3. Required file/path presence check

Command:

```bash
python3 - <<'PY'
from pathlib import Path
root=Path('/mnt/Personal/Nixe')
paths=[
 'docs/benchmarks/benchmark-protocol.md',
 'docs/benchmarks/benchmark-corpus.md',
 'docs/benchmarks/competitor-references.md',
 'docs/benchmarks/no-regression-thresholds.md',
 'scripts/benchmark_all_sites.ps1',
 'scripts/benchmark_batch_http.tl',
 'scripts/no_regression_gate.ps1',
 'scripts/compare_firecrawl_offline.py',
 'benchmarks/targets/v1-targets.json',
 'artifacts/phase10',
 'firecrawl-self-hosted/README.md',
]
for p in paths:
    q=root/p
    print(f'{p}: exists={q.exists()} type={"dir" if q.is_dir() else "file" if q.is_file() else "missing"}')
PY
```

Output:

```text
docs/benchmarks/benchmark-protocol.md: exists=True type=file
docs/benchmarks/benchmark-corpus.md: exists=True type=file
docs/benchmarks/competitor-references.md: exists=True type=file
docs/benchmarks/no-regression-thresholds.md: exists=True type=file
scripts/benchmark_all_sites.ps1: exists=True type=file
scripts/benchmark_batch_http.tl: exists=True type=file
scripts/no_regression_gate.ps1: exists=True type=file
scripts/compare_firecrawl_offline.py: exists=False type=missing
benchmarks/targets/v1-targets.json: exists=False type=missing
artifacts/phase10: exists=False type=missing
firecrawl-self-hosted/README.md: exists=True type=file
```

### 4. Static protocol-field presence check

Command:

```bash
python3 - <<'PY'
from pathlib import Path
root=Path('/mnt/Personal/Nixe')
files=['scripts/benchmark_all_sites.ps1','scripts/benchmark_batch_http.tl','scripts/no_regression_gate.ps1']
needles=['protocol_version','manifest_version','window_id','raw.jsonl','summary.json','kpi.csv','errors.csv','system-metrics.json','duration_ms','bytes_received','validation_passed','rss_peak_mb','cpu_seconds','concurrency_level','retry']
for f in files:
    text=(root/f).read_text(errors='replace')
    print(f'[{f}]')
    for n in needles:
        print(f'  {n}: {text.count(n)}')
PY
```

Output:

```text
[scripts/benchmark_all_sites.ps1]
  protocol_version: 0
  manifest_version: 0
  window_id: 0
  raw.jsonl: 0
  summary.json: 0
  kpi.csv: 0
  errors.csv: 0
  system-metrics.json: 0
  duration_ms: 5
  bytes_received: 0
  validation_passed: 0
  rss_peak_mb: 0
  cpu_seconds: 0
  concurrency_level: 0
  retry: 0
[scripts/benchmark_batch_http.tl]
  protocol_version: 0
  manifest_version: 0
  window_id: 0
  raw.jsonl: 0
  summary.json: 0
  kpi.csv: 0
  errors.csv: 0
  system-metrics.json: 0
  duration_ms: 0
  bytes_received: 0
  validation_passed: 0
  rss_peak_mb: 0
  cpu_seconds: 0
  concurrency_level: 0
  retry: 0
[scripts/no_regression_gate.ps1]
  protocol_version: 0
  manifest_version: 0
  window_id: 0
  raw.jsonl: 0
  summary.json: 0
  kpi.csv: 0
  errors.csv: 0
  system-metrics.json: 0
  duration_ms: 0
  bytes_received: 0
  validation_passed: 0
  rss_peak_mb: 0
  cpu_seconds: 0
  concurrency_level: 0
  retry: 0
```

### 5. PowerShell availability check

Command:

```bash
pwsh -NoProfile -Command '$PSVersionTable.PSVersion'
```

Output:

```text
/usr/bin/bash: line 3: pwsh: command not found
```

Exit code: `127`.

### 6. Tallow syntax/static check for benchmark workload

Command:

```bash
./target/debug/tallow check scripts/benchmark_batch_http.tl
```

Output:

```text
warning[W0102]: use of possibly undefined variable `env`
  --> scripts/benchmark_batch_http.tl:16:22
   |
 16 |     let raw_config = env.get("BENCHMARK_CONFIG_JSON")
   |                      ^

warning[W0102]: use of possibly undefined variable `time`
  --> scripts/benchmark_batch_http.tl:56:19
   |
 56 |     let started = time.monotonic()
   |                   ^

warning[W0102]: use of possibly undefined variable `time`
  --> scripts/benchmark_batch_http.tl:58:22
   |
 58 |     let elapsed_ns = time.monotonic() - started
   |                      ^

warning[W0102]: use of possibly undefined variable `time`
  --> scripts/benchmark_batch_http.tl:143:26
   |
143 |         "timestamp_utc": time.now().to_string(),
   |                          ^

warning[W0102]: use of possibly undefined variable `write_file`
  --> scripts/benchmark_batch_http.tl:173:5
   |
173 |     write_file(cfg_output_prefix + "_report.json", json.stringify(report))
   |     ^

warning[W0102]: use of possibly undefined variable `json`
  --> scripts/benchmark_batch_http.tl:173:52
   |
173 |     write_file(cfg_output_prefix + "_report.json", json.stringify(report))
   |                                                    ^

warning[W0102]: use of possibly undefined variable `write_file`
  --> scripts/benchmark_batch_http.tl:174:5
   |
174 |     write_file(cfg_output_prefix + "_responses.csv", rows.join("\n"))
   |     ^

warning[W0102]: use of possibly undefined variable `write_file`
  --> scripts/benchmark_batch_http.tl:192:5
   |
192 |     write_file(cfg_output_prefix + "_summary.txt", summary.join("\n"))
   |     ^

warning[W1900]: function `main` contains network operations but has no @cra_class classification
  --> scripts/benchmark_batch_http.tl:1:1
   |
  1 | fn main() {
   | ^

check passed: 1 items, 9 warning(s)
```

## Validation matrix

Legend: **PASS** = acceptable now; **FAIL** = blocks Phase 10 acceptance; **N/A** = not claimable in this phase or needs human approval.

| Area | Required validation | Current evidence | Status | PASS criteria | FAIL criteria / blocker | Exact Linux/CachyOS gate command |
|---|---|---:|---:|---|---|---|
| Workspace boundary | Only assigned Phase 10 report file modified by agent-09; no unrelated reverts/destructive work. | Worktree was already dirty; required smoke ladder wrote Phase 1 report as part of command execution. | **WARN** | Final QA shows only intended Phase 10 report additions plus accepted gate side effects; no destructive operations. | Unexpected edits outside assigned report path not explained or not approved. | `git status --short docs/mega/phase10-benchmarks-firecrawl-10agent artifacts/phase1/phase1_smoke_ladder_report.json` |
| Required smoke ladder | Phase 1 Linux/CachyOS smoke remains green. | `pass=14 warn=0 fail=0`. | **PASS** | Exit `0` and summary `fail=0`. | Any fail, missing binary, or doctor/smoke regression. | `python3 scripts/phase1_smoke_ladder.py --skip-build --skip-targeted-tests` |
| PowerShell execution path | Existing `.ps1` benchmark/gate scripts can be executed on target Linux/CachyOS host. | `pwsh` missing on this host. | **FAIL for PS-dependent gates** | Either install/use `pwsh`, or provide Linux-native Python equivalents for Phase 10 gates. | Final acceptance requires `.ps1` execution but `pwsh` is unavailable. | `pwsh -NoProfile -Command '$PSVersionTable.PSVersion'` |
| Official target manifest | Protocol requires `benchmarks/targets/v1-targets.json` with stable `target_id`, `url`, `category`, `expected_content_type`, `validation_rule_id`. | File does not exist. | **FAIL / BLK-013** | Manifest exists, validates, and every run records `manifest_version`. | Missing manifest or ad-hoc URL list used for official claim. | `python3 -m json.tool benchmarks/targets/v1-targets.json >/dev/null` |
| Controlled time windows | Official runs identify Window `A` or `B`, and monthly claims include both windows. | Current scripts do not contain `window_id`. | **FAIL / BLK-013** | Every row includes `window_id`; summary groups by window; no A-vs-B primary comparisons. | Missing `window_id`, mixed windows, or undocumented run window. | `python3 - <<'PY'\nimport json,sys\nfor line in open('artifacts/phase10/<run>/raw.jsonl'):\n r=json.loads(line); assert r['window_id'] in ('A','B')\nPY` |
| Retry budget | Max 3 attempts total, fixed backoff, retryable/non-retryable classes enforced. | Current benchmark scripts have no retry-field evidence in static check. | **FAIL / BLK-013** | Per-row attempt count is `1..3`; error class taxonomy records retryability; summary proves budget respected. | Attempts exceed 3 or retry policy omitted. | `python3 scripts/validate_phase10_protocol_artifacts.py artifacts/phase10/<run>` after validator exists. |
| Per-row protocol schema | `raw.jsonl` rows must include protocol fields and metrics from `benchmark-protocol.md`. | Current scripts lack `raw.jsonl`, `protocol_version`, `manifest_version`, `window_id`, `bytes_received`, `validation_passed`, `concurrency_level`. | **FAIL / BLK-013** | Every JSONL row has all required fields with correct types and values. | Missing required fields or aggregate-only evidence used as protocol row proof. | `python3 scripts/validate_phase10_protocol_artifacts.py artifacts/phase10/<run>` |
| Required artifact set | Official run stores `config.json`, `summary.json`, `kpi.csv`, `errors.csv`, `raw.jsonl`, `system-metrics.json`. | Current runner writes `benchmark_all_sites_report.json`, `.md`, `_uplift.csv`; no `artifacts/phase10` directory found. | **FAIL / BLK-013** | Required files exist under `artifacts/phase10/<run_id>/` or accepted equivalent and are non-empty. | Missing any required file; artifacts stored only in legacy/custom format. | `test -s artifacts/phase10/<run>/config.json && test -s artifacts/phase10/<run>/summary.json && test -s artifacts/phase10/<run>/raw.jsonl` |
| Execution matrix | Official monthly run matrix is concurrencies `50,100,250,500` × windows `A,B` × repetitions `3`. | Current default script uses transport defaults and `Runs=1`; no full matrix evidence. | **FAIL for official monthly claim** | Matrix manifest or report proves all 24 cells, or local/mock proof is explicitly marked non-official. | Claiming official benchmark from partial/local/mock matrix. | `python3 scripts/validate_phase10_matrix.py artifacts/phase10/<cycle>` after validator exists. |
| Measurement definitions | Throughput, p50/p95, success, validation pass, error rates, RSS, CPU efficiency recorded. | Current script records some throughput/success-like values; static check found no RSS/CPU/validation fields. | **FAIL / BLK-013** | Summary and KPI artifacts include all required measurements and formulas. | Throughput-only or launcher-only metrics used for quality/regression claims. | `python3 scripts/validate_phase10_kpis.py artifacts/phase10/<run>/summary.json artifacts/phase10/<run>/kpi.csv` |
| Baseline policy | If no stable baseline exists, gates are `N/A (bootstrap)` and no regression pass is claimed. | `scripts/no_regression_gate.ps1` exists but only gates success/unresolved and needs `pwsh`; prior monthly report is `CALIBRATION`. | **FAIL for regression claim; N/A for bootstrap** | Current report clearly marks bootstrap/calibration until stable baseline exists. | Claiming regression pass against no approved stable baseline. | `pwsh -NoProfile -File scripts/no_regression_gate.ps1 -BaselineSummaryPath <stable>/summary.json -CurrentSummaryPath <candidate>/summary.json` |
| Environment lock | Tallow commit, binary version, OS, CPU/RAM/network, proxy/provider policy recorded. | Phase 1 smoke records some environment; Phase 10 run artifacts absent. | **FAIL for Phase 10 official run** | `config.json`/`system-metrics.json` include env lock and disallow mixed envs. | Missing commit/binary/OS/host/network metadata. | `python3 scripts/validate_phase10_env_lock.py artifacts/phase10/<run>` after validator exists. |
| Local/mock/offline artifact integrity | Local/mock artifacts are deterministic, non-empty, JSON/CSV valid, hash-checkable, and contain no secrets. | `artifacts/phase10` not present. | **FAIL until artifacts exist** | Artifact manifest lists files, bytes, SHA-256, mode=`local_mock` or `offline`; hash check passes. | No manifest, broken hashes, empty files, external-live mode, or secret-looking values. | `python3 - <<'PY'\nimport hashlib,json,pathlib\nroot=pathlib.Path('artifacts/phase10/<run>')\nmanifest=json.load(open(root/'artifact_manifest.json'))\nfor f in manifest['files']:\n p=root/f['path']; assert p.stat().st_size==f['bytes']; assert hashlib.sha256(p.read_bytes()).hexdigest()==f['sha256']\nPY` |
| Local/mock no-network guarantee | Default proof must not perform live external scraping/crawling or paid API calls. | `benchmark_batch_http.tl` contains network `http.batch`; default URLs are public endpoints. `UseFallbackOnly` can avoid primary network path but requires `pwsh`. | **FAIL unless forced offline** | Local/mock tests run from fixtures and explicitly fail closed without `--allow-live`. | Any default gate contacts public URLs, starts Firecrawl, or uses API keys. | Use only static checks and local fixture validators by default; do **not** run `benchmark_batch_http.tl` live. |
| Benchmark truthfulness | Separate launcher completion from extraction quality and validation pass rate. | April report states 10/10 runs complete but JSON success `0/50` and validation unavailable. | **FAIL / BLK-014** | Reports include validation rules and `validation_passed`; claims distinguish completion, HTTP success, extraction success, and business validation. | Launcher completion or HTTP 200 rate presented as extraction success/performance superiority. | `python3 scripts/validate_phase10_truthfulness.py docs/benchmarks/monthly-report-*.md artifacts/phase10/<run>` after validator exists. |
| Performance/uplift claims | No 1000x/10000x or Firecrawl superiority claims without approved data. | Current runner includes uplift fields/targets and fallback synthetic timing. | **FAIL unless explicitly scoped** | Synthetic/mock reports label values as non-performance calibration; no superiority wording in docs. | Mock/fallback timing used as real throughput/uplift proof. | `python3 - <<'PY'\nfrom pathlib import Path\nbad=['10000x proven','beats firecrawl','production ready','firecrawl faster']\nfor p in Path('docs').rglob('*.md'):\n t=p.read_text(errors='ignore').lower();\n assert not any(b in t for b in bad), p\nPY` |
| Firecrawl comparison harness | Apples-to-apples Tallow vs Firecrawl harness exists and can run offline/mock without starting Firecrawl. | `scripts/compare_*` search returned no files; `scripts/compare_firecrawl_offline.py` missing. | **FAIL / BLK-016** | A harness normalizes Tallow and Firecrawl fixture outputs into the same schema and reports `comparison_mode=offline_fixture`. | No harness, live Firecrawl startup required, or hosted API/secret required. | `python3 scripts/compare_firecrawl_offline.py --tallow-fixture artifacts/phase10/fixtures/tallow.jsonl --firecrawl-fixture artifacts/phase10/fixtures/firecrawl.jsonl --out artifacts/phase10/offline-comparison/summary.json` |
| Firecrawl non-claims | Firecrawl self-hosted should be cited only as external baseline unless actually started/tested under approval. | Firecrawl vendored docs exist; self-host notes require Docker and optional secrets; load test points at staging and bearer placeholder. Firecrawl was not started. | **PASS for non-claim if kept scoped** | Docs say Firecrawl was not started, no service readiness/performance claim, no hosted API call. | Claiming Firecrawl operational, benchmarked, paid-API compared, or production-ready from static docs. | Static-only: `python3 - <<'PY'\nfrom pathlib import Path\nfor p in Path('docs/mega/phase10-benchmarks-firecrawl-10agent').glob('*.md'):\n t=p.read_text(errors='ignore').lower(); assert 'firecrawl service ready' not in t and 'paid api benchmark' not in t\nPY` |
| Compliance/legal target selection | Target corpus excludes unauthorized/paywall/sensitive flows and has allowlist owner/legal basis/review date. | Official target manifest absent; no Phase 10 allowlist reviewed. | **FAIL for official run** | Manifest includes compliance metadata or references approved allowlist; local/mock fixtures do not use real sensitive data. | Live targets without documented review or requiring credentials/circumvention. | `python3 scripts/validate_phase10_targets.py benchmarks/targets/v1-targets.json` after validator exists. |
| Final status-doc presence | Acceptance attempt needs Phase 10 final report and status docs presence. | Agent reports are in progress; no final independent QA yet. | **N/A now** | `final-independent-qa-report.md` exists and records all final gates. | Accepting phase before final QA/status docs. | `test -s docs/mega/phase10-benchmarks-firecrawl-10agent/final-independent-qa-report.md` |

## Proposed required gates for Phase 10 closure

These gates are intentionally local/mock/offline by default and avoid live scraping, paid APIs, Firecrawl startup, secrets, deploy/release, and destructive operations.

### G0 — Workspace and prerequisite gate

Purpose: prove the host and repo are usable and keep existing dirty state visible.

```bash
pwd
git status --short docs/mega/phase10-benchmarks-firecrawl-10agent docs/benchmarks scripts/benchmark_all_sites.ps1 scripts/benchmark_batch_http.tl scripts/no_regression_gate.ps1 scripts/compare_firecrawl_offline.py tests
python3 --version
./target/debug/tallow --version
```

PASS:
- `pwd` is `/mnt/Personal/Nixe`.
- Commands return without unexpected repo/path errors.
- Dirty state is recorded, not reverted.

FAIL:
- Wrong workdir, missing binary, or untracked/modified files outside expected scope that are introduced by Phase 10 and unexplained.

### G1 — Existing required smoke gate

```bash
python3 scripts/phase1_smoke_ladder.py --skip-build --skip-targeted-tests
```

PASS:
- Exit `0`.
- Summary reports `fail=0`.

FAIL:
- Any failure or missing required tool/binary.

### G2 — Benchmark workload static gate

```bash
./target/debug/tallow check scripts/benchmark_batch_http.tl
```

PASS:
- Exit `0`.
- Warnings are either unchanged/accepted or reduced.
- No live run is performed by this gate.

FAIL:
- Syntax/type check fails.
- Network benchmark execution is accidentally started.

Current result: **PASS with 9 warnings**, including a CRA warning for network operations without classification. That warning should be treated as a Phase 10 truth/safety issue until the benchmark workload has an explicit local/mock or approved-live mode boundary.

### G3 — Protocol conformance static gate

Recommended command once a validator exists:

```bash
python3 scripts/validate_phase10_protocol_artifacts.py artifacts/phase10/<run_id>
```

Minimum validator assertions:

- Required files exist: `config.json`, `summary.json`, `kpi.csv`, `errors.csv`, `raw.jsonl`, `system-metrics.json`.
- Every `raw.jsonl` row has:
  - `run_id`
  - `protocol_version`
  - `manifest_version`
  - `window_id`
  - `timestamp_utc`
  - `target_id`
  - `url`
  - `attempt`
  - `status_code`
  - `success`
  - `duration_ms`
  - `bytes_received`
  - `error_class`
  - `validation_passed`
  - `worker_id`
  - `concurrency_level`
- `attempt <= 3` and error classes are in the official taxonomy.
- `summary.json`, `kpi.csv`, and `errors.csv` are consistent with `raw.jsonl`.
- `system-metrics.json` includes RSS and CPU fields required for gating.

PASS:
- Validator exits `0` and writes/prints `PASS`.

FAIL:
- Any missing file, required field, type mismatch, aggregate mismatch, or retry-budget violation.

Current status: **FAIL** because no Phase 10 artifact directory exists and static search shows protocol fields missing from current scripts.

### G4 — Local/mock artifact integrity gate

Recommended command:

```bash
python3 - <<'PY'
import hashlib, json, pathlib, sys
root = pathlib.Path('artifacts/phase10/<run_id>')
manifest_path = root / 'artifact_manifest.json'
manifest = json.loads(manifest_path.read_text())
assert manifest.get('mode') in {'local_mock', 'offline_fixture'}, manifest.get('mode')
for item in manifest['files']:
    path = root / item['path']
    data = path.read_bytes()
    assert len(data) == item['bytes'], item['path']
    assert hashlib.sha256(data).hexdigest() == item['sha256'], item['path']
print(f"artifact integrity PASS: {len(manifest['files'])} files")
PY
```

PASS:
- All files listed in manifest exist, match bytes, and match SHA-256.
- Manifest mode is `local_mock` or `offline_fixture`.
- No secrets or live credentials are present.

FAIL:
- Missing manifest, hash mismatch, empty required file, or mode indicates live/paid/API execution without approval.

Current status: **FAIL until artifacts exist**.

### G5 — Benchmark truthfulness gate

Recommended assertions:

```bash
python3 scripts/validate_phase10_truthfulness.py \
  --docs docs/benchmarks docs/mega/phase10-benchmarks-firecrawl-10agent \
  --artifacts artifacts/phase10/<run_id>
```

PASS:
- Local/mock/fallback outputs are explicitly labeled as local/mock/offline and non-performance proof.
- Reports distinguish launcher completion, HTTP transport success, extraction success, and validation pass rate.
- No text claims production scraper readiness, 1000x/10000x proof, Firecrawl superiority, paid API comparison, or live benchmark results unless backed by approved artifacts.
- Prior April report remains classified as calibration because it had `0%` JSON success and unavailable validation.

FAIL:
- Any mock/fallback timing is used as real performance proof.
- Launcher completion is equated with extraction quality.
- Unsupported production/live/Firecrawl superiority claims appear.

Current status: **FAIL / BLK-014 remains open** until validator and corrected artifacts/docs exist.

### G6 — Firecrawl offline comparison non-claims gate

Recommended offline harness command:

```bash
python3 scripts/compare_firecrawl_offline.py \
  --tallow-fixture artifacts/phase10/fixtures/tallow_rows.jsonl \
  --firecrawl-fixture artifacts/phase10/fixtures/firecrawl_rows.jsonl \
  --output-dir artifacts/phase10/offline-firecrawl-comparison
```

PASS:
- Harness exists and exits `0` using only fixture files.
- Output contains `comparison_mode: offline_fixture`.
- It normalizes both sides into the same schema and reports only shape/field/parity metrics, not live service performance.
- It states Firecrawl was not started and no hosted API was called.

FAIL:
- Harness missing.
- Harness starts Firecrawl, uses external URLs, requires secrets, or contacts `api.firecrawl.dev` by default.
- Report claims Firecrawl service readiness/performance from static fixture comparison.

Current status: **FAIL / BLK-016 remains open** because no `scripts/compare_*` file exists.

### G7 — No-regression gate

Existing script command if PowerShell is available:

```bash
pwsh -NoProfile -ExecutionPolicy Bypass -File scripts/no_regression_gate.ps1 \
  -BaselineSummaryPath artifacts/benchmarks/<stable>/summary.json \
  -CurrentSummaryPath artifacts/phase10/<candidate>/summary.json \
  -MaxSuccessRateDropPctPoints 1.0 \
  -MaxUnresolvedIncreaseCount 0 \
  -OutputJsonPath artifacts/phase10/<candidate>/no_regression_gate.json
```

PASS:
- Exit `0` and status `PASS`.
- Stable baseline is an approved monthly median for the same window/concurrency.

Bootstrap/N/A:
- If no stable baseline exists, current month is calibration only; do not claim regression pass.

FAIL:
- Exit `1`, missing baseline/current summary, missing required metrics, or success/unresolved thresholds exceeded.

Current status: **not runnable here** because `pwsh` is missing; also insufficient for full official protocol because it currently gates only success-rate and unresolved-count regressions, not p95, validation pass, error budget, RSS, CPU, or throughput CV.

### G8 — Final independent QA and status-doc gate

```bash
test -s docs/mega/phase10-benchmarks-firecrawl-10agent/final-independent-qa-report.md
```

PASS:
- Final QA report exists.
- It records all gate commands and outputs.
- It explicitly closes or keeps open `BLK-013`, `BLK-014`, and `BLK-016`.
- It preserves the acceptance boundary and non-claims.

FAIL:
- No final QA report, missing gate outputs, or unsupported acceptance claims.

## Blocker-specific closure criteria

### BLK-013 — protocol/script mismatch

Can close only when all are true:

1. `benchmarks/targets/v1-targets.json` or an approved Phase 10 local/mock manifest exists and is versioned.
2. Benchmark artifacts include official files: `config.json`, `summary.json`, `kpi.csv`, `errors.csv`, `raw.jsonl`, `system-metrics.json`.
3. `raw.jsonl` rows include all protocol fields.
4. Retry budget, time window, concurrency level, environment lock, and baseline/bootstrap policy are represented.
5. A Linux/CachyOS validator enforces the above and passes.

Until then: **keep BLK-013 open**.

### BLK-014 — launcher completion vs extraction quality

Can close only when all are true:

1. Artifacts record extraction/validation pass criteria, not just command completion or HTTP status.
2. Reports separate:
   - launcher completion rate,
   - transport success,
   - response/content validation,
   - structured extraction success,
   - unresolved/quarantine counts.
3. Historical April evidence remains labeled `CALIBRATION` and not a performance/extraction win.
4. Any fallback/mock outputs are labeled non-performance proof.

Until then: **keep BLK-014 open**.

### BLK-016 — Firecrawl apples-to-apples harness missing

Can close only when all are true:

1. A `scripts/compare_*` harness exists for offline fixture comparison.
2. It normalizes Tallow and Firecrawl fixture rows into the same metric schema.
3. It has fail-closed defaults: no Firecrawl startup, no hosted API, no secrets, no live URLs.
4. It emits clear non-claims: fixture parity only, no service readiness/performance comparison.
5. A local Linux/CachyOS command demonstrates the harness and records outputs.

Until then: **keep BLK-016 open**.

## Recommended acceptance boundary text

Use this exact boundary in final Phase 10 integration/QA if accepted:

> Phase 10 is accepted only for local/mock/offline benchmark protocol tooling, artifact validation, and fixture-based Firecrawl comparison scaffolding. It does not claim live external scraping/crawling, Firecrawl service startup/readiness, hosted or paid API comparison, production scraper readiness, performance superiority, deploy/release readiness, or Windows support. Any live benchmark, paid API use, Firecrawl startup, proxy/secret use, or production target run requires explicit human approval and separate evidence.

## Bottom line

Do not accept Phase 10 yet. The required Phase 1 smoke gate passed, but Phase 10 still needs a protocol-conformant artifact generator/validator, local/mock artifact proof, a truthfulness gate, and an offline Firecrawl comparison harness before `BLK-013`, `BLK-014`, or `BLK-016` can be closed.
