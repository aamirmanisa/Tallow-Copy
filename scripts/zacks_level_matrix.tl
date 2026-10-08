// ============================================================================
// Zacks Level Matrix (Tallow)
// ============================================================================
// Purpose:
//   1) Pull a quote-feed batch for a fixed mixed stock/ETF sample.
//   2) Validate fixed live Zacks endpoints for stock/ETF/MF/industry URLs.
//   3) Emit ranked recommendation weighted by success + completeness.
//   4) Write reproducible comparison artifacts.
//
// Run:
//   tallow run scripts/zacks_level_matrix.tl
//
// Outputs:
//   zacks_level_matrix_quotes.csv
//   zacks_level_matrix_live.csv
//   zacks_level_matrix_comparison.csv
//   zacks_level_matrix_summary.txt
// ============================================================================

import tallow.time

const COST_PER_QUOTE_REQUEST_USD: f64 = 0.0008
const COST_PER_LIVE_REQUEST_USD: f64 = 0.0012

@legal(
    basis: .public_data,
    purpose: "public Zacks data validation and research extraction",
    personal_data: false,
    jurisdiction: [.us],
    robots_txt: .respect,
    rate_limit: 3.per_second
)
fn main() {
    print("=== ZACKS LEVEL MATRIX ===")

    // Fixed sample set for deterministic comparison across runs.
    let symbols = [
        "AAPL", "MSFT", "NVDA", "TSLA", "META",
        "AMZN", "GOOGL", "AMD", "NFLX", "JPM",
        "SPY", "QQQ", "DIA", "IWM", "VTI",
        "VOO", "XLF", "XLK", "XLE", "XLI"
    ]

    let live_urls = [
        "https://www.zacks.com/stock/quote/AAPL",
        "https://www.zacks.com/stock/quote/TSLA",
        "https://www.zacks.com/funds/etf/SPY/overview",
        "https://www.zacks.com/funds/mutual-fund/quote/VTSAX",
        "https://www.zacks.com/stocks/industry/rank/all"
    ]

    let quote_url = "https://quote-feed.zacks.com/index.php?t=" + symbols.join(",")

    print("[1/4] Fetching quote-feed batch...")
    let quote_started = tallow.time.monotonic()
    let quote_response = fetch(quote_url)
    let quote_elapsed_ms = ((tallow.time.monotonic() - quote_started) as f64 / 1_000_000.0).round() as u64

    var quote_lines = []
    quote_lines.push("symbol,zacks_rank,zacks_rank_text,last,change,change_pct,volume,market_cap,pe_ratio,type")

    var quote_ok = 0
    var quote_fail = 0
    var symbols_written = 0
    var symbols_with_rank = 0

    if quote_response.status != 200 {
        quote_fail = quote_fail + 1
        print("  quote-feed failed status: " + quote_response.status.to_string())
    } else {
        quote_ok = quote_ok + 1
        let parse_result = quote_response.body.parse_json()
        if parse_result.is_err() {
            quote_fail = quote_fail + 1
            print("  quote-feed parse failed")
        } else {
            let parsed = parse_result.unwrap()
            let keys = parsed.keys()
            for sym in keys {
                let data = parsed.get(sym)
                if data == nil { continue }

                let rank = data.get("zacks_rank")
                let rank_text = data.get("zacks_rank_text")
                let last = data.get("last")
                let change = data.get("change")
                let change_pct = data.get("change_pct")
                let volume = data.get("volume")
                let market_cap = data.get("market_cap")
                let pe_ratio = data.get("pe_ratio")

                if rank != nil {
                    symbols_with_rank = symbols_with_rank + 1
                }

                let rank_s = if rank != nil { rank } else { "" }
                let rank_text_s = if rank_text != nil { rank_text } else { "" }
                let last_s = if last != nil { last } else { "" }
                let change_s = if change != nil { change } else { "" }
                let change_pct_s = if change_pct != nil { change_pct } else { "" }
                let volume_s = if volume != nil { volume } else { "" }
                let market_cap_s = if market_cap != nil { market_cap } else { "" }
                let pe_ratio_s = if pe_ratio != nil { pe_ratio } else { "" }

                var sym_type = "stock"
                if sym == "SPY" || sym == "QQQ" || sym == "DIA" || sym == "IWM" || sym == "VTI" || sym == "VOO" || sym == "XLF" || sym == "XLK" || sym == "XLE" || sym == "XLI" {
                    sym_type = "etf"
                }

                let row = sym + "," + rank_s + "," + rank_text_s + "," + last_s + "," + change_s + "," + change_pct_s + "," + volume_s + "," + market_cap_s + "," + pe_ratio_s + "," + sym_type
                quote_lines.push(row)
                symbols_written = symbols_written + 1
            }
        }
    }

    write_file("zacks_level_matrix_quotes.csv", quote_lines.join("\n"))
    print("  quote rows written: " + symbols_written.to_string())

    print("[2/4] Checking live Zacks endpoints...")
    var live_results = []
    var live_latencies_ms: []u64 = []

    for live_url in live_urls {
        let started = tallow.time.monotonic()
        let resp = fetch(live_url)
        let elapsed_ms = ((tallow.time.monotonic() - started) as f64 / 1_000_000.0).round() as u64
        live_results.push(resp)
        live_latencies_ms.push(elapsed_ms)
    }

    var live_lines = []
    live_lines.push("url,status,bytes,ok,latency_ms")

    var live_ok = 0
    var live_fail = 0
    var li = 0

    for lr in live_results {
        let ok_flag = if lr.status == 200 { "1" } else { "0" }
        if lr.status == 200 {
            live_ok = live_ok + 1
        } else {
            live_fail = live_fail + 1
        }

        let latency_ms = live_latencies_ms[li]
        let live_row = live_urls[li] + "," + lr.status.to_string() + "," + lr.body.len().to_string() + "," + ok_flag + "," + latency_ms.to_string()
        live_lines.push(live_row)
        li = li + 1
    }

    write_file("zacks_level_matrix_live.csv", live_lines.join("\n"))

    print("[3/4] Computing comparison + recommendation...")

    // ---------- quote_batch profile ----------
    let quote_success_total = 1
    let quote_complete_total = symbols.len
    let quote_success_rate = if quote_success_total > 0 {
        (quote_ok * 100.0) / quote_success_total
    } else {
        0.0
    }
    let quote_completeness = if quote_complete_total > 0 {
        (symbols_with_rank * 100.0) / quote_complete_total
    } else {
        0.0
    }
    let quote_cost = COST_PER_QUOTE_REQUEST_USD * quote_success_total
    let quote_median_latency = quote_elapsed_ms as f64
    let quote_p95_latency = quote_elapsed_ms as f64
    let quote_quality_score = (quote_success_rate * 0.60) + (quote_completeness * 0.40)
    let quote_final_score = quote_quality_score - (quote_cost * 50.0) - (quote_p95_latency * 0.02)

    // ---------- live_pages profile ----------
    var live_sorted: []u64 = []
    for lms in live_latencies_ms {
        live_sorted.push(lms)
    }
    var live_pass = 0
    while live_pass < live_sorted.len {
        var live_i = 0
        while live_i + 1 < live_sorted.len {
            if live_sorted[live_i] > live_sorted[live_i + 1] {
                let tmp = live_sorted[live_i]
                live_sorted[live_i] = live_sorted[live_i + 1]
                live_sorted[live_i + 1] = tmp
            }
            live_i = live_i + 1
        }
        live_pass = live_pass + 1
    }

    let live_success_total = live_urls.len
    let live_complete_total = live_urls.len
    let live_success_rate = if live_success_total > 0 {
        (live_ok * 100.0) / live_success_total
    } else {
        0.0
    }
    let live_completeness = if live_complete_total > 0 {
        (live_ok * 100.0) / live_complete_total
    } else {
        0.0
    }
    let live_cost = COST_PER_LIVE_REQUEST_USD * live_urls.len

    let live_median_index = if live_sorted.len == 0 {
        0
    } else {
        ((live_sorted.len * 50) / 100).min(live_sorted.len - 1)
    }
    let live_p95_index = if live_sorted.len == 0 {
        0
    } else {
        ((live_sorted.len * 95) / 100).min(live_sorted.len - 1)
    }
    let live_median_latency = if live_sorted.len == 0 { 0.0 } else { live_sorted[live_median_index] as f64 }
    let live_p95_latency = if live_sorted.len == 0 { 0.0 } else { live_sorted[live_p95_index] as f64 }
    let live_quality_score = (live_success_rate * 0.60) + (live_completeness * 0.40)
    let live_final_score = live_quality_score - (live_cost * 50.0) - (live_p95_latency * 0.02)

    // ---------- hybrid_blend profile ----------
    var hybrid_sorted: []u64 = []
    hybrid_sorted.push(quote_elapsed_ms)
    for lms in live_latencies_ms {
        hybrid_sorted.push(lms)
    }

    var hybrid_pass = 0
    while hybrid_pass < hybrid_sorted.len {
        var hybrid_i = 0
        while hybrid_i + 1 < hybrid_sorted.len {
            if hybrid_sorted[hybrid_i] > hybrid_sorted[hybrid_i + 1] {
                let tmp = hybrid_sorted[hybrid_i]
                hybrid_sorted[hybrid_i] = hybrid_sorted[hybrid_i + 1]
                hybrid_sorted[hybrid_i + 1] = tmp
            }
            hybrid_i = hybrid_i + 1
        }
        hybrid_pass = hybrid_pass + 1
    }

    let hybrid_success_count = quote_ok + live_ok
    let hybrid_success_total = quote_success_total + live_success_total
    let hybrid_complete_count = symbols_with_rank + live_ok
    let hybrid_complete_total = symbols.len + live_urls.len
    let hybrid_success_rate = if hybrid_success_total > 0 {
        (hybrid_success_count * 100.0) / hybrid_success_total
    } else {
        0.0
    }
    let hybrid_completeness = if hybrid_complete_total > 0 {
        (hybrid_complete_count * 100.0) / hybrid_complete_total
    } else {
        0.0
    }
    let hybrid_cost = quote_cost + live_cost
    let hybrid_median_index = if hybrid_sorted.len == 0 {
        0
    } else {
        ((hybrid_sorted.len * 50) / 100).min(hybrid_sorted.len - 1)
    }
    let hybrid_p95_index = if hybrid_sorted.len == 0 {
        0
    } else {
        ((hybrid_sorted.len * 95) / 100).min(hybrid_sorted.len - 1)
    }
    let hybrid_median_latency = if hybrid_sorted.len == 0 { 0.0 } else { hybrid_sorted[hybrid_median_index] as f64 }
    let hybrid_p95_latency = if hybrid_sorted.len == 0 { 0.0 } else { hybrid_sorted[hybrid_p95_index] as f64 }
    let hybrid_quality_score = (hybrid_success_rate * 0.60) + (hybrid_completeness * 0.40)
    let hybrid_final_score = hybrid_quality_score - (hybrid_cost * 50.0) - (hybrid_p95_latency * 0.02)

    // ---------- ranked recommendation (quality first, tie-break by final score) ----------
    var recommendation_profile = "quote_batch"
    var recommendation_quality = quote_quality_score
    var recommendation_final = quote_final_score

    if live_quality_score > recommendation_quality || (live_quality_score == recommendation_quality && live_final_score > recommendation_final) {
        recommendation_profile = "live_pages"
        recommendation_quality = live_quality_score
        recommendation_final = live_final_score
    }
    if hybrid_quality_score > recommendation_quality || (hybrid_quality_score == recommendation_quality && hybrid_final_score > recommendation_final) {
        recommendation_profile = "hybrid_blend"
        recommendation_quality = hybrid_quality_score
        recommendation_final = hybrid_final_score
    }

    // ranks
    var rank_quote = 1
    if live_quality_score > quote_quality_score || (live_quality_score == quote_quality_score && live_final_score > quote_final_score) {
        rank_quote = rank_quote + 1
    }
    if hybrid_quality_score > quote_quality_score || (hybrid_quality_score == quote_quality_score && hybrid_final_score > quote_final_score) {
        rank_quote = rank_quote + 1
    }

    var rank_live = 1
    if quote_quality_score > live_quality_score || (quote_quality_score == live_quality_score && quote_final_score > live_final_score) {
        rank_live = rank_live + 1
    }
    if hybrid_quality_score > live_quality_score || (hybrid_quality_score == live_quality_score && hybrid_final_score > live_final_score) {
        rank_live = rank_live + 1
    }

    var rank_hybrid = 1
    if quote_quality_score > hybrid_quality_score || (quote_quality_score == hybrid_quality_score && quote_final_score > hybrid_final_score) {
        rank_hybrid = rank_hybrid + 1
    }
    if live_quality_score > hybrid_quality_score || (live_quality_score == hybrid_quality_score && live_final_score > hybrid_final_score) {
        rank_hybrid = rank_hybrid + 1
    }

    // comparison artifact with required fields
    var comparison_lines = []
    comparison_lines.push("profile,success_rate,completeness,cost,median_latency,p95_latency,quality_score,final_score,rank,recommended")
    comparison_lines.push(
        "quote_batch," +
        quote_success_rate.to_string() + "," +
        quote_completeness.to_string() + "," +
        quote_cost.to_string() + "," +
        quote_median_latency.to_string() + "," +
        quote_p95_latency.to_string() + "," +
        quote_quality_score.to_string() + "," +
        quote_final_score.to_string() + "," +
        rank_quote.to_string() + "," +
        (if recommendation_profile == "quote_batch" { "1" } else { "0" })
    )
    comparison_lines.push(
        "live_pages," +
        live_success_rate.to_string() + "," +
        live_completeness.to_string() + "," +
        live_cost.to_string() + "," +
        live_median_latency.to_string() + "," +
        live_p95_latency.to_string() + "," +
        live_quality_score.to_string() + "," +
        live_final_score.to_string() + "," +
        rank_live.to_string() + "," +
        (if recommendation_profile == "live_pages" { "1" } else { "0" })
    )
    comparison_lines.push(
        "hybrid_blend," +
        hybrid_success_rate.to_string() + "," +
        hybrid_completeness.to_string() + "," +
        hybrid_cost.to_string() + "," +
        hybrid_median_latency.to_string() + "," +
        hybrid_p95_latency.to_string() + "," +
        hybrid_quality_score.to_string() + "," +
        hybrid_final_score.to_string() + "," +
        rank_hybrid.to_string() + "," +
        (if recommendation_profile == "hybrid_blend" { "1" } else { "0" })
    )
    write_file("zacks_level_matrix_comparison.csv", comparison_lines.join("\n"))

    print("[4/4] Writing summary...")
    var summary_lines = []
    summary_lines.push("script=scripts/zacks_level_matrix.tl")
    summary_lines.push("quote_batch_url=" + quote_url)
    summary_lines.push("quote_batches_ok=" + quote_ok.to_string())
    summary_lines.push("quote_batches_fail=" + quote_fail.to_string())
    summary_lines.push("symbols_requested=" + symbols.len.to_string())
    summary_lines.push("symbols_written=" + symbols_written.to_string())
    summary_lines.push("symbols_with_rank=" + symbols_with_rank.to_string())
    summary_lines.push("live_urls_checked=" + live_urls.len.to_string())
    summary_lines.push("live_ok=" + live_ok.to_string())
    summary_lines.push("live_fail=" + live_fail.to_string())
    summary_lines.push("fixed_sample_set=true")
    summary_lines.push("fixed_symbol_count=" + symbols.len.to_string())
    summary_lines.push("fixed_live_url_count=" + live_urls.len.to_string())
    summary_lines.push("cost_model_quote_request_usd=" + COST_PER_QUOTE_REQUEST_USD.to_string())
    summary_lines.push("cost_model_live_request_usd=" + COST_PER_LIVE_REQUEST_USD.to_string())
    summary_lines.push("recommendation_profile=" + recommendation_profile)
    summary_lines.push("recommendation_quality_score=" + recommendation_quality.to_string())
    summary_lines.push("recommendation_final_score=" + recommendation_final.to_string())
    summary_lines.push("recommendation_reason=weighted_success_and_completeness_with_cost_latency_tiebreakers")

    summary_lines.push(
        "profile=quote_batch" +
        "|rank=" + rank_quote.to_string() +
        "|success_rate=" + quote_success_rate.to_string() +
        "|completeness=" + quote_completeness.to_string() +
        "|cost=" + quote_cost.to_string() +
        "|median_latency=" + quote_median_latency.to_string() +
        "|p95_latency=" + quote_p95_latency.to_string()
    )
    summary_lines.push(
        "profile=live_pages" +
        "|rank=" + rank_live.to_string() +
        "|success_rate=" + live_success_rate.to_string() +
        "|completeness=" + live_completeness.to_string() +
        "|cost=" + live_cost.to_string() +
        "|median_latency=" + live_median_latency.to_string() +
        "|p95_latency=" + live_p95_latency.to_string()
    )
    summary_lines.push(
        "profile=hybrid_blend" +
        "|rank=" + rank_hybrid.to_string() +
        "|success_rate=" + hybrid_success_rate.to_string() +
        "|completeness=" + hybrid_completeness.to_string() +
        "|cost=" + hybrid_cost.to_string() +
        "|median_latency=" + hybrid_median_latency.to_string() +
        "|p95_latency=" + hybrid_p95_latency.to_string()
    )

    summary_lines.push("quotes_csv=zacks_level_matrix_quotes.csv")
    summary_lines.push("live_csv=zacks_level_matrix_live.csv")
    summary_lines.push("comparison_csv=zacks_level_matrix_comparison.csv")
    write_file("zacks_level_matrix_summary.txt", summary_lines.join("\n"))

    print("")
    print("=== DONE ===")
    print("quotes csv: zacks_level_matrix_quotes.csv")
    print("live csv:   zacks_level_matrix_live.csv")
    print("compare:    zacks_level_matrix_comparison.csv")
    print("summary:    zacks_level_matrix_summary.txt")
}
