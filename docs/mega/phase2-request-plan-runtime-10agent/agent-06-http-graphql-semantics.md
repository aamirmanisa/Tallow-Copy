# Agent 06 — HTTP/body/GraphQL execution semantics audit

Timestamp: 2026-06-12
Scope: report-only audit for the next BLK-008 request-plan runtime slice. Static inspection only; no live external network. Edited only this report.

## Files inspected

- `stdlib/http.tl`
- `src/stdlib/http.rs`
- `src/interp.rs`
- `src/stdlib/mod.rs`
- `src/browser/io_uring_http.rs`
- `src/browser/page.rs`
- `src/browser/network.rs`
- `src/browser/http2_fingerprint.rs`
- `schemas/tallow/target-manifest-v2.schema.json`
- `configs/tallow/targets.v2.example.json`
- `scripts/normalize_tallow_targets.py`
- `scripts/build_tallow_request_plan.py`
- `tests/test_phase2_request_plan_builder.py`
- `docs/operations/tallow-request-plan-builder.md`
- representative examples under `examples/`, `scripts/`, and `tallow-search/scripts/`

## Commands / tool queries run

Static inspection used repository search/read tools over the files above. One shell command was run to check scoped worktree state before writing this report:

```text
git status --short -- docs/mega/phase2-request-plan-runtime-10agent src/stdlib/http.rs stdlib/http.tl src/interp.rs src/browser/io_uring_http.rs src/browser/page.rs src/browser/network.rs scripts/build_tallow_request_plan.py scripts/normalize_tallow_targets.py schemas/tallow/target-manifest-v2.schema.json docs/operations/tallow-request-plan-builder.md tests/test_phase2_request_plan_builder.py
```

Output observed before this report write:

```text
 M src/browser/network.rs
 M src/browser/page.rs
 M src/interp.rs
 M src/stdlib/http.rs
?? docs/mega/phase2-request-plan-runtime-10agent/
?? docs/operations/tallow-request-plan-builder.md
?? schemas/tallow/target-manifest-v2.schema.json
?? scripts/build_tallow_request_plan.py
?? scripts/normalize_tallow_targets.py
?? src/browser/io_uring_http.rs
?? tests/test_phase2_request_plan_builder.py
```

I did not reset, stage, stash, or modify source.

## Current semantics by layer

### 1. `stdlib/http.tl` declaration layer

`stdlib/http.tl` is explicitly marked as a stub. It declares:

- `Response { status: u16, body: Bytes, headers: Map<String,String>, url: String, time_ms: u64 }`
- `Client { timeout, user_agent, follow_redirects }`
- `Client.get(url)` delegates to `fetch(url)`
- `Client.post(url, body)` calls `fetch(url, method: .POST, body: body)`

Important mismatch: interpreter `fetch` does not implement named `method` or `body` semantics. Therefore the declaration suggests richer HTTP semantics than direct `fetch` actually has.

### 2. `src/interp.rs` direct `fetch`

Direct `fetch(url)` is GET-only.

Observed behavior:

- Uses `ureq` directly via `agent.get(&url).call()`.
- Ignores any named arguments such as `method: .POST`, `body: ...`, `headers: ...`, etc.
- Does not accept request headers.
- Does not accept request body.
- Uses a fixed 30s base timeout, shortened only by agent-runtime urgency.
- Records idempotency with method hardcoded to `GET`.
- Returns a `Response`-like struct containing `status`, `body`, and `url`; no response headers in the direct-fetch path.
- Wraps successful response in provenance (`NetworkFetch`).

Implication: direct `fetch` cannot execute request-plan `method`, `headers`, `body`, or `graphql` semantics.

### 3. `tallow.http.*` / `http.*` stdlib dispatch

`src/interp.rs` first routes module-qualified calls through `crate::stdlib::dispatch(module, function, positional.clone())`. For `http.get`, `http.post`, `http.put`, and `http.delete`, this means `src/stdlib/http.rs` normally handles the call before the older inline `http.*` match block in `interp.rs` can run.

`src/stdlib/http.rs` implements:

- `http.get(url, ...args)`
- `http.post(url, body?, ...args)`
- `http.put(url, body?, ...args)`
- `http.delete(url, body?, ...args)`
- `http.listen` / `http.server`

Request mapping:

- Headers: every positional `Map` argument is treated as a header map. Header values are converted with `Value::as_string()`.
- Timeout: every positive positional `Int` argument after the URL/body can become timeout milliseconds.
- Named arguments are not preserved by the stdlib router; calls such as `tallow.http.get(url, verify_cert: false)` become positional values and `verify_cert` is effectively ignored.
- `GET`: no request body.
- `POST`: second positional argument is the body string. If no `Content-Type` header is present, runtime adds `Content-Type: text/plain`.
- `PUT`: second positional argument is the body string. No default `Content-Type` is added.
- `DELETE`: body argument is parsed by `http_request`, but the implementation calls `agent.delete(&url).call()` and does not send a body.
- `HEAD` and `PATCH` are in the target-manifest v2 method enum but are not implemented in `src/stdlib/http.rs` dispatch.
- `http.batch` is used by generated/request-plan legacy TL and many examples, but no implementation was found in `src/stdlib/http.rs` or `src/interp.rs`.

Response mapping:

- Returns `Response { status, body, url, headers }` with body converted to `String` via `read_to_string().unwrap_or_default()`.
- Binary or non-UTF-8 responses are lossy/empty-prone in current public Response shape.
- No `time_ms` field is populated by this runtime path despite the stub declaration.

Implication: `http.post` and `http.put` can send string bodies today, but there is no generic object-target request executor that serializes v2 `body.kind`; no `PATCH`/`HEAD`; no per-request method dispatch from request-plan JSON; and `http.batch` is not runtime-backed in inspected code.

### 4. Browser HTTP engine (`src/browser/io_uring_http.rs`)

The high-throughput `HttpEngine` is GET-only:

- `fetch(&self, url)` builds `client.get(url)`.
- `fetch_batch(&self, urls)` builds GET requests only.
- `HttpEngineConfig.default_headers` are global for the engine, not per target.
- It returns `HttpResponse { status, body: Vec<u8>, headers, latency_us, url }`.
- It has adaptive per-domain concurrency, timeout profiling, and circuit-breaker tracking.
- The io_uring variant only pre-connects TCP, then delegates actual HTTP to the default GET engine.

Implication: this engine is useful for a future GET-only request-plan slice, but cannot currently execute POST bodies, GraphQL POSTs, per-target headers, or v2 method variants.

### 5. Browser page fetch/navigation (`src/browser/page.rs`)

Browser navigation and page-context fetch are also GET-centric:

- `navigate(url, WaitUntil)` uses CDP `Page.navigate`; this is browser navigation, not arbitrary request-plan execution.
- `fetch_from_page(url)` evaluates JavaScript `fetch(url, { method: 'GET', credentials: 'include', redirect: 'follow' })`.
- `fetch_batch_from_page(urls)` runs `fetch_from_page` sequentially with 300-800ms random delays.
- `fetch_from_page` truncates response text to 2,000,000 characters.
- No request-plan headers, body, method, or GraphQL payload are accepted by this API.

Implication: browser fallback may be useful for cookie/session-inherited GETs later, but is not a safe generic v2 request executor yet.

### 6. Browser network interception / HAR (`src/browser/network.rs`)

`NetworkInterceptor` is lower-level CDP Fetch plumbing and can represent modified methods/bodies at interception time:

- `InterceptAction::ContinueModified { url, method, headers, post_data }` maps to `Fetch.continueRequest` with `url`, `method`, `headers`, and `postData`.
- It can block and mock requests.
- It is rule-driven and not wired to request-plan execution.

HAR support:

- Records request method, URL, and headers from `Network.requestWillBeSent`.
- Records response status, headers, MIME type, and optionally response body via async `Network.getResponseBody`.
- Does not model request post body in the HAR structs. `HarRequest` lacks `postData`, and request `body_size` is set to `-1`.

Implication: interception proves that CDP can technically alter method/header/postData, but the exposed runtime semantics and artifact model are not sufficient for safe request-plan execution or replay of bodies yet.

### 7. GraphQL contract and examples

Target manifest v2 defines `graphql` metadata as:

- `operation_type`: required, `query` or `mutation`
- optional `operation_name`
- optional `query_ref`
- optional `variables`

Example v2 GraphQL target uses:

- `method: POST`
- `body.kind: json`
- `body.value.query`
- `body.value.variables`
- `body.content_type: application/json`
- `graphql.operation_type: query`
- `graphql.operation_name: Products`
- `graphql.variables` duplicated from body variables

Current normalization/request-plan builder behavior:

- `scripts/normalize_tallow_targets.py` validates allowed GraphQL metadata keys and operation type but does not synthesize request bodies from metadata.
- `scripts/build_tallow_request_plan.py` preserves `body` and `graphql` in request-plan JSON.
- Legacy TL downgrade is blocked when `graphql` metadata is present.

Existing `.tl` examples often use GraphQL as ordinary URL GETs with query parameters (`operationName`, `query`, `variables`) and classify GraphQL by URL text. They do not demonstrate a runtime-native GraphQL POST executor.

Implication: GraphQL is currently metadata-plus-body convention, not execution semantics. A runtime must explicitly define how `graphql` relates to `method`, `body`, `headers`, redaction, and mutation safety.

## Request-plan semantics that are currently unsupported or lossy

Unsupported in inspected runtime paths:

- Direct request-plan JSON consumption by Tallow runtime/launcher.
- `http.batch` runtime implementation, despite generated legacy TL using it.
- `PATCH` and `HEAD` execution through `src/stdlib/http.rs`.
- Per-target headers in batch/high-throughput engines.
- JSON/form/text/bytes body serialization from v2 `body.kind`.
- `bytes_ref` loading and binary response preservation.
- GraphQL body synthesis from `graphql.query_ref` or `graphql.variables`.
- Browser fallback for POST/body/GraphQL requests.
- Request-body artifact/HAR capture.
- Redaction enforcement for request bodies beyond preserving `body.redaction` metadata in request plans.
- Auth resolution from `auth_ref`.
- Policy/allowlist/denylist/robots/rate-limit enforcement during actual request execution.

Lossy or misleading current behavior:

- `stdlib/http.tl` says `Response.body` is `Bytes`; runtime mostly returns `String`.
- `Response.time_ms` is declared but not populated by `src/stdlib/http.rs` or direct `fetch`.
- Named args to `tallow.http.*` are dropped before stdlib dispatch, so `verify_cert`, named `timeout`, named `headers`, etc. do not behave as examples may suggest.
- `http.post` defaults to `text/plain`, which is wrong for JSON/GraphQL unless caller sets `Content-Type` explicitly.
- `GET`/`DELETE` with body cannot be represented reliably.
- Duplicate/multi-value headers cannot be represented by `Map<String,String>`.
- Header case/order is not preserved in most stdlib paths.
- HAR currently cannot replay request bodies.

## Dangerous cases to reject in the next runtime slice

Reject rather than silently downgrade:

1. GraphQL mutations.
   - `graphql.operation_type == "mutation"` should be denied unless a later approval/idempotency design exists.
2. Any method outside the implemented safe subset.
   - Especially `PATCH`, `DELETE`, and `HEAD` until semantics are explicit and locally tested.
3. Bodies on `GET`, `HEAD`, or `DELETE`.
   - Current code does not consistently send or model them.
4. `body.kind: form` and `body.kind: bytes_ref`.
   - No audited serializer/load/redaction path yet.
5. Inline secrets or direct `Authorization` / `Cookie` header injection from manifests.
   - Require `auth_ref` design and explicit approval gates later; for the immediate slice prefer no auth.
6. Hop-by-hop or transport-controlled headers.
   - Reject `Host`, `Content-Length`, `Transfer-Encoding`, `Connection`, `Upgrade`, `Proxy-*`, and `TE` from manifests.
7. Browser fallback modes other than `never`.
   - Browser fallback has separate cookie/session/JS semantics and should be a later slice.
8. External network in tests/gates.
   - Use local mock HTTP servers only for this slice.
9. Unredacted body capture when `body.redaction` is not `hash` or `omit`.
10. URL-policy escapes.
   - Enforce manifest allowlist/denylist before any runtime request; reject loopback/link-local/private IPs unless the test fixture explicitly uses a local mock allowlist.

## Proposed safe subset for the next slice

Implement a narrow request-plan runner that accepts only the following:

### Target shape

- `schema_version: tallow.request_plan.v1`
- `requests[*].url`: `http://127.0.0.1:<port>/...` or allowlisted HTTPS/HTTP in static validation; tests should use local mock only.
- `requests[*].method`: `GET` or `POST`
- `browser_fallback.mode`: absent or `never`
- `auth_ref`: absent
- `artifact_policy.capture_body`: `none` or `redacted`
- `retry`: either absent or a minimal local-only retry policy; do not add retry until error taxonomy mapping is ready.

### Header semantics

- Merge already done by request-plan builder may be trusted only after validation.
- Send simple end-to-end headers as strings.
- Reject transport-controlled headers listed above.
- For POST JSON, ensure `Content-Type: application/json` if absent; reject conflicting content type.
- Preserve `Accept` and `User-Agent` if present.

### Body semantics

- `GET`: `body` absent or `body.kind == "none"` only.
- `POST`: `body.kind == "json"` only for this slice.
- Serialize JSON with deterministic JSON encoding for tests.
- `body.redaction` must be `hash` or `omit`; do not write raw request body to artifacts/logs.
- Reject `form`, `text`, and `bytes_ref` until separate tests define encoding and redaction.

### GraphQL semantics

Treat GraphQL as a constrained POST-JSON convention:

- Allow only `graphql.operation_type == "query"`.
- Require `method == "POST"` for GraphQL metadata in the next slice.
- Require `body.kind == "json"`.
- Require body JSON object to include a string `query` field.
- Optional `operationName`/`operation_name` consistency:
  - if `graphql.operation_name` is present, body should include matching `operationName` or query text should contain `query <operation_name>`; otherwise emit validation warning/error according to strictness.
- `graphql.variables`, if present, must be an object and should match `body.value.variables` when both exist.
- Do not synthesize from `query_ref` yet unless query_ref is local, relative, allowlisted under repo, and separately audited.
- Reject GraphQL over GET for this runtime slice; treat existing URL-encoded GraphQL examples as legacy ordinary GETs without GraphQL metadata.

### Response semantics

- Capture `status`, `headers`, `url`, `elapsed_ms`, and body snippet according to artifact policy.
- Body can be text for this slice, but explicitly mark binary/non-UTF-8 unsupported.
- Preserve error kind separately from HTTP status.
- Do not classify GraphQL application-level `{ "errors": [...] }` as transport failure yet; record it as a response classification field for future extraction logic.

## Recommended serial edits

1. Add a local-only request-plan runtime harness rather than extending legacy `http.batch` first.
   - Suggested entry point: a script or Rust command that consumes `tallow.request_plan.v1` and executes only the safe subset above.
   - Reject unsupported fields with explicit `unsupported_semantics` reasons.
2. Add validator function for execution safety.
   - Check method/body/header/graphql consistency before opening any socket.
   - Enforce policy allowlist/denylist before request execution.
3. Add local mock-server tests.
   - GET with global headers.
   - POST JSON body with `Content-Type: application/json`.
   - POST GraphQL query body with matching `graphql` metadata.
   - Rejection tests for mutation, `PATCH`, `HEAD`, `DELETE` with body, `bytes_ref`, `form`, per-target auth, dangerous headers, and browser fallback.
4. Decide whether to implement `http.batch` or stop generating it.
   - Current builder emits TL containing `http.batch(...)`, but inspected runtime does not define `http.batch`.
   - Either add a GET-only `http.batch(urls, concurrency, headers)` implementation with tests, or change docs/generator wording so legacy TL is syntax-only/check-only until runtime-backed.
5. Do not reuse direct `fetch` for v2 semantics.
   - Direct `fetch` is GET-only and idempotency-keyed as GET.
   - Build an explicit request executor instead.
6. Defer browser fallback and auth.
   - Browser page fetch is currently GET-only and cookie/session-inheriting.
   - Auth requires `auth_ref` resolution and redaction policy before use.

## Validation/gate commands

Use only local/mock tests; no live external network.

Suggested gates after next-slice implementation:

```bash
python3 -m py_compile scripts/build_tallow_request_plan.py scripts/normalize_tallow_targets.py
python3 -m unittest tests.test_phase2_request_plan_builder -v
python3 -m unittest tests.test_phase2_request_plan_runtime_safe_subset -v
cargo test stdlib::http --lib
cargo test browser::network --lib
```

If a Rust/Tallow runner is added, add local mock fixtures for:

```text
GET no body -> 200, header observed
POST json -> server receives JSON and content-type
POST graphql query -> server receives query + variables + operationName
mutation -> rejected before network
PATCH/HEAD/DELETE-with-body -> rejected before network
body.kind form/text/bytes_ref -> rejected before network
Host/Content-Length/Transfer-Encoding headers -> rejected before network
browser_fallback reasoned/always -> rejected before network
```

## Blockers / risks

- `http.batch` appears source-absent despite generated legacy TL and many examples using it.
- Request-plan JSON is producer-preserved but not runtime-consumed.
- `HEAD` and `PATCH` are contract-valid but runtime-unsupported in inspected stdlib HTTP dispatch.
- `GraphQL` metadata has no executor; it is currently descriptive metadata plus separately supplied body convention.
- Response/request body types are inconsistent (`Bytes` in declarations, `String` in interpreter/stdlib HTTP, `Vec<u8>` in browser HTTP engine).
- Named-argument examples can be misleading because stdlib dispatch receives only positional values.
- Browser/CDP layers can mutate requests at a low level, but they are not safely wired to request-plan policy, redaction, or artifacts.
- Existing worktree was already dirty/untracked in relevant paths before this report; no source edits were made by this audit.

## Confidence

High for static source findings on direct `fetch`, `src/stdlib/http.rs`, request-plan builder preservation/downgrade behavior, browser GET-only engine, page-context GET-only fetch, and HAR/request-body limitations.

Medium for `http.batch` absence: repository search found usage in examples and generated TL but no implementation in inspected interpreter/stdlib paths. It may exist in an uninspected generated/binary/alternate runtime path, but it is not present in the primary Rust source paths audited here.
