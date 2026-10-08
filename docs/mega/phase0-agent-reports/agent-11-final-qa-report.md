# Agent 11 — Final QA

## Verdict

QA verdict: **integration accepted, with Phase 1 gate remaining open/blocked**.

The integrated Phase 0/1 docs are consistent with the agent reports I reviewed, do not overclaim Tallow production readiness, and correctly keep source-present/runtime-unverified areas downgraded. BLK-020 exists and accurately captures the Linux cargo compile blocker. The capability status schema is valid JSON. A fresh `cargo check -q` still fails quickly with the expected `libc` and xattr compile errors.

## Checks performed

- Read the required integrated docs:
  - `docs/mega/tallow-1000x-capability-matrix.md`
  - `docs/mega/tallow-1000x-blocker-register.md`
  - `docs/mega/tallow-1000x-system-map.md`
  - `docs/mega/tallow-1000x-phase-execution-log.md`
  - `schemas/tallow/capability-status.schema.json`
  - `docs/mega/phase0-agent-reports/agent-10-integration-report.md`
- Read the Phase 0/1 source reports for consistency checking:
  - `agent-01-compiler-runtime-truth.md`
  - `agent-02-stdlib-truth.md`
  - `agent-03-browser-truth.md`
  - `agent-04-scraper-ops-truth.md`
  - `agent-05-self-host-truth.md`
  - `agent-06-doctor-toolchain-report.md`
  - `agent-07-smoke-ladder-report.md`
  - `agent-08-capability-status-schema.md`
  - `agent-09-execution-log-report.md`
- Searched integrated mega docs for production-readiness / implemented-overclaim anchors.
- Validated `schemas/tallow/capability-status.schema.json` JSON syntax with `python3 -m json.tool`.
- Ran quick `cargo check -q` because the build was likely cached and expected to fail quickly on BLK-020.
- Did **not** run browser/live/scraper scripts.
- Did **not** revert or edit any dirty-worktree content outside this report.

## Findings

1. **Integration matches Phase 0/1 reports.**
   - Agent 10 consumed Agents 01-09 and the shared docs reflect their major findings: Linux compile failure, Windows runtime/PATH blockers, stdlib declaration/runtime drift, missing browser stdlib facade, CDP pipe not implemented, self-host scoped as prototype, transitional scraper ops, and open smoke/doctor gate.

2. **No production-readiness overclaim found in the integrated docs.**
   - System map explicitly says this is report-only integration and does not convert source-present capabilities into runtime-verified capabilities.
   - Phase execution log says not to advance performance or production-readiness claims until Phase 1 doctor/smoke checks pass and BLK-020 is fixed.
   - Blocker register states blockers must be fixed, downgraded, or accepted before later production-readiness claims.
   - The only `Implemented` capability row found in the Tallow matrix body is the Firecrawl API/SDK ergonomics reference, which is scoped as a comparison/reference baseline rather than a Tallow production capability.

3. **BLK-020 exists and is accurate.**
   - `docs/mega/tallow-1000x-blocker-register.md` contains BLK-020 as `P0 | Linux compile / verification substrate`.
   - It accurately cites unresolved `libc` references in `src/browser/dpi_bypass.rs` and `src/browser/network_stealth.rs` plus the `src/stdlib/platform/unix/xattr.rs:21` `&XAttrs` iterator error.
   - Fresh `cargo check -q` reproduced exit code `101`; the tail includes unresolved `libc` references and the xattr `E0277` iterator diagnostic.

4. **Capability matrix downgrades source-present/runtime-unverified areas appropriately.**
   - Compiler lexer/parser/typechecker: `Partial`, compile/test blocked.
   - Interpreter/stdlib dispatch: `Partial`, tests blocked and drift/stubs noted.
   - Native codegen/runtime FFI: `Partial`, FFI mismatch and compile blockage noted.
   - CLI command surface: `Partial`, source exists but runtime verification blocked.
   - Self-host compiler: `Partial`, explicitly a bootstrap prototype.
   - Stdlib HTTP and HTML/JSON: `Partial`, declaration/runtime drift noted.
   - Stdlib surface manifest and browser stdlib facade: `Missing`.
   - Browser/CDP core: `Partial`; CDP pipe transport: `Stubbed`.
   - HTTP-first/adaptive crawling, browser fallback/session reuse, launcher/queue/report schemas/extraction/compliance/benchmarks/proving grounds: mostly `Partial` or `Missing`, with upgrade needs rather than production claims.

5. **JSON syntax is valid.**
   - `python3 -m json.tool schemas/tallow/capability-status.schema.json` succeeded and printed `valid JSON`.

6. **Minor non-blocking QA note.**
   - The matrix legend defines `Implemented` as “code or scripts exist and appear wired,” not “production-ready.” That is acceptable because the matrix evidence and gate text repeatedly prevent promotion to production-readiness without runtime verification.

## Gate decision

**Gate decision: Phase 1 remains open / do not advance.**

Required before advancing to performance, browser-live, benchmark, 1000x, or production-readiness claims:

- Close or explicitly waive BLK-001 / BLK-002 / BLK-006 for Windows runtime/PATH/smoke evidence.
- Close BLK-020 on Linux by making root `cargo check` and targeted non-live compiler/browser tests compile.
- Keep source-present capabilities downgraded until fresh-shell doctor/smoke/cargo evidence is green.

## Commands run and exact outputs

### JSON syntax validation

Command:

```sh
python3 -m json.tool schemas/tallow/capability-status.schema.json >/dev/null && printf 'valid JSON\n'
```

Working directory: `/mnt/Personal/Nixe`

Exit code: `0`

Output:

```text
valid JSON
```

### Quick cargo check, first tail

Command:

```sh
set -o pipefail; cargo check -q 2>&1 | tail -n 100
```

Working directory: `/mnt/Personal/Nixe`

Exit code: `101`

Output:

```text
--> src/browser/proxy_intelligence.rs:609:9
    |
609 |         domain: Option<&str>,
    |         ^^^^^^ help: if this is intentional, prefix it with an underscore: `_domain`

warning: unused variable: `proxy`
    --> src/browser/proxy_intelligence.rs:1156:17
     |
1156 |         for (i, proxy) in pool.proxies.iter().enumerate() {
     |                 ^^^^^ help: if this is intentional, prefix it with an underscore: `_proxy`

warning: unused variable: `compliance`
    --> src/browser/scheduler.rs:1462:9
     |
1462 |     let compliance = resolve_compliance_policy(job);
     |         ^^^^^^^^^^ help: if this is intentional, prefix it with an underscore: `_compliance`

error[E0433]: cannot find module or crate `libc` in this scope
  --> src/browser/network_stealth.rs:86:51
   |
86 |             std::mem::size_of::<libc::c_int>() as libc::socklen_t,
   |                                                   ^^^^ use of unresolved module or unlinked crate `libc`
   |
   = help: if you wanted to use a crate named `libc`, use `cargo add libc` to add it to your `Cargo.toml`

error[E0433]: cannot find module or crate `libc` in this scope
   --> src/browser/dpi_bypass.rs:232:63
    |
232 |                         libc::send(fd, buf.as_ptr() as *const libc::c_void, 1, libc::MSG_OOB)
    |                                                               ^^^^ use of unresolved module or unlinked crate `libc`
    |
    = help: if you wanted to use a crate named `libc`, use `cargo add libc` to add it to your `Cargo.toml`

error[E0433]: cannot find module or crate `libc` in this scope
  --> src/browser/network_stealth.rs:86:33
   |
86 |             std::mem::size_of::<libc::c_int>() as libc::socklen_t,
   |                                 ^^^^ use of unresolved module or unlinked crate `libc`
   |
   = help: if you wanted to use a crate named `libc`, use `cargo add libc` to add it to your `Cargo.toml`

error[E0433]: cannot find module or crate `libc` in this scope
  --> src/browser/network_stealth.rs:70:18
   |
70 |         let ttl: libc::c_int = profile.ttl() as libc::c_int;
   |                  ^^^^ use of unresolved module or unlinked crate `libc`
   |
   = help: if you wanted to use a crate named `libc`, use `cargo add libc` to add it to your `Cargo.toml`

error[E0433]: cannot find module or crate `libc` in this scope
  --> src/browser/network_stealth.rs:70:49
   |
70 |         let ttl: libc::c_int = profile.ttl() as libc::c_int;
   |                                                 ^^^^ use of unresolved module or unlinked crate `libc`
   |
   = help: if you wanted to use a crate named `libc`, use `cargo add libc` to add it to your `Cargo.toml`

error[E0433]: cannot find module or crate `libc` in this scope
  --> src/browser/network_stealth.rs:85:40
   |
85 |             &tfo as *const _ as *const libc::c_void,
   |                                        ^^^^ use of unresolved module or unlinked crate `libc`
   |
   = help: if you wanted to use a crate named `libc`, use `cargo add libc` to add it to your `Cargo.toml`

error[E0433]: cannot find module or crate `libc` in this scope
  --> src/browser/network_stealth.rs:76:51
   |
76 |             std::mem::size_of::<libc::c_int>() as libc::socklen_t,
   |                                                   ^^^^ use of unresolved module or unlinked crate `libc`
   |
   = help: if you wanted to use a crate named `libc`, use `cargo add libc` to add it to your `Cargo.toml`

error[E0433]: cannot find module or crate `libc` in this scope
  --> src/browser/network_stealth.rs:80:18
   |
80 |         let tfo: libc::c_int = 1;
   |                  ^^^^ use of unresolved module or unlinked crate `libc`
   |
   = help: if you wanted to use a crate named `libc`, use `cargo add libc` to add it to your `Cargo.toml`

error[E0433]: cannot find module or crate `libc` in this scope
  --> src/browser/network_stealth.rs:75:40
   |
75 |             &ttl as *const _ as *const libc::c_void,
   |                                        ^^^^ use of unresolved module or unlinked crate `libc`
   |
   = help: if you wanted to use a crate named `libc`, use `cargo add libc` to add it to your `Cargo.toml`

error[E0433]: cannot find module or crate `libc` in this scope
  --> src/browser/network_stealth.rs:76:33
   |
76 |             std::mem::size_of::<libc::c_int>() as libc::socklen_t,
   |                                 ^^^^ use of unresolved module or unlinked crate `libc`
   |
   = help: if you wanted to use a crate named `libc`, use `cargo add libc` to add it to your `Cargo.toml`

Some errors have detailed explanations: E0277, E0433.
For more information about an error, try `rustc --explain E0277`.
error: could not compile `tallow` (lib) due to 18 previous errors; 20 warnings emitted
```

### Quick cargo check, extended tail to capture xattr diagnostic

Command:

```sh
set -o pipefail; cargo check -q 2>&1 | tail -n 180
```

Working directory: `/mnt/Personal/Nixe`

Exit code: `101`

Output:

```text
= help: if you wanted to use a crate named `libc`, use `cargo add libc` to add it to your `Cargo.toml`

error[E0433]: cannot find module or crate `libc` in this scope
  --> src/browser/network_stealth.rs:81:9
   |
81 |         libc::setsockopt(
   |         ^^^^ use of unresolved module or unlinked crate `libc`
   |
   = help: if you wanted to use a crate named `libc`, use `cargo add libc` to add it to your `Cargo.toml`

error[E0433]: cannot find module or crate `libc` in this scope
  --> src/browser/network_stealth.rs:83:13
   |
83 |             libc::IPPROTO_TCP,
   |             ^^^^ use of unresolved module or unlinked crate `libc`
   |
   = help: if you wanted to use a crate named `libc`, use `cargo add libc` to add it to your `Cargo.toml`

error[E0277]: `&XAttrs` is not an iterator
  --> src/stdlib/platform/unix/xattr.rs:21:17
   |
21 |     for attr in &attrs {
   |                 ^^^^^^ `&XAttrs` is not an iterator
   |
   = help: the trait `std::iter::Iterator` is not implemented for `&XAttrs`
   = note: `std::iter::Iterator` is implemented for `&mut XAttrs`, but not for `&XAttrs`
   = note: required for `&XAttrs` to implement `IntoIterator`
help: consider removing the leading `&`-reference
   |
21 -     for attr in &attrs {
21 +     for attr in attrs {
   |

warning: value assigned to `frame_id_confirmed` is never read
   --> src/browser/page.rs:174:38
    |
174 |         let mut frame_id_confirmed = false;
    |                                      ^^^^^ this value is reassigned later and never used
...
196 |                 frame_id_confirmed = !frame_id.is_empty();
    |                 ----------------------------------------- `frame_id_confirmed` is overwritten here before the previous value is read
    |
    = note: `#[warn(unused_assignments)]` (part of `#[warn(unused)]`) on by default

warning: unused variable: `elapsed`
  --> src/browser/advanced_stealth.rs:92:13
   |
92 |         let elapsed = start.elapsed().as_millis() as u64;
   |             ^^^^^^^ help: if this is intentional, prefix it with an underscore: `_elapsed`
   |
   = note: `#[warn(unused_variables)]` (part of `#[warn(unused)]`) on by default

warning: value assigned to `state` is never read
   --> src/browser/autonomous.rs:292:17
    |
292 |                 state = ScraperState::Fetching;
    |                 ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^ this value is reassigned later and never used
...
306 |                 state = classify_response(last_status, &last_body);
    |                 -------------------------------------------------- `state` is overwritten here before the previous value is read

warning: unused variable: `path`
   --> src/browser/dpi_bypass.rs:508:42
    |
508 |             ProtocolMimicry::WebSocket { path } => vec![
    |                                          ^^^^ help: try ignoring the field: `path: _`

warning: unused variable: `service`
   --> src/browser/dpi_bypass.rs:514:37
    |
514 |             ProtocolMimicry::Grpc { service } => vec![
    |                                     ^^^^^^^ help: if this is intentional, prefix it with an underscore: `_service`

warning: unused variable: `headless`
   --> src/browser/process.rs:708:34
    |
708 | pub fn find_chrome_path_for_mode(headless: bool) -> PathBuf {
    |                                  ^^^^^^^^ help: if this is intentional, prefix it with an underscore: `_headless`

warning: unused variable: `domain`
   --> src/browser/proxy_intelligence.rs:609:9
    |
609 |         domain: Option<&str>,
    |         ^^^^^^ help: if this is intentional, prefix it with an underscore: `_domain`

warning: unused variable: `proxy`
    --> src/browser/proxy_intelligence.rs:1156:17
     |
1156 |         for (i, proxy) in pool.proxies.iter().enumerate() {
     |                 ^^^^^ help: if this is intentional, prefix it with an underscore: `_proxy`

warning: unused variable: `compliance`
    --> src/browser/scheduler.rs:1462:9
     |
1462 |     let compliance = resolve_compliance_policy(job);
     |         ^^^^^^^^^^ help: if this is intentional, prefix it with an underscore: `_compliance`

error[E0433]: cannot find module or crate `libc` in this scope
  --> src/browser/network_stealth.rs:86:51
   |
86 |             std::mem::size_of::<libc::c_int>() as libc::socklen_t,
   |                                                   ^^^^ use of unresolved module or unlinked crate `libc`
   |
   = help: if you wanted to use a crate named `libc`, use `cargo add libc` to add it to your `Cargo.toml`

error[E0433]: cannot find module or crate `libc` in this scope
   --> src/browser/dpi_bypass.rs:232:63
    |
232 |                         libc::send(fd, buf.as_ptr() as *const libc::c_void, 1, libc::MSG_OOB)
    |                                                               ^^^^ use of unresolved module or unlinked crate `libc`
    |
    = help: if you wanted to use a crate named `libc`, use `cargo add libc` to add it to your `Cargo.toml`

error[E0433]: cannot find module or crate `libc` in this scope
  --> src/browser/network_stealth.rs:86:33
   |
86 |             std::mem::size_of::<libc::c_int>() as libc::socklen_t,
   |                                 ^^^^ use of unresolved module or unlinked crate `libc`
   |
   = help: if you wanted to use a crate named `libc`, use `cargo add libc` to add it to your `Cargo.toml`

error[E0433]: cannot find module or crate `libc` in this scope
  --> src/browser/network_stealth.rs:70:18
   |
70 |         let ttl: libc::c_int = profile.ttl() as libc::c_int;
   |                  ^^^^ use of unresolved module or unlinked crate `libc`
   |
   = help: if you wanted to use a crate named `libc`, use `cargo add libc` to add it to your `Cargo.toml`

error[E0433]: cannot find module or crate `libc` in this scope
  --> src/browser/network_stealth.rs:70:49
   |
70 |         let ttl: libc::c_int = profile.ttl() as libc::c_int;
   |                                                 ^^^^ use of unresolved module or unlinked crate `libc`
   |
   = help: if you wanted to use a crate named `libc`, use `cargo add libc` to add it to your `Cargo.toml`

error[E0433]: cannot find module or crate `libc` in this scope
  --> src/browser/network_stealth.rs:85:40
   |
85 |             &tfo as *const _ as *const libc::c_void,
   |                                        ^^^^ use of unresolved module or unlinked crate `libc`
   |
   = help: if you wanted to use a crate named `libc`, use `cargo add libc` to add it to your `Cargo.toml`

error[E0433]: cannot find module or crate `libc` in this scope
  --> src/browser/network_stealth.rs:76:51
   |
76 |             std::mem::size_of::<libc::c_int>() as libc::socklen_t,
   |                                                   ^^^^ use of unresolved module or unlinked crate `libc`
   |
   = help: if you wanted to use a crate named `libc`, use `cargo add libc` to add it to your `Cargo.toml`

error[E0433]: cannot find module or crate `libc` in this scope
  --> src/browser/network_stealth.rs:80:18
   |
80 |         let tfo: libc::c_int = 1;
   |                  ^^^^ use of unresolved module or unlinked crate `libc`
   |
   = help: if you wanted to use a crate named `libc`, use `cargo add libc` to add it to your `Cargo.toml`

error[E0433]: cannot find module or crate `libc` in this scope
  --> src/browser/network_stealth.rs:75:40
   |
75 |             &ttl as *const _ as *const libc::c_void,
   |                                        ^^^^ use of unresolved module or unlinked crate `libc`
   |
   = help: if you wanted to use a crate named `libc`, use `cargo add libc` to add it to your `Cargo.toml`

error[E0433]: cannot find module or crate `libc` in this scope
  --> src/browser/network_stealth.rs:76:33
   |
76 |             std::mem::size_of::<libc::c_int>() as libc::socklen_t,
   |                                 ^^^^ use of unresolved module or unlinked crate `libc`
   |
   = help: if you wanted to use a crate named `libc`, use `cargo add libc` to add it to your `Cargo.toml`

Some errors have detailed explanations: E0277, E0433.
For more information about an error, try `rustc --explain E0277`.
error: could not compile `tallow` (lib) due to 18 previous errors; 20 warnings emitted
```

## Files changed

- Created `/mnt/Personal/Nixe/docs/mega/phase0-agent-reports/agent-11-final-qa-report.md`.
- No other files were intentionally modified.
