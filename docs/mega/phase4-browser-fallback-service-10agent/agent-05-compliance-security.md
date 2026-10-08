# Agent 05 — Compliance / Security / Privacy Audit

Phase: `phase4-browser-fallback-service`  
Mode: report-only; no implementation, no live browser launch, no external scraping, no credential/secret use.

## Scope inspected

Allowed-scope files inspected for compliance/security/privacy implications:

- `docs/mega/phase4-browser-fallback-service-10agent/README.md`
- `src/browser/process.rs`, `src/browser/cdp.rs`, `src/browser/page.rs`
- `src/browser/route_model.rs`, `src/browser/router.rs`
- `src/browser/compliance.rs`, `src/browser/privacy.rs`, `src/browser/snapshot_sampler.rs`
- `src/browser/session.rs`, `src/browser/auth.rs`
- `src/browser/config/browser_conf.rs`, `src/browser/config/network_conf.rs`, `src/browser/config/privacy_conf.rs`
- `src/stdlib/browser.rs`, `stdlib/browser.tl`
- `tests/browser_contracts.rs`

No live browser, network target, scraping, capture, credential, vault, deploy, destructive, paid, or Windows actions were run.

## Executive finding

Phase 4 can be made safe only if the fallback service is explicitly a **local/non-live planner/service proof** and remains **fail-closed** for live execution. Existing code has useful hooks—pipe transport fail-closed, route budgets/reason tags, privacy/redaction helpers, default-disabled HAR/network recording config, isolated user-data defaults—but also exposes high-risk surfaces (screenshot/PDF/DOM snapshot, HAR/trace/session persistence, OAuth/TOTP/auth helpers, browser daemon/pool/session reuse declarations, unknown-retailer allow semantics). The Phase 4 service must therefore add policy gates around these surfaces and make all production/live/legal/security claims explicit non-claims.

## Observed supporting facts

1. **Phase 4 charter already sets the correct hard boundary.** `README.md` forbids live browser launch, live external scraping/crawling, HAR/screenshot/DOM capture against live targets, real cookie/session handoff, production budgets, secrets, deploys, and legal/compliance decisions.
2. **CDP pipe transport is fail-closed before Chrome spawn.** `src/browser/process.rs` documents pipe as unsupported/fail-closed and returns an error when `config.use_pipe` is true before command construction/spawn.
3. **Browser launch uses isolated user data by default.** `BrowserConfig.user_data_dir: None` resolves to a generated/isolated directory; reserved user args include `--user-data-dir`, `--remote-debugging-port`, `--remote-debugging-pipe`, `--proxy-server`, and headless/proxy bypass flags.
4. **Route model has reason/budget metadata but permissive defaults.** `RouteRequestPolicy::default()` sets `allow_browser: true` and `supports_browser: true`; Phase 4 fallback service defaults should override this to `allow_browser=false` unless a non-live/local proof context is explicitly selected.
5. **Unknown retailer compliance currently allows public-data scraping with a concern.** `ComplianceManager::is_scrape_allowed` denies authenticated-looking URLs, but for missing retailer boundary returns `allowed: true` with `LegalBasis::PublicData`; Phase 4 must fail closed for unknown external targets.
6. **Privacy redaction and retention helpers exist but are not sufficient as artifact gates.** `scan_and_redact` handles text PII classes; `RetentionRegistry` treats unknown content as expired; config defaults enable PII scanning/redaction and 30-day retention. However screenshot/PDF/DOM/HAR/trace/session captures can still contain non-text secrets/PII unless policy blocks or redacts them before persistence.
7. **High-risk capture/session/auth APIs exist in allowed scope.** `page.rs` exposes screenshot/PDF and DOM snapshot CDP calls; `stdlib/browser.tl` declares Screenshot, HAR recorder, TraceRecorder, BrowserPool, BrowserDaemon, and SessionManager; `session.rs` and `auth.rs` expose cookie/storage save/restore, login session restore, TOTP, and OAuth token capture helpers. These must be out-of-scope or synthetic-only for Phase 4.

## Required Phase 4 fail-closed requirements

### 1. Live launch policy

- Default policy must be `live_launch_allowed=false` and `allow_browser=false`.
- Any code path that would spawn Chrome, connect to a real CDP endpoint, open a debug port, reuse a browser daemon, or acquire from a browser pool must return a reason-coded denial in Phase 4 proof mode.
- CDP pipe remains `unsupported_fail_closed`; no latency/performance claim should be made for pipe until a later implementation proves it.
- WebSocket CDP may be referenced only as existing implementation context; Phase 4 completion must not claim live WebSocket fallback readiness.

Required denial reason examples:

- `live_browser_launch_denied_phase4_non_live`
- `cdp_pipe_unsupported_fail_closed`
- `browser_daemon_reuse_denied_phase4`
- `external_cdp_endpoint_denied_phase4`

### 2. External target policy

- Default target allowlist should be local-only: `localhost`, `127.0.0.1`, `::1`, in-memory/mock CDP, fixture files, or synthetic test domains that never perform network I/O.
- All external `http://`/`https://` targets must be denied unless a later phase adds explicit human approval and compliance gates.
- Unknown retailer/domain must fail closed. Existing `ComplianceManager` behavior that allows unknown retailers with a concern is not sufficient for Phase 4 fallback service.
- Auth-looking paths (`/account`, `/login`, `/signin`, `/checkout`, `/cart`, `/orders`, `/profile`, etc.) should deny even in local proofs unless the target is a synthetic fixture explicitly labeled no-secret.
- Robots/rate-limit helpers are not legal authorization; they must not be used as a substitute for external target approval.

Required denial reason examples:

- `external_target_denied_phase4_non_live`
- `unknown_domain_policy_denied`
- `auth_path_denied_no_secret_phase4`
- `robots_not_authorization`

### 3. Screenshots, HAR, DOM, PDF, trace, and raw capture

- Capture defaults must be off: screenshot, PDF, DOM snapshot, HAR recording, WebSocket frame monitoring, trace screenshots/network, snapshot sampler writes.
- No capture against live targets may be permitted in Phase 4.
- Local/mock captures, if any later agent implements them, should require explicit artifact policy fields: `capture_allowed=true`, `target_class=local_fixture|mock_cdp`, `redaction_required=true`, `retention_days`, `artifact_kind`, and `reason_code`.
- DOM/HAR/trace artifacts must be treated as secret-bearing by default because they may include cookies, headers, bearer tokens, OAuth fragments, addresses, emails, phone numbers, and session IDs.
- Screenshot/PDF artifacts must be treated as non-redactable by text-only scanners and should remain disabled unless the proof uses a synthetic page with no PII/secrets.

Required denial reason examples:

- `capture_denied_live_target`
- `har_denied_phase4_default_off`
- `dom_snapshot_denied_without_artifact_policy`
- `screenshot_denied_non_redactable_artifact`
- `trace_denied_contains_network_or_screenshots`

### 4. Cookies, sessions, auth refs, and credentials

- Phase 4 must not accept, read, write, import, export, persist, restore, or hand off real cookies, localStorage/sessionStorage, browser profiles, OAuth tokens, refresh tokens, TOTP secrets, API keys, passwords, vault references, or credential file paths.
- `SessionManager`, `session.rs`, and `auth.rs` surfaces must be explicitly classified as `out_of_scope_phase4` except for synthetic/no-secret unit tests.
- User-provided `user_data_dir` should be denied in Phase 4 proof mode to prevent accidental reuse of a real browser profile.
- Any auth reference in a request/plan should be metadata-only and redacted in logs/artifacts. The service should refuse to dereference or validate it.

Required denial reason examples:

- `cookies_denied_no_session_reuse_phase4`
- `user_data_dir_denied_profile_reuse_risk`
- `auth_ref_denied_no_secret_phase4`
- `oauth_token_capture_denied_phase4`
- `totp_secret_denied_phase4`

### 5. Redaction and retention

- Text redaction should run before any local artifact persistence, but redaction is not enough to permit live capture.
- URLs in logs/artifacts should be normalized and stripped of query strings/fragments by default because OAuth and tracking tokens commonly appear there.
- HAR/DOM/trace need structured redaction for headers, cookies, authorization values, query params, fragments, request/response bodies, and storage keys before persistence.
- Retention must be bounded for Phase 4 artifacts. Recommended default: local proof artifacts only, 0-7 days unless the parent plan requires longer; unknown/unregistered content should be expired/denied.
- Cleanup should be idempotent and safe; no destructive cleanup outside the Phase 4 artifact directory.

Required denial/rewrite examples:

- `artifact_redaction_required`
- `artifact_retention_required`
- `url_query_fragment_redacted`
- `unknown_content_treated_expired`

### 6. Budgets and cost

- Existing route budgets are useful for reason-coded planning, but they are not authorization to launch a browser, call paid services, use proxies, solve CAPTCHAs, or scrape live targets.
- Browser/T4 routing must not be selected for live work merely because it is within microusd budget.
- Budget exhaustion should fail closed, not silently escalate to a more expensive transport.
- Phase 4 should label all budget values as local estimates/non-production and should avoid production SLO, cost, legality, compliance, or anti-bot bypass claims.

Required denial reason examples:

- `budget_exhausted_fail_closed`
- `budget_not_live_authorization`
- `paid_resource_denied_phase4`
- `production_budget_claim_denied`

## Recommended non-production semantics for Phase 4

The fallback planner/service should emit a decision object resembling:

```text
allowed=false|true_for_local_mock_only
live_launch_allowed=false
external_network_allowed=false
target_class=local_fixture|mock_cdp|external_denied|unknown_denied
transport_decision=T1|T2|T3|T4_denied
fallback_reason=<stable reason code>
budget_class=<cheap|standard|expensive>
budget_within_cap=<bool>
budget_authorizes_live=false
capture_policy={ screenshots:false, har:false, dom:false, trace:false }
session_policy={ cookies:false, storage:false, profile_reuse:false, auth_refs:false }
redaction_required=true
retention_days=<bounded integer>
non_claim="Phase 4 is a local/non-live proof and does not claim production/live fallback readiness or legal/compliance approval."
```

## Non-claims that should be explicit in docs/API output

- No production readiness.
- No legal/compliance approval.
- No live browser fallback readiness.
- No live external scraping/crawling readiness.
- No permission to bypass auth, paywalls, bot controls, CAPTCHA, ToS, robots, or rate limits.
- No credential/session/vault handling.
- No guarantee that redaction removes all PII from binary/screenshots/PDF/HAR/DOM artifacts.
- No budget value authorizes paid/live resource use.

## Issues / gaps to block or track

| Severity | Area | Gap | Recommendation |
|---|---|---|---|
| High | External policy | Unknown retailer currently returns allowed public-data in `compliance.rs`. | Phase 4 service must override to fail closed for unknown/external domains. |
| High | Live routing | `RouteRequestPolicy::default()` allows browser/T4. | Phase 4 planner defaults must set `allow_browser=false` and deny live launch explicitly. |
| High | Capture | Screenshot/PDF/DOM snapshot/HAR/trace surfaces exist and can contain secrets/PII. | Disable by default; allow only synthetic/local fixtures with artifact policy, redaction, and retention. |
| High | Session/auth | Cookie/storage save/restore, login session restore, OAuth token capture, and TOTP helpers exist. | Mark out-of-scope for Phase 4 except synthetic tests; deny real auth refs and profile reuse. |
| Medium | Redaction | Text PII redaction exists but does not cover binary screenshots/PDF or all HAR/DOM/trace secrets. | Treat non-text captures as denied or secret-bearing; add structured redaction requirements before any persistence. |
| Medium | Budgets | Cost metadata could be misread as live permission. | Emit `budget_not_live_authorization`; fail closed on budget exhaustion/escalation. |
| Medium | Stdlib docs | `stdlib/browser.tl` declares daemon/pool/session/capture APIs beyond Phase 4 proof. | Phase 4 docs/output must label these as non-live/out-of-scope unless policy-denied. |

## Commands and outputs

### Command 1

```sh
python3 - <<'PY'
from pathlib import Path
root = Path('/mnt/Personal/Nixe')
report = root/'docs/mega/phase4-browser-fallback-service-10agent/agent-05-compliance-security.md'
print('cwd', Path.cwd())
print('report_exists', report.exists())
for rel in [
    'docs/mega/phase4-browser-fallback-service-10agent/README.md',
    'src/browser/process.rs',
    'src/browser/route_model.rs',
    'src/browser/compliance.rs',
    'src/browser/privacy.rs',
    'src/browser/config/browser_conf.rs',
    'src/browser/config/network_conf.rs',
    'src/browser/config/privacy_conf.rs',
    'src/browser/session.rs',
    'src/browser/auth.rs',
    'src/browser/page.rs',
    'src/stdlib/browser.rs',
    'stdlib/browser.tl',
    'tests/browser_contracts.rs',
]:
    path = root/rel
    text = path.read_text(errors='replace')
    print(f'{rel}: lines={text.count(chr(10))+1} bytes={len(text.encode())}')
PY
```

Output:

```text
cwd /mnt/Personal/Nixe
report_exists False
docs/mega/phase4-browser-fallback-service-10agent/README.md: lines=79 bytes=4019
src/browser/process.rs: lines=1245 bytes=44081
src/browser/route_model.rs: lines=1276 bytes=40522
src/browser/compliance.rs: lines=423 bytes=13129
src/browser/privacy.rs: lines=1188 bytes=40745
src/browser/config/browser_conf.rs: lines=102 bytes=3414
src/browser/config/network_conf.rs: lines=120 bytes=3180
src/browser/config/privacy_conf.rs: lines=105 bytes=2725
src/browser/session.rs: lines=1012 bytes=33174
src/browser/auth.rs: lines=569 bytes=19926
src/browser/page.rs: lines=3536 bytes=132003
src/stdlib/browser.rs: lines=248 bytes=9160
stdlib/browser.tl: lines=1907 bytes=59008
tests/browser_contracts.rs: lines=150 bytes=5228
```

### Command 2

```sh
git status --short -- docs/mega/phase4-browser-fallback-service-10agent src/browser src/stdlib/browser.rs stdlib/browser.tl tests/browser_contracts.rs tests/browser_flow_runtime_integration.rs tests/browser_codegen_integration.rs docs/browser-specs.md
```

Output:

```text
M docs/browser-specs.md
 M src/browser/ab_detector.rs
 M src/browser/accessibility.rs
 M src/browser/adaptive_crawler.rs
 M src/browser/affiliate.rs
 M src/browser/ai_extract.rs
 M src/browser/antibot.rs
 M src/browser/auth.rs
 M src/browser/basket_optimizer.rs
 M src/browser/canary.rs
 M src/browser/captcha.rs
 M src/browser/cdp.rs
 M src/browser/circuit_breaker.rs
 M src/browser/compliance.rs
 M src/browser/config/browser_conf.rs
 M src/browser/config/loader.rs
 M src/browser/config/mod.rs
 M src/browser/config/stealth_conf.rs
 M src/browser/cookie_farm.rs
 M src/browser/crawl_queue.rs
 M src/browser/devices.rs
 M src/browser/distributed/coordinator.rs
 M src/browser/distributed/discovery.rs
 M src/browser/distributed/mod.rs
 M src/browser/distributed/registry.rs
 M src/browser/distributed/relay.rs
 M src/browser/distributed/scheduler.rs
 M src/browser/dlq.rs
 M src/browser/download.rs
 M src/browser/element.rs
 M src/browser/emulation.rs
 M src/browser/error.rs
 M src/browser/fingerprint_validator.rs
 M src/browser/frame.rs
 M src/browser/html_parser.rs
 M src/browser/http2_fingerprint.rs
 M src/browser/interaction.rs
 M src/browser/job_queue.rs
 M src/browser/markdown.rs
 M src/browser/ml/embeddings.rs
 M src/browser/ml/ml_matcher.rs
 M src/browser/ml/vector_store.rs
 M src/browser/mod.rs
 M src/browser/network.rs
 M src/browser/page.rs
 M src/browser/plugins.rs
 M src/browser/pool.rs
 M src/browser/price_history.rs
 M src/browser/privacy.rs
 M src/browser/process.rs
 M src/browser/product_matcher.rs
 M src/browser/provenance.rs
 M src/browser/proxy.rs
 M src/browser/quality_validator.rs
 M src/browser/ratelimit.rs
 M src/browser/recipe_parser.rs
 M src/browser/recording.rs
 M src/browser/resource_blocker.rs
 M src/browser/retry.rs
 M src/browser/robots.rs
 M src/browser/scheduler.rs
 M src/browser/schema_drift.rs
 M src/browser/search_engine.rs
 M src/browser/search_index.rs
 M src/browser/selector_chain.rs
 M src/browser/self_heal.rs
 M src/browser/session.rs
 M src/browser/shrinkflation.rs
 M src/browser/sitemap.rs
 M src/browser/smart_extract.rs
 M src/browser/snapshot_sampler.rs
 M src/browser/stealth.rs
 M src/browser/stealth_v2.rs
 M src/browser/structured_data.rs
 M src/browser/substitution.rs
 M src/browser/tor_stealth.rs
 M src/browser/trace.rs
 M src/browser/triangulation.rs
 M src/browser/typesense.rs
 M src/browser/visual.rs
 M src/browser/warmup.rs
 M src/browser/zip_rotation.rs
 M stdlib/browser.tl
 M tests/browser_codegen_integration.rs
?? docs/mega/phase4-browser-fallback-service-10agent/
?? src/browser/advanced_stealth.rs
?? src/browser/autonomous.rs
?? src/browser/behavior.rs
?? src/browser/dpi_bypass.rs
?? src/browser/dual_mode.rs
?? src/browser/fingerprint_coherence.rs
?? src/browser/free_proxies.rs
?? src/browser/intelligence.rs
?? src/browser/io_uring_http.rs
?? src/browser/ippool.rs
?? src/browser/ipv6_pool.rs
?? src/browser/llm_extract.rs
?? src/browser/network_stealth.rs
?? src/browser/perf_engine.rs
?? src/browser/presets.rs
?? src/browser/proxy_intelligence.rs
?? src/browser/reality.rs
?? src/browser/retry_intelligence.rs
?? src/browser/route_model.rs
?? src/browser/router.rs
?? src/browser/simd_parser.rs
?? src/browser/slider_captcha.rs
?? src/browser/stealth_v3.rs
?? src/browser/traffic_morph.rs
?? src/browser/turbo_crawler.rs
?? src/browser/vendor_detect.rs
?? src/stdlib/browser.rs
?? tests/browser_contracts.rs
?? tests/browser_flow_runtime_integration.rs
```

### Command 3

```sh
python3 - <<'PY'
from pathlib import Path
root = Path('/mnt/Personal/Nixe')
items = [
('src/browser/process.rs', ['Phase 3 status', 'if config.use_pipe', '--user-data-dir', 'RESERVED_EXTRA_ARG_FLAGS']),
('src/browser/route_model.rs', ['pub allow_browser', 'RouteBudgetClass', 'estimated_cost_microusd', 'budget_guardrail', 'is_d5_field']),
('src/browser/compliance.rs', ['is_scrape_allowed', 'looks authenticated', 'None => {', 'LegalBasis::PublicData']),
('src/browser/privacy.rs', ['scan_and_redact', 'RetentionRegistry', 'unknown content is treated as expired']),
('src/browser/config/browser_conf.rs', ['use_pipe = false', 'user_data_dir = ""', 'stealth: true']),
('src/browser/config/network_conf.rs', ['har_recording = false', 'websocket_monitor = false']),
('src/browser/config/privacy_conf.rs', ['pii_scan_enabled = true', 'redaction_enabled = true', 'retention_days = 30']),
('src/browser/session.rs', ['get_cookies', 'set_cookies', 'save_session', 'load_session']),
('src/browser/auth.rs', ['save_login_session', 'restore_login_session', 'generate_totp', 'access_token']),
('src/browser/page.rs', ['captureScreenshot', 'DOMSnapshot.captureSnapshot', 'should_fallback_navigate_response']),
('src/stdlib/browser.rs', ['Phase 3 does not claim', 'unsupported_fail_closed_for_live_execution', 'human_gate']),
('stdlib/browser.tl', ['Screenshot', 'HarRecorder', 'SessionManager', 'BrowserDaemonConfig']),
]
for rel, needles in items:
    lines = (root/rel).read_text(errors='replace').splitlines()
    print(f'## {rel}')
    for needle in needles:
        for i,l in enumerate(lines,1):
            if needle in l:
                print(f'{i}: {l.strip()}')
                break
        else:
            print(f'NOT_FOUND: {needle}')
PY
```

Output:

```text
## src/browser/process.rs
54: /// **Phase 3 status:** Pipe transport is explicitly unsupported/fail-closed.
186: if config.use_pipe {
62: "--user-data-dir",
59: const RESERVED_EXTRA_ARG_FLAGS: &[&str] = &[
## src/browser/route_model.rs
485: pub allow_browser: bool,
377: pub enum RouteBudgetClass {
364: pub fn estimated_cost_microusd(self) -> u64 {
418: pub route_budget_guardrail: String,
573: if is_d5_field(&normalized) {
## src/browser/compliance.rs
201: pub fn is_scrape_allowed(&self, url: &str, retailer: &str) -> ComplianceCheck {
200: /// Errs on the side of denying when a URL looks authenticated.
261: None => {
248: legal_basis: LegalBasis::PublicData,
## src/browser/privacy.rs
41: pub fn scan_and_redact(text: &str) -> PiiScanResult {
832: pub struct RetentionRegistry {
873: .unwrap_or(true) // unknown content is treated as expired
## src/browser/config/browser_conf.rs
17: /// use_pipe = false               # pipe transport (lower latency)
20: /// user_data_dir = ""             # empty = temp dir
58: stealth: true,
## src/browser/config/network_conf.rs
10: /// har_recording = false
12: /// websocket_monitor = false
## src/browser/config/privacy_conf.rs
9: /// pii_scan_enabled = true
10: /// redaction_enabled = true
12: /// retention_days = 30             # 0 = no auto-expiry
## src/browser/session.rs
41: pub async fn get_cookies(
63: pub async fn set_cookies(
452: pub fn save_session(
470: pub fn load_session(
## src/browser/auth.rs
23: pub async fn save_login_session(
42: pub async fn restore_login_session(
100: pub fn generate_totp(secret: &[u8], time_step: u64, digits: u32) -> String {
201: pub access_token: Option<String>,
## src/browser/page.rs
1218: .send_command_with_session("Page.captureScreenshot", Some(params), &self.session_id)
2013: "DOMSnapshot.captureSnapshot",
198: Err(err) if should_fallback_navigate_response(&err) => {
## src/stdlib/browser.rs
16: "Phase 3 does not claim live browser fallback, live scraping, or production readiness";
93: "unsupported_fail_closed_for_live_execution",
153: "human_gate",
## stdlib/browser.tl
742: /// Screenshot capture and comparison.
778: struct HarRecorder {
919: impl SessionManager {
720: fn config() -> BrowserDaemonConfig {
```

### Note on initial preflight

I also ran an initial broad `pwd && git rev-parse --show-toplevel && git status --short` command. The tool returned `/mnt/Personal/Nixe` for both working directory and repo root, then a very large dirty-worktree status output that was truncated by the harness. I reran the scoped `git status --short -- ...` command above to provide exact reportable output for the Phase 4 allowed scope.

## Conclusion

Agent 05 recommends treating Phase 4 as complete only when the browser fallback service emits local/non-live, reason-coded planner decisions with explicit denial of live launch, external targets, captures, sessions/auth, paid resources, and production/legal claims. Existing source surfaces are powerful enough to create privacy and compliance risk if accidentally wired into live mode; the Phase 4 policy layer must therefore be restrictive by default and explicit about every non-claim.
