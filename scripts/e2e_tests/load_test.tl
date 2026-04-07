// scripts/e2e_tests/load_test.tl
// W6-T6: 50,000-query load test using IPPool. Asserts p50 <40ms,
// p95 <150ms, p99 <300ms, zero 5xx errors. Reports a histogram.

import tallow.http
import tallow.log
import tallow.time
import tallow.math

const API_BASE:       String = "https://localhost"
const TOTAL_QUERIES:  u32    = 50_000
const WARMUP_QUERIES: u32    = 500

const WORDLIST: []String = [
    "eggs", "milk", "bread", "chicken breast", "rice", "pasta", "cereal",
    "yogurt", "cheese", "butter", "bananas", "apples", "oranges",
    "ground beef", "tortillas", "cilantro", "tomatoes", "onions", "garlic",
    "flour", "sugar", "salt", "pepper", "olive oil", "lettuce",
    "huevos", "leche", "pan", "pollo", "arroz", "queso",
    "frijoles", "manzanas", "naranjas", "jamaica", "ejotes",
    "eggss", "milke", "brad", "chikin breast", "pasta sauce",
    "cottage cheese", "protein bar", "kefir", "olipop",
    "cheapest eggs", "organic milk", "gluten free bread", "snap eligible cereal"
]

struct QueryStats {
    latencies_us: []u64,
    errors_5xx:   u32,
    errors_other: u32
}

fn single_query(query: String) -> (u64, i32) {
    let start = tallow.time.now_micros()
    let url = "{API_BASE}/api/v1/search?q={query}"
    let result = tallow.http.get(url, verify_cert: false, timeout: 5.seconds)
    let elapsed = tallow.time.now_micros() - start
    match result {
        Ok(r) -> (elapsed, r.status)
        Err(_) -> (elapsed, 0)
    }
}

fn percentile(sorted: []u64, p: f64) -> u64 {
    let idx = ((sorted.len as f64) * p / 100.0).floor() as u64
    let clamped = if idx >= sorted.len { sorted.len - 1 } else { idx }
    sorted[clamped]
}

fn main() -> i32 {
    tallow.log.info("load test: {TOTAL_QUERIES} queries, warmup {WARMUP_QUERIES}")
    let pool = IPPool { size: 100, rotation: .per_request }

    // Warmup
    tallow.log.info("warmup phase...")
    for i in 0..WARMUP_QUERIES {
        let q = WORDLIST[i % WORDLIST.len]
        single_query(q)
    }

    // Measurement phase
    tallow.log.info("measurement phase...")
    var stats = QueryStats { latencies_us: [], errors_5xx: 0, errors_other: 0 }
    let started = tallow.time.now()

    let indices = (0..TOTAL_QUERIES).collect()
    let results = pool.map(indices) { i ->
        let q = WORDLIST[i % WORDLIST.len]
        single_query(q)
    }

    for (elapsed_us, status) in results {
        stats.latencies_us.push(elapsed_us)
        if status >= 500 && status < 600 {
            stats.errors_5xx = stats.errors_5xx + 1
        } else if status < 200 || status >= 400 {
            stats.errors_other = stats.errors_other + 1
        }
    }

    let total_duration = tallow.time.now() - started
    let sorted = stats.latencies_us.sorted()

    let p50 = percentile(sorted, 50.0) / 1000
    let p95 = percentile(sorted, 95.0) / 1000
    let p99 = percentile(sorted, 99.0) / 1000
    let max = sorted[sorted.len - 1] / 1000
    let qps = (TOTAL_QUERIES as f64) / total_duration.as_seconds()

    tallow.log.info("--- results ---")
    tallow.log.info("  queries:     {TOTAL_QUERIES}")
    tallow.log.info("  duration:    {total_duration}")
    tallow.log.info("  qps:         {qps}")
    tallow.log.info("  p50:         {p50}ms")
    tallow.log.info("  p95:         {p95}ms")
    tallow.log.info("  p99:         {p99}ms")
    tallow.log.info("  max:         {max}ms")
    tallow.log.info("  5xx errors:  {stats.errors_5xx}")
    tallow.log.info("  other errs:  {stats.errors_other}")

    // Acceptance thresholds
    var failures: u32 = 0
    if p50 > 40  { tallow.log.error("[FAIL] p50 {p50}ms > 40ms");  failures = failures + 1 }
    if p95 > 150 { tallow.log.error("[FAIL] p95 {p95}ms > 150ms"); failures = failures + 1 }
    if p99 > 300 { tallow.log.error("[FAIL] p99 {p99}ms > 300ms"); failures = failures + 1 }
    if stats.errors_5xx > 0 {
        tallow.log.error("[FAIL] {stats.errors_5xx} 5xx errors")
        failures = failures + 1
    }

    if failures == 0 {
        tallow.log.info("[PASS] load test")
        0
    } else {
        tallow.log.error("[FAIL] {failures} thresholds violated")
        1
    }
}
