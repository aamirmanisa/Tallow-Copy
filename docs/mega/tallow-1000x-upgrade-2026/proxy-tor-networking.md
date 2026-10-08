# Tallow Networking / Egress / Proxy / Tor — Audit

**Scope:** proxy backends, Tor module, browser proxy-routing mechanism, multi-tier rotation readiness.
**Method:** read-only source audit of `/mnt/Personal/Nixe`. Every claim cites `file:line`.
**Classification legend:** REAL = functional implementation; STUB = placeholder/counter-only/honest "not built"; GATED = feature-gated / not wired to runtime.

---

## 1. Proxy backends: REAL vs placeholder

There are **two unrelated "ip_pool" modules**; only one is the placeholder reported upstream.

### 1a. `src/net/ip_pool.rs` — the placeholder "IPPool" connection pool
This is the `IPPool` language primitive (Tallow `IPPool` spec). Backend abstraction `IpPoolBackend` (`src/net/ip_pool.rs:70`).

| Backend | Status | Evidence |
|---|---|---|
| `EpollBackend` | **REAL** | binds actual `TcpListener`s on `127.0.0.1:0`, returns real `local_addr()`, honest error on bind failure (`src/net/ip_pool.rs:114-173`). |
| `IoUring` | **STUB (aliased)** | `BackendType::IoUring` maps to `EpollBackend`, not a real io_uring runtime — comment says "until the io_uring runtime is wired up" (`src/net/ip_pool.rs:284-286`, `275-276`). |
| `StubDpdkBackend` | **STUB (honest)** | every `acquire_connection` returns "DPDK backend not built/available… hugepages… dpdk-sys" error; never fabricates a connection (`src/net/ip_pool.rs:207-240`, esp. `225-240`). `capacity()` = 0 (`src/net/ip_pool.rs:250-252`). |

So the "ip_pool backends are placeholder" report is **accurate but only for DPDK + io_uring**; Epoll is real.

### 1b. `src/browser/ippool.rs` — connection manager (REAL, but thin)
`IpPool`/`ConnectionSlot`/`IpBinding::{Local, Socks5, HttpProxy, Direct}` (`src/browser/ippool.rs:21-35`). `next_binding()` implements round-robin / least-connections / random / per-request and returns an `IpBinding` enum (`src/browser/ippool.rs:218-275`). REAL, but note: it only **selects a binding** — it does not itself open the outbound socket (no `connect` in this file); actual socket I/O is in `tallow-net::privacy::socks5.rs`. Kernel tuning is real (`src/browser/ippool.rs:298-319`).

### 1c. `src/browser/proxy.rs` — multi-tier ProxyPool (REAL, full-featured)
- `ProxyTier::{Mobile, Residential, Isp, Datacenter, Tor, Direct}` + `fallback_chain()` (`src/browser/proxy.rs:25-64`).
- `ProxyEntry` with **username/password auth** fields for commercial residential/mobile gateways (`src/browser/proxy.rs:67-111`).
- `ProxyPool` with sticky sessions, per-domain cooldown, round-robin, health scores, `report_blocked` risk-escalation (`src/browser/proxy.rs:213-533`).
- `select_egress_for_domain` = sticky → `ProxyIntelligence::select_best` → static fallback chain (`src/browser/proxy.rs:325-365`).
- **Real health-check**: `check_proxy_health` performs an actual SOCKS5 handshake incl. RFC 1929 auth + a `GET /ip` through the tunnel; HTTP CONNECT-style probe (`src/browser/proxy.rs:544-701`). Background checker `start_health_check` (`src/browser/proxy.rs:713-857`).

### 1d. `src/browser/proxy_intelligence.rs` — REAL
Hardcoded ASN DB of 200+ ASNs (`src/browser/proxy_intelligence.rs:352-500+`), `select_best` scoring (`:1454`), external reputation via **real HTTP** to IPQS (`TALLOW_IPQS_KEY`) or ipinfo.io (`:136-233`), `refresh_reputation` (`:1405`), `escalate_domain` (`:1595`).

### 1e. `src/browser/free_proxies.rs` — REAL
`fetch_proxy_lists` + `validate_proxies` via real `reqwest::Proxy::all(socks5://…)` against `https://httpbin.org/ip` (`src/browser/free_proxies.rs:33-143`).

### 1f. `src/browser/ipv6_pool.rs` — REAL
`Ipv6Pool` prefix address generation (`:100-216`); `MobileProxyManager` with real rotation via HTTP endpoint (`rotate_via_http` raw TCP, `:621-672`), AT commands (`:677-714`), ADB airplane mode (`:716-745`).

### 1g. `src/browser/circuit_breaker.rs` — REAL
Full Closed/Open/HalfOpen circuit breaker + `CircuitBreakerRegistry` (`src/browser/circuit_breaker.rs:11-186`).

### 1h. `src/browser/distributed/relay.rs` — **STUB**
`CdpRelay::start()` only sets a bool and prints — "Real QUIC listener would use quinn::Endpoint::server()" (`src/browser/distributed/relay.rs:28-35`). `route_command` returns a stub JSON routing-metadata blob, not a real CDP forward (`:55-80`). This is the one clear distributed-networking placeholder.

### 1i. `crates/tallow-net/src/privacy/socks5.rs` — REAL
`Socks5Connector` using `tokio_socks::tcp::Socks5Stream`, incl. `connect_hostname` (remote DNS, Tor-safe) and password auth (`crates/tallow-net/src/privacy/socks5.rs:179-231`).

---

## 2. Tor module (`src/tor/`) — real, but only partially wired

**The code is REAL and functional:**
- `TorManager::start(count)` spawns a real `tor` binary per instance, writes a `torrc` (`SocksPort`/`ControlPort`/`CookieAuthentication`), and waits up to 30s for bootstrap (`src/tor/manager.rs:100-187`). `detect_system_tor` connects to `127.0.0.1:9051` (`:77-90`). `find_tor_binary` searches `$PATH`/common paths (`:228-256`).
- `TorControlPort` is a full control-port protocol client: `AUTHENTICATE` (none/cookie/password), `SIGNAL NEWNYM` (with 10s throttle), `GETINFO` (`crates/tallow-net/src/privacy/tor_control.rs:123-329`).
- `TorPool` provides circuit rotation (`fresh_circuit`, `isolate`, `new_circuit`, `exit_ip`) and `attach_browser` returning a `TorBrowserEgress { proxy_url, profile }` (`src/tor/pool.rs:66-213`).
- `tor_browser_profile()` + `adjust_stealth_for_tor()` produce a real Firefox/Tor-Browser fingerprint (`src/browser/tor_stealth.rs:17-81`).

**How it is wired (real call sites):**
- CLI: `tallow tor start/status` → `tallow::tor::TorManager::start(...)` / `detect_system_tor()` (`src/main.rs:6286-6322`).
- Tallow language stdlib: `TorPool.new` → `crate::tor::TorPool::new(...)` (`src/interp.rs:8180-8203`), plus `TorPool.stop` (`:8242`), `TorPool.new_circuit` (`:8257`), `TorPool.exit_ip` (`:8291`).

**What is NOT wired (gap):**
- `TorPool::attach_browser` and `TorPool::fresh_circuit` (`src/tor/pool.rs:91-155`) have **zero call sites** in the runtime — no code takes a Tor circuit and assigns it to `BrowserConfig.proxy` automatically.
- The `--tor` browser flag does **not** spawn/manage Tor; it hardcodes `browser_config.proxy = Some("socks5://127.0.0.1:9050")` and assumes a system Tor is already listening (`src/main.rs:5715-5716`).
- Conclusion: Tor is **fully functional as a subsystem** (spawn/control/rotate/isolate) but **not integrated** into the automatic browser-egress path.

---

## 3. Browser proxy-routing mechanism (exact chain)

1. **Config source → `BrowserConfig.proxy`:**
   - CLI `--tor` → `proxy = Some("socks5://127.0.0.1:9050")`; `--proxy <url>` → `proxy = Some(p)` (`src/main.rs:5715-5719`).
   - Fallback: if `config.proxy` is unset, take `pool.proxies.first()` (`src/browser/config/mod.rs:187-192`).

2. **`BrowserConfig.proxy` → Chromium flag:**
   - `process.rs`: `cmd.arg(format!("--proxy-server={proxy}"))` + `cmd.arg("--proxy-bypass-list=localhost;127.0.0.1")` (`src/browser/process.rs:228-233`).
   - Duplicate path in `pool.rs` launch: `config.args.push(format!("--proxy-server={proxy_url}"))` (`src/browser/pool.rs:852-856`).
   - Per-context CDP path: `create_browser_context_with_proxy` sets `params["proxyServer"]` (`src/browser/cdp.rs:848-856`).

3. **`TALLOW_PROXY` / `TALLOW_TOR` env (HTTP stdlib + scheduler):**
   - Set by the scheduler when a job has `tor`/`proxy`: `cmd.env("TALLOW_TOR","1")` / `cmd.env("TALLOW_PROXY", p)` (`src/browser/scheduler.rs:837-842`, mirrored in `src/main.rs:5990-5995` and `src/interp.rs:10218-10221`).
   - Consumed by `detect_proxy()` → `ureq::Proxy::new(proxy_url)` / `TALLOW_TOR=1` → `socks5://127.0.0.1:9050` (`src/stdlib/http.rs:60-76`), applied to the shared `ureq` agent (`:92-99`). Also read in `src/stdlib/deals.rs:950-952`.

Note the **two routing layers**: browser egress uses the Chromium `--proxy-server` flag; the non-browser HTTP stdlib uses `TALLOW_PROXY`/`TALLOW_TOR` via `ureq`.

---

## 4. What's needed for reliable multi-tier rotation (residential/DC/mobile + Tor fallback)

**Key structural gap — selection is not applied to navigation.**
`AntiBotOrchestrator::execute_request` calls `select_proxy_for_domain(...)` and gets `proxy_url`, but that URL is used **only** for cookie-jar bookkeeping (`jar.proxy_url = proxy_url`, `src/browser/antibot.rs:525`) and `report_response` (`:584`). The actual request is `page.navigate(url, …)` (`:555`) on a browser that was already launched with a **fixed** proxy at step (3) above. `_proxy_tier` is explicitly discarded (`:508`). Same in `ProxyPool::select_egress_for_domain` — it returns a `ProxyEntry`, but nothing in the live path re-points the browser at it.

**To make rotation reliable, the work is:**
1. **Per-request/per-domain proxy switching** — route the selected `proxy_url` into the browser at request time. The primitives already exist (`create_browser_context_with_proxy`, `cdp.rs:848`; `--proxy-server` relaunch, `process.rs:229`) but are not called from `execute_request`. This is the #1 missing link.
2. **Wire Tor into egress** — call `TorPool::attach_browser`/`fresh_circuit` (`src/tor/pool.rs:91-155`, currently uncalled) to produce `socks5h://127.0.0.1:9050` + Tor fingerprint and assign to `BrowserConfig.proxy`; replace the hardcoded `--tor` path (`main.rs:5716`).
3. **Commercial provider integration** — `ProxyEntry.username/password` exist for residential/mobile/ISP gateways (`proxy.rs:82-111`) but there is no Bright Data / Oxylabs / IPRoyal / Smartproxy connector; tiers are only populated via `add_tor_instances` / `add_list` / free-proxy lists.
4. **Backend honesty** — finish or de-list `StubDpdkBackend` (`net/ip_pool.rs:215`) and the `IoUring→Epoll` alias (`:285`); complete the `CdpRelay` QUIC listener (`distributed/relay.rs:28-35`).
5. **Sticky-session bug risk** — `select_fallback_chain` creates sticky sessions but `antibot::select_proxy_for_domain` explicitly removes the sticky entry before every selection (`antibot.rs:405`), which defeats per-domain stickiness in that path; reconcile the two selectors.
6. **Tor SOCKS port mismatch** — `ProxyPool::add_tor_instances` assumes ports `9050, 9052, …` (`proxy.rs:277-288`) while `TorManager::start` uses `9050 + i*2` for SOCKS and `9051 + i*2` for control (`tor/manager.rs:107-108`) — consistent, but `detect_system_tor` hardcodes `9050/9051` and won't see multi-instance managed Tor unless wired through `TorPool`.

---

## Summary table

| Component | File(s) | Verdict |
|---|---|---|
| ProxyPool / tiers / health / escalation | `browser/proxy.rs`, `proxy_intelligence.rs` | REAL |
| Free proxy fetch/validate | `browser/free_proxies.rs` | REAL |
| IPv6 pool + mobile rotation | `browser/ipv6_pool.rs` | REAL |
| Connection manager | `browser/ippool.rs` | REAL (selects binding only) |
| Circuit breaker | `browser/circuit_breaker.rs` | REAL |
| SOCKS5 connector | `crates/tallow-net/.../socks5.rs` | REAL |
| IPPool backends (epoll/io_uring/DPDK) | `net/ip_pool.rs` | epoll REAL; **io_uring+DPDK STUB** |
| CDP relay (QUIC) | `browser/distributed/relay.rs` | **STUB** |
| Distributed scheduler/discovery/coordinator/registry | `browser/distributed/*` | REAL (in-memory; mDNS real via `mdns-sd`) |
| Tor manager/pool/control | `src/tor/*`, `tallow-net/.../tor_control.rs` | REAL code; **partially wired** (CLI + stdlib only) |
| Browser proxy routing | `process.rs`, `pool.rs`, `cdp.rs`, `main.rs`, `stdlib/http.rs` | REAL, but selection→navigation not connected |
