# Agent 02 - launcher/script audit for Linux request-plan runner

Date: 2026-06-12
Repo: `/mnt/Personal/Nixe`
Scope: report-only static audit of existing launcher, queue, injection, smoke, and operations-doc semantics for reuse in a Linux-native request-plan runner.

## Status

- Source-present: yes for the audited scripts listed below.
- Docs-present: yes for queue dispatcher, manifest injection, Phase 1 smoke ladder, request-plan builder, runtime bootstrap, quickstart, and operator checklist.
- Test-present: partial. PowerShell launcher integration test exists for legacy launcher report shape; Python request-plan builder tests exist for producer/downgrade behavior.
- Runtime-verified in this audit: no live launcher/runtime execution. I did static inspection only and confirmed `pwsh` is not on PATH, so I did not run PowerShell.

## Files inspected

Scripts:

- `scripts/launch_tallow_parallel.ps1`
- `scripts/prepare_tallow_run_config.ps1`
- `scripts/inject_manifest_into_tl.ps1`
- `scripts/queue_dispatcher.ps1`
- `scripts/phase1_smoke_ladder.py`
- `scripts/launcher_integration_test.ps1`
- `scripts/build_tallow_request_plan.py`

Docs/tests:

- `docs/operations/queue-dispatcher.md`
- `docs/operations/manifest-injection.md`
- `docs/operations/phase1-smoke-ladder.md`
- `docs/operations/tallow-request-plan-builder.md`
- `docs/operations/tallow-runtime-bootstrap.md`
- `docs/operations/quickstart.md`
- `docs/operations/operator-checklist.md`
- `docs/qa/launcher-integration-tests.md`
- `docs/mega/phase2-request-plan-runtime-10agent/README.md`
- `tests/test_phase2_request_plan_builder.py`

## Commands run and outputs

```text
$ pwd-equivalent / git scope check
cwd=/mnt/Personal/Nixe
pwsh=?? docs/mega/phase2-request-plan-runtime-10agent/README.md
?? docs/operations/manifest-injection.md
?? docs/operations/operator-checklist.md
?? docs/operations/phase1-smoke-ladder.md
?? docs/operations/queue-dispatcher.md
?? docs/operations/quickstart.md
?? docs/operations/tallow-request-plan-builder.md
?? docs/operations/tallow-runtime-bootstrap.md
?? scripts/inject_manifest_into_tl.ps1
?? scripts/launch_tallow_parallel.ps1
?? scripts/phase1_smoke_ladder.py
?? scripts/prepare_tallow_run_config.ps1
?? scripts/queue_dispatcher.ps1
```

The first command had an intentionally harmless formatting defect: `command -v pwsh || true` printed no newline when `pwsh` was absent, so the following `git status` output began on the same line. I reran an explicit check:

```text
$ if command -v pwsh >/dev/null 2>&1; then printf 'pwsh_present=%s\n' "$(command -v pwsh)"; else printf 'pwsh_present=no\n'; fi
pwsh_present=no
present scripts/launch_tallow_parallel.ps1
present scripts/prepare_tallow_run_config.ps1
present scripts/inject_manifest_into_tl.ps1
present scripts/queue_dispatcher.ps1
present scripts/phase1_smoke_ladder.py
present docs/operations/queue-dispatcher.md
present docs/operations/manifest-injection.md
present docs/operations/phase1-smoke-ladder.md
present docs/operations/tallow-request-plan-builder.md
present docs/operations/tallow-runtime-bootstrap.md
present docs/operations/quickstart.md
present docs/operations/operator-checklist.md
present scripts/launcher_integration_test.ps1
present tests/test_phase2_request_plan_builder.py
```

No PowerShell scripts were executed.

## Existing launcher semantics worth reusing

### 1. Run identity and artifact layout

`launch_tallow_parallel.ps1` creates a deterministic-enough batch shape:

```text
artifacts/scraper_runs/<launch_id>/
  launch_report.json
  run_01/
    stdout.log
    stderr.log
    ... scraper artifacts ...
```

Reusable ideas:

- one launch root per logical invocation;
- fixed-width `run_NN` worker directories;
- per-worker stdout/stderr capture;
- machine-readable launch report at the launch root;
- dry-run mode that still materializes planned run records;
- explicit `launch_root` printed and recorded.

For a request-plan runner, keep the directory contract but make the ID more traceable, for example:

```text
artifacts/phase2/request-plan-runs/<plan_stem>/<run_id>/
  launch_report.json
  runner_report.json
  queue_state.json       # when sharded
  shards/<shard_id>/...
  run_01/stdout.log
  run_01/stderr.log
```

### 2. Fingerprinting and provenance

`launch_tallow_parallel.ps1` records:

- launched time in UTC;
- resolved config, binary, script paths;
- config/script/binary SHA-256;
- short git commit when available;
- binary `--version` probe result;
- effective workers/connections/preset/timeout/dry-run;
- launcher working directory.

This should be reused and strengthened. A Linux-native request-plan runner should add:

- `schema_version` at the report root;
- request plan path and SHA-256;
- source target-manifest path/SHA/schema from `request_plan.source_manifest`;
- request count and shard count;
- runtime binary path/SHA/version;
- runner script path/SHA/version;
- environment/cwd/platform metadata like `phase1_smoke_ladder.py`;
- start and finish timestamps plus duration.

### 3. Process execution and report collection

The legacy launcher records, per run:

- run name;
- pid;
- run directory;
- has_exited;
- exit_code;
- artifact booleans: summary/csv/full.

Reusable as a minimal execution ledger. The Linux runner should keep per-child `pid`, `exit_code`, stdout/stderr paths, and artifact summary, but should avoid treating only glob booleans as complete semantic validation. Request-plan output validation should be schema-aware and target-aware.

### 4. Exit-code conventions

Useful legacy pattern:

- `0`: success or dry-run success;
- `1`: launcher/dispatcher failure;
- `2`: timeout in `launch_tallow_parallel.ps1`, lossy legacy-TL refusal in `build_tallow_request_plan.py`;
- `3`: graceful queue stop in `queue_dispatcher.ps1`.

Recommendation: preserve this broad shape but document a new request-plan runner table, because exit `2` currently has two meanings in separate scripts. Suggested:

- `0`: completed and post-run validation passed;
- `1`: setup/validation/runtime failure;
- `2`: timed out and children were terminated;
- `3`: stopped at shard boundary by stop file;
- `4`: request plan cannot be executed by selected runtime capabilities.

### 5. Dry-run/plan-only mode

All PowerShell helpers have a dry-run/planning concept:

- launcher: creates launch report with run records but no children;
- injection: prints JSON summary and writes no TL;
- queue dispatcher: prints deterministic queue summary and writes no files.

A Linux request-plan runner should reuse this operator model. Dry-run should validate:

- request-plan JSON schema and compatibility with the selected runner mode;
- binary path/version if a binary is supplied;
- output paths and shard plan;
- policy/rate-limit feasibility;
- no live network execution.

### 6. Queue/shard checkpoint model

`queue_dispatcher.ps1` has the strongest reusable operational model:

- stable default `queue_id`: `queue_<manifest_sha256_12>_s<shard_size>_w<workers>_c<connections>`;
- deterministic shard IDs: `shard_0001_of_0010`;
- per-shard manifest/config/TL paths;
- `queue_state.json` with `tallow.queue.state.v1`;
- statuses: `pending`, `running`, `completed`, `failed`, `deferred`;
- `-Resume` support;
- stop-file support for graceful shard-boundary cancellation;
- completion inference from launch reports.

The Linux-native request-plan runner should reuse the state-machine idea, but key it to request-plan SHA/request ranges rather than legacy manifests/TL scripts.

Recommended new/extended shard fields:

- `request_plan_path`, `request_plan_sha256`;
- `request_start_index`, `request_count`;
- `request_ids` or a compact range plus first/last ID;
- `attempt`, `started_at_utc`, `finished_at_utc`, `duration_seconds`;
- `runner_report_path`, `launch_report_path`;
- `validation.status` and `validation.errors`.

### 7. Phase 1 smoke-ladder runner style

`phase1_smoke_ladder.py` is the best Linux-native process/reporting template in the audited set. Reusable patterns:

- Python `argparse` CLI;
- repo-root discovery from script path;
- subprocess execution with cwd fixed to repo root;
- combined stdout/stderr capture;
- timeout handling;
- pass/warn/fail result objects;
- command text via `shlex.join`;
- output trimming;
- blocker IDs;
- atomic-ish report write via temp file then replace;
- platform/fresh-shell metadata.

For the request-plan runner, this is a better implementation base than porting PowerShell line-by-line.

## Existing semantics to avoid or replace

### 1. Do not port the PowerShell execution substrate

Avoid:

- `powershell`/`pwsh` as a runtime dependency on Linux;
- Windows default binary `.tallow-bin\tallow.exe`;
- backslash-only path defaults;
- `Start-Process` behavior;
- `Invoke-Expression` for generated commands;
- PowerShell-specific quoting via string command assembly.

`pwsh` is not present in this audit environment, and docs mark PowerShell as legacy evidence for the active Linux/CachyOS target.

### 2. Do not rely on TL template regex injection for request-plan semantics

`inject_manifest_into_tl.ps1` is useful evidence, but it only rewrites a legacy TL template:

- `target_urls` array;
- global `headers` map;
- `l1/l2/l3` concurrency integers.

It warns that per-domain headers, non-GET methods, and payload targets cannot be represented by the current `http.batch(urls, concurrency, headers)` template. The request-plan builder already formalizes this with fail-fast legacy-downgrade refusal.

A Linux request-plan runner must consume `tallow.request_plan.v1` directly or call a runtime API/CLI that honors per-request method/body/headers/GraphQL/auth/browser/artifact policy. It must not silently downcast full request plans to URL-only GET batches.

### 3. Do not use legacy launch config as the source of truth

`prepare_tallow_run_config.ps1` emits `schema_version = tallow.launch.config.v1`, with useful fields (`limits`, `manifest`, `defaults`, `run`, `input`, `metadata`). However it is designed around legacy manifests and TL scripts.

For Phase 2, `tallow.request_plan.v1` must be source of truth. If a launch config still exists, it should be a derived execution envelope referencing the request-plan SHA, not an alternate lossy representation.

### 4. Fix timeout behavior

`launch_tallow_parallel.ps1` marks `timed_out = true` and exits `2`, but it does not terminate still-running child processes. This is unsafe for a Linux runner.

Linux runner requirement:

- on timeout, send graceful termination to all active children/process groups;
- after a short grace period, kill remaining children;
- record termination signal/status per worker;
- avoid leaving orphaned scrapers after the parent exits.

### 5. Avoid process-global connection env mutation as primary control

The legacy launcher sets several process-level environment variables when `Connections` is provided:

- `TALLOW_CONNECTIONS`
- `TALLOW_MAX_CONNECTIONS`
- `TALLOW_HTTP_CONNECTIONS`
- `TALLOW_BATCH_CONNECTIONS`

It restores them in `finally`, which is good, but this is still an implicit side channel. A request-plan runner should pass explicit CLI flags or structured config to the runtime where possible. Environment variables can remain compatibility hints but should be recorded in the report and treated as secondary.

### 6. Avoid artifact existence as the only success criterion

Legacy completion checks require all runs to exit `0` and have summary/csv/full artifacts. This is useful but insufficient for request plans. Phase 2 should validate:

- every request ID has an outcome record;
- method/body/header semantics were used as planned;
- expected artifact policy was honored;
- browser fallback decisions were recorded;
- retry budget/backoff behavior was recorded;
- compliance/policy violations are absent or explicitly failed;
- output schemas are valid, not merely present.

### 7. Tighten resume compatibility checks

`queue_dispatcher.ps1` resume verifies manifest SHA and shard size. It does not appear to fully reject changes in worker count, connection count, binary path, launcher path, injection script path, or run output root when resuming.

A Linux request-plan runner should include a `resume_fingerprint` and reject resume when any execution-affecting input changes unless `--force` or a specific `--resume-with-changed-*` override is provided.

### 8. Avoid generated command files as the execution interface

The dispatcher writes `launch_commands.ps1`, then executes command strings with `Invoke-Expression`. For Linux, keep generated commands only as operator-readable evidence if desired. Execution should use structured subprocess argument lists, not shell-parsed strings.

## Request-plan-specific implications

Current producer boundary from `build_tallow_request_plan.py`:

- consumes canonical `tallow.target_manifest.v2`;
- emits `tallow.request_plan.v1`;
- preserves full object-target metadata in `requests[]`;
- writes a request-plan report with `tallow.request_plan_report.v1`;
- emits legacy TL only when the downgrade is safe;
- exits `2` and does not emit TL for lossy cases.

The launcher/runtime gap is therefore not planning; it is execution. The next runner must bridge from `requests[]` to runtime behavior without losing:

- `target_id`;
- `method`;
- merged per-request headers;
- `body`;
- `graphql` metadata;
- `auth_ref`;
- `extraction_schema_ref`;
- `browser_fallback`;
- `artifact_policy`;
- `retry`;
- compliance metadata.

If the current Tallow CLI cannot execute these fields directly, the Linux runner should fail with an explicit capability error rather than falling back to legacy TL.

## Recommended Linux-native runner shape

Suggested script: `scripts/run_tallow_request_plan.py`.

Suggested modes:

```bash
python3 scripts/run_tallow_request_plan.py \
  --request-plan artifacts/phase2/request-plans/example.request-plan.v1.json \
  --tallow-binary ./target/debug/tallow \
  --output-root artifacts/phase2/request-plan-runs \
  --workers 10 \
  --connections 500 \
  --timeout-minutes 30

python3 scripts/run_tallow_request_plan.py --request-plan <plan> --dry-run
python3 scripts/run_tallow_request_plan.py --request-plan <plan> --execute --resume
python3 scripts/run_tallow_request_plan.py --request-plan <plan> --shard-size 1000 --stop-file <path>
```

Minimum reports/state:

- `runner_report.json` with `schema_version = tallow.request_plan_runner.report.v1`;
- `queue_state.json` with `schema_version = tallow.request_plan.queue.state.v1` when sharded;
- per-worker/per-shard stdout/stderr logs;
- per-request result artifact keyed by `target_id`.

Minimum report fields:

- request-plan path/SHA/schema/request count;
- source manifest provenance;
- binary path/SHA/version;
- runner path/SHA/git commit;
- platform metadata;
- worker/connection/shard settings;
- timeout/stop/resume/dry-run flags;
- exit status and blocker/risk classification;
- per-request or per-shard summary counts;
- artifact validation results.

## Recommended serial edits

1. Add a Linux-native Python request-plan runner skeleton that only supports `--dry-run` and `--validate-only` first.
   - Parse `tallow.request_plan.v1`.
   - Validate schema-critical fields.
   - Compute request-plan SHA and resume fingerprint.
   - Emit `runner_report.json` without executing network/runtime work.

2. Add request-plan sharding/state planning.
   - Deterministic `queue_id` from request-plan SHA + shard size + worker/concurrency settings.
   - Deterministic shard IDs and request index ranges.
   - `queue_state.json` with statuses matching the legacy queue model.

3. Add structured subprocess execution only after a runtime interface exists.
   - Use Python `subprocess.Popen`/process groups.
   - Capture stdout/stderr per worker/shard.
   - Enforce timeout by terminating/killing process groups.
   - Never use shell-string command execution for generated commands.

4. Add post-run schema validation.
   - Validate request IDs/outcomes, not just artifact presence.
   - Preserve legacy summary/csv/full booleans only as compatibility fields.

5. Add tests before live execution.
   - Unit tests for dry-run report schema.
   - Unit tests for sharding determinism.
   - Unit tests for resume fingerprint mismatch.
   - Local mock-runtime test that emits fake per-request results.

## Validation/gate commands

Static/no-network gates for the next slice:

```bash
python3 -m unittest tests.test_phase2_request_plan_builder -v
python3 -m py_compile scripts/build_tallow_request_plan.py
python3 -m py_compile scripts/run_tallow_request_plan.py
python3 -m unittest tests.test_request_plan_runner -v
python3 scripts/run_tallow_request_plan.py --request-plan <fixture.request-plan.v1.json> --dry-run --output-root artifacts/phase2/request-plan-runs
```

Runtime gates after the CLI can consume request plans directly or through a mock adapter:

```bash
./target/debug/tallow doctor
python3 scripts/phase1_smoke_ladder.py --skip-targeted-tests
python3 scripts/run_tallow_request_plan.py --request-plan <safe-local-fixture> --execute --workers 1 --connections 1 --timeout-minutes 5
```

Do not run live external scraping or benchmark/full scrape scripts for the report-only phase.

## Blockers / risks

- `pwsh` is absent in the active Linux environment; PowerShell scripts are legacy evidence only.
- Existing TL injection cannot represent full request-plan semantics.
- Current request-plan builder can emit safe legacy TL only for GET/global-header cases; this is not full Phase 2 runtime proof.
- Legacy launcher timeout leaves child processes running; Linux runner must fix this before real execution.
- Existing queue resume checks are too narrow for execution-affecting changes.
- The current audited launch report has no root `schema_version`; new reports should not repeat that omission.
- Runtime support for direct per-request method/body/GraphQL/auth/browser/artifact execution is not proven by the audited scripts.

## Confidence

Medium-high for launch/report semantics and migration recommendations. The audit is grounded in static inspection of the specified scripts/docs and local checks showing `pwsh` absent. Confidence is not high for runtime behavior because no PowerShell launcher or live Tallow request-plan execution was run in this report-only task.
