# Phase 5 Agent 03 — Runtime Implementation Audit

## Summary

Scope was limited to local/mock schema-defined extraction-row readiness for `phase5-extraction-rows`; no live/external scraping, production datasets, secrets, deploys, destructive operations, or Windows work were used.

Findings:

- The Rust runtime files inspected are useful local/mock extraction primitives, but they are not yet a schema-defined extraction-row producer.
- `SmartExtractor` is the strongest Rust fixture integration point because `extract_from_html(html)` is synchronous and does not require a live browser `Page`.
- `StructuredDataExtractor` and `SelectorChain` are viable lower-level fixture helpers for local HTML/JSON snippets.
- `SchemaDriftDetector` can classify local/mock field null/empty/valid rates, but it is in-memory only and does not currently emit Phase 5 validation artifacts.
- No Linux-native Python files matching `scripts/validate_*rows*.py` or `scripts/validate_*schema*.py` were present in the inspected repo paths; existing row-validation docs still describe legacy PowerShell fetch-row validators, not schema-defined extracted-row validation.
- For this phase, a Python local fixture producer + validator is safer and smaller than changing Rust runtime code. Rust code changes are not required to prove a local/mock Phase 5 slice if the slice is explicitly limited to fixture inputs and schema-defined row validation.
- Any live/browser extraction semantics should remain fail-closed: local fixture producer should reject browser/live-only selectors or dynamic semantics before I/O; the existing Phase 2 request-plan boundary already documents `extraction_schema_ref` fail-closed behavior until extraction producers are wired.

## Runtime Evidence

### Schema contract evidence

Inspected:

- `schemas/tallow/extraction-schema.schema.json`
- `schemas/tallow/examples/product-listing.extraction.schema.json`

Relevant contract facts:

- Extraction schema requires `schema_version`, `schema_id`, `entity`, `fields`, and `quality`.
- Fields require `name`, `type`, `required`, and `selectors`.
- Selector kinds are schema-level values: `css`, `xpath`, `json_path`, `regex`, `meta`, `ld_json`, `literal`.
- Field-level optional quality/provenance concepts already exist: `coercion`, `null_reasons`, `min_confidence`, `source_evidence`.
- Top-level quality gates include `min_row_confidence`, `quarantine_below_confidence`, and `max_null_required_fields`.
- Quarantine config can define `enabled`, `path_template`, and `include_source_snippet`.

Validation command output:

```text
$ python3 -m json.tool schemas/tallow/extraction-schema.schema.json >/dev/null && python3 -m json.tool schemas/tallow/examples/product-listing.extraction.schema.json >/dev/null && echo extraction-schema-json-valid && echo product-listing-example-json-valid
extraction-schema-json-valid
product-listing-example-json-valid
```

### Runtime code evidence

Inspected Rust runtime files:

- `src/browser/smart_extract.rs`
- `src/browser/structured_data.rs`
- `src/browser/selector_chain.rs`
- `src/browser/schema_drift.rs`

Observed behavior:

- `SmartExtractor` tier order is JSON-LD `0.95`, microdata `0.85`, OpenGraph `0.75`, CSS heuristics `0.55`; all strategies failing returns `ExtractionMethod::Failed` with confidence `0.0`.
- `SmartExtractor::extract_product(_page, html)` currently consumes only `html`; the `Page` parameter is explicitly reserved for future live-DOM strategies.
- `SmartExtractor::extract_from_html(html)` provides a no-browser local fixture path.
- `ExtractedProduct` is hard-coded product shape plus method-level confidence; it is not a schema-defined row envelope and does not derive serialization traits in the inspected code.
- `StructuredDataExtractor` parses JSON-LD, microdata, and common HTML product patterns, but invalid JSON-LD blocks are silently skipped.
- `SelectorChain` supports ordered selectors with stats and `contract_version`; selector backends include CSS, XPath-like matching, regex, JSONPath-like matching, JS variable extraction, and attribute extraction.
- `SelectorChain` is not currently loaded from `schemas/tallow/extraction-schema.schema.json`; schema selector kinds do not map one-to-one without adapter policy (`meta`, `ld_json`, `literal`, wildcard JSONPath/cardinality need explicit handling).
- `SchemaDriftDetector` records field null/empty/valid counts and hourly buckets, then exposes drift alerts, but it has no persistence/report schema integration in the inspected file.

Targeted local Rust tests passed:

```text
$ cargo test --lib browser::smart_extract -- --nocapture && cargo test --lib browser::structured_data -- --nocapture && cargo test --lib browser::selector_chain -- --nocapture && cargo test --lib browser::schema_drift -- --nocapture
smart_extract: running 16 tests ... test result: ok. 16 passed; 0 failed; 0 ignored; 6011 filtered out
structured_data: running 9 tests ... test result: ok. 9 passed; 0 failed; 0 ignored; 6018 filtered out
selector_chain: running 7 tests ... test result: ok. 7 passed; 0 failed; 0 ignored; 6020 filtered out
schema_drift: running 3 tests ... test result: ok. 3 passed; 0 failed; 0 ignored; 6024 filtered out
```

Notes: the command emitted existing compile warnings from unrelated modules; no tested Phase 5 runtime target failed.

### Related tests/scripts evidence

Search results within the assigned inspection scope:

- `tests/**extraction*`: no matching root `tests/` files found.
- `tests/**schema*`: no matching root `tests/` files found.
- `scripts/validate_*rows*.py`: no matching Python files found.
- `scripts/validate_*schema*.py`: no matching Python files found.
- `artifacts/phase5/**`: directory not present.
- `docs/mega/phase5-extraction-rows-10agent/`: directory was not present before this report.

Existing documentation evidence:

- `docs/qa/row-validation.md` documents `scripts/validate_rows_strict.ps1` for legacy fetch/full-run rows with fields such as `wave`, `url`, `status`, `body`, and `error_kind`; it is not a schema-defined extracted-row validator.
- Phase 2 completion docs state request plans containing `extraction_schema_ref` fail closed before network I/O until extraction producers are wired. That boundary remains the correct fail-closed stance for unsupported producer semantics.

## Feasible Integration Points

1. **Safest Phase 5 local/mock path: Python fixture producer + validator**
   - Input: local fixture HTML/JSON plus `schemas/tallow/examples/product-listing.extraction.schema.json` or new local-only fixture schemas.
   - Output: `extracted_rows.jsonl`, `extraction_validation_report.json`, optional quarantine JSONL, and an artifact manifest entry.
   - Benefits:
     - No live browser dependency.
     - No Rust serialization/API changes required.
     - Directly enforces schema-defined row shape, required fields, confidence gates, null reasons, and quarantine behavior.
     - Keeps unsupported selector kinds fail-closed by policy instead of partially interpreting them.

2. **Rust `SmartExtractor::extract_from_html` as optional local fixture oracle**
   - Suitable when local HTML fixtures use schema.org Product JSON-LD, microdata, OpenGraph, or simple CSS heuristics.
   - Current output can inform expected fixture rows, but it is hard-coded product data and method-level confidence only.
   - Best used as a future bridge, not the first required Phase 5 implementation dependency.

3. **Rust `StructuredDataExtractor` for local HTML structured-data fixtures**
   - Good for deterministic JSON-LD/microdata extraction tests.
   - Needs a wrapper to turn values into schema-defined row fields, null reasons, per-field confidence, and evidence.
   - Because invalid JSON-LD is skipped, the Phase 5 validator must fail required fields explicitly rather than treating absent extraction as success.

4. **Rust `SelectorChain` as a future schema selector adapter**
   - Most aligned with schema selectors but still requires an adapter:
     - `css` -> `SelectorType::Css`
     - `xpath` -> `SelectorType::XPath` with documented limited XPath support
     - `regex` -> `SelectorType::TextRegex`
     - `json_path` -> `SelectorType::JsonPath` with limitations around arrays/wildcards
     - `meta` -> likely `AttributeValue` or dedicated meta resolver
     - `ld_json` -> dedicated JSON-LD product/path resolver, not currently first-class
     - `literal` -> should be disabled or explicitly local-only
   - Can produce degradation/selector stats, but not yet schema row artifacts.

5. **Rust `SchemaDriftDetector` for future QA metrics**
   - Useful for field null-rate and drift summaries after rows exist.
   - For Phase 5, Python can compute the same local null/error/confidence counts more simply and persist them in the validation report.

## Required/Not Required Code Changes

### Not required for the first Phase 5 local/mock slice

Rust code changes are not required if Phase 5 is scoped as:

- local fixture inputs only;
- schema-defined extracted-row artifact production in Python;
- schema-defined validator in Python;
- explicit unsupported selector/live/browser semantics fail-closed before any network/browser action;
- no claim that Rust browser runtime is the canonical schema-row producer yet.

This is the safest implementation route because BLK-009 is about schema-defined extraction rows and data-quality gates, not live extraction or browser fallback.

### Required if Rust becomes the Phase 5 producer

Rust changes would be needed if the phase requires Rust runtime to emit canonical Phase 5 artifacts:

- Deserialize/load `tallow.extraction_schema.v1` documents.
- Map schema selector kinds to runtime selector implementations with explicit unsupported-kind errors.
- Add a schema-defined row envelope with `schema_id`, `entity`, `target/source`, normalized `fields`, per-field confidence, null reasons, evidence, row confidence, and quarantine status.
- Add serialization/report output for rows, validation reports, quarantine, and artifact manifests.
- Add fail-closed error types for unsupported live/browser extraction semantics.
- Add tests proving required-field failures, confidence gates, null reasons, selector fallback, quarantine, and zero-I/O failure paths.

### Recommendation

Implement Phase 5 first as a Linux-native Python local fixture producer + validator, then add a Rust bridge later when the row envelope and validation semantics are stable. Use Rust extraction tests as regression evidence, not as the first artifact producer.

## Risks

- **Silent success risk:** without a Phase 5 producer/validator, a schema can exist while no extracted rows are produced. Existing Phase 2 docs already call out this class of risk and use fail-closed request-plan behavior.
- **Schema/runtime mismatch:** schema selector kinds do not map exactly to `SelectorChain` implementations; wildcard JSONPath, `ld_json`, `meta`, and `literal` require explicit decisions.
- **Hard-coded product shape:** `SmartExtractor` cannot represent arbitrary schema-defined entities/fields without an adapter or new row envelope.
- **Insufficient provenance:** current Rust extraction output has method-level confidence but lacks per-field confidence, null reasons, and source evidence required for data-quality gates.
- **Silent skip behavior:** invalid JSON-LD is skipped by `StructuredDataExtractor`; validation must fail closed on missing required values.
- **In-memory drift only:** `SchemaDriftDetector` is useful but does not persist Phase 5 drift/quality artifacts.
- **Legacy validator drift:** existing documented row validation targets fetch/full-run rows, not normalized extracted rows.
- **Live/browser boundary:** any dynamic DOM, live Page, AI vision, browser fallback, auth, or external fetching must remain unsupported/fail-closed in Phase 5 unless a later human-gated phase explicitly opens it.

## Commands Run

```text
$ cargo test --lib browser::smart_extract browser::structured_data browser::selector_chain browser::schema_drift -- --nocapture
error: unexpected argument 'browser::structured_data' found
```

Correction: Cargo accepts one test filter per invocation, so the filters were run sequentially:

```text
$ cargo test --lib browser::smart_extract -- --nocapture && cargo test --lib browser::structured_data -- --nocapture && cargo test --lib browser::selector_chain -- --nocapture && cargo test --lib browser::schema_drift -- --nocapture
smart_extract: 16 passed; 0 failed
structured_data: 9 passed; 0 failed
selector_chain: 7 passed; 0 failed
schema_drift: 3 passed; 0 failed
```

```text
$ python3 -m json.tool schemas/tallow/extraction-schema.schema.json >/dev/null && python3 -m json.tool schemas/tallow/examples/product-listing.extraction.schema.json >/dev/null && echo extraction-schema-json-valid && echo product-listing-example-json-valid
extraction-schema-json-valid
product-listing-example-json-valid
```

```text
$ git status --short -- docs/mega/phase5-extraction-rows-10agent/agent-03-runtime-implementation.md
?? docs/mega/phase5-extraction-rows-10agent/agent-03-runtime-implementation.md
```
