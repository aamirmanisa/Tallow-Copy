# Agent 08 - BLK-010 stdlib surface drift audit and minimal manifest gate

Date: 2026-06-12
Repo: `/mnt/Personal/Nixe`
Scope: report-only audit of `stdlib/*.tl`, `src/stdlib`, `src/interp.rs`, generated/API docs, and `tests/stdlib*`. No source/runtime edits were made.

## Executive verdict

BLK-010 remains open in the current checkout.

A Phase 2 closure slice is feasible, but only as a narrow `stdlib_surface_manifest` producer + validator + non-live conformance gate. It is not feasible to truthfully close full stdlib/runtime/docs/tests parity now because:

- no manifest generator exists;
- no manifest JSON schema exists;
- no generated manifest artifact exists;
- docs are generated/present as `docs/api/stdlib-*.html`, but `docs/generated` and `docs/reference/generated` are absent;
- first-pass scraper-critical modules still show declaration/runtime/docs/test drift;
- browser is not routed through `src/stdlib/mod.rs` and has no `src/stdlib/browser.rs` facade.

Recommended Phase 2 wording if the gate is implemented and passing: "BLK-010 stdlib surface is manifest-gated for first-pass scraper-critical APIs; known drift is classified and fail-closed by the manifest validator." Do not claim "stdlib parity complete" or "browser stdlib complete" from this slice.

## Current inventory

Observed current checkout shape:

- `stdlib/*.tl`: 33 declaration files.
- `src/stdlib/*.rs` top-level modules excluding `mod.rs`: 27.
- `docs/api/stdlib-*.html`: 33 API docs pages.
- `docs/generated`: absent.
- `docs/reference/generated`: absent.
- `tests/stdlib*.rs`: 6 test files.
- Missing BLK-010 gate files:
  - `scripts/generate_stdlib_surface_manifest.py`
  - `schemas/tallow/stdlib-surface-manifest.schema.json`
  - `artifacts/phase2/stdlib_surface_manifest.json`
  - `docs/architecture/stdlib-surface-manifest.md`

Declaration files without same-name top-level Rust stdlib module:

```text
agent,browser,cli,cloud,config,db,detection,iot,legal,mime,otel,pec,safety,test
```

Rust stdlib modules without same-name `.tl` declaration file:

```text
copy,copy_engine,docs,filter,io_backend,mesh,path_util,transfer_net
```

High-drift declaration counts worth gating/classifying:

```text
browser: fn=198 struct=132 enum=0
crypto: fn=100 struct=67 enum=0
net: fn=51 struct=17 enum=0
transfer: fn=0 struct=91 enum=0
http: fn=5 struct=3 enum=0
html: fn=17 struct=2 enum=0
json: fn=11 struct=0 enum=1
env: fn=16 struct=0 enum=0
fs: fn=21 struct=1 enum=0
process: fn=9 struct=2 enum=0
time: fn=21 struct=2 enum=0
```

## Drift findings by first-pass module

### HTTP

Evidence:

- `stdlib/http.tl` declares 5 functions/methods: `text`, `json`, `get`, `post`, `listen`.
- `src/stdlib/http.rs` dispatch strings include `get`, `post`, `put`, `delete`, `listen`, `Client`, `Server`, `server`.
- `docs/api/stdlib-http.html` has only 3 anchors: `Response`, `Client`, `Server`.

Drift:

- Declared-only relative to Rust dispatch extraction: `text`, `json`.
- Runtime-only relative to `.tl` declarations: `put`, `delete`, `Client`, `Server`, `server`.
- Docs omit actual routed functions such as `http.get/post/put/delete/listen/server`.
- Global `fetch` must remain a separate `global.fetch` row; it must not be collapsed into `http.get`.

Manifest status recommendation:

- `http.get/post/put/delete`: `implemented` with `runtime_paths: ["native-real"]`, but `drift` if declaration/doc alignment is considered.
- `http.listen/server`: local/native route, lower scraper criticality unless used by tests.
- `Response.text/json`: `unknown` or `drift` until method route and signature are proven.

### HTML

Evidence:

- `stdlib/html.tl` declares 17 function/method lines.
- `src/stdlib/html.rs` top-level dispatch extraction sees only `parse` before method dispatch.
- `src/stdlib/mod.rs` routes receiver types `HtmlDocument` and `HtmlElement`.
- `docs/api/stdlib-html.html` has 4 anchors: `Document`, `Element`, `parse`, `parse_bytes`.
- `src/interp.rs` has `HtmlParser.parse` and `HtmlParser.links` static/interpreter routes.

Drift:

- Declared type names `Document`/`Element` differ from runtime receiver names `HtmlDocument`/`HtmlElement`.
- `parse_bytes`, `select`, `select_one`, `title`, `links`, `text`, `attr`, `has_attr`, `inner_html`, etc. require method-level classification instead of being assumed from `.tl`.
- `HtmlParser.*` is scraper-relevant but belongs to browser/interpreter surface, not `html.*`.

Manifest status recommendation:

- `html.parse`: `implemented`, `native-real`.
- `HtmlDocument.*` and `HtmlElement.*`: method rows with exact receiver names and evidence.
- `html.parse_bytes` and declared docs-only methods: `declared-only` or `unknown` until runtime proof.
- `HtmlParser.parse/links/meta`: separate `browser` or `global-browser-helper` rows, likely `native-simulated`/utility, not live CDP.

### JSON

Evidence:

- `stdlib/json.tl` declares `parse<T>`, `parse_value`, `to_json<T>`, `to_json_pretty<T>`, and `JsonValue` methods.
- `src/stdlib/json.rs` dispatch extraction sees `parse`, `decode`, `stringify`, `encode`, `to_string`; comments indicate several fall through to inline interpreter.
- `docs/api/stdlib-json.html` anchors: `JsonValue`, `parse`, `parse_value`, `to_json`, `to_json_pretty`.
- `tests/stdlib_json.rs` exercises actual runtime routes including `json.to_string`, `json.stringify`, `json.encode`, and `json.parse`.

Drift:

- Runtime/test-only relative to `.tl`: `decode`, `stringify`, `encode`, `to_string`.
- Declared/docs-only relative to runtime/test truth: `parse_value`, `to_json`, `to_json_pretty`, `JsonValue.*`.

Manifest status recommendation:

- `json.to_string`: `implemented`, `native-real`.
- `json.parse/decode/stringify/encode`: `implemented` or `partial` with `runtime_paths: ["inline"]` if generator confirms stdlib dispatch falls through.
- `JsonValue.*`, `parse_value`, `to_json`, `to_json_pretty`: `declared-only`/`unknown`.

### Env

Evidence:

- `stdlib/env.tl` declares 16 functions.
- `src/stdlib/env.rs` dispatch extraction sees 11: `get`, `cwd`, `home`, `args`, `home_dir`, `config_dir`, `data_dir`, `temp_dir`, `cache_dir`, `set`, `all`.
- `docs/api/stdlib-env.html` has 16 anchors matching declaration breadth.

Drift:

- Declared/docs-only relative to dispatch: `get_or`, `require`, `remove`, `has`, `exe_path`.
- Some functions may be native or inline depending on stdlib fallthrough; manifest must record the actual path.

Manifest status recommendation:

- Gate `env.get/cwd/home/args/home_dir/config_dir/data_dir/temp_dir/cache_dir/set/all`.
- Mark `get_or/require/remove/has/exe_path` as `declared-only` unless generator finds real routes.

### FS

Evidence:

- `stdlib/fs.tl` declares 21 function lines and `FileInfo`.
- `src/stdlib/fs.rs` dispatch extraction sees 22 strings including `exists`, `is_file`, `is_dir`, `read`, `write`, `append`, `copy`, `mkdir`, `delete`, `remove`, `list_dir`, `readdir`, `read_file`, `write_file`, `rename`, `stat`, `temp_file`, `watch`, `watch_poll`, `watch_stop`, `read_file_async`, `write_file_async`.
- `docs/api/stdlib-fs.html` has 22 anchors, but names follow declaration/doc shape rather than exact runtime shape.
- `tests/stdlib_fs.rs` and `tests/stdlib_dispatch.rs` provide useful but incomplete proof.

Drift:

- Declared-only relative to dispatch extraction: `read_bytes`, `write_bytes`, `append_file`, `create_file`, `delete_file`, `remove_dir`, `remove_dir_all`, `file_size`, `read_lines`, `temp_dir`.
- Runtime-only relative to declarations: `read`, `write`, `append`, `delete`, `remove`, `readdir`, `watch`, `watch_poll`, `watch_stop`, `read_file_async`, `write_file_async`.
- Bare/global `read_file` and `write_file` must be separate manifest rows if still present in interpreter/examples.

Manifest status recommendation:

- Gate `fs.read_file/write_file/exists/is_file/is_dir/read/write/append/copy/mkdir/delete/remove/list_dir/readdir/rename/stat/temp_file`.
- Treat watch/async rows as non-scraper-critical unless current consumers require them.
- Track `FileInfo` field-shape drift explicitly.

### Process

Evidence:

- `stdlib/process.tl` declares 9 function/method lines and `Output`/`Process` structs.
- `src/stdlib/process.rs` dispatch extraction sees `exec`, `run`, `spawn`, `exit`, `pid`.
- `docs/api/stdlib-process.html` has 7 anchors including duplicate `exec`, `Output`, `spawn`, `Process`, `exit`, `pid`.

Drift:

- Declared-only relative to dispatch extraction: `success`, `wait`, `kill`, `is_running`.
- Runtime-only relative to declarations: `run`.
- Method support may exist via `ChildProcess` receiver, which differs from declared `Process`.

Manifest status recommendation:

- Gate `process.exec/run/spawn/pid/exit`.
- Add receiver rows for `ChildProcess.wait/kill` if generator confirms method dispatch.
- Mark declared `Process.is_running` and struct-shape mismatches as `declared-only`/`drift`.

### Time

Evidence:

- `stdlib/time.tl` declares 21 function/method lines and `Timestamp`/`Duration` structs.
- `src/stdlib/time.rs` dispatch extraction sees `now`, `sleep`, `parse`, `format`, `monotonic`.
- `docs/api/stdlib-time.html` has 8 anchors: `now`, `monotonic`, `sleep`, `Timestamp`, `Duration`, `impl:i64`, `parse_iso`, `measure`.
- `tests/stdlib_time_log.rs` exercises time/log behavior but is not full declaration conformance.

Drift:

- Declared-only relative to dispatch extraction: duration constructors/extensions and timestamp methods including `nanoseconds`, `microseconds`, `milliseconds`, `seconds`, `minutes`, `hours`, `days`, `to_iso`, `unix`, `unix_ms`, etc.
- Runtime-only relative to declarations: `parse`.
- Declaration/docs say `parse_iso`, runtime/test shape uses `time.parse`.

Manifest status recommendation:

- Gate `time.now/sleep/parse/format/monotonic`.
- Mark `Timestamp.*`, `Duration.*`, `parse_iso`, `measure` as `declared-only`/`unknown` until proven.

### Browser

Evidence:

- `stdlib/browser.tl`: 198 function declarations and 132 struct declarations.
- No same-name top-level `src/stdlib/browser.rs` module exists.
- `src/stdlib/mod.rs` has no `"browser" => ...` dispatch route.
- `docs/api/stdlib-browser.html` has 0 anchors.
- `src/interp.rs` contains `Browser.launch`, 47 occurrences of `BrowserObject`, `HtmlParser.parse`, `HtmlParser.links`, `StructuredData.extract`, and static fallback/sentinel patterns such as `Dialog.on_alert`, `Keyboard.press`, `Mouse.click`.
- `src/interp.rs` comments around the Dialog/Keyboard/Mouse/Page extras explicitly say those are fallback stubs for programs without a live browser connection and that real CDP commands route through live `BrowserObject(Page)` methods.

Drift:

- Browser declarations, docs, runtime live object methods, interpreter static helpers, and codegen/browser modules are not represented by one canonical facade.
- Static `Dialog.*`, `Keyboard.*`, `Mouse.*`, and similar routes must not be counted as live browser support.
- BLK-011 remains a separate browser facade blocker; the BLK-010 manifest can classify browser rows but should not implement the facade.

Manifest status recommendation:

- `Browser.launch` and live `BrowserObject` methods: `native-real` only when evidence routes through `BrowserObject`/`src/browser` live CDP path.
- `HtmlParser.*`/`StructuredData.extract`: likely `native-simulated` or utility parser/extractor rows.
- Static fallback helpers: `sentinel`.
- Most `stdlib/browser.tl` rows: `declared-only`/`unknown`, with `phase_owner: "phase3-browser-facade"` and blockers `BLK-010`, `BLK-011`.

## Exact minimal manifest file format

Canonical artifact path for Phase 2:

```text
artifacts/phase2/stdlib_surface_manifest.json
```

Canonical schema path:

```text
schemas/tallow/stdlib-surface-manifest.schema.json
```

Canonical generator path:

```text
scripts/generate_stdlib_surface_manifest.py
```

Top-level JSON object:

```json
{
  "manifest_version": 1,
  "generated_at": "2026-06-12T00:00:00Z",
  "repo": {
    "root": "/mnt/Personal/Nixe",
    "revision": "<git-sha-or-unknown>",
    "dirty": true
  },
  "generator": {
    "name": "generate_stdlib_surface_manifest.py",
    "version": 1,
    "mode": "static-regex-v1",
    "warnings": []
  },
  "source_roots": {
    "stdlib_declarations": "stdlib/*.tl",
    "rust_stdlib": "src/stdlib/**/*.rs",
    "interpreter": "src/interp.rs",
    "docs_api": "docs/api/stdlib-*.html",
    "docs_generated": "docs/generated",
    "tests": "tests/stdlib*.rs",
    "examples": "examples/**/*.tl"
  },
  "policy": {
    "first_pass_modules": ["http", "html", "json", "env", "fs", "process", "time", "browser"],
    "scraper_critical_modules": ["http", "html", "json", "env", "fs", "process", "time", "browser"],
    "non_live_default": true,
    "external_network_allowed": false,
    "live_browser_allowed": false
  },
  "entries": []
}
```

Required entry object shape:

```json
{
  "id": "stdlib.json.to_string",
  "module": "json",
  "symbol": "to_string",
  "qualified_name": "json.to_string",
  "kind": "function",
  "receiver": null,
  "signature_declared": null,
  "signature_runtime": "json.to_string(value: Value) -> String",
  "declared_in": [],
  "routed_in": [
    {
      "path": "src/stdlib/json.rs",
      "line_start": 14,
      "line_end": 18,
      "note": "dispatch handles json.to_string"
    }
  ],
  "interpreter_match": [],
  "docs": {
    "documented": false,
    "paths": []
  },
  "tests": [
    {
      "path": "tests/stdlib_json.rs",
      "name": "test_json_to_string_map",
      "command": "cargo test --locked --test stdlib_json -- --nocapture",
      "required_for_gate": true
    }
  ],
  "examples": [],
  "runtime_paths": ["native-real"],
  "status": "implemented",
  "scraper_critical": true,
  "phase_owner": "phase2-stdlib-manifest",
  "blockers": ["BLK-010"],
  "aliases": [],
  "notes": "Runtime-supported/tested function is not declared in stdlib/json.tl."
}
```

Required enums:

```text
kind:
  module | function | method | constructor | struct | enum | field | codegen-ffi | global-builtin

runtime_paths:
  native-real       Rust/native implementation performs real local/runtime work, or a live BrowserObject route.
  native-simulated  Deterministic/basic utility implementation, not a complete live integration.
  inline            Implemented by legacy `src/interp.rs` match/fallthrough behavior.
  sentinel          Placeholder/no-op/fallback helper, not proof of live capability.
  declared-only     Present in `.tl` and/or docs, no runtime route found.
  unknown           Evidence is ambiguous and needs targeted proof.

status:
  implemented
  partial
  drift
  declared-only
  deprecated-or-legacy
  unknown
```

Important format rules:

- `id` must be stable and unique, e.g. `stdlib.fs.read_file`, `stdlib.HtmlDocument.select`, `global.fetch`, `browser.BrowserObject.Page.goto`.
- Keep module-qualified stdlib calls separate from globals: `global.fetch`, `global.read_file`, and `global.write_file` are not `http.*` or `fs.*`.
- Keep aliases explicit; do not erase them. Example: `json.stringify` and `json.encode` may share evidence, but should have separate rows or explicit alias rows.
- Keep declared receiver names and runtime receiver names visible. Example: declared `Document.select` vs runtime `HtmlDocument.select` should not silently merge.
- Browser rows must distinguish live `BrowserObject` routes from static/sentinel fallback helpers.
- The manifest is evidence, not marketing. Broad capability docs are not executable support unless backed by manifest rows.

## Minimal generator plan

Implement `scripts/generate_stdlib_surface_manifest.py` as a static, deterministic Python script. Avoid a full Tallow parser in v1.

Inputs:

- default repo root: current working directory;
- default output: `artifacts/phase2/stdlib_surface_manifest.json`;
- optional `--check` mode: generate in memory and compare existing artifact;
- optional `--fail-on-critical-drift`: exit non-zero if first-pass scraper-critical rows are missing or unclassified.

Static extraction passes:

1. `stdlib/*.tl`
   - regex top-level `fn`, `struct`, `enum`;
   - capture exact signature line and line number;
   - detect impl/method context if practical, otherwise mark receiver as `unknown-declared-receiver`.

2. `src/stdlib/mod.rs`
   - extract module and receiver dispatch routes;
   - record absent `browser` route as a manifest warning.

3. `src/stdlib/**/*.rs`
   - extract `dispatch(function: ...)` string arms;
   - extract `dispatch_method(...)` receiver/method arms;
   - treat `return None`/fallthrough comments as possible `inline` evidence, not native implementation.

4. `src/interp.rs`
   - extract dotted string match arms;
   - record the stdlib dispatch hook;
   - classify known browser helpers:
     - `Browser.launch` and live `BrowserObject` methods as candidate `native-real` only with live-object evidence;
     - `Dialog.*`, `Keyboard.*`, `Mouse.*`, static `Page.*` helpers as `sentinel` unless live-object routed;
     - `HtmlParser.*`, `StructuredData.*` as utility/simulated unless proven otherwise.

5. `docs/api/stdlib-*.html`
   - extract anchors `fn-*`, `struct-*`, `enum-*`, etc.;
   - create docs-only rows if docs declare APIs absent from declarations/runtime;
   - record `docs/generated` and `docs/reference/generated` absence in top-level warnings.

6. `tests/stdlib*.rs`
   - scan test function names and API string snippets;
   - attach test evidence only; do not infer total conformance from test existence.

7. Examples, optional in v1
   - scan selected `examples/**/*.tl` for usage evidence;
   - examples can make APIs scraper-critical but should not be treated as runtime proof.

Classifier rules:

- If a `.tl` declaration exists and no runtime/doc/test route is found: `status: declared-only`, `runtime_paths: ["declared-only"]`.
- If runtime route exists but declaration or docs disagree on symbol/receiver/signature: `status: drift` or `partial` with exact notes.
- If implementation falls through from `src/stdlib/*.rs` to `src/interp.rs`: prefer `runtime_paths: ["inline"]` unless native work is actually performed before fallthrough.
- If a browser helper is static/fallback/no-op: `runtime_paths: ["sentinel"]`, never `native-real`.
- If evidence is ambiguous: `status: unknown`, `runtime_paths: ["unknown"]`; do not invent support.

## Minimal validation/gate plan

Add either:

- preferred: extend `scripts/validate_tallow_contracts.py` to validate the stdlib manifest when present; or
- acceptable: create `scripts/validate_stdlib_surface_manifest.py` and call it from the Phase 2 gate.

V1 hard-fail rules:

1. Manifest JSON is malformed.
2. Manifest fails `schemas/tallow/stdlib-surface-manifest.schema.json`.
3. Missing entry for any first-pass scraper-critical API seed:
   - HTTP/fetch: `global.fetch`, `http.get`, `http.post`, `http.put`, `http.delete`, `http.listen`.
   - HTML/parser: `html.parse`, runtime `HtmlDocument`/`HtmlElement` method rows found by generator, `HtmlParser.parse`, `HtmlParser.links`.
   - JSON: `json.parse`, `json.decode`, `json.stringify`, `json.encode`, `json.to_string`.
   - Env: `env.get`, `env.cwd`, `env.home`, `env.args`, `env.home_dir`, `env.config_dir`, `env.data_dir`, `env.temp_dir`, `env.cache_dir`, `env.set`, `env.all`.
   - FS: `fs.read_file`, `fs.write_file`, `fs.exists`, `fs.is_file`, `fs.is_dir`, `fs.read`, `fs.write`, `fs.append`, `fs.copy`, `fs.mkdir`, `fs.delete`, `fs.remove`, `fs.list_dir`, `fs.readdir`, `fs.rename`, `fs.stat`, `fs.temp_file`.
   - Process: `process.exec`, `process.run`, `process.spawn`, `process.pid`, `process.exit`, discovered `ChildProcess.wait`, discovered `ChildProcess.kill`.
   - Time: `time.now`, `time.sleep`, `time.parse`, `time.format`, `time.monotonic`.
   - Browser: `Browser.launch`, discovered live `BrowserObject` methods, `HtmlParser.*`, and discovered sentinel helpers as classified sentinel rows.
4. Any first-pass `docs/api/stdlib-*.html` anchor is absent from the manifest.
5. Any browser row is marked `native-real` without live `BrowserObject`/`src/browser` evidence.
6. Any scraper-critical row has only `unknown` without an explicit blocker note.

V1 warning-only rules:

- Declared-only rows outside first-pass modules.
- Large aspirational modules such as `crypto`, `net`, `transfer`, `agent`, `cloud`, `iot`, etc.
- Browser rows assigned to `phase_owner: "phase3-browser-facade"`.
- Missing examples evidence.
- Docs capability claims not yet tied to manifest rows.

Recommended gate commands after implementation:

```bash
python3 scripts/generate_stdlib_surface_manifest.py --output artifacts/phase2/stdlib_surface_manifest.json
python3 -m json.tool artifacts/phase2/stdlib_surface_manifest.json >/dev/null
python3 scripts/validate_stdlib_surface_manifest.py artifacts/phase2/stdlib_surface_manifest.json
python3 scripts/validate_tallow_contracts.py --report-path artifacts/phase2/contract_validation_report.json
cargo test --locked --test stdlib_dispatch -- --nocapture
cargo test --locked --test stdlib_json -- --nocapture
cargo test --locked --test stdlib_fs -- --nocapture
cargo test --locked --test stdlib_math_env -- --nocapture
cargo test --locked --test stdlib_rand -- --nocapture
cargo test --locked --test stdlib_time_log -- --nocapture
```

Do not include live external network or live browser launch in the default Phase 2 gate. Those can be opt-in tests only.

## Phase 2 closure feasibility

Current state: not closable.

Reason: the required manifest/schema/generator/artifact do not exist, and the inspected source/docs/tests show active drift rather than synchronized truth.

Feasible immediate serial slice:

1. Add `schemas/tallow/stdlib-surface-manifest.schema.json`.
2. Add `scripts/generate_stdlib_surface_manifest.py`.
3. Generate `artifacts/phase2/stdlib_surface_manifest.json`.
4. Add validator or integrate schema validation into `scripts/validate_tallow_contracts.py`.
5. Run the non-live gate commands above.
6. Update shared status docs serially to say only that BLK-010 is manifest-gated/classified for first-pass scraper-critical APIs.

This would be a legitimate Phase 2 closure slice for the governance/gate portion of BLK-010. It would not close:

- full stdlib parity;
- browser facade / BLK-011;
- generated API docs correctness for all modules;
- live browser support;
- external HTTP/network production readiness;
- all declared-only modules.

## Commands run and exact outputs

### Inventory and missing gate files

Command:

```bash
python3 - <<'PY'
from pathlib import Path
import re
root=Path('/mnt/Personal/Nixe')
print('root', root)
stdlib=sorted((root/'stdlib').glob('*.tl'))
rust_top=sorted(p for p in (root/'src'/'stdlib').glob('*.rs') if p.name!='mod.rs')
docs_generated=root/'docs'/'generated'
docs_ref_generated=root/'docs'/'reference'/'generated'
docs_api=sorted((root/'docs'/'api').glob('stdlib-*.html')) if (root/'docs'/'api').exists() else []
tests=sorted((root/'tests').glob('stdlib*.rs'))
print('stdlib_tl_count', len(stdlib), ','.join(p.stem for p in stdlib))
print('rust_stdlib_top_rs_count', len(rust_top), ','.join(p.stem for p in rust_top))
print('docs_generated_exists', docs_generated.exists())
print('docs_reference_generated_exists', docs_ref_generated.exists())
print('docs_api_stdlib_html_count', len(docs_api))
print('tests_stdlib_rs_count', len(tests), ','.join(p.name for p in tests))
tl_names={p.stem for p in stdlib}
rs_names={p.stem for p in rust_top}
print('tl_without_top_rust', ','.join(sorted(tl_names-rs_names)) or '(none)')
print('rust_without_tl', ','.join(sorted(rs_names-tl_names)) or '(none)')
for p in [root/'scripts'/'generate_stdlib_surface_manifest.py', root/'schemas'/'tallow'/'stdlib-surface-manifest.schema.json', root/'artifacts'/'phase2'/'stdlib_surface_manifest.json', root/'docs'/'architecture'/'stdlib-surface-manifest.md']:
    print('path_exists', p.relative_to(root), p.exists())
fn_re=re.compile(r'^\s*fn\s+([A-Za-z_][A-Za-z0-9_]*(?:<[^>]+>)?)\s*\(')
struct_re=re.compile(r'^\s*struct\s+([A-Za-z_][A-Za-z0-9_]*)\b')
enum_re=re.compile(r'^\s*enum\s+([A-Za-z_][A-Za-z0-9_]*)\b')
print('selected_declaration_counts')
for m in ['agent','browser','crypto','env','fs','html','http','json','log','math','net','process','rand','regex','time','transfer','url']:
    p=root/'stdlib'/f'{m}.tl'
    if p.exists():
        lines=p.read_text(errors='ignore').splitlines()
        f=sum(1 for line in lines if fn_re.match(line))
        s=sum(1 for line in lines if struct_re.match(line))
        e=sum(1 for line in lines if enum_re.match(line))
        print(f'  {m}: fn={f} struct={s} enum={e}')
PY
```

Output:

```text
root /mnt/Personal/Nixe
stdlib_tl_count 33 agent,browser,cli,cloud,compress,config,crypto,db,detection,env,forensics,fs,html,http,iot,json,legal,log,math,mime,net,osint,otel,pec,process,rand,regex,safety,sync,test,time,transfer,url
rust_stdlib_top_rs_count 27 compress,copy,copy_engine,crypto,docs,env,filter,forensics,fs,html,http,io_backend,json,log,math,mesh,net,osint,path_util,process,rand,regex,sync,time,transfer,transfer_net,url
docs_generated_exists False
docs_reference_generated_exists False
docs_api_stdlib_html_count 33
tests_stdlib_rs_count 6 stdlib_dispatch.rs,stdlib_fs.rs,stdlib_json.rs,stdlib_math_env.rs,stdlib_rand.rs,stdlib_time_log.rs
tl_without_top_rust agent,browser,cli,cloud,config,db,detection,iot,legal,mime,otel,pec,safety,test
rust_without_tl copy,copy_engine,docs,filter,io_backend,mesh,path_util,transfer_net
path_exists scripts/generate_stdlib_surface_manifest.py False
path_exists schemas/tallow/stdlib-surface-manifest.schema.json False
path_exists artifacts/phase2/stdlib_surface_manifest.json False
path_exists docs/architecture/stdlib-surface-manifest.md False
selected_declaration_counts
  agent: fn=11 struct=14 enum=1
  browser: fn=198 struct=132 enum=0
  crypto: fn=100 struct=67 enum=0
  env: fn=16 struct=0 enum=0
  fs: fn=21 struct=1 enum=0
  html: fn=17 struct=2 enum=0
  http: fn=5 struct=3 enum=0
  json: fn=11 struct=0 enum=1
  log: fn=12 struct=0 enum=2
  math: fn=31 struct=0 enum=0
  net: fn=51 struct=17 enum=0
  process: fn=9 struct=2 enum=0
  rand: fn=10 struct=0 enum=0
  regex: fn=8 struct=2 enum=0
  time: fn=21 struct=2 enum=0
  transfer: fn=0 struct=91 enum=0
  url: fn=12 struct=1 enum=0
```

### Selected declaration/runtime/docs/tests drift

Command:

```bash
python3 - <<'PY'
from pathlib import Path
import re
root=Path('/mnt/Personal/Nixe')
mods=['http','html','json','env','fs','process','time','log','math','rand','regex','url']
fn_re=re.compile(r'^\s*fn\s+([A-Za-z_][A-Za-z0-9_]*(?:<[^>]+>)?)\s*\(')
print('declared_vs_rust_dispatch_selected')
for m in mods:
    tl=root/'stdlib'/f'{m}.tl'
    rs=root/'src'/'stdlib'/f'{m}.rs'
    decl=[]
    if tl.exists():
        for line in tl.read_text(errors='ignore').splitlines():
            mm=fn_re.match(line)
            if mm:
                decl.append(mm.group(1).split('<')[0])
    text=rs.read_text(errors='ignore') if rs.exists() else ''
    section=text.split('pub fn dispatch_method')[0]
    strings=re.findall(r'"([A-Za-z_][A-Za-z0-9_]*(?:\.[A-Za-z_][A-Za-z0-9_]*)?)"', section)
    skip={'String','Bool','Int','Float','Struct','Array','Map','Nil','Ok','Err','GET','POST','PUT','DELETE','UTC','%Y','%m','%d','true','false'}
    disp=[]
    for s in strings:
        if s not in skip and not s.startswith('__') and s not in disp:
            disp.append(s)
    only_decl=[d for d in decl if d not in disp]
    only_disp=[d for d in disp if d not in decl]
    print(f'{m}: declared={len(decl)} dispatch={len(disp)} only_decl={only_decl[:10]}{"..." if len(only_decl)>10 else ""} only_dispatch={only_disp[:10]}{"..." if len(only_disp)>10 else ""}')
print('stdlib_mod_routes')
mod_text=(root/'src'/'stdlib'/'mod.rs').read_text(errors='ignore')
routes=re.findall(r'^\s*"([A-Za-z_][A-Za-z0-9_]*)"\s*=>\s*([A-Za-z_][A-Za-z0-9_:]*)::dispatch', mod_text, re.M)
print('  count', len(routes))
print('  modules', ','.join(name for name,_ in routes))
print('  contains_browser_route', '"browser"' in mod_text)
interp=(root/'src'/'interp.rs').read_text(errors='ignore')
patterns=['crate::stdlib::dispatch(module, function','"Browser.launch"','"HtmlParser.parse"','"HtmlParser.links"','"StructuredData.extract"','"Dialog.on_alert"','"Keyboard.press"','"Mouse.click"','"Page.goto"','BrowserObject','call_browser_method']
print('interp_pattern_counts')
for pat in patterns:
    print(f'  {pat}: {interp.count(pat)}')
print('docs_anchor_counts')
for m in ['http','html','json','browser','env','fs','process','time']:
    p=root/'docs'/'api'/f'stdlib-{m}.html'
    if not p.exists():
        print(f'  {m}: missing')
        continue
    text=p.read_text(errors='ignore')
    anchors=re.findall(r'id="(fn|struct|enum|trait|const|type|impl)-([^"]+)"', text)
    preview=', '.join(a+':'+b for a,b in anchors[:8])
    if len(anchors)>8: preview+=' ...'
    print(f'  {m}: {len(anchors)} ({preview})')
print('test_function_inventory')
for p in sorted((root/'tests').glob('stdlib*.rs')):
    names=re.findall(r'^\s*fn\s+([A-Za-z0-9_]+)\s*\(', p.read_text(errors='ignore'), re.M)
    shown=', '.join(names[:10]) + (' ...' if len(names)>10 else '')
    print(f'  {p.name}: {len(names)} fn: {shown}')
PY
```

Output:

```text
declared_vs_rust_dispatch_selected
http: declared=5 dispatch=8 only_decl=['text', 'json'] only_dispatch=['put', 'delete', 'Client', 'Server', 'server']
html: declared=17 dispatch=1 only_decl=['parse_bytes', 'select', 'select_one', 'title', 'links', 'text', 'text', 'attr', 'has_attr', 'inner_html']... only_dispatch=[]
json: declared=11 dispatch=5 only_decl=['parse_value', 'to_json', 'to_json_pretty', 'get', 'at', 'as_string', 'as_number', 'as_bool', 'is_null', 'len'] only_dispatch=['decode', 'stringify', 'encode', 'to_string']
env: declared=16 dispatch=11 only_decl=['get_or', 'require', 'remove', 'has', 'exe_path'] only_dispatch=[]
fs: declared=21 dispatch=22 only_decl=['read_bytes', 'write_bytes', 'append_file', 'create_file', 'delete_file', 'remove_dir', 'remove_dir_all', 'file_size', 'read_lines', 'temp_dir'] only_dispatch=['read', 'write', 'append', 'delete', 'remove', 'readdir', 'watch', 'watch_poll', 'watch_stop', 'read_file_async']...
process: declared=9 dispatch=5 only_decl=['success', 'wait', 'kill', 'is_running'] only_dispatch=['run']
time: declared=21 dispatch=5 only_decl=['nanoseconds', 'microseconds', 'milliseconds', 'seconds', 'minutes', 'hours', 'days', 'to_iso', 'unix', 'unix_ms']... only_dispatch=['parse']
log: declared=12 dispatch=5 only_decl=['set_level', 'set_format', 'set_output'] only_dispatch=[]
math: declared=31 dispatch=22 only_decl=['clamp', 'asin', 'acos', 'atan', 'atan2', 'cbrt', 'exp', 'ln', 'trunc', 'abs_i']... only_dispatch=['log', 'pi', 'e', 'math.tan', 'math.log2', 'math.log10', 'tau', 'infinity', 'nan']
rand: declared=10 dispatch=5 only_decl=['i64', 'f64', 'shuffle', 'choice', 'sample'] only_dispatch=[]
regex: declared=8 dispatch=4 only_decl=['compile', 'find_all', 'replace_all', 'split', 'captures'] only_dispatch=['new']
url: declared=12 dispatch=3 only_decl=['to_string', 'query_params', 'param', 'with_path', 'with_param', 'domain', 'is_secure', 'join', 'encode_query'] only_dispatch=[]
stdlib_mod_routes
  count 47
  modules compress,copy,crypto,docs,env,filter,forensics,fs,html,http,json,log,math,mesh,MeshNode,net,osint,process,rand,regex,time,transfer,transfer_net,QuicTransfer,url,sync,FileInfo,FsWatcher,HtmlDocument,HtmlElement,Regex,HttpListener,ChildProcess,GrpcServer,GrpcClient,QuicStream,WebSocket,PacketCapture,TorPool,ProxyChain,Tunnel,OnionAddr,TrafficShape,Transport,TcpServer,UdpServer,TcpConnection
  contains_browser_route False
interp_pattern_counts
  crate::stdlib::dispatch(module, function: 1
  "Browser.launch": 1
  "HtmlParser.parse": 1
  "HtmlParser.links": 1
  "StructuredData.extract": 1
  "Dialog.on_alert": 1
  "Keyboard.press": 1
  "Mouse.click": 1
  "Page.goto": 0
  BrowserObject: 47
  call_browser_method: 0
docs_anchor_counts
  http: 3 (struct:Response, struct:Client, struct:Server)
  html: 4 (struct:Document, struct:Element, fn:parse, fn:parse_bytes)
  json: 5 (enum:JsonValue, fn:parse, fn:parse_value, fn:to_json, fn:to_json_pretty)
  browser: 0 ()
  env: 16 (fn:get, fn:get_or, fn:require, fn:set, fn:remove, fn:all, fn:has, fn:cwd ...)
  fs: 22 (fn:read_file, fn:read_bytes, fn:write_file, fn:write_bytes, fn:append_file, fn:create_file, fn:delete_file, fn:exists ...)
  process: 7 (fn:exec, fn:exec, struct:Output, fn:spawn, struct:Process, fn:exit, fn:pid)
  time: 8 (fn:now, fn:monotonic, fn:sleep, struct:Timestamp, struct:Duration, impl:i64, fn:parse_iso, fn:measure)
test_function_inventory
  stdlib_dispatch.rs: 34 fn: run_interp, run_interp_output, run_privacy_pass, run_legal_pass, stdlib_dispatch_fs_read_file_routes_through_stdlib, main, stdlib_dispatch_fs_write_file_works, main, stdlib_dispatch_math_tan_now_works, main ...
  stdlib_fs.rs: 14 fn: run_output, test_dir, cleanup, test_fs_read_file, test_fs_read_file_nonexistent, test_fs_write_file_creates_parents, test_fs_rename, test_fs_stat, test_fs_stat_directory, test_fs_stat_modified_at ...
  stdlib_json.rs: 12 fn: run_output, test_json_to_string_map, test_json_to_string_array, test_json_to_string_nested, test_json_to_string_nil, test_json_to_string_string, test_json_stringify_still_works, test_json_encode_still_works, test_json_round_trip, test_json_parse_array_indexing ...
  stdlib_math_env.rs: 20 fn: run_output, run_ok, test_math_tan_zero, test_math_tan_int_arg, test_math_round_up, test_math_round_down, test_math_round_negative, test_math_round_int_passthrough, test_math_log2, test_math_log10 ...
  stdlib_rand.rs: 11 fn: run_output, test_rand_bytes, test_rand_bytes_different_each_call, test_rand_u64, test_rand_range, test_rand_range_error_on_invalid, test_rand_uuid, test_rand_token, test_url_parse, test_url_encode ...
  stdlib_time_log.rs: 11 fn: run_interp_output, test_time_now_millis, test_time_sleep, test_time_parse, test_time_parse_space_format, test_time_format, test_time_format_full, test_time_roundtrip, test_log_info_structured, test_log_levels ...
```

## Issues encountered

- No `docs/generated` directory is present, so this audit used `docs/api/stdlib-*.html` as the available generated/API docs surface.
- Existing tests were inventoried statically; I did not run the Rust test suite because this task was an audit/proposal and the manifest gate files do not yet exist.
- The repository is known to be dirty from the Phase 2 sweep context; I did not inspect or modify unrelated files.
