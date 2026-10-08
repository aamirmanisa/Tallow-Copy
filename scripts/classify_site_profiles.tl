@legal(
    basis: .public_data,
    purpose: "deterministic S0-S4 and T1-T4 classification for profiled domains",
    personal_data: false,
    jurisdiction: [.us],
    robots_txt: .respect,
    rate_limit: 5.per_second
)
fn main() {
    print("=== Classify Site Profiles ===")

    let in_env = env.get("CLASSIFY_INPUT_CSV")
    let out_env = env.get("CLASSIFY_OUTPUT_CSV")
    let summary_env = env.get("CLASSIFY_OUTPUT_SUMMARY")

    var input_csv = "site_profiles.csv"
    var output_csv = "site_profiles_classified.csv"
    var output_summary = "site_profiles_classified_summary.txt"

    if in_env != nil {
        let v = in_env.trim()
        if v != "" {
            input_csv = v
        }
    }
    if out_env != nil {
        let v = out_env.trim()
        if v != "" {
            output_csv = v
        }
    }
    if summary_env != nil {
        let v = summary_env.trim()
        if v != "" {
            output_summary = v
        }
    }

    if !fs.exists(input_csv) {
        write_file(output_csv, "")
        write_file(output_summary, "status=fail\nreason=input_missing\ninput_csv=" + input_csv + "\n")
        print("input missing: " + input_csv)
        return
    }

    let raw = fs.read_file(input_csv)
    let lines = raw.split("\n")
    if lines.len <= 1 {
        write_file(output_csv, "")
        write_file(output_summary, "status=fail\nreason=input_empty\ninput_csv=" + input_csv + "\n")
        print("input has no data rows")
        return
    }

    let header = lines[0].replace("\"", "")
    let cols = header.split(",")

    var idx_domain = -1
    var idx_final_url = -1
    var idx_http_status = -1
    var idx_status_pattern = -1
    var idx_robots_present = -1
    var idx_sitemap_present = -1
    var idx_jsonld_count = -1
    var idx_og_present = -1
    var idx_js_heavy = -1
    var idx_auth_hint = -1
    var idx_api_hint = -1
    var idx_response_time = -1
    var idx_last_profiled = -1
    var idx_notes = -1

    var h = 0
    for c in cols {
        let n = c.trim().to_lowercase()
        if n == "domain" { idx_domain = h }
        if n == "final_url" { idx_final_url = h }
        if n == "http_status" { idx_http_status = h }
        if n == "status_pattern" { idx_status_pattern = h }
        if n == "robots_present" { idx_robots_present = h }
        if n == "sitemap_present" { idx_sitemap_present = h }
        if n == "jsonld_count" { idx_jsonld_count = h }
        if n == "og_present" { idx_og_present = h }
        if n == "js_heavy_hint" { idx_js_heavy = h }
        if n == "auth_required_hint" { idx_auth_hint = h }
        if n == "api_hint" { idx_api_hint = h }
        if n == "response_time_ms" { idx_response_time = h }
        if n == "last_profiled_at" { idx_last_profiled = h }
        if n == "notes" { idx_notes = h }
        h = h + 1
    }

    var rows_out = [
        "domain,final_url,http_status,status_pattern,robots_present,sitemap_present,jsonld_count,og_present,js_heavy_hint,auth_required_hint,api_hint,response_time_ms,last_profiled_at,notes,site_class,confidence,recommended_transport,risk_score,rule_notes"
    ]

    var processed = 0
    var s0 = 0
    var s1 = 0
    var s2 = 0
    var s3 = 0
    var s4 = 0
    var t1 = 0
    var t2 = 0
    var t3 = 0
    var t4 = 0

    var i = 1
    while i < lines.len {
        let line = lines[i].trim()
        i = i + 1
        if line == "" { continue }

        let clean = line.replace("\"", "")
        let parts = clean.split(",")

        var domain = ""
        var final_url = ""
        var http_status = "0"
        var status_pattern = ""
        var robots_raw = "false"
        var sitemap_raw = "false"
        var jsonld_raw = "0"
        var og_raw = "false"
        var js_raw = "false"
        var auth_raw = "false"
        var api_raw = "false"
        var response_time_ms = ""
        var last_profiled_at = ""
        var notes = ""

        if idx_domain >= 0 && idx_domain < parts.len { domain = parts[idx_domain].trim() }
        if idx_final_url >= 0 && idx_final_url < parts.len { final_url = parts[idx_final_url].trim() }
        if idx_http_status >= 0 && idx_http_status < parts.len { http_status = parts[idx_http_status].trim() }
        if idx_status_pattern >= 0 && idx_status_pattern < parts.len { status_pattern = parts[idx_status_pattern].trim() }
        if idx_robots_present >= 0 && idx_robots_present < parts.len { robots_raw = parts[idx_robots_present].trim() }
        if idx_sitemap_present >= 0 && idx_sitemap_present < parts.len { sitemap_raw = parts[idx_sitemap_present].trim() }
        if idx_jsonld_count >= 0 && idx_jsonld_count < parts.len { jsonld_raw = parts[idx_jsonld_count].trim() }
        if idx_og_present >= 0 && idx_og_present < parts.len { og_raw = parts[idx_og_present].trim() }
        if idx_js_heavy >= 0 && idx_js_heavy < parts.len { js_raw = parts[idx_js_heavy].trim() }
        if idx_auth_hint >= 0 && idx_auth_hint < parts.len { auth_raw = parts[idx_auth_hint].trim() }
        if idx_api_hint >= 0 && idx_api_hint < parts.len { api_raw = parts[idx_api_hint].trim() }
        if idx_response_time >= 0 && idx_response_time < parts.len { response_time_ms = parts[idx_response_time].trim() }
        if idx_last_profiled >= 0 && idx_last_profiled < parts.len { last_profiled_at = parts[idx_last_profiled].trim() }
        if idx_notes >= 0 && idx_notes < parts.len { notes = parts[idx_notes].trim() }

        let robots_l = robots_raw.to_lowercase()
        let sitemap_l = sitemap_raw.to_lowercase()
        let og_l = og_raw.to_lowercase()
        let js_l = js_raw.to_lowercase()
        let auth_l = auth_raw.to_lowercase()
        let api_l = api_raw.to_lowercase()

        var robots_present = false
        var sitemap_present = false
        var og_present = false
        var js_heavy = false
        var auth_required = false
        var api_hint = false

        if robots_l == "true" || robots_l == "1" || robots_l == "yes" || robots_l == "y" { robots_present = true }
        if sitemap_l == "true" || sitemap_l == "1" || sitemap_l == "yes" || sitemap_l == "y" { sitemap_present = true }
        if og_l == "true" || og_l == "1" || og_l == "yes" || og_l == "y" { og_present = true }
        if js_l == "true" || js_l == "1" || js_l == "yes" || js_l == "y" { js_heavy = true }
        if auth_l == "true" || auth_l == "1" || auth_l == "yes" || auth_l == "y" { auth_required = true }
        if api_l == "true" || api_l == "1" || api_l == "yes" || api_l == "y" { api_hint = true }

        let robots_text = if robots_present { "true" } else { "false" }
        let sitemap_text = if sitemap_present { "true" } else { "false" }
        let og_text = if og_present { "true" } else { "false" }
        let js_text = if js_heavy { "true" } else { "false" }
        let auth_text = if auth_required { "true" } else { "false" }
        let api_text = if api_hint { "true" } else { "false" }

        if status_pattern == "" {
            if http_status.starts_with("2") { status_pattern = "2xx" }
            else if http_status.starts_with("3") { status_pattern = "3xx" }
            else if http_status.starts_with("4") { status_pattern = "4xx" }
            else if http_status.starts_with("5") { status_pattern = "5xx" }
            else { status_pattern = "other" }
        }

        var risk = 0
        var rule_notes = ""

        if http_status == "401" || http_status == "403" {
            risk = risk + 45
            rule_notes = rule_notes + "blocked_or_auth_http_status|"
        } else if http_status == "404" || http_status == "410" {
            risk = risk + 50
            rule_notes = rule_notes + "missing_or_gone|"
        } else if http_status.starts_with("5") {
            risk = risk + 40
            rule_notes = rule_notes + "server_error|"
        } else if http_status.starts_with("3") {
            risk = risk + 5
            rule_notes = rule_notes + "redirected|"
        }

        if auth_required {
            risk = risk + 30
            rule_notes = rule_notes + "auth_required_hint|"
        }
        if api_hint {
            risk = risk + 12
            rule_notes = rule_notes + "api_hint|"
        }
        if js_heavy {
            risk = risk + 18
            rule_notes = rule_notes + "js_heavy_hint|"
        }
        if !robots_present {
            risk = risk + 4
            rule_notes = rule_notes + "robots_missing|"
        } else {
            risk = risk - 1
        }
        if sitemap_present {
            risk = risk - 2
        }

        if jsonld_raw != "" && jsonld_raw != "0" {
            risk = risk - 2
            rule_notes = rule_notes + "jsonld_present|"
        }
        if jsonld_raw == "5" || jsonld_raw == "6" || jsonld_raw == "7" || jsonld_raw == "8" || jsonld_raw == "9" || jsonld_raw == "10" {
            risk = risk - 3
            rule_notes = rule_notes + "rich_jsonld|"
        }
        if og_present {
            risk = risk - 2
            rule_notes = rule_notes + "open_graph_present|"
        }

        if response_time_ms != "" {
            if response_time_ms.starts_with("5") || response_time_ms.starts_with("6") || response_time_ms.starts_with("7") || response_time_ms.starts_with("8") || response_time_ms.starts_with("9") {
                risk = risk + 10
                rule_notes = rule_notes + "slow_response|"
            } else if response_time_ms.starts_with("2") || response_time_ms.starts_with("3") || response_time_ms.starts_with("4") {
                risk = risk + 6
                rule_notes = rule_notes + "moderate_response|"
            }
        }

        if risk < 0 { risk = 0 }
        if risk > 100 { risk = 100 }

        var site_class = "S0"
        if http_status == "401" || http_status == "403" || auth_required || http_status == "404" || http_status == "410" || http_status.starts_with("5") {
            site_class = "S4"
        } else if api_hint && risk >= 20 {
            site_class = "S4"
        } else if js_heavy || risk >= 45 {
            site_class = "S3"
        } else if risk >= 25 {
            site_class = "S2"
        } else if risk >= 10 {
            site_class = "S1"
        } else {
            site_class = "S0"
        }

        var transport = "T1"
        if http_status == "401" || http_status == "403" || auth_required || api_hint || http_status == "404" || http_status == "410" || http_status.starts_with("5") {
            transport = "T4"
        } else if js_heavy || risk >= 45 {
            transport = "T3"
        } else if risk >= 15 {
            transport = "T2"
        } else {
            transport = "T1"
        }

        var confidence = 0.55
        if domain != "" { confidence = confidence + 0.05 }
        if http_status != "" && http_status != "0" { confidence = confidence + 0.05 }
        if idx_robots_present >= 0 { confidence = confidence + 0.04 }
        if idx_sitemap_present >= 0 { confidence = confidence + 0.04 }
        if idx_jsonld_count >= 0 { confidence = confidence + 0.04 }
        if idx_og_present >= 0 { confidence = confidence + 0.04 }
        if idx_js_heavy >= 0 { confidence = confidence + 0.05 }
        if idx_auth_hint >= 0 { confidence = confidence + 0.05 }
        if idx_api_hint >= 0 { confidence = confidence + 0.05 }
        if idx_response_time >= 0 { confidence = confidence + 0.05 }
        if idx_last_profiled >= 0 { confidence = confidence + 0.03 }
        if confidence > 0.99 { confidence = 0.99 }

        if site_class == "S0" { s0 = s0 + 1 }
        if site_class == "S1" { s1 = s1 + 1 }
        if site_class == "S2" { s2 = s2 + 1 }
        if site_class == "S3" { s3 = s3 + 1 }
        if site_class == "S4" { s4 = s4 + 1 }

        if transport == "T1" { t1 = t1 + 1 }
        if transport == "T2" { t2 = t2 + 1 }
        if transport == "T3" { t3 = t3 + 1 }
        if transport == "T4" { t4 = t4 + 1 }

        if rule_notes.ends_with("|") {
            rule_notes = rule_notes.slice(0, rule_notes.len - 1)
        }
        if rule_notes == "" {
            rule_notes = "none"
        }

        let out_line = domain + "," +
            final_url + "," +
            http_status + "," +
            status_pattern + "," +
            robots_text + "," +
            sitemap_text + "," +
            jsonld_raw + "," +
            og_text + "," +
            js_text + "," +
            auth_text + "," +
            api_text + "," +
            response_time_ms + "," +
            last_profiled_at + "," +
            notes + "," +
            site_class + "," +
            confidence.to_string() + "," +
            transport + "," +
            risk.to_string() + "," +
            rule_notes

        rows_out = rows_out.push(out_line)
        processed = processed + 1
    }

    write_file(output_csv, rows_out.join("\n"))

    var summary = ["__init__"]
    summary = summary.push("status=ok")
    summary = summary.push("input_csv=" + input_csv)
    summary = summary.push("output_csv=" + output_csv)
    summary = summary.push("processed_rows=" + processed.to_string())
    summary = summary.push("class_s0=" + s0.to_string())
    summary = summary.push("class_s1=" + s1.to_string())
    summary = summary.push("class_s2=" + s2.to_string())
    summary = summary.push("class_s3=" + s3.to_string())
    summary = summary.push("class_s4=" + s4.to_string())
    summary = summary.push("transport_t1=" + t1.to_string())
    summary = summary.push("transport_t2=" + t2.to_string())
    summary = summary.push("transport_t3=" + t3.to_string())
    summary = summary.push("transport_t4=" + t4.to_string())
    summary = summary.push("generated_utc_ms=" + time.now().to_string())
    summary = summary.slice(1, summary.len)
    write_file(output_summary, summary.join("\n"))

    print("processed_rows=" + processed.to_string())
    print("output_csv=" + output_csv)
    print("output_summary=" + output_summary)
}
