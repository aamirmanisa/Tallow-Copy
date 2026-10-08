# scripts/ INDEX — generated inventory

> Generated 2026-09-05 by the C6 docs/scripts wave (static snapshot). Regenerate after large script changes.
> Truth labels: `.ps1` files are Windows-era and non-target on Linux/CachyOS unless a Linux-native equivalent or a
> workflow reference exists (see classes below). `.py` files are the maintained Linux surface. `tmp_*` files are
> low-signal probes by convention (`scripts/AGENTS.override.md`) — sweep candidates, not logic.

## Summary

| Kind | Count | Note |
| --- | --- | --- |
| `.ps1` | 71 | 68 of 71 are deletion candidates (confirm before removing); 3 CI-referenced |
| `.py` | 36 | maintained Linux surface (mixed: gates, validators, research one-offs) |
| `.sh` | 3 | check_tallow_search_policy.sh, disable_tor_only_egress.sh, enable_tor_only_egress.sh |
| `.tl` | 95 | includes 35 `tmp_*` low-signal probes |

## PowerShell (.ps1) — candidates for deletion — confirm before removing

Windows is a documented non-target (docs-truth spine). None of these run on the Linux target except where a
workflow invokes them via `pwsh`. **Deletion candidates — confirm before removing.**

| Class | Meaning |
| --- | --- |
| CI | still referenced from .github/workflows/*.yml — RETAIN until those workflows migrate to Linux-native gates |
| L | line1xx-line3xx mega-program gate family (Apr-May 2026, Windows era) — deletion candidate |
| Z | Zacks-era pipeline helper — deletion candidate |
| H | Hetzner cloud helper (Windows-era) — deletion candidate |
| B | benchmark-era helper — deletion candidate unless a Linux-native benchmark flow needs it |
| T | PS1 twin/orphan of a maintained Linux .py (Phase 6/7) — deletion candidate (see duplicate pairs) |
| G | other legacy helper — deletion candidate unless actively used |

| File | Class | E:\\Nixe refs |
| --- | --- | --- |
| alert_success_drop.ps1 | G | 0 |
| analyze_route_distribution.ps1 | G | 3 |
| benchmark_all_sites.ps1 | B | 0 |
| benchmark_compiler_parser.ps1 | B | 0 |
| benchmark_copy_engine.ps1 | B | 0 |
| benchmark_scaling_s0s1.ps1 | B | 0 |
| build_domain_dashboard.ps1 | T | 0 |
| build_phase7_baseline_uplift_evidence.ps1 | G | 2 |
| build_phase8_expansion_evidence.ps1 | G | 3 |
| build_scan_mega_rollup.ps1 | G | 8 |
| build_site_profiles_mega_sheet.ps1 | G | 0 |
| collect_ci_required_checks.ps1 | CI | 0 |
| collect_release_signoff_gates.ps1 | G | 0 |
| cost_compliance_gate.ps1 | G | 0 |
| dual_cycle_slo_gate.ps1 | G | 5 |
| enable_ls_compat.ps1 | G | 0 |
| expansion_gate_runner.ps1 | G | 15 |
| export_run_ndjson.ps1 | T | 0 |
| export_run_parquet.ps1 | T | 0 |
| extract_run_metrics.ps1 | T | 0 |
| extractor_sla_gate.ps1 | G | 1 |
| full_run_slo_gate.ps1 | G | 1 |
| generate_copy_benchmark_dataset.ps1 | B | 0 |
| generate_golden_files.ps1 | G | 0 |
| hetzner_register_api_token.ps1 | H | 1 |
| hetzner_remote_validation_runner.ps1 | H | 1 |
| hetzner_run_unresolved_gates.ps1 | H | 1 |
| inject_manifest_into_tl.ps1 | G | 0 |
| launch_tallow_parallel.ps1 | G | 0 |
| launcher_integration_test.ps1 | G | 0 |
| line133_run_known_good_levels.ps1 | L | 0 |
| line133_write_u2_report.ps1 | L | 0 |
| line134_generate_completeness_report.ps1 | L | 0 |
| line135_generate_line133_tied_report.ps1 | L | 0 |
| line233_t1t2_uplift_check.ps1 | L | 3 |
| line243_validate_scaling_gate.ps1 | L | 3 |
| line246_validate_scaling_gate.ps1 | L | 3 |
| line253_validate_gate.ps1 | L | 0 |
| line257_validate_gate.ps1 | L | 0 |
| line262_validate_cost_compliance.ps1 | L | 0 |
| line267_validate_cost_compliance.ps1 | L | 0 |
| line26_validate_baseline_ratio.ps1 | L | 4 |
| line272_validate_dual_cycle.ps1 | L | 6 |
| line275_validate_full_run_slo.ps1 | L | 1 |
| line280_validate_dual_cycle.ps1 | L | 6 |
| line284_run_full_run_slo.ps1 | L | 1 |
| line316_evaluate_go.ps1 | L | 10 |
| line_runtime_probe.ps1 | L | 1 |
| ls.ps1 | G | 0 |
| merge_mega_sheet_all_sites.ps1 | G | 0 |
| no_regression_gate.ps1 | G | 0 |
| normalize_csv_columns.ps1 | G | 0 |
| package_artifact_bundle.ps1 | T | 0 |
| phase1_smoke_ladder.ps1 | G | 0 |
| policy_manifest_validate.ps1 | G | 0 |
| prepare_tallow_run_config.ps1 | CI | 0 |
| quality_gate_all_sites.ps1 | G | 0 |
| queue_dispatcher.ps1 | T | 0 |
| release_readiness_report.ps1 | G | 0 |
| replay_failed_requests.ps1 | T | 0 |
| retry_budget_engine.ps1 | G | 0 |
| run_baseline_benchmark_500.ps1 | B | 0 |
| run_e2e_mock_targets.ps1 | G | 0 |
| run_snapshot_db_quality_gate.ps1 | G | 0 |
| run_zacks_full_pipeline.ps1 | Z | 0 |
| run_zacks_level_matrix.ps1 | Z | 0 |
| tallow_doctor.ps1 | CI | 0 |
| validate_output_convention.ps1 | G | 0 |
| validate_output_schema.ps1 | G | 0 |
| validate_rows_strict.ps1 | G | 0 |
| zacks_quality_gate.ps1 | Z | 0 |

### CI-referenced (RETAIN)

`collect_ci_required_checks.ps1` (`.github/workflows/production-gates.yml`), `prepare_tallow_run_config.ps1` and
`tallow_doctor.ps1` (`.github/workflows/tallow-scraper-tools-ci.yml`). These may execute under `pwsh` on ubuntu
runners — migrate the workflows to Linux-native gates before removing.

## Duplicate py/ps1 pairs

| PS1 (legacy) | Linux .py (maintained) | Note |
| --- | --- | --- |
| extract_run_metrics.ps1 | extract_run_metrics.py | Phase 7 run metrics |
| replay_failed_requests.ps1 | replay_failed_requests.py | Phase 7 dry-run replay |
| package_artifact_bundle.ps1 | package_artifact_bundle.py | Phase 7 artifact bundle |
| build_domain_dashboard.ps1 | build_domain_dashboard.py | Phase 7 domain dashboard |
| queue_dispatcher.ps1 | queue_scheduler.py | Phase 6 scheduler (approximate twin — dispatcher vs scheduler) |
| export_run_ndjson.ps1 | — | no Linux twin; only NDJSON exporter is this .ps1 |
| export_run_parquet.ps1 | — | no Linux twin; only Parquet exporter is this .ps1 |

## Python (.py)

| File | Role |
| --- | --- |
| aga_khan_add_sheets.py | research one-off (no tests/docs) |
| aga_khan_excel.py | research one-off (no tests/docs) |
| aga_khan_final.py | research one-off (no tests/docs) |
| aga_khan_update.py | research one-off (no tests/docs) |
| anonymous_line.py | research one-off (no tests) |
| benchmark_phase10_fixture.py | Phase 10 local/offline benchmark protocol |
| build_domain_dashboard.py | Phase 7 domain dashboard — maintained (PS1 twin exists) |
| build_research_package.py | P1-006 source-backed research package initializer |
| build_tallow_request_plan.py | Phase 2 request-plan builder |
| camoufox_geofalse.py | operational probe helper (no tests) |
| camoufox_smoke.py | operational probe helper (no tests) |
| compare_tallow_firecrawl_offline.py | Phase 10 offline Firecrawl fixture comparator |
| compliance_gate.py | Phase 9 local/no-secret compliance gate |
| dealhunter_cron.py | operational one-off — implies a cron contract not documented in docs/operations |
| extract_run_metrics.py | Phase 7 run metrics — maintained (PS1 twin exists) |
| generate_stdlib_surface_manifest.py | P2-001 stdlib surface manifest generator |
| line246_local_pilot_server.py | line-era local pilot server — no tests/docs |
| line246_mock_server.py | line-era mock server — no tests/docs |
| line270_validate_expansion_2000.py | line-era expansion validator — Linux-runnable; E:\Nixe fixed 2026-09-05 |
| line271_validate_expansion_14400.py | line-era expansion validator — Linux-runnable; E:\Nixe fixed 2026-09-05 |
| normalize_tallow_targets.py | Phase 2 v1->v2 target normalizer |
| package_artifact_bundle.py | Phase 7 artifact bundle — maintained (PS1 twin exists) |
| phase1_smoke_ladder.py | Phase 1 Linux smoke ladder — canonical regression gate |
| pw_firefox_test.py | playwright probe helper (no tests) |
| pw_raw_test.py | playwright probe helper (no tests) |
| queue_scheduler.py | Phase 6 Linux-native durable scheduler — maintained |
| realtor_parse.py | research one-off (no tests) |
| replay_failed_requests.py | Phase 7 dry-run replay — maintained (PS1 twin exists) |
| run_tallow_request_plan.py | Phase 2/8 request-plan runner (dry-run/local/mock/native GET) |
| tabc_rss_downloader.py | operational one-off (no tests) |
| tallow_production_ci_gates.py | P2-005/006 canonical gate runner (offline/fail-closed) |
| validate_extraction_rows.py | Phase 5 extraction-row validator |
| validate_tallow_contracts.py | Phase 2/5 contract validator (target-manifest/extraction/error-object) |
| zabalist_camoufox.py | research probe (no tests) |
| zabalist_raw.py | research probe (no tests) |
| zabalist_tscheck.py | research probe (no tests) |

## `E:\\Nixe` path drift status

Scanned 2026-09-05 (`rg 'E:\\\Nixe' scripts/`): 23 files contain the Windows drive-root.

- **Fixed in Linux-running validators (this wave):** `line270_validate_expansion_2000.py` (5 refs) and
  `line271_validate_expansion_14400.py` (7 refs) now default to `/mnt/Personal/Nixe/...` (docstring notes the correction).
- **Remaining (21 `.ps1`, historical/non-target):** listed with counts in the .ps1 table above.
- **Other script-adjacent hits** (non-`.ps1`): `scripts/codex/show-active-instructions.ps1` (PowerShell inside a Linux tooling dir)
  and root `sync_nas.bat` are outside this inventory's extension scan but share the same Windows-era status.

## Notes / hygiene

- No hardcoded credential literals found in `scripts/*.py|*.sh|*.json` (16+ char key/value scan, CAP10 2026-09-05).
- `scripts/codex/show-active-instructions.ps1` is PowerShell inside a Linux tooling directory — deletion candidate or
  archive under a `windows-legacy/` banner.
- `tmp_*` probes (~35 files) are declared low-signal by `scripts/AGENTS.override.md`; sweep as clutter, not logic.
- The 71 `.ps1` inventory includes the full `line1xx-line3xx` gate family, `launch_tallow_parallel.ps1`,
  `queue_dispatcher.ps1`, and `release_readiness_report.ps1` — Windows-era artifacts of the old mega/Zacks programs.
