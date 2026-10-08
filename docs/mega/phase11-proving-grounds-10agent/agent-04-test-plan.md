# Agent 04 — Phase 11 TDD test plan and regression design

Phase: `phase11-proving-grounds`  
Role: report-only TDD test plan and regression design  
Workspace: `/mnt/Personal/Nixe`  
Assigned output: `docs/mega/phase11-proving-grounds-10agent/agent-04-test-plan.md`  
Write scope used: this file only

## Scope guard

- I did not run live external scraping/crawling, paid APIs, deploys, destructive DB/data writes, Windows commands, or all-sites rollout.
- I did not add the proposed tests; this is a RED-first design report only.
- I inspected existing local tests, cargo manifests, product config, product document shape, and artifact manifest schema.
- Existing dirty worktree state was not reverted or modified outside this assigned report.

## Executive summary

Phase 11 should start with **three small local/offline RED probes** before any implementation or artifact production:

1. **Tallow Search tiny route-mix artifact proof**  
   Proposed test: `tiny_controlled_route_mix_artifact_has_strict_downstream_contract` in `tallow-search/api/tests/phase11_route_mix_artifact_contract.rs`.

2. **HackTheCart artifact-to-product import contract fixture**  
   Proposed test: `tiny_tallow_artifact_fixture_imports_to_product_preview_without_db_writes` in `hackthecart/api/tests/phase11_tallow_import_contract.rs`.

3. **Artifact manifest / non-claim integrity**  
   Proposed test: `phase11_manifest_and_non_claims_are_hash_clean_enum_clean_and_non_claiming` in `tallow-search/api/tests/phase11_manifest_integrity.rs`.

All three should be **RED initially** because targeted searches found no existing `phase11`, `route_mix`, `tallow_import`, or `import_contract` module in the inspected local contract/test surfaces. They should become GREEN only after minimal pure helpers exist. None should start a server, call live URLs, open production DBs, use secrets, or write repo artifact outputs beyond temp directories.

## Existing test and manifest findings

### Tallow Search

- Rust integration tests already live under `tallow-search/api/tests/*.rs`.
- Existing artifact behavior tests include local temp-dir persistence checks in `execute_artifact_behavior.rs`.
- Existing route/fallback tests model route ladders locally in `route_fallback_escalation.rs` using `RouteTransportClass::{T1ApiHttp,T2StaticHttp,T3RenderedHttp,T4Browser}`.
- No inspected test currently proves a Phase 11 route-mix handoff artifact with a pinned downstream schema and non-claim fields.

### HackTheCart

- Rust integration tests already live under `hackthecart/api/tests/*.rs` and typically use `hackthecart_api::test_app()` plus Axum `oneshot` for route tests.
- For Phase 11, prefer a narrower pure mapper/validator test over route/app state: it should not need Postgres, Redis, Meilisearch, Typesense, or HTTP.
- `hackthecart/config/default_product_store_config.toml` defines required product/store fields and price policies.
- `hackthecart/indexer/src/document.rs::ProductDocument` is a concrete product-preview shape to mirror without necessarily adding a crate dependency.
- No inspected local module/test currently exposes a Tallow-artifact import contract report.

### Artifact manifest / non-claim integrity

- The existing manifest schema is `schemas/tallow/artifact-manifest.schema.json` with required root keys `schema_version`, `artifact_id`, `launch_id`, `run_id`, `generated_at_utc`, `files`, `redaction`, `retention`, and `replay`.
- Valid `files[].artifact_class` enum values are exactly: `manifest`, `raw_response`, `normalized_rows`, `metrics`, `logs`, `screenshot`, `har`, `quarantine`, `other`.
- Existing schemas for extraction rows and compliance reports already include `non_claims`; this should be preserved in Phase 11 proof artifacts.
- `artifacts/phase11` currently exists but has zero files in the inspected workspace state.

## RED probe 1 — Tallow Search tiny route-mix artifact proof

### Proposed file

`/mnt/Personal/Nixe/tallow-search/api/tests/phase11_route_mix_artifact_contract.rs`

### Proposed test function

`tiny_controlled_route_mix_artifact_has_strict_downstream_contract`

### Purpose

Prove that Tallow Search can produce a tiny, deterministic, downstream-safe route-mix artifact from local fixture data only. This addresses BLK-017 at the smallest contract level and must not be treated as live scraping, product data quality, or all-sites rollout evidence.

### Fixture

Use three inline rows; URL strings are never fetched:

```text
phase11-fixture-api    https://api.example.test/products.json   T1ApiHttp       success 200
phase11-fixture-static https://static.example.test/product.html  T2StaticHttp    success 200
phase11-fixture-render https://render.example.test/product       T3RenderedHttp  fallback_used=true after T2=403
```

Each route row should include:

- `target_id`
- `url`
- `domain`
- `target_fields`
- `selected_transport`
- `fallback_chain`
- `fallback_used`
- `attempts`
- `terminal_status_code`
- `evidence_hash` or `artifact_ref`
- `redaction_status`
- `extracted` product-like fixture fields only if needed by the handoff test

### Proposed pure API under test

Implementation agents can choose the exact module, but the RED test should assume a small pure helper such as:

```rust
use tallow_search_api::phase11_route_mix::{
    write_route_mix_artifact,
    Phase11RouteFixture,
};
```

Suggested signature:

```rust
fn write_route_mix_artifact(
    output_dir: &std::path::Path,
    rows: &[Phase11RouteFixture],
) -> anyhow::Result<Phase11RouteMixArtifact>;
```

### Expected assertion names / labels

Use explicit assertion messages so failures identify the contract gap:

- `assert_phase11_route_mix_schema_version_pinned`
- `assert_phase11_route_mix_scope_is_controlled_offline`
- `assert_phase11_route_mix_no_live_requests`
- `assert_phase11_route_mix_no_all_sites_rollout`
- `assert_phase11_route_mix_routes_len_is_three`
- `assert_phase11_route_mix_has_multiple_transport_classes`
- `assert_phase11_route_mix_fallback_row_records_escalation`
- `assert_phase11_route_mix_transport_counts_match_rows`
- `assert_phase11_route_mix_contains_stable_evidence_hashes`
- `assert_phase11_route_mix_contains_no_secret_like_keys`

### Required assertions

The test should require:

- `schema_version == "tallow.phase11.route_mix_artifact.v1"`
- `phase == "phase11-proving-grounds"`
- `producer == "tallow-search-api"`
- `network_scope == "offline-fixture"` or `"local_fixture_only"`
- `controlled_scope.tiny_job == true`
- `controlled_scope.no_live_external_scraping == true`
- `controlled_scope.no_all_sites_rollout == true`
- `controlled_scope.no_credentials == true`
- `controlled_scope.no_db_writes == true`
- `routes.len() == 3`
- at least two distinct `selected_transport` values
- the rendered row has `fallback_used == true`
- `summary.targets_total == 3`
- `summary.live_requests_total == 0`
- `summary.transport_counts` exactly matches route rows
- no key names or string values containing secret-like material such as `authorization`, `cookie`, `api_key`, `password`, `secret`, `token`, or `set-cookie`

### Initial RED expectation

Expected initial failure:

- compile RED such as `E0432 unresolved import tallow_search_api::phase11_route_mix`; or
- assertion RED because no helper returns `schema_version == "tallow.phase11.route_mix_artifact.v1"`.

Do not call `/api/v1/execute`, start the Tallow Search API, or fetch `example.test`.

### GREEN implementation shape

- Add the smallest pure helper in `tallow-search/api/src/` or a submodule exported by `tallow-search-api`.
- Reuse route-model naming where practical (`T1ApiHttp`, `T2StaticHttp`, `T3RenderedHttp`, `T4Browser`).
- Write only to a temp dir in the test.
- Prefer deterministic JSON with stable ordering for summaries.
- Keep non-claims explicit and machine-readable.

## RED probe 2 — HackTheCart artifact-to-product import contract fixture

### Proposed file

`/mnt/Personal/Nixe/hackthecart/api/tests/phase11_tallow_import_contract.rs`

### Proposed test function

`tiny_tallow_artifact_fixture_imports_to_product_preview_without_db_writes`

### Purpose

Prove that HackTheCart can consume a tiny Phase 11 Tallow route artifact into a strict import report/product preview without DB writes or invented product facts. This addresses BLK-018 only at the mapping-contract layer.

### Fixture

Inline JSON fixture shaped like the Tallow route-mix artifact, with exactly one product-bearing route:

```json
{
  "schema_version": "tallow.phase11.route_mix_artifact.v1",
  "phase": "phase11-proving-grounds",
  "network_scope": "offline-fixture",
  "controlled_scope": {
    "tiny_job": true,
    "no_live_external_scraping": true,
    "no_all_sites_rollout": true,
    "no_credentials": true,
    "no_db_writes": true
  },
  "routes": [
    {
      "target_id": "phase11-product-fixture-1",
      "url": "https://store.example.test/products/oat-milk",
      "selected_transport": "T2StaticHttp",
      "terminal_status_code": 200,
      "extracted": {
        "name": "Fixture Oat Milk 64 fl oz",
        "brand": "Fixture Farms",
        "category_path": "dairy/plant-based milk",
        "image_url": "https://images.example.test/oat-milk.png",
        "upc": "000000000001",
        "price_cents": 499,
        "store_id": "fixture-store",
        "store_name": "Fixture Store",
        "on_sale": false,
        "last_seen_unix": 1800000000
      }
    }
  ]
}
```

### Proposed pure API under test

Implementation agents can choose the exact module, but the RED test should assume a pure mapper such as:

```rust
use hackthecart_api::phase11_tallow_import::validate_import_fixture;
```

Suggested signature:

```rust
fn validate_import_fixture(artifact: &serde_json::Value) -> anyhow::Result<ImportContractReport>;
```

### Expected assertion names / labels

- `assert_hackthecart_import_report_schema_version_pinned`
- `assert_hackthecart_import_source_schema_version_pinned`
- `assert_hackthecart_import_mode_is_offline_fixture`
- `assert_hackthecart_import_performs_zero_db_writes`
- `assert_hackthecart_import_preview_contains_one_product`
- `assert_hackthecart_import_required_product_fields_present`
- `assert_hackthecart_import_required_store_fields_present`
- `assert_hackthecart_import_rollups_are_deterministic`
- `assert_hackthecart_import_does_not_invent_dietary_nutrition_allergen_claims`
- `assert_hackthecart_import_non_claims_are_explicit`

### Required assertions

The report should contain:

- `schema_version == "hackthecart.tallow_import_contract_report.v1"`
- `source_schema_version == "tallow.phase11.route_mix_artifact.v1"`
- `mode == "offline-fixture"` or `"dry_run_fixture"`
- `passed == true`
- `db_writes_performed == 0`
- `index_writes_performed == 0`
- `products_preview.len() == 1`
- `rejects.len() == 0`

The product preview must include the required fields from `default_product_store_config.toml`:

- `equivalence_group_id`
- `name`
- `category_path`
- `min_price_cents`
- `max_price_cents`
- `snap_eligible`
- `freshness_tier`
- `trending_delta_7d`
- `popularity_score`
- `last_updated_unix`
- `store_breakdown`
- `has_image`
- `data_quality_score`

The store preview must include:

- `store_id`
- `store_name`
- `price_cents`
- `on_sale`
- `last_seen_unix`

Rollups and non-claims:

- `min_price_cents == 499`
- `max_price_cents == 499`
- `has_image == true`
- `data_quality_score > 0`
- `non_claims.no_db_writes == true`
- `non_claims.no_live_external_scraping == true`
- `non_claims.no_all_sites_rollout == true`
- `non_claims.not_product_qa_signoff == true`
- `non_claims.not_meilisearch_indexed == true`
- no dietary tags, nutrition facts, allergens, SNAP proof, or cross-store equivalence proof are invented from absent fixture input

### Initial RED expectation

Expected initial failure:

- compile RED such as `E0432 unresolved import hackthecart_api::phase11_tallow_import`; or
- assertion RED because no report with `schema_version == "hackthecart.tallow_import_contract_report.v1"` exists.

### GREEN implementation shape

- Add a minimal pure validator/mapper in `hackthecart/api/src/` and export it from the API library.
- Deserialize strict source structs and reject missing required source fields.
- Build an in-memory product preview shaped like `ProductDocument` and `StoreEntry`.
- Use deterministic defaults from `default_product_store_config.toml`; any defaulted field must be recorded in the report.
- Return structured rejects; never write to Postgres, Redis, Meilisearch, Typesense, or production files.

## RED probe 3 — artifact manifest / non-claim integrity

### Proposed file

`/mnt/Personal/Nixe/tallow-search/api/tests/phase11_manifest_integrity.rs`

This can live in Tallow Search because the manifest is a Tallow artifact contract, but the fixture should include both Tallow Search and HackTheCart output paths under a temp `artifacts/phase11/...`-like directory.

### Proposed test function

`phase11_manifest_and_non_claims_are_hash_clean_enum_clean_and_non_claiming`

### Purpose

Prove that the Phase 11 bundle manifest is machine-checkable and cannot accidentally claim live scraping, production DB writes, secrets use, product QA signoff, or all-sites rollout.

### Proposed pure API under test

Implementation agents can choose exact names, but the RED test should assume a helper such as:

```rust
use tallow_search_api::phase11_manifest_integrity::{
    validate_phase11_manifest_bundle,
    Phase11ManifestValidationInput,
};
```

Suggested signature:

```rust
fn validate_phase11_manifest_bundle(
    input: Phase11ManifestValidationInput,
) -> anyhow::Result<ManifestIntegrityReport>;
```

### Fixture

Write a temp bundle with small local JSON/JSONL files:

```text
scope_guard.json
phase11_contract_index.json
tallow-search/route_mix_artifact.json
hackthecart/import_contract_report.json
observability/non_claims.json
artifact_manifest.json
manifest_hash_verification.json
```

All files should be tiny fixtures. The manifest should reference only repo-relative or bundle-relative paths and should not include live URLs beyond `example.test` strings inside fixture payloads.

### Expected assertion names / labels

- `assert_phase11_manifest_schema_version_is_v1`
- `assert_phase11_manifest_required_keys_present`
- `assert_phase11_manifest_file_classes_are_enum_clean`
- `assert_phase11_manifest_paths_are_relative_and_under_bundle`
- `assert_phase11_manifest_files_exist_with_matching_size_and_sha256`
- `assert_phase11_manifest_does_not_hash_itself`
- `assert_phase11_manifest_hash_verification_hashes_final_manifest`
- `assert_phase11_non_claims_block_live_scrape_db_writes_secrets_and_rollout`
- `assert_phase11_non_claims_block_product_qa_and_indexing_claims`
- `assert_phase11_manifest_redaction_and_replay_are_conservative`

### Required assertions

The integrity report should require:

- `artifact_manifest.schema_version == "tallow.artifact_manifest.v1"`
- every root required key from `schemas/tallow/artifact-manifest.schema.json` is present
- every `files[].artifact_class` is one of `manifest`, `raw_response`, `normalized_rows`, `metrics`, `logs`, `screenshot`, `har`, `quarantine`, `other`
- every declared file exists
- every declared `size_bytes` and `sha256` matches actual content
- no absolute paths in `files[].path`
- no manifest self-hash in `artifact_manifest.json`
- separate `manifest_hash_verification.json` includes the final manifest hash
- `redaction.status` is not `unknown`
- `replay.safe_to_replay == false`
- `replay.requires_approval == true`
- bundle-level non-claims include:
  - `no_live_external_scraping == true`
  - `no_real_secrets == true` or `no_credentials == true`
  - `no_destructive_db_writes == true` or `no_db_writes == true`
  - `no_all_sites_rollout == true`
  - `not_product_qa_signoff == true`
  - `not_production_ready == true`
  - `not_meilisearch_indexed == true`

### Initial RED expectation

Expected initial failure:

- compile RED such as `E0432 unresolved import tallow_search_api::phase11_manifest_integrity`; or
- assertion RED because no existing manifest verifier enforces all Phase 11 non-claim and enum/hash rules.

### GREEN implementation shape

- Build a pure validator that reads only temp fixture files.
- Reuse `schemas/tallow/artifact-manifest.schema.json` enum and required-key rules rather than duplicating a divergent contract.
- Keep `manifest_hash_verification.json` separate to avoid circular manifest hashing.
- The validator should return all violations, not fail fast, so report output is useful for regression triage.

## RED and GREEN commands

Run from subworkspace roots, not the top-level repo workspace.

### RED commands after adding tests only

```bash
cd /mnt/Personal/Nixe/tallow-search
cargo test -p tallow-search-api tiny_controlled_route_mix_artifact_has_strict_downstream_contract -- --nocapture
cargo test -p tallow-search-api phase11_manifest_and_non_claims_are_hash_clean_enum_clean_and_non_claiming -- --nocapture

cd /mnt/Personal/Nixe/hackthecart
cargo test -p hackthecart-api tiny_tallow_artifact_fixture_imports_to_product_preview_without_db_writes -- --nocapture
```

Expected RED: compile/import failures for the proposed pure modules, or targeted assertion failures if partial stubs exist but do not meet the contract.

### GREEN commands after minimal implementation

```bash
cd /mnt/Personal/Nixe/tallow-search
cargo test -p tallow-search-api tiny_controlled_route_mix_artifact_has_strict_downstream_contract -- --nocapture
cargo test -p tallow-search-api phase11_manifest_and_non_claims_are_hash_clean_enum_clean_and_non_claiming -- --nocapture

cd /mnt/Personal/Nixe/hackthecart
cargo test -p hackthecart-api tiny_tallow_artifact_fixture_imports_to_product_preview_without_db_writes -- --nocapture
```

Expected GREEN: all three targeted tests pass locally without network, credentials, DB writes, external services, repo artifact writes, or all-sites rollout.

### Narrow package regression gates after targeted GREEN

```bash
cd /mnt/Personal/Nixe/tallow-search
cargo test -p tallow-search-api

cd /mnt/Personal/Nixe/hackthecart
cargo test -p hackthecart-api
```

If package-level tests are too broad or blocked, record the exact blocker and keep the three Phase 11 targeted tests as the minimum TDD acceptance for BLK-017/BLK-018 implementation.

## Regression design by blocker

### BLK-017 — Tallow Search tiny controlled route-mix artifact proof

Regression must fail unless the artifact proves:

- tiny controlled scope;
- local/offline fixture mode;
- zero live requests;
- no credentials/secrets;
- no DB writes;
- no all-sites rollout;
- schema version pinned;
- at least two transport classes in the fixture;
- fallback evidence recorded for one row;
- deterministic transport summary;
- no secret-like keys/values.

Expansion gate: do not add live route execution, broad target lists, or all-sites routing until this contract passes and separate human gates approve expansion.

### BLK-018 — HackTheCart artifact-to-product import contract

Regression must fail unless the import report proves:

- source artifact schema pinned;
- offline/dry-run mode;
- zero DB writes;
- zero index writes;
- product/store required fields present or structured rejects emitted;
- price rollups deterministic and sane;
- no invented nutrition, dietary, allergen, SNAP, or cross-store equivalence claims;
- explicit non-claims for product QA and indexing.

Expansion gate: do not use the fixture as real product quality proof, production import proof, or indexed search proof.

### Cross-cutting manifest/non-claim integrity

Regression must fail unless every Phase 11 bundle is:

- enum-clean against `tallow.artifact_manifest.v1`;
- hash-clean and size-clean;
- path-scoped to local bundle paths;
- redaction/replay conservative;
- backed by separate manifest-hash verification;
- explicit about non-claims and forbidden actions.

## Exact discovery commands and outputs

### Command 1 — existing tests, manifest schema, and key config inventory

```bash
python3 - <<'PY'
from pathlib import Path
import re, json
root=Path('/mnt/Personal/Nixe')
print('cwd', Path.cwd())
checks=[
 'tallow-search/api/tests',
 'tallow-search/scripts/tests',
 'hackthecart/api/tests',
 'hackthecart/import/tallow/tests',
 'hackthecart/schema/postgres/tests',
 'artifacts/phase11',
 'schemas/tallow/artifact-manifest.schema.json',
 'hackthecart/config/default_product_store_config.toml',
 'hackthecart/indexer/src/document.rs',
]
for rel in checks:
    p=root/rel
    if p.is_dir():
        files=sorted(x.relative_to(root).as_posix() for x in p.rglob('*') if x.is_file() and '__pycache__' not in x.as_posix())
        print(f'{rel}: dir exists files={len(files)}')
        for f in files[:30]: print('  '+f)
    else:
        print(f'{rel}: file exists={p.exists()} lines={(len(p.read_text(errors="ignore").splitlines()) if p.exists() else 0)}')

print('\nRust test function names:')
for rel in ['tallow-search/api/tests','hackthecart/api/tests']:
    for f in sorted((root/rel).glob('*.rs')):
        text=f.read_text(errors='ignore')
        names=re.findall(r'(?m)^\s*(?:async\s+)?fn\s+(test_[A-Za-z0-9_]+|[A-Za-z0-9_]+)\s*\(', text)
        testnames=[]
        lines=text.splitlines()
        for i,l in enumerate(lines):
            if '#[test]' in l or '#[tokio::test]' in l:
                window='\n'.join(lines[i:i+4])
                m=re.search(r'fn\s+([A-Za-z0-9_]+)\s*\(', window)
                if m: testnames.append(m.group(1))
        print(f'{f.relative_to(root)}: {", ".join(testnames) if testnames else "(none found)"}')

schema=json.loads((root/'schemas/tallow/artifact-manifest.schema.json').read_text())
print('\nartifact_manifest required:', ','.join(schema['required']))
print('artifact_class enum:', ','.join(schema['$defs']['file']['properties']['artifact_class']['enum']))
PY
```

Output:

```text
cwd /mnt/Personal/Nixe
tallow-search/api/tests: dir exists files=17
  tallow-search/api/tests/common/mod.rs
  tallow-search/api/tests/domain_normalization_zacks.rs
  tallow-search/api/tests/engine_modes.rs
  tallow-search/api/tests/execute_artifact_behavior.rs
  tallow-search/api/tests/execute_concurrency.rs
  tallow-search/api/tests/execute_level_network.rs
  tallow-search/api/tests/extractor_top_domains_regression.rs
  tallow-search/api/tests/finance_contracts.rs
  tallow-search/api/tests/level_contract_wiring.rs
  tallow-search/api/tests/migrations_schema_contract.rs
  tallow-search/api/tests/policy_registry_load.rs
  tallow-search/api/tests/policy_router_contracts.rs
  tallow-search/api/tests/presets_levels_endpoints.rs
  tallow-search/api/tests/quality_gate_regressions.rs
  tallow-search/api/tests/retry_intelligence_tier_regression.rs
  tallow-search/api/tests/route_fallback_escalation.rs
  tallow-search/api/tests/runtime_wiring_smoke.rs
tallow-search/scripts/tests: dir exists files=5
  tallow-search/scripts/tests/fixtures/idea_full_metrics.html
  tallow-search/scripts/tests/fixtures/idea_json_metadata.html
  tallow-search/scripts/tests/fixtures/links_edge_cases.html
  tallow-search/scripts/tests/test_ideabrowser_parser.py
  tallow-search/scripts/tests/test_ideabrowser_quality_gate.py
hackthecart/api/tests: dir exists files=12
  hackthecart/api/tests/route_auth_passwordless_surface.rs
  hackthecart/api/tests/route_auth_signup_terms.rs
  hackthecart/api/tests/route_billing_portal.rs
  hackthecart/api/tests/route_billing_webhook.rs
  hackthecart/api/tests/route_equivalents.rs
  hackthecart/api/tests/route_gdpr.rs
  hackthecart/api/tests/route_honesty_audit.rs
  hackthecart/api/tests/route_prime.rs
  hackthecart/api/tests/route_recipe_to_basket.rs
  hackthecart/api/tests/route_search.rs
  hackthecart/api/tests/route_typeahead.rs
  hackthecart/api/tests/routes.rs
hackthecart/import/tallow/tests: dir exists files=9
  hackthecart/import/tallow/tests/canonical_matcher_test.tl
  hackthecart/import/tallow/tests/catalog_discovery_test.tl
  hackthecart/import/tallow/tests/common_crawl_test.tl
  hackthecart/import/tallow/tests/equivalence_clusterer_test.tl
  hackthecart/import/tallow/tests/ocr_nutrition_test.tl
  hackthecart/import/tallow/tests/off_importer_test.tl
  hackthecart/import/tallow/tests/tex_mex_test.tl
  hackthecart/import/tallow/tests/usda_fdc_test.tl
  hackthecart/import/tallow/tests/wikidata_test.tl
hackthecart/schema/postgres/tests: dir exists files=3
  hackthecart/schema/postgres/tests/20_equivalence_groups_test.sql
  hackthecart/schema/postgres/tests/21_synonyms_test.sql
  hackthecart/schema/postgres/tests/23_price_observation_tiers_test.sql
artifacts/phase11: dir exists files=0
schemas/tallow/artifact-manifest.schema.json: file exists=True lines=225
hackthecart/config/default_product_store_config.toml: file exists=True lines=181
hackthecart/indexer/src/document.rs: file exists=True lines=79

Rust test function names:
tallow-search/api/tests/domain_normalization_zacks.rs: zacks_and_www_zacks_have_equivalent_preset_resolution
tallow-search/api/tests/engine_modes.rs: level_config_maps_extraction_mode_and_encryption_layers, llm_extract_falls_back_to_predefined_schema_when_available, llm_extract_falls_back_to_smart_extract_when_no_predefined_schema_exists
tallow-search/api/tests/execute_artifact_behavior.rs: har_capture_behavior_matches_level_matrix, full_html_archive_behavior_matches_level_matrix
tallow-search/api/tests/execute_concurrency.rs: max_concurrency_clamps_to_safe_bounds, stream_based_parallelism_honors_the_limit, strict_rate_limit_is_scope_isolated_and_windowed
tallow-search/api/tests/execute_level_network.rs: canonical_level_resolution_matches_helper_logic, robots_preflight_parses_and_caches_allow_rules, robots_preflight_empty_file_allows_everything, http2_header_injection_helpers_match_browser_profiles
tallow-search/api/tests/extractor_top_domains_regression.rs: known_api_catalog_covers_top_domain_contracts, known_api_probe_messages_keep_blocked_and_regression_guidance, response_parsers_for_top_domains_remain_wired, zacks_extractor_dispatch_and_shapes_remain_stable
tallow-search/api/tests/finance_contracts.rs: screener_response_envelope_fields_remain_compatible, screener_query_aliases_map_with_canonical_precedence, screener_filter_sql_keeps_shape_drift_fallback_keys, signals_payload_and_ticker_fields_remain_compatible, finance_alerts_signal_aliases_and_envelopes_remain_compatible, finance_alert_type_aliases_remain_backward_compatible
tallow-search/api/tests/level_contract_wiring.rs: level_contract_engine_mode_and_proxy_tier_matrix, level_contract_max_concurrency_caps_and_ordering, level_contract_rate_limits_and_ordering, level_contract_cookie_farm_progression_and_tls_presence, level_contract_proxy_rotation_and_presence, level_contract_artifact_toggle_matrix, level_contract_no_placeholder_text_fields, level_contract_list_levels_metadata_is_canonical_and_non_placeholder
tallow-search/api/tests/migrations_schema_contract.rs: ratings_snapshot_migration_creates_expected_tables_and_extension, ratings_snapshot_migration_enforces_production_critical_constraints, finance_migrations_define_finance_alerts_with_compatibility_fragments, finance_migrations_cover_key_finance_table_and_index_fragments
tallow-search/api/tests/policy_registry_load.rs: loads_registry_rows_into_domain_keyed_map
tallow-search/api/tests/policy_router_contracts.rs: execute_routes_keep_start_stop_contract_and_authed_wiring, start_job_policy_gate_config_aliases_remain_supported, start_job_policy_gate_block_and_audit_paths_remain_distinct, policy_gate_mode_aliases_map_to_expected_behavior
tallow-search/api/tests/presets_levels_endpoints.rs: presets_endpoint_returns_expected_shape, levels_endpoint_returns_canonical_five_levels
tallow-search/api/tests/quality_gate_regressions.rs: zacks_quality_gate_thresholds_and_fail_exit_remain_enforced, all_sites_quality_gate_thresholds_and_fail_exit_remain_enforced
tallow-search/api/tests/retry_intelligence_tier_regression.rs: execute_record_success_tier_arg_tracks_proxy_tier_not_level_id
tallow-search/api/tests/route_fallback_escalation.rs: route_model_builds_ordered_fallback_chain_from_t1_to_t4, route_ladder_escalates_to_higher_transport_when_lower_tiers_fail, route_ladder_stops_escalating_once_mid_tier_succeeds, execute_route_fetch_logic_contains_failure_escalation_guards
tallow-search/api/tests/runtime_wiring_smoke.rs: robots_policy_parsing_defaults_to_permissive, robots_strict_vs_permissive_defaults_when_unfetched, robots_parser_is_fail_open_without_disallow_rules, tls_header_helpers_apply_valid_headers_and_skip_invalid_ones, dual_mode_returns_none_outside_dual_mode, dual_mode_returns_none_when_both_dual_paths_fail, dual_mode_success_response_includes_inferred_headers, dual_mode_fallback_preserves_response_shape_and_source_metadata, dual_mode_applies_non_empty_headers_and_valid_cookies_before_fetch
hackthecart/api/tests/route_auth_passwordless_surface.rs: password_auth_routes_are_not_registered, passwordless_auth_routes_exist
hackthecart/api/tests/route_auth_signup_terms.rs: magic_link_request_rejects_without_terms, magic_link_request_accepts_with_terms, passkey_register_start_rejects_without_terms, passkey_register_start_accepts_with_terms
hackthecart/api/tests/route_billing_portal.rs: billing_portal_flow_returns_portal_url
hackthecart/api/tests/route_billing_webhook.rs: subscription_deleted_webhook_is_accepted_with_valid_signature, webhook_rejects_stale_timestamp
hackthecart/api/tests/route_equivalents.rs: test_equivalents_returns_404_unknown
hackthecart/api/tests/route_gdpr.rs: gdpr_export_requires_auth, gdpr_export_ok, gdpr_delete_ok, gdpr_rectify_allowed_ok, gdpr_rectify_disallowed_rejected, gdpr_consent_allows_anonymous, gdpr_consent_honors_gpc_signal
hackthecart/api/tests/route_honesty_audit.rs: test_honesty_audit_has_hash_and_records
hackthecart/api/tests/route_prime.rs: test_prime_returns_200_or_202
hackthecart/api/tests/route_recipe_to_basket.rs: test_recipe_to_basket_400_on_bad_url, test_recipe_to_basket_accepts_http_url
hackthecart/api/tests/route_search.rs: test_search_returns_200_with_query, test_search_400_on_missing_q
hackthecart/api/tests/route_typeahead.rs: test_typeahead_returns_cards, test_typeahead_rejects_empty_query
hackthecart/api/tests/routes.rs: health_ok, ready_ok, get_product_found, get_product_not_found, search_requires_q, search_ok, current_prices_ok, history_ok, history_bad_days, basket_optimize_ok, basket_empty_rejected, stores_near_ok, watchlists_list_requires_auth, watchlists_create_requires_auth, watchlists_delete_requires_auth, watchlists_delete_rejects_invalid_id_format, watchlists_delete_missing_item_returns_404_when_authenticated, watchlists_crud_roundtrip_when_authenticated

artifact_manifest required: schema_version,artifact_id,launch_id,run_id,generated_at_utc,files,redaction,retention,replay
artifact_class enum: manifest,raw_response,normalized_rows,metrics,logs,screenshot,har,quarantine,other
```

### Command 2 — targeted search for Phase 11/import contract modules in inspected surfaces

```bash
python3 - <<'PY'
from pathlib import Path
root=Path('/mnt/Personal/Nixe')
files=[]
for base in [root/'tallow-search/api', root/'tallow-search/scripts', root/'hackthecart/api', root/'hackthecart/config', root/'hackthecart/indexer', root/'hackthecart/import/tallow', root/'schemas/tallow']:
    if base.exists():
        for p in base.rglob('*'):
            if p.is_file() and p.suffix.lower() in {'.rs','.py','.json','.toml','.md','.mjs','.js','.yaml','.yml','.sql','.tl','.ps1'} and '__pycache__' not in p.as_posix():
                files.append(p)
terms=['phase11','route_mix','tallow_import','import_contract','manifest_hash_verification','non_claims']
for term in terms:
    hits=[]
    for p in files:
        try:
            txt=p.read_text(errors='ignore')
        except Exception:
            continue
        if term in txt:
            hits.append(p.relative_to(root).as_posix())
    print(f'{term}: hits={len(hits)}')
    for h in hits[:20]: print('  '+h)
PY
```

Output:

```text
phase11: hits=0
route_mix: hits=0
tallow_import: hits=0
import_contract: hits=0
manifest_hash_verification: hits=0
non_claims: hits=3
  schemas/tallow/compliance-gate-report.schema.json
  schemas/tallow/extraction-row-validation-report.schema.json
  schemas/tallow/extraction-row.schema.json
```

### Other inspected files via read/search tools

- `docs/mega/phase11-proving-grounds-10agent/README.md`
- `docs/mega/phase11-proving-grounds-10agent/agent-02-contract-surface.md`
- `docs/mega/phase11-proving-grounds-10agent/agent-07-artifacts-observability.md`
- `tallow-search/AGENTS.md` surfaced by tool context
- `tallow-search/Cargo.toml`
- `tallow-search/api/Cargo.toml`
- `tallow-search/api/tests/execute_artifact_behavior.rs`
- `tallow-search/api/tests/route_fallback_escalation.rs`
- `hackthecart/AGENTS.md` surfaced by tool context
- `hackthecart/Cargo.toml`
- `hackthecart/api/Cargo.toml`
- `hackthecart/api/tests/route_search.rs`
- `hackthecart/config/default_product_store_config.toml`
- `hackthecart/indexer/src/document.rs`
- `schemas/tallow/artifact-manifest.schema.json`

## Issues encountered

- A broad exploratory terminal scan across large `tallow-search`, `hackthecart`, `schemas`, and `scripts` trees timed out after printing only:

```text
phase11: hits=0
route_mix: hits=0

[Command timed out after 120s]
```

- I replaced it with the narrower targeted search recorded as Command 2 above.
- No implementation tests were added or run, because this assignment is report-only and requires writing only the assigned output path.
