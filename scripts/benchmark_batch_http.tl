fn main() {
    print("=== Synthetic Batch HTTP Benchmark ===")

    var cfg_run_label = "default"
    var cfg_output_prefix = "benchmark_batch_http"
    var cfg_urls = [
        "https://api.github.com/",
        "https://httpbin.org/json",
        "https://jsonplaceholder.typicode.com/todos/1"
    ]
    var cfg_concurrency = 32
    var cfg_waves = 20
    var cfg_cost_per_1000_requests_usd = 0.0
    var cfg_expected_status = 200

    let raw_config = env.get("BENCHMARK_CONFIG_JSON")
    if raw_config != nil {
        let parsed = raw_config.parse_json()
        parsed match {
            Ok(v)  -> {
                let run_label = v.get("run_label")
                let output_prefix = v.get("output_prefix")
                let urls = v.get("urls")
                let concurrency = v.get("concurrency")
                let waves = v.get("waves")
                let cost = v.get("cost_per_1000_requests_usd")
                let expected_status = v.get("expected_status")

                if run_label != nil { cfg_run_label = run_label }
                if output_prefix != nil { cfg_output_prefix = output_prefix }
                if urls != nil { cfg_urls = urls }
                if concurrency != nil { cfg_concurrency = concurrency }
                if waves != nil { cfg_waves = waves }
                if cost != nil { cfg_cost_per_1000_requests_usd = cost }
                if expected_status != nil { cfg_expected_status = expected_status }
            }
            Err(e) -> { print("config_parse_error=" + e) }
        }
    }

    var request_urls = ["__init__"]
    var wave = 0
    while wave < cfg_waves {
        for url in cfg_urls {
            request_urls = request_urls.push(url)
        }
        wave = wave + 1
    }
    request_urls = request_urls.slice(1, request_urls.len)

    print("run_label=" + cfg_run_label)
    print("requests=" + request_urls.len.to_string())
    print("concurrency=" + cfg_concurrency.to_string())
    print("waves=" + cfg_waves.to_string())

    let started = time.monotonic()
    let responses = http.batch(request_urls, cfg_concurrency)
    let elapsed_ns = time.monotonic() - started

    var ok_count = 0
    var expected_status_count = 0
    var json_ok_count = 0
    var empty_body_count = 0
    var total_bytes = 0
    var rows = ["url,status,body_len,expected_status,json_ok"]
    var samples = ["__init__"]

    var idx = 0
    for r in responses {
        let body_len = r.body.len()
        total_bytes = total_bytes + body_len

        if r.status == 200 {
            ok_count = ok_count + 1
        }
        if r.status == cfg_expected_status {
            expected_status_count = expected_status_count + 1
        }
        if body_len == 0 {
            empty_body_count = empty_body_count + 1
        }

        let parsed = r.body.parse_json()
        var json_ok = false
        parsed match {
            Ok(_)  -> { json_ok = true; json_ok_count = json_ok_count + 1 }
            Err(_) -> {}
        }

        rows = rows.push(r.url + "," + r.status.to_string() + "," + body_len.to_string() + "," + (r.status == cfg_expected_status).to_string() + "," + json_ok.to_string())

        if idx < 20 {
            samples = samples.push(r.url + " | status=" + r.status.to_string() + " | len=" + body_len.to_string() + " | json_ok=" + json_ok.to_string())
        }

        idx = idx + 1
    }

    rows = rows.slice(0, rows.len)
    samples = samples.slice(1, samples.len)

    let request_count = request_urls.len
    var success_rate = 0.0
    var expected_status_rate = 0.0
    var json_parse_rate = 0.0
    var throughput_rps = 0.0
    var avg_body_len = 0.0
    var estimated_cost = 0.0
    if request_count > 0 {
        success_rate = (ok_count as f64 / request_count as f64) * 100.0
        expected_status_rate = (expected_status_count as f64 / request_count as f64) * 100.0
        json_parse_rate = (json_ok_count as f64 / request_count as f64) * 100.0
        avg_body_len = total_bytes as f64 / request_count as f64
        let elapsed_ms = elapsed_ns as f64 / 1_000_000.0
        if elapsed_ms > 0.0 {
            throughput_rps = request_count as f64 / (elapsed_ms / 1_000.0)
        }
        estimated_cost = (request_count as f64 / 1000.0) * cfg_cost_per_1000_requests_usd
    }

    let elapsed_ms = elapsed_ns as f64 / 1_000_000.0
    let report_status = if expected_status_count == request_count { "PASS" } else { "WARN" }

    let checks = [
        {
            "name": "response_count_matches",
            "passed": responses.len == request_urls.len,
            "message": "responses returned should match requests issued"
        },
        {
            "name": "expected_status_match",
            "passed": expected_status_count == request_count,
            "message": "all responses should match the configured expected status"
        },
        {
            "name": "body_non_empty",
            "passed": empty_body_count == 0,
            "message": "benchmark bodies should not be empty"
        }
    ]

    let report = {
        "timestamp_utc": time.now().to_string(),
        "run_label": cfg_run_label,
        "status": report_status,
        "config": {
            "output_prefix": cfg_output_prefix,
            "concurrency": cfg_concurrency,
            "waves": cfg_waves,
            "expected_status": cfg_expected_status,
            "cost_per_1000_requests_usd": cfg_cost_per_1000_requests_usd,
            "request_count": request_count,
            "url_count": cfg_urls.len
        },
        "metrics": {
            "elapsed_ms": elapsed_ms,
            "throughput_rps": throughput_rps,
            "ok_count": ok_count,
            "expected_status_count": expected_status_count,
            "json_ok_count": json_ok_count,
            "empty_body_count": empty_body_count,
            "total_bytes": total_bytes,
            "avg_body_len": avg_body_len,
            "success_rate_pct": success_rate,
            "expected_status_rate_pct": expected_status_rate,
            "json_parse_rate_pct": json_parse_rate,
            "estimated_cost_usd": estimated_cost
        },
        "samples": samples,
        "checks": checks
    }

    write_file(cfg_output_prefix + "_report.json", json.stringify(report))
    write_file(cfg_output_prefix + "_responses.csv", rows.join("\n"))

    let summary = [
        "run_label=" + cfg_run_label,
        "status=" + report_status,
        "request_count=" + request_count.to_string(),
        "concurrency=" + cfg_concurrency.to_string(),
        "waves=" + cfg_waves.to_string(),
        "elapsed_ms=" + elapsed_ms.to_string(),
        "throughput_rps=" + throughput_rps.to_string(),
        "ok_count=" + ok_count.to_string(),
        "expected_status_count=" + expected_status_count.to_string(),
        "json_ok_count=" + json_ok_count.to_string(),
        "empty_body_count=" + empty_body_count.to_string(),
        "estimated_cost_usd=" + estimated_cost.to_string(),
        "report_json=" + cfg_output_prefix + "_report.json",
        "report_csv=" + cfg_output_prefix + "_responses.csv",
    ]
    write_file(cfg_output_prefix + "_summary.txt", summary.join("\n"))

    print("report_json=" + cfg_output_prefix + "_report.json")
    print("report_csv=" + cfg_output_prefix + "_responses.csv")
    print("report_summary=" + cfg_output_prefix + "_summary.txt")
    print("=== DONE ===")
}
