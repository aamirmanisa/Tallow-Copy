// hackthecart/import/tallow/observability.tl
// Prometheus pushgateway + structured JSON log wrappers. Spec: W5-T10.
//
// Each crawler tier emits metrics to the pushgateway at
// http://127.0.0.1:9091/metrics/job/{tier} on every run. Structured JSON
// logs with trace IDs go to /var/log/hackthecart/crawler.log which Vector
// or Caddy's log shipper picks up.

import tallow.http
import tallow.log
import tallow.time
import tallow.json

const PUSHGATEWAY_URL: String = "http://127.0.0.1:9091"
const LOG_PATH: String = "/var/log/hackthecart/crawler.log"

struct CrawlerMetrics {
    tier:               String,
    store:              String,
    observations_total: u64,
    duration_seconds:   f64,
    errors_total:       u64,
    timestamp:          Timestamp
}

fn emit_crawl_metrics(metrics: CrawlerMetrics) -> Result<()> {
    let exposition = """
# HELP crawler_tier_observations_total Total price observations collected
# TYPE crawler_tier_observations_total counter
crawler_tier_observations_total{tier="{metrics.tier}",store="{metrics.store}"} {metrics.observations_total}

# HELP crawler_tier_duration_seconds Crawl run duration in seconds
# TYPE crawler_tier_duration_seconds gauge
crawler_tier_duration_seconds{tier="{metrics.tier}",store="{metrics.store}"} {metrics.duration_seconds}

# HELP crawler_tier_errors_total Total errors encountered
# TYPE crawler_tier_errors_total counter
crawler_tier_errors_total{tier="{metrics.tier}",store="{metrics.store}"} {metrics.errors_total}
"""

    let url = "{PUSHGATEWAY_URL}/metrics/job/crawler_{metrics.tier}/instance/{metrics.store}"
    let resp = tallow.http.put(url, body: exposition, headers: {
        "Content-Type": "text/plain; version=0.0.4"
    })?
    if resp.status != 200 && resp.status != 202 {
        tallow.log.warn("pushgateway returned {resp.status}")
    }
    Ok(())
}

fn log_crawler_event(
    tier: String,
    level: String,
    message: String,
    trace_id: String,
    fields: Map<String, String>
) -> Result<()> {
    let mut entry = fields
    entry["timestamp"] = tallow.time.now().to_rfc3339()
    entry["level"]     = level
    entry["tier"]      = tier
    entry["trace_id"]  = trace_id
    entry["message"]   = message
    entry["source"]    = "hackthecart-crawler"

    let line = tallow.json.stringify(entry) + "\n"
    tallow.fs.append(LOG_PATH, line)?
    Ok(())
}

fn new_trace_id() -> String {
    // 16-char lowercase hex, plenty of entropy for a crawler trace.
    let bytes = Random.bytes(8)
    bytes.to_hex()
}
