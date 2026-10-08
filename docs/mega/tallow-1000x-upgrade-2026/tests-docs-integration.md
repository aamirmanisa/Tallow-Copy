# Tallow 1000x Upgrade — Tests / Docs / Examples / Browser-Test-Matrix Audit

> Audit scope: `tests/`, `docs/` (truth-spine), `examples/`, `apps/`, plus the browser
> test matrix gating. READ-ONLY — no build, no commit, no source edits. All claims cite
> `file:line` against the current (2026-08-13) dirty worktree (`git status --short` = 729
> changed lines). Where a claim rests on a historical report rather than a freshly run
> suite, that is called out explicitly.

---

## 1. Test suites: pass vs fail

### 1.1 The five audited browser/stdlib suites

| Suite | Tests in current file | Status (evidence) |
| --- | --- | --- |
| `tests/browser_contracts.rs` | 5 (`stdlib_browser_facade_routes_contract_status`, `stdlib_browser_facade_reports_pipe_fail_closed`, `stdlib_browser_facade_reports_phase4_fallback_service_status`, `browser_process_rejects_pipe_before_spawning_chrome`, `stdlib_browser_tl_declares_phase3_contract_facade`) | **Would FAIL today** — see §1.3 (facade orphaned) |
| `tests/browser_fallback_service.rs` | 5 (planner + artifact-bundle) | Pass (pure in-memory planner, no I/O) — file lines 43-216 |
| `tests/browser_codegen_integration.rs` | 20 (19 active + 1 `#[ignore]`) | Mostly pass; 2 tests assert an unwired surface — see §1.4 |
| `tests/browser_flow_runtime_integration.rs` | 5 (4 mock CDP + 1 live-gated) | 4 mock pass; live gated behind env — see §3 |
| `tests/stdlib_dispatch.rs` | 15 | Pass (fs/json/math/log/network/privacy dispatch) — file lines 54-361 |

### 1.2 Historical (now-stale) pass evidence

The last recorded full run of the four browser suites is Phase 3, captured in
`docs/mega/phase3-browser-contracts-10agent/agent-03-runtime-implementation.md:148-167`:

```
running 20 tests ... 19 passed; 0 failed; 1 ignored   (browser_contracts, then 20 tests)
running  4 tests ...  4 passed                        (browser_flow_runtime_integration)
running  5 tests ...  5 passed                        (browser_codegen_integration, then 5 tests)
running 17 tests ... 17 passed                        (stdlib_dispatch, then 17 tests)
```

These counts are **stale**: the current `browser_codegen_integration.rs` has 20 tests
(not 5), and `browser_flow_runtime_integration.rs` has 5 (not 4). The report predates the
later stealth/transfer stdlib expansions that rewrote `src/stdlib/mod.rs` (now 344 lines
with Phase 38/55-61 arms).

### 1.3 CONFIRMED: `browser.*` stdlib facade is ORPHANED (the "not wired" claim)

The task's central claim — *"browser.goto is NOT wired in the TL stdlib dispatch surface"*
— is **confirmed, and it is worse than stated**: the entire browser stdlib facade module is
unregistered dead code, not merely `goto` being unwired.

Evidence:

- `src/stdlib/browser.rs` exists on disk (753 lines) and is git-tracked
  (`git ls-files src/stdlib/browser.rs` → committed in `8d59c2b feat(stealth)`).
  Its `dispatch()` has a `"goto" | "navigate" | "launch" | "new_page" | "new_context"`
  arm routing to `browser_nav_stub` — a **stub** that returns a string/error, never
  performing real navigation (`src/stdlib/browser.rs:21-41`, `:224-236`).
- **BUT** `src/stdlib/mod.rs` does **not** declare the module. The `pub mod` list
  (`src/stdlib/mod.rs:11-53`) has no `pub mod browser;`, and the central `dispatch()`
  match (`src/stdlib/mod.rs:60-131`) has no `"browser"` arm — it falls to `_ => None`
  (`src/stdlib/mod.rs:129`).
- `git log -S 'pub mod browser' -- src/stdlib/mod.rs` returns **empty** → the facade was
  never registered in the committed `mod.rs`. Phase 3's agent-03 report claimed
  `src/stdlib/mod.rs:11` declared `pub mod browser;` and `:46-49` routed `"browser"`
  (`agent-03-runtime-implementation.md:31-33`), but that was **uncommitted Phase 3 work
  that a later commit overwrote**. The current committed `mod.rs` has `compress` at line 11.

Consequence:

- `stdlib::dispatch("browser", "surface_manifest", vec![])` returns `None`, so every
  `tests/browser_contracts.rs` test that calls it via `.expect("... should be routed")`
  (`tests/browser_contracts.rs:32-34`, `:89-91`, `:110-112`) **panics**.
- The facade's own `#[cfg(test)]` unit tests (`src/stdlib/browser.rs:724-753`) are never
  compiled, because the file is never pulled into the crate.
- `browser.surface_manifest`, `browser.pipe_transport_status`, `browser.fallback_boundary`,
  `browser.fallback_service_status` are all unreachable at runtime.

### 1.4 The "2 codegen-integration tests fail on browser.goto" claim — corrected

`tests/browser_codegen_integration.rs` has exactly **two** tests that reference the
lowercase module-form `browser.goto(url)`:

1. `browser_goto_typechecks_as_browser_nav_function` (`:49-60`)
2. `w0100_not_emitted_with_browser_goto` (`:350-367`)

These two are **typecheck/legal-pass tests only** — they call `parse_and_typecheck`
(`:16-21`) and `LegalPass`, never codegen emission or interpreter dispatch. They pass
**because** `src/typeck.rs` hard-codes `"goto"` in `browser_network_methods`
(`src/typeck.rs:1988-1989`) and `BROWSER_NAV_METHODS` (`src/typeck.rs:2059-2060`), so
`browser.goto` is recognized as a browser-nav operation at the *type* level **regardless of
runtime wiring**.

**Correction to the task framing:** the two tests do **not** fail because `browser.goto` is
unwired — they **pass and give false confidence**, asserting a capability (`browser.goto` as
a valid browser-nav call) that has **no execution path**. The suites that *actually* break on
the missing wiring are the `browser_contracts.rs` facade tests (§1.3). There is no codegen
arm for module-form `browser.goto`; only the method-form `Page.goto` is emitted (§1.5).

### 1.5 What IS wired (real browser navigation path)

Real navigation exists **only** through the method chain `Browser.launch() → new_page() →
page.goto()`:

- Interpreter inline: `"Browser.launch" | "Browser.new"` (`src/interp.rs:9737`); browser
  object method dispatch via `call_method` (`src/interp.rs:11959`) with
  `BrowserObject` handle (`src/interp.rs:216-218`).
- Codegen: `Browser.launch` → `tallow_browser_launch` (`src/codegen.rs:4433-4459`);
  `Browser.new_page` → `tallow_browser_new_page` (`:5919-5925`); `Browser.close` →
  `tallow_browser_close` (`:5927-5929`); `("Page","goto") | ("Page","navigate")` →
  `tallow_page_goto` (`src/codegen.rs:5933-5941`).
- FFI implementation: `tallow_page_goto` (`src/runtime/browser.rs:112-114`).
- Examples consistently use the wired form (`examples/browser_demo.tl:16-27`,
  `browser_test.tl:6-14`) — `Browser.launch(true)` + `page.goto(url)`, **not** lowercase
  `browser.goto`. So examples and the runtime agree; the two test cases (§1.4) and the
  orphaned facade do not.

### 1.6 Known real (unrelated) test failure on record

`interp::tests::test_phase54_sentinel_screenshot_full_pipeline` panics with
`TypeError("unknown method: .passed() on Err")` at `src/interp.rs:29442:43`, recorded at
`agent-03-runtime-implementation.md:236-241`. This is an interpreter sentinel pipeline
break, distinct from the browser wiring gap, and is a second candidate regression gate.

---

## 2. Docs-truth status (authoritative vs stale/aspirational)

### 2.1 The truth-spine (authoritative when reconciled)

| Doc | Class | Truth-label evidence |
| --- | --- | --- |
| `docs/mega/tallow-1000x-blocker-register.md` | Authoritative blocker/status register | truth label `:3`; per-phase status `:12-51`; 20 blockers `:78-99` |
| `docs/mega/tallow-1000x-capability-matrix.md` | Authoritative capability map | truth label `:3`; status legend `:12-27`; 20 capability rows `:42-75` |
| `docs/mega/tallow-1000x-docs-contract-map.md` | Authoritative classification map | truth label `:3`; legend `:15-24`; operating rule `:135-143` |

These three carry the **"Docs truth label"** and are the canonical truth-spine. The contract
map's operating rule (`:137-143`) is explicit: *prefer executable source/tests/scripts for
current behavior; treat roadmap checkboxes as claims to verify, not proof*.

### 2.2 STALE — the truth-spine no longer matches source

The three spine docs are dated **2026-06-22** and last reconciled 2026-06-22
(`capability-matrix.md:5-6`, `blocker-register.md:5-6`, `docs-contract-map.md:5-7`). The
worktree is now **729 changes** ahead. Two concrete drift failures:

1. **Capability-matrix row 51 "Browser stdlib facade"** (`capability-matrix.md:51`) lists
   `src/stdlib/mod.rs` as evidence the facade is wired and marks it "Implemented for Phase 4
   local/non-live status metadata". The current `src/stdlib/mod.rs` does **not** register
   `browser` (§1.3), so this row is **now wrong** — it overstates wiring that no longer
   exists.
2. **Blocker-register BLK-011** (`blocker-register.md:90`) asserts Phase 3 "registered
   `browser` stdlib dispatch in `src/stdlib/mod.rs`". That registration is absent in the
   current committed tree (overwritten by a later stealth/transfer commit).

### 2.3 Aspirational / research (correctly labeled, must not be treated as truth)

- `docs/MEGA_SCRAPER_ENGINE_RESEARCH.md` — truth label `:3` = "Historical research /
  aspirational architecture."
- `docs/TALLOW-CAPABILITIES.md` — labeled generated capability inventory / drift risk
  (contract-map `:88`).
- `docs/tallow-scraper-full-task-list.md` — truth label `:3` = "Roadmap ledger / not
  acceptance evidence."
- `docs/browser-specs.md` — contract-map `:86` = "Research / spec / drift risk"; top banner
  authoritative for Phase 4 boundaries only.
- `docs/mega/tallow-1000x-implementation-plan.md` (Aug 9) — claims "51 → 72 stdlib modules,
  all compile clean" (`:253`) and a Phase 7 "AI Agent Integration" as Future (`:203-217`).
  This is an **execution log/roadmap**, not gate-verified: 72-module count is not reflected
  in the accepted phase packets (`docs-contract-map.md:118-133`, which stop at Phase 11 +
  P2-008).

---

## 3. Browser test matrix state (`TALLOW_RUN_BROWSER_LIVE_TESTS`)

- Gate function: `tests/browser_flow_runtime_integration.rs:424-432` —
  `live_browser_tests_enabled()` reads `TALLOW_RUN_BROWSER_LIVE_TESTS`, accepting
  `1`/`true`/`yes`; any other value or unset → `false`.
- Only **one** live test exists: `live_browser_launch_new_page_goto_title_data_url`
  (`:434-472`), and it navigates to a **`data:text/html,...` URL**, not a real external
  site (`:457-462`). Even the "live" path never performs external network scraping.
- Four mock CDP tests (`:252-422`) run against a local `127.0.0.1:0` WebSocket mock server
  (`:47-249`) — no Chrome, no network.
- `interpreter_codegen_parity` (`tests/browser_codegen_integration.rs:372-392`) is
  `#[ignore]` ("Requires Chrome").
- The Phase 1 smoke ladder forces `TALLOW_RUN_BROWSER_LIVE_TESTS=0` by default
  (`blocker-register.md:84` BLK-005, `:85` BLK-006), so live browser proof is opt-in and
  has **never** been run in the accepted gates.

**Net matrix state:** 4 mock-CDP tests (always run) + 1 data-URL live test (env-gated,
effectively never run) + 1 `#[ignore]`d parity test. There is **zero** live external-target
browser coverage in CI.

---

## 4. Integration/test gaps that must be closed to validate a 1000x upgrade

1. **Re-register (or delete) the browser stdlib facade.** `src/stdlib/mod.rs` must declare
   `pub mod browser;` and route `"browser"` → `browser::dispatch` (and struct method arms in
   `dispatch_method`). As-is, `tests/browser_contracts.rs` fails and the facade is dead code
   (`src/stdlib/mod.rs:11-53`, `:60-131`; `src/stdlib/browser.rs:21-41`). **P0 — blocks any
   browser-contract claim.**
2. **Wire module-form `browser.goto` or drop its tests.** `browser.goto` has no interpreter,
   codegen, or stdlib runtime path; the two tests asserting it (`browser_codegen_integration.rs:49-60`,
   `:350-367`) only exercise typeck and give false confidence. Either implement a real
   `browser.goto` path or change the tests to the wired `page.goto` method form.
3. **Prove interpreter/codegen parity.** The only parity test is `#[ignore]`d
   (`browser_codegen_integration.rs:372-392`); capability-matrix row 44 flags
   "HTTP/browser/extraction FFI gaps" as still open.
4. **Fix the known interpreter sentinel failure** `test_phase54_sentinel_screenshot_full_pipeline`
   (`src/interp.rs:29442:43`, `.passed()` on `Err`), recorded `agent-03-runtime-implementation.md:236-241`.
5. **Add a real live browser smoke (external, human-gated).** Current live test is
   data-URL-only (`browser_flow_runtime_integration.rs:457-462`); there is no real-target
   launch, screenshot, HAR, DOM, or session-reuse coverage — all fail-closed by design.
6. **Reconcile the truth-spine with the current tree.** Capability-matrix row 51 and
   blocker-register BLK-011 claim a `src/stdlib/mod.rs` browser registration that no longer
   exists (§2.2). Bump the "last reconciled" date and re-run `docs-truth` QA.
7. **Implement or formally gate CDP pipe transport** (BLK-012, `blocker-register.md:91`) —
   currently `unsupported_fail_closed`; a 1000x latency claim cannot be validated without it.
8. **Live HTTP→browser fallback execution is unproven** — the Phase 4 planner is local/non-live
   only (`blocker-register.md:26`, `agent-03-runtime-implementation.md:108`).

---

## Appendix — file inventory summary

- `examples/`: 96 entries, 68 `.tl` scripts; browser examples use the **wired**
  `Browser.launch`/`page.goto` API (`browser_demo.tl`, `browser_full_demo.tl`,
  `browser_plugins_demo.tl`).
- `apps/`: two subapps — `tallow-copy/` and `tallowsync/` (not audited in depth; outside
  browser scope).
- `tests/`: 5 browser suites (§1.1) + ~35 other suites (pkg_*, stdlib_*, request_plan_cli,
  fuzz_safety, compiler_bench, fingerprint_coherence_suite, proxy_layers_integration, etc.).
- `docs/mega/tallow-1000x-upgrade-2026/`: sibling audit reports already present
  (browser-backend, compiler-jit-performance, compliance-passes, crypto-vault-security,
  http-first-execution, osint-stdlib, proxy-tor-networking, stealth-antidetection).
