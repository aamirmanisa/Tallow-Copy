# Phase 6 Agent 05 — Compliance / Security / Privacy Audit

Phase: `phase6-adaptive-scheduler`  
Agent: 05  
Scope: report-only audit of scheduler-specific safety gates  
Repo: `/mnt/Personal/Nixe`  
Assigned output: `docs/mega/phase6-adaptive-scheduler-10agent/agent-05-compliance-security.md`

## Summary verdict

**Verdict: BLOCKER for production/live queue execution.**

The existing queue/launcher path has useful planning, checkpoint, resume, stop-marker, and coarse fanout guard mechanics, but it is not yet a Linux-native adaptive scheduler and does not enforce the Phase 6 compliance/security/privacy gates needed for canonical production use.

Most important findings:

1. **Local/mock default is not implemented for the queue path.** `queue_dispatcher.ps1` can avoid launching workers unless `-Execute` is supplied, and `-DryRun` avoids writes, but accepted targets are normal `http://`/`https://` URLs and there is no local/mock network-scope default.
2. **Live-target refusal is absent.** The dispatcher validates only URL shape (`http(s)`), not loopback-only/local-only scope, allowlist approval, or a `--network-scope live` opt-in.
3. **No queue purge by default is mostly OK, but rebuild semantics need tightening.** I found no purge/delete command in scoped queue files, and state existence blocks accidental overwrite unless `-Resume`, `-Force`, or `-DryRun` is used. However, `-Force` can rewrite queue metadata/manifests and should not be treated as a safe purge/rebuild gate without stronger policy.
4. **Secret redaction is absent in the queue path.** Manifest headers are copied into shard configs and shard manifests. If an operator supplies `Authorization`, cookies, API keys, bearer tokens, or secret-looking header values, the queue artifacts can persist them in plaintext.
5. **Policy preflight is not wired into queue dispatch.** Existing policy docs describe a pre-launch gate, but `queue_dispatcher.ps1` does not invoke `policy_manifest_validate.ps1`, `validate_tallow_contracts.py`, or Phase 2 live-policy preflight semantics before generating or executing shard commands.
6. **Rate/concurrency budgets are only coarse.** The dispatcher blocks more than 100 connections per worker, but there is no per-domain/per-IP request budget, cooldown, adaptive backoff, retry budget, denylist/allowlist scheduling, or robots-aware throttle integration.
7. **Production execution should remain explicitly unclaimed.** Current shared status already says BLK-007 is open and the queue dispatcher is not the canonical production runner. Phase 6 should preserve that non-claim until Linux-native local/mock scheduler tests and final QA pass.

## Files inspected

Allowed/scoped files inspected:

- `scripts/queue_dispatcher.ps1`
- `scripts/launch_tallow_parallel.ps1`
- `docs/operations/queue-dispatcher.md`
- `docs/qa/launcher-integration-tests.md`
- `docs/architecture/launch-report-schema.md`
- `docs/mega/phase6-adaptive-scheduler-10agent/README.md`
- `docs/mega/phase6-adaptive-scheduler-10agent/preflight-git-status-short.txt`
- `.hermes/project-memory.md`
- `tests/` file discovery for queue/scheduler-related tests

Additional read-only context inspected because it defines already-existing policy/local-runner safety expectations that Phase 6 should inherit:

- `docs/operations/target-policy.md`
- `docs/operations/tallow-request-plan-runner.md`
- `docs/mega/tallow-1000x-blocker-register.md`
- `docs/mega/tallow-1000x-capability-matrix.md`
- `docs/mega/tallow-1000x-docs-contract-map.md`
- `docs/mega/tallow-1000x-phase-execution-log.md`

No live external scraping/crawling, no secret/vault access, no queue purges, no deploy/publish/remote actions, and no test executions that would generate queue artifacts were performed.

## Commands run and key outputs

### 1. Scoped git status / worktree context

Command:

```bash
cd /mnt/Personal/Nixe && printf 'PWD=%s\n' "$PWD" && git status --short -- scripts/queue_dispatcher.ps1 scripts/launch_tallow_parallel.ps1 docs/operations/queue-dispatcher.md docs/qa/launcher-integration-tests.md docs/architecture/launch-report-schema.md docs/mega/phase6-adaptive-scheduler-10agent tests
```

Key output:

```text
PWD=/mnt/Personal/Nixe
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
?? docs/architecture/launch-report-schema.md
?? docs/mega/phase6-adaptive-scheduler-10agent/
?? docs/operations/queue-dispatcher.md
?? docs/qa/launcher-integration-tests.md
?? scripts/launch_tallow_parallel.ps1
?? scripts/queue_dispatcher.ps1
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
```

Interpretation: the repo is intentionally dirty; relevant queue/launcher/docs are untracked in git, matching the Phase 6 README warning not to revert unrelated work.

### 2. Local tool availability check

Command:

```bash
cd /mnt/Personal/Nixe && for exe in pwsh powershell python3 git; do if command -v "$exe" >/dev/null 2>&1; then printf '%s=%s\n' "$exe" "$(command -v "$exe")"; else printf '%s=NOT_FOUND\n' "$exe"; fi; done
```

Output:

```text
pwsh=NOT_FOUND
powershell=NOT_FOUND
python3=/home/aamir/.hermes/hermes-agent/venv/bin/python3
git=/usr/bin/git
```

Interpretation: the existing queue dispatcher/launcher are PowerShell scripts and are not directly runnable on this Linux/CachyOS host without adding PowerShell. Phase 6's Linux-native objective is therefore not satisfied by the current queue path.

### 3. Static keyword scan of scoped files

Command:

```bash
cd /mnt/Personal/Nixe && (command -v pwsh || true) && (command -v powershell || true) && python3 - <<'PY'
from pathlib import Path
files = [
    'scripts/queue_dispatcher.ps1',
    'scripts/launch_tallow_parallel.ps1',
    'docs/operations/queue-dispatcher.md',
    'docs/qa/launcher-integration-tests.md',
    'docs/architecture/launch-report-schema.md',
]
terms = ['DryRun','Execute','Force','Remove-Item','Clear-Content','policy','allowlist','denylist','robots','secret','redact','Authorization','token','credential','connections_per_worker','max_safe_connections_per_worker','Invoke-Expression','Start-Process','Set-Content']
for file in files:
    text = Path(file).read_text(errors='replace')
    print(f'## {file}')
    for term in terms:
        count = text.lower().count(term.lower())
        if count:
            print(f'{term}: {count}')
PY
```

Output:

```text
## scripts/queue_dispatcher.ps1
DryRun: 7
Execute: 8
Force: 6
policy: 2
connections_per_worker: 3
max_safe_connections_per_worker: 1
Invoke-Expression: 1
## scripts/launch_tallow_parallel.ps1
DryRun: 9
Force: 3
Start-Process: 2
Set-Content: 1
## docs/operations/queue-dispatcher.md
DryRun: 1
Execute: 5
policy: 4
connections_per_worker: 1
## docs/qa/launcher-integration-tests.md
policy: 2
## docs/architecture/launch-report-schema.md
```

Interpretation: the scoped queue files contain no explicit secret/redaction/allowlist/denylist/robots enforcement and no purge terms found by this scan. The apparent `policy` hits in docs are mostly prose/status, not enforced scheduler preflight.

## Gate-by-gate audit

### A. Local/mock default

Status: **Fail / not implemented for scheduler path.**

Evidence:

- `queue_dispatcher.ps1` has a `-DryRun` switch, but it is not the default and it only avoids writing files / launching workers. It does not define a local/mock execution backend.
- `Normalize-Target` accepts `http://` or `https://` URLs, not loopback-only targets.
- `docs/operations/queue-dispatcher.md` examples are framed as 500-connection queue planning/execution against `configs/tallow/targets.example.json`, not a local/mock proof.
- `docs/qa/launcher-integration-tests.md` explicitly documents both dry-run and **live tiny run** modes.

Required Phase 6 direction:

- New Linux-native `scripts/queue_*.py` scheduler should default to `--network-scope local` or equivalent.
- Local/mock should mean only loopback execution or no I/O; external-looking request plans should require `--mock-base-url` rewrite or fail closed.
- Dry-run/classify should be available, but it is not a substitute for local/mock execution proof.

### B. Live-target refusal

Status: **Fail / absent.**

Evidence:

- `queue_dispatcher.ps1` validates only URL shape:
  - string targets must start with `http://` or `https://`.
  - object targets must include `url` and it must start with `http://` or `https://`.
- There is no `--network-scope`, `--allow-live`, `--live-policy-preflight`, loopback-only guard, or live approval token in the queue dispatcher.
- `-Execute` proceeds to invoke generated commands with `Invoke-Expression` once shard files are written.

Required Phase 6 direction:

- Fail closed when any target host is non-loopback unless an explicit live policy preflight mode is requested.
- Even with live preflight, Phase 6 should perform zero-I/O classification only unless a future human-approved live execution phase is opened.
- Report fields should distinguish `local_mock_executed`, `live_preflight_only`, and `live_execution_refused`.

### C. No queue purge by default

Status: **Mostly pass, but `-Force`/rewrite semantics need stronger guardrails.**

Evidence:

- Static scan found no `Remove-Item`, `Clear-Content`, or purge operation in `queue_dispatcher.ps1` or `launch_tallow_parallel.ps1`.
- `queue_dispatcher.ps1` blocks existing state unless `-Resume`, `-Force`, or `-DryRun` is supplied:
  - `if ((Test-Path -LiteralPath $stateAbsolutePath) -and -not $Resume -and -not $Force -and -not $DryRun) { Fail ... }`
- The script writes/overwrites queue files using `WriteAllText` and creates directories with `New-Item -Force`, but does not appear to delete prior run outputs.

Risks:

- `-Force` is not described with a compliance-safe rebuild policy. It can rewrite queue manifests/configs/state for an existing queue path.
- Resume verification checks manifest SHA-256 and shard size, but not all execution-affecting inputs such as workers, connections, launcher path, injector path, binary path, run output root, or policy fingerprint.

Required Phase 6 direction:

- No destructive purge command in Phase 6 unless human-gated and out-of-scope for this phase.
- Add a `resume_fingerprint` covering manifest hash, request-plan hash, scheduler policy, budget policy, worker/concurrency config, binary/runtime identity, and output root.
- `--force` should not mean purge. If retained, it should require a new queue id or produce a clearly labeled superseding checkpoint rather than rewriting prior state silently.

### D. Secret redaction / credential safety

Status: **Fail / absent in queue path.**

Evidence:

- `queue_dispatcher.ps1` reads manifest headers via `Get-ManifestHeaders`, converts them to strings, and places them into generated shard config JSON at `input.headers`.
- `New-ShardManifest` also copies the source manifest fields into shard manifests. Unknown/sensitive source fields are preserved rather than redacted.
- There is no scan/refusal for `Authorization`, `Cookie`, `X-Api-Key`, bearer tokens, `${...}`, `{{...}}`, `secret`, `token`, `password`, or vault-ref-shaped values.
- `launch_tallow_parallel.ps1` redirects child stdout/stderr to logs and writes `launch_report.json`, but has no redaction policy for log contents.

Existing safer precedent:

- `docs/operations/tallow-request-plan-runner.md` says Phase 2 local/mock runner refuses unresolved secret-looking headers and hash-redacts sensitive response JSON keys. Phase 6 should inherit/standardize that behavior for queue artifacts and scheduler reports.

Required Phase 6 direction:

- Queue/scheduler input should reject literal sensitive headers and unresolved template-looking secret values by default.
- Reports should include header names/counts/hashes, never raw secret-bearing values.
- Artifacts should use explicit redaction policies: request bodies `hash`/`omit`; response bodies `none`/`redacted`; screenshots/HAR disabled in Phase 6.
- Do not implement vault resolution in Phase 6; `auth_ref` should remain fail-closed/non-executable.

### E. Policy preflight

Status: **Fail / not wired into scheduler.**

Evidence:

- `docs/operations/target-policy.md` states `scripts/policy_manifest_validate.ps1` is the pre-launch policy gate before target injection or the parallel launcher.
- `queue_dispatcher.ps1` does not call `policy_manifest_validate.ps1` and does not validate allowlist, denylist, robots mode, or rate limits before generating shard manifests/configs/commands.
- Static search in scoped queue files found no meaningful `allowlist`, `denylist`, `robots`, or `rate_limits` enforcement.

Required Phase 6 direction:

- Before queue materialization/execution, perform zero-I/O policy preflight that validates:
  - source/manifest hash and schema version,
  - target allowlist coverage,
  - denylist exclusions,
  - robots mode presence/status,
  - per-domain and per-IP-pool budget definitions,
  - compliance metadata and approval-required cases,
  - artifact/retention policy.
- Failed policy preflight must prevent scheduler planning/execution artifacts from being represented as runnable.
- Live policy preflight must not become live execution proof.

### F. Rate/concurrency budgets

Status: **Partial / coarse only.**

Evidence:

- `queue_dispatcher.ps1` validates `Workers >= 1`, `Connections >= 1`, and blocks more than 100 connections per worker:
  - `connectionsPerWorker = Ceiling(Connections / Workers)`
  - fail if `connectionsPerWorker -gt 100`
- Generated config records `connections`, `workers`, `connections_per_worker`, and `max_safe_connections_per_worker = 100`.
- There is no per-domain adaptive budget, cooldown, request-per-minute/second throttle, token bucket, retry budget, backoff jitter, or DLQ/blocked-target budget classification in the inspected queue path.
- `launch_tallow_parallel.ps1` supports fixed `10x`, `50x`, `100x` presets and optional connection hints, which is the BLK-007 pattern Phase 6 is intended to replace.

Required Phase 6 direction:

- Scheduler should compute per-domain budgets from target policy, not just total workers/connections.
- Scheduler reports should include planned vs effective concurrency by domain, blocked domains/targets, cooldown, retry budget, and reason codes.
- Default local/mock budgets should be conservative and deterministic for tests.

### G. Non-claims for production queue execution

Status: **Shared docs mostly good; queue docs need stronger warning.**

Evidence:

- `docs/mega/phase6-adaptive-scheduler-10agent/README.md` says completion is only for local durable scheduler proof and that production queue execution against real external targets remains human-gated and unclaimed.
- `docs/mega/tallow-1000x-blocker-register.md` says BLK-007 is open and `scripts/queue_dispatcher.ps1` is not the canonical production runner.
- `docs/mega/tallow-1000x-capability-matrix.md` marks queue dispatcher/resume model as Partial and says it lacks policy validation and canonical scheduling/reporting.
- `docs/operations/queue-dispatcher.md` does not prominently state that the dispatcher is not production/live-ready and includes `-Execute` examples.

Required Phase 6 direction:

- Add prominent non-claim language before any execution example once docs are updated by the integration agent.
- Keep production/live claims out of final Phase 6 unless local/mock scheduler tests, policy preflight, and final independent QA pass within the accepted boundary.

## Security-specific implementation risks

### 1. `Invoke-Expression` on generated command strings

`queue_dispatcher.ps1` constructs a command string and later executes it with `Invoke-Expression $shard.command`.

Risk: paths derived from user-controlled values such as `QueueId`, `QueueRoot`, `RunOutputRoot`, or manifest/config paths are embedded into a shell command string. `Quote-CommandArgument` escapes double quotes only; it does not robustly protect all PowerShell metacharacters when the string is reparsed by `Invoke-Expression`.

Recommendation: do not carry this pattern into the Linux-native scheduler. Use structured subprocess argument arrays (`subprocess.run([...], shell=False)` in Python) and persist command arguments as JSON arrays, not executable shell strings.

### 2. Plaintext queue artifacts

Queue artifacts currently include shard manifests and configs. These can contain source target data, headers, body payloads, and request metadata.

Recommendation: Phase 6 artifacts should separate:

- public report metadata,
- redacted request classifications,
- hash-only body/header fingerprints,
- local/mock-only execution logs,
- explicit non-claim statuses.

### 3. Launch report schema drift

`docs/architecture/launch-report-schema.md` documents canonical `schema_version: 1.0.0` with `launch_id`, command, workspace root, started/finished timestamps, aggregate counters, stdout/stderr/artifact manifest presence, etc. `launch_tallow_parallel.ps1` writes a different report shape with `launched_at_utc`, `config_path`, `config_hash`, `workers`, `connections`, `timed_out`, and `runs`, but no canonical `schema_version`/`launch_id`/aggregate contract.

Recommendation: Phase 6 scheduler reports should not claim canonical production launch-report compliance unless the schema is implemented and validated.

## Recommended minimum acceptance gates for Phase 6 integration

For compliance/security/privacy acceptance, the serial Phase 6 implementation should include at least:

1. **Linux-native scheduler entrypoint** under allowed `scripts/queue_*.py`; no PowerShell dependency for the canonical path.
2. **Default local/mock execution scope** and zero-I/O dry-run/classify mode.
3. **Fail-closed live target classifier**: non-loopback/external hosts refused by default before any network I/O.
4. **Zero-I/O live policy preflight** option that validates but does not execute live requests.
5. **Secret-bearing literal refusal** for headers/body/auth refs, plus redacted report/artifact output.
6. **No purge/destructive queue operation**; durable resume by fingerprint, with incompatible resume rejected.
7. **Policy-aware budget model** using allowlist/denylist/robots/rate-limit fields and per-domain concurrency/RPM/cooldown budgets.
8. **DLQ/blocked-target classification** with reason codes such as `live_target_refused`, `policy_denied`, `secret_literal_refused`, `unsupported_auth_ref`, `budget_exhausted`, and `resume_fingerprint_mismatch`.
9. **Structured subprocess execution only** if a subprocess is needed; no `shell=True` / no `Invoke-Expression` equivalent.
10. **Report non-claims**: explicitly state local/mock proof only, no production queue execution, no live scraping, no vault-backed auth, no browser/HAR/screenshots, no Windows support.

## Final status for agent-05 handoff

- No source/docs were edited except this assigned report file.
- No live external network, secret/vault, destructive queue, deploy, publish, or benchmark action was taken.
- Existing queue mechanics are useful as a legacy reference, but **do not satisfy Phase 6 scheduler-specific safety gates**.
- The integration agent should build Phase 6 around a Linux-native local/mock scheduler with fail-closed policy, budget, resume, and redaction semantics rather than promoting the current PowerShell queue dispatcher as-is.
