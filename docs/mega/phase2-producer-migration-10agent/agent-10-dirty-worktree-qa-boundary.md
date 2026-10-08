Summary

Report-only dirty-worktree/QA-boundary review for the Phase 2 producer-migration 10-agent sweep on Linux/CachyOS.

Findings:
- The scoped worktree is intentionally dirty. Phase 2 docs/schema/config/script areas are largely untracked, and many tracked tests are modified. Treat these as shared/concurrent work; do not reset, stash, revert, broad-stage, or opportunistically edit them.
- Current checked evidence supports the existing status boundary: Phase 2 is contract-defined for the initial contract spine, not yet broadly producer-migrated, runtime-verified, benchmark-proven, live-browser-proven, or production-gated.
- `python3 scripts/validate_tallow_contracts.py` passed, so the contract spine is currently internally coherent under the targeted Linux-native validator. That pass is not sufficient evidence for producer/runtime claims.
- For this 10-agent pass, the narrow acceptance target after serial BLK-008 integration should be: target-manifest producer migration only, and only if v1/string-target inputs are normalized into v2 object targets and launcher/injection paths consume/emit that normalized shape under Linux-native gates.
- Avoid overclaims: do not mark BLK-009 extraction, BLK-010 stdlib surface, BLK-015 compliance/artifacts/error-taxonomy, scheduler, performance, live browser, Windows, or production scraper readiness as closed from BLK-008 work alone.

Evidence reviewed

- `docs/mega/phase2-producer-migration-10agent/README.md`
  - Defines this sweep as Phase 2 continuation after the initial contract spine.
  - Primary target is BLK-008: v1 string-target manifests -> v2 object-target normalization and launcher/injection wiring.
  - Requires report-only behavior, exact commands/outputs, and distinction between source-present, contract-defined, producer-migrated, runtime-verified, and production-gated.
- `docs/mega/tallow-1000x-blocker-register.md`
  - Phase 2 status says contract-defined, not producer-migrated or runtime-verified.
  - BLK-008 remains open until Linux-native v1->v2 migration/validation and launcher/injection wiring are added.
  - BLK-009, BLK-010, and BLK-015 remain open.
- `docs/architecture/tallow-phase2-contracts.md`
  - Defines status semantics:
    - Contract-defined: schema/example exists and passes Linux-native contract validator.
    - Producer-migrated: scripts/runtime emit or consume the new contract.
    - Runtime-verified: Tallow/launcher runs produce artifacts matching the contract.
  - States target manifest v2 producer status is pending; legacy PowerShell/TL launchers still use older URL/config paths.
- `docs/operations/tallow-contract-validation.md`
  - States the validator is targeted/stdlib-only, not a full JSON Schema validator.
  - States passing validator does not mean legacy PowerShell producers or Tallow runtime code emit contracts.
- `docs/mega/tallow-1000x-docs-contract-map.md`
  - Marks v2 target manifest, extraction schema, error taxonomy, and artifact manifest as contract-defined only/pending producer wiring.
  - Notes manifest injection is partial for per-domain headers and non-GET/payload entries.
- `docs/mega/tallow-1000x-capability-matrix.md`
  - Target manifest row remains Partial: initial v2 contract is defined and validator passes, but scripts/runtime still use or preserve legacy/string-target paths and do not execute full object-target semantics.
  - Launch/report/artifact, extraction, compliance/privacy, scheduler, and benchmarks remain Partial.
- Scoped git status/diff outputs below.

Commands run and exact outputs

Command:
`git status --short -- .hermes/project-memory.md docs/mega docs/architecture docs/operations schemas/tallow configs/tallow scripts tests`

Exit code: 0

Output:
```text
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
?? configs/tallow/
?? docs/architecture/
?? docs/mega/
?? docs/operations/
?? schemas/tallow/
?? scripts/AGENTS.override.md
?? scripts/alert_success_drop.ps1
?? scripts/analyze_route_distribution.ps1
?? scripts/apollo_turbo_max_parallel_graphql_json.tl
?? scripts/apollo_turbo_parallel_check.tl
?? scripts/benchmark_all_sites.ps1
?? scripts/benchmark_batch_http.tl
?? scripts/benchmark_compiler_parser.ps1
?? scripts/benchmark_copy_engine.ps1
?? scripts/benchmark_scaling_s0s1.ps1
?? scripts/build_domain_dashboard.ps1
?? scripts/build_phase7_baseline_uplift_evidence.ps1
?? scripts/build_phase8_expansion_evidence.ps1
?? scripts/build_scan_mega_rollup.ps1
?? scripts/build_site_profiles_mega_sheet.ps1
?? scripts/check_tallow_search_policy.sh
?? scripts/classify_site_profiles.tl
?? scripts/codex/
?? scripts/collect_ci_required_checks.ps1
?? scripts/collect_release_signoff_gates.ps1
?? scripts/cost_compliance_gate.ps1
?? scripts/dual_cycle_slo_gate.ps1
?? scripts/enable_ls_compat.ps1
?? scripts/expansion_gate_runner.ps1
?? scripts/export_run_ndjson.ps1
?? scripts/export_run_parquet.ps1
?? scripts/extract_run_metrics.ps1
?? scripts/extractor_sla_gate.ps1
?? scripts/full_run_slo_gate.ps1
?? scripts/gasbuddy_turbo_max_parallel_json.tl
?? scripts/generate_copy_benchmark_dataset.ps1
?? scripts/generate_golden_files.ps1
?? scripts/hetzner_register_api_token.ps1
?? scripts/hetzner_remote_validation_runner.ps1
?? scripts/hetzner_run_unresolved_gates.ps1
?? scripts/inject_manifest_into_tl.ps1
?? scripts/launch_tallow_parallel.ps1
?? scripts/launcher_integration_test.ps1
?? scripts/line133_run_known_good_levels.ps1
?? scripts/line133_write_u2_report.ps1
?? scripts/line134_generate_completeness_report.ps1
?? scripts/line135_generate_line133_tied_report.ps1
?? scripts/line233_t1t2_uplift_check.ps1
?? scripts/line243_validate_scaling_gate.ps1
?? scripts/line246_local_pilot_server.py
?? scripts/line246_mock_server.py
?? scripts/line246_validate_scaling_gate.ps1
?? scripts/line253_validate_gate.ps1
?? scripts/line257_validate_gate.ps1
?? scripts/line262_validate_cost_compliance.ps1
?? scripts/line267_policy.json
?? scripts/line267_signoff_override.json
?? scripts/line267_validate_cost_compliance.ps1
?? scripts/line26_validate_baseline_ratio.ps1
?? scripts/line270_validate_expansion_2000.py
?? scripts/line271_validate_expansion_14400.py
?? scripts/line272_validate_dual_cycle.ps1
?? scripts/line275_validate_full_run_slo.ps1
?? scripts/line280_validate_dual_cycle.ps1
?? scripts/line284_run_full_run_slo.ps1
?? scripts/line316_evaluate_go.ps1
?? scripts/line_runtime_probe.ps1
?? scripts/ls.ps1
?? scripts/merge_mega_sheet_all_sites.ps1
?? scripts/no_regression_gate.ps1
?? scripts/normalize_csv_columns.ps1
?? scripts/package_artifact_bundle.ps1
?? scripts/phase1_smoke_ladder.ps1
?? scripts/phase1_smoke_ladder.py
?? scripts/policy_manifest_validate.ps1
?? scripts/prepare_tallow_run_config.ps1
?? scripts/profile_sites.tl
?? scripts/quality_gate_all_sites.ps1
?? scripts/queue_dispatcher.ps1
?? scripts/release_readiness_report.ps1
?? scripts/replay_failed_requests.ps1
?? scripts/retry_budget_engine.ps1
?? scripts/run_baseline_benchmark_500.ps1
?? scripts/run_e2e_mock_targets.ps1
?? scripts/run_snapshot_db_quality_gate.ps1
?? scripts/run_zacks_full_pipeline.ps1
?? scripts/run_zacks_level_matrix.ps1
?? scripts/smbdealhunter_public_pipeline.tl
?? scripts/tallow_doctor.ps1
?? scripts/tallow_max_scraper_graphql_json_parallel.tl
?? scripts/tallow_max_scraper_graphql_json_parallel_v2.tl
?? scripts/tallow_max_stealth_parallel_graphql_json_scraper.tl
?? scripts/tmp_arcgis_geocode_probe.tl
?? scripts/tmp_arcgis_poi_probe.tl
?? scripts/tmp_arcgis_probe.tl
?? scripts/tmp_arcgis_query.tl
?? scripts/tmp_arcgis_query_simple.tl
?? scripts/tmp_baytown_chamber_probe.tl
?? scripts/tmp_baytown_layers.tl
?? scripts/tmp_baytown_queries.tl
?? scripts/tmp_chambers_dtconst.tl
?? scripts/tmp_chambers_post_probe.tl
?? scripts/tmp_chambers_probe.tl
?? scripts/tmp_chambers_queries.tl
?? scripts/tmp_chambers_search.tl
?? scripts/tmp_chambers_search_more.tl
?? scripts/tmp_chambers_searchtable_get.tl
?? scripts/tmp_chamberscad_site_probe.tl
?? scripts/tmp_harris_8944_grand.tl
?? scripts/tmp_harris_where_quote.tl
?? scripts/tmp_hcad_home.tl
?? scripts/tmp_hcad_js_probe.tl
?? scripts/tmp_hcad_org_probe.tl
?? scripts/tmp_hcad_probe.tl
?? scripts/tmp_hcad_search_probe.tl
?? scripts/tmp_overpass_kumi.tl
?? scripts/tmp_overpass_test.tl
?? scripts/tmp_overpass_test2.tl
?? scripts/tmp_owner_point_query.tl
?? scripts/tmp_poi_near_bound.tl
?? scripts/tmp_poi_nearby.tl
?? scripts/tmp_probe_sources.tl
?? scripts/tmp_reverse_kroozin.tl
?? scripts/tmp_reverse_target.tl
?? scripts/tmp_stratmap_probe.tl
?? scripts/tmp_stratmap_urls.tl
?? scripts/tmp_target_exact_probe.tl
?? scripts/validate_output_convention.ps1
?? scripts/validate_output_schema.ps1
?? scripts/validate_rows_strict.ps1
?? scripts/validate_tallow_contracts.py
?? scripts/zacks_fill_missing_turbo.tl
?? scripts/zacks_level_matrix.tl
?? scripts/zacks_mega_dump.tl
?? scripts/zacks_quality_gate.ps1
?? tests/AGENTS.override.md
?? tests/browser_flow_runtime_integration.rs
?? tests/copy_engine_basic.rs
?? tests/copy_engine_contract.rs
?? tests/perf_copy_engine.rs
```

Command:
`git diff --name-status -- .hermes/project-memory.md docs/mega docs/architecture docs/operations schemas/tallow configs/tallow scripts tests`

Exit code: 0

Output:
```text
M	tests/browser_codegen_integration.rs
M	tests/compiler_bench.rs
M	tests/fixtures/copy_dir.tl
M	tests/fixtures/copy_single.tl
M	tests/fixtures/filter_test.tl
M	tests/fixtures/stdlib_codegen_test.tl
M	tests/fuzz_safety.rs
M	tests/perf_binary_startup.rs
M	tests/perf_install.rs
M	tests/pkg_archive.rs
M	tests/pkg_cache.rs
M	tests/pkg_cli.rs
M	tests/pkg_import.rs
M	tests/pkg_lockfile.rs
M	tests/pkg_manifest.rs
M	tests/pkg_registry.rs
M	tests/pkg_resolver.rs
M	tests/stdlib_dispatch.rs
M	tests/stdlib_fs.rs
M	tests/stdlib_json.rs
M	tests/stdlib_math_env.rs
M	tests/stdlib_rand.rs
M	tests/stdlib_time_log.rs
```

Command:
`git diff --stat -- tests`

Exit code: 0

Output:
```text
tests/browser_codegen_integration.rs  |  60 ++++++++--
 tests/compiler_bench.rs               |   4 +-
 tests/fixtures/copy_dir.tl            |  34 +++---
 tests/fixtures/copy_single.tl         |  22 ++--
 tests/fixtures/filter_test.tl         |  10 +-
 tests/fixtures/stdlib_codegen_test.tl |  64 +++++------
 tests/fuzz_safety.rs                  | 134 +++++++++++++++++++----
 tests/perf_binary_startup.rs          |  25 ++++-
 tests/perf_install.rs                 |  52 ++++++---
 tests/pkg_archive.rs                  |   2 +-
 tests/pkg_cache.rs                    |  56 +++++++---
 tests/pkg_cli.rs                      |  95 +++++++++++-----
 tests/pkg_import.rs                   | 201 ++++++++++++++++++++++++++++++++--
 tests/pkg_lockfile.rs                 |  10 +-
 tests/pkg_manifest.rs                 |  26 ++++-
 tests/pkg_registry.rs                 |  54 +++++++--
 tests/pkg_resolver.rs                 |  31 ++++--
 tests/stdlib_dispatch.rs              |  24 ++--
 tests/stdlib_fs.rs                    |  20 +++-
 tests/stdlib_json.rs                  |  36 ++++--
 tests/stdlib_math_env.rs              |   5 +-
 tests/stdlib_rand.rs                  |  17 ++-
 tests/stdlib_time_log.rs              |  30 ++++-
 23 files changed, 777 insertions(+), 235 deletions(-)
```

Command:
`git diff --name-only -- scripts schemas/tallow configs/tallow docs/mega docs/architecture docs/operations .hermes/project-memory.md`

Exit code: 0

Output:
```text
```

Command:
`python3 scripts/validate_tallow_contracts.py`

Exit code: 0

Output:
```text
contract validation passed
```

Command:
`git status --short -- docs/mega/phase2-producer-migration-10agent`

Exit code: 0

Output:
```text
?? docs/mega/phase2-producer-migration-10agent/
```

Recommended serial edits

1. Preserve the dirty-worktree boundary before integration.
   - Do not use broad commands such as `git add docs/ scripts tests`, `git checkout -- .`, reset, stash, or revert.
   - Review each agent report and integrate with path-specific patches only.
   - Keep report files additive under `docs/mega/phase2-producer-migration-10agent/` until the serial integrator intentionally updates shared status docs.

2. Narrowly define any BLK-008 success language.
   Acceptable wording after successful serial work and gates:
   - `BLK-008 target-manifest producer migration is complete for the Linux/CachyOS v1->v2/object-target launcher path exercised by the Phase 2 gates.`
   - `Target manifest v2 is producer-migrated for the covered Linux launcher/injection flow.`

   Avoid broader wording unless separately proven:
   - Do not say all Phase 2 contracts are producer-migrated.
   - Do not say Phase 2 is runtime-verified unless a Tallow/launcher run produces artifacts matching the new contracts.
   - Do not say production scraper readiness, 1000x readiness, live browser readiness, benchmark readiness, or Windows readiness.

3. Minimum BLK-008 serial integration boundary.
   To call BLK-008 producer-migrated, require all of the following:
   - A Linux-native v1/string-target -> v2/object-target normalization path exists.
   - Legacy string target inputs map to stable object targets with generated/stable IDs and `method: GET` defaults.
   - The normalized target object preserves/propagates URL, headers, policy/compliance metadata, request method/body where present, extraction references, browser fallback policy, artifact policy, retry/policy data, and migration metadata required by the contract.
   - Launcher/injection code consumes normalized object targets, not only the legacy URL list.
   - The flow emits or records a normalized manifest/artifact that can be inspected by gates.
   - Backward compatibility is documented for legacy v1/string-target manifests.
   - The Linux-native contract validator still passes.
   - At least one targeted migration/launcher gate demonstrates non-GET or header/payload/fallback fields are not silently dropped, or clearly limits the acceptance wording to GET-only compatibility.

4. Shared docs that may need serial updates after implementation, not during parallel report collection:
   - `docs/architecture/tallow-phase2-contracts.md`: change only Target manifest v2 Producer status from pending to producer-migrated, if gates prove it. Leave extraction, error taxonomy, artifact manifest, and contract index statuses at their true levels.
   - `docs/mega/tallow-1000x-blocker-register.md`: change BLK-008 status only if the BLK-008 acceptance boundary is met; leave BLK-009, BLK-010, and BLK-015 open.
   - `docs/mega/tallow-1000x-capability-matrix.md`: update the Target manifest schema row with concrete evidence paths/commands; do not promote unrelated rows.
   - `docs/operations/manifest-injection.md`, `docs/operations/quickstart.md`, and `docs/operations/operator-checklist.md`: update only after launcher/injection behavior actually changes.
   - `schemas/tallow/contract-index.json`: update only if new contract files are added; do not use it to imply runtime behavior.

5. Risky paths not to touch except by explicit serial ownership:
   - `.hermes/project-memory.md` is untracked and outside this report’s write scope.
   - `tests/*` has 23 tracked modified files plus untracked new tests; these are likely concurrent Phase 1/stdlib/pkg/copy work and should not be edited or staged by the Phase 2 QA/report agent.
   - `scripts/*` contains many untracked PowerShell/TL/Python utilities, including probes and validation scripts; avoid edits/staging except intentional BLK-008 integration files.
   - `scripts/tmp_*` probe files look especially unsafe to treat as canonical migration artifacts.
   - `docs/mega`, `docs/architecture`, `docs/operations`, `schemas/tallow`, and `configs/tallow` are untracked at top-level status; they contain the current contract-spine evidence but should be touched only through explicit serial patches.

Validation/gate commands

Recommended pre-acceptance commands for serial BLK-008 integration:

```bash
git status --short -- .hermes/project-memory.md docs/mega docs/architecture docs/operations schemas/tallow configs/tallow scripts tests
python3 scripts/validate_tallow_contracts.py
python3 -m json.tool configs/tallow/targets.v2.example.json >/dev/null
python3 -m json.tool schemas/tallow/target-manifest-v2.schema.json >/dev/null
git diff --check -- .hermes/project-memory.md docs/mega docs/architecture docs/operations schemas/tallow configs/tallow scripts tests
```

Recommended additional gates once a BLK-008 migrator/launcher path exists:

```bash
# Replace <migration-command> with the actual Linux-native migrator command added by the serial integrator.
<migration-command> --input configs/tallow/targets.example.json --output /tmp/tallow-targets.v2.normalized.json
python3 -m json.tool /tmp/tallow-targets.v2.normalized.json >/dev/null
python3 scripts/validate_tallow_contracts.py

# Keep Phase 1 regression protection green after producer migration.
python3 scripts/phase1_smoke_ladder.py --skip-build --skip-targeted-tests
```

Acceptance should also include a targeted launcher/injection proof that reads the normalized object targets. If no such command exists after integration, BLK-008 should remain open or be marked only as `normalizer-added`, not producer-migrated.

Blockers / risks

- Dirty-worktree risk is high. Scoped status shows many untracked docs/schema/config/scripts and 23 tracked modified test files. Broad staging or edits can easily capture unrelated work.
- The current validator pass proves only targeted contract-spine coherence. It is explicitly not a full JSON Schema validation and not a producer/runtime proof.
- PowerShell-heavy existing producer scripts are legacy/non-target for the active Linux/CachyOS gate. They are useful evidence of current producer shape, but passing or existing `.ps1` files should not be used as Linux producer-migration proof.
- Top-level `docs/mega/`, `docs/architecture/`, `docs/operations/`, `schemas/tallow/`, and `configs/tallow/` appear untracked in scoped status; until serial integration decides ownership, treat all contents as shared volatile evidence.
- Existing docs already warn that manifest injection is partial for per-domain headers and non-GET/payload entries. If serial work only preserves GET URL lists, do not claim full object-target migration.
- BLK-009, BLK-010, and BLK-015 are downstream/open. A successful BLK-008 migration can unblock them but does not close them.
- Runtime verification remains a separate boundary: producer-migrated means scripts/runtime emit or consume a contract; runtime-verified means an actual Tallow/launcher run produced contract-matching artifacts.

Confidence

High for dirty-worktree scope and current acceptance boundary: evidence is backed by scoped git status/diff, current Phase 2 architecture/operations docs, blocker register, capability matrix, and a live validator pass.

Medium for final 10-agent acceptance wording before all other agent reports are available: this report can define the QA boundary, but final acceptance should incorporate the other nine reports and any serial integration diffs before updating shared status docs.
