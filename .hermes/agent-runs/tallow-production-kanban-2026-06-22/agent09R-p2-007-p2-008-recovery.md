# Agent09R P2-007/P2-008 Recovery Report

Scope: report-only replacement pass for P2-007 operator CLI consolidation and P2-008 error taxonomy unification. No source edits were made.

## Commands run

- `git status --short --branch` — repo is on `master` with many pre-existing modified/deleted/untracked files; I did not reset/stash/revert.
- `COLUMNS=120 cargo run --locked -- --help` — failed with exit 101 because Cargo could not infer the binary; available bins include `tallow`.
- `COLUMNS=120 cargo run --locked --bin tallow -- --help` — passed and printed the current command surface.
- `COLUMNS=120 cargo run --locked --bin tallow -- run-plan --help` — passed and confirmed `run-plan` currently requires `--plan <PLAN>`.
- `cargo test --locked --test request_plan_execution_core execution_core_error_classification_matches_request_plan_runner -- --nocapture` — passed: 1 test ok, with existing warnings.
- `python3 scripts/validate_tallow_contracts.py` — passed: `contract validation passed`.

## P2-007 current CLI surface gaps

Target operator workflow in the plan:

```bash
tallow doctor
tallow doctor --stdlib-scraper
tallow check <file.tl>
tallow run <file.tl>
tallow validate-manifest <sources_manifest.json>
tallow build-plan <sources_manifest.json>
tallow run-plan <request-plan.v1.json> --dry-run
tallow package-report <run-dir>
```

Observed from `src/main.rs`/help:

- Present: `doctor`, `doctor --stdlib-scraper`, `check`, `run`, `run-plan`.
- Missing as Rust CLI commands: `validate-manifest`, `build-plan`, `package-report`.
- Existing implementation scripts exist for at least build/run-plan/package-adjacent behavior:
  - `scripts/build_tallow_request_plan.py`
  - `scripts/run_tallow_request_plan.py`
  - artifact bundle scripts exist, but no first-class `tallow package-report` command was found.
- `run-plan` syntax does not match the target command: current help is `tallow run-plan [OPTIONS] --plan <PLAN>`, not `tallow run-plan <request-plan.v1.json> --dry-run`.
- The top-level CLI contains many unrelated transfer/vault/browser/package commands, so the production scraping operator path is not visually consolidated or help-tested.

## P2-008 current error taxonomy gaps

Observed current assets:

- `schemas/tallow/error-taxonomy.v1.json` enumerates canonical kinds: `none`, `transport`, `dns`, `tls`, `timeout`, `http_4xx`, `auth`, `rate_limited`, `http_5xx`, `robots_policy`, `browser`, `extraction`, `validation`, `body_too_large`, `storage`, `internal`, `unknown`.
- `schemas/tallow/error-taxonomy.schema.json` validates taxonomy entries, but it does not define a reusable emitted error object with the P2-008 required fields: `kind`, `message`, `retryable`, `policy_blocked`, `source_target_id`, `url`, `phase`.
- `src/request_plan.rs` emits request rows with `error_kind`, `error_message`, `retryable` for live rows, and `blocked_reasons` with `reason`, `code`, `severity`, etc. Blocked rows use `error_kind: validation` and `error_message`, but do not emit a canonical object containing all P2-008 fields.
- `scripts/run_tallow_request_plan.py` has a parallel `classify_error()` and report/artifact metadata fields, but no shared taxonomy loader/validator. It currently maps HTTP 401/403 into generic `http_4xx`, while Rust maps 401/403 to `auth`.
- Many reason/error codes are not taxonomy kinds (`live_approval_required`, `policy_denylist`, `unsupported_method`, `source_manifest_missing`, etc.). They need explicit compatibility mapping into canonical kind + phase + policy_blocked/retryable semantics.
- Relevant tests exist for request-plan CLI gates and one Rust classification test, but I did not find a dedicated `tests/test_error_taxonomy.py` or cross-surface assertion that every emitted error has the required P2-008 shape.

## Recommended first RED tests

1. **Operator CLI command presence/help snapshot**
   - Add a Rust integration test that runs `tallow --help` and asserts the target operator commands exist.
   - Expected RED now: `validate-manifest`, `build-plan`, and `package-report` are absent.

2. **`run-plan` target syntax compatibility**
   - Add a CLI test invoking `tallow run-plan <plan_path> --dry-run --report-path <report>`.
   - Expected RED now: Clap requires `--plan <PLAN>` and rejects the positional form.

3. **Manifest/build/package wrapper smoke tests**
   - Add no-network tests for:
     - `tallow validate-manifest tests/fixtures/public_source_manifest_minimal.json`
     - `tallow build-plan <manifest> --output <tmp plan>`
     - `tallow package-report <run-dir> --output <tmp package/report>`
   - Expected RED now: subcommands are not defined.

4. **Canonical error object shape on native blocked `run-plan`**
   - Add a request-plan CLI test for a blocked policy/live case asserting each request has `error` or equivalent canonical fields: `kind`, `message`, `retryable`, `policy_blocked`, `source_target_id`, `url`, `phase`.
   - Expected RED now: fields are split across `error_kind`, `error_message`, and `blocked_reasons`, with missing `policy_blocked`, `source_target_id`, and `phase`.

5. **Cross-layer taxonomy consistency test**
   - Add `tests/test_error_taxonomy.py` to load the taxonomy and assert Rust/Python/compliance/extraction classifications map to known canonical kinds. Include HTTP 401/403, 429, 5xx, policy denylist, browser fallback blocked, extraction quarantine, and storage/artifact write failures.
   - Expected RED now: Python 401/403 maps to `http_4xx` instead of `auth`; several reason codes lack explicit taxonomy mappings.

## Top 5 recommended changes

1. Add first-class Rust subcommands `validate-manifest`, `build-plan`, and `package-report`, delegating to existing safe local implementation paths or small Rust wrappers; keep Python scripts as implementation details.
2. Make `run-plan` accept the planned positional path syntax while preserving `--plan` for compatibility, and add help snapshots for the operator workflow.
3. Introduce a reusable emitted error schema/envelope for P2-008 required fields and validate run reports/artifacts against it.
4. Centralize taxonomy mapping in shared Rust/Python tables or generated fixtures from `schemas/tallow/error-taxonomy.v1.json`; eliminate duplicated divergent classifiers.
5. Map all existing `blocked_reasons.code` values into canonical `kind`, `phase`, `policy_blocked`, and `retryable` values, while retaining old codes as compatibility detail fields.

## Bottom line

P2-007 is partially implemented: core `doctor/check/run/run-plan` surfaces exist, but the operator workflow is not yet complete or syntax-aligned. P2-008 has a useful taxonomy catalog and some request-plan error fields, but not a unified emitted error shape across Rust, Python runner, compliance, browser fallback, extraction validation, and packaging. The safest next implementation move is to add the RED tests above before touching behavior.
