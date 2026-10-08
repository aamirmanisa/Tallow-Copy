# Agent 04 — P2-001 scraper-critical stdlib parity audit

Repo: `/mnt/Personal/Nixe`  
Scope: P2-001 stdlib declaration/runtime drift for scraper-critical helpers.  
Safety: no live scraping, secrets, destructive actions, deploys, resets, stashes, or reverts.

## Summary

Current module-level manifest generation is not sufficient to close P2-001. A fresh manifest generated in a temp directory reports all present scraper-critical modules as `aligned`, but that only means each module has a `.tl` declaration file, a Rust file, and an API doc page. It does **not** verify function/method parity. Function-level audit found several scraper-critical gaps, especially `browser`, `json`, `fs`, `time`, `log`, `url`, `process`, plus absent first-class `artifact`/`report` helpers.

Relevant worktree note: scoped status showed multiple P2-001 files already modified/untracked (`src/stdlib/{fs,http,process,time}.rs`, `stdlib/{browser,http}.tl`, `tests/stdlib_{dispatch,fs,json,time_log}.rs`, and untracked `scripts/generate_stdlib_surface_manifest.py`, `src/stdlib/browser.rs`, `tests/stdlib_scraper_doctor_cli.rs`, `tests/test_phase2_stdlib_surface_manifest.py`). Because the main worktree is dirty and no isolated implementation worktree was assigned, I did not edit source files. I wrote this report and a proposal patch only under `.hermes/agent-runs/...`.

## Manifest/artifact findings

- `scripts/generate_stdlib_surface_manifest.py` currently defines scraper critical as `{http, html, json, browser, regex, time, env, fs, process}`.
  - Missing from the P2-001 card scope: `log`, `url`, `artifact`, `report`.
  - Includes modules not named by the card (`regex`, `env`).
- The generator builds `names` only from existing declarations/Rust/docs, so absent critical modules like `artifact`/`report` would be invisible instead of counted as gaps.
- Fresh temp manifest output: `modules=43 aligned=20 open_gaps=13`; `--fail-on-drift` exits `2`.
- Checked-in `artifacts/phase2/stdlib_surface_manifest.json` is stale (`generated_at_utc=2026-06-12T21:44:05Z`), still reports `browser` as `rust_module=false`, `status=runtime_or_doc_gap`, while fresh generation sees `src/stdlib/browser.rs` and reports `browser aligned`.
- `target/debug/tallow doctor --stdlib-scraper` currently passes 12 narrow surfaces only: `http.get`, `http.post`, `http.batch`, `Response.text`, `Response.json`, `json.parse`, `html.parse`, `HtmlDocument.select`, `HtmlDocument.text`, `HtmlElement.text`, `HtmlElement.attr`, `time.now`.

## Gap table

| Area | Current declarations | Current runtime/test coverage observed | Gap / risk | Severity | Closure direction |
| --- | --- | --- | --- | --- | --- |
| Manifest scope | Module-level declared/Rust/doc status; scraper critical excludes `log`, `url`, `artifact`, `report`. | Python tests validate counts and HTTP declarations; fresh generation passes tests but reports `open_gaps=13`. | False alignment: function/method drift is hidden; absent critical modules are invisible. | Critical | Add card-scope critical set; include absent critical names; add function/method parity inventory and fail-on-critical-drift. |
| Browser | `stdlib/browser.tl` declares ~165 functions/methods including live browser/page/element APIs and many enterprise helpers. | `src/stdlib/browser.rs` dispatches only non-live contract facades: `surface_manifest`, `pipe_transport_status`, `fallback_boundary`, `fallback_service_status` plus aliases. Browser contract tests cover fail-closed/non-live status. | Most declared browser surface is not represented in stdlib router. Some live browser support may exist elsewhere, but manifest marks the stdlib module aligned without separating contract facade vs live API. | Critical | Split façade declarations from unsupported/live declarations, or add explicit fail-closed dispatch/report entries per browser API. Expand doctor beyond 4 façade functions. |
| JSON | Declares `parse`, `parse_value`, `to_json`, `to_json_pretty`, `JsonValue` methods. | Runtime supports inline `json.parse`/`decode`, `json.stringify`/`encode`, and Rust `json.to_string`; tests cover parse and to_string/stringify. | Declaration names do not match supported names (`to_json*`, `parse_value`, `JsonValue.*` absent/untested). | Critical | Add aliases or fail-closed errors for declared names; update `.tl` to supported names; add tests for every declared JSON helper. |
| FS/artifacts | Declares `read_file`, `read_bytes`, `write_file`, `write_bytes`, `append_file`, `create_file`, `delete_file`, `remove_dir`, `remove_dir_all`, `file_size`, `read_lines`, `temp_dir`, etc. | Runtime covers `read_file`, `write_file`, `rename`, `stat`, `temp_file`, watch helpers; inline covers `exists/is_file/is_dir/read/write/append/copy/mkdir/delete/list_dir`; tests cover a subset. | Name/semantics drift: `append_file` vs `append`; `delete_file` vs `delete`; no `read_bytes`, `create_file`, `file_size`, `read_lines`, `temp_dir`; `write_bytes` inline expects base64-like string, not `Bytes`; `FileInfo` fields differ (`modified_at` vs declared `modified`, no `path/created`). Artifact writing is ad-hoc via file helpers. | Critical | Implement exact aliases or mark unsupported fail-closed; align `FileInfo`; introduce first-class artifact helper module with manifest/report schemas. |
| Time | Declares `Timestamp`, `Duration`, constructors, `parse_iso`, `measure`, timestamp/duration methods. | Runtime dispatch supports `now` (millis int), `sleep(ms)`, `parse`, `format`; inline `monotonic`; tests assert current runtime semantics. | Declaration claims object/Duration model while runtime uses integers and different names (`parse` not `parse_iso`). | High | Choose one contract; either update `.tl` to current scalar helpers or implement Timestamp/Duration wrappers/aliases. |
| Log/reporting | Declares text and structured overloads plus `set_level`, `set_format`, `set_output`. | Runtime inline handles `info/debug/warn/error/fatal` as textual multi-arg output to stderr/test output; privacy pass covers `log.info`; tests cover levels/multiple args. | Structured fields and config functions are declared but absent; no standardized report writer. Manifest does not mark `log` critical. | High | Add `log` to critical scope; implement/configure fail-closed stubs or remove declarations; add report helper module. |
| URL | Declares `URL` object methods and `encode_query`. | Runtime inline supports only `url.parse`, `url.encode`, `url.decode`; `src/stdlib/url.rs` returns `None` for those to fall through and has no method dispatch; no dedicated URL tests found. | Core scraper URL composition helpers (`join`, `query_params`, `with_param`, `encode_query`) are declared but unsupported/untested. Manifest does not mark `url` critical. | Critical | Add `url` to critical scope; implement object methods or fail-closed stubs; add dispatch/typecheck/tests. |
| Process | Declares `Output.exit_code`, `Process` with `wait/kill/is_running`, `exec(cmd,args: []String)`, `spawn(cmd,args: []String)`. | Runtime supports `exec/run` varargs returning `ProcessResult {stdout,stderr,status,success}`, `spawn` returning `ChildProcess`, methods `wait/kill`, `pid`, `exit`. | Type/field/name drift and missing `is_running`. Process execution is scraper-adjacent but should be capability-gated/fail-closed. | High | Align declared `Output/Process` to runtime or vice versa; add `is_running`; enforce/verify can_execute gating. |
| HTTP | Declares top-level GET/POST/PUT/DELETE/batch/listen/server and response/listener methods. | Runtime dispatch and doctor cover core GET/POST/batch/Response methods; legal-pass tests cover network annotation; `checked_function_exists` only covers HTTP. | Best-covered area, but `Response.json` returns text/string, not parsed JSON; `Client` methods route through `fetch` declaration not stdlib; typechecker parity gate covers HTTP only. | Medium | Keep as first green exemplar; add exact response JSON semantics test and expand `checked_function_exists` pattern to other critical modules. |
| HTML | Declares parse/parse_bytes and Document/Element methods. | Runtime dispatch/methods cover core parse/select/text/attr and more; doctor covers five core surfaces. | Better than most, but module manifest does not prove every declared method; method/function inventory needed. | Medium | Add function/method parity manifest entries and tests for remaining declared helpers or mark unsupported. |
| Artifact/report helpers | No `stdlib/artifact.tl`, `stdlib/report.tl`, `src/stdlib/artifact.rs`, or `src/stdlib/report.rs` found. | Existing scripts write artifacts ad hoc via `write_file`, status CSVs, JSON strings, and separate schema/package scripts. | No standard scraper artifact/report API for raw payloads, status rollups, redaction metadata, or manifest emission. | Critical | Create fail-closed local-only `artifact` and `report` modules, schema-backed helpers, and manifest validation tests. |

## Recommended closure order

1. **Fix the gate before implementation**: update manifest critical scope to exactly include `http/html/json/browser/fs/time/log/url/process/artifact/report`; include absent critical modules in `modules`; regenerate `artifacts/phase2/stdlib_surface_manifest.json`.
2. **Add function/method parity inventory**: declarations from `stdlib/*.tl`, dispatch/runtime functions from `src/stdlib/*.rs` plus explicitly documented inline interpreter fallthroughs, and test markers per critical function/method. Fail only on card-critical production surfaces at first.
3. **Classify unsupported declarations**: for each critical module, mark functions as `implemented`, `inline_runtime`, `unsupported_fail_closed`, or `declaration_only_gap`. Browser live APIs should not appear as silently supported.
4. **Close high-impact scraper helpers**: URL (`join`, `encode_query`, params), JSON aliases (`to_json`, `parse_value` or declaration cleanup), FS artifact aliases (`read_bytes`, `append_file`, `delete_file`, `file_size`, `read_lines`, `temp_dir`), and log/report output controls.
5. **Add artifact/report modules**: local-only artifact path creation, status row/report JSON writing, manifest entry emission, redaction/compliance metadata, and schema validation. Keep live upload/destructive retention out of scope/fail-closed.
6. **Expand typecheck/doctor coverage**: `checked_function_exists` should gate all card-critical namespaces, not just HTTP. `tallow doctor --stdlib-scraper` should report every critical helper and fail if any production-critical helper is declaration-only.
7. **Regenerate/validate artifacts and docs**: update generated manifest and docs only after function-level status is truthful.

## Proposal patch

Patch path: `.hermes/agent-runs/tallow-production-kanban-2026-06-22/agent04-p2-001-manifest-scope.patch`

The patch is **not applied** to the dirty main worktree. It proposes the smallest gate hardening I would apply first:

- change `SCRAPER_CRITICAL` in `scripts/generate_stdlib_surface_manifest.py` to the P2-001 card scope;
- include absent critical modules in the generated `modules` list so `artifact`/`report` become visible `unknown` gaps;
- add a unit test asserting the card-scope critical modules are present.

`git apply --check .hermes/agent-runs/tallow-production-kanban-2026-06-22/agent04-p2-001-manifest-scope.patch` passed.

## Commands run

```bash
git status --short && git rev-parse --show-toplevel && git branch --show-current
# dirty main worktree; repo root /mnt/Personal/Nixe; branch master

python3 -B scripts/generate_stdlib_surface_manifest.py --output <tmp>/stdlib_surface_manifest.json
# summary: modules=43 aligned=20 open_gaps=13

python3 -B scripts/generate_stdlib_surface_manifest.py --output <tmp>/manifest.json --fail-on-drift
# rc=2; summary: modules=43 aligned=20 open_gaps=13

python3 -B -m unittest tests.test_phase2_stdlib_surface_manifest -v
# OK: Ran 5 tests

cargo test --test stdlib_dispatch -- --nocapture
# OK: 25 passed

cargo test stdlib::tests --lib -- --nocapture
# OK: 10 passed; 6037 filtered out

cargo test --test stdlib_scraper_doctor_cli -- --nocapture
# OK: 1 passed

target/debug/tallow doctor --stdlib-scraper
# passed=True; summary fail=0 pass=12 total=12

cargo test --test stdlib_json --test stdlib_fs --test stdlib_time_log -- --nocapture
# OK: stdlib_fs 11 passed; stdlib_json 11 passed; stdlib_time_log 10 passed

git status --short -- <P2-001 relevant paths>
# relevant source/test files are already modified/untracked, so source edits were skipped

git apply --check .hermes/agent-runs/tallow-production-kanban-2026-06-22/agent04-p2-001-manifest-scope.patch
# passed
```

## Files created/modified by this agent

- Created: `.hermes/agent-runs/tallow-production-kanban-2026-06-22/agent04-p2-001-stdlib-parity.md`
- Created: `.hermes/agent-runs/tallow-production-kanban-2026-06-22/agent04-p2-001-manifest-scope.patch`

No repo source files were modified by this agent.
