# Agent 06 Phase 2 Recon: stdlib/runtime/docs/tests/examples Surface Contract Truth

Date: 2026-06-12  
Mode: report-only reconnaissance  
Focus: BLK-010 (`.tl` declarations, Rust stdlib, interpreter dispatch, codegen, generated docs, examples, tests are not synchronized). Browser facade implementation remains Phase 3 unless needed only as a manifest input.

## Scope inspected

Minimum requested files inspected:

- `AGENTS.md`
- `.hermes/project-memory.md`
- `docs/mega/tallow-1000x-blocker-register.md`
- `stdlib/http.tl`, `stdlib/html.tl`, `stdlib/json.tl`, `stdlib/browser.tl`, `stdlib/env.tl`, `stdlib/fs.tl`, `stdlib/process.tl`, `stdlib/time.tl`
- `src/stdlib/mod.rs`, `src/stdlib/http.rs`, `src/stdlib/html.rs`, `src/stdlib/json.rs`, `src/stdlib/env.rs`, `src/stdlib/fs.rs`, `src/stdlib/process.rs`, `src/stdlib/time.rs`
- `src/interp.rs` stdlib dispatch/inline/browser/codegen-adjacent runtime paths
- `src/codegen.rs` browser/fetch/stdlib codegen paths
- `docs/api/stdlib-*.html`, `docs/TALLOW-CAPABILITIES.md`; `docs/generated` does not exist in this checkout
- `tests/stdlib_dispatch.rs`, `tests/stdlib_json.rs`, `tests/browser_codegen_integration.rs`
- Relevant examples: `examples/smbdealhunter_scraper.tl`, `examples/smbdealhunter_public_max_graphjson.tl`, `examples/scrape_speed_test.tl`, `examples/browser_demo.tl`, `examples/browser_full_demo.tl`, `examples/stdlib_codegen_test.tl`

## Executive findings

BLK-010 is real and broad. There are at least seven competing sources of truth:

1. Declarative `.tl` files under `stdlib/`.
2. Native Rust dispatch modules under `src/stdlib/`.
3. Legacy inline interpreter match arms in `src/interp.rs`.
4. Browser live/sentinel dispatch in `src/interp.rs` plus `src/browser/`.
5. LLVM codegen FFI declarations and method lowering in `src/codegen.rs`.
6. Generated API docs under `docs/api/`.
7. Tests/examples that encode different assumptions.

The Phase 2 solution should not implement the browser facade yet. It should first create a machine-readable `stdlib_surface_manifest` that records every declared/documented/routed/tested scraper-critical API and classifies its runtime path as one of: `native-real`, `native-simulated`, `inline`, `sentinel`, `declared-only`, `unknown`.

## Surface drift by module

### HTTP

Evidence:

- `stdlib/http.tl`: only declares `Response`, `Client`, `Server` and methods `Response.text`, `Response.json`, `Client.get`, `Client.post`, `Server.listen`; file comment says it is a stub.
- `src/stdlib/http.rs`: routes `http.get`, `http.post`, `http.put`, `http.delete`, `http.listen`, `http.server`; `Client`/`Server` constructors intentionally fall through.
- `src/interp.rs`: still has inline `http.get/post/put/delete`, `http.Client`, `http.Server`, `http.Response.ok`, `http.Response.json`; some are now shadowed by `src/stdlib/http.rs` because `crate::stdlib::dispatch` runs first for dotted calls.
- `fetch(url)` is a separate built-in path in `src/interp.rs` and a separate codegen FFI call in `src/codegen.rs` (`@tallow_fetch`).
- `src/codegen.rs` declares/lowers fetch response access through `tallow_response_status/body/url` and browser/fetch FFI, but that surface is not reflected in `stdlib/http.tl`.
- `docs/api/stdlib-http.html`: documents only the three structs, not the actual routed `http.get/post/put/delete/listen/server` functions.

Drift:

- Declared `Response.body: Bytes`, `time_ms: u64`; runtime returns `body: String`, usually no `time_ms`.
- Declared `Response.text/json` method surface is not routed through `src/stdlib/http.rs`; examples/tests use both field (`response.body`) and method (`resp.text()`) styles.
- `http.get/post` exist in Rust but not declared in `stdlib/http.tl` as module functions.
- `http.listen/server` exists in Rust but not declared in `stdlib/http.tl` as implemented.

Provisional manifest status:

- `fetch(String)`: `native-real` interpreter + codegen FFI; documented mostly in browser comments/examples, not `http.tl`.
- `http.get/post/put/delete`: `native-real` in `src/stdlib/http.rs`; `inline` fallback still present but normally shadowed.
- `http.listen/server`: `native-real` minimal local TCP server in `src/stdlib/http.rs`.
- `http.Client/Server` constructors: `inline`/legacy structs.
- `Response.text/json`: `unknown` until method dispatch truth is explicitly proven.

### HTML

Evidence:

- `stdlib/html.tl`: declares `Document`, `Element`, top-level `parse`, `parse_bytes`, and many methods (`select`, `select_one`, `title`, `links`, `text`, `attr`, `inner_html`, `outer_html`, `parent`, `children`, etc.).
- `src/stdlib/html.rs`: routes only top-level `html.parse`; method dispatch exists for runtime structs named `HtmlDocument`/`HtmlElement`, not declared `Document`/`Element`.
- `src/interp.rs`: also contains legacy inline `html.parse`, `html.select`, `html.text`; `html.parse` is shadowed by stdlib dispatch.
- `docs/api/stdlib-html.html`: docs anchors only include `Document`, `Element`, `parse`, `parse_bytes`; methods are not first-class documented anchors.

Drift:

- Declared type names (`Document`, `Element`) differ from runtime type names (`HtmlDocument`, `HtmlElement`).
- `parse_bytes`, `select_one`, `title`, `links`, `has_attr`, `outer_html`, `parent`, `children`, `id` are declared but not clearly routed in `src/stdlib/html.rs`.
- `Element.inner_html` is declared but Rust method is named `html`, not `inner_html`.
- Examples prefer `HtmlParser.parse/links` from `stdlib/browser.tl`, not `html.parse`, for scraper workloads.

Provisional manifest status:

- `html.parse(String)`: `native-real` enough for parsing/selecting through Rust `scraper` crate.
- `HtmlDocument.select/text`, `HtmlElement.text/attr/classes/tag/html`: `native-real` partial method path.
- `html.parse_bytes` and most declared methods: `declared-only` or `unknown` until exercised.
- `HtmlParser.parse/links/meta`: `native-simulated`/utility path through `src/interp.rs` + `crate::browser::HtmlParser`; belongs in first manifest pass because examples use it.

### JSON

Evidence:

- `stdlib/json.tl`: declares generic `parse<T>`, `parse_value`, `to_json<T>`, `to_json_pretty<T>`, `JsonValue` enum and methods.
- `src/stdlib/json.rs`: routes `json.to_string`; `parse/decode/stringify/encode` return `None` so they fall through to inline interpreter.
- `src/interp.rs`: inline `json.parse/decode` returns `Ok(Value)` / `Err(String)`; inline `json.stringify/encode` serializes any `Value`.
- `tests/stdlib_json.rs`: actual test truth is `json.to_string`, `json.stringify`, `json.encode`, `json.parse` returning Tallow maps/arrays accessible through field/index syntax.
- `docs/api/stdlib-json.html`: documents `parse`, `parse_value`, `to_json`, `to_json_pretty`; it does not document actual `json.to_string`, `json.stringify`, `json.encode` as primary tested routes.

Drift:

- No runtime evidence for declared `JsonValue` enum or its methods as a distinct object model.
- Declared `to_json`/`to_json_pretty` are not the tested/current route; `json.to_string` is.
- Generic typed `parse<T>` is aspirational relative to dynamic runtime `Value` parsing.

Provisional manifest status:

- `json.parse/decode`: `inline`.
- `json.stringify/encode`: `inline`.
- `json.to_string`: `native-real` in `src/stdlib/json.rs`.
- `parse_value`, `to_json`, `to_json_pretty`, `JsonValue.*`: `declared-only`/`unknown`.

### Environment

Evidence:

- `stdlib/env.tl`: declares 16 functions.
- `src/stdlib/env.rs`: native routes `home_dir`, `config_dir`, `data_dir`, `temp_dir`, `cache_dir`, `set`, `all`; returns `None` for inline `get`, `cwd`, `home`, `args`.
- `src/interp.rs`: inline routes `env.get`, `env.cwd`, `env.home`, `env.args` and also duplicate `home_dir/config_dir/data_dir/temp_dir/cache_dir` (normally shadowed by stdlib dispatch).
- `docs/api/stdlib-env.html`: generated docs match declarations, not runtime support.

Drift:

- Declared `get_or`, `require`, `remove`, `has`, `exe_path` are not routed in `src/stdlib/env.rs` or the inspected inline path.
- Duplicate inline/native implementations exist for directory functions; native wins by dispatch order.

Provisional manifest status:

- `env.get/cwd/home/args`: `inline`.
- `env.home_dir/config_dir/data_dir/temp_dir/cache_dir/set/all`: `native-real`.
- `env.get_or/require/remove/has/exe_path`: `declared-only`.

### Filesystem

Evidence:

- `stdlib/fs.tl`: declares 21 functions and `FileInfo { path, size, is_file, is_dir, modified, created }`.
- `src/stdlib/fs.rs`: routes `read_file`, `write_file`, `rename`, `stat`, `temp_file`, `watch`, `watch_poll`, `watch_stop`, `read_file_async`, `write_file_async`; returns `None` for inline `exists/is_file/is_dir/read/write/append/copy/mkdir/delete/remove/list_dir/readdir`.
- `src/interp.rs`: inline routes `fs.exists`, `fs.is_file`, `fs.is_dir`, `fs.read`, `fs.write`, `fs.write_base64|fs.write_bytes`, `fs.append`, `fs.mkdir`, `fs.delete|fs.remove`, `fs.list_dir|fs.readdir`, `fs.copy`.
- `tests/stdlib_dispatch.rs`: tests `fs.read_file`, `fs.write_file`, `fs.exists` and privacy checks for `fs.write_file`.
- `examples/stdlib_codegen_test.tl`: uses `fs.write_file`, `fs.read_file`, `fs.exists`, `fs.remove`.

Drift:

- Declared `read_bytes`, `write_bytes(Bytes)`, `append_file`, `create_file`, `delete_file`, `remove_dir`, `remove_dir_all`, `file_size`, `read_lines`, `temp_dir` do not align cleanly with actual routes.
- Runtime `FileInfo` fields are `size`, `modified_at`, `is_file`, `is_dir`; declaration expects `path`, `size`, `is_file`, `is_dir`, `modified`, `created`.
- Bare `write_file(...)` remains used in examples, while stdlib declaration is module-qualified `fs.write_file(...)`; interpreter also has a bare built-in `write_file` with different Result/provenance behavior.

Provisional manifest status:

- `fs.read_file/write_file/rename/stat/temp_file/watch*`: `native-real`.
- `fs.exists/is_file/is_dir/read/write/append/copy/mkdir/delete/remove/list_dir/readdir`: `inline`.
- `fs.write_bytes`: `inline` but signature drift (base64 string path, not `Bytes`).
- Other declared functions: `declared-only`/`unknown`.
- Bare `read_file/write_file`: `inline` legacy built-ins; must be separate manifest entries.

### Process

Evidence:

- `stdlib/process.tl`: declares overloaded `exec`, `spawn`, `exit`, `pid`, structs `Output`, `Process`, methods `success`, `wait`, `kill`, `is_running`.
- `src/stdlib/process.rs`: routes `exec|run`, `spawn`, `exit`, `pid`; methods for runtime `ChildProcess.wait/kill` only.
- `src/interp.rs`: duplicate legacy inline `process.exit`, `process.pid`, `process.run|exec` marked as dead code because stdlib dispatch intercepts first.

Drift:

- Runtime result type is `ProcessResult { stdout, stderr, status, success }`, not declared `Output { stdout, stderr, exit_code }`.
- Runtime process handle is `ChildProcess { pid, running }`, not declared `Process`.
- Declared `Process.is_running` is not implemented in `src/stdlib/process.rs`.
- `exec(cmd, args: []String)` declaration differs from implementation accepting command plus flattened positional args.

Provisional manifest status:

- `process.exec/run/spawn/pid/exit`: `native-real`.
- `ChildProcess.wait/kill`: `native-real` method route.
- `Output.success`, `Process.is_running`, declared struct shapes: `declared-only`/drift.

### Time

Evidence:

- `stdlib/time.tl`: declares `now() -> Timestamp`, `monotonic() -> u64`, `sleep(Duration)`, `Timestamp`, `Duration`, duration extension methods, `parse_iso`, `measure`.
- `src/stdlib/time.rs`: routes `now` as epoch milliseconds `Int`, `sleep` as milliseconds `Int/Float`, `parse` as epoch seconds, `format` as formatted UTC string; returns `None` for inline `monotonic`.
- `src/interp.rs`: duplicate inline `time.now` returns epoch seconds, but native dispatch shadows it; inline `time.monotonic` returns near-zero-style `Instant::now().elapsed().as_nanos()`.
- `tests/stdlib_dispatch.rs`: only asserts `time.now()` works.

Drift:

- Declaration `now() -> Timestamp` vs runtime `Int` milliseconds.
- Declaration `sleep(Duration)` vs runtime milliseconds integer.
- Declaration `parse_iso` vs runtime `time.parse`; declaration `Timestamp.format` vs runtime `time.format(epoch, pattern)`.
- Duration methods are language-level-ish in declarations but not handled by `src/stdlib/time.rs` method dispatch.

Provisional manifest status:

- `time.now/sleep/parse/format`: `native-real` but signature drift.
- `time.monotonic`: `inline` and likely semantically suspect.
- `Timestamp.*`, `Duration.*`, `parse_iso`, `measure`: `declared-only`/unknown.

### Browser declarations and browser runtime

Evidence:

- `stdlib/browser.tl`: very large; measured 132 `struct` declaration lines and 198 `fn` declaration lines in this file.
- There is no `src/stdlib/browser.rs`, and `src/stdlib/mod.rs` has no `browser` module route.
- `src/interp.rs`: has live `Browser.launch` path returning `Result<BrowserObject(Browser)>`; `BrowserObject` method dispatch uses `src/browser/*` for real CDP operations. It also has many sentinel/fallback static functions, e.g. `Dialog.*`, `Keyboard.*`, `Mouse.*`, `Page.*`, `HtmlParser.*`, `BrowserDaemon.*`, `StructuredData.extract`.
- `src/codegen.rs`: declares and lowers a subset: `tallow_fetch`, `tallow_response_status/body/url/free`, `tallow_browser_launch/close/new_page`, `tallow_page_goto/title/url/query_selector/query_selector_all`, `tallow_element_text/inner_html/attribute/click/type_text`, plus some extended declarations.
- `docs/api/stdlib-browser.html`: says `No documented items found in this file.`
- `tests/browser_codegen_integration.rs`: validates typeck, codegen declarations/calls, and non-live `BrowserObject` display; live parity test is ignored.

Drift:

- Browser surface is split across `stdlib/browser.tl`, `src/browser/`, `src/interp.rs`, `src/codegen.rs`, tests, and docs with no canonical facade.
- Generated docs completely undercount browser declarations.
- Some browser declarations correspond to real CDP when called on a `BrowserObject(Page)`; other static `Page.*`/`Dialog.*`/`Keyboard.*`/`Mouse.*` routes are sentinel structs and should not be presented as live browser support.
- Phase 3 should add a facade; Phase 2 should only classify this surface.

Provisional manifest status:

- `Browser.launch`, `BrowserObject.new_page/close`, `Page.goto/title/url/query_selector/query_selector_all`, `Element.text/inner_html/attribute/click/type_text` where proven: `native-real` in interpreter and subset in codegen.
- `HtmlParser.parse/links/meta`: `native-simulated`/utility parser route; scraper-critical because examples use it.
- Static `Dialog.*`, `Keyboard.*`, `Mouse.*`, `Page.*` fallback routes: `sentinel` unless backed by `BrowserObject` live methods.
- Most of `stdlib/browser.tl`: `declared-only`/`unknown` pending manifest.

## Docs drift

- `docs/generated`: absent.
- `docs/api/*.html`: generated docs exist but are incomplete or stale relative to runtime:
  - `stdlib-browser.html`: 0 anchors despite 198 browser function declaration lines.
  - `stdlib-http.html`: only 3 struct anchors; misses actual routed `http.get/post/put/delete/listen/server`.
  - `stdlib-json.html`: documents declared `to_json`/`to_json_pretty` but tests/runtime prefer `to_string/stringify/encode`.
- `docs/TALLOW-CAPABILITIES.md`: broad capability reference with aspirational claims such as browser automation “270 Features” and stdlib “21 Modules”; should not be used as executable contract without manifest evidence rows.

## Tests/examples drift

### Tests currently prove

- `tests/stdlib_dispatch.rs` proves dispatch hook behavior, fs read/write routing, privacy pass on `fs.write_file`, legal detection for `http.get/post`, and backwards compatibility for inline fs/log/json/time paths.
- `tests/stdlib_json.rs` proves actual JSON contract is `json.to_string`, `json.stringify`, `json.encode`, `json.parse` returning dynamic values.
- `tests/browser_codegen_integration.rs` proves non-live typeck/codegen boundaries for `fetch` vs `Browser/Page`; it does not prove live browser runtime except ignored parity skeleton.

### Examples reveal live drift

- `examples/smbdealhunter_public_max_graphjson.tl` uses `HtmlParser.links`, `HtmlParser.parse`, and bare `write_file`. `tallow check` reports undefined-variable warnings for `HtmlParser` and `write_file` and an E0100 legal error for worker `scrape_post` even though `main` has `@legal`.
- `examples/smbdealhunter_scraper.tl` uses `fetch(... ) match { Ok(resp) -> resp.text() }` and bare `write_file`, plus old unqualified regex/helper style; it reflects a different runtime contract than module-qualified stdlib declarations.
- `examples/scrape_speed_test.tl` checks with warnings for `time` as possibly undefined, despite `time.now` being an active stdlib call.
- `examples/browser_demo.tl` checks cleanly and uses `Browser.launch(...) match`, `browser.new_page() match`, `page.goto(...) match`, etc.; this is closer to current live browser runtime shape.
- `examples/browser_full_demo.tl` uses many page/browser methods (`set_viewport`, `set_user_agent`, `screenshot`, `get_cookies`, `evaluate`, `console_messages`, `accessibility_tree`, `pdf`) that must be classified, not assumed.

## Proposed `stdlib_surface_manifest` schema

Recommended artifact name: `stdlib_surface_manifest.json`.

Recommended schema file: `schemas/tallow/stdlib-surface-manifest.schema.json`.

Minimum row model:

```json
{
  "manifest_version": 1,
  "generated_at": "2026-06-12T00:00:00Z",
  "repo_revision": "optional git sha or dirty marker",
  "source_roots": {
    "declarations": "stdlib/*.tl",
    "rust_stdlib": "src/stdlib/*.rs",
    "interpreter": "src/interp.rs",
    "codegen": "src/codegen.rs",
    "docs": "docs/api/*.html",
    "tests": "tests/*.rs",
    "examples": "examples/*.tl"
  },
  "entries": [
    {
      "module": "json",
      "function": "to_string",
      "kind": "function",
      "receiver": null,
      "signature_declared": null,
      "signature_runtime": "json.to_string(value: Value) -> String",
      "status": "implemented",
      "runtime_paths": ["native-real"],
      "evidence": [
        { "path": "src/stdlib/json.rs", "lines": "10-23", "note": "dispatch routes to_string" },
        { "path": "tests/stdlib_json.rs", "lines": "23-94", "note": "serialization tests" }
      ],
      "tests": [
        { "command": "cargo test --locked --test stdlib_json -- --nocapture", "status": "pass" }
      ],
      "codegen": { "supported": false, "evidence": [] },
      "docs": { "documented": false, "paths": [] },
      "examples": [],
      "notes": "Actual supported function not declared in stdlib/json.tl"
    }
  ]
}
```

Required enums:

- `runtime_paths`:
  - `native-real`: Rust implementation performs the real operation or a faithful local implementation.
  - `native-simulated`: Rust implementation is deterministic/synthetic/basic and not a full live integration.
  - `inline`: implemented in `src/interp.rs` legacy match path.
  - `sentinel`: returns placeholder structs/events or no-op success; useful for type/smoke only.
  - `declared-only`: present in `.tl` and/or docs but no runtime route found.
  - `unknown`: evidence insufficient; needs targeted proof.
- `status`:
  - `implemented`
  - `partial`
  - `drift`
  - `declared-only`
  - `deprecated-or-legacy`
  - `unknown`

Strongly recommended fields:

- `module`: logical namespace (`http`, `html`, `json`, `env`, `fs`, `process`, `time`, `browser`, or `global`).
- `function`: function or method name.
- `kind`: `function`, `method`, `constructor`, `struct`, `enum`, `field`, `codegen-ffi`.
- `receiver`: receiver type for methods, e.g. `HtmlDocument`, `BrowserObject(Page)`, `Response`.
- `signature_declared`: exact `.tl` signature, if any.
- `signature_runtime`: observed runtime shape, if known.
- `declared_in`: array of `.tl` evidence.
- `routed_in`: Rust dispatch/inline evidence.
- `codegen`: supported boolean plus FFI evidence.
- `docs`: documented boolean plus generated docs anchor evidence.
- `tests`: list of exact test files/commands proving behavior.
- `examples`: list of examples that consume the API.
- `phase_owner`: `phase2-contract`, `phase3-browser-facade`, etc.
- `scraper_critical`: boolean.
- `blockers`: references such as `BLK-010`, `BLK-011`.

## Minimal generator/validator plan for Phase 2

1. **Generator pass (read-only over sources, writes manifest):**
   - Parse `stdlib/*.tl` for structs/enums/top-level functions/impl methods.
   - Parse `src/stdlib/mod.rs` for module routing.
   - Parse `src/stdlib/*.rs` dispatch match arms and `dispatch_method` match arms.
   - Parse `src/interp.rs` string match arms for inline/sentinel/live browser paths.
   - Parse `src/codegen.rs` for FFI declarations and lowered calls.
   - Parse `docs/api/stdlib-*.html` anchors.
   - Scan selected tests/examples for API usage.

2. **Normalizer:**
   - Canonicalize aliases: `json.stringify`/`json.encode`, `fs.remove`/`fs.delete`, `process.run`/`process.exec`, `Page.goto`/`Page.navigate`, etc.
   - Keep bare built-ins (`fetch`, `read_file`, `write_file`) separate from module-qualified stdlib calls.
   - Keep declared receiver types separate from runtime receiver types (`Document` vs `HtmlDocument`).

3. **Status classifier:**
   - Assign `runtime_paths` based on strongest evidence.
   - Mark mismatched signatures/receiver structs as `drift` even if implementation exists.
   - Mark browser static fallbacks as `sentinel` unless routed through `BrowserObject` live dispatch.

4. **Validator:**
   - Validate manifest against JSON schema.
   - Fail Phase 2 gate if a scraper-critical `.tl` declaration has no manifest row.
   - Fail if docs claim an API absent from manifest.
   - Warn, not fail, for browser declared-only rows that are explicitly Phase 3.
   - Emit a compact drift report grouped by module.

5. **Conformance tests:**
   - Add one non-live manifest conformance test that checks source/doc/test coverage only.
   - Add narrow runtime smoke tests only for scraper-critical implemented paths (no live network except localhost; no live browser unless explicitly opted in).

## Scraper-critical APIs for first manifest pass

First pass should be intentionally small and scraper-oriented:

### HTTP / fetch

- Global `fetch(url: String)`.
- `http.get`, `http.post`, `http.put`, `http.delete`.
- `Response.status`, `Response.body`, `Response.url`, `Response.headers` if present.
- `Response.text()` and `Response.json()` should be classified separately because examples use them but runtime proof is unclear.
- `http.listen/server` can be included as local-test support but is lower scraper priority.

### HTML / parser

- `html.parse`.
- `HtmlDocument.select`, `HtmlDocument.text`.
- `HtmlElement.text`, `HtmlElement.attr`, `HtmlElement.classes`, `HtmlElement.tag`, `HtmlElement.html/inner_html` alias question.
- `HtmlParser.parse`, `HtmlParser.links`, `HtmlParser.meta` because scraper examples use these directly.
- Declared but unsupported `parse_bytes`, `select_one`, `links`, `title`, etc. should be rows marked `declared-only`/`unknown`.

### JSON

- `json.parse`, `json.decode`, `json.stringify`, `json.encode`, `json.to_string`.
- Dynamic map/array field/index access used after `json.parse`.
- Declared `JsonValue` and generic `to_json/to_json_pretty` as declared-only/drift rows.

### Env / fs / process / time

- Env: `env.get`, `env.cwd`, `env.home`, `env.args`, `env.home_dir/config_dir/data_dir/temp_dir/cache_dir`, `env.set`, `env.all`; mark `get_or/require/remove/has/exe_path` as declared-only.
- FS: `fs.read_file`, `fs.write_file`, `fs.exists`, `fs.is_file`, `fs.is_dir`, `fs.read`, `fs.write`, `fs.append`, `fs.copy`, `fs.mkdir`, `fs.delete/remove`, `fs.list_dir/readdir`, `fs.stat`, `fs.temp_file`; bare `read_file/write_file` as legacy global.
- Process: `process.exec/run`, `process.spawn`, `ChildProcess.wait/kill`, `process.pid`, `process.exit`.
- Time: `time.now`, `time.sleep`, `time.parse`, `time.format`, `time.monotonic`; declared `Timestamp/Duration` methods as drift/declared-only.

### Browser declarations

- `Browser.launch`, `Browser.new_page`, `Browser.close`.
- `Page.goto/navigate`, `Page.title`, `Page.url`, `Page.query_selector`, `Page.query_selector_all`, `Page.wait_for_selector`, `Page.reload`, `Page.go_back/go_forward`.
- `Element.text`, `Element.inner_html`, `Element.attribute`, `Element.click`, `Element.type_text`, `Element.hover`, `Element.visible`.
- Browser performance/static helpers used by examples: `HtmlParser.parse`, `HtmlParser.links`, `StructuredData.extract`, `page_content`, `page_set_content`, `page_wait_*`, but classify live vs sentinel.

## Proposed files to create/modify in Phase 2

Create:

- `schemas/tallow/stdlib-surface-manifest.schema.json`
- `scripts/generate_stdlib_surface_manifest.py` or `crates/tallow-tools/src/bin/generate_stdlib_surface_manifest.rs`
- `docs/mega/stdlib_surface_manifest.json` or `artifacts/contracts/stdlib_surface_manifest.json` (choose one canonical path; my recommendation is `docs/mega/stdlib_surface_manifest.json` for Phase 2 visibility, with generated artifacts later moving to `artifacts/contracts/`)
- `docs/mega/stdlib-surface-drift-report.md` generated from the manifest
- `tests/stdlib_surface_manifest.rs` or a Python validator invoked from CI/smoke

Modify:

- `docs/mega/tallow-1000x-blocker-register.md`: update BLK-010 evidence/status after manifest lands.
- `docs/mega/tallow-1000x-capability-matrix.md`: replace stdlib claims with manifest-derived status.
- `docs/api` generator script (wherever implemented) to consume the manifest or at least include browser declarations correctly.
- Later Phase 3 only: add `src/stdlib/browser.rs` facade and route from `src/stdlib/mod.rs`.

Do not modify browser facade in Phase 2 unless the manifest cannot be generated without a tiny non-functional registry module; current evidence says it can be deferred.

## Validation commands run

### Source/declaration count extraction

Command:

```bash
python3 - <<'PY'
from pathlib import Path
import re
root=Path('/mnt/Personal/Nixe')
mods=['http','html','json','browser','env','fs','process','time']
fn_re=re.compile(r'^\s*fn\s+([A-Za-z_][A-Za-z0-9_]*(?:<[^>]+>)?)\s*\(([^)]*)\)\s*(?:->\s*([^\{]+))?')
for m in mods:
    p=root/'stdlib'/f'{m}.tl'
    funcs=[]
    for line in p.read_text().splitlines():
        fm=fn_re.match(line)
        if fm:
            funcs.append((fm.group(1), fm.group(2).strip(), (fm.group(3) or '').strip()))
    print(f'{m}: fn_decl_lines={len(funcs)}; first={"; ".join(n for n,_,__ in funcs[:12])}{" ..." if len(funcs)>12 else ""}')
PY
```

Exact output:

```text
http: fn_decl_lines=5; first=text; json; get; post; listen
html: fn_decl_lines=17; first=parse; parse_bytes; select; select_one; title; links; text; text; attr; has_attr; inner_html; outer_html ...
json: fn_decl_lines=11; first=parse<T>; parse_value; to_json<T>; to_json_pretty<T>; get; at; as_string; as_number; as_bool; is_null; len
browser: fn_decl_lines=198; first=launch; new_page; close; goto; navigate; title; url; query_selector; query_selector_all; wait_for_selector; reload; go_back ...
env: fn_decl_lines=16; first=get; get_or; require; set; remove; all; has; cwd; home; home_dir; config_dir; data_dir ...
fs: fn_decl_lines=21; first=read_file; read_bytes; write_file; write_bytes; append_file; create_file; delete_file; exists; is_file; is_dir; mkdir; remove_dir ...
process: fn_decl_lines=9; first=exec; exec; success; spawn; wait; kill; is_running; exit; pid
time: fn_decl_lines=21; first=now; monotonic; sleep; nanoseconds; microseconds; milliseconds; seconds; minutes; hours; days; to_iso; format ...
```

### Rust stdlib dispatch extraction

Command:

```bash
python3 - <<'PY'
from pathlib import Path
import re
root=Path('/mnt/Personal/Nixe')
mods=['http','html','json','env','fs','process','time']
for m in mods:
    p=root/'src'/'stdlib'/f'{m}.rs'
    text=p.read_text()
    section=text.split('pub fn dispatch_method')[0]
    strings=re.findall(r'"([A-Za-z_][A-Za-z0-9_]*)"', section)
    skip={'String','Bool','Int','Float','Struct','Array','Map','Nil','Ok','Err'}
    seen=[]
    for s in strings:
        if s not in seen and s not in skip and not s.startswith('__'):
            seen.append(s)
    print(f'{m}.rs dispatch strings: {", ".join(seen)}')
PY
```

Exact output:

```text
http.rs dispatch strings: get, post, put, PUT, delete, DELETE, listen, Client, Server, server
html.rs dispatch strings: parse
json.rs dispatch strings: parse, decode, stringify, encode, to_string
env.rs dispatch strings: get, cwd, home, args, home_dir, config_dir, data_dir, temp_dir, cache_dir, set, all
fs.rs dispatch strings: exists, is_file, is_dir, read, write, append, copy, mkdir, delete, remove, list_dir, readdir, read_file, write_file, rename, stat, temp_file, watch, watch_poll, watch_stop, read_file_async, write_file_async
process.rs dispatch strings: exec, run, spawn, exit, pid
time.rs dispatch strings: now, sleep, parse, format, monotonic
```

### Generated API docs anchor extraction

Command:

```bash
python3 - <<'PY'
from pathlib import Path
import re
root=Path('/mnt/Personal/Nixe')
for m in ['http','html','json','browser','env','fs','process','time']:
    p=root/'docs'/'api'/f'stdlib-{m}.html'
    if not p.exists():
        print(f'{m}: docs missing')
        continue
    text=p.read_text()
    anchors=re.findall(r'id="(fn|struct|enum|trait|const|type|impl)-([^"]+)"', text)
    print(f'{m}: docs anchors={len(anchors)} ({", ".join(a+":"+b for a,b in anchors[:12])}{" ..." if len(anchors)>12 else ""})')
PY
```

Exact output:

```text
http: docs anchors=3 (struct:Response, struct:Client, struct:Server)
html: docs anchors=4 (struct:Document, struct:Element, fn:parse, fn:parse_bytes)
json: docs anchors=5 (enum:JsonValue, fn:parse, fn:parse_value, fn:to_json, fn:to_json_pretty)
browser: docs anchors=0 ()
env: docs anchors=16 (fn:get, fn:get_or, fn:require, fn:set, fn:remove, fn:all, fn:has, fn:cwd, fn:home, fn:home_dir, fn:config_dir, fn:data_dir ...)
fs: docs anchors=22 (fn:read_file, fn:read_bytes, fn:write_file, fn:write_bytes, fn:append_file, fn:create_file, fn:delete_file, fn:exists, fn:is_file, fn:is_dir, fn:mkdir, fn:remove_dir ...)
process: docs anchors=7 (fn:exec, fn:exec, struct:Output, fn:spawn, struct:Process, fn:exit, fn:pid)
time: docs anchors=8 (fn:now, fn:monotonic, fn:sleep, struct:Timestamp, struct:Duration, impl:i64, fn:parse_iso, fn:measure)
```

### Targeted tests

Command:

```bash
cargo test --locked --test stdlib_dispatch -- --nocapture
```

Result: exit code `0`. Cargo emitted existing warnings, then exact test summary:

```text
running 17 tests
...
test result: ok. 17 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s
```

Command:

```bash
cargo test --locked --test stdlib_json -- --nocapture
```

Result: exit code `0`. Cargo emitted existing warnings, then exact test summary:

```text
running 11 tests
...
test result: ok. 11 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.02s
```

Command:

```bash
cargo test --locked --test browser_codegen_integration codegen_emits_fetch_declaration -- --nocapture
```

Result: exit code `0`. Cargo emitted existing warnings, then exact decisive output:

```text
running 1 test
[tallow] compile error: function `main` makes network calls but has no @legal annotation
         All network-touching functions require @legal(basis: ..., purpose: "...").
test codegen_emits_fetch_declaration ... ok

test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 19 filtered out; finished in 0.00s
```

### Example checks

Command:

```bash
./target/debug/tallow check examples/smbdealhunter_public_max_graphjson.tl
```

Filtered exact decisive output from the command (full output contains 139 warnings):

```text
warning[W0102]: use of possibly undefined variable `HtmlParser`
warning[W0102]: use of possibly undefined variable `HtmlParser`
warning[W0102]: use of possibly undefined variable `write_file`
error[E0100]: function `scrape_post` touches the network but has no @legal annotation
check failed: 1 error(s), 139 warning(s)
```

Result: exit code `1`.

Compound command also run:

```bash
./target/debug/tallow check examples/smbdealhunter_public_max_graphjson.tl; ./target/debug/tallow check examples/browser_demo.tl; ./target/debug/tallow check examples/scrape_speed_test.tl
```

Exact final relevant output from the second and third checks:

```text
check passed: 2 items, 0 warning(s)
warning[W0102]: use of possibly undefined variable `time`
...
check passed: 1 items, 14 warning(s)
```

## Blockers, risks, confidence

Blockers:

- BLK-010 remains open: no canonical manifest exists.
- BLK-011 remains open: browser has no stdlib facade and should stay Phase 3.
- Generated docs undercount the browser surface and misrepresent several module surfaces.
- Examples cannot be used as proof until their API assumptions are classified and either updated or marked legacy.

Risks:

- A naive manifest generator will over-count sentinel browser functions as real support unless it distinguishes static fallback match arms from `BrowserObject` live dispatch.
- Signature drift (`time.now`, `process.exec`, `FileInfo`, `HtmlDocument` vs `Document`) can silently break examples even when functions are “implemented”.
- Docs can regress if generated directly from `.tl` declarations without runtime/status annotations.
- Existing warning volume makes command output noisy; validator should emit compact machine-readable failures.

Confidence:

- High confidence that the repo has material stdlib surface drift and that the manifest approach is the right Phase 2 gate.
- High confidence on http/html/json/env/fs/process/time findings from direct source/test inspection.
- Medium confidence on full browser coverage because `stdlib/browser.tl` and `src/interp.rs` are very large; first pass should classify a scraper-critical subset, then expand.
- Low confidence in any “complete browser feature count” claim until manifest rows distinguish live, codegen, sentinel, declared-only, and docs evidence.

## Recommended Phase 2 gate

Phase 2 should close BLK-010 only when:

1. `stdlib_surface_manifest.json` is generated and schema-valid.
2. Every scraper-critical API listed above has a row with status, runtime path, evidence, tests, and docs/example links.
3. Validator fails on undocumented drift for scraper-critical implemented APIs and on docs claiming unsupported APIs.
4. Browser rows explicitly separate live interpreter, codegen FFI, sentinel fallback, and declared-only Phase 3 work.
5. Targeted tests remain green: `stdlib_dispatch`, `stdlib_json`, and non-live `browser_codegen_integration` subset.
