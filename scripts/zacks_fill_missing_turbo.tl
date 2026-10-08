// ============================================================================
// Zacks Missing Rank Backfill (Turbo JSON)
// ============================================================================
// Reads:
//   zacks_mega_sheet.csv
//
// Writes:
//   zacks_missing_backfill_turbo.csv
//   zacks_missing_backfill_turbo_summary.txt
//
// Strategy:
//   1) Collect unresolved symbols only (has_rank == 0; fallback: missing_rank reason)
//      and focus on rank-eligible common-equity-core candidates.
//   2) Batch quote-feed JSON calls
//   3) Run primary wave via http.batch (concurrency=120)
//   4) Retry failed batches with lower concurrency
// ============================================================================

@legal(basis: .public_data, purpose: "backfill missing zacks rank values using quote-feed JSON")
fn main() {
    print("=== Zacks Missing Backfill Turbo ===")
    print("[1/5] Reading zacks_mega_sheet.csv ...")

    let raw = fs.read_file("zacks_mega_sheet.csv")
    let lines = raw.split("\n")

    var missing_symbols = ["__init__"]
    var total_rows = 0
    var unresolved_rows = 0
    var unresolved_rows_rank_eligible = 0
    var unresolved_rows_rank_ineligible = 0
    var resolved_rows = 0
    var unresolved_rows_missing_symbol = 0
    var unresolved_rows_with_reason = 0
    var unresolved_rows_without_reason = 0
    var idx_symbol = -1
    var idx_has_rank = -1
    var idx_type = -1
    var idx_rank_reason = -1

    // Header-aware parsing so column order can evolve with canonical schema.
    var i = 0
    for line in lines {
        let row = line.trim()
        if row.len == 0 { continue }

        // Parse header row.
        if i == 0 {
            let header_clean = row.replace("\"", "")
            let header_parts = header_clean.split(",")
            var h = 0
            while h < header_parts.len {
                let column_name = header_parts[h].trim().to_lowercase()
                if column_name == "symbol" || column_name == "ticker" {
                    idx_symbol = h
                }
                if column_name == "has_rank" {
                    idx_has_rank = h
                }
                if column_name == "type" || column_name == "asset_type" || column_name == "security_type" || column_name == "ticker_type" {
                    idx_type = h
                }
                if column_name == "rank_reason" || column_name == "missing_rank_reason" || column_name == "reason" {
                    idx_rank_reason = h
                }
                h = h + 1
            }
            i = i + 1
            continue
        }
        i = i + 1
        total_rows = total_rows + 1

        // Sheet is quote-wrapped from Export-Csv; normalize quickly.
        let clean = row.replace("\"", "")
        let parts = clean.split(",")
        if parts.len == 0 { continue }

        let sym = if idx_symbol >= 0 && idx_symbol < parts.len { parts[idx_symbol].trim() } else { parts[0].trim() }
        let has_rank = if idx_has_rank >= 0 && idx_has_rank < parts.len { parts[idx_has_rank].trim() } else { "" }
        let sym_type = if idx_type >= 0 && idx_type < parts.len { parts[idx_type].trim().to_lowercase() } else { "" }
        let rank_reason = if idx_rank_reason >= 0 && idx_rank_reason < parts.len { parts[idx_rank_reason].trim() } else { "" }
        let rank_reason_l = rank_reason.to_lowercase()

        var is_unresolved = false
        if idx_has_rank >= 0 {
            is_unresolved = has_rank == "0"
        } else if idx_rank_reason >= 0 {
            is_unresolved = rank_reason_l.contains("missing_rank")
        }

        if is_unresolved {
            unresolved_rows = unresolved_rows + 1
            if rank_reason.len > 0 {
                unresolved_rows_with_reason = unresolved_rows_with_reason + 1
            } else {
                unresolved_rows_without_reason = unresolved_rows_without_reason + 1
            }

            if sym.len == 0 {
                unresolved_rows_missing_symbol = unresolved_rows_missing_symbol + 1
                continue
            }

            // Keep backfill focused on rank-eligible common-equity-core symbols.
            // Exclude clearly non-rankable classes (ETF/fund/index/crypto/bond),
            // and symbols with special-format tokens.
            var is_rank_eligible = true
            if sym_type == "etf" || sym_type == "mutual_fund" || sym_type == "fund" || sym_type == "index" || sym_type == "crypto" || sym_type == "bond" {
                is_rank_eligible = false
            }
            if sym.len > 4 {
                is_rank_eligible = false
            }
            if sym.contains(".") || sym.contains("/") || sym.contains("\\") || sym.contains("-") {
                is_rank_eligible = false
            }

            if !is_rank_eligible {
                unresolved_rows_rank_ineligible = unresolved_rows_rank_ineligible + 1
                continue
            }

            unresolved_rows_rank_eligible = unresolved_rows_rank_eligible + 1

            // De-dupe while preserving insertion order.
            if !missing_symbols.contains(sym) {
                missing_symbols = missing_symbols.push(sym)
            }
        } else {
            resolved_rows = resolved_rows + 1
        }
    }

    missing_symbols = missing_symbols.slice(1, missing_symbols.len)
    print("[1/5] Rows scanned: " + total_rows.to_string())
    print("[1/5] Unresolved rows: " + unresolved_rows.to_string())
    print("[1/5] Resolved rows skipped: " + resolved_rows.to_string())
    print("[1/5] Target unresolved symbols: " + missing_symbols.len.to_string())

    print("[2/5] Building batch URLs ...")
    var batch_urls = ["__init__"]
    let batch_size = 100
    var s = 0
    while s < missing_symbols.len {
        var group = ["__init__"]
        var j = 0
        while j < batch_size {
            if (s + j) >= missing_symbols.len { break }
            group = group.push(missing_symbols[s + j])
            j = j + 1
        }
        group = group.slice(1, group.len)
        let url = "https://quote-feed.zacks.com/index.php?t=" + group.join(",")
        batch_urls = batch_urls.push(url)
        s = s + batch_size
    }
    batch_urls = batch_urls.slice(1, batch_urls.len)
    print("[2/5] Batch count: " + batch_urls.len.to_string())

    print("[3/5] Turbo fetch wave #1 (concurrency=120) ...")
    let wave1 = http.batch(batch_urls, 120)

    var retry_urls = ["__init__"]
    let capture_timestamp = time.now().to_string()
    var rows = ["symbol,zacks_rank,zacks_rank_text,price,change,change_pct,volume,market_cap,pe_ratio,type,has_rank,source,timestamp,route,confidence,rank_reason"]
    var ok_batches = 0
    var fail_batches = 0
    var parsed_symbols = 0
    var parsed_with_rank = 0

    for r in wave1 {
        if r.status != 200 {
            retry_urls = retry_urls.push(r.url)
            fail_batches = fail_batches + 1
            continue
        }

        let p = r.body.parse_json()
        if p.is_err() {
            retry_urls = retry_urls.push(r.url)
            fail_batches = fail_batches + 1
            continue
        }

        ok_batches = ok_batches + 1
        let obj = p.unwrap()
        let keys = obj.keys()
        for sym in keys {
            let d = obj.get(sym)
            if d == nil { continue }

            let rank = d.get("zacks_rank")
            let rank_text = d.get("zacks_rank_text")
            let price = d.get("last")
            let change = d.get("change")
            let change_p = d.get("change_pct")
            let vol = d.get("volume")
            let mcap = d.get("market_cap")
            let pe = d.get("pe_ratio")
            let ticker_type = d.get("ticker_type")

            var sym_type = "stock"
            if ticker_type == "E" { sym_type = "etf" }
            if ticker_type == "M" { sym_type = "mutual_fund" }

            let rank_str = if rank != nil { rank } else { "" }
            let rank_text_str = if rank_text != nil { rank_text } else { "" }
            let price_str = if price != nil { price } else { "" }
            let change_str = if change != nil { change } else { "" }
            let changep_str = if change_p != nil { change_p } else { "" }
            let vol_str = if vol != nil { vol } else { "" }
            let mcap_str = if mcap != nil { mcap } else { "" }
            let pe_str = if pe != nil { pe } else { "" }
            let has_rank_str = if rank_str != "" { "1" } else { "0" }
            let confidence_str = if has_rank_str == "1" { "0.9" } else { "0.4" }
            let rank_reason_str = if has_rank_str == "1" { "filled_from_backfill" } else { "missing_rank_from_backfill_response" }

            if has_rank_str == "1" {
                parsed_with_rank = parsed_with_rank + 1
            }
            parsed_symbols = parsed_symbols + 1

            let line = sym + "," + rank_str + "," + rank_text_str + "," + price_str + "," + change_str + "," + changep_str + "," + vol_str + "," + mcap_str + "," + pe_str + "," + sym_type + "," + has_rank_str + ",zacks_missing_backfill_turbo," + capture_timestamp + ",zacks_quote_feed_json," + confidence_str + "," + rank_reason_str
            rows = rows.push(line)
        }
    }

    retry_urls = retry_urls.slice(1, retry_urls.len)
    print("[3/5] Wave #1 ok batches: " + ok_batches.to_string() + " fail batches: " + fail_batches.to_string())

    print("[4/5] Retry wave #2 (concurrency=60) on failed batches ...")
    var retry2_ok = 0
    var retry2_fail = 0
    if retry_urls.len > 0 {
        let wave2 = http.batch(retry_urls, 60)
        for r2 in wave2 {
            if r2.status != 200 {
                retry2_fail = retry2_fail + 1
                continue
            }

            let p2 = r2.body.parse_json()
            if p2.is_err() {
                retry2_fail = retry2_fail + 1
                continue
            }

            retry2_ok = retry2_ok + 1
            let obj2 = p2.unwrap()
            let keys2 = obj2.keys()
            for sym2 in keys2 {
                let d2 = obj2.get(sym2)
                if d2 == nil { continue }

                let rank2 = d2.get("zacks_rank")
                let rank_text2 = d2.get("zacks_rank_text")
                let price2 = d2.get("last")
                let change2 = d2.get("change")
                let change_p2 = d2.get("change_pct")
                let vol2 = d2.get("volume")
                let mcap2 = d2.get("market_cap")
                let pe2 = d2.get("pe_ratio")
                let ticker_type2 = d2.get("ticker_type")

                var sym_type2 = "stock"
                if ticker_type2 == "E" { sym_type2 = "etf" }
                if ticker_type2 == "M" { sym_type2 = "mutual_fund" }

                let rank2_str = if rank2 != nil { rank2 } else { "" }
                let rank2_text_str = if rank_text2 != nil { rank_text2 } else { "" }
                let price2_str = if price2 != nil { price2 } else { "" }
                let change2_str = if change2 != nil { change2 } else { "" }
                let changep2_str = if change_p2 != nil { change_p2 } else { "" }
                let vol2_str = if vol2 != nil { vol2 } else { "" }
                let mcap2_str = if mcap2 != nil { mcap2 } else { "" }
                let pe2_str = if pe2 != nil { pe2 } else { "" }
                let has_rank2_str = if rank2_str != "" { "1" } else { "0" }
                let confidence2_str = if has_rank2_str == "1" { "0.9" } else { "0.4" }
                let rank_reason2_str = if has_rank2_str == "1" { "filled_from_backfill" } else { "missing_rank_from_backfill_response" }

                if has_rank2_str == "1" {
                    parsed_with_rank = parsed_with_rank + 1
                }
                parsed_symbols = parsed_symbols + 1

                let line2 = sym2 + "," + rank2_str + "," + rank2_text_str + "," + price2_str + "," + change2_str + "," + changep2_str + "," + vol2_str + "," + mcap2_str + "," + pe2_str + "," + sym_type2 + "," + has_rank2_str + ",zacks_missing_backfill_turbo," + capture_timestamp + ",zacks_quote_feed_json," + confidence2_str + "," + rank_reason2_str
                rows = rows.push(line2)
            }
        }
    }
    print("[4/5] Retry wave #2 ok: " + retry2_ok.to_string() + " fail: " + retry2_fail.to_string())

    print("[5/5] Writing backfill outputs ...")
    write_file("zacks_missing_backfill_turbo.csv", rows.join("\n"))

    let parsed_without_rank = parsed_symbols - parsed_with_rank
    var target_sample = missing_symbols
    if target_sample.len > 20 {
        target_sample = target_sample.slice(0, 20)
    }

    var summary = ["__init__"]
    summary = summary.push("target_scope=unresolved_symbols_only")
    summary = summary.push("target_filter=has_rank_eq_0_or_missing_rank_reason")
    summary = summary.push("header_symbol_index=" + idx_symbol.to_string())
    summary = summary.push("header_has_rank_index=" + idx_has_rank.to_string())
    summary = summary.push("header_type_index=" + idx_type.to_string())
    summary = summary.push("header_rank_reason_index=" + idx_rank_reason.to_string())
    summary = summary.push("input_rows=" + total_rows.to_string())
    summary = summary.push("unresolved_rows_detected=" + unresolved_rows.to_string())
    summary = summary.push("unresolved_rows_rank_eligible=" + unresolved_rows_rank_eligible.to_string())
    summary = summary.push("unresolved_rows_rank_ineligible_skipped=" + unresolved_rows_rank_ineligible.to_string())
    summary = summary.push("resolved_rows_skipped=" + resolved_rows.to_string())
    summary = summary.push("unresolved_rows_missing_symbol=" + unresolved_rows_missing_symbol.to_string())
    summary = summary.push("unresolved_rows_with_reason=" + unresolved_rows_with_reason.to_string())
    summary = summary.push("unresolved_rows_without_reason=" + unresolved_rows_without_reason.to_string())
    summary = summary.push("missing_symbols=" + missing_symbols.len.to_string())
    summary = summary.push("targeted_unresolved_symbols=" + missing_symbols.len.to_string())
    summary = summary.push("targeted_symbols_sample=" + target_sample.join("|"))
    summary = summary.push("batch_urls=" + batch_urls.len.to_string())
    summary = summary.push("wave1_ok_batches=" + ok_batches.to_string())
    summary = summary.push("wave1_fail_batches=" + fail_batches.to_string())
    summary = summary.push("wave2_ok_batches=" + retry2_ok.to_string())
    summary = summary.push("wave2_fail_batches=" + retry2_fail.to_string())
    summary = summary.push("parsed_symbols_rows=" + parsed_symbols.to_string())
    summary = summary.push("parsed_rows_with_rank=" + parsed_with_rank.to_string())
    summary = summary.push("parsed_rows_without_rank=" + parsed_without_rank.to_string())
    summary = summary.slice(1, summary.len)
    write_file("zacks_missing_backfill_turbo_summary.txt", summary.join("\n"))

    print("")
    print("=== DONE ===")
    print("Backfill CSV: zacks_missing_backfill_turbo.csv")
    print("Summary:      zacks_missing_backfill_turbo_summary.txt")
}
