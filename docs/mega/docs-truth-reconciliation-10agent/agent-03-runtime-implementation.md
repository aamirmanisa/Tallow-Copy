# Agent 03 — Runtime Implementation Audit

Role: `runtime-implementation-audit`  
Phase: `docs-truth-continuous`  
Workspace: `/mnt/Personal/Nixe`  
Report-only boundary: wrote only this file.

## Executive result

**Result: PASS as report-only audit, with required docs-truth follow-up.**

The accepted Phase 1-11 evidence supports a strong local/non-live runtime substrate, but it **does not** support live browser/scraper, production crawler, screenshot/HAR/DOM capture, credentialed session, paid/live benchmark, performance superiority, or all-sites/product-rollout readiness claims.

The biggest drift risks are older reference/research/generated docs that still read as current implementation readiness:

1. `docs/TALLOW-CAPABILITIES.md`
2. `docs/browser-reference.html`
3. `docs/tallow-transfer-browser-guide.html`
4. `docs/MEGA_SCRAPER_ENGINE_RESEARCH.md`
5. `docs/TALLOW_FULL_FEATURES_REPORT.md`
6. `docs/tallow-scraper-full-task-list.md`
7. selected subsections of `docs/browser-specs.md` despite its new Phase 4 top-level warning

These should be labeled **historical / aspirational / capability-map-not-readiness**, or corrected where they present checked boxes, speed numbers, live browser examples, screenshots/HAR, production, or “all modules production ready” as verified.

## Accepted runtime truth boundary from Phase 1-11 status docs

Source of truth reviewed: `docs/mega/tallow-1000x-phase-execution-log.md`, `docs/mega/tallow-1000x-capability-matrix.md`, and `docs/mega/tallow-1000x-blocker-register.md`.

Accepted claims only:

| Phase | Accepted runtime evidence | Explicit non-claim relevant to this audit |
| --- | --- | --- |
| Phase 1 | Linux/CachyOS doctor/smoke/bootstrap green; browser path discovery works. | Live browser launch is a later opt-in gate, not a default Phase 1 proof. |
| Phase 2 | Contract consolidation, target normalization, request-plan generation, local/mock request-plan runner, zero-I/O live policy preflight. | No production/live scraper readiness. |
| Phase 3 | Browser stdlib facade/contract metadata; CDP pipe/fallback fail-closed boundaries; non-live browser-flow tests. | No live browser launch, screenshots/HAR, credentialed sessions, production fallback, benchmarks, or compliance readiness. |
| Phase 4 | Local/non-live browser fallback planner with reason codes, budgets, artifact-policy hooks, and fail-closed live behavior. | No browser launch, network I/O, screenshots/HAR/DOM, session/cookie handoff, vault auth, production fallback, or benchmarks. |
| Phase 5 | Local/mock schema-defined row production/validation/quarantine. | No live website extraction, external production dataset, browser/live DOM extraction, or production crawler/extractor readiness. |
| Phase 6 | Local durable scheduler proof. | No production queue execution against real external targets, live scraping/crawling, or benchmark/performance superiority. |
| Phase 7 | Local artifact bundle packaging, dry-run replay planning, metrics/dashboard output. | No live replay, production incident automation, production compliance, or benchmark/performance superiority. |
| Phase 9 | Local/no-secret compliance gate proof. | No real vault/secrets, legal approval, live scraping, destructive retention, or production compliance readiness. |
| Phase 10 | Local/mock/offline benchmark protocol and Firecrawl fixture comparison. | No live benchmarks, Firecrawl service/API startup, paid API comparison, large matrix, production readiness, performance superiority. |
| Phase 11 | Fixture-only Tallow Search route-mix and HackTheCart import contract proof. | No live crawling, production DB/search-index writes, all-sites/full-catalog rollout, product production readiness. |

## Runtime guardrails found in source/artifacts

Current runtime/status code agrees with the accepted boundary:

- `src/stdlib/browser.rs` exposes status metadata and explicitly sets `claims_live_browser_ready=false`, `http_to_live_browser_fallback_ready=false`, `captures_screenshots_har_dom=false`, and `uses_credentials_or_sessions=false`.
- `src/browser/fallback.rs` defines planner output fields for `would_launch_browser`, `performed_network_io`, `captured_artifacts`, `claims_live_browser_ready`, and `claims_production_fallback_ready`.
- `artifacts/phase4/browser-fallback-service-local/decision-report.json` records these fields as `false` for the local proof.

This means docs that describe full live browser operation, screenshots/HAR, session reuse, live viewing, or performance superiority as available should be treated as stale unless they clearly say “spec/research/future, not accepted readiness.”

## Findings requiring label/correction

| Priority | File / location | Drift type | Why it conflicts with accepted evidence | Recommended reconciliation |
| --- | --- | --- | --- | --- |
| P0 | `docs/MEGA_SCRAPER_ENGINE_RESEARCH.md` lines 88-98, 120-125, 138-241, 1413-1417, 2061-2063 | Research doc presents live/prod/performance claims as current truth. | It says HackTheCart is “Proven in Production,” gives live store counts, says TurboCrawler is “10-100x faster,” claims competitor superiority / `$0/GB`, says “STATUS: ALL 8 GAPS FIXED,” and ends “All modules: PRODUCTION READY.” Accepted Phases 1-11 prove only local/non-live/offline/fixture slices. | Add top banner: **Historical research / aspirational; not authoritative runtime status**. Either move production-ready claims into a “stale claims” appendix or replace with cross-reference to capability matrix/status docs. |
| P0 | `docs/TALLOW-CAPABILITIES.md` lines 1-5, 401-463, 541-550, 657-719, 723-750, 830-856, 860-908 | Authoritative-looking capability reference overclaims browser, compliance, self-host, test counts, OS support, speed. | Claims “Complete Capability Reference,” “Browser Automation (270 Features),” 4K video/screenshot/PDF/HAR/trace/ffmpeg, speed metrics, compiler-generated audit logs, self-hosting, 4,633+ tests, Windows primary. Accepted status is Linux/CachyOS; live browser, screenshots/HAR, production compliance, performance, and Windows support are not accepted. | Add top banner: **Legacy generated capability reference; verify against `docs/mega/tallow-1000x-capability-matrix.md` before use**. Correct or label browser/compliance/performance sections as source-present/spec-only unless individually proven. |
| P0 | `docs/browser-reference.html` lines 160-170, 856-904, 952-966, 1160-1174, 1182-1328, examples after 1339 | Generated browser API reference claims live browser/screenshot/session/enterprise/performance readiness. | Says “100% real browser automation,” gives live scraping examples, screenshot/PDF/visual regression, session save/restore, live viewing, BLAKE3 audit trail, rate limiter, DPA generator, Prometheus metrics, and “Performance (10K pages) ~4 seconds.” Phase 3/4 explicitly do not claim live launch, screenshots/HAR/DOM, credentialed sessions, production fallback, or performance. | Add HTML-visible warning banner near title and mark as **historical/generated API concept doc**. Remove or annotate performance row and live/screenshot/session examples as unverified/future. |
| P0 | `docs/tallow-transfer-browser-guide.html` lines 97-105, 389-433, 477-512, 532-612 | Generated command guide implies real live browser/stealth/screenshot/live-view readiness. | Claims 4,533 tests, 119 CDP methods, 163 device profiles; browser launch examples; `page.screenshot()` = YES; complete scraper example; “Static HTML Parsing (No Browser — 100x Faster)”; stealth profiles; live browser sharing. Accepted docs only prove path discovery, non-live contracts, local planner, and local/offline benchmarks with no performance claim. | Add top banner: **Legacy generated reference; not accepted runtime readiness**. Correct browser command/API examples to link to `docs/browser-specs.md` and `docs/operations/browser-fallback-service.md` for current boundary. |
| P1 | `docs/TALLOW_FULL_FEATURES_REPORT.md` lines 144-176 and 207-217 | Snapshot report likely stale; implies L5 HAR/full archive and pipe-only transport support. | It says L5 uses dual-mode/mobile/IPv6/slider/HAR/full archive and “pipe-only transport,” while Phase 3 explicitly accepted pipe as `unsupported_fail_closed` and Phase 4 does not capture HAR/DOM/screenshots. | Add top banner: **Historical deep inventory, not readiness evidence**; annotate browser level rows as stale where they conflict with current pipe/HAR/fallback status. |
| P1 | `docs/tallow-scraper-full-task-list.md` lines 101-107, 133-136 | Checked boxes imply benchmark and production-run capabilities are done. | It marks baseline benchmarks and release gates checked, and “one command for production run” checked. Phase 10 accepted only local/offline protocol tooling and explicitly no live matrix/performance/production readiness. | Add status note: task-list checkboxes are historical task bookkeeping, not current acceptance. Reconcile checked benchmark/production items against Phase 10 local/offline status. |
| P1 | `docs/browser-specs.md` lines 3-5 plus body sections such as 700-709, 1067-1094, 1225+ | Mostly corrected at top, but body still contains detailed capability language. | Top banner is good and should remain. Body still details HAR recording, screenshots, distributed pool, stealth/session/auth/captcha features that can be resurrected as readiness if excerpted without the banner. | Keep as capability/spec map, but add repeated section-level “source/spec only; not Phase 4 readiness” notes to high-risk sections: HAR, screenshots, recording, sessions/auth, CAPTCHA, distributed pool, performance. |
| P2 | `docs/benchmarks/benchmark-corpus.md` and `docs/performance/budget-plan.md` | Planning/performance targets can be misread as active benchmark evidence. | These docs describe live benchmark target classes, cadence, production runner tiers, and connection hints. Phase 10 accepted local/offline protocol only; official live matrix is still human-gated. | Label as benchmark design/target budget, not completed benchmark evidence; link to Phase 10 local/offline accepted profile. |
| P2 | `docs/mockups/*.html` | UI mockups contain “LIVE,” “scraped in 340ms,” “anti-bot bypassed,” residential proxy claims. | Mockups are not operational docs, but search results can surface their claims. | Add or preserve mockup-only/historical labels if edited in integration; lower priority than authoritative-looking docs. |

## Docs that are currently aligned

These docs already preserve the accepted non-live/local boundary and should be treated as safer current references:

- `docs/operations/browser-fallback-service.md`
- `docs/operations/tallow-request-plan-runner.md`
- `docs/operations/queue-dispatcher.md`
- `docs/operations/failure-replay.md`
- `docs/operations/compliance-gate.md`
- `docs/operations/phase11-proving-grounds.md`
- `docs/benchmarks/benchmark-protocol.md` section “Local/offline Phase 10 closure profile”
- `docs/qa/row-validation.md`
- `docs/mega/tallow-1000x-capability-matrix.md`
- `docs/mega/tallow-1000x-blocker-register.md`
- `docs/mega/tallow-1000x-phase-execution-log.md`

## Suggested contract-map labels

For later serial integration, I recommend using these labels consistently:

- **AUTHORITATIVE STATUS**: `docs/mega/tallow-1000x-*.md`, phase final QA/integration reports.
- **CURRENT OPERATOR GUIDE**: phase-specific `docs/operations/*.md` that contains explicit non-claims.
- **CAPABILITY MAP / NOT READINESS**: `docs/browser-specs.md` after section-level labels.
- **LEGACY GENERATED REFERENCE / VERIFY AGAINST MATRIX**: `docs/TALLOW-CAPABILITIES.md`, `docs/browser-reference.html`, `docs/tallow-transfer-browser-guide.html`.
- **HISTORICAL RESEARCH / ASPIRATIONAL**: `docs/MEGA_SCRAPER_ENGINE_RESEARCH.md`, `docs/TALLOW_FULL_FEATURES_REPORT.md`.
- **HISTORICAL TASK BOOKKEEPING**: `docs/tallow-scraper-full-task-list.md` until checkboxes are reconciled.

## Exact commands and outputs recorded

### Command: file-size/line inventory

```bash
python3 - <<'PY'
from pathlib import Path
root = Path('/mnt/Personal/Nixe')
paths = [
    'docs/mega/tallow-1000x-phase-execution-log.md',
    'docs/mega/tallow-1000x-capability-matrix.md',
    'docs/mega/tallow-1000x-blocker-register.md',
    'docs/browser-specs.md',
    'docs/TALLOW-CAPABILITIES.md',
    'docs/TALLOW_FULL_FEATURES_REPORT.md',
    'docs/MEGA_SCRAPER_ENGINE_RESEARCH.md',
    'docs/tallow-scraper-full-task-list.md',
    'docs/browser-reference.html',
    'docs/tallow-transfer-browser-guide.html',
    'docs/benchmarks/benchmark-protocol.md',
]
for rel in paths:
    p=root/rel
    print(f'{rel}\tlines={sum(1 for _ in p.open(errors="ignore"))}\tbytes={p.stat().st_size}')
PY
```

Output:

```text
docs/mega/tallow-1000x-phase-execution-log.md	lines=644	bytes=50345
docs/mega/tallow-1000x-capability-matrix.md	lines=67	bytes=28986
docs/mega/tallow-1000x-blocker-register.md	lines=110	bytes=26643
docs/browser-specs.md	lines=1779	bytes=55913
docs/TALLOW-CAPABILITIES.md	lines=921	bytes=35493
docs/TALLOW_FULL_FEATURES_REPORT.md	lines=281	bytes=11358
docs/MEGA_SCRAPER_ENGINE_RESEARCH.md	lines=2063	bytes=95817
docs/tallow-scraper-full-task-list.md	lines=155	bytes=9393
docs/browser-reference.html	lines=1592	bytes=70400
docs/tallow-transfer-browser-guide.html	lines=689	bytes=35037
docs/benchmarks/benchmark-protocol.md	lines=174	bytes=6371
```

### Command: accepted Phase 1-11 evidence excerpts

```bash
python3 - <<'PY'
from pathlib import Path
p=Path('/mnt/Personal/Nixe/docs/mega/tallow-1000x-phase-execution-log.md')
for start,end in [(124,140),(318,326),(354,364),(396,404),(432,443),(470,478),(510,517),(550,559),(591,601),(631,637)]:
    print(f'## lines {start}-{end}')
    lines=p.read_text().splitlines()
    for n in range(start,end+1):
        print(f'{n}:{lines[n-1]}')
PY
```

Key output excerpts:

```text
140:- Gate result: BLK-002, BLK-004, BLK-005, BLK-006, and BLK-020 are closed for Linux/CachyOS Phase 1. Windows BLK-001/BLK-003 remain deferred/non-target. Live browser launch proof is an explicit later/opt-in gate, not part of the default Phase 1 smoke ladder.
326:- Gate result: Phase 2 is complete for Linux/CachyOS contract consolidation, producer migration, local/native request-plan runtime, zero-I/O live policy preflight, fail-closed safety gates, artifact integrity, and visible stdlib drift classification. This does not claim production/live scraper readiness.
364:- Gate result: Phase 3 is accepted for browser stdlib facade/contract metadata and CDP pipe/fallback fail-closed boundaries only. BLK-011 is complete for the non-live browser contract facade. BLK-012 is complete as an explicit unsupported/fail-closed boundary. This does not claim live browser launch, live external scraping, screenshots/HAR, credentialed browser sessions, production browser fallback readiness, benchmarks, production compliance, or Windows support.
404:- Gate result: Phase 4 is accepted for local/non-live browser fallback planning, reason-coded routing, budgets, artifact policy hooks, and fail-closed live behavior only. This does not claim live browser launch, live external scraping/crawling, screenshots/HAR/DOM capture against live targets, credential/session handoff, vault auth, production compliance, production fallback readiness, benchmarks, deploy/release readiness, or Windows support.
443:- Gate result: Phase 5 is accepted for local/mock schema-defined row production, validation, quarantine, and artifact proof. BLK-009 is complete for the local/mock gate and remains production/live deferred. This does not claim live website extraction, external production dataset support, production crawler/extractor readiness, browser fallback/live DOM extraction, screenshots/HAR, vault-backed auth, production compliance, benchmarks, or Windows support.
478:- Gate result: Phase 6 is accepted for local durable queue state, adaptive/per-domain budget state, checkpoint/resume, DLQ, blocked-target classification, and byte-checked artifact proof only. This does not claim production queue execution/readiness against real external targets, live scraping/crawling, real secrets/vault work, destructive purge behavior, deploy/release readiness, benchmarks/performance superiority, or Windows support.
517:- Gate result: Phase 7 is accepted for local artifact bundle packaging, dry-run replay planning, metrics extraction, domain dashboard output, and hash-checked artifact proof only. This does not claim production incident automation, live replay, live external scraping/crawling, destructive retention purge/delete, production compliance enforcement, benchmark/performance superiority, deploy/release readiness, or Windows support.
559:- Gate result: Phase 9 is accepted for local/no-secret compliance gate proof only. This does not claim live external scraping/crawling, real vault/secret integration, legal approval, destructive retention purge/delete, production compliance readiness, deploy/release readiness, paid API readiness, or Windows support.
601:- Gate result: Phase 10 is accepted for local/mock/offline benchmark protocol artifact generation, validation-quality accounting, artifact integrity, and offline/mock Firecrawl comparison only. This does not claim live external scraping/crawling, Firecrawl service/API startup, paid API comparison, large benchmark execution, production scraper readiness, performance superiority, deploy/release readiness, or Windows support.
637:- Gate result: Phase 11 is accepted for fixture-only Tallow Search route-mix proof and fixture-only HackTheCart import contract proof. This does not claim live external scraping/crawling, production DB/search-index writes, all-sites/full-catalog rollout, production Tallow Search readiness, production HackTheCart import readiness, real secrets/vault readiness, legal/compliance approval, deploy/release readiness, paid benchmark/API readiness, or Windows support.
```

### Command: current runtime/status guardrails

```bash
python3 - <<'PY'
from pathlib import Path
root=Path('/mnt/Personal/Nixe')
checks={
 'src/stdlib/browser.rs':['claims_live_browser_ready','http_to_live_browser_fallback_ready','captures_screenshots_har_dom','uses_credentials_or_sessions','unsupported_fail_closed'],
 'src/browser/fallback.rs':['would_launch_browser','performed_network_io','captured_artifacts','claims_live_browser_ready','claims_production_fallback_ready'],
 'artifacts/phase4/browser-fallback-service-local/decision-report.json':['"would_launch_browser"','"performed_network_io"','"captured_artifacts"','"claims_live_browser_ready"','"claims_production_fallback_ready"'],
}
for rel,terms in checks.items():
    text=(root/rel).read_text(errors='ignore').splitlines()
    print(f'## {rel}')
    for term in terms:
        for i,line in enumerate(text,1):
            if term in line:
                print(f'{i}:{line.strip()}')
                break
PY
```

Output:

```text
## src/stdlib/browser.rs
63:bool_field("claims_live_browser_ready", false),
161:bool_field("http_to_live_browser_fallback_ready", false),
189:bool_field("captures_screenshots_har_dom", false),
190:bool_field("uses_credentials_or_sessions", false),
90:"unsupported_fail_closed",
## src/browser/fallback.rs
146:pub would_launch_browser: bool,
147:pub performed_network_io: bool,
148:pub captured_artifacts: bool,
149:pub claims_live_browser_ready: bool,
150:pub claims_production_fallback_ready: bool,
## artifacts/phase4/browser-fallback-service-local/decision-report.json
80:"would_launch_browser": false,
81:"performed_network_io": false,
82:"captured_artifacts": false,
83:"claims_live_browser_ready": false,
84:"claims_production_fallback_ready": false
```

### Command: stale/live/performance claim probes

```bash
python3 - <<'PY'
from pathlib import Path
root=Path('/mnt/Personal/Nixe')
queries={
 'docs/TALLOW-CAPABILITIES.md':['Browser Automation (270 Features)','Network HAR recording','Performance (10K pages)','Tests passing','Windows 10/11 x64'],
 'docs/browser-reference.html':['100% real browser automation','Screenshots & PDF Export','Performance (10K pages)','Live Browser Sharing','Complete API Reference'],
 'docs/MEGA_SCRAPER_ENGINE_RESEARCH.md':['TurboCrawler','All modules: PRODUCTION READY','STATUS: ALL 8 GAPS FIXED','Bright Data charges','Tallow | **Yes'],
 'docs/TALLOW_FULL_FEATURES_REPORT.md':['L5: dual-mode','pipe-only transport','Current single snapshot binary supports'],
 'docs/tallow-scraper-full-task-list.md':['Run Tallow baseline benchmarks','one command for production run','screenshot and HAR capture'],
 'docs/browser-specs.md':['This document is a capability map','HAR Recording','Visual Testing & Screenshots','Distributed Pool'],
}
for rel,terms in queries.items():
    lines=(root/rel).read_text(errors='ignore').splitlines()
    print(f'## {rel}')
    for term in terms:
        found=False
        for i,line in enumerate(lines,1):
            if term.lower() in line.lower():
                print(f'{i}:{line.strip()[:240]}')
                found=True
                break
        if not found:
            print(f'NOT_FOUND:{term}')
PY
```

Output:

```text
## docs/TALLOW-CAPABILITIES.md
14:4. [Browser Automation (270 Features)](#4-browser-automation-270-features)
NOT_FOUND:Network HAR recording
NOT_FOUND:Performance (10K pages)
846:| **Tests passing** | 4,633+ |
904:| **OS** | Windows 10/11 x64 (primary), Linux x64/ARM64, macOS ARM64 |
## docs/browser-reference.html
165:<li><strong>100% real browser automation</strong> — controls actual Chrome, not a fake implementation</li>
139:<li><a href="#screenshots">Screenshots & PDF Export</a></li>
1328:<tr><td><strong>Performance (10K pages)</strong></td><td>~4 seconds headless</td><td>~8-10 seconds</td><td>~10-12 seconds</td></tr>
145:<li><a href="#live-view">Live Browser Sharing</a></li>
6:<title>Tallow Browser — Complete API Reference</title>
## docs/MEGA_SCRAPER_ENGINE_RESEARCH.md
92:- **TurboCrawler**: HTTP-first + browser fallback (10-100x faster on static pages)
2063:*All modules: PRODUCTION READY*
1413:> **STATUS: ALL 8 GAPS FIXED.** See Section 15 below.
241:**Bright Data charges $5-17/GB for what this engine does for $0.**
NOT_FOUND:Tallow | **Yes
## docs/TALLOW_FULL_FEATURES_REPORT.md
174:- L5: dual-mode + mobile/ipv6 + slider + HAR/full archive, concurrency 200
176:Route-policy depth/transport increases by level, with L5 using unlimited depth + pipe-only transport.
209:Current single snapshot binary supports:
## docs/tallow-scraper-full-task-list.md
104:- [x] TSK-1203 Run Tallow baseline benchmarks and save raw benchmark artifacts.
134:- [x] TSK-1601 Add one command for production run with config file input.
58:- [ ] TSK-0604 Add screenshot and HAR capture on fallback failures.
## docs/browser-specs.md
3:> **Phase 4 verification status (Linux/CachyOS, 2026-06-13):** This document is a capability map, not a production readiness claim. Current accepted evidence is limited to WebSocket CDP contracts, non-live/mock browser-flow tests, a non-liv
700:### HAR Recording
36:18. [Visual Testing & Screenshots](#18-visual-testing--screenshots)
41:23. [Distributed Pool](#23-distributed-pool)
```

### Tool-block note

I attempted one initial combined `pwd && git status --short ...` command, but the terminal tool blocked it with: `BLOCKED: User denied this command...`. I did not retry that command. The audit continued using read-only file reads and Python content probes only.

## Actions not taken

- No live external scraping/crawling.
- No secrets/vault/credential files accessed.
- No deploy/publish/release/remote modifications.
- No source/shared docs edited.
- No destructive migrations/deletes/purges/data rewrites.
- No paid/cost APIs.
- No Windows support work.

## Bottom line for integration

The later integration pass should prioritize **truth labels and cross-links**, not new runtime claims. The safest one-line contract to preserve is:

> Current accepted evidence is Linux/CachyOS local/non-live/offline/fixture scoped. Live browser launch, live external scraping, screenshots/HAR/DOM capture, credentialed sessions, production compliance/readiness, performance superiority, paid/live benchmarks, production DB/search-index writes, all-sites rollout, and Windows support remain explicitly unaccepted/human-gated.
