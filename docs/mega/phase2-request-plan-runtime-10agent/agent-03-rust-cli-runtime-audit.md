# Agent 03 Rust CLI/runtime audit: request-plan subcommand

Scope: report-only audit of Rust CLI/runtime surfaces for whether to add a native `request-plan` subcommand now, or avoid it for this Phase 2 slice. Inspected `/mnt/Personal/Nixe/src/main.rs`, HTTP stdlib/interpreter/runtime files, and browser HTTP/runtime surfaces. No source files were edited.

## Summary recommendation

Do not add a native Rust `tallow request-plan` runtime/execution subcommand for this slice yet.

A thin Rust wrapper that only shells out to or ports the existing Python request-plan builder would be feasible, but a native Rust executor is higher risk than it looks because the relevant runtime surfaces are split and currently inconsistent:

- `tallow check` validates the generated legacy TL syntactically/through passes, but does not prove `http.batch` exists at runtime.
- `tallow run` currently fails on the generated safe legacy TL with `runtime error: undefined function: http.batch`.
- Rust HTTP capabilities exist, but are fragmented across interpreter inline `http.*`, `src/stdlib/http.rs`, compiled-runtime FFI `fetch`, and browser-side `io_uring_http` engines.
- The high-throughput browser HTTP engine is GET/url-list oriented and not wired into the CLI/interpreter path that `tallow run` uses.
- Full request-plan semantics include method/body/GraphQL/auth/per-target headers/retry/artifact/browser fallback metadata; none of the existing Rust entrypoints consume that schema directly.

For this slice, keep the Python request-plan builder/guarded TL producer as the implementation surface and treat native Rust CLI work as follow-up after the runtime contract is nailed down and `http.batch` or a real request-plan executor is wired and tested.

## Exact commands and observed outputs

### Focused git status before report write

Command:

```bash
git status --short -- docs/mega/phase2-request-plan-runtime-10agent/agent-03-rust-cli-runtime-audit.md src/main.rs src/stdlib/http.rs src/runtime src/browser/io_uring_http.rs src/browser/http2_fingerprint.rs
```

Output:

```text
 M src/browser/http2_fingerprint.rs
 M src/main.rs
 M src/runtime/browser.rs
 M src/runtime/crypto_ffi.rs
 M src/runtime/enterprise_ffi.rs
 M src/runtime/io_uring_runtime.rs
 M src/runtime/kernel_tune.rs
 M src/runtime/mod.rs
 M src/runtime/transfer_ffi.rs
 M src/stdlib/http.rs
?? src/browser/io_uring_http.rs
```

Note: these source modifications/untracked files pre-existed this audit. I did not edit them.

### Current `tallow` top-level help has no request-plan command

Command:

```bash
./target/debug/tallow --help | sed -n '1,80p'
```

Output:

```text
The Tallow programming language compiler

Usage: tallow [OPTIONS] <COMMAND>

Commands:
  completions      Generate shell completions
  config           Manage Tallow configuration
  doctor           Run Tallow environment diagnostics
  build            Compile a .tl source file
  run              Compile and run a .tl source file
  targets          List all supported compilation targets
  check            Type-check without building
  audit            Generate legal compliance report
  sast             Run static application security testing (SAST taint analysis)
  new              Create a new Tallow project
  lint             Static analysis and linting
  fmt              Format Tallow source files
  doc              Generate documentation from source
  test             Run test files
  repl             Interactive REPL (read-eval-print loop)
  lsp              Start the Language Server Protocol server (for IDE integration)
  version          Print version information
  browser          Browser management commands
  add              Add a dependency to tallow.toml
  remove           Remove a dependency from tallow.toml
  update           Update all dependencies to latest compatible versions
  install          Install dependencies from tallow.lock
  pia              Generate Privacy Impact Assessment report
  sbom             Generate Software Bill of Materials (CycloneDX 1.6 JSON)
  sign             Sign a package archive with Ed25519 + SLSA provenance
  verify           Verify a package archive signature and SLSA provenance
  publish          Publish a package to the registry
  search           Search for packages in the registry
  why              Show why a package is a dependency
  patch            Patch a dependency for local editing
  patch-commit     Commit an edited patch directory back as a named patch
  patch-remove     Remove a patch from the project
  tree             Display the full dependency tree
  cache            Manage the global package cache
  outdated         Show outdated dependencies
  smt-export       Export SMT-LIB2 verification conditions from contract annotations
  hash             Hash a file with BLAKE3
  encrypt          Encrypt a file with AES-256-GCM + Argon2id
  decrypt          Decrypt a file
  copy             Fast file copy — supports s3://bucket/key URLs for cloud storage
  delta-sync       Delta sync between directories
  encrypt-dir      Encrypt an entire directory with AES-256-GCM + Argon2id
  decrypt-dir      Decrypt an entire directory
  discover         Discover peers on local network
  send             Send files or directories over QUIC (encrypted, BLAKE3-verified)
  receive          Receive a file over QUIC (encrypted, BLAKE3-verified)
  pack             Pack a directory into a TWD archive (preserves full folder structure)
  unpack           Unpack a TWD archive to a directory
  relay            Start a TallowTransfer relay server
  signal           Start a signaling server for global peer discovery
  watch            Watch a directory for changes and sync
  audit-transfers  Show transfer audit log
  validate-file    Validate a file's type by magic bytes
  retain           Apply retention policy to a directory
  chat             Start an encrypted chat session
  send-text        Send text directly (no file needed)
  speed-test       Run TallowTransfer speed test (disk, hash, encrypt, compress)
  group-chat       Create a group chat
  share            Share a file or directory via download link (anyone with a browser can download)
  live-view        Share live browser session for remote viewing
  check-deps       Check for undeclared (phantom) dependencies
  licenses         List all dependency licenses (compliance audit)
  vendor           Copy all dependencies into a local vendor directory (air-gap / offline builds)
  workspace        Workspace management subcommands
  ffmpeg           Manage ffmpeg installation
  vault            Encrypted password vault (Bitwarden/KeePass-class, PQC-ready)
  two-way-sync     Two-way sync between directories (better than FreeFileSync/Syncthing conflict resolution)
  tor              Manage Tor daemon instances for anonymous browsing
  daemon           Manage the Tallow daemon
  job              Manage daemon jobs
  help             Print this message or the help of the given subcommand(s)

Options:
  -q, --quiet
          Suppress all non-error output
```

### Current `tallow run` surface

Command:

```bash
./target/debug/tallow run --help
```

Output:

```text
Compile and run a .tl source file

Usage: tallow run [OPTIONS] <FILE> [-- <PROGRAM_ARGS>...]

Arguments:
  <FILE>             
  [PROGRAM_ARGS]...  Arguments to pass to the program (after --)

Options:
      --script
          Run as script with inline dependency declarations
      --target <TARGET>
          Cross-compilation target (e.g. arm64-linux, wasm, macos)
      --contracts <CONTRACTS>
          Enable/disable contract assertions (default: on) [default: on]
  -q, --quiet
          Suppress all non-error output
  -v, --verbose
          Show verbose output
      --no-color
          Disable colored output [env: NO_COLOR=]
      --parser-mode <PARSER_MODE>
          Parser mode: `recover` reports all parse errors, `fast` fails on first parse error [env: TALLOW_PARSER_MODE=] [default: recover] [possible values: recover, fast]
      --throughput-threads <THROUGHPUT_THREADS>
          Throughput worker count for rayon-backed compiler pipeline work [env: TALLOW_THROUGHPUT_THREADS=]
  -h, --help
          Print help
```

### Current `tallow check` surface

Command:

```bash
./target/debug/tallow check --help
```

Output:

```text
Type-check without building

Usage: tallow check [OPTIONS] <FILE>

Arguments:
  <FILE>  

Options:
      --format <FORMAT>
          Output format: text, json, or sarif [default: text]
  -q, --quiet
          Suppress all non-error output
  -v, --verbose
          Show verbose output
      --no-color
          Disable colored output [env: NO_COLOR=]
      --parser-mode <PARSER_MODE>
          Parser mode: `recover` reports all parse errors, `fast` fails on first parse error [env: TALLOW_PARSER_MODE=] [default: recover] [possible values: recover, fast]
      --throughput-threads <THROUGHPUT_THREADS>
          Throughput worker count for rayon-backed compiler pipeline work [env: TALLOW_THROUGHPUT_THREADS=]
  -h, --help
          Print help
```

### Unknown native request-plan subcommand

Command:

```bash
./target/debug/tallow request-plan --help
```

Output:

```text
error: unrecognized subcommand 'request-plan'

Usage: tallow [OPTIONS] <COMMAND>

For more information, try '--help'.
```

### Source search count in `src/main.rs`

Command:

```bash
python3 - <<'PY'
from pathlib import Path
p=Path('src/main.rs')
s=p.read_text()
for needle in ('RequestPlan', 'request-plan', 'request_plan'):
    print(f'{needle}: {s.count(needle)}')
PY
```

Output:

```text
RequestPlan: 0
request-plan: 0
request_plan: 0
```

### Existing generated legacy TL checks but does not run

Command:

```bash
./target/debug/tallow check artifacts/phase2/request-plans/get-only-legacy-safe.legacy-http-batch.tl
```

Output:

```text
check passed: 1 items, 0 warning(s)
```

Command:

```bash
./target/debug/tallow run artifacts/phase2/request-plans/get-only-legacy-safe.legacy-http-batch.tl
```

Output:

```text
runtime error: undefined function: http.batch
```

This is the most important runtime finding: the legacy TL proof currently verifies `check`, but `run` fails because `http.batch` is not implemented in the interpreter/runtime path.

### Existing Python request-plan builder surface

Command:

```bash
python3 scripts/build_tallow_request_plan.py --help
```

Output:

```text
usage: build_tallow_request_plan.py [-h] --manifest MANIFEST [--output OUTPUT]
                                    [--report-path REPORT_PATH]
                                    [--write-report-default]
                                    [--legacy-tl-output LEGACY_TL_OUTPUT]
                                    [--legacy-concurrency LEGACY_CONCURRENCY]

Build a Tallow Phase 2 request plan from target-manifest v2

options:
  -h, --help            show this help message and exit
  --manifest MANIFEST   Input tallow.target_manifest.v2 JSON artifact
  --output OUTPUT       Output request-plan JSON path
  --report-path REPORT_PATH
                        Optional request-plan report path
  --write-report-default
                        Write a default sibling report when --report-path is
                        omitted
  --legacy-tl-output LEGACY_TL_OUTPUT
                        Optional legacy http.batch TL output. Fails with exit
                        2 if downgrade is lossy
  --legacy-concurrency LEGACY_CONCURRENCY
                        Concurrency value used in generated legacy TL
```

## Source findings

### `src/main.rs`: CLI and run/check flow

Relevant locations:

- `Command` enum starts near `src/main.rs:103`.
- `Run` variant is defined at `src/main.rs:139-159`.
- `Check` variant is defined at `src/main.rs:162-170`.
- Main command dispatch starts at `src/main.rs:2272`.
- File-oriented compiler commands share a large grouped arm at `src/main.rs:7889-7895`: `Build | Run | Check | Audit | Lint | Pia | Sast`.
- That grouped arm runs lex, parser, import resolution, typecheck, legal/privacy/agent/safety and many additional passes before command-specific behavior.
- `Command::Check` reports diagnostics and exits without executing (`src/main.rs:8234-8280`).
- `Command::Run` sets up auto-install, Ctrl-C, then executes with `Interpreter::new()` and `interp.run(&program)` (`src/main.rs:8380-8437`).

Implication for a native `request-plan` subcommand:

- Adding a subcommand is mechanically easy in Clap, but this CLI file is already very large and heavily multiplexed.
- A request-plan builder consuming JSON should not be bolted into the existing file-oriented TL compile arm unless it first creates a TL file and then intentionally re-enters `check/run`.
- A request-plan executor would need a separate path, because the existing `Run` path executes TL AST through the interpreter, not JSON request-plan objects.

### `src/stdlib/http.rs`: HTTP stdlib dispatch

Implemented dispatch names at `src/stdlib/http.rs:23-35`:

- `get`
- `post`
- `put`
- `delete`
- `listen`
- `server` alias to `listen`
- `Client` / `Server` intentionally fall through to inline interpreter handling

Notably absent:

- `batch`
- generic `request` despite typechecker mention elsewhere
- request-plan JSON ingestion/execution

Client behavior:

- Uses `ureq`.
- Supports optional proxy via `TALLOW_PROXY` or `TALLOW_TOR` (`src/stdlib/http.rs:52-68`).
- Builds per-call/shared agents with timeouts (`src/stdlib/http.rs:70-123`).
- `get`, `post`, `put`, `delete` return `Response` structs with `status`, `body`, `url`, `headers`.

Server behavior:

- `listen` binds `127.0.0.1:<port>` and stores listeners globally.
- Listener methods include `accept`, `respond`, and `close`.

Implication:

- The stdlib has enough for simple single HTTP operations but not enough for request-plan execution semantics.
- The generated legacy TL currently calls `http.batch`, which this file does not dispatch.

### `src/interp.rs`: inline runtime behavior used by `tallow run`

Relevant locations:

- Built-in `fetch` starts around `src/interp.rs:3324` and performs a `ureq` GET with agent runtime budget/idempotency hooks.
- Inline `http.get`, `http.post`, `http.put`, `http.delete` handling starts around `src/interp.rs:7889`.
- Inline `http.Client` / `http.Server` constructors are handled around `src/interp.rs:7970`.

Observed behavior confirms the interpreter path does not implement `http.batch`:

```text
runtime error: undefined function: http.batch
```

Implication:

- `tallow check` is insufficient as the only validation gate for generated legacy TL because it does not guarantee runtime dispatch coverage.
- Before claiming a Rust/TL request-plan runtime path, either `http.batch` must be implemented in the interpreter/stdlib path or the request-plan must avoid generating `http.batch` TL.

### `src/runtime/fetch.rs`: compiled-binary FFI fetch surface

Implemented FFI functions:

- `tallow_fetch(url)` GET-only
- `tallow_response_status(handle)`
- `tallow_response_body(handle)`
- `tallow_response_url(handle)`
- `tallow_response_free(handle)`

Implication:

- This is a compiled-binary equivalent of simple `fetch()`, not a request-plan executor.
- It has no batch API, no methods beyond GET, no per-target headers/body/auth/retry/artifact policy.

### `src/runtime/browser.rs` and `src/runtime/mod.rs`: browser runtime surface

`src/runtime/mod.rs` exposes a global current-thread Tokio runtime for FFI wrappers. `src/runtime/browser.rs` wraps CDP/browser operations with `extern "C"` functions and `get_runtime().block_on(...)` bridging.

Implication:

- Browser automation is available as compiled runtime wrappers, but request-plan browser fallback policy is not wired as a plan executor.
- A native request-plan executor that honors browser fallback would need to integrate this CDP/browser layer or higher-level browser modules, not just HTTP stdlib.

### `src/runtime/io_uring_runtime.rs`: I/O runtime surface

This file is an async file I/O abstraction with optional Linux `io-uring-backend` feature support and Tokio fallback. It exposes:

- `is_available()`
- `backend_name()`
- async `read_file`, `write_file`, `append_file`

Implication:

- This is not the HTTP request runtime. It can help with artifact/file I/O later, but it does not justify a native request-plan HTTP subcommand by itself.

### `src/browser/io_uring_http.rs`: high-throughput browser HTTP engine

Capabilities:

- `HttpEngineConfig` includes max connections, connect/request timeouts, HTTP/2 flag, user-agent, default headers, max concurrent requests.
- `HttpEngine::fetch(&self, url)` performs GET with default headers, circuit breaker, adaptive timeout classification.
- `HttpEngine::fetch_batch(&self, urls)` concurrently fetches URL strings and returns ordered results.
- Linux `IoUringHttpEngine` is behind `#[cfg(all(target_os = "linux", feature = "io-uring-backend"))]`.
- Comments explicitly say it is not full raw HTTP-over-io_uring; TLS/HTTP framing still goes through reqwest/tokio.

Limitations versus request-plan v1:

- URL-list GET oriented.
- Default/global headers, not clear per-target header/body/auth handling.
- No direct request-plan JSON schema ingestion.
- No direct CLI or interpreter wiring found for `tallow run`.
- No artifact policy, browser fallback policy, GraphQL/body semantics, or downgrade/lossiness reporting.

Implication:

- This engine is a promising later implementation substrate for direct Rust execution, but adopting it now as a native subcommand would require schema mapping, non-GET support, per-target metadata, output artifact contracts, and tests.

### `src/browser/http2_fingerprint.rs`: stealth/fingerprint support

Capabilities:

- Browser HTTP/2 SETTINGS profiles for Chrome, Firefox, Safari.
- Pseudo-header and regular header order helpers.
- Feature-gated `stealth-http` integration comments.

Implication:

- Useful for future high-fidelity direct HTTP execution, but not currently part of `tallow.http` or request-plan CLI execution.

## Feasibility/risk matrix

### Option A: Add native Rust `tallow request-plan build` now as a pure builder

Feasibility: medium.

Pros:

- Clap subcommand addition is straightforward.
- Rust has `serde_json` dependencies available in the repo.
- Could port the Python builder's manifest-to-plan transform.

Risks/costs:

- Duplicates the already-working Python builder unless the Python implementation is retired.
- Requires reimplementing downgrade compatibility and report behavior exactly.
- Adds churn to `src/main.rs`, which is already very large.
- Does not solve runtime execution; users may infer more support than exists.

Assessment: acceptable only as a thin wrapper or exact port, but low value for this slice.

### Option B: Add native Rust `tallow request-plan run` now

Feasibility: low for this slice.

Risks/costs:

- Must consume `tallow.request_plan.v1` JSON directly.
- Must support per-target method/body/GraphQL/auth/headers/retry/artifact/browser fallback semantics.
- Current `tallow run` interpreter does not even implement generated legacy `http.batch`.
- Existing high-throughput `HttpEngine` is not wired to CLI/interpreter and appears GET/url-list focused.
- Browser fallback would require integrating browser runtime/CDP policy, not just HTTP.
- Needs a new output/artifact contract and targeted tests.

Assessment: avoid now.

### Option C: Keep Python request-plan builder now; defer Rust runtime

Feasibility: high.

Pros:

- Existing script exposes the needed builder/report/downgrade-fail surface.
- Python script can continue preserving metadata and refusing lossy legacy TL.
- Avoids accidental runtime claims that current Rust cannot satisfy.
- Makes the `http.batch` runtime gap explicit instead of burying it under a new CLI command.

Risks/costs:

- Requires documenting that the Python path is the current producer, not full native runtime proof.
- Legacy TL generation remains non-runnable until `http.batch` is implemented or generator changes.

Assessment: best choice for this slice.

## Follow-up recommendations

1. Add a targeted runtime test for the generated legacy TL that asserts current behavior or desired behavior. Today:
   - `tallow check ...legacy-http-batch.tl` passes.
   - `tallow run ...legacy-http-batch.tl` fails with `undefined function: http.batch`.

2. Decide whether legacy TL should:
   - stop emitting `http.batch` until it exists, or
   - implement `http.batch(urls, concurrency, headers)` in the interpreter/stdlib path.

3. If implementing `http.batch`, wire it where `tallow run` actually dispatches:
   - interpreter inline call path and/or `src/stdlib/http.rs` dispatch, depending on the intended canonical stdlib dispatch route.

4. Only after `http.batch` or a direct request-plan executor exists, consider a native Rust subcommand:
   - `tallow request-plan build` for schema transform/reporting, and/or
   - `tallow request-plan run` for direct execution.

5. If a native executor is later added, base it on an explicit `RequestPlan` Rust model and targeted fixture tests, not on ad hoc JSON traversal in `src/main.rs`.

## Bottom line

Current Rust CLI/runtime surfaces do not support a native request-plan runtime claim. A Rust subcommand can be added mechanically, but adding it now would likely create a misleading interface unless it is limited to a thin producer wrapper. For Phase 2, the safer path is to continue using the Python request-plan builder, document the `http.batch` runtime gap, and defer native Rust CLI/runtime execution until the HTTP batch/request-plan execution contract is implemented and verified.
