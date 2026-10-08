// ============================================================================
// Tallow Max Stealth Parallel GraphQL JSON Scraper
// ============================================================================
// Purpose:
//   Stealth-oriented GraphQL/JSON scraper with staged parallel retry waves,
//   rotating request profiles, and robust status classification.
//
// Outputs:
//   tallow_max_stealth_parallel_graphql_json_scraper.csv
//   tallow_max_stealth_parallel_graphql_json_scraper_summary.txt
//   tallow_max_stealth_parallel_graphql_json_scraper_full.json
//
// Notes:
//   - Update `target_urls` for your real pipeline targets.
//   - 401/403 indicates authorization controls; this script does not bypass auth.
// ============================================================================

@legal(basis: .public_data, purpose: "stealth staged parallel graphql/json scraping")
fn main() {
    print("=== Tallow Max Stealth Parallel GraphQL JSON Scraper ===")

    let target_urls = [
        "https://app.apollo.io/graphql",
        "https://app.apollo.io/api/graphql",
        "https://api.apollo.io/graphql",
        "https://www.apollo.io/",
        "https://www.apollo.io/robots.txt"
    ]

    // Stealth profile A (desktop chrome)
    let headers_a = {
        "Accept": "application/json, text/plain, */*",
        "Accept-Language": "en-US,en;q=0.9",
        "Cache-Control": "no-cache",
        "Pragma": "no-cache",
        "User-Agent": "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/124.0.0.0 Safari/537.36",
        "Referer": "https://app.apollo.io/",
        "Origin": "https://app.apollo.io"
    }

    // Stealth profile B (desktop firefox)
    let headers_b = {
        "Accept": "application/json, text/plain, */*",
        "Accept-Language": "en-US,en;q=0.8",
        "Cache-Control": "no-cache",
        "Pragma": "no-cache",
        "User-Agent": "Mozilla/5.0 (Windows NT 10.0; Win64; x64; rv:124.0) Gecko/20100101 Firefox/124.0",
        "Referer": "https://www.apollo.io/",
        "Origin": "https://www.apollo.io"
    }

    // Stealth profile C (desktop safari-like)
    let headers_c = {
        "Accept": "application/json, text/plain, */*",
        "Accept-Language": "en-US,en;q=0.7",
        "Cache-Control": "no-cache",
        "Pragma": "no-cache",
        "User-Agent": "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko)",
        "Referer": "https://app.apollo.io/#/login",
        "Origin": "https://app.apollo.io"
    }

    // Staged wave profile: high -> medium -> low parallelism.
    let wave1_concurrency = 96
    let wave2_concurrency = 36
    let wave3_concurrency = 12

    var csv_lines = ["wave,url,status,body_len,is_json,is_graphql,auth_blocked,rate_limited,retryable,error_kind"]
    var all_rows = ["__init__"]

    var retry_wave2 = ["__init__"]
    var retry_wave3 = ["__init__"]
    var success_json_urls = ["__init__"]

    var w1_total = 0
    var w1_ok = 0
    var w1_transport = 0
    var w1_rate = 0
    var w1_auth = 0
    var w1_server = 0

    var w2_total = 0
    var w2_ok = 0
    var w2_transport = 0
    var w2_rate = 0
    var w2_auth = 0
    var w2_server = 0

    var w3_total = 0
    var w3_ok = 0
    var w3_transport = 0
    var w3_rate = 0
    var w3_auth = 0
    var w3_server = 0

    // ------------------------------------------------------------------------
    // Wave 1
    // ------------------------------------------------------------------------
    print("[1/5] Wave1 stealth profile A, concurrency=" + wave1_concurrency.to_string())
    let wave1 = http.batch(target_urls, wave1_concurrency, headers_a)

    for r in wave1 {
        w1_total = w1_total + 1

        var is_graphql = "0"
        if r.url.contains("graphql") || r.url.contains("operationName=") {
            is_graphql = "1"
        }

        let p = r.body.parse_json()
        var is_json = "0"
        if !p.is_err() {
            is_json = "1"
        }

        var auth_blocked = "0"
        if r.status == 401 || r.status == 403 {
            auth_blocked = "1"
            w1_auth = w1_auth + 1
        }

        var rate_limited = "0"
        if r.status == 429 {
            rate_limited = "1"
            w1_rate = w1_rate + 1
        }

        var retryable = "0"
        var error_kind = "none"

        if r.status == 200 {
            w1_ok = w1_ok + 1
            if is_json == "1" && !success_json_urls.contains(r.url) {
                success_json_urls = success_json_urls.push(r.url)
            }
        } else {
            if r.status == 0 {
                retryable = "1"
                error_kind = "transport"
                w1_transport = w1_transport + 1
            } else {
                if r.status == 429 {
                    retryable = "1"
                    error_kind = "rate_limited"
                } else {
                    if r.status >= 500 {
                        retryable = "1"
                        error_kind = "server"
                        w1_server = w1_server + 1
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
            retry_wave2 = retry_wave2.push(r.url)
        }

        csv_lines = csv_lines.push(
            "W1," +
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
            "wave": "W1",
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

    retry_wave2 = retry_wave2.slice(1, retry_wave2.len)

    // ------------------------------------------------------------------------
    // Wave 2
    // ------------------------------------------------------------------------
    if retry_wave2.len > 0 {
        print("[2/5] Wave2 stealth profile B, concurrency=" + wave2_concurrency.to_string() + " retries=" + retry_wave2.len.to_string())
        let wave2 = http.batch(retry_wave2, wave2_concurrency, headers_b)

        for r2 in wave2 {
            w2_total = w2_total + 1

            var is_graphql2 = "0"
            if r2.url.contains("graphql") || r2.url.contains("operationName=") {
                is_graphql2 = "1"
            }

            let p2 = r2.body.parse_json()
            var is_json2 = "0"
            if !p2.is_err() {
                is_json2 = "1"
            }

            var auth_blocked2 = "0"
            if r2.status == 401 || r2.status == 403 {
                auth_blocked2 = "1"
                w2_auth = w2_auth + 1
            }

            var rate_limited2 = "0"
            if r2.status == 429 {
                rate_limited2 = "1"
                w2_rate = w2_rate + 1
            }

            var retryable2 = "0"
            var error_kind2 = "none"

            if r2.status == 200 {
                w2_ok = w2_ok + 1
                if is_json2 == "1" && !success_json_urls.contains(r2.url) {
                    success_json_urls = success_json_urls.push(r2.url)
                }
            } else {
                if r2.status == 0 {
                    retryable2 = "1"
                    error_kind2 = "transport"
                    w2_transport = w2_transport + 1
                } else {
                    if r2.status == 429 {
                        retryable2 = "1"
                        error_kind2 = "rate_limited"
                    } else {
                        if r2.status >= 500 {
                            retryable2 = "1"
                            error_kind2 = "server"
                            w2_server = w2_server + 1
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
                retry_wave3 = retry_wave3.push(r2.url)
            }

            csv_lines = csv_lines.push(
                "W2," +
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
                "wave": "W2",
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
        print("[2/5] Wave2 skipped (no retryable urls from Wave1)")
    }

    retry_wave3 = retry_wave3.slice(1, retry_wave3.len)

    // ------------------------------------------------------------------------
    // Wave 3
    // ------------------------------------------------------------------------
    if retry_wave3.len > 0 {
        print("[3/5] Wave3 stealth profile C, concurrency=" + wave3_concurrency.to_string() + " retries=" + retry_wave3.len.to_string())
        let wave3 = http.batch(retry_wave3, wave3_concurrency, headers_c)

        for r3 in wave3 {
            w3_total = w3_total + 1

            var is_graphql3 = "0"
            if r3.url.contains("graphql") || r3.url.contains("operationName=") {
                is_graphql3 = "1"
            }

            let p3 = r3.body.parse_json()
            var is_json3 = "0"
            if !p3.is_err() {
                is_json3 = "1"
            }

            var auth_blocked3 = "0"
            if r3.status == 401 || r3.status == 403 {
                auth_blocked3 = "1"
                w3_auth = w3_auth + 1
            }

            var rate_limited3 = "0"
            if r3.status == 429 {
                rate_limited3 = "1"
                w3_rate = w3_rate + 1
            }

            var error_kind3 = "none"
            if r3.status == 200 {
                w3_ok = w3_ok + 1
                if is_json3 == "1" && !success_json_urls.contains(r3.url) {
                    success_json_urls = success_json_urls.push(r3.url)
                }
            } else {
                if r3.status == 0 {
                    error_kind3 = "transport"
                    w3_transport = w3_transport + 1
                } else {
                    if r3.status == 429 {
                        error_kind3 = "rate_limited"
                    } else {
                        if r3.status >= 500 {
                            error_kind3 = "server"
                            w3_server = w3_server + 1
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
                "W3," +
                r3.url + "," +
                r3.status.to_string() + "," +
                r3.body.len().to_string() + "," +
                is_json3 + "," +
                is_graphql3 + "," +
                auth_blocked3 + "," +
                rate_limited3 + "," +
                "0," +
                error_kind3
            )

            all_rows = all_rows.push({
                "wave": "W3",
                "url": r3.url,
                "status": r3.status,
                "body": r3.body,
                "body_len": r3.body.len(),
                "is_json": is_json3,
                "is_graphql": is_graphql3,
                "auth_blocked": auth_blocked3,
                "rate_limited": rate_limited3,
                "retryable": "0",
                "error_kind": error_kind3
            })
        }
    } else {
        print("[3/5] Wave3 skipped (no retryable urls from Wave2)")
    }

    success_json_urls = success_json_urls.slice(1, success_json_urls.len)
    all_rows = all_rows.slice(1, all_rows.len)

    // ------------------------------------------------------------------------
    // Final status + artifacts
    // ------------------------------------------------------------------------
    var unresolved = ["__init__"]
    for u in target_urls {
        if !success_json_urls.contains(u) {
            unresolved = unresolved.push(u)
        }
    }
    unresolved = unresolved.slice(1, unresolved.len)

    var validation_status = "Verified"
    if unresolved.len > 0 {
        validation_status = "Partial"
    }
    if success_json_urls.len == 0 {
        validation_status = "Unavailable"
    }

    print("[4/5] Writing CSV + full JSON...")
    write_file("tallow_max_stealth_parallel_graphql_json_scraper.csv", csv_lines.join("\n"))

    let full = {
        "captured_at": time.now().to_string(),
        "target_urls": target_urls,
        "wave_concurrency": {
            "wave1": wave1_concurrency,
            "wave2": wave2_concurrency,
            "wave3": wave3_concurrency
        },
        "rows": all_rows
    }
    write_file("tallow_max_stealth_parallel_graphql_json_scraper_full.json", json.stringify(full))

    var summary = ["__init__"]
    summary = summary.push("targets_total=" + target_urls.len.to_string())
    summary = summary.push("targets_success_json=" + success_json_urls.len.to_string())
    summary = summary.push("targets_unresolved=" + unresolved.len.to_string())
    summary = summary.push("validation_status=" + validation_status)

    summary = summary.push("w1_total=" + w1_total.to_string())
    summary = summary.push("w1_ok=" + w1_ok.to_string())
    summary = summary.push("w1_transport=" + w1_transport.to_string())
    summary = summary.push("w1_rate=" + w1_rate.to_string())
    summary = summary.push("w1_auth=" + w1_auth.to_string())
    summary = summary.push("w1_server=" + w1_server.to_string())

    summary = summary.push("w2_total=" + w2_total.to_string())
    summary = summary.push("w2_ok=" + w2_ok.to_string())
    summary = summary.push("w2_transport=" + w2_transport.to_string())
    summary = summary.push("w2_rate=" + w2_rate.to_string())
    summary = summary.push("w2_auth=" + w2_auth.to_string())
    summary = summary.push("w2_server=" + w2_server.to_string())

    summary = summary.push("w3_total=" + w3_total.to_string())
    summary = summary.push("w3_ok=" + w3_ok.to_string())
    summary = summary.push("w3_transport=" + w3_transport.to_string())
    summary = summary.push("w3_rate=" + w3_rate.to_string())
    summary = summary.push("w3_auth=" + w3_auth.to_string())
    summary = summary.push("w3_server=" + w3_server.to_string())

    if unresolved.len > 0 {
        summary = summary.push("unresolved_urls=" + unresolved.join("|"))
    } else {
        summary = summary.push("unresolved_urls=")
    }

    summary = summary.push("note=401/403 means authorized credentials are required.")
    summary = summary.push("note_2=script is compliance-safe and does not bypass auth.")
    summary = summary.slice(1, summary.len)

    print("[5/5] Writing summary...")
    write_file("tallow_max_stealth_parallel_graphql_json_scraper_summary.txt", summary.join("\n"))

    print("")
    print("=== DONE ===")
    print("CSV:     tallow_max_stealth_parallel_graphql_json_scraper.csv")
    print("Full:    tallow_max_stealth_parallel_graphql_json_scraper_full.json")
    print("Summary: tallow_max_stealth_parallel_graphql_json_scraper_summary.txt")
    print("Status:  " + validation_status)
}
