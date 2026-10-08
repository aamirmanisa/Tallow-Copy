# Agent01R P1-009 Rust/native vault-provider fail-closed report

## Scope

Narrow replacement pass limited to:

- `src/request_plan.rs`
- `tests/request_plan_cli.rs`

No repo copy, no real secrets, no live external scraping, no paid APIs, no destructive actions, no commit.

## Findings before patch

Native `tallow run-plan` already had several fail-closed gates:

- `live-preflight` performed zero network I/O.
- `live` required `--approve-live`, isolated output dir, policy preflight, and GET-only native support.
- request snapshots redacted `auth_ref` through `redact_plan_snapshot_value`.
- top-level `non_claims` already included `vault_secret_resolution=false`.

Gap found: native handling treated every live `auth_ref` as unresolved (`live_unresolved_auth_ref`) and did not emit the Python Agent02-style vault reference metadata/report shape. It also had no local/fake-vs-real provider classification in the Rust runner.

## Minimal patch produced

Patch path:

- `.hermes/agent-runs/tallow-production-kanban-2026-06-22/agent01R-p1-009-rust.patch`

The patch adds native Rust request-plan vault metadata semantics matching the Agent02 Python direction:

- Parses `auth_ref` into `scheme` + `provider_id`.
- Accepts only local/fake refs as metadata-only:
  - `vault://local/...`
  - `vault://fake/...`
  - `local://...`
  - `fake://...`
- Fails closed for inline/malformed/unsupported/real provider refs with redacted `unsupported_reasons` before any network execution.
- Adds report-level `vault_resolution`:
  - `schema_version=tallow.vault_resolution_report.v1`
  - `resolver=fake_local_reference_only`
  - `references_total`
  - `references[]`
  - `no_secret_material_resolved=true`
  - `secret_material_serialized=false`
  - `auth_ref_serialized=false`
  - `real_vault_contacted=false`
  - `non_claims.no_real_vault_configuration=true`
  - `non_claims.no_real_secret_material=true`
  - `non_claims.no_live_secret_resolution=true`
- Adds per-request metadata:
  - `auth_ref_present`
  - redacted `vault_reference` containing `provider_id`, `reference_hash`, `resolution_status`, and false serialization/contact flags.
- Keeps raw `auth_ref` out of JSON reports and blocked reasons; only SHA-256 hashes are emitted.
- Preserves existing native live/network gates and redacted artifact behavior.

## Tests added

Added integration coverage in `tests/request_plan_cli.rs`:

1. `run_plan_live_preflight_accepts_fake_local_auth_ref_as_redacted_metadata`
   - Uses a loopback listener but runs `live-preflight`.
   - Confirms no network connection.
   - Confirms local `auth_ref` is accepted as metadata only.
   - Confirms raw `auth_ref` is absent from stdout JSON.
   - Confirms `provider_id=local`, `resolution_status=accepted_local_reference`, `reference_hash`, and false serialization/contact flags.

2. `run_plan_live_approved_blocks_real_vault_auth_ref_before_network_without_raw_ref`
   - Uses a loopback listener and `--approve-live` with otherwise passing policy gates.
   - Confirms unsupported real provider `vault://aws-sm/...` returns exit code 2.
   - Confirms no network connection.
   - Confirms raw `auth_ref` is absent from stdout JSON.
   - Confirms `unsupported_vault_provider`, `provider_id=aws-sm`, `resolution_status=unsupported_provider_fail_closed`, `reference_hash`, and false serialization/contact flags.

## Verification run

Commands executed from `/mnt/Personal/Nixe`:

```bash
cargo test --test request_plan_cli vault -- --nocapture
cargo test --test request_plan_cli auth_ref -- --nocapture
cargo test --test request_plan_cli -- --nocapture
cargo test --lib request_plan -- --nocapture
```

Results:

- `cargo test --test request_plan_cli vault -- --nocapture`: passed, 1 test passed.
- `cargo test --test request_plan_cli auth_ref -- --nocapture`: passed, 2 tests passed.
- `cargo test --test request_plan_cli -- --nocapture`: passed, 22 tests passed.
- `cargo test --lib request_plan -- --nocapture`: passed, 2 tests passed.

Only pre-existing warnings were emitted from unrelated modules/binaries (unused imports/variables, unexpected `real-ml` cfg). No test failures.

## Patch validation

Patch was generated from a two-file temporary baseline and checked with:

```bash
git apply --check /mnt/Personal/Nixe/.hermes/agent-runs/tallow-production-kanban-2026-06-22/agent01R-p1-009-rust.patch
```

Result: success.

## Notes / limitations

- This is intentionally metadata-only. It does **not** implement real vault/provider resolution.
- It does **not** contact a real vault.
- It does **not** serialize secret material or raw auth refs.
- Native success-path artifact bundles do not yet write a standalone `vault_resolution_report.json`; the requested Rust/native report shape is emitted in the CLI JSON report as `vault_resolution`.
- Main worktree had untracked/dirty state for the focused files before this replacement pass; no commit was made.
