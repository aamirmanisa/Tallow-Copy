# Agent 02 — Stdlib Truth

## Summary

Narrow stdlib audit only. I inspected the requested declaration/runtime/test slices and did not run tests. The core finding is declaration/runtime drift:

- `http` is partially real at runtime (`get`, `post`, `put`, `delete`, `listen/server`) but its `.tl` declaration still describes a stubby/older surface and response shape.
- `html` has real parser/selector/text/attr basics, but runtime type/method names and supported functions diverge heavily from `stdlib/html.tl`.
- `json` has real inline parse/stringify plus stdlib `to_string`, but the declaration advertises generic/dynamic APIs and pretty/typed helpers that are not reflected in the inspected runtime dispatch.
- `browser` has a very large declaration surface in `stdlib/browser.tl`, but no `browser` module is registered in `src/stdlib/mod.rs`; the required `browser.` search in `src/interp.rs` did not show namespace dispatch arms. Treat browser stdlib facade as declared-only/missing, even if lower-level browser/CDP modules exist elsewhere.

## Evidence inspected

Bounded inspection only, per task:

- `stdlib/http.tl` lines 1-46 of 46.
- `stdlib/html.tl` lines 1-106 of 106.
- `stdlib/json.tl` lines 1-88 of 88.
- `stdlib/browser.tl` lines 1-220 of 1856.
- `src/stdlib/http.rs` lines 1-220 of 488.
- `src/stdlib/html.rs` lines 1-220 of 325.
- `src/stdlib/json.rs` lines 1-183 of 183.
- `src/stdlib/mod.rs` lines 1-220 of 318.
- Literal searches in `src/interp.rs` for `http.`, `html.`, `json.`, `browser.`.
- `tests/stdlib_dispatch.rs` lines 1-220 of 371.
- `tests/stdlib_json.rs` lines 1-220 of 231.
- Optional matrix search around stdlib/browser/html/json/http rows in `docs/mega/tallow-1000x-capability-matrix.md`.

## Declaration/runtime drift findings

### HTTP

Evidence:

- `stdlib/http.tl:1-2` says `tallow.http` is an HTTP client/server stub implemented as native runtime.
- `stdlib/http.tl:4-10` declares `Response { status: u16, body: Bytes, headers: Map<String,String>, url: String, time_ms: u64 }`.
- `src/stdlib/http.rs:23-35` dispatches `get`, `post`, `put`, `delete`, `listen`, `server`; `Client` and `Server` intentionally return `None` to fall through to `interp.rs` inline.
- `src/stdlib/http.rs:125-143` builds runtime `Response` with fields `status`, `body`, `url`, `headers`; `body` is a `String`, and `time_ms` is absent.
- `src/interp.rs` search found inline `http.get|post|put|delete`, `http.Client`, `http.Server`, `http.Response.ok`, and `http.Response.json` references.

Drift:

- Declared response body type is `Bytes`; runtime returns `Value::String` in the `body` field.
- Declared `time_ms` is not present in inspected runtime response construction.
- Declaration methods `Client.get/post`, `Response.text/json`, `Server.listen` do not match the `src/stdlib/http.rs` method dispatch surface; `dispatch_method` only routes `HttpListener` in the inspected slice.
- `.tl` declaration uses `fetch(...)` inside `Client` methods, while runtime/stdlib dispatch exposes `http.get/post/...`.

### HTML

Evidence:

- `stdlib/html.tl:17-24` declares `parse` and `parse_bytes` returning `Document`.
- `stdlib/html.tl:27-106` declares `Document`/`Element` methods including `select`, `select_one`, `title`, `links`, `text`, `attr`, `has_attr`, `inner_html`, `outer_html`, `select`, `parent`, `children`, `classes`, and `id`.
- `src/stdlib/html.rs:7-12` dispatches only module function `parse`.
- `src/stdlib/html.rs:14-108` dispatches methods for runtime structs `HtmlDocument` and `HtmlElement`.
- Runtime methods in inspected slice: `HtmlDocument.select`, `HtmlDocument.text`; `HtmlElement.text`, `attr`, `html`, `tag`, `classes`, plus field access fallback.
- `src/interp.rs` search found inline/legacy-looking `html.parse`, `html.select`, and `html.text` matches.

Drift:

- Declaration type names are `Document`/`Element`; runtime uses `HtmlDocument`/`HtmlElement`.
- Declared `parse_bytes` has no inspected runtime dispatch.
- Declared `select_one`, `title`, `links`, `has_attr`, `inner_html`, `outer_html`, element `select`, `parent`, `children`, and `id` are not present in inspected `src/stdlib/html.rs` dispatch.
- Runtime uses method name `html` for inner HTML, not declared `inner_html`.
- There are both stdlib dispatch and inline/interp search hits for `html.*`, so HTML should be treated as drift-prone until a generated conformance map exists.

### JSON

Evidence:

- `stdlib/json.tl:16-35` declares generic `parse<T>`, `parse_value`, `to_json`, and `to_json_pretty`.
- `stdlib/json.tl:37-88` declares `JsonValue` methods `get`, `at`, `as_string`, `as_number`, `as_bool`, `is_null`, `len`.
- `src/stdlib/json.rs:10-24` falls through for `parse`, `decode`, `stringify`, and `encode`, and implements only `to_string` in stdlib dispatch.
- `src/stdlib/json.rs:31-91` serializes `Value` to JSON; `Private` and `Secret` become `"[REDACTED]"`.
- `src/interp.rs` search found inline `json.parse|decode` and `json.stringify|encode` arms.
- `tests/stdlib_json.rs:21-220` covers `json.to_string`, backward-compatible `json.stringify`/`json.encode`, `json.parse` round-trip, array indexing, and field access.

Drift:

- Declared functions `to_json`, `to_json_pretty`, and `parse_value` are not the inspected runtime names.
- Runtime-visible/stdlib-tested serializer is `json.to_string`; declaration does not include it.
- Runtime/interp search shows `json.stringify` and `json.encode`; declaration does not include them.
- Declaration says secret-containing values are compile errors for JSON serialization; inspected `json.to_string` runtime redacts `Private`/`Secret` instead.
- Declared `JsonValue` dynamic enum/method surface is not reflected in inspected `src/stdlib/json.rs` method dispatch, which returns `None` unconditionally.

### Browser

Evidence:

- `stdlib/browser.tl:1-161` declares Browser/CDP facade types and methods: `Browser.launch`, `new_page`, `close`; `Page.goto/navigate/title/url/query_selector/query_selector_all/wait_for_selector/reload/go_back/go_forward/scroll_by/scroll_to_bottom`; `Element.text/inner_html/attribute/click/type_text/hover/visible`.
- `stdlib/browser.tl:163-220` begins a much larger Browser v2 declaration surface including `BrowserContext`, `Crawler`, `PageCache`, and `ContentFingerprint`.
- `src/stdlib/mod.rs:11-38` lists registered stdlib modules; `browser` is absent.
- `src/stdlib/mod.rs:45-102` routes module dispatch for `html`, `http`, `json`, etc.; no `browser` arm is present.
- Required `src/interp.rs` literal search for `browser.` returned only 5 matches, none showing a `browser.*` namespace dispatch arm.
- Optional matrix row already states: `Browser stdlib facade | Missing | stdlib/browser.tl; src/browser/; src/interp.rs | No src/stdlib/browser.rs contract layer found`.

Drift:

- `stdlib/browser.tl` advertises a broad language-level stdlib facade, but inspected runtime dispatch does not register `browser` as a stdlib module.
- No inspected file shows `src/stdlib/browser.rs` or a `browser.*` stdlib contract layer.
- Existing lower-level browser implementation may exist outside this bounded audit, but the declared `tallow.browser` facade should be classified as declared-only/missing from the stdlib dispatch perspective.

## Capability classifications

- `http`: **Partial / native-real core with drift**. Real runtime dispatch for core HTTP methods and listener support exists, but declaration shape/methods are stale or mismatched.
- `html`: **Partial / native-real basics with significant drift**. Parse/select/text/attr/classes basics exist, but many declared APIs are absent or renamed.
- `json`: **Partial / inline + stdlib hybrid with drift**. Parse/stringify/encode/decode are inline; `to_string` is in stdlib and tested; declared generic/pretty/dynamic APIs do not match.
- `browser`: **Declared-only stdlib facade / missing dispatch**. Large `.tl` surface exists, but no registered `browser` stdlib module or namespace dispatch was found in the bounded evidence.

## Blockers / risks

- The `.tl` declarations are not trustworthy as runtime truth for scraper-critical stdlib capabilities.
- Browser facade overclaim risk is high: user-facing `stdlib/browser.tl` declares many APIs, while the inspected stdlib dispatcher has no browser module.
- JSON API naming drift (`to_json` vs `to_string`, `parse_value` vs inline `parse`, `JsonValue` methods absent) can cause docs/tests to assert APIs not actually dispatched.
- HTML type/method naming drift (`Document`/`Element` vs `HtmlDocument`/`HtmlElement`, `inner_html` vs `html`) can break examples and generated docs.
- HTTP response shape drift (`Bytes`/`time_ms` declared vs `String`/no `time_ms` runtime) can break typed examples or downstream expectations.
- No tests were run by design; findings are source/dispatch evidence only.

## Recommended matrix updates

- Keep or change `Stdlib HTTP` to **Partial**, but sharpen evidence/notes:
  - Runtime core HTTP exists: `src/stdlib/http.rs` dispatches `get/post/put/delete/listen/server`.
  - Add drift note: declaration response shape and methods do not match runtime (`body` string, no `time_ms`, `Client/Server` fall through inline).

- Change `Stdlib HTML/JSON primitives` from **Implemented** to **Partial** unless the matrix row is explicitly scoped to only current tested primitives.
  - HTML: implemented basics only; declaration has many missing/renamed methods.
  - JSON: tested `to_string`, parse/stringify inline, but declaration names and `JsonValue` helpers drift.

- Keep `Browser stdlib facade` as **Missing** or **Declared-only**.
  - Evidence: `stdlib/browser.tl` is large, but `src/stdlib/mod.rs` has no `browser` registration and `src/interp.rs` `browser.` search found no namespace dispatch arm.

- Add a row or follow-up under `Stdlib surface manifest`:
  - **Generated stdlib conformance manifest: Missing / High priority**.
  - Generate per symbol: declared-only, stdlib-native, inline-runtime, hybrid, tested, untested, and deprecated/alias.

## Commands run and exact outputs

No shell commands were run. No cargo tests were run.

Tool inspections/searches performed instead:

```text
read_file /mnt/Personal/Nixe/stdlib/http.tl offset=1 limit=220 -> total_lines=46, truncated=false
read_file /mnt/Personal/Nixe/stdlib/html.tl offset=1 limit=220 -> total_lines=106, truncated=false
read_file /mnt/Personal/Nixe/stdlib/json.tl offset=1 limit=220 -> total_lines=88, truncated=false
read_file /mnt/Personal/Nixe/stdlib/browser.tl offset=1 limit=220 -> total_lines=1856, truncated=true
read_file /mnt/Personal/Nixe/src/stdlib/http.rs offset=1 limit=220 -> total_lines=488, truncated=true
read_file /mnt/Personal/Nixe/src/stdlib/html.rs offset=1 limit=220 -> total_lines=325, truncated=true
read_file /mnt/Personal/Nixe/src/stdlib/json.rs offset=1 limit=220 -> total_lines=183, truncated=false
read_file /mnt/Personal/Nixe/src/stdlib/mod.rs offset=1 limit=220 -> total_lines=318, truncated=true
read_file /mnt/Personal/Nixe/tests/stdlib_dispatch.rs offset=1 limit=220 -> total_lines=371, truncated=true
read_file /mnt/Personal/Nixe/tests/stdlib_json.rs offset=1 limit=220 -> total_lines=231, truncated=true
```

Exact required `src/interp.rs` search outputs:

```text
search http. -> total_count=18
/mnt/Personal/Nixe/src/interp.rs:7889:            // ── http.* methods ── real ureq implementations
/mnt/Personal/Nixe/src/interp.rs:7890:            "http.get" | "http.post" | "http.put" | "http.delete" => {
/mnt/Personal/Nixe/src/interp.rs:7939:                                "http.{}: {e}",
/mnt/Personal/Nixe/src/interp.rs:7970:            // ── http.Client / http.Server constructors ──
/mnt/Personal/Nixe/src/interp.rs:7971:            "http.Client" => {
/mnt/Personal/Nixe/src/interp.rs:7992:            "http.Server" => {
/mnt/Personal/Nixe/src/interp.rs:8006:            "http.Response.ok" => {
/mnt/Personal/Nixe/src/interp.rs:8019:            "http.Response.json" => {
/mnt/Personal/Nixe/src/interp.rs:31763:                let resp = http.get("https://example.com")
/mnt/Personal/Nixe/src/interp.rs:31776:                let server = http.listen(0)
/mnt/Personal/Nixe/src/interp.rs:31805:                    let server = http.listen({port_val})
/mnt/Personal/Nixe/src/interp.rs:32745:    #[ignore] // requires network -- http.get now makes real requests via ureq
/mnt/Personal/Nixe/src/interp.rs:32748:                let resp = http.get("https://example.com")
/mnt/Personal/Nixe/src/interp.rs:38754:    // ── http.Client constructor ─────────────────────────────────────
/mnt/Personal/Nixe/src/interp.rs:38760:                let client = http.Client()
/mnt/Personal/Nixe/src/interp.rs:38772:                let server = http.Server()
/mnt/Personal/Nixe/src/interp.rs:38783:                let resp = http.Response.ok("hello from tallow")
/mnt/Personal/Nixe/src/interp.rs:38796:                let resp = http.Response.json(data)
```

```text
search html. -> total_count=14
/mnt/Personal/Nixe/src/interp.rs:8507:                let lower = html.to_lowercase();
/mnt/Personal/Nixe/src/interp.rs:8519:                            if val_start < html.len() {
/mnt/Personal/Nixe/src/interp.rs:8521:                                    html.as_bytes().get(val_start - 1).copied().unwrap_or(b'"');
/mnt/Personal/Nixe/src/interp.rs:9122:                let content_length = html.len() as i128;
/mnt/Personal/Nixe/src/interp.rs:10676:            "html.parse" => {
/mnt/Personal/Nixe/src/interp.rs:10690:            "html.select" => {
/mnt/Personal/Nixe/src/interp.rs:10723:            "html.text" => {
/mnt/Personal/Nixe/src/interp.rs:17385:                                html.as_str().unwrap_or("").to_string(),
/mnt/Personal/Nixe/src/interp.rs:17398:                        let escaped = html.replace('\\', "\\\\").replace('`', "\\`");
/mnt/Personal/Nixe/src/interp.rs:17405:                                    ("content_length".to_string(), Value::Int(html.len() as i128)),
/mnt/Personal/Nixe/src/interp.rs:40349:                let result = html.text("<h1>Hello</h1><p>World</p>")
/mnt/Personal/Nixe/src/interp.rs:40358:        // html.parse now returns HtmlDocument with _raw field (stdlib html module)
/mnt/Personal/Nixe/src/interp.rs:40362:                let doc = html.parse("<html><body>test</body></html>")
/mnt/Personal/Nixe/src/interp.rs:40374:                let result = html.select("<div>hi</div>", "p")
```

```text
search json. -> total_count=38
/mnt/Personal/Nixe/src/interp.rs:4901:                        entries_json.push(format!
/mnt/Personal/Nixe/src/interp.rs:4912:                    entries_json.join(",")
/mnt/Personal/Nixe/src/interp.rs:7949:            // ── json.* methods ──
/mnt/Personal/Nixe/src/interp.rs:7950:            "json.parse" | "json.decode" => {
/mnt/Personal/Nixe/src/interp.rs:7959:                    "json.parse() requires a string argument".to_string(),
/mnt/Personal/Nixe/src/interp.rs:7962:            "json.stringify" | "json.encode" => {
/mnt/Personal/Nixe/src/interp.rs:7967:                    "json.stringify() requires a value argument".to_string(),
/mnt/Personal/Nixe/src/interp.rs:11069:                                        llm_json.get("input_tokens").and_then(|v| v.as_u64())
/mnt/Personal/Nixe/src/interp.rs:11074:                                        llm_json.get("output_tokens").and_then(|v| v.as_u64())
/mnt/Personal/Nixe/src/interp.rs:11079:                                        llm_json.get("cost_usd").and_then(|v| v.as_f64())
/mnt/Personal/Nixe/src/interp.rs:11084:                                        llm_json.get("calls").and_then(|v| v.as_u64())
/mnt/Personal/Nixe/src/interp.rs:11089:                                        llm_json.get("cache_hits").and_then(|v| v.as_u64())
/mnt/Personal/Nixe/src/interp.rs:11094:                                        llm_json.get("cache_misses").and_then(|v| v.as_u64())
/mnt/Personal/Nixe/src/interp.rs:22980:            for line in rules_json.lines() {
/mnt/Personal/Nixe/src/interp.rs:23133:            for line in json.lines() {
/mnt/Personal/Nixe/src/interp.rs:23395:            for line in json.lines() {
/mnt/Personal/Nixe/src/interp.rs:32009:                let result = json.parse(s)
/mnt/Personal/Nixe/src/interp.rs:32021:                let s = json.stringify(data)
/mnt/Personal/Nixe/src/interp.rs:39763:                let parsed = json.parse(json_str)
/mnt/Personal/Nixe/src/interp.rs:46394:    let has_desc = json.contains("test incident")
/mnt/Personal/Nixe/src/interp.rs:46397:    let has_sev = json.contains("unclassified")
/mnt/Personal/Nixe/src/interp.rs:46446:    let has_system = json.contains("export-test")
/mnt/Personal/Nixe/src/interp.rs:46448:    let has_output = json.contains("test-output")
/mnt/Personal/Nixe/src/interp.rs:47004:    let has_case = json.contains("EXPORT-TEST")
/mnt/Personal/Nixe/src/interp.rs:47005:    let has_log = json.contains("Log file")
/mnt/Personal/Nixe/src/interp.rs:47103:    let has_bundle = json.contains("bundle")
/mnt/Personal/Nixe/src/interp.rs:47104:    let has_version = json.contains("2.1")
/mnt/Personal/Nixe/src/interp.rs:47124:    let has_threat = json.contains("threat-actor")
/mnt/Personal/Nixe/src/interp.rs:47125:    let has_malware = json.contains("malware")
/mnt/Personal/Nixe/src/interp.rs:47179:    let has_incident = json.contains("INCIDENT-2026-042")
/mnt/Personal/Nixe/src/interp.rs:47180:    let has_disk = json.contains("Disk image")
/mnt/Personal/Nixe/src/interp.rs:47181:    let has_mem = json.contains("Memory capture")
/mnt/Personal/Nixe/src/interp.rs:47182:    let has_pcap = json.contains("Network pcap")
/mnt/Personal/Nixe/src/interp.rs:47440:    let has_id = json.contains("INC-2026-001")
/mnt/Personal/Nixe/src/interp.rs:47441:    let has_siem = json.contains("SIEM")
/mnt/Personal/Nixe/src/interp.rs:47442:    let has_malware = json.contains("Malware sample")
/mnt/Personal/Nixe/src/interp.rs:47443:    let has_count = json.contains("event_count")
/mnt/Personal/Nixe/src/interp.rs:50823:    let has_version = json.contains("1.2")
```

```text
search browser. -> total_count=5
/mnt/Personal/Nixe/src/interp.rs:8703:                            Value::String("unix:///tmp/tallow-browser.sock".into()),
/mnt/Personal/Nixe/src/interp.rs:15320:                        match rt.block_on(browser.1.create_page(None)) {
/mnt/Personal/Nixe/src/interp.rs:20422:            // without a live browser. When a BrowserObject(Page) is available, use
/mnt/Personal/Nixe/src/interp.rs:42639:                        browser.close()
/mnt/Personal/Nixe/src/interp.rs:49386:        assert_eq!(output[2], "unix:///tmp/tallow-browser.sock");
```

Optional matrix search outputs used:

```text
/mnt/Personal/Nixe/docs/mega/tallow-1000x-capability-matrix.md:36:| Stdlib HTTP | HTTP | Partial | `src/stdlib/http.rs`; `stdlib/http.tl`; `docs/tallow-scraper-full-task-list.md` | Source dispatches core HTTP operations; scraper task list leaves HTTP controls open | Add typed request/response contract, timeouts, redirects, compression/body limits, GraphQL templates, and robust error taxonomy. | High |
/mnt/Personal/Nixe/docs/mega/tallow-1000x-capability-matrix.md:37:| Stdlib HTML/JSON primitives | Stdlib/extraction | Implemented | `src/stdlib/html.rs`; `src/stdlib/json.rs`; `stdlib/html.tl`; `stdlib/json.tl`; `tests/stdlib_json.rs` | `cargo test stdlib_json`; HTML selector/text/attr tests exist in source | Connect primitives to manifest-backed extraction schemas and row validation. | High |
/mnt/Personal/Nixe/docs/mega/tallow-1000x-capability-matrix.md:38:| Stdlib surface manifest | Stdlib/developer experience | Missing | Drift found across `stdlib/*.tl`, `src/stdlib/*`, `src/interp.rs`, generated docs | No generated conformance manifest found | Generate API status labels: native-real, native-simulated, inline, sentinel, declared-only, unknown. | High |
/mnt/Personal/Nixe/docs/mega/tallow-1000x-capability-matrix.md:39:| Browser stdlib facade | Browser/developer experience | Missing | `stdlib/browser.tl`; `src/browser/`; `src/interp.rs` | No `src/stdlib/browser.rs` contract layer found | Add a thin browser stdlib facade to stop declaration/runtime/docs drift. | High |
```

## Files changed

- Created/updated only: `/mnt/Personal/Nixe/docs/mega/phase0-agent-reports/agent-02-stdlib-truth.md`
