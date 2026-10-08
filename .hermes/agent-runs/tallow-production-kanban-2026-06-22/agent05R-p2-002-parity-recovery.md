# Agent05R P2-002 generated TL parity recovery

Scope: report-only recovery for `P2-002 — Compiler/interpreter parity tests for generated-script features`. No source changes, no destructive/live/secret/deploy actions.

## Commands run

```bash
# scope/context discovery
git status --short --branch
# note: repo already has very large pre-existing dirty/untracked state; I did not reset/stash/revert.

# plan and code/test inspection via read/search tools
# read docs/plans/2026-06-22-tallow-production-kanban-workflow.md P2-002
# searched/read tests, generated TL fixtures, parser/typeck/interp/codegen/http stdlib files

# generated TL smoke checks
./target/debug/tallow check personal_database/ashraf_ali_business_inquiry/ashraf_ali_business_inquiry.legacy-http-batch.tl
# -> check passed: 2 items, 0 warning(s); exit=0

./target/debug/tallow run personal_database/ashraf_ali_business_inquiry/ashraf_ali_business_inquiry.runnable-summary.tl
# -> printed package-ready summary; exit=0

./target/debug/tallow run personal_database/ashraf_ali_business_inquiry/ashraf_ali_business_inquiry.legacy-http-batch.tl
# -> printed: legacy transport request count=26; exit=0

# targeted existing stdlib/type/legal coverage
cargo test --test stdlib_dispatch typeck_http_batch -- --nocapture
# -> 2 passed; 0 failed; 23 filtered out; exit=0

# broad P2-002-name probe
cargo test compiler_interpreter_generated -- --nocapture
# -> exit=0 but 0 tests matched across suites (gap: no generated TL parity suite yet)
```

One initial cargo invocation used two filter arguments and was rejected by Cargo (`unexpected argument 'typeck_http_batch_requires_legal_annotation'`); rerun with the single `typeck_http_batch` filter passed.

## Existing relevant coverage found

- Generated fixtures/packages:
  - `personal_database/ashraf_ali_business_inquiry/ashraf_ali_business_inquiry.legacy-http-batch.tl` uses `import tallow.http`, annotations, arrays, map literal, integer literal concurrency, `http.batch`, string concatenation, `responses.len.to_string()`.
  - `personal_database/thca_wholesalers/thca_wholesalers.legacy-http-batch.tl` uses the same shape at larger URL count.
  - `personal_database/ashraf_ali_business_inquiry/test_fetch.tl` and `test_tceq_post.tl` exercise `http.get`/`http.post`, `r.status`, `r.text()`, and POST body/header patterns, but are live-target scripts and should not be used as default tests.
  - `tests/test_research_package_init.py` asserts generated package files exist and request-plan metadata is compatible, but does not check/run generated TL through compiler/interpreter.
- Parser supports target syntax:
  - annotations/imports in `src/parser.rs` (`parse_annotations`, `parse_import`), arrays (`parse_array_expr`), map literals (`parse_map_literal`), field/method/call postfix chains.
- Typechecker coverage:
  - `tests/stdlib_dispatch.rs` covers `http.batch` namespace/type/legal checks and canonical import warning behavior.
  - Type inference is permissive for generated features: method `.len()` returns usize, but field `.len` on arrays/maps usually infers `Unknown`; generated scripts still pass because diagnostics are not strict here.
- Interpreter coverage/runtime behavior:
  - `src/stdlib/http.rs` implements `http.batch`, returning `BatchResponse` structs with flattened `status/body/headers/time_ms` plus `response/error` fields.
  - `src/interp.rs` supports array/map values, `len` field on strings/arrays/maps, response `text/json` methods, namespace dispatch, and stringification.
  - Actual generated legacy fixture `check` and `run` both passed locally.
- Codegen status:
  - `src/codegen.rs` has array/map/string/field/method machinery and stdlib module dispatch.
  - `http.get` and partial `http.post` codegen exist; `http.post` warning says body is not forwarded in compiled mode.
  - `http.batch` is not implemented in `emit_stdlib_http`; it falls to stdlib stub. This is the largest compiler/interpreter parity gap for generated legacy TL.

## Concise parity matrix

| Generated TL feature | Parser/check | Typecheck/legal | Interpreter | Codegen/build parity | Current test status / gap |
| --- | --- | --- | --- | --- | --- |
| Arrays (`target_urls = [...]`) | Covered by generated fixture check; pass | Inferred as array from first element | `http.batch` consumes `Value::Array`; run pass | Array literal and `.len` support exist, but not proven on generated fixture | Needs explicit parity test fixture, not only smoke run |
| Maps (`headers = { ... }`) | Covered by generated fixture check; pass | Permissive; headers shape not strongly typed | `http.batch` extracts map headers; run pass | Map literal support exists; no generated fixture build parity | Needs codegen/IR fail-or-pass assertion |
| String concatenation | Covered by generated fixture check; pass | Permissive enough | `"..." + responses.len.to_string()` run pass | String concat support likely exists but not proven for generated script | Add interp-vs-codegen output parity on no-network local fixture |
| Method calls (`.to_string()`, `.text()`) | Postfix parser supports method calls | `.to_string()` inferred String when method form; response methods not strongly typed | `to_string`, `Response.text/json` implemented | String `.to_string` codegen; response object methods likely not parity | Add response access fixture using local/mock response structs or loopback |
| Namespaced function calls (`http.batch`) | Parsed as method call on namespace | Existing tests for warning/import/legal pass | Implemented in stdlib dispatch; generated run pass | **Gap:** no `http.batch` codegen implementation | Top RED test: build/emit generated `http.batch` must fail explicitly or compile with equivalent semantics |
| Annotations (`@legal`, `@cra_class`) | Parser supports | Legal pass sees network touch; `http.batch` without legal test passes as error | Runtime ignores unless passes already run | Codegen likely ignores metadata for output semantics | Add test requiring annotated generated script check success and unannotated variant legal failure |
| Function declarations (`fn main`) | Core parser coverage | Core typecheck coverage | Core interpreter coverage | Core codegen coverage | Adequate, but include in generated aggregate fixture |
| Integer literals (`l1_concurrency = 4`) | Core parser coverage | Core int inference | `http.batch` clamps to runtime max; run pass | Core int codegen coverage | Add generated fixture assertion for concurrency arg type/limits |
| Response length/access (`responses.len`, `r.status`, `r.text()`) | `responses.len` in generated fixture passes; live scripts cover `r.status/text` syntactically | Field `.len`/response fields are weakly typed (`Unknown`) | Array/map/string `.len`, struct fields, Response methods implemented | `.len` codegen depends on variable tracking; response structs/BatchResponse not proven | Add local no-live loopback or synthetic stdlib response parity tests |

## Top 5 recommended RED tests

1. **Generated legacy aggregate parity test** in new `tests/generated_tl_parity.rs`: parse → typecheck/legal → interpreter-run a fixture equivalent to `legacy-http-batch.tl` against loopback/unreachable `127.0.0.1:9`, asserting output `legacy transport request count=N` and no diagnostics beyond expected import policy.
2. **`http.batch` codegen explicit boundary test**: compile/build or emit IR for a generated `http.batch` fixture and assert either (a) real compiled support matches interpreter for `responses.len`, or (b) compile fails with an actionable `http.batch unsupported in codegen` diagnostic instead of silent stub/fake parity.
3. **Response model access parity test**: local/mock `http.get` fixture covering `r.status`, `r.url`, `r.headers.len`, `r.text()` and `BatchResponse.response/error/status/body` through interpreter and codegen/unsupported diagnostic path.
4. **Generated syntax matrix parse/typecheck test**: one fixture containing arrays, maps, integer literals, string concat, annotations, namespace calls, and method/field chains; assert check succeeds and an unannotated network variant fails legal pass with `E0100`.
5. **Research package regression hook**: extend `tests/test_research_package_init.py` or add a Rust integration test to run `tallow check` and safe local `tallow run` on the generated `*.legacy-http-batch.tl` from a temp package so generated packages cannot drift into untested TL syntax.

## Bottom line

Interpreter/check parity for the current generated legacy fixture is better than the stale package note suggests: `ashraf_ali_business_inquiry.legacy-http-batch.tl` checked and ran successfully locally. The important remaining P2-002 gap is not parser/interpreter smoke coverage; it is **formal generated-fixture parity coverage and compiled/codegen behavior**, especially `http.batch` and response/BatchResponse access semantics.
