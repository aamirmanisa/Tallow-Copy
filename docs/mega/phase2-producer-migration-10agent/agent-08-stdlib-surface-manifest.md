Summary

BLK-010 remains open and should be handled by a conservative, static stdlib surface manifest generator before any browser facade or broad stdlib refactor. The Phase 2 Task 4 plan is correctly scoped: create `scripts/generate_stdlib_surface_manifest.py`, `schemas/tallow/stdlib-surface-manifest.schema.json`, and a validation-time artifact at `artifacts/phase2/stdlib_surface_manifest.json`; start with known-file regex/static parsing, not a full Tallow parser.

Recommended generator scope for the first serial edit:

- Parse all 33 `stdlib/*.tl` declaration files so omissions are visible.
- Classify and gate only the Task 4 first-pass modules: `http`, `html`, `json`, `env`, `fs`, `process`, `time`, `browser`.
- Include low-risk, already-tested adjacent modules in the manifest as non-gating rows where simple evidence exists: `log`, `math`, `rand`, `regex`, `url`.
- Emit non-gating placeholder rows for declaration-only modules with no top-level Rust stdlib module: `agent`, `cli`, `cloud`, `config`, `db`, `detection`, `iot`, `legal`, `mime`, `otel`, `pec`, `safety`, `test`.
- Do not count browser static fallback/sentinel functions as live browser support. Separate `BrowserObject` live method dispatch from static `Dialog.*`, `Keyboard.*`, `Mouse.*`, `Page.*` sentinel/fallback routes.
- Keep global/bare built-ins separate from module stdlib calls: e.g. `fetch`, `read_file`, `write_file` must not be merged into `http.*` or `fs.*` rows.

Recommended minimum schema:

- Top-level fields:
  - `manifest_version`: integer, start at `1`.
  - `generated_at`: ISO-8601 string.
  - `repo_revision`: git sha if cleanly available, plus dirty marker.
  - `generator`: object with `name`, `version`, `source_files_scanned`, `warnings`.
  - `source_roots`: object for `stdlib_declarations`, `rust_stdlib`, `interpreter`, `docs`, `tests`, `examples`.
  - `entries`: array of API rows.
- Entry fields:
  - `id`: stable string, e.g. `stdlib.json.to_string` or `global.fetch`.
  - `module`: logical namespace, including `global`.
  - `symbol`: function/method/type/field name.
  - `kind`: enum `function|method|constructor|struct|enum|field|module|codegen-ffi`.
  - `receiver`: nullable string for methods, preserving declared and runtime receiver names.
  - `signature_declared`: nullable exact declaration text.
  - `signature_runtime`: nullable observed runtime shape.
  - `declared_in`: evidence array `{path,line_start,line_end,note}`.
  - `routed_in`: evidence array for `src/stdlib/*.rs` and `src/stdlib/mod.rs`.
  - `interpreter_match`: evidence array for inline/sentinel/live paths in `src/interp.rs`.
  - `docs`: object `{documented:boolean, paths:[...]}`.
  - `tests`: array of file/function/command evidence.
  - `examples`: array of example usage evidence.
  - `runtime_paths`: array enum `native-real|native-simulated|inline|sentinel|declared-only|unknown`.
  - `status`: enum `implemented|partial|drift|declared-only|deprecated-or-legacy|unknown`.
  - `scraper_critical`: boolean.
  - `phase_owner`: e.g. `phase2-contract`, `phase3-browser-facade`.
  - `blockers`: array, usually including `BLK-010`; browser facade rows may also include `BLK-011`.
  - `notes`: string.

The gate should fail only on high-signal problems for the first pass: missing rows for scraper-critical Task 4 APIs, invalid JSON/schema, docs claiming APIs absent from the manifest, or browser rows lacking live-vs-sentinel classification. It should warn, not fail, for large declared-only surfaces outside the first-pass scraper set.

Evidence reviewed

- Root guidance: `AGENTS.md` confirms the root project is the Tallow compiler/runtime and warns that the worktree is intentionally dirty.
- Phase 2 producer migration rules: `docs/mega/phase2-producer-migration-10agent/README.md` requires report-only parallel work and lists BLK-010 as a secondary mapping target.
- Phase 2 Task 4 plan: `.hermes/plans/2026-06-12_080245-tallow-phase2-contract-consolidation.md`, lines 159-188, asks for a stdlib surface manifest generator scaffold covering `http`, `html`, `json`, `env`, `fs`, `process`, `time`, `browser` with evidence fields and statuses.
- Prior BLK-010 recon: `docs/mega/phase2-contract-reports/agent-06-stdlib-surface-contract.md` already identified the key drift categories and proposed the same status vocabulary.
- Status docs: `docs/architecture/tallow-phase2-contracts.md` says current Phase 2 is contract-defined only and BLK-010 remains open until producer/runtime migration and gates prove it.
- Stdlib declarations inspected by inventory under `stdlib/`: 33 `.tl` declaration files.
- Rust stdlib modules inspected by inventory under `src/stdlib/`: 27 top-level `.rs` modules plus `src/stdlib/mod.rs`; no `src/stdlib/browser.rs` top-level module exists.
- Interpreter dispatch evidence inspected in `src/interp.rs`: stdlib dispatch hook, legacy inline match arms, browser launch, browser object methods, and static sentinel/fallback browser helper routes.
- Generated/reference docs evidence: `docs/reference/generated` and `docs/generated` are absent; `docs/api/stdlib-*.html` exists; `docs/TALLOW-CAPABILITIES.md` contains broad capability counts, including “Browser Automation (270 Features)” and “Standard Library (21 Modules)”, which should be treated as aspirational/reference text unless backed by manifest rows.
- Tests inventory: `tests/stdlib_dispatch.rs`, `tests/stdlib_fs.rs`, `tests/stdlib_json.rs`, `tests/stdlib_math_env.rs`, `tests/stdlib_rand.rs`, `tests/stdlib_time_log.rs`.

Key evidence points:

- There are 33 stdlib declaration files but only 27 top-level Rust stdlib `.rs` modules; declarations without a same-name top-level Rust module include `browser` and several large aspirational areas.
- `src/stdlib/mod.rs` routes many modules and receiver types, but `contains_browser_route False`; browser behavior lives in `src/interp.rs`/`src/browser/*`, not in a `src/stdlib/browser.rs` facade.
- Docs are materially incomplete for first-pass modules: `stdlib-browser.html` has 0 anchors; `stdlib-http.html` has only three struct anchors; `stdlib-json.html` documents declaration names that differ from tested/runtime names.
- Selected declaration-vs-runtime drift is substantial:
  - `http`: declarations include `text/json/get/post/listen`; Rust dispatch also has `put/delete/server` and constructors; `text/json` are not top-level Rust dispatch functions.
  - `html`: declaration has 17 function lines; Rust dispatch only has top-level `parse`; methods are receiver-dispatch/runtime-shape dependent.
  - `json`: declarations omit `decode/stringify/encode/to_string`, while tests/runtime use them.
  - `env`, `fs`, `process`, `time`, `math`, `regex`, `url` all show only-declared and only-dispatched names.
- Tests provide useful but incomplete runtime proof. Existing stdlib tests are strongest for `fs`, `json`, `math/env`, `rand/url`, `time/log`, and dispatch/legal/privacy behavior. They do not provide complete stdlib declaration conformance and should not be treated as a manifest substitute.

Commands run and exact outputs

Note: An initial broad `pwd && git status --short` was run before narrowing. The output confirmed `/mnt/Personal/Nixe` and a very dirty tree, but Hermes truncated the 58,176-character status output. I do not rely on that truncated output below; I reran narrower status checks.

Command:

```bash
python3 - <<'PY'
from pathlib import Path
import re
root=Path('/mnt/Personal/Nixe')
stdlib=sorted((root/'stdlib').glob('*.tl'))
rust=sorted(p for p in (root/'src'/'stdlib').glob('*.rs') if p.name!='mod.rs')
docs=sorted((root/'docs'/'api').glob('stdlib-*.html')) if (root/'docs'/'api').exists() else []
tests=sorted((root/'tests').glob('stdlib_*.rs'))
print('root', root)
print('stdlib_tl_count', len(stdlib), ','.join(p.stem for p in stdlib))
print('rust_stdlib_top_rs_count', len(rust), ','.join(p.stem for p in rust))
print('docs_api_stdlib_html_count', len(docs))
print('tests_stdlib_rs_count', len(tests), ','.join(p.name for p in tests))
stdlib_names={p.stem for p in stdlib}
rust_names={p.stem for p in rust}
print('tl_without_top_rust', ','.join(sorted(stdlib_names-rust_names)) or '(none)')
print('rust_without_tl', ','.join(sorted(rust_names-stdlib_names)) or '(none)')
fn_re=re.compile(r'^\s*fn\s+([A-Za-z_][A-Za-z0-9_]*(?:<[^>]+>)?)\s*\(')
struct_re=re.compile(r'^\s*struct\s+([A-Za-z_][A-Za-z0-9_]*)\b')
enum_re=re.compile(r'^\s*enum\s+([A-Za-z_][A-Za-z0-9_]*)\b')
print('declaration_counts')
for p in stdlib:
    text=p.read_text(errors='ignore').splitlines()
    f=sum(1 for line in text if fn_re.match(line))
    s=sum(1 for line in text if struct_re.match(line))
    e=sum(1 for line in text if enum_re.match(line))
    if p.stem in {'http','html','json','browser','env','fs','process','time','log','math','rand','regex','url'} or f+s+e>=40:
        print(f'  {p.stem}: fn={f} struct={s} enum={e}')
PY
```

Exit code: 0

Output:

```text
root /mnt/Personal/Nixe
stdlib_tl_count 33 agent,browser,cli,cloud,compress,config,crypto,db,detection,env,forensics,fs,html,http,iot,json,legal,log,math,mime,net,osint,otel,pec,process,rand,regex,safety,sync,test,time,transfer,url
rust_stdlib_top_rs_count 27 compress,copy,copy_engine,crypto,docs,env,filter,forensics,fs,html,http,io_backend,json,log,math,mesh,net,osint,path_util,process,rand,regex,sync,time,transfer,transfer_net,url
docs_api_stdlib_html_count 33
tests_stdlib_rs_count 6 stdlib_dispatch.rs,stdlib_fs.rs,stdlib_json.rs,stdlib_math_env.rs,stdlib_rand.rs,stdlib_time_log.rs
tl_without_top_rust agent,browser,cli,cloud,config,db,detection,iot,legal,mime,otel,pec,safety,test
rust_without_tl copy,copy_engine,docs,filter,io_backend,mesh,path_util,transfer_net
declaration_counts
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

Command:

```bash
python3 - <<'PY'
from pathlib import Path
import re
root=Path('/mnt/Personal/Nixe')
mods=['http','html','json','env','fs','process','time','log','math','rand','regex','url']
print('rust_dispatch_strings')
for m in mods:
    p=root/'src'/'stdlib'/f'{m}.rs'
    if not p.exists():
        print(f'  {m}: MISSING')
        continue
    text=p.read_text(errors='ignore')
    # Extract literal strings in dispatch() before dispatch_method(), filtering obvious non-function values.
    section=text.split('pub fn dispatch_method')[0]
    strings=re.findall(r'"([A-Za-z_][A-Za-z0-9_]*(?:\.[A-Za-z_][A-Za-z0-9_]*)?)"', section)
    skip={'String','Bool','Int','Float','Struct','Array','Map','Nil','Ok','Err','GET','POST','PUT','DELETE','UTC','%Y','%m','%d'}
    seen=[]
    for s in strings:
        if s not in skip and s not in seen and not s.startswith('__'):
            seen.append(s)
    print(f'  {m}: {", ".join(seen)}')
print('docs_anchor_counts')
for m in ['http','html','json','browser','env','fs','process','time']:
    p=root/'docs'/'api'/f'stdlib-{m}.html'
    if not p.exists():
        print(f'  {m}: missing')
        continue
    text=p.read_text(errors='ignore')
    anchors=re.findall(r'id="(fn|struct|enum|trait|const|type|impl)-([^"]+)"', text)
    preview=', '.join(a+':'+b for a,b in anchors[:10])
    if len(anchors)>10: preview+=' ...'
    print(f'  {m}: {len(anchors)} ({preview})')
PY
```

Exit code: 0

Output:

```text
rust_dispatch_strings
  http: get, post, put, delete, listen, Client, Server, server
  html: parse
  json: parse, decode, stringify, encode, to_string
  env: get, cwd, home, args, home_dir, config_dir, data_dir, temp_dir, cache_dir, set, all
  fs: exists, is_file, is_dir, read, write, append, copy, mkdir, delete, remove, list_dir, readdir, read_file, write_file, rename, stat, temp_file, watch, watch_poll, watch_stop, read_file_async, write_file_async
  process: exec, run, spawn, exit, pid
  time: now, sleep, parse, format, monotonic
  log: info, warn, error, debug, fatal
  math: sin, cos, sqrt, pow, abs, floor, ceil, min, max, log, pi, e, tan, math.tan, round, log2, math.log2, log10, math.log10, tau, infinity, nan
  rand: bytes, u64, range, uuid, token
  regex: new, is_match, find, replace
  url: parse, encode, decode
docs_anchor_counts
  http: 3 (struct:Response, struct:Client, struct:Server)
  html: 4 (struct:Document, struct:Element, fn:parse, fn:parse_bytes)
  json: 5 (enum:JsonValue, fn:parse, fn:parse_value, fn:to_json, fn:to_json_pretty)
  browser: 0 ()
  env: 16 (fn:get, fn:get_or, fn:require, fn:set, fn:remove, fn:all, fn:has, fn:cwd, fn:home, fn:home_dir ...)
  fs: 22 (fn:read_file, fn:read_bytes, fn:write_file, fn:write_bytes, fn:append_file, fn:create_file, fn:delete_file, fn:exists, fn:is_file, fn:is_dir ...)
  process: 7 (fn:exec, fn:exec, struct:Output, fn:spawn, struct:Process, fn:exit, fn:pid)
  time: 8 (fn:now, fn:monotonic, fn:sleep, struct:Timestamp, struct:Duration, impl:i64, fn:parse_iso, fn:measure)
```

Command:

```bash
python3 - <<'PY'
from pathlib import Path
import re
root=Path('/mnt/Personal/Nixe')
text=(root/'src'/'stdlib'/'mod.rs').read_text(errors='ignore')
mods=re.findall(r'^\s*"([A-Za-z_][A-Za-z0-9_]*)"\s*=>\s*([A-Za-z_][A-Za-z0-9_:]*)::dispatch', text, re.M)
print('stdlib_mod_dispatch_routes')
for name,target in mods:
    print(f'  {name}->{target}')
print('contains_browser_route', '"browser"' in text)
interp=(root/'src'/'interp.rs').read_text(errors='ignore')
patterns=['crate::stdlib::dispatch(module, function','"Browser.launch"','"HtmlParser.parse"','"HtmlParser.links"','"StructuredData.extract"','"Dialog.on_alert"','"Keyboard.press"','"Mouse.click"','"Page.goto"']
print('interp_pattern_counts')
for pat in patterns:
    print(f'  {pat}: {interp.count(pat)}')
PY
```

Exit code: 0

Output:

```text
stdlib_mod_dispatch_routes
  compress->compress
  copy->copy
  crypto->crypto
  docs->docs
  env->env
  filter->filter
  forensics->forensics
  fs->fs
  html->html
  http->http
  json->json
  log->log
  math->math
  mesh->mesh
  MeshNode->mesh
  net->net
  osint->osint
  process->process
  rand->rand
  regex->regex
  time->time
  transfer->transfer
  transfer_net->transfer_net
  QuicTransfer->transfer_net
  url->url
  sync->sync
  FileInfo->fs
  FsWatcher->fs
  HtmlDocument->html
  HtmlElement->html
  Regex->regex
  HttpListener->http
  ChildProcess->process
  GrpcServer->net
  GrpcClient->net
  QuicStream->net
  WebSocket->net
  PacketCapture->net
  TorPool->net
  ProxyChain->net
  Tunnel->net
  OnionAddr->net
  TrafficShape->net
  Transport->net
  TcpServer->net
  UdpServer->net
  TcpConnection->net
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
```

Command:

```bash
for p in docs/reference/generated docs/generated docs/api docs/TALLOW-CAPABILITIES.md; do if [ -e "$p" ]; then if [ -d "$p" ]; then printf '%s exists directory\n' "$p"; else printf '%s exists file\n' "$p"; fi; else printf '%s missing\n' "$p"; fi; done
git status --short -- docs/mega/phase2-producer-migration-10agent/agent-08-stdlib-surface-manifest.md
```

Exit code: 0

Output:

```text
docs/reference/generated missing
docs/generated missing
docs/api exists directory
docs/TALLOW-CAPABILITIES.md exists file
```

Command:

```bash
for p in scripts/generate_stdlib_surface_manifest.py schemas/tallow/stdlib-surface-manifest.schema.json artifacts/phase2/stdlib_surface_manifest.json docs/architecture/stdlib-surface-manifest.md; do if [ -e "$p" ]; then printf '%s exists\n' "$p"; else printf '%s missing\n' "$p"; fi; done
```

Exit code: 0

Output:

```text
scripts/generate_stdlib_surface_manifest.py missing
schemas/tallow/stdlib-surface-manifest.schema.json missing
artifacts/phase2/stdlib_surface_manifest.json missing
docs/architecture/stdlib-surface-manifest.md missing
```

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
    for line in tl.read_text(errors='ignore').splitlines():
        mm=fn_re.match(line)
        if mm:
            decl.append(mm.group(1).split('<')[0])
    text=rs.read_text(errors='ignore') if rs.exists() else ''
    section=text.split('pub fn dispatch_method')[0]
    strings=re.findall(r'"([A-Za-z_][A-Za-z0-9_]*(?:\.[A-Za-z_][A-Za-z0-9_]*)?)"', section)
    skip={'String','Bool','Int','Float','Struct','Array','Map','Nil','Ok','Err','GET','POST','PUT','DELETE','UTC'}
    disp=[]
    for s in strings:
        if s not in skip and not s.startswith('__') and s not in disp:
            disp.append(s)
    only_decl=[d for d in decl if d not in disp]
    only_disp=[d for d in disp if d not in decl]
    print(f'{m}: declared={len(decl)} dispatch={len(disp)} only_decl={only_decl[:8]}{"..." if len(only_decl)>8 else ""} only_dispatch={only_disp[:8]}{"..." if len(only_disp)>8 else ""}')
PY
```

Exit code: 0

Output:

```text
declared_vs_rust_dispatch_selected
http: declared=5 dispatch=8 only_decl=['text', 'json'] only_dispatch=['put', 'delete', 'Client', 'Server', 'server']
html: declared=17 dispatch=1 only_decl=['parse_bytes', 'select', 'select_one', 'title', 'links', 'text', 'text', 'attr']... only_dispatch=[]
json: declared=11 dispatch=5 only_decl=['parse_value', 'to_json', 'to_json_pretty', 'get', 'at', 'as_string', 'as_number', 'as_bool']... only_dispatch=['decode', 'stringify', 'encode', 'to_string']
env: declared=16 dispatch=11 only_decl=['get_or', 'require', 'remove', 'has', 'exe_path'] only_dispatch=[]
fs: declared=21 dispatch=22 only_decl=['read_bytes', 'write_bytes', 'append_file', 'create_file', 'delete_file', 'remove_dir', 'remove_dir_all', 'file_size']... only_dispatch=['read', 'write', 'append', 'delete', 'remove', 'readdir', 'watch', 'watch_poll']...
process: declared=9 dispatch=5 only_decl=['success', 'wait', 'kill', 'is_running'] only_dispatch=['run']
time: declared=21 dispatch=5 only_decl=['nanoseconds', 'microseconds', 'milliseconds', 'seconds', 'minutes', 'hours', 'days', 'to_iso']... only_dispatch=['parse']
log: declared=12 dispatch=5 only_decl=['set_level', 'set_format', 'set_output'] only_dispatch=[]
math: declared=31 dispatch=22 only_decl=['clamp', 'asin', 'acos', 'atan', 'atan2', 'cbrt', 'exp', 'ln']... only_dispatch=['log', 'pi', 'e', 'math.tan', 'math.log2', 'math.log10', 'tau', 'infinity']...
rand: declared=10 dispatch=5 only_decl=['i64', 'f64', 'shuffle', 'choice', 'sample'] only_dispatch=[]
regex: declared=8 dispatch=4 only_decl=['compile', 'find_all', 'replace_all', 'split', 'captures'] only_dispatch=['new']
url: declared=12 dispatch=3 only_decl=['to_string', 'query_params', 'param', 'with_path', 'with_param', 'domain', 'is_secure', 'join']... only_dispatch=[]
```

Command:

```bash
python3 - <<'PY'
from pathlib import Path
import re
root=Path('/mnt/Personal/Nixe')
for p in sorted((root/'tests').glob('stdlib_*.rs')):
    names=re.findall(r'^\s*fn\s+(test_[A-Za-z0-9_]+|stdlib_[A-Za-z0-9_]+|backward_[A-Za-z0-9_]+|privacy_[A-Za-z0-9_]+|typeck_[A-Za-z0-9_]+)\s*\(', p.read_text(errors='ignore'), re.M)
    print(f'{p.name}: {len(names)} tests: {", ".join(names[:12])}{" ..." if len(names)>12 else ""}')
PY
```

Exit code: 0

Output:

```text
stdlib_dispatch.rs: 17 tests: stdlib_dispatch_fs_read_file_routes_through_stdlib, stdlib_dispatch_fs_write_file_works, stdlib_dispatch_math_tan_now_works, backward_compat_db_memory_still_works, backward_compat_fs_exists_still_works, backward_compat_math_sqrt_still_works, backward_compat_log_info_still_works, backward_compat_time_now_still_works, backward_compat_json_parse_still_works, privacy_fs_write_file_with_secret_is_error, privacy_fs_write_file_with_private_is_error, privacy_log_info_with_private_is_error ...
stdlib_fs.rs: 12 tests: test_dir, test_fs_read_file, test_fs_read_file_nonexistent, test_fs_write_file_creates_parents, test_fs_rename, test_fs_stat, test_fs_stat_directory, test_fs_stat_modified_at, test_fs_temp_file, test_fs_existing_functions_still_work, test_fs_mkdir_and_list_dir, test_fs_windows_forward_slash_paths
stdlib_json.rs: 11 tests: test_json_to_string_map, test_json_to_string_array, test_json_to_string_nested, test_json_to_string_nil, test_json_to_string_string, test_json_stringify_still_works, test_json_encode_still_works, test_json_round_trip, test_json_parse_array_indexing, test_json_parse_field_access, test_json_parse_nested_access
stdlib_math_env.rs: 18 tests: test_math_tan_zero, test_math_tan_int_arg, test_math_round_up, test_math_round_down, test_math_round_negative, test_math_round_int_passthrough, test_math_log2, test_math_log10, test_math_tau, test_math_infinity, test_math_nan, test_math_existing_sin_still_works ...
stdlib_rand.rs: 10 tests: test_rand_bytes, test_rand_bytes_different_each_call, test_rand_u64, test_rand_range, test_rand_range_error_on_invalid, test_rand_uuid, test_rand_token, test_url_parse, test_url_encode, test_url_decode
stdlib_time_log.rs: 10 tests: test_time_now_millis, test_time_sleep, test_time_parse, test_time_parse_space_format, test_time_format, test_time_format_full, test_time_roundtrip, test_log_info_structured, test_log_levels, test_log_multiple_args
```

Caveat: this last command is a static function-name inventory, not a test runner; it included helper `test_dir` because that helper name matches the prefix filter. It is used only as test-file coverage evidence.

Recommended serial edits

1. Create `schemas/tallow/stdlib-surface-manifest.schema.json`.
   - Keep the schema strict enough to validate required fields and enum values.
   - Avoid requiring complete evidence for all 33 modules in v1; require complete evidence only for `scraper_critical: true` entries.
   - Permit `unknown`/`declared-only` statuses so the first generator can be honest.

2. Create `scripts/generate_stdlib_surface_manifest.py` as a Linux-native, stdlib-only Python script.
   - Inputs: repo root defaulting to current working directory; output path defaulting to `artifacts/phase2/stdlib_surface_manifest.json`.
   - Static parsers:
     - `stdlib/*.tl`: regex for `struct`, `enum`, top-level `fn`, and impl/method `fn` lines.
     - `src/stdlib/mod.rs`: module and receiver dispatch routes.
     - `src/stdlib/*.rs`: dispatch string arms and `dispatch_method` receiver methods.
     - `src/interp.rs`: dotted string match arms, `crate::stdlib::dispatch`, `Browser.launch`, `BrowserObject` method dispatch, and static sentinel route strings.
     - `docs/api/stdlib-*.html`: anchors; mark absent generated paths explicitly.
     - `tests/stdlib_*.rs` and selected browser/codegen tests: test function names and API string usage.
     - selected examples only for usage evidence, not conformance proof.
   - Classification rules:
     - `native-real`: direct Rust implementation doing real local/runtime work, or live `BrowserObject` CDP method route.
     - `native-simulated`: deterministic/synthetic utility implementation.
     - `inline`: legacy `src/interp.rs` match arm after stdlib dispatch fallthrough.
     - `sentinel`: placeholder/no-op/static fallback object/event route.
     - `declared-only`: `.tl`/docs declaration with no route found.
     - `unknown`: ambiguous evidence requiring targeted runtime proof.
   - Aliases should be represented, not collapsed away: e.g. `json.stringify` and `json.encode` can share implementation evidence but should remain separate entries or explicit alias rows.

3. Create `docs/architecture/stdlib-surface-manifest.md`.
   - Document status semantics, first-pass scope, non-goals, and how to interpret browser sentinel rows.
   - State that `docs/TALLOW-CAPABILITIES.md` is not an executable contract unless backed by manifest evidence.

4. Add or extend validation.
   - Preferred: extend `scripts/validate_tallow_contracts.py` to validate the new schema and generated artifact path when present.
   - Alternative: add a small `scripts/validate_stdlib_surface_manifest.py` if keeping contract validator narrowly focused.
   - Gate failure rules for v1:
     - JSON malformed or schema invalid.
     - Missing manifest row for any scraper-critical first-pass symbol.
     - Any docs anchor for first-pass modules absent from manifest.
     - Any browser entry marked `native-real` without `BrowserObject` or equivalent live runtime evidence.
   - Gate warning rules for v1:
     - Declared-only rows outside the first-pass modules.
     - Browser Phase 3 rows explicitly marked `phase_owner: phase3-browser-facade`.

5. Add a narrow conformance test or CI/smoke hook after the generator exists.
   - Start with Python validation plus existing Rust tests.
   - Avoid live network and live browser in default gates.
   - Do not implement `src/stdlib/browser.rs` in this serial step unless a later Phase 3 task explicitly scopes the browser facade.

6. After the manifest generator lands and passes, update shared status docs serially only:
   - `docs/mega/tallow-1000x-blocker-register.md`: keep BLK-010 open unless manifest, schema, validator, and conformance gate are all present and passing.
   - `docs/mega/tallow-1000x-capability-matrix.md`: replace broad stdlib/browser claims with manifest-derived status.
   - `docs/architecture/tallow-phase2-contracts.md`: add the stdlib manifest to the contract spine status matrix as contract-defined/producer-generated as appropriate.

Validation/gate commands

Recommended serial gate once files exist:

```bash
python3 scripts/generate_stdlib_surface_manifest.py --output artifacts/phase2/stdlib_surface_manifest.json
python3 -m json.tool artifacts/phase2/stdlib_surface_manifest.json >/dev/null
python3 scripts/validate_tallow_contracts.py --report-path artifacts/phase2/contract_validation_report.json
cargo test --locked --test stdlib_dispatch -- --nocapture
cargo test --locked --test stdlib_json -- --nocapture
cargo test --locked --test stdlib_fs -- --nocapture
cargo test --locked --test stdlib_math_env -- --nocapture
cargo test --locked --test stdlib_rand -- --nocapture
cargo test --locked --test stdlib_time_log -- --nocapture
cargo test --locked --test browser_codegen_integration codegen_emits_fetch_declaration -- --nocapture
```

Optional stricter gate after the first pass stabilizes:

```bash
python3 scripts/generate_stdlib_surface_manifest.py --output artifacts/phase2/stdlib_surface_manifest.json --fail-on-critical-drift
python3 scripts/validate_stdlib_surface_manifest.py artifacts/phase2/stdlib_surface_manifest.json
```

Default gate should remain non-live: no external network and no live browser launch unless an explicit opt-in environment variable/test target is used.

Blockers / risks

- No generator, schema, docs page, or generated artifact currently exists at the Task 4 paths.
- Worktree is very dirty; serial implementation must avoid broad formatting, resets, or opportunistic shared-doc edits.
- Naive regex extraction can over-count string literals. The generator should label uncertain evidence `unknown` rather than invent support.
- Browser is the highest-risk area: `stdlib/browser.tl` has 198 function declarations and 132 struct declarations, but `docs/api/stdlib-browser.html` has zero anchors and `src/stdlib/mod.rs` has no browser route. Static fallback routes in `src/interp.rs` must not be treated as live browser automation.
- Generated docs from `.tl` declarations alone would reproduce drift; docs should consume or at least cross-reference manifest statuses.
- `docs/TALLOW-CAPABILITIES.md` has broad capability counts that can conflict with executable support. Manifest rows should be the new source of truth for stdlib surface claims.
- Existing tests prove selected behavior but not complete declaration/runtime/docs parity.
- The prior broad `git status` output was tool-truncated; use narrower path-specific status checks during serial edits.

Confidence

High confidence in the recommended conservative first-pass scope and schema. The source/doc/test inventories directly show material declaration/runtime/docs drift and confirm that Task 4 should remain a generator/conformance-gate task, not a stdlib/browser implementation task.

Medium confidence on full browser classification beyond the scraper-critical subset because `stdlib/browser.tl` and `src/interp.rs` are large and contain mixed live, sentinel, and aspirational surfaces. The first generator should therefore classify a small, evidence-backed browser subset and mark the rest `declared-only` or `unknown` until Phase 3 facade work.
