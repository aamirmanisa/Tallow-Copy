# Tallow HTTP Layer Audit — HTTP-First Execution Readiness

**Date:** 2026-08-13 · **Scope:** read-only audit of the HTTP stack
**Goal:** determine what's needed to add a `fetch()` fast-path that fetches plain
HTTP instead of launching a full browser when JS isn't required (the "1000x speed" lever).

---

## TL;DR

Tallow has **three disjoint HTTP code paths** and **no HTTP-first decision point**:

| Path | Client | Proxy | TLS fingerprint | Notes |
|---|---|---|---|---|
| `fetch()` builtin | ureq (raw, ad-hoc) | ❌ | ❌ | `interp.rs:3341` |
| `http.get/post/put/delete` | ureq → wreq (stealth) | ✅ (ureq only) | ✅ (wreq only) | `http.rs:406` |
| `net.TorPool/ProxyChain.fetch` | ureq + socks5 | ✅ (hardcoded 9050) | ❌ | `net.rs:965` |
| Browser path | real Chrome via CDP | ✅ (`--proxy-server`) | ✅ (real browser TLS) | `process.rs:154` |

The backend is **ureq v3** (primary) with an **optional wreq v5 (BoringSSL)** stealth
path that is *on by default*. `reqwest` is present but **not** on the fetch path.

---

## 1. The real HTTP client backend

**Primary backend: `ureq` v3** with `socks-proxy` + `json` features.
- `Cargo.toml:21` — `ureq = { version = "3", features = ["socks-proxy", "json"] }`
- Used by: `stdlib/http.rs` (`build_agent`, `http_get`, `http_post`, `http_request`),
  the `fetch()` builtin in `interp.rs:3380`, and `stdlib/net.rs` TorPool/ProxyChain.

**Stealth backend: `wreq` v5** (BoringSSL-based TLS fingerprint emulation), optional
but **enabled by default**:
- `Cargo.toml:23` — `wreq = { version = "5", features = ["json", "cookies", "socks"], optional = true }`
- `Cargo.toml:208` — `stealth-http = ["dep:wreq", "dep:wreq-util"]`
- `Cargo.toml:190` — `default = ["stealth-http"]`
- `src/stdlib/mod.rs:15-16` — `#[cfg(feature = "stealth-http")] pub mod stealth_http;`
- The `http_get`/`http_post` functions branch to wreq *first* when the feature is on
  (`http.rs:415-435`, `474-499`) and `return` early, so the ureq path below is dead code
  in a default build.

**`reqwest` 0.12** is a declared dependency (`Cargo.toml:22`, rustls-tls + blocking) but is
used only in browser-adjacent modules (`browser/llm_extract.rs`, `free_proxies.rs`,
`dpi_bypass.rs`, `stdlib/sync.rs`, `signing.rs`, `cli/daemon.rs`) — **not** in the core
fetch path.

### SOCKS5 proxy support

- **ureq**: yes — the `socks-proxy` feature is enabled (`Cargo.toml:21`). Exercised in
  `http.rs:61-76` (`detect_proxy` → `ureq::Proxy::new("socks5://…")`) and
  `net.rs:980-984` / `net.rs:1193-1197` (TorPool / ProxyChain).
- **wreq**: the crate ships a `socks` feature (`Cargo.toml:23`), **but the stealth client
  never configures a proxy** — `stealth_http::client()` only sets `emulation` + `timeout`
  (`stealth_http.rs:35-41`). So the stealth path cannot currently route through SOCKS5.

### TLS fingerprinting

- **REAL** fingerprinting exists only via `wreq` emulation in `stealth_http.rs:15-41`
  (Chrome 131/135/136/137, Firefox 128/136/139, Safari 18, Edge 131/134 → BoringSSL
  ClientHello).
- `stdlib/tls_profile.rs` is **metadata only** — it defines JA4 strings, cipher lists, and
  `to_curl_args()`/`to_headers()` helpers (`tls_profile.rs:32-44`, `160-203`) but **never
  applies** them to any socket. It's data to *describe* a profile, not to enforce it.
- `stdlib/net.rs` `FingerprintProfile` is likewise **informational** — thread-local
  JA3/JA4 hashes and `list_fingerprints()` (`net.rs:53-129`, `905-910`) that are never
  wired into a TLS connection.
- The browser path gets *real* TLS for free because it launches actual Chrome
  (`process.rs:154`, `--headless=new` at `process.rs:165`).

**Conclusion (Q1):** ureq + wreq (BoringSSL), not reqwest. SOCKS5 works on the ureq path
only; TLS fingerprinting works on the wreq path only; the two are never combined in one
client.

---

## 2. Does `fetch()` work end-to-end vs. the browser path?

**Yes — `fetch()` is a real, working HTTP GET, entirely separate from the browser.**

`interp.rs:3341-3431` implements the `fetch` builtin:
- tracks an agent-budget network request (`:3343-3345`),
- idempotency cache lookup (`:3352-3370`),
- builds a **raw ad-hoc ureq agent** with an emotional-urgency-modulated timeout
  (`:3373-3383`),
- performs `agent.get(&url).call()` (`:3385`),
- returns a `Response` struct wrapped in `Provenance` (`:3406-3420`).

But this builtin is a **divergent, minimal path** that does *not*:
- honor `TALLOW_PROXY`/`TALLOW_TOR` (no `detect_proxy()`),
- use stealth/TLS fingerprinting (no wreq),
- use the shared pooled agent (`SHARED_AGENT`) or the `RateGovernor`.

By contrast `tallow.http.get/post/put/delete` are **fully implemented in the Rust
runtime** (`http.rs:406-590`), *despite* `stdlib/http.tl:2` literally reading
"this is a stub". The `.tl` file is only the type-level declaration (Response/Client/Server
shapes, `http.tl:4-46`); the actual dispatch is real Rust. Dispatch routing:
- `stdlib/mod.rs:72` maps module `"http"` → `http::dispatch`.
- `interp.rs:3149-3158` (`call_function`) resolves `module.function` names and calls
  `crate::stdlib::dispatch`.

The **browser path** is a fourth, orthogonal mechanism: `BrowserProcess::launch` spawns
real Chrome/Chromium and connects over CDP (`runtime/browser.rs:39-51`,
`process.rs:154-249`). It's the only path that executes JS and renders DOM.

**Conclusion (Q2):** `fetch()` works end-to-end today for plain HTTP — but as a barebones
ureq GET with **no proxy and no stealth**, disconnected from the richer `http.*` client and
from the browser.

---

## 3. What's needed for HTTP-first execution

There is currently **no decision point** that tries HTTP before launching a browser. A
`fetch()` fast-path that bypasses browser launch for static pages requires:

1. **Unify the client.** Route `fetch()`, `http.get`, and the eventual fast-path through a
   single client that combines **wreq stealth TLS *and* SOCKS5 proxy**. Today those two
   capabilities are split (`stealth_http.rs:35` has no proxy; `http.rs:92` ureq path has
   proxy but no fingerprint).

2. **Wire proxy + stealth into the `fetch()` builtin.** `interp.rs:3380-3383` builds a raw
   ureq agent with neither. This is the single biggest gap: the most-used entry point
   ignores both env-var proxy routing and the default-on stealth feature.

3. **Add a static-page detector + browser fallback.** A `navigate(url)`-style fast-path
   would: (a) try stealth HTTP GET; (b) parse the body into a DOM so `.query()`/`.text()`
   selectors work without a browser; (c) on SPA/JS-required markers, anti-bot challenge,
   or empty client-rendered shell, fall back to `BrowserProcess::launch`.

4. **Make the stealth path proxy-aware.** `stealth_http::client()` must accept a proxy
   (`stealth_http.rs:35-41`) so `TALLOW_PROXY`/`TALLOW_TOR` survive the wreq branch that
   `http_get`/`http_post` hit first (`http.rs:415`, `474`).

5. **Optionally enable HTTP/2 fingerprinting** (`http2-fingerprint` feature,
   `Cargo.toml:209-213`, currently **OFF**) for browser-accurate SETTINGS frames and
   pseudo-header ordering on the raw-HTTP fast-path.

6. **Reuse `SHARED_AGENT` + `RateGovernor`** in the fast-path for connection pooling and
   per-provider pacing (`http.rs:99`, `140-181`, `207-254`) instead of the current
   throwaway agent in `fetch()`.

---

## 4. TALLOW_PROXY / TALLOW_TOR env-var handling

- **`http.rs:60-76` `detect_proxy()`** — the canonical reader:
  - `TALLOW_PROXY` → `ureq::Proxy::new(url)` (`:63-66`),
  - else `TALLOW_TOR=1` → `socks5://127.0.0.1:9050` (`:69-73`).
  - Applied only in `build_agent` (`http.rs:92-94`), i.e. **the non-stealth ureq path only**.
- **Gap — stealth path ignores it:** when `stealth-http` is on (the default),
  `http_get`/`http_post` return from the wreq branch *before* `build_agent` runs
  (`http.rs:415-435`, `474-499`), and `stealth_http::client()` sets no proxy.
  `fetch()` (`interp.rs:3380`) likewise never reads these vars.
- **`net.rs` hardcodes** `socks5://127.0.0.1:9050` for TorPool (`net.rs:946`, `980`) and
  builds proxy URLs from hop specs for ProxyChain (`net.rs:1186-1197`) — independent of the
  env vars.
- **Browser path honors proxy** via `--proxy-server=` + `--proxy-bypass-list` in
  `process.rs:229-233`, fed from `BrowserConfig.proxy` (`process.rs:47`).
- **Propagation to subprocesses:** `main.rs:5991-5994`, `interp.rs:10219-10222`, and
  `browser/scheduler.rs:838-841` all `cmd.env("TALLOW_TOR"/"TALLOW_PROXY", …)`.
- **`deals.rs:950-951`** independently reads `TALLOW_PROXY`.
- **Related var:** `TALLOW_TLS_PROFILE` selects the wreq emulation (default `chrome_136`)
  in `http.rs:54-57`.

**Conclusion (Q4):** `TALLOW_PROXY`/`TALLOW_TOR` are honored on the plain-ureq and browser
paths, but **silently ignored by the default stealth-http path and the `fetch()` builtin** —
the two places an HTTP-first fast-path would most need them.

---

## Appendix — file:line reference index

| Claim | Location |
|---|---|
| ureq v3 + socks-proxy | `Cargo.toml:21` |
| wreq v5 optional + socks | `Cargo.toml:23` |
| stealth-http feature on by default | `Cargo.toml:190`, `:208` |
| reqwest declared, not on fetch path | `Cargo.toml:22` |
| stealth_http mod feature-gated | `src/stdlib/mod.rs:15-16` |
| wreq client (no proxy) | `src/stdlib/stealth_http.rs:35-41` |
| wreq emulation map | `src/stdlib/stealth_http.rs:15-30` |
| tls_profile metadata only | `src/stdlib/tls_profile.rs:32-44,160-203` |
| net FingerprintProfile informational | `src/stdlib/net.rs:53-129` |
| `fetch()` builtin (raw ureq) | `src/interp.rs:3341-3431` |
| `http.get` stealth branch returns early | `src/stdlib/http.rs:415-435` |
| `http.post` stealth branch | `src/stdlib/http.rs:474-499` |
| `detect_proxy` TALLOW_PROXY/TALLOW_TOR | `src/stdlib/http.rs:60-76` |
| `build_agent` applies proxy | `src/stdlib/http.rs:92-94` |
| `SHARED_AGENT` pool | `src/stdlib/http.rs:99` |
| `RateGovernor` + `governed_get` | `src/stdlib/http.rs:140-181,207-254` |
| http.tl "this is a stub" marker | `stdlib/http.tl:2` |
| stdlib router http → dispatch | `src/stdlib/mod.rs:72` |
| module.function dispatch in interpreter | `src/interp.rs:3149-3158` |
| TorPool.fetch socks5 hardcoded | `src/stdlib/net.rs:946,965-1004` |
| ProxyChain.fetch socks5 | `src/stdlib/net.rs:1165-1217` |
| Browser launch real Chrome via CDP | `src/runtime/browser.rs:39-51` |
| Chrome `--headless=new` | `src/browser/process.rs:165` |
| `--proxy-server` flag | `src/browser/process.rs:229-233` |
| `BrowserConfig.proxy` | `src/browser/process.rs:47` |
| subprocess env propagation | `main.rs:5991-5994`, `interp.rs:10219-10222`, `browser/scheduler.rs:838-841` |
| `TALLOW_TLS_PROFILE` | `src/stdlib/http.rs:54-57` |
| http2-fingerprint feature (OFF) | `Cargo.toml:209-213` |
