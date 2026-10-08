# Final integration report — Phase 11 controlled proving grounds

Timestamp: 2026-06-13T13:56:24Z

## Verdict

Phase 11 is accepted for the scoped controlled local proving-ground contract proof.

This acceptance covers only local/fixture proof that Tallow-produced artifacts can be consumed by two downstream product surfaces under strict contracts:

- Tallow Search route-mix artifact proof.
- HackTheCart artifact-to-product import preview proof.

It does not claim live scraping/crawling, production database/search-index writes, all-sites rollout, production Tallow Search readiness, production HackTheCart import readiness, deploy/release readiness, paid benchmark/API readiness, real secrets/vault integration, legal/compliance approval, or Windows support.

## 10-agent sweep

Report directory: `docs/mega/phase11-proving-grounds-10agent/`

Artifacts produced:

- `README.md`
- `preflight-git-status-short.txt`
- `agent-01-current-state.md`
- `agent-02-contract-surface.md`
- `agent-03-runtime-implementation.md`
- `agent-04-test-plan.md`
- `agent-05-compliance-security.md`
- `agent-06-docs-status.md`
- `agent-07-artifacts-observability.md`
- `agent-08-integration-design.md`
- `agent-09-validation-matrix.md`
- `final-independent-qa-report.md`
- `final-integration-report.md`

Preflight recorded a large dirty worktree and the integration stayed inside the selected phase's allowed scope.

## Serial integration

Implemented the narrow local proof slice after report-only reconnaissance:

- Added Tallow Search Phase 11 route-mix proof code in `tallow-search/api/src/phase11_route_mix.rs`.
- Wired the module in `tallow-search/api/src/main.rs`.
- Added route-mix contract tests in `tallow-search/api/tests/phase11_route_mix_artifact_contract.rs`.
- Added HackTheCart Phase 11 import-preview proof code in `hackthecart/api/src/phase11_tallow_import.rs`.
- Wired the module in `hackthecart/api/src/lib.rs`.
- Added HackTheCart import contract tests in `hackthecart/api/tests/phase11_tallow_import_contract.rs`.
- Added local operator documentation at `docs/operations/phase11-proving-grounds.md`.
- Generated hash-checked proof artifacts under `artifacts/phase11/controlled-local-proof/phase11-controlled-local-proof-001/`.
- Fixed already-exposed Tallow Search gate regressions needed for the required full package gate:
  - `tallow-search/api/src/engine.rs` now avoids presenting SmartExtractor fallback as an LLM extraction payload.
  - `tallow-search/api/tests/execute_level_network.rs` now runs blocking `RobotsCache` calls off the Tokio test runtime thread.
  - `tallow-search/api/tests/quality_gate_regressions.rs` now matches the current Zacks missing-rank default of `35`.
  - `tallow-search/api/tests/retry_intelligence_tier_regression.rs` now matches the current request/retry effective proxy-tier learning variables.

## Proof artifacts

Primary artifact bundle:

- `artifacts/phase11/controlled-local-proof/phase11-controlled-local-proof-001/artifact_manifest.json`
- `artifacts/phase11/controlled-local-proof/phase11-controlled-local-proof-001/hash-checks.json`
- `artifacts/phase11/controlled-local-proof/phase11-controlled-local-proof-001/README.txt`
- `artifacts/phase11/controlled-local-proof/phase11-controlled-local-proof-001/tallow-search/route_mix_report.json`
- `artifacts/phase11/controlled-local-proof/phase11-controlled-local-proof-001/tallow-search/local_targets.json`
- `artifacts/phase11/controlled-local-proof/phase11-controlled-local-proof-001/tallow-search/command-log.txt`
- `artifacts/phase11/controlled-local-proof/phase11-controlled-local-proof-001/hackthecart/tallow_import_preview.json`
- `artifacts/phase11/controlled-local-proof/phase11-controlled-local-proof-001/hackthecart/import_contract_fixture.json`
- `artifacts/phase11/controlled-local-proof/phase11-controlled-local-proof-001/hackthecart/command-log.txt`

Key verified fields:

- Tallow Search route proof:
  - `network_io=none`
  - `target_scope=fixture-only`
  - `transport_distribution.T4=0`
  - `browser_budget_used_count=0`
  - route artifact SHA-256: `8ed1cb7bb599d2568e2cfaa2933a110f7bf4d0e3c9d9ec2fe42f0214be9f8f59`
- HackTheCart import preview:
  - `side_effects.database_writes=false`
  - `side_effects.search_index_writes=false`
  - `side_effects.remote_calls=false`
  - accepted products: `1`
  - quarantined rows: `1`

## Validation commands

All commands were run on Linux/CachyOS.

1. Phase 1 regression smoke:

```bash
python3 scripts/phase1_smoke_ladder.py --skip-build --skip-targeted-tests
```

Result: exit `0`; summary `pass=14 warn=0 fail=0`; report `artifacts/phase1/phase1_smoke_ladder_report.json`.

2. Tallow Search package gate:

```bash
cd /mnt/Personal/Nixe/tallow-search
cargo test -p tallow-search-api
```

Result: exit `0`; main unit-test binary `134 passed`; Phase 11 route-mix integration test `4 passed`; live endpoint tests that require `TALLOW_API_BASE_URL` stayed ignored.

3. HackTheCart package gate:

```bash
cd /mnt/Personal/Nixe/hackthecart
cargo test -p hackthecart-api
```

Result: exit `0`; library unit tests `15 passed`; Phase 11 import contract test `3 passed`; route/doc tests passed or were intentionally ignored as doc-test examples.

4. Artifact integrity check:

```bash
python3 <manifest/hash/controlled-field check over artifacts/phase11/controlled-local-proof/phase11-controlled-local-proof-001/artifact_manifest.json>
```

Result: exit `0`; `phase11 artifact integrity passed files=8 route_hash=8ed1cb7bb599d2568e2cfaa2933a110f7bf4d0e3c9d9ec2fe42f0214be9f8f59`.

5. Final independent QA:

```text
docs/mega/phase11-proving-grounds-10agent/final-independent-qa-report.md
```

Result: PASS. QA independently reran/verified the smoke ladder, Tallow Search gate, HackTheCart gate, artifact hashes, local-only fields, report-only agent outputs, allowed-scope delta, and non-claims.

## Accepted boundary

Phase 11 closes BLK-017 and BLK-018 for controlled local proving-ground proof only:

- Tallow Search has a fixture-only route-mix artifact proof with no live network and no browser-budget use.
- HackTheCart has a fixture-only artifact-to-product import preview with strict validation, quarantine behavior, provenance hash linking, and no writes/remote calls.

Still unclaimed / human-gated:

- live external scraping or crawling;
- production database writes;
- production search-index writes;
- real credentials/vault/secrets;
- all-sites or full-catalog rollout;
- production Tallow Search execution readiness;
- production HackTheCart import readiness;
- legal/compliance approval choices;
- deploy, publish, release tagging, package upload, or remote service modification;
- paid/large benchmark execution;
- Windows support.

## Next pending phase

The next pending non-deferred phase is `docs-truth-continuous` — Docs truth reconciliation and aspirational-claim cleanup.
