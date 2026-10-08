// ============================================================================
// Tallow Max Scraper GraphQL JSON Parallel
// ============================================================================
// Purpose:
//   High-parallel GraphQL/JSON scraper with safe retry waves.
//
// Features:
//   - L1/L2/L3 parallel waves
//   - Retry/backoff-style concurrency reduction across waves
//   - Timeout/transport/rate/server error handling
//   - JSON and GraphQL response classification
//   - CSV + summary + full JSON outputs
//
// Outputs:
//   tallow_max_scraper_graphql_json_parallel.csv
//   tallow_max_scraper_graphql_json_parallel_summary.txt
//   tallow_max_scraper_graphql_json_parallel_full.json
//
// Notes:
//   - Edit `target_urls` for your specific pipeline.
//   - This script does not bypass auth controls.
// ============================================================================

@legal(basis: .public_data, purpose: "max parallel graphql/json scrape with retries and classification")
fn main() {
    print("=== Tallow Max Scraper GraphQL JSON Parallel ===")

    // ------------------------------------------------------------------------
    // Configure targets
    // ------------------------------------------------------------------------
    let target_urls = [
        "https://app.apollo.io/graphql",
        "https://app.apollo.io/api/graphql",
        "https://api.apollo.io/graphql",
        "https://www.apollo.io/",
        "https://www.apollo.io/robots.txt"
    ]

    let headers = {
        "Accept": "application/json, text/plain, */*",
        "User-Agent": "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36",
        "Referer": "https://app.apollo.io/"
    }

    let l1_concurrency = 200
    let l2_concurrency = 80
    let l3_concurrency = 30

    var csv_lines = ["wave,url,status,body_len,is_json,is_graphql,auth_blocked,rate_limited,retryable,error_kind"]
    var all_rows = ["__init__"]

    var success_urls = ["__init__"]

    var l1_retry_urls = ["__init__"]
    var l2_retry_urls = ["__init__"]

    var l1_total = 0
    var l1_ok = 0
    var l1_auth = 0
    var l1_rate = 0
    var l1_server = 0
    var l1_transport = 0

    var l2_total = 0
    var l2_ok = 0
    var l2_auth = 0
    var l2_rate = 0
    var l2_server = 0
    var l2_transport = 0

    var l3_total = 0
    var l3_ok = 0
    var l3_auth = 0
    var l3_rate = 0
    var l3_server = 0
    var l3_transport = 0

    // ------------------------------------------------------------------------
    // Wave 1 (max parallel)
    // ------------------------------------------------------------------------
    print("[1/5] L1 wave concurrency=" + l1_concurrency.to_string() + " targets=" + target_urls.len.to_string())
    let l1_responses = http.batch(target_urls, l1_concurrency, headers)

    for r in l1_responses {
        l1_total = l1_total + 1

        var is_graphql = "0"
        if r.url.contains("graphql") || r.url.contains("operationName=") {
            is_graphql = "1"
        }

        let parsed = r.body.parse_json()
        var is_json = "0"
        if !parsed.is_err() {
            is_json = "1"
        }

        var auth_blocked = "0"
        if r.status == 401 || r.status == 403 {
            auth_blocked = "1"
            l1_auth = l1_auth + 1
        }

        var rate_limited = "0"
        if r.status == 429 {
            rate_limited = "1"
            l1_rate = l1_rate + 1
        }

        var retryable = "0"
        var error_kind = "none"
        if r.status == 200 {
            l1_ok = l1_ok + 1
            if is_json == "1" {
                if !success_urls.contains(r.url) {
                    success_urls = success_urls.push(r.url)
                }
            }
        } else {
            if r.status == 0 {
                retryable = "1"
                error_kind = "transport"
                l1_transport = l1_transport + 1
            } else {
                if r.status >= 500 {
                    retryable = "1"
                    error_kind = "server"
                    l1_server = l1_server + 1
                } else {
                    if r.status == 429 {
                        retryable = "1"
                        error_kind = "rate_limited"
                    } else {
                        if r.status == 401 || r.status == 403 {
                            error_kind = "auth"
                        } else {
                            error_kind = "other"
                        }
                    }
                }
            }
        }

        if retryable == "1" {
            l1_retry_urls = l1_retry_urls.push(r.url)
        }

        csv_lines = csv_lines.push(
            "L1," +
            r.url + "," +
            r.status.to_string() + "," +
            r.body.len().to_string() + "," +
            is_json + "," +
            is_graphql + "," +
            auth_blocked + "," +
            rate_limited + "," +
            retryable + "," +
            error_kind
        )

        all_rows = all_rows.push({
            "wave": "L1",
            "url": r.url,
            "status": r.status,
            "body": r.body,
            "body_len": r.body.len(),
            "is_json": is_json,
            "is_graphql": is_graphql,
            "auth_blocked": auth_blocked,
            "rate_limited": rate_limited,
            "retryable": retryable,
            "error_kind": error_kind
        })
    }

    l1_retry_urls = l1_retry_urls.slice(1, l1_retry_urls.len)

    // ------------------------------------------------------------------------
    // Wave 2 (retries, reduced concurrency)
    // ------------------------------------------------------------------------
    if l1_retry_urls.len > 0 {
        print("[2/5] L2 retry wave concurrency=" + l2_concurrency.to_string() + " retries=" + l1_retry_urls.len.to_string())
        let l2_responses = http.batch(l1_retry_urls, l2_concurrency, headers)

        for r2 in l2_responses {
            l2_total = l2_total + 1

            var is_graphql2 = "0"
            if r2.url.contains("graphql") || r2.url.contains("operationName=") {
                is_graphql2 = "1"
            }

            let parsed2 = r2.body.parse_json()
            var is_json2 = "0"
            if !parsed2.is_err() {
                is_json2 = "1"
            }

            var auth_blocked2 = "0"
            if r2.status == 401 || r2.status == 403 {
                auth_blocked2 = "1"
                l2_auth = l2_auth + 1
            }

            var rate_limited2 = "0"
            if r2.status == 429 {
                rate_limited2 = "1"
                l2_rate = l2_rate + 1
            }

            var retryable2 = "0"
            var error_kind2 = "none"
            if r2.status == 200 {
                l2_ok = l2_ok + 1
                if is_json2 == "1" {
                    if !success_urls.contains(r2.url) {
                        success_urls = success_urls.push(r2.url)
                    }
                }
            } else {
                if r2.status == 0 {
                    retryable2 = "1"
                    error_kind2 = "transport"
                    l2_transport = l2_transport + 1
                } else {
                    if r2.status >= 500 {
                        retryable2 = "1"
                        error_kind2 = "server"
                        l2_server = l2_server + 1
                    } else {
                        if r2.status == 429 {
                            retryable2 = "1"
                            error_kind2 = "rate_limited"
                        } else {
                            if r2.status == 401 || r2.status == 403 {
                                error_kind2 = "auth"
                            } else {
                                error_kind2 = "other"
                            }
                        }
                    }
                }
            }

            if retryable2 == "1" {
                l2_retry_urls = l2_retry_urls.push(r2.url)
            }

            csv_lines = csv_lines.push(
                "L2," +
                r2.url + "," +
                r2.status.to_string() + "," +
                r2.body.len().to_string() + "," +
                is_json2 + "," +
                is_graphql2 + "," +
                auth_blocked2 + "," +
                rate_limited2 + "," +
                retryable2 + "," +
                error_kind2
            )

            all_rows = all_rows.push({
                "wave": "L2",
                "url": r2.url,
                "status": r2.status,
                "body": r2.body,
                "body_len": r2.body.len(),
                "is_json": is_json2,
                "is_graphql": is_graphql2,
                "auth_blocked": auth_blocked2,
                "rate_limited": rate_limited2,
                "retryable": retryable2,
                "error_kind": error_kind2
            })
        }
    } else {
        print("[2/5] L2 retry wave skipped (no retryable responses from L1)")
    }

    l2_retry_urls = l2_retry_urls.slice(1, l2_retry_urls.len)

    // ------------------------------------------------------------------------
    // Wave 3 (final retries, low concurrency)
    // ------------------------------------------------------------------------
    if l2_retry_urls.len > 0 {
        print("[3/5] L3 retry wave concurrency=" + l3_concurrency.to_string() + " retries=" + l2_retry_urls.len.to_string())
        let l3_responses = http.batch(l2_retry_urls, l3_concurrency, headers)

        for r3 in l3_responses {
            l3_total = l3_total + 1

            var is_graphql3 = "0"
            if r3.url.contains("graphql") || r3.url.contains("operationName=") {
                is_graphql3 = "1"
            }

            let parsed3 = r3.body.parse_json()
            var is_json3 = "0"
            if !parsed3.is_err() {
                is_json3 = "1"
            }

            var auth_blocked3 = "0"
            if r3.status == 401 || r3.status == 403 {
                auth_blocked3 = "1"
                l3_auth = l3_auth + 1
            }

            var rate_limited3 = "0"
            if r3.status == 429 {
                rate_limited3 = "1"
                l3_rate = l3_rate + 1
            }

            var retryable3 = "0"
            var error_kind3 = "none"
            if r3.status == 200 {
                l3_ok = l3_ok + 1
                if is_json3 == "1" {
                    if !success_urls.contains(r3.url) {
                        success_urls = success_urls.push(r3.url)
                    }
                }
            } else {
                if r3.status == 0 {
                    error_kind3 = "transport"
                    l3_transport = l3_transport + 1
                } else {
                    if r3.status >= 500 {
                        error_kind3 = "server"
                        l3_server = l3_server + 1
                    } else {
                        if r3.status == 429 {
                            error_kind3 = "rate_limited"
                        } else {
                            if r3.status == 401 || r3.status == 403 {
                                error_kind3 = "auth"
                            } else {
                                error_kind3 = "other"
                            }
                        }
                    }
                }
            }

            csv_lines = csv_lines.push(
                "L3," +
                r3.url + "," +
                r3.status.to_string() + "," +
                r3.body.len().to_string() + "," +
                is_json3 + "," +
                is_graphql3 + "," +
                auth_blocked3 + "," +
                rate_limited3 + "," +
                retryable3 + "," +
                error_kind3
            )

            all_rows = all_rows.push({
                "wave": "L3",
                "url": r3.url,
                "status": r3.status,
                "body": r3.body,
                "body_len": r3.body.len(),
                "is_json": is_json3,
                "is_graphql": is_graphql3,
                "auth_blocked": auth_blocked3,
                "rate_limited": rate_limited3,
                "retryable": retryable3,
                "error_kind": error_kind3
            })
        }
    } else {
        print("[3/5] L3 retry wave skipped (no retryable responses from L2)")
    }

    success_urls = success_urls.slice(1, success_urls.len)
    all_rows = all_rows.slice(1, all_rows.len)

    // ------------------------------------------------------------------------
    // Final rollup
    // ------------------------------------------------------------------------
    print("[4/5] Writing CSV + full JSON artifacts...")
    write_file("tallow_max_scraper_graphql_json_parallel.csv", csv_lines.join("\n"))

    let full = {
        "captured_at": time.now().to_string(),
        "target_urls": target_urls,
        "headers": headers,
        "l1_concurrency": l1_concurrency,
        "l2_concurrency": l2_concurrency,
        "l3_concurrency": l3_concurrency,
        "rows": all_rows
    }
    write_file("tallow_max_scraper_graphql_json_parallel_full.json", json.stringify(full))

    var unresolved_urls = ["__init__"]
    for u in target_urls {
        if !success_urls.contains(u) {
            unresolved_urls = unresolved_urls.push(u)
        }
    }
    unresolved_urls = unresolved_urls.slice(1, unresolved_urls.len)

    var status = "Verified"
    if unresolved_urls.len > 0 {
        status = "Partial"
    }

    if success_urls.len == 0 {
        status = "Unavailable"
    }

    var summary = ["__init__"]
    summary = summary.push("targets_total=" + target_urls.len.to_string())
    summary = summary.push("targets_success_json=" + success_urls.len.to_string())
    summary = summary.push("targets_unresolved=" + unresolved_urls.len.to_string())
    summary = summary.push("validation_status=" + status)

    summary = summary.push("l1_total=" + l1_total.to_string())
    summary = summary.push("l1_ok=" + l1_ok.to_string())
    summary = summary.push("l1_auth=" + l1_auth.to_string())
    summary = summary.push("l1_rate=" + l1_rate.to_string())
    summary = summary.push("l1_server=" + l1_server.to_string())
    summary = summary.push("l1_transport=" + l1_transport.to_string())

    summary = summary.push("l2_total=" + l2_total.to_string())
    summary = summary.push("l2_ok=" + l2_ok.to_string())
    summary = summary.push("l2_auth=" + l2_auth.to_string())
    summary = summary.push("l2_rate=" + l2_rate.to_string())
    summary = summary.push("l2_server=" + l2_server.to_string())
    summary = summary.push("l2_transport=" + l2_transport.to_string())

    summary = summary.push("l3_total=" + l3_total.to_string())
    summary = summary.push("l3_ok=" + l3_ok.to_string())
    summary = summary.push("l3_auth=" + l3_auth.to_string())
    summary = summary.push("l3_rate=" + l3_rate.to_string())
    summary = summary.push("l3_server=" + l3_server.to_string())
    summary = summary.push("l3_transport=" + l3_transport.to_string())

    if unresolved_urls.len > 0 {
        summary = summary.push("unresolved_urls=" + unresolved_urls.join("|"))
    } else {
        summary = summary.push("unresolved_urls=")
    }

    summary = summary.push("note=401/403 require authorized credentials; this pipeline does not bypass auth.")
    summary = summary.slice(1, summary.len)

    print("[5/5] Writing summary artifact...")
    write_file("tallow_max_scraper_graphql_json_parallel_summary.txt", summary.join("\n"))

    print("")
    print("=== DONE ===")
    print("CSV:     tallow_max_scraper_graphql_json_parallel.csv")
    print("Full:    tallow_max_scraper_graphql_json_parallel_full.json")
    print("Summary: tallow_max_scraper_graphql_json_parallel_summary.txt")
    print("Status:  " + status)
}
