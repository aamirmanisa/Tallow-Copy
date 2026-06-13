# Phase B Runtime/Stdlib Parity Report

Last updated: 2026-06-13 15:48:15 UTC (2026-06-13 10:48:15 CDT)
Branch: `master`

## Status

Phase B is complete for this focused hardening slice.

This was intentionally not a broad stdlib rewrite. It targeted scraper-critical declaration/runtime drift that could be proven locally with RED/GREEN tests and no live network access.

## Implemented scope

- `src/stdlib/http.rs`
  - `Response` runtime values now include the declared `time_ms: Int` field.
  - `http.get`, `http.post`, `http.put`, and `http.delete` measure elapsed wall time around the actual request and preserve it in the returned `Response` struct.
  - Added `response_value_includes_declared_time_ms_field` unit coverage.
- `src/stdlib/html.rs`
  - `HtmlDocument` dispatch now implements declared helpers: `select_one`, `title`, and `links`.
  - `HtmlElement` dispatch now implements declared helpers: `inner_html`, `outer_html`, `has_attr`, and `id`.
  - `HtmlElement.attr/id/has_attr/classes` now inspect the selected element, not descendant elements.
  - `HtmlElement.inner_html` now returns selected-element children only, not the selected element wrapper.
  - Added local/no-network tests for declared document/element helper parity and descendant-attribute isolation.

## Test-first and review evidence

RED checks were observed before implementation:

- HTTP test failed because `build_response_value` only accepted four args and had no `time_ms` field.
- HTML declared-helper tests failed with:
  - `HtmlDocument has no method 'select_one'`
  - `HtmlElement has no method 'inner_html'`

Independent review then found two semantic bugs in the first HTML implementation:

- `inner_html` was returning wrapper/outer fragment HTML instead of selected-element children.
- `attr`/`id`/`has_attr` could read descendant attributes instead of only selected-element attributes.

Both review findings were fixed and covered by stronger tests.

GREEN verification after final fixes:

- `cargo test --lib stdlib::html::tests::test_html_declared -- --nocapture` passed: 2 passed.
- `cargo test --lib stdlib::html::tests::test_html_element_helpers_do_not_read_descendant_attrs -- --nocapture` passed: 1 passed.
- `cargo test --lib stdlib::http::tests::response_value_includes_declared_time_ms_field -- --nocapture` passed: 1 passed.
- `cargo test --test stdlib_dispatch -- --nocapture` passed: 17 passed.
- `cargo check` passed.
- `python3 scripts/phase1_smoke_ladder.py --skip-build --skip-targeted-tests` passed: `pass=14 warn=0 fail=0`.
- `python3 scripts/generate_stdlib_surface_manifest.py --output artifacts/phaseB/runtime-stdlib-parity/stdlib_surface_manifest.json` passed: `modules=43 aligned=20 open_gaps=13`.
- `python3 scripts/validate_tallow_contracts.py --stdlib-surface-manifest artifacts/phaseB/runtime-stdlib-parity/stdlib_surface_manifest.json --report-path artifacts/phaseB/runtime-stdlib-parity/contract-validation-report.json` passed.
- `python3 -m json.tool` passed for all Phase B JSON artifacts.
- `git diff --check` scoped to Phase B files/artifacts was clean.

## Generated artifacts

- `artifacts/phaseB/runtime-stdlib-parity/stdlib_surface_manifest.json`
- `artifacts/phaseB/runtime-stdlib-parity/contract-validation-report.json`
- `artifacts/phaseB/runtime-stdlib-parity/phaseB-runtime-stdlib-parity-summary.json`
- `docs/mega/phaseB-runtime-stdlib-parity/phaseB-runtime-stdlib-parity-report.md`

Stdlib surface summary from the generated manifest:

```json
{
  "aligned": 20,
  "declared_files": 33,
  "doc_pages": 33,
  "modules": 43,
  "open_gaps": 13,
  "rust_modules": 30,
  "test_files": 6
}
```

Contract validation summary:

```json
{
  "passed": true,
  "violations_count": 0
}
```

## Diff scope

```text
src/stdlib/html.rs | 200 +++++++++++++++++++++++++++++++++++++++++++++++++++--
 src/stdlib/http.rs |  84 +++++++++++++++++++---
 2 files changed, 268 insertions(+), 16 deletions(-)
```

## Boundary / non-claims

- This closes only the focused HTTP/HTML parity slices above.
- The stdlib surface manifest still reports open gaps; broader stdlib/runtime drift remains future work.
- Remaining known non-blocking drift includes full `stdlib/html.tl` helper parity outside this slice and the existing HTTP `Response.body` declaration/runtime type mismatch.
- No live external scraping/crawling, production browser fallback, real credential/vault integration, destructive retention purge, paid benchmark/API comparison, deploy/release, or Windows support was run or claimed.
