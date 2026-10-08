# Agent 05 — Compliance / Security / Privacy Audit

Phase: `phase3-browser-contracts`  
Assigned scope: `src/browser/**`, `src/stdlib/**`, `stdlib/browser.tl`, `tests/browser_*.rs`, `tests/stdlib*.rs`, `docs/browser-*.md`, `docs/operations/**`, `docs/mega/**`, `.hermes/project-memory.md`, `artifacts/phase3/**`  
Report-only file: `docs/mega/phase3-browser-contracts-10agent/agent-05-compliance-security.md`

## Boundary followed

- I did **not** launch a live browser.
- I did **not** scrape/crawl external websites.
- I did **not** use secrets, vaults, credentials, CAPTCHA services, paid services, deployment, destructive actions, or Windows work.
- I wrote only this assigned report file.

## Verdict: PASS with non-blocking issues/observations

Phase 3 currently passes this compliance/security/privacy audit for the **narrow accepted contract/facade boundary**:

- `src/stdlib/browser.rs` is a non-live metadata facade, not a second browser runtime.
- The browser surface manifest and validation reports explicitly set `claims_live_browser_ready=false` and `claims_production_fallback_ready=false`.
- CDP pipe transport is not claimed as implemented; it is classified as `unsupported_fail_closed`.
- Request-plan/browser fallback is not claimed as production ready; it is classified as `unsupported_fail_closed_for_live_execution` with live browser/external scraping human-gated.
- Mock/non-live tests pass and the live browser runtime integration test prints its skip line when `TALLOW_RUN_BROWSER_LIVE_TESTS` is unset.
- Phase 3 artifacts hash-check clean against `artifacts/phase3/artifact_manifest.json`.

## Non-claims confirmed

Phase 3 does **not** claim:

- live browser launch readiness;
- live external scraping/crawling readiness;
- production browser fallback readiness;
- screenshot/HAR/full-capture readiness;
- credentialed browser sessions, vault-backed auth, real secrets, OAuth/TOTP, or CAPTCHA solver readiness;
- stealth/anti-bot production readiness;
- benchmark/performance readiness;
- production legal/compliance approval;
- Windows support.

## PASS findings

### P-01 — Browser stdlib facade is explicitly non-live

Evidence:

- `src/stdlib/browser.rs` exposes `surface_manifest`, `pipe_transport_status`, and `fallback_boundary` metadata only.
- The facade returns:
  - `claims_live_browser_ready=false`
  - `claims_production_fallback_ready=false`
  - `completion_boundary=contract_and_fail_closed_boundaries_only`
  - non-claim text: `Phase 3 does not claim live browser fallback, live scraping, or production readiness`.
- `src/stdlib/mod.rs` routes `browser` stdlib dispatch without launching Chrome or opening CDP.

Result: PASS.

### P-02 — CDP pipe is fail-closed, not overclaimed

Evidence:

- `src/browser/process.rs` rejects `use_pipe=true` before spawning Chrome: `remote-debugging-pipe is configured, but pipe CDP transport is not yet implemented; set browser.use_pipe=false`.
- `src/browser/cdp.rs::connect_pipe` returns `CDP pipe transport not yet available` and directs callers to `BrowserConfig::use_pipe = false`.
- `artifacts/phase3/browser_pipe_fallback_boundary_report.json` reports:
  - `status=unsupported_fail_closed`
  - `rejects_before_launch=true`
  - `opens_debug_port=false`
  - `launches_browser=false`.

Result: PASS.

### P-03 — Browser fallback boundary is explicit and non-production

Evidence:

- `artifacts/phase3/browser_pipe_fallback_boundary_report.json` reports fallback status `unsupported_fail_closed_for_live_execution`.
- It sets `http_to_live_browser_fallback_ready=false` and `claims_production_fallback_ready=false`.
- It states the human gate: `live browser launch or live external scraping requires explicit approval`.
- `docs/operations/troubleshooting.md` says protected targets should be routed through the Phase 3+ browser-fallback gate and must not auto-enable live browser fallback in production from the troubleshooting playbook alone.

Result: PASS.

### P-04 — Artifacts are internally consistent and hash-clean

Evidence from the local audit command below:

- All six Phase 3 JSON files parse.
- Browser surface manifest has 5 entries and both live/prod fallback claim booleans are false.
- Contract validation report has `passed=true`.
- All artifact manifest SHA-256 hashes match.

Result: PASS.

### P-05 — Non-live/mock verification gates pass

Evidence:

- `cargo test --test browser_contracts -- --nocapture`: 4 passed.
- `cargo test test_connect_pipe_returns_error --lib -- --nocapture`: 1 passed.
- `env -u TALLOW_RUN_BROWSER_LIVE_TESTS cargo test --test browser_flow_runtime_integration -- --nocapture`: 5 passed and printed the live-test skip line.

Result: PASS.

## Issues / observations

### I-01 — Browser specification still contains broad capability-map language

`docs/browser-specs.md` now starts with a Phase 3 verification/non-claim notice, which is good. The body still contains broad capability-map language such as:

- `Stealth by default — 20+ evasion vectors injected before page load`
- `Legal compliance — robots.txt, rate limiting, audit-ready`
- `Cross-platform — Windows, macOS, Linux`
- `PQC-encrypted SQLite`
- `Production axe-core v4.10.2`

These lines are acceptable for Phase 3 only because line 3 qualifies the document as a capability map, not production readiness evidence. They should remain candidates for later docs-truth cleanup before any production/browser/compliance readiness claim.

Severity: non-blocking for Phase 3; blocks future production-readiness claims if unqualified.

### I-02 — Production compliance remains later-phase work

Phase 3 correctly avoids claiming production compliance. BLK-015 remains later-phase work for enforced legal metadata, credential vault, redaction, retention, PII scanning, approval workflows, and production compliance reports.

Severity: non-blocking for Phase 3; required for Phase 9/production.

### I-03 — Existing warning noise remains in cargo output

The targeted cargo tests pass, but pre-existing compiler warning noise remains in the repository. No warning observed in these commands changed the Phase 3 compliance/security/privacy verdict.

Severity: non-blocking hygiene issue.

## Exact commands and observed outputs

### Command 1 — workspace and scoped status

```bash
pwd
git status --short -- src/stdlib/browser.rs src/stdlib/mod.rs stdlib/browser.tl tests/browser_contracts.rs tests/browser_codegen_integration.rs tests/browser_flow_runtime_integration.rs docs/browser-specs.md docs/operations/troubleshooting.md docs/mega/tallow-1000x-blocker-register.md docs/mega/tallow-1000x-capability-matrix.md docs/mega/phase3-browser-contracts-10agent/final-integration-report.md docs/mega/phase3-browser-contracts-10agent/final-independent-qa-report.md docs/mega/phase3-browser-contracts-10agent/agent-05-compliance-security.md artifacts/phase3 .hermes/project-memory.md
```

Observed output:

```text
/mnt/Personal/Nixe
 M docs/browser-specs.md
 M src/stdlib/mod.rs
 M stdlib/browser.tl
 M tests/browser_codegen_integration.rs
?? .hermes/project-memory.md
?? docs/mega/phase3-browser-contracts-10agent/agent-05-compliance-security.md
?? docs/mega/phase3-browser-contracts-10agent/final-independent-qa-report.md
?? docs/mega/phase3-browser-contracts-10agent/final-integration-report.md
?? docs/mega/tallow-1000x-blocker-register.md
?? docs/mega/tallow-1000x-capability-matrix.md
?? docs/operations/troubleshooting.md
?? src/stdlib/browser.rs
?? tests/browser_contracts.rs
?? tests/browser_flow_runtime_integration.rs
```

Note: the repo is already dirty/untracked in the Phase 3 scope; this audit only writes the assigned report file.

### Command 2 — JSON/artifact/non-claim audit

```bash
python3 - <<'PY'
from pathlib import Path
import json, hashlib, re
root = Path('.')
errors=[]
# JSON parse + core claims
for rel in sorted(Path('artifacts/phase3').glob('*.json')):
    try:
        data=json.loads(rel.read_text())
    except Exception as e:
        errors.append(f'{rel}: JSON parse error {e}')
        continue
    print(f'JSON_OK {rel} schema={data.get("schema_version")}')

surface=json.loads(Path('artifacts/phase3/browser_surface_manifest.json').read_text())
pipe=json.loads(Path('artifacts/phase3/browser_pipe_fallback_boundary_report.json').read_text())
validation=json.loads(Path('artifacts/phase3/browser_contract_validation_report.json').read_text())
print('SURFACE phase=', surface.get('phase'), 'live=', surface.get('claims_live_browser_ready'), 'prod_fallback=', surface.get('claims_production_fallback_ready'), 'entries=', len(surface.get('entries', [])))
print('PIPE status=', pipe['pipe_transport']['status'], 'rejects_before_launch=', pipe['pipe_transport']['rejects_before_launch'], 'launches_browser=', pipe['pipe_transport']['launches_browser'])
print('FALLBACK status=', pipe['fallback_boundary']['status'], 'http_to_live_ready=', pipe['fallback_boundary']['http_to_live_browser_fallback_ready'], 'prod_claim=', pipe['fallback_boundary']['claims_production_fallback_ready'])
print('VALIDATION passed=', validation.get('passed'), 'live=', validation.get('claims_live_browser_ready'), 'prod_fallback=', validation.get('claims_production_fallback_ready'))
# artifact hash verification
manifest=json.loads(Path('artifacts/phase3/artifact_manifest.json').read_text())
for item in manifest['items']:
    p=Path(item['path'])
    digest=hashlib.sha256(p.read_bytes()).hexdigest()
    ok=digest==item['sha256']
    print(f'HASH_{"OK" if ok else "BAD"} {item["path"]} bytes={p.stat().st_size}')
    if not ok:
        errors.append(f'hash mismatch {item["path"]}')
# explicit source/doc gates
checks = {
  'src/stdlib/browser.rs': ['claims_live_browser_ready", false', 'claims_production_fallback_ready", false', 'unsupported_fail_closed_for_live_execution', 'live browser launch or live external scraping requires explicit approval'],
  'src/browser/process.rs': ['if config.use_pipe', 'remote-debugging-pipe is configured, but pipe CDP transport is not yet implemented'],
  'src/browser/cdp.rs': ['CDP pipe transport not yet available', 'Use BrowserConfig::use_pipe = false'],
  'tests/browser_contracts.rs': ['browser_process_rejects_pipe_before_spawning_chrome', 'claims_live_browser_ready', 'claims_production_fallback_ready'],
  'docs/browser-specs.md': ['This document is a capability map, not a production readiness claim', 'Live browser launch, live external scraping', 'Reserved; not currently implemented'],
  'docs/operations/troubleshooting.md': ['Do not auto-enable live browser fallback in production from this troubleshooting playbook alone'],
  'docs/mega/tallow-1000x-blocker-register.md': ['CDP pipe transport is not implemented; it is deliberately `unsupported_fail_closed`', 'Phase 3 Complete / Unsupported Fail-Closed'],
  '.hermes/project-memory.md': ['Do not claim live browser launch, live external scraping, production browser fallback readiness'],
}
for rel, needles in checks.items():
    text=Path(rel).read_text(errors='replace')
    missing=[n for n in needles if n not in text]
    print(f'CHECK {rel} missing={len(missing)}')
    for m in missing:
        errors.append(f'{rel} missing {m!r}')
# obvious overclaim scan in focused phase docs/artifacts
scopes=[Path('docs/browser-specs.md'), Path('docs/operations/troubleshooting.md'), Path('docs/mega/phase3-browser-contracts-10agent'), Path('artifacts/phase3')]
flag_patterns=[
    re.compile(r'production browser fallback (?:is )?(?:ready|supported|implemented)', re.I),
    re.compile(r'claims_live_browser_ready"?\s*[:=]\s*true', re.I),
    re.compile(r'claims_production_fallback_ready"?\s*[:=]\s*true', re.I),
    re.compile(r'pipe transport (?:is )?(?:implemented|ready|supported)', re.I),
]
flags=[]
for scope in scopes:
    files=[scope] if scope.is_file() else [p for p in scope.rglob('*') if p.is_file() and p.suffix in {'.md','.json'}]
    for p in files:
        for i,line in enumerate(p.read_text(errors='replace').splitlines(),1):
            for pat in flag_patterns:
                if pat.search(line) and 'not implemented' not in line.lower() and 'does not' not in line.lower() and 'not claim' not in line.lower() and 'unsupported' not in line.lower():
                    flags.append(f'{p}:{i}:{line.strip()}')
if flags:
    print('OVERCLAIM_FLAGS')
    for f in flags[:20]: print(f)
    errors.append(f'{len(flags)} possible overclaim flags')
else:
    print('OVERCLAIM_FLAGS none')
print('RESULT', 'PASS' if not errors else 'ISSUES')
for e in errors:
    print('ISSUE', e)
PY
```

Observed output:

```text
JSON_OK artifacts/phase3/artifact_manifest.json schema=tallow.phase3_artifact_manifest.v1
JSON_OK artifacts/phase3/browser_contract_validation_report.json schema=tallow.browser_contract_validation_report.v1
JSON_OK artifacts/phase3/browser_pipe_fallback_boundary_report.json schema=tallow.browser_pipe_fallback_boundary_report.v1
JSON_OK artifacts/phase3/browser_surface_manifest.json schema=tallow.browser_surface_manifest.v1
JSON_OK artifacts/phase3/contract_validation_report.json schema=tallow.contract_validation.v1
JSON_OK artifacts/phase3/stdlib_surface_manifest.json schema=tallow.stdlib_surface_manifest.v1
SURFACE phase= phase3-browser-contracts live= False prod_fallback= False entries= 5
PIPE status= unsupported_fail_closed rejects_before_launch= True launches_browser= False
FALLBACK status= unsupported_fail_closed_for_live_execution http_to_live_ready= False prod_claim= False
VALIDATION passed= True live= False prod_fallback= False
HASH_OK artifacts/phase3/browser_surface_manifest.json bytes=2570
HASH_OK artifacts/phase3/browser_contract_validation_report.json bytes=1627
HASH_OK artifacts/phase3/browser_pipe_fallback_boundary_report.json bytes=1312
HASH_OK artifacts/phase3/stdlib_surface_manifest.json bytes=15051
HASH_OK artifacts/phase3/contract_validation_report.json bytes=742
CHECK src/stdlib/browser.rs missing=0
CHECK src/browser/process.rs missing=0
CHECK src/browser/cdp.rs missing=0
CHECK tests/browser_contracts.rs missing=0
CHECK docs/browser-specs.md missing=0
CHECK docs/operations/troubleshooting.md missing=0
CHECK docs/mega/tallow-1000x-blocker-register.md missing=0
CHECK .hermes/project-memory.md missing=0
OVERCLAIM_FLAGS none
RESULT PASS
```

### Command 3 — browser contract tests

```bash
cargo test --test browser_contracts -- --nocapture
```

Observed output tail; pre-existing warnings preceded this tail:

```text
Finished `test` profile [unoptimized + debuginfo] target(s) in 0.88s
     Running tests/browser_contracts.rs (target/debug/deps/browser_contracts-2f7a036f448e9d74)

running 4 tests
test stdlib_browser_facade_reports_pipe_fail_closed ... ok
test stdlib_browser_facade_routes_contract_status ... ok
test browser_process_rejects_pipe_before_spawning_chrome ... ok
test stdlib_browser_tl_declares_phase3_contract_facade ... ok

test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

### Command 4 — CDP pipe unit test

```bash
cargo test test_connect_pipe_returns_error --lib -- --nocapture
```

Observed output tail; pre-existing warnings preceded this tail:

```text
Finished `test` profile [unoptimized + debuginfo] target(s) in 0.72s
     Running unittests src/lib.rs (target/debug/deps/tallow-2588f87a2704d35a)

running 1 test
[tallow] warning: CDP pipe transport not yet implemented on unix; use WebSocket transport (BrowserConfig::use_pipe = false)
test browser::cdp::tests::test_connect_pipe_returns_error ... ok

test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 6026 filtered out; finished in 0.00s
```

### Command 5 — non-live/mock browser-flow test

```bash
env -u TALLOW_RUN_BROWSER_LIVE_TESTS cargo test --test browser_flow_runtime_integration -- --nocapture
```

Observed output tail; pre-existing warnings preceded this tail:

```text
Finished `test` profile [unoptimized + debuginfo] target(s) in 0.74s
     Running tests/browser_flow_runtime_integration.rs (target/debug/deps/browser_flow_runtime_integration-b56494589e67b158)

running 5 tests
skipping live browser test; set TALLOW_RUN_BROWSER_LIVE_TESTS=1 to enable
test live_browser_launch_new_page_goto_title_data_url ... ok
test cdp_new_page_navigate_title_flow_tracks_goto_path ... ok
test cdp_wrapped_target_message_flow_handles_nested_responses ... ok
test cdp_timeout_diagnostics_include_method_session_and_id ... ok
test cdp_navigate_without_response_uses_event_fallback ... ok

test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.17s
```

### Command 6 — residual docs-claim scan

```bash
python3 - <<'PY'
from pathlib import Path
terms = ['Stealth by default', 'Legal compliance', 'PQC-encrypted', 'Cross-platform', 'production', 'live browser', 'live external scraping', 'use_pipe', 'unsupported_fail_closed', 'fail-closed']
paths = [Path('docs/browser-specs.md'), Path('docs/operations/troubleshooting.md'), Path('docs/mega/tallow-1000x-blocker-register.md'), Path('docs/mega/phase3-browser-contracts-10agent/final-integration-report.md')]
for p in paths:
    print(f'## {p}')
    lines = p.read_text(errors='replace').splitlines()
    for i,line in enumerate(lines,1):
        if any(t.lower() in line.lower() for t in terms):
            print(f'{i}: {line.strip()[:240]}')
PY
```

Observed output:

```text
## docs/browser-specs.md
3: > **Phase 3 verification status (Linux/CachyOS, 2026-06-12):** This document is a capability map, not a production readiness claim. Current accepted evidence is limited to WebSocket CDP contracts, non-live/mock browser-flow tests, a non-liv
88: - **Stealth by default** — 20+ evasion vectors injected before page load
90: - **Legal compliance** — robots.txt, rate limiting, audit-ready
93: - **Cross-platform** — Windows, macOS, Linux (x86-64, ARM64)
113: | `use_pipe` | bool | `false` | Reserved for future pipe transport; currently not implemented |
151: use_pipe = false           # Reserved; no pipe transport is currently implemented
749: save_session(&db, &session, &shared_secret)?;  // PQC-encrypted SQLite
1122: Production axe-core v4.10.2 (553KB) embedded for WCAG auditing.
1567: - **Cross-platform paths** — Windows LOCALAPPDATA, Unix ~/.tallow
## docs/operations/troubleshooting.md
23: | `403 Forbidden` | Bot protection/WAF block, missing browser-like headers, or region/IP restrictions. | Use proper header/profile parity, valid session state, and proxy strategy. Browser fallback is not a default production remedy until a 
27: | Works with one binary but fails with another | Capability mismatch between binaries (local build vs packaged build). | Standardize on one production binary, version-lock it, and print binary fingerprint/version at run start. |
39: 3. Keep a single pinned runtime in CI and production runners.
49: 3. If target is protected, capture the evidence and route it through the Phase 3+ browser-fallback gate. Do not auto-enable live browser fallback in production from this troubleshooting playbook alone.
## docs/mega/tallow-1000x-blocker-register.md
8: This register tracks issues that block or materially risk the Tallow 1000x-class scraper/browser/data automation upgrade. Blockers here should be fixed, downgraded, or explicitly accepted before later phases claim production readiness.
12: Phase 1 bootstrap work is scoped to Aamir's target environment: Linux/CachyOS. Windows bootstrap findings are retained as historical/non-target evidence, but they do not block the Tallow/Nixe 1000x upgrade unless Windows support is explicit
16: Phase 2 contract consolidation is complete for Linux/CachyOS contract/local-native gates. Report-only reconnaissance lives under `docs/mega/phase2-contract-reports/`, producer/runtime sweeps under `docs/mega/phase2-producer-migration-10agen
20: Phase 3 browser contracts are accepted for the scoped contract/facade and fail-closed boundary. Acceptance packet: `docs/mega/phase3-browser-contracts-10agent/final-integration-report.md` and `docs/mega/phase3-browser-contracts-10agent/fina
26: | P0 | Blocks reliable launch, verification, or safe production execution. |
39: | BLK-005 | P1 | Browser runtime | Linux/CachyOS browser discovery/path proof needed verification. | Fresh-shell smoke and doctor reports passed `tallow browser path` with `/usr/bin/chromium`; doctor browser version probe returned `Chromium
41: | BLK-007 | P1 | Architecture / scheduling | Fixed parallel launch presets are not a production scheduler for large mixed target sets. | Current launcher stack exists, but task/docs indicate queue/adaptive concurrency is still needed; `scri
42: | BLK-008 | P1 | Manifests / schemas | Target manifest schema is too narrow for the desired scraper architecture. | `configs/tallow/targets.schema.json` covers current URL/header/policy basics but lacks first-class method, body, GraphQL ope
43: | BLK-009 | P1 | Extraction | Schema-first extraction and extraction-contract validation are not yet a production contract. | Phase 2 defined `schemas/tallow/extraction-schema.schema.json` and `schemas/tallow/examples/product-listing.extrac
45: | BLK-011 | P1 | Browser contracts | Browser capabilities needed a contract/facade boundary instead of being split only across declarations, interpreter wiring, and `src/browser`. | Phase 3 added non-live `src/stdlib/browser.rs`, registered
46: | BLK-012 | P1 | CDP transport | CDP pipe transport is documented/scaffolded but intentionally not implemented. | Phase 3 standardized pipe status as `unsupported_fail_closed`: `BrowserProcess::launch` rejects `use_pipe=true` before spawnin
49: | BLK-015 | P1 | Compliance | Production scraper runs do not yet have enforced legal metadata, credential vault, redaction, retention, and compliance report gates. | Phase 2 contracts define compliance/redaction/retention/replay concepts. T
## docs/mega/phase3-browser-contracts-10agent/final-integration-report.md
7: Phase 3 is **accepted** for the scoped Linux/CachyOS contract/facade and fail-closed browser boundary.
12: - `BLK-012`: CDP pipe transport is explicitly unsupported and fail-closed, with tests and docs reflecting that boundary.
21: - fail-closed CDP pipe boundary before browser spawn;
24: - docs wording that prevents production/live fallback overclaims.
30: - live browser launch readiness;
32: - production browser fallback readiness;
34: - CAPTCHA solving, stealth, benchmark/performance, or production compliance readiness;
63: - `src/stdlib/browser.rs` — added non-live browser contract/facade metadata functions:
69: - `tests/browser_contracts.rs` — added TDD tests for facade routing, pipe fail-closed behavior, and TL declarations.
70: - `src/browser/process.rs` — clarified that `use_pipe=true` fails closed before Chrome is spawned.
76: - `docs/operations/troubleshooting.md` — removed browser fallback as an automatic production remedy; routed protected targets through later live/human-approved fallback gates.
95: - `env -u TALLOW_RUN_BROWSER_LIVE_TESTS cargo test --test browser_flow_runtime_integration -- --nocapture` passed: 5 passed; live browser test skipped by default.
```

## Final status

- Audit status: **PASS** for Phase 3's scoped non-live browser contract/facade and fail-closed boundaries.
- Issues: non-blocking doc-truth/future-production observations recorded above.
- File created/modified by this agent: `docs/mega/phase3-browser-contracts-10agent/agent-05-compliance-security.md` only.
- No live browser, live scraping/crawling, secrets/vault/credentials, production legal approval, deploy, destructive, paid, or Windows work was performed.
