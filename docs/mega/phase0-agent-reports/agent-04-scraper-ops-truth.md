# Agent 04 — Scraper Ops Truth

## Summary

Static inspection shows a broad scraper-ops toolchain exists, but it is not yet a canonical 1000x-ready lifecycle. The strongest implemented areas are target policy validation, run config preparation, manifest-to-TL injection, basic parallel launch, queue sharding/checkpointing, output validators, exports, bundling, failure replay, metrics extraction, and domain dashboards.

The main truth: the operational surface is useful but transitional. It still centers on generated `.tl` files and legacy/near-canonical launch folders, while architecture docs define a stricter canonical `v1.0.0` launch report and mandatory per-run `artifact_manifest.json` that current launcher output does not produce. There is also no first-class 1000x preset/orchestrator, no runtime enforcement of policy/robots/rate limits after validation, and no native handling for per-target method/payload or per-domain headers in the current injection path.

No live scrape, full scrape, deploy, benchmark, or external replay was run.

## Evidence inspected

Static evidence inspected in scoped paths:

- Root guidance:
  - `/mnt/Personal/Nixe/AGENTS.md`
  - `/mnt/Personal/Nixe/scripts/AGENTS.override.md`
- Scripts:
  - `scripts/tallow_doctor.ps1`
  - `scripts/phase1_smoke_ladder.ps1`
  - `scripts/launch_tallow_parallel.ps1`
  - `scripts/queue_dispatcher.ps1`
  - `scripts/policy_manifest_validate.ps1`
  - `scripts/prepare_tallow_run_config.ps1`
  - `scripts/inject_manifest_into_tl.ps1`
  - `scripts/validate_output_convention.ps1`
  - `scripts/validate_output_schema.ps1`
  - `scripts/validate_rows_strict.ps1`
  - `scripts/export_run_ndjson.ps1`
  - `scripts/export_run_parquet.ps1`
  - `scripts/package_artifact_bundle.ps1`
  - `scripts/replay_failed_requests.ps1`
  - `scripts/extract_run_metrics.ps1`
  - `scripts/build_domain_dashboard.ps1`
- Configs/schemas:
  - `configs/tallow/README.md`
  - `configs/tallow/targets.example.json`
  - `configs/tallow/targets.schema.json`
  - `schemas/tallow/full-run.schema.json`
- Operations docs scanned/read by heading or full content where relevant:
  - `docs/operations/tallow-runtime-bootstrap.md`
  - `docs/operations/release-bootstrap-checklist.md`
  - `docs/operations/phase1-smoke-ladder.md`
  - `docs/operations/tallow-doctor.md`
  - `docs/operations/target-policy.md`
  - `docs/operations/queue-dispatcher.md`
  - `docs/operations/failure-replay.md`
  - `docs/operations/manifest-injection.md`
  - `docs/operations/retry-budget.md`
  - `docs/operations/alerting-thresholds.md`
  - `docs/operations/domain-dashboard.md`
  - `docs/operations/incident-runbook.md`
  - `docs/operations/run-metrics.md`
  - `docs/operations/quickstart.md`
  - `docs/operations/operator-checklist.md`
  - `docs/operations/troubleshooting.md`
- Architecture docs scanned/read by heading or full content where relevant:
  - `docs/architecture/output-convention.md`
  - `docs/architecture/launch-report-schema.md`
  - `docs/architecture/output-migration.md`
  - `docs/architecture/full-json-schema.md`
  - `docs/architecture/ndjson-export.md`
  - `docs/architecture/parquet-export.md`
  - `docs/architecture/artifact-bundle.md`
  - `docs/architecture/tallow-copy-engine.md`
- QA docs scanned/read by heading or full content where relevant:
  - `docs/qa/ci-matrix.md`
  - `docs/qa/launcher-integration-tests.md`
  - `docs/qa/output-schema-validation.md`
  - `docs/qa/row-validation.md`
  - `docs/qa/csv-ordering.md`
  - `docs/qa/e2e-mock-targets.md`
  - `docs/qa/golden-files.md`

## Canonical lifecycle map

- 0. Runtime/bootstrap preflight — implemented, but operationally separate from scrape lifecycle.
  - `tallow_doctor.ps1` checks binary presence/launch/hash/imported DLLs, PowerShell/toolchain, Chrome/default browser, Tallow browser cache, candidate binary inventory, and writes `tallow.doctor.v1`.
  - `phase1_smoke_ladder.ps1` writes a tiny `.tl`, probes `tallow --version`, `--help`, `check`, `run`, `browser path`, and `cargo check`, then writes `phase1_smoke_ladder_report.json`.
  - Docs record current Windows VC++ runtime failure mode and phase-1 gates.
  - Gap: smoke ladder can be expensive and runtime-dependent; it is not a safe default for every 1000x scrape preflight.

- 1. Target manifest/config authoring — partially implemented.
  - `configs/tallow/targets.schema.json` and `targets.example.json` define targets, headers, auth, retry, per-domain overrides, and policy.
  - `configs/tallow/README.md` maps manifest fields to current `.tl` variables.
  - Gap: schema allows `targets` only as URL strings, but scripts accept target objects with `method` and `payload`. This is an input contract mismatch.

- 2. Policy gate — implemented as a standalone pre-launch validator, partial as lifecycle enforcement.
  - `policy_manifest_validate.ps1` requires valid targets, `policy.allowlist`, `policy.denylist`, `policy.robots.mode`, and per-domain/per-IP-pool rate limits. It writes/prints `tallow.policy.validation.v1` and exits nonzero on violations.
  - Gap: policy is not automatically invoked by `prepare_tallow_run_config.ps1`, `inject_manifest_into_tl.ps1`, `launch_tallow_parallel.ps1`, or `queue_dispatcher.ps1`. Robots mode is checked structurally, but robots fetching/enforcement is not implemented here. Rate limits are validated as config, not enforced by the launcher/runtime.

- 3. Run config preparation — implemented, partial.
  - `prepare_tallow_run_config.ps1` converts a manifest into `tallow.launch.config.v1`, normalizes target strings/objects, headers, limits, defaults, and script path. It blocks unsafe fanout when `Connections / Workers > 100`.
  - Gap: config defaults are hard-coded; policy validation is not chained; per-domain overrides are not represented in the output except indirectly through manifest source. It preserves payload in normalized targets, but current injection/runtime path does not execute payloads.

- 4. Manifest injection / run-local program generation — implemented, transitional.
  - `inject_manifest_into_tl.ps1` reads manifest/config, injects `target_urls`, global `headers`, and `l1/l2/l3` concurrency into a template `.tl` through exact regex replacement.
  - It detects and warns on non-GET/payload targets and per-domain header overrides.
  - Gap: current template uses one global headers map and `http.batch(urls, concurrency, headers)`, so per-target method/payload and per-domain headers are not actually represented. This is a strong candidate to replace with native runtime config ingestion rather than continuing regex-generated `.tl`.

- 5. Launch/orchestration — implemented for 10x/50x/100x, not canonical 1000x.
  - `launch_tallow_parallel.ps1` supports presets `10x`, `50x`, `100x`, worker/connection overrides, dry-run, timeout, per-run stdout/stderr, and a `launch_report.json` with hashes and run artifact presence flags.
  - Gap: no `1000x` preset. The report does not match the stricter canonical `docs/architecture/launch-report-schema.md` `v1.0.0` shape: missing `schema_version`, `launch_id`, `tallow_bin_path`, `command`, `workspace_root`, `started_at`, `finished_at`, `duration_ms`, `parallel_requested`, `runs_total`, run `run_id`, per-run timing/status/stdout/stderr/artifact_manifest flags, and aggregate counters. It also does not emit mandatory per-run `artifact_manifest.json`.

- 6. Queue/sharded dispatch — implemented, partial.
  - `queue_dispatcher.ps1` shards manifests, writes shard manifests/configs/TL paths/launch commands, persists `tallow.queue.state.v1`, supports `-Execute`, `-Resume`, `-Force`, `-DryRun`, and a STOP file.
  - It enforces the same `connections_per_worker <= 100` safety guard and marks shard completion by checking launch reports and required artifacts.
  - Gap: execution is serial shard-by-shard via generated PowerShell command strings and `Invoke-Expression`. It does not run policy validation before sharding, does not schedule shard concurrency, and inherits the launcher/canonical-report gaps.

- 7. Runtime output contract — partially implemented.
  - Architecture defines canonical launch folder, run folders, stdout/stderr, CSV, summary, full JSON, and mandatory `artifact_manifest.json`.
  - `schemas/tallow/full-run.schema.json` defines canonical full-run shape (`schema_version=1.0.0`, rows, flags, error kinds).
  - Gap: current launcher only checks for `*.csv`, `*summary*.txt`, and `*full*.json`; it does not require or produce `artifact_manifest.json`. Full JSON schema exists, but producer compliance was not proven in this task.

- 8. Output validation / QA — implemented, but split across legacy and stricter validators.
  - `validate_output_convention.ps1` checks launch folder naming, `launch_report.json`, run dirs, logs, CSV, summary, and full JSON.
  - `validate_output_schema.ps1` checks CSV header order and required full JSON row keys.
  - `validate_rows_strict.ps1` performs stricter per-row type/value validation, coercion accounting, and quarantine output.
  - Gap: `validate_output_convention.ps1` uses the older `parallel<workers>_YYYYMMDD-HHMMSS` pattern and required report fields from `output-migration.md`, not the full canonical `v1.0.0` schema. `validate_output_schema.ps1` is structural and does not validate the full JSON top-level canonical schema/version. There is no validator for mandatory `artifact_manifest.json`.

- 9. Export and packaging — mostly implemented.
  - `export_run_ndjson.ps1` converts full JSON rows to per-run and/or combined NDJSON with `tallow.ndjson.row.v1` rows.
  - `export_run_parquet.ps1` converts `combined_runs.ndjson` or CSV to Parquet if Python/pandas/pyarrow are available, and writes a companion report even on missing dependencies.
  - `package_artifact_bundle.ps1` copies launch artifacts, hashes source/bundle bytes, classifies artifacts, writes `tallow.artifact.bundle.v1`, and can zip bundles.
  - Gap: Parquet dependencies are optional/unmanaged; bundle classification supports `artifact_manifest.json`, but launcher does not create it.

- 10. Failure replay / incident tools — implemented, live by default.
  - `replay_failed_requests.ps1` finds retryable rows from CSV/full JSON, deduplicates, preserves saved headers, replays requests unless `-DryRun`, and writes `tallow.failure_replay.v1`.
  - Gap: this is a live external-request tool by default. For canonical lifecycle, it should remain a manual incident/remediation tool with explicit operator approval or dry-run default.

- 11. Metrics, dashboard, alerting — partially implemented.
  - `extract_run_metrics.ps1` reads launch reports/run artifacts and writes `run-metrics.v1` JSON plus Markdown. It computes success/retry rates, latency if available, and throughput proxies.
  - `build_domain_dashboard.ps1` aggregates domain success/failure/unresolved/status distribution to JSON/CSV.
  - Docs define alerting thresholds, incident runbook, operator checklist, troubleshooting, and run metrics behavior.
  - Gap: metrics rely on artifact mtime proxies because launch reports lack canonical timing fields. Latency is often unavailable unless artifacts include recognized latency fields.

## Script migration decisions

- `scripts/tallow_doctor.ps1` — keep, migrate.
  - Use as canonical environment/runtime preflight.
  - Add explicit schema doc/test and keep it non-live.

- `scripts/phase1_smoke_ladder.ps1` — keep, scope down.
  - Keep for release/bootstrap validation, not as a default 1000x run step.
  - It should remain a gated smoke, because it writes files and invokes runtime/cargo.

- `scripts/policy_manifest_validate.ps1` — keep, migrate into lifecycle.
  - Make it mandatory before config preparation/queue dispatch.
  - Sync it with `targets.schema.json` and downstream runtime behavior.

- `scripts/prepare_tallow_run_config.ps1` — keep, migrate.
  - Promote `tallow.launch.config.v1` as the interim config contract.
  - Add policy-validation chaining and better representation for per-domain/method/payload semantics or explicitly reject unsupported ones.

- `scripts/inject_manifest_into_tl.ps1` — keep short-term, replace long-term.
  - Useful bridge for current `.tl` templates.
  - Replace with native runtime config ingestion for 1000x; regex replacement and global headers are too brittle.

- `scripts/launch_tallow_parallel.ps1` — migrate or replace.
  - Keep as interim launcher for 10x/50x/100x and dry-run tests.
  - Replace or upgrade for 1000x canonical orchestration, `v1.0.0` launch reports, per-run timings/statuses, aggregate counters, artifact manifests, and safer process supervision.

- `scripts/queue_dispatcher.ps1` — migrate.
  - Good basis for sharding/checkpoint/resume/stop.
  - Needs policy precheck, safer command execution, scheduler semantics, canonical report propagation, and integration with 1000x orchestration.

- `scripts/validate_output_convention.ps1` — migrate/replace.
  - Keep only as legacy layout validator until replaced by a canonical `v1.0.0` launch-report/artifact-manifest validator.

- `scripts/validate_output_schema.ps1` — keep, migrate.
  - Keep structural CSV/full JSON validation.
  - Add top-level full-run schema/version validation or call a schema validator.

- `scripts/validate_rows_strict.ps1` — keep, migrate.
  - Strong row-level validator/quarantine tool.
  - Align with `schemas/tallow/full-run.schema.json` and any future row fields.

- `scripts/export_run_ndjson.ps1` — keep, migrate.
  - Useful canonical downstream export.
  - Add dependence on strict validation if used in release gates.

- `scripts/export_run_parquet.ps1` — keep optional, migrate dependency story.
  - Keep as optional export with reports.
  - For CI/release, pin Python environment or keep `-RequireParquet` off unless dependencies are provisioned.

- `scripts/package_artifact_bundle.ps1` — keep, migrate.
  - Good artifact closure tool.
  - Update once canonical `artifact_manifest.json` is produced by every run.

- `scripts/replay_failed_requests.ps1` — keep as manual incident tool, guard harder.
  - Keep for post-run diagnostics.
  - Make live replay opt-in explicit in the matrix/runbook; prefer dry-run default or `-Execute` style switch.

- `scripts/extract_run_metrics.ps1` — keep, migrate.
  - Good metrics rollup.
  - Will become much more accurate after canonical timings/latency fields are emitted.

- `scripts/build_domain_dashboard.ps1` — keep, migrate.
  - Good domain-level post-run dashboard.
  - Integrate into post-run lifecycle after strict validation/metrics.

## Gaps / blockers

- P0: Canonical launch schema mismatch.
  - Docs require `schema_version=1.0.0`, `launch_id`, timings, statuses, aggregate, and per-run `artifact_manifest.json`; `launch_tallow_parallel.ps1` does not emit these.

- P0: No 1000x canonical launcher/orchestrator.
  - Presets stop at `100x`; `Workers` can override but there is no 1000x profile, lifecycle guardrail, scheduler, or matrix entry.

- P0: Output artifact manifest missing.
  - Canonical docs require `artifact_manifest.json` per run. Current launcher only probes summary/CSV/full JSON existence.

- P0/P1: Policy validation is not enforced in the run path.
  - `policy_manifest_validate.ps1` is standalone. Queue/config/launch can proceed without it unless an operator manually runs it.

- P1: Manifest schema and script behavior disagree.
  - JSON schema says targets are strings. PowerShell tools accept objects with `url`, `method`, `payload`. Injection warns that non-GET/payload cannot be executed by the current template.

- P1: Per-domain behavior is not operationally applied.
  - Per-domain headers/retry/extra targets exist in config docs/schema, but only extra targets are included by injection; per-domain headers warn as unsupported; per-domain retry is not fully represented in one global `.tl` concurrency set.

- P1: Robots/rate-limit policy is structural, not runtime-enforced.
  - Validator checks policy shape and target matching. It does not fetch robots.txt or throttle runtime requests.

- P1: Metrics use proxies because canonical timings are missing.
  - `extract_run_metrics.ps1` falls back to artifact mtimes when started/finished/duration are missing.

- P1: Live replay defaults are risky.
  - `replay_failed_requests.ps1` performs `Invoke-WebRequest` unless `-DryRun` is set.

- P2: Parquet export dependency story is optional/ad hoc.
  - It requires Python plus pandas/pyarrow but handles missing dependencies non-fatally unless `-RequireParquet`.

- P2: Docs contain overlapping canonical/legacy language.
  - `output-convention.md` and `launch-report-schema.md` define stricter `v1.0.0`; `output-migration.md` and `validate_output_convention.ps1` reflect a transitional object shape.

## Recommended matrix/blocker updates

- Add/mark P0 blocker: `launcher must emit canonical v1.0.0 launch_report.json and per-run artifact_manifest.json before 1000x gate`.
- Add/mark P0 blocker: `1000x preset/orchestrator missing; 100x is current max named preset`.
- Add/mark P0/P1 blocker: `policy validation is manual; queue/prepare/launch must fail closed unless policy passes for governed runs`.
- Add/mark P1 blocker: `target schema vs implementation mismatch for object targets/method/payload`.
- Add/mark P1 blocker: `per-domain headers/retry and robots/rate-limit enforcement are not actually applied by current runtime path`.
- Update CI matrix beyond current doctor/config dry-run:
  - policy validator on `configs/tallow/targets.example.json`
  - prepare config dry-run
  - injection dry-run or non-live fixture generation
  - launcher `-DryRun` validation
  - queue dispatcher `-DryRun`
  - output convention/schema/row validators against committed mock/golden artifacts
  - NDJSON export against mock/golden artifacts
- Keep live/full scrape, replay, and benchmark scripts out of default CI unless they have explicit mock targets or dry-run fixtures.
- Treat `validate_output_convention.ps1` as transitional until it validates the stricter `launch-report-schema.md` contract.

## Commands run and exact outputs

No live/full scraper, deploy, benchmark, or external replay commands were run.

Command:

```bash
python3 -m json.tool configs/tallow/targets.example.json >/tmp/tallow_targets_example.valid && python3 -m json.tool configs/tallow/targets.schema.json >/tmp/tallow_targets_schema.valid && python3 -m json.tool schemas/tallow/full-run.schema.json >/tmp/tallow_full_run_schema.valid && wc -l /tmp/tallow_targets_example.valid /tmp/tallow_targets_schema.valid /tmp/tallow_full_run_schema.valid
```

Working directory: `/mnt/Personal/Nixe`

Exit code: `0`

Output:

```text
108 /tmp/tallow_targets_example.valid
  425 /tmp/tallow_targets_schema.valid
  168 /tmp/tallow_full_run_schema.valid
  701 total
```

Command:

```bash
command -v pwsh && pwsh -NoProfile -Command '$PSVersionTable.PSVersion.ToString()'
```

Working directory: `/mnt/Personal/Nixe`

Exit code: `1`

Output:

```text

```

## Files changed

- Created: `/mnt/Personal/Nixe/docs/mega/phase0-agent-reports/agent-04-scraper-ops-truth.md`
