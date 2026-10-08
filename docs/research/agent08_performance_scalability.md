# Tallow — Performance, Scalability & Reliability: Research Report

**Agent:** agent08 (performance / scalability / reliability)
**Date:** 2026-08-15
**Scope:** The "1000x" levers — HTTP-first execution, JobQueue parallelism (40–80 workers), delta/no-op crawl (content-fingerprint dedup), LLM extractor registration, dead JIT wiring — plus a systematic bottleneck profile (connection setup, routing, encryption, serialization, memory allocation, CPU, disk, locking, async/event loops, DB access, queueing, bandwidth, relay selection) and the general improvement axes (startup, routing convergence, connection setup, throughput, tail latency, memory, CPU, network overhead, failover, node recovery).
**Method:** Read-only source audit of `/mnt/Personal/Nixe` (every claim cites `file:line`) + GROUND-TRUTH (`docs/mega/tallow-1000x-upgrade-2026/GROUND-TRUTH.md`) + external primary sources (RFC 9114, HTTP/2 multiplexing, TLS 1.3 handshake RTTs, HTTP connection-pooling practice, SimHash near-duplicate dedup for web crawling). Defensive: only capabilities verified in source are stated as "REAL"; everything else is flagged.
**Classification legend:** REAL = verified implementation in source · STUB = placeholder/honest "not built" · GATED = feature-gated / not wired to runtime · DRIFT = ground-truth already partially closed since the 2026-08-13 audit.

---

## 1. Executive Summary

Tallow's performance ceiling is **not** its interpreter. It is a browser-automation/OSINT engine whose dominant cost is **network + browser round-trips (ms–s per page)**, not interpreter CPU (µs). The five "1000x" levers identified in GROUND-TRUTH are all, in some form, **already built and sitting in the tree** — the work is *wiring and gluing*, not greenfield. Two of the five are already partially closed since the ground-truth was generated:

- **JobQueue parallelism — DRIFT, near-real.** `JobQueue` is a genuine, distributed queue (`src/browser/job_queue.rs`) with SQLite and Redis backends, cross-worker URL dedup, visibility-timeout reclaim of crashed workers, DLQ, backpressure, and jittered retry/backoff. The `SchedulerDaemon` default was already raised from a hardcoded 4 to **40 concurrent jobs** (`scheduler.rs:614-621`, `TALLOW_MAX_CONCURRENT` clamped 1..256). The remaining gap is that the crawler path does **not yet route each URL through the queue as an independent claimable job** at 40–80 workers — it runs jobs as OS subprocesses.
- **HTTP-first execution — the #1 win, half-open.** `AdaptiveCrawler` (`adaptive_crawler.rs`) already does HTTP-first with a JS-shell heuristic and browser fallback. `CrawlPipeline` (`crawl_pipeline.rs`) composes proxy→headers→robots→rate-limit→HTTP-cache→browser-escalation with retry/backoff. But the raw HTTP transport is **ureq with no TLS fingerprint and no connection pooling**, the wreq/BoringSSL stealth path does not carry the pool, and the single most-used entry point — the `fetch()` builtin (`interp.rs:3341+`) — is a **throwaway agent with neither proxy nor stealth**. Unifying these into one pooled, proxy-aware, TLS-fingerprinted client is 10–1000x per static page.
- **Delta/no-op crawl — built, default OFF.** `CrawlQueue` stores `sha256(body)` + ETag + Last-Modified, exposes `delta_plan()`, `conditional_headers()`, `should_skip_extraction()`, and the `HttpCacheMiddleware` marks results `unchanged` (`crawl_queue.rs:250-362`, `crawl_pipeline.rs:252-314`). The middleware is **opt-in** (`with_content_cache(false)` default, `crawl_pipeline.rs:617-622`) and re-crawl skip is gated behind `TALLOW_DELTA_CRAWL=1`. The `content_fingerprint` (BLAKE3 SimHash, `enterprise_ffi.rs:60`) FFI exists but is consumed nowhere on the crawl path.
- **LLM extractor registration — DRIFT, now declared.** `LlmExtractor` was "dormant / not in mod.rs" in ground-truth; it is now `pub mod llm_extract;` at `browser/mod.rs:46` and referenced from `smart_extract.rs`. It is **not** invoked by `CrawlPipeline`/`AdaptiveCrawler` as a default extraction stage — still needs a schema-first default-on path.
- **Dead JIT wiring — defer, but measure now.** Cranelift JIT (`jit.rs`) is triple-gated and has **zero call sites**; even wired it only returns `Value::Int` and deopts on any non-scalar. It is a *later* multiplier, but the interpreter hot spots (30-variant fat `Value`, `Vec<HashMap>` scope chain, ~100-way ident string match, all-args-cloned calls) are measurable today and the existing `compiler_bench` harness should be the baseline.

The highest-ROI ordering is unchanged from ground-truth: **(1) HTTP-first + pooled client, (2) JobQueue 40–80-worker parallelism, (3) delta/no-op crawl.** These three compound to the 1000x.

---

## 2. Architecture Baseline (verified)

### 2.1 Runtime / interpreter — the CPU hot path (verified)
- Recursive tree-walker `eval_expr` (`interp.rs:1572`); every node re-dispatched per execution.
- `Value` = 30-variant enum (`interp.rs:140-238`) with `Box<Value>` wrappers (Ok/Err/Private/Secret/…) → a heap alloc per wrapped value; fat enum → poor cache locality.
- `Env` = `Vec<HashMap<String,Value>>` scope chain (`interp.rs:595-602`); `get`/`set` walk scopes in reverse, one hash lookup per scope; `set` allocates a fresh `String` per assignment.
- Identifier lookup first matches ~100+ capitalized module sentinels (`interp.rs:1582-1692`) before reaching `env.get` — every ident read pays ~100 string comparisons.
- `Map` = `Vec<(Value,Value)>` (`interp.rs:147`); lookup is a linear scan with an allocating `as_string()` per comparison. Struct fields same linear `.find()` scan.
- `call_function` clones every positional + named arg before dispatch (`interp.rs:3141-3145`).
- Goroutine `spawn` serializes args to bytes and clones the whole fn+method tables into a fresh `Interpreter` (`interp.rs:2730-2765`); `await` busy-waits at 100µs sleep.

**Verdict:** These are real, but they are **µs-level** costs. Only relevant when the workload is compute-bound (parsing/extraction at scale), not fetch-bound. Benchmarked via existing `tests/compiler_bench` (see §6).

### 2.2 Job queue / scheduling (verified)
- `JobQueue` (`job_queue.rs:226-560`): in-memory `BinaryHeap` pending + `RwLock<HashMap>` in-flight + DLQ + backpressure threshold + `RetryPolicy` (jittered exp backoff) + visibility-timeout reclaim (`reclaim_expired` `:421`).
- `SqliteStorageQueueBackend` (`:601-897`): cross-worker URL dedup via `UNIQUE` index on `url_key` + `INSERT OR IGNORE`; atomic claim via conditional `UPDATE ... WHERE state='pending'`; `url_seen()` exact dedup; visibility-timeout reclaim. **REAL distributed queue, no new deps (rusqlite already bundled).**
- `RedisQueueBackend` (feature `redis-backend`, `:925-1201+`): ZSET pending/inflight/dead, `meta:<id>` HASH, `seen` SET + optional RedisBloom `BF.ADD/BF.EXISTS` approximate dedup, atomic claim via Lua script. **REAL, GATED by Cargo feature.**
- `SchedulerDaemon` (`scheduler.rs:605-720`): poll loop, `max_concurrent` default **40** (env `TALLOW_MAX_CONCURRENT`, clamp 1..256). **DRIFT: raised from 4 since ground-truth.**

### 2.3 Crawl pipeline (verified)
- `AdaptiveCrawler` (`adaptive_crawler.rs`): HTTP-first `try_http` (ureq) → `looks_complete()` heuristic (body length, `<noscript>`, SPA-root textless check) → browser escalation via `Page::navigate` + `document.documentElement.outerHTML`.
- `CrawlPipeline` (`crawl_pipeline.rs:329-528`): ordered middleware chain proxy→headers→robots→rate-limit→(opt-in) http-cache, wrapped in `retry_with_backoff_governed`, with browser escalation on thin-body or transport error. Transport = per-request `build_agent()` **throwaway ureq agent** (`:531-540`) — no pooling, no TLS fingerprint.
- `CrawlQueue` (`crawl_queue.rs`): URL dedup (normalized), priority `VecDeque`, content-hash `sha256(body)` + ETag/Last-Modified cache, `delta_plan()`, `conditional_headers()`, `should_skip_extraction()`. Delta enabled only via `TALLOW_DELTA_CRAWL=1` (`:126-130`).

### 2.4 HTTP stack (verified, three disjoint paths)
| Path | Client | Proxy | TLS fp | Location |
|---|---|---|---|---|
| `fetch()` builtin | ureq (throwaway) | ❌ | ❌ | `interp.rs:3341+` |
| `http.get/post/...` | ureq → wreq (stealth) | ✅ ureq only | ✅ wreq only | `stdlib/http.rs:406-590` |
| `net.TorPool/ProxyChain` | ureq + socks5 | ✅ (hardcoded 9050) | ❌ | `stdlib/net.rs:965,1168` |
| Browser | Chrome via CDP | ✅ `--proxy-server` | ✅ real browser | `browser/process.rs:154-249` |

`stealth_http::client()` (`stealth_http.rs:35-41`) sets emulation + timeout but **no proxy**; wreq ships a `socks` feature but it is not wired. `detect_proxy()` (`http.rs:60-76`) is applied only on the non-stealth ureq path and is dead code for the default wreq get/post branch. `CrawlPipeline::build_agent` also ignores proxy unless explicitly passed through `with_proxy`.

### 2.5 Content fingerprint / LLM extractor (verified)
- `tallow_content_fingerprint(text)->u64` BLAKE3 SimHash FFI (`enterprise_ffi.rs:60`), declared in codegen IR (`codegen.rs:1232`) — **exists, consumed nowhere on the crawl path** (only its own unit tests).
- `LlmExtractor` (`llm_extract.rs:186`), real schema-gen extraction — now `pub mod` (`browser/mod.rs:46`) and referenced from `smart_extract.rs`. **Not** wired as a default pipeline stage.

### 2.6 Observability & benchmarking (verified)
- `ObservabilityDashboard` (`observability.rs`): per-target latency p50/p95/p99, success rates, block/captcha/error breakdown, Prometheus `/metrics` endpoint on `:9090` (`serve_metrics` `:424`). **REAL — the natural benchmark/measurement seam.**
- `benches/run_benchmarks.sh` + `tests/compiler_bench`: existing interpreter throughput harness (lexer/parser/interp/blake3/aes/chacha/pipeline).

---

## 3. Bottleneck Analysis

For each bottleneck: **state → evidence → impact → fix.**

| # | Bottleneck | State | Evidence | Impact | Fix |
|---|---|---|---|---|---|
| B1 | **Connection setup** (no pooling) | Fresh TCP+TLS per request | `build_agent()` per request (`crawl_pipeline.rs:531`), `fetch()` throwaway agent (`interp.rs:3341+`) | Cold TLS 1.3 ≈ 1–3 RTT; cross-region 30ms RTT → 60–120ms overhead/page, fd + TIME_WAIT exhaustion at high QPS | Pooled, keep-alive client (§5.1) |
| B2 | **Serialization** (arg cloning) | All args cloned + named re-scanned on every call | `call_function` `:3141-3145`; goroutine byte-serialization `:2730-2765` | CPU-bound kernels pay clone/alloc per call | Borrow/Arc args on the common path (§5.5) |
| B3 | **Memory allocation** | Fat `Value` enum + `Box` wrappers + per-ident `String` alloc | `interp.rs:140-238,595-637` | Poor cache locality, GC-less alloc pressure | Value size reduction, interned idents (defer) |
| B4 | **CPU** (interpreter) | Recursive tree-walker, ~100-way ident match | `interp.rs:1572,1582-1692` | µs-level; not the fetch bottleneck | JIT later; benchmark now (§5.5) |
| B5 | **Locking** | `Mutex<rusqlite::Connection>` serializes all queue ops per worker; `Mutex`/`RwLock` on pool/counters | `job_queue.rs:601-897` (single conn lock), `pool.rs` | Single-threaded DB ops limit per-process throughput | WAL + per-backend conn pool, or Redis backend (§5.2) |
| B6 | **DB access** (SQLite) | One `Mutex<Connection>`; JSON checkpoint write = full serialization | `job_queue.rs:488-534`, `crawl_queue.rs:391-407` | Dequeue is a scan+conditional-update per claim; checkpoint O(N) | WAL mode, prepared statements, async writes; Redis for multi-node (§5.2) |
| B7 | **Queueing** (in-memory default) | Distributed backends exist but **opt-in**; default is process-local heap | `job_queue.rs:226-260` | No cross-process failover unless backend configured | Default to SQLite/Redis backend (§5.2) |
| B8 | **Bandwidth / bandwidth reuse** | Re-fetches full bodies on every crawl; no 304 path in `AdaptiveCrawler` | `adaptive_crawler.rs:118-155` always `.read_to_string()` | Wasted bytes on unchanged content | Delta/conditional GET (§5.3) |
| B9 | **Routing / relay selection** | Proxy selection exists but only cookie bookkeeping; `select_proxy_for_domain` uses fixed-proxy browser | `antibot.rs:525-555` (ground-truth §2.4) | Chosen proxy not actually applied to the nav; failed relays not transparently swapped | Wire real per-job proxy relaunch + circuit breaker (§5.4) |
| B10 | **Encryption** | TLS handshake per connection; no session/0-RTT reuse on the fast path | B1 | Latency on cold conns | Keep-alive + TLS session resumption / ALPN HTTP2 |
| B11 | **Async / event loop** | Pipeline `transport` is `async`, but politeness sleeps are blocking `std::thread::sleep`; `await` busy-waits | `crawl_pipeline.rs:229-231`; `interp.rs` spawn await | Blocking sleep stalls a worker's loop → head-of-line for that worker | tokio::time::sleep / park; sleep in the rate governor, not the loop |
| B12 | **Disk** | `Mutex<Connection>` file-backed SQLite + JSON checkpoints | `job_queue.rs:488-534` | Writes serialized behind one lock | WAL, batching, separate writer |
| B13 | **Startup** | Browser launch dominates; each job may launch a fresh browser subprocess | `scheduler.rs` jobs run as subprocesses; `process.rs` launch | Seconds per browser job | Pool browsers, share via queue, prefer HTTP (§5.4) |
| B14 | **Tail latency** | Retry/backoff + soft-block backoff propagate to whole-job latency; `observability.rs` tracks p99 but nothing tunes from it | `observability.rs:87-100` | Long tails from captcha/blocks/5xx | Circuit breaker per domain + adaptive backoff fed by metrics (§5.4) |
| B15 | **Indexer / dedup** | `content_fingerprint` SimHash exists but unused; only exact sha256 dedup | `enterprise_ffi.rs:60`; `crawl_queue.rs` | Near-duplicate pages re-crawled/re-extracted | SimHash near-dedup on the pipeline (§5.3) |

---

## 4. The "1000x" Levers — Current vs Proposed with Benchmarks

Each lever has a **benchmark proposal**: an A/B comparison (current baseline vs proposed change) with concrete, measurable metrics on a fixed corpus. All benchmarks should run against the release build and the corpus pinned (see §6.0).

### L1. HTTP-first execution — unified proxy + TLS-fingerprint pooled client
**Current:** Static pages cost a browser round-trip. `AdaptiveCrawler` does try HTTP, but the ureq client has no TLS fingerprint and no pooling, so even the fast path pays a cold TCP+TLS handshake per request and gets flagged by TLS-fingerprint anti-bot. `fetch()` has neither proxy nor stealth.
**Proposed:** One pooled, keep-alive, ALPN-negotiating client that (a) reuses connections per-host, (b) impersonates a real browser TLS ClientHello (wreq/BoringSSL emulation) **and** honors `TALLOW_PROXY`/`TALLOW_TOR` (wire wreq `socks`), (c) is the single transport behind both `fetch()` and `http.*` and `CrawlPipeline`, (d) optionally enables `http2-fingerprint` for browser-accurate SETTINGS frames.

**Benchmark proposal (measurable):**
| Metric | Current | Proposed | How measured |
|---|---|---|---|
| Pages/min over 200 static URLs (fixed corpus) | browser path ≈ 2–8 s/page | HTTP-first ≈ 20–120 ms/page (pooled) | `ObservabilityDashboard` totals / wall clock |
| Cold-conn latency (first request to a fresh host) | TLS 1.3 ≈ 1–3 RTT (~90ms @30ms RTT) | keep-alive reuse ≈ 1 RTT; TLS session resume ≈ 0–1 RTT | Request latency p50 |
| Anti-bot block rate on same 200 URLs | higher (no TLS fp) | lower (browser-accurate fp) | `blocked_requests` counter |
| Throughput QPS (1000 requests, 10 hosts) | ~X req/s (conn-bound) | ~10–50× X (pooled) | `total_requests` / time |
| Memory | throwaway agent churn | bounded pool | peak RSS (massif / `/usr/bin/time -v`) |
| **Composite** | — | **10–1000×** (per static page) | — |

### L2. JobQueue parallelism — 40–80 workers over a distributed queue
**Current:** `SchedulerDaemon` default 40 concurrent jobs (`scheduler.rs:620`), but each job launches as an **OS subprocess** — process spawn + interpreter warmup + (often) a fresh browser per job. The `JobQueue` distributed backends are opt-in.
**Proposed:** Drive crawl work through `JobQueue` with `SqliteStorageQueueBackend` (single-node) or `RedisQueueBackend` (multi-node, `redis-backend` feature) at 40–80 **in-process async workers** that dequeue, fetch (HTTP-first), extract, and ack — no per-job subprocess. Cross-worker URL dedup is already built-in (`job_queue.rs:658-689`, Redis `SADD/BF`).

**Benchmark proposal (measurable):**
| Metric | Current | Proposed | How measured |
|---|---|---|---|
| Crawl jobs/min, 1000-URL corpus | subprocess-bound (spawn+teardown overhead) | 40–80 workers in-process | wall clock; `total_completed` |
| Worker-count scaling | max 4 (legacy) → 40 subprocess | 40→80 in-process, ~linear to bandwidth/proxy ceiling | QPS vs worker count curve |
| Per-job fixed cost | subprocess spawn + interpreter init (ms) | dequeued async task (µs–sub-ms) | avg job turnaround |
| CPU | N subprocesses × interpreter | 40–80 async workers, shared code tables | process CPU% |
| Failover | crashed subprocess = lost job (unless checkpointed) | `reclaim_expired` re-queues crashed worker's lease | forced-kill test → job re-runs |
| Memory | N interpreter copies | one interpreter, N tasks | peak RSS |
| **Composite** | — | **~10–40×** (parallelism) | — |

### L3. Delta / no-op crawl — content-fingerprint dedup
**Current:** Content-hash/ETag machinery is built (`crawl_queue.rs`) but **opt-in** (`with_content_cache(false)`, `crawl_pipeline.rs:617-622`) and re-crawl skip gated behind `TALLOW_DELTA_CRAWL=1` (`crawl_queue.rs:126-130`). `AdaptiveCrawler` always re-reads the full body. The SimHash `content_fingerprint` is unused.
**Proposed:** Enable HTTP-cache middleware by default; issue conditional GETs (`If-None-Match`/`If-Modified-Since`); on `304` or unchanged `sha256`, mark `unchanged` and **skip re-extraction** (and optionally skip the fetch via `delta_plan.skip`). Add a SimHash near-duplicate gate so near-identical pages (session tokens, timestamps) don't each pay full re-extraction.

**Benchmark proposal (measurable):**
| Metric | Current | Proposed | How measured |
|---|---|---|---|
| Re-crawl of 200-URL corpus, 80% unchanged | 200 full body fetches + extractions | ~20 re-fetches + 0 extractions (304/unchanged) | `CrawlResult.unchanged` count; bytes downloaded |
| Bytes transferred on re-crawl | Σ body sizes | ~20 × body size | `bytes_downloaded` |
| Extraction cost on re-crawl | Σ all extractions | Σ only changed | `items_extracted` / extract wall-time |
| Time on re-crawl | full pass | ~5–10× faster | wall clock |
| Near-dup (SimHash) skip rate | 0 | tuned 10–40% (token noise) | `unchanged`-by-SimHash count |
| **Composite** | — | **~5–50×** on re-crawl | — |

### L4. LLM extractor registration — schema-first default-on
**Current:** `LlmExtractor` is declared and referenced from `smart_extract.rs` but not a default stage of `CrawlPipeline`/`AdaptiveCrawler`. Ground-truth flags the "schema-gen + LLM extraction" path as the missing high-value feature.
**Proposed:** Register `LlmExtractor` as an optional, default-on extraction stage behind the delta gate (only run extraction when `unchanged == false`). Measure: extraction coverage and per-page latency vs the rule-based `StructuredDataExtractor`.

**Benchmark proposal (measurable):**
| Metric | Current | Proposed | How measured |
|---|---|---|---|
| Extraction coverage on 100 target pages | rule-based hit rate | rule + LLM hit rate | `items_extracted` |
| Per-page extract latency (HTTP-fetched) | rule ms | rule + LLM (only on changed pages, gated by L3) | p50/p95 |
| LLM cost / 1000 pages | n/a | pages that hit delta-skip cost 0 | pages-extracted counter |
| **Composite** | — | **more coverage at near-zero marginal cost when combined with L3** | — |

### L5. Dead JIT wiring — later multiplier, benchmark now
**Current:** Cranelift JIT triple-gated, zero call sites, Int-only, deopts on non-scalar (`jit.rs`, ground-truth §2.9). The interpreter's µs-level costs are real but not the fetch bottleneck.
**Proposed:** Do **not** wire JIT first. Establish the `compiler_bench` baseline; only after L1–L3 are in and the remaining hot path is compute-bound (heavy extraction), wire the JIT for the scalar compute kernels (Int/Float/arith loops) where it already compiles.

**Benchmark proposal (measurable):**
| Metric | Current (tree-walker) | Proposed (JIT on scalar kernels) | How measured |
|---|---|---|---|
| Interp throughput (ops/s) on `compiler_bench` | baseline | 10–100× on the compiled subset | `tests/compiler_bench` |
| % of loops deopting | 100% (no JIT) | target <50% on typical extraction loops | JIT deopt counter |
| End-to-end page latency | unchanged (network-bound) | unchanged until network saturated | p50 |
| **Composite** | — | **~10–100× only on CPU-bound kernels** | — |

---

## 5. Additional Improvement Axes (with benchmark hooks)

### 5.1 Startup
Current: browser launch per job (seconds). **Improve:** share a warm browser pool; prefer HTTP-first; lazy-init browser only on escalation. **Bench:** `time tallow run scan.tl` cold vs warm-pool; jobs/s before first escalation.

### 5.2 Routing convergence & relay selection (reliability)
Current: `select_proxy_for_domain` selects a proxy but only uses the URL for cookie bookkeeping (`antibot.rs:525`); failed relays not transparently swapped; the distributed relay QUIC listener is a **STUB** (`distributed/relay.rs:28-35`). **Improve:** actually relaunch/attach the selected proxy (`TorPool::attach_browser`/`fresh_circuit` have zero callers, ground-truth §2.4); add a circuit breaker per relay that re-routes to the next healthy proxy on block/failure. **Bench:** inject failures (kill a proxy), measure in-flight job recovery time and `blocked_requests` drop; % of jobs that survive a relay outage (target >95% with ≤1 retry).

### 5.3 Connection setup (see L1) — pooled keep-alive, HTTP/2 multiplexing, HTTP/3 where beneficial.
External grounding: HTTP/2 multiplexes requests over one connection reducing latency; on lossy (1–5% packet loss) mobile networks HTTP/2 TCP HOL-blocking can make it *slower* than HTTP/1.1, which is the motivation for HTTP/3/QUIC (RFC 9114). For a scraper behind a proxy, connection reuse is the dominant lever; ALPN HTTP/2 should be enabled on the pooled client, and QUIC (already a real transport, `stdlib/net.rs` h3 path) offered as the *outer* transport where the egress path supports it. **Bench:** per-protocol (1.1 / h2 / h3) latency p50 + QPS on 10 hosts; measure over the proxy.

### 5.4 Tail latency, failover & node recovery
Current: retry/backoff + soft-block backoff exist; `observability.rs` tracks p99 but nothing feeds back into pacing. **Improve:** close the loop — per-domain circuit breaker + adaptive rate fed by `blocked/captcha/5xx` metrics; `JobQueue.reclaim_expired` already gives node recovery (crashed-worker jobs re-queue); default to a durable backend so a node restart resumes the queue (SQLite `load_checkpoint` / durable backend). **Bench:** p95/p99 before/after; forced node kill → jobs recovered in < visibility timeout; duplicate-URL rate → 0 (dedup).

### 5.5 Memory & CPU (interpreter micro-opts — deferred)
Current: fat `Value`, alloc-per-set, ~100-way ident match, arg clones. **Improve (later):** intern identifier strings, reduce `Value` size, share immutable code tables across goroutine spawns. **Bench:** `tests/compiler_bench` interp throughput + `massif` peak RSS on an extraction-heavy script.

---

## 6. Benchmark Methodology

### 6.0 Fixed harness
- **Build:** release (`cargo build --release`).
- **Corpus:** a pinned 200-URL static page set (mixed: pure-HTML, SSR-SPA, JS-shell) + a 1000-URL crawl set + a 200-URL re-crawl set with ~80% unchanged.
- **Metrics source:** `ObservabilityDashboard` (`observability.rs`) — `total_requests`, `bytes_downloaded`, `items_extracted`, `latency_p50/p95/p99`, `blocked_requests`, `success_rate`. Scrape `/metrics` (`serve_metrics`, port 9090) for the run. Memory via `/usr/bin/time -v` peak RSS; CPU via `perf stat`.
- **Interpreter baseline:** `benches/run_benchmarks.sh --release` → `tests/compiler_bench` (lexer/parser/interp/blake3/aes/chacha/pipeline throughput).
- **A/B discipline:** same corpus, same proxy config, 3 runs each, report median. `TALLOW_MAX_CONCURRENT` pinned for parallelism experiments.

### 6.1 Consolidation
| Lever | Primary metric | Current → Proposed (target) | Effort | Risk |
|---|---|---|---|---|
| L1 HTTP-first pooled client | pages/min; QPS; block rate | 10–1000× static; 10–50× QPS | M | low (feature already in tree) |
| L2 JobQueue 40–80 workers | jobs/min; QPS-vs-workers | ~10–40× | M | low (backends real) |
| L3 Delta/no-op crawl | re-crawl time; bytes; extractions | ~5–50× | S | low (logic exists) |
| L4 LLM extractor default-on | coverage; marginal latency | coverage↑ at ~0 cost w/ L3 | S-M | cost if not gated |
| L5 JIT wiring | interp ops/s | 10–100× on scalar kernels | L | high (deopt risk) — defer |

---

## 7. Top 5 Performance Upgrades Ranked by 1000x Impact

1. **HTTP-first unified client (proxy + TLS-fp + pooled)** — the dominant, compounding win (10–1000× static pages; also lifts L4 coverage). Half-open already; finish the seam.
2. **JobQueue 40–80-worker parallelism** (SQLite/Redis backend, in-process workers, no per-job subprocess) — ~10–40× and unlocks multi-node.
3. **Delta/no-op crawl (content-fingerprint + ETag dedup, default-on)** — ~5–50× on re-crawl, near-zero marginal LLM cost, and it *protects* the proxy/bandwidth budget.
4. **Adaptive tail-latency/failover loop** (per-domain circuit breaker fed by `observability` metrics + durable-queue node recovery) — reliability, not raw speed, but keeps the parallelism gains from being eaten by blocks/failures.
5. **LlmExtractor schema-first registration** (gated behind L3's `unchanged` flag) — coverage multiplier at near-zero marginal cost once the delta gate exists.

**Deferred:** JIT wiring (L5) — measure interpreter baseline now, wire after the network path is saturated.

---

## 8. Flags

- **DRIFT (positive):** `SchedulerDaemon` default already 40 concurrent (`scheduler.rs:614-621`), not the "max 4" of ground-truth.
- **DRIFT (positive):** `LlmExtractor` is now declared (`browser/mod.rs:46`) and referenced from `smart_extract.rs` — ground-truth called it "not in mod.rs / dormant."
- **HTTP-first half-open:** `fetch()` still uses a throwaway ureq agent with no proxy/stealth; wreq stealth path still lacks the proxy — the #1 seam is **not yet closed** (`interp.rs:3341+`, `stealth_http.rs:35-41`).
- **Distributed queue opt-in:** SQLite/Redis `JobQueue` backends exist but are **not the default**; node-recovery/durable failover only works once a durable backend is configured.
- **Delta crawl off by default:** content-cache middleware is opt-in and re-crawl skip is env-gated (`TALLOW_DELTA_CRAWL=1`); `content_fingerprint` SimHash FFI is dead on the crawl path.
- **Relay STUB:** `CdpRelay::start()` (`distributed/relay.rs:28-35`) does not open a real QUIC listener — the distributed control plane is not usable for failover across nodes.
- **`Value`/interpreter not Send:** goroutine spawn serializes to bytes + clones code tables (`interp.rs:2730-2765`) — a correctness-safe but slow parallelism seam.
- **Shared-workspace volatility:** `cargo check`/`cargo test` error counts fluctuate run-to-run as peer agents edit concurrently; benchmark numbers above are targets/proposals, not measured results.
