// ============================================================================
// Zacks Mega Dump - 30k+ stocks, ETFs, mutual funds + Zacks Rank -> CSV
// ============================================================================
// Uses Zacks quote-feed JSON endpoint: https://quote-feed.zacks.com/index.php?t=
// Output:
//   zacks_mega_dump.csv
//   zacks_mega_dump_partial.csv
//   zacks_mega_dump_progress.txt
//
// Run:
//   tallow run scripts/zacks_mega_dump.tl
// ============================================================================

@legal(basis: .public_data, purpose: "public market data aggregation for personal research")
fn main() {
    print("=== Zacks Mega Dump ===")
    print("[1/6] Fetching source symbol directories...")

    let nasdaq_resp = fetch("https://www.nasdaqtrader.com/dynamic/SymDir/nasdaqlisted.txt")
    let other_resp  = fetch("https://www.nasdaqtrader.com/dynamic/SymDir/otherlisted.txt")
    let sec_mf_resp = fetch("https://www.sec.gov/files/company_tickers_mf.json")

    print("[2/6] Parsing symbols...")

    var stocks = ["__init__"]
    var etfs = ["__init__"]
    var mutual_funds = ["__init__"]

    // Parse nasdaqlisted.txt columns:
    // Symbol|Security Name|Market Category|Test Issue|Financial Status|Round Lot Size|ETF|NextShares
    let nasdaq_lines = nasdaq_resp.body.split("\n")
    for line in nasdaq_lines {
        if line.contains("File Creation Time") { continue }
        if line.len < 3 { continue }
        let parts = line.split("|")
        if parts.len < 7 { continue }

        let sym = parts[0].trim()
        if sym == "Symbol" { continue }
        if sym.len == 0 { continue }
        if sym.len > 5 { continue }
        if sym.contains("^") { continue }
        if sym.contains("$") { continue }

        let test_flag = parts[3].trim()
        if test_flag == "Y" { continue }

        let etf_flag = parts[6].trim()
        if etf_flag == "Y" {
            etfs = etfs.push(sym)
        } else {
            stocks = stocks.push(sym)
        }
    }

    // Parse otherlisted.txt columns:
    // ACT Symbol|Security Name|Exchange|CQS Symbol|ETF|Round Lot Size|Test Issue|NASDAQ Symbol
    let other_lines = other_resp.body.split("\n")
    for line in other_lines {
        if line.contains("File Creation Time") { continue }
        if line.len < 3 { continue }
        let parts = line.split("|")
        if parts.len < 7 { continue }

        let sym = parts[0].trim()
        if sym == "ACT Symbol" { continue }
        if sym.len == 0 { continue }
        if sym.len > 5 { continue }
        if sym.contains("^") { continue }
        if sym.contains("$") { continue }

        let test_flag = parts[6].trim()
        if test_flag == "Y" { continue }

        let etf_flag = parts[4].trim()
        if etf_flag == "Y" {
            etfs = etfs.push(sym)
        } else {
            stocks = stocks.push(sym)
        }
    }

    // Parse SEC mutual fund tickers JSON:
    // {"0":{"cik_str":...,"ticker":"VTSAX","title":"..."}, ...}
    if sec_mf_resp.status == 200 {
        let sec_parse = sec_mf_resp.body.parse_json()
        if sec_parse.is_err() {
            print("  SEC MF JSON parse failed")
        } else {
            let sec_obj = sec_parse.unwrap()
            let sec_keys = sec_obj.keys()
            for k in sec_keys {
                let row = sec_obj.get(k)
                if row == nil { continue }
                let t = row.get("ticker")
                if t == nil { continue }

                let sym = t.trim()
                if sym.len == 0 { continue }
                if sym.len > 5 { continue }
                if sym.contains("^") { continue }
                if sym.contains("$") { continue }
                if sym.contains("/") { continue }
                if sym.contains("\\") { continue }

                mutual_funds = mutual_funds.push(sym)
            }
        }
    } else {
        print("  SEC MF fetch failed status: " + sec_mf_resp.status.to_string())
    }

    stocks = stocks.slice(1, stocks.len)
    etfs = etfs.slice(1, etfs.len)
    mutual_funds = mutual_funds.slice(1, mutual_funds.len)

    let all_symbols = stocks.concat(etfs).concat(mutual_funds)

    print("[2/6] Found " + stocks.len.to_string() + " stocks + " + etfs.len.to_string() + " ETFs + " + mutual_funds.len.to_string() + " mutual funds = " + all_symbols.len.to_string() + " total")

    print("[3/6] Building quote-feed JSON batches...")

    var batch_urls = ["__init__"]
    var i = 0
    let batch_size = 250

    while i < all_symbols.len {
        var batch_syms = ["__init__"]
        var j = 0
        while j < batch_size {
            if (i + j) >= all_symbols.len { break }
            batch_syms = batch_syms.push(all_symbols[i + j])
            j = j + 1
        }

        batch_syms = batch_syms.slice(1, batch_syms.len)
        let joined = batch_syms.join(",")
        let url = "https://quote-feed.zacks.com/index.php?t=" + joined
        batch_urls = batch_urls.push(url)
        i = i + batch_size
    }

    batch_urls = batch_urls.slice(1, batch_urls.len)
    print("[3/6] " + batch_urls.len.to_string() + " batches ready (batch size=" + batch_size.to_string() + ")")

    print("[4/6] Fetching " + batch_urls.len.to_string() + " batches from Zacks JSON endpoint...")

    // Reliable mode: sequential fetch.
    var responses = ["__init__"]
    for url in batch_urls {
        let resp = fetch(url)
        responses = responses.push(resp)
    }
    responses = responses.slice(1, responses.len)

    print("[5/6] Parsing responses and building CSV...")

    var csv_lines = ["symbol,zacks_rank,zacks_rank_text,price,change,change_pct,volume,market_cap,pe_ratio,type"]
    var success_count = 0
    var fail_count = 0
    var resp_idx = 0
    var next_checkpoint = 20

    for resp in responses {
        if resp.status != 200 {
            print("  batch " + resp_idx.to_string() + " failed: status " + resp.status.to_string())
            fail_count = fail_count + 1
            resp_idx = resp_idx + 1
            continue
        }

        let parse_result = resp.body.parse_json()
        if parse_result.is_err() {
            print("  batch " + resp_idx.to_string() + " JSON parse failed")
            fail_count = fail_count + 1
            resp_idx = resp_idx + 1
            continue
        }

        let parsed = parse_result.unwrap()
        let keys_list = parsed.keys()
        resp_idx = resp_idx + 1

        for sym in keys_list {
            let data = parsed.get(sym)
            if data == nil { continue }

            let rank = data.get("zacks_rank")
            let rank_text = data.get("zacks_rank_text")
            let price = data.get("last")
            let change = data.get("change")
            let change_p = data.get("change_pct")
            let vol = data.get("volume")
            let mcap = data.get("market_cap")
            let pe = data.get("pe_ratio")
            let ticker_type = data.get("ticker_type")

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

            let row = sym + "," + rank_str + "," + rank_text_str + "," + price_str + "," + change_str + "," + changep_str + "," + vol_str + "," + mcap_str + "," + pe_str + "," + sym_type
            csv_lines = csv_lines.push(row)
            success_count = success_count + 1
        }

        if resp_idx >= next_checkpoint {
            let partial_csv = csv_lines.join("\n")
            write_file("zacks_mega_dump_partial.csv", partial_csv)

            var progress_lines = ["__init__"]
            progress_lines = progress_lines.push("completed_batches=" + resp_idx.to_string())
            progress_lines = progress_lines.push("total_batches=" + responses.len.to_string())
            progress_lines = progress_lines.push("rows_written=" + csv_lines.len.to_string())
            progress_lines = progress_lines.push("success_symbols=" + success_count.to_string())
            progress_lines = progress_lines.push("failed_batches=" + fail_count.to_string())
            progress_lines = progress_lines.slice(1, progress_lines.len)
            write_file("zacks_mega_dump_progress.txt", progress_lines.join("\n"))

            print("  progress: " + resp_idx.to_string() + "/" + responses.len.to_string() + " batches, rows=" + csv_lines.len.to_string())
            next_checkpoint = next_checkpoint + 20
        }
    }

    print("[6/6] Writing final outputs...")

    let csv_content = csv_lines.join("\n")
    write_file("zacks_mega_dump.csv", csv_content)
    write_file("zacks_mega_dump_partial.csv", csv_content)

    var final_progress = ["__init__"]
    final_progress = final_progress.push("completed_batches=" + responses.len.to_string())
    final_progress = final_progress.push("total_batches=" + responses.len.to_string())
    final_progress = final_progress.push("rows_written=" + csv_lines.len.to_string())
    final_progress = final_progress.push("success_symbols=" + success_count.to_string())
    final_progress = final_progress.push("failed_batches=" + fail_count.to_string())
    final_progress = final_progress.push("done=true")
    final_progress = final_progress.slice(1, final_progress.len)
    write_file("zacks_mega_dump_progress.txt", final_progress.join("\n"))

    print("")
    print("=== DONE ===")
    print("Symbols fetched: " + success_count.to_string())
    print("Batches failed:  " + fail_count.to_string())
    print("Output:          zacks_mega_dump.csv")
    print("Total CSV rows:  " + csv_lines.len.to_string())
}
