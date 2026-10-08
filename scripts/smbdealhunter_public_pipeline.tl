// SMB Deal Hunter public extraction pipeline.
//
// Scope:
//   - public robots.txt and sitemap.xml
//   - public Beehiiv /p/... posts
//   - public Softr item-detail links already exposed in those posts
//
// Boundary:
//   This script does not bypass login, paywalls, Softr controls, Airtable
//   authorization, Turnstile, or private APIs. 401/403 responses are recorded
//   as authorization boundaries.
//
// Outputs:
//   artifacts/smbdealhunter/smbdealhunter_businesses.jsonl
//   artifacts/smbdealhunter/smbdealhunter_posts.jsonl
//   artifacts/smbdealhunter/smbdealhunter_graph.json
//   artifacts/smbdealhunter/smbdealhunter_errors.jsonl
//   artifacts/smbdealhunter/smbdealhunter_run_summary.json
//
// Optional authorized Airtable mode:
//   Set AIRTABLE_API_TOKEN, AIRTABLE_BASE_ID, AIRTABLE_TABLE_ID_OR_NAME.
//   The script then exports records through the official Airtable REST API.

fn find_from(s: String, needle: String, start: i64) -> i64 {
    if needle.len == 0 { return start }
    if start >= s.len { return -1 }
    let local = s.substring(start, s.len).find_index(needle)
    if local < 0 { return -1 }
    start + local
}

fn find_last_between(s: String, needle: String, start: i64, end: i64) -> i64 {
    var last = -1
    var cursor = start
    while cursor < end {
        let p = find_from(s, needle, cursor)
        if p < 0 || p >= end { return last }
        last = p
        cursor = p + needle.len
    }
    last
}

fn between_from(s: String, left: String, right: String, start: i64) -> String {
    let a = find_from(s, left, start)
    if a < 0 { return "" }
    let body_start = a + left.len
    let b = find_from(s, right, body_start)
    if b < 0 { return "" }
    s.substring(body_start, b)
}

fn strip_tags(html: String) -> String {
    var out = ""
    var i = 0
    var in_tag = false
    while i < html.len {
        let c = html.substring(i, i + 1)
        if c == "<" {
            in_tag = true
            out = out + " "
        } else if c == ">" {
            in_tag = false
            out = out + " "
        } else if !in_tag {
            out = out + c
        }
        i = i + 1
    }
    out
        .replace("&nbsp;", " ")
        .replace("&amp;", "&")
        .replace("&quot;", "\"")
        .replace("&#x27;", "'")
        .replace("&#39;", "'")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("\r", " ")
        .replace("\n", " ")
        .replace("\t", " ")
        .trim()
}

fn squeeze(s: String) -> String {
    var out = s
    var last = ""
    while out != last {
        last = out
        out = out.replace("  ", " ")
    }
    out.trim()
}

fn clean_title(html: String) -> String {
    squeeze(strip_tags(between_from(html, "<title>", "</title>", 0)))
}

fn published_at(html: String) -> String {
    between_from(html, "\"datePublished\":\"", "\"", 0)
}

fn record_id_from_url(url: String) -> String {
    let marker = "recordId="
    let p = find_from(url, marker, 0)
    if p < 0 { return "" }
    url.substring(p + marker.len, url.len)
}

fn canonical_detail_url(record_id: String) -> String {
    "https://app.smbdealhunter.xyz/item-detail?recordId=" + record_id
}

fn detail_name(post_html: String, detail_url: String) -> String {
    let pos = find_from(post_html, detail_url, 0)
    if pos < 0 { return "" }
    let a_close = find_from(post_html, ">", pos)
    if a_close < 0 { return "" }
    let a_end = find_from(post_html, "</a>", a_close)
    if a_end < 0 { return "" }
    squeeze(strip_tags(post_html.substring(a_close + 1, a_end)))
}

fn window_around(post_html: String, detail_url: String) -> String {
    var cursor = 0
    while cursor < post_html.len {
        let pos = find_from(post_html, detail_url, cursor)
        if pos < 0 { break }

        var scan_start = 0
        if pos > 10000 { scan_start = pos - 10000 }
        let ask_pos = find_last_between(post_html, "Asking Price:", scan_start, pos)
        if ask_pos >= 0 {
            var start = 0
            if ask_pos > 1200 { start = ask_pos - 1200 }
            var end = pos + 12000
            let next_detail = find_from(post_html, "https://app.smbdealhunter.xyz/item-detail?recordId=", pos + detail_url.len)
            if next_detail > pos && next_detail < end { end = next_detail }
            if end > post_html.len { end = post_html.len }
            return post_html.substring(start, end)
        }

        cursor = pos + detail_url.len
    }

    let fallback_pos = find_from(post_html, detail_url, 0)
    if fallback_pos < 0 { return post_html }
    var fallback_start = 0
    if fallback_pos > 4000 { fallback_start = fallback_pos - 4000 }
    var fallback_end = fallback_pos + 8000
    if fallback_end > post_html.len { fallback_end = post_html.len }
    post_html.substring(fallback_start, fallback_end)
}

fn first_field_between(text: String, label1: String, label2: String, next1: String, next2: String, next3: String, next4: String) -> String {
    var start = find_from(text, label1, 0)
    var label_len = label1.len
    if start < 0 && label2 != "" {
        start = find_from(text, label2, 0)
        label_len = label2.len
    }
    if start < 0 { return "" }

    let body_start = start + label_len
    var end = text.len
    let a = find_from(text, next1, body_start)
    if a >= 0 && a < end { end = a }
    let b = find_from(text, next2, body_start)
    if b >= 0 && b < end { end = b }
    let c = find_from(text, next3, body_start)
    if c >= 0 && c < end { end = c }
    let d = find_from(text, next4, body_start)
    if d >= 0 && d < end { end = d }

    squeeze(strip_tags(text.substring(body_start, end)))
}

fn money_digits(raw: String) -> String {
    var out = ""
    var i = 0
    while i < raw.len {
        let c = raw.substring(i, i + 1)
        if c == "0" || c == "1" || c == "2" || c == "3" || c == "4" || c == "5" || c == "6" || c == "7" || c == "8" || c == "9" {
            out = out + c
        }
        i = i + 1
    }
    out
}

fn money_token(raw: String) -> String {
    var out = ""
    var started = false
    var i = 0
    while i < raw.len {
        let c = raw.substring(i, i + 1)
        if c == "0" || c == "1" || c == "2" || c == "3" || c == "4" || c == "5" || c == "6" || c == "7" || c == "8" || c == "9" || c == "." {
            out = out + c
            started = true
        } else if c == "," {
            started = true
        } else if started {
            return out
        }
        i = i + 1
    }
    out
}

fn scale_decimal_token(token: String, scale: i64, scale_digits: i64) -> String {
    if token == "" { return "" }
    let parts = token.split(".")
    let whole = parts[0].to_int()
    var frac = ""
    if parts.len > 1 { frac = parts[1] }
    while frac.len < scale_digits {
        frac = frac + "0"
    }
    if frac.len > scale_digits {
        frac = frac.substring(0, scale_digits)
    }
    if frac == "" { frac = "0" }
    (whole * scale + frac.to_int()).to_string()
}

fn normalize_money(raw: String) -> String {
    let lowered = raw.to_lowercase()
    if lowered.contains("not disclosed") || lowered.contains("n/a") || lowered.contains("unknown") {
        return ""
    }
    let token = money_token(raw)
    if token == "" { return "" }
    if lowered.contains("million") || lowered.contains("mm") || lowered.contains("m") {
        return scale_decimal_token(token, 1000000, 6)
    }
    if lowered.contains("thousand") || lowered.contains("k") {
        return scale_decimal_token(token, 1000, 3)
    }
    money_digits(raw)
}

fn multiple_string(asking_digits: String, ebitda_digits: String) -> String {
    if asking_digits == "" || ebitda_digits == "" { return "" }
    let asking = asking_digits.to_int()
    let ebitda = ebitda_digits.to_int()
    if ebitda <= 0 { return "" }
    let tenths = (asking * 10) / ebitda
    let whole = tenths / 10
    let frac = tenths - (whole * 10)
    whole.to_string() + "." + frac.to_string()
}

fn jsonl_value(v: String) -> String {
    json.stringify(v)
}

fn requested_smoke_limit(default_limit: i64) -> i64 {
    let env_limit = env.get("SMBDEALHUNTER_SMOKE_LIMIT")
    if !env_limit.is_nil() {
        let trimmed = env_limit.trim()
        if trimmed != "" { return trimmed.to_int() }
    }
    default_limit
}

fn requested_concurrency(default_concurrency: i64) -> i64 {
    let env_concurrency = env.get("SMBDEALHUNTER_CONCURRENCY")
    if !env_concurrency.is_nil() {
        let trimmed = env_concurrency.trim()
        if trimmed != "" { return trimmed.to_int() }
    }
    default_concurrency
}

fn requested_request_delay_ms(default_delay_ms: i64) -> i64 {
    let env_delay = env.get("SMBDEALHUNTER_REQUEST_DELAY_MS")
    if !env_delay.is_nil() {
        let trimmed = env_delay.trim()
        if trimmed != "" { return trimmed.to_int() }
    }
    default_delay_ms
}

fn output_dir() -> String {
    let env_out = env.get("SMBDEALHUNTER_OUTPUT_DIR")
    if !env_out.is_nil() {
        let trimmed = env_out.trim()
        if trimmed != "" { return trimmed }
    }
    "artifacts/smbdealhunter"
}

fn is_retryable_status(status: i64) -> bool {
    status == 0 || status == 429 || status >= 500
}

fn is_auth_boundary(status: i64) -> bool {
    status == 401 || status == 403
}

fn post_candidate(url: String) -> bool {
    url.contains("https://www.smbdealhunter.xyz/p/")
        && (url.contains("/p/new-deals") || url.contains("/p/new-off-market-businesses"))
        && !url.contains("/login")
}

fn public_detail_link(url: String) -> bool {
    url.contains("https://app.smbdealhunter.xyz/item-detail?recordId=")
}

@legal(basis: .public_data, purpose: "fetch public pages for SMB Deal Hunter extraction", personal_data: false, robots_txt: .respect, rate_limit: 1.per_second)
fn batch_get(urls: []String, concurrency: i64, headers: Map<String, String>) -> []Response {
    // Current interpreter exposes http.get but not http.batch. Keep the
    // signature aligned with the batch scripts so this can be swapped back to
    // http.batch(urls, concurrency, headers) when that backend is active.
    var responses = ["__init__"]
    let delay_ms = requested_request_delay_ms(1000)
    var i = 0
    for url in urls {
        let resp = http.get(url, headers)
        responses = responses.push(resp)
        i = i + 1
        if delay_ms > 0 && i < urls.len {
            time.sleep(delay_ms)
        }
    }
    responses.slice(1, responses.len)
}

fn business_object(post_url: String, post_title: String, post_date: String, post_html: String, detail_url: String, crawled_at: String) -> Map<String, String> {
    let record_id = record_id_from_url(detail_url)
    let text = window_around(post_html, detail_url)
    let name = detail_name(post_html, detail_url)

    let industry = first_field_between(text, "Industry:", "", "Location:", "Asking Price:", "Cash Flow/EBITDA:", "EBITDA:")
    let location = first_field_between(text, "Location:", "", "Asking Price:", "Cash Flow/EBITDA:", "EBITDA:", "Revenue:")
    let asking = first_field_between(text, "Asking Price:", "", "Cash Flow/EBITDA:", "EBITDA:", "Revenue:", "Established:")
    let ebitda = first_field_between(text, "Cash Flow/EBITDA:", "EBITDA:", "Revenue:", "Established:", "Year Established:", "Represented by Broker/Intermediary?")
    let revenue = first_field_between(text, "Revenue:", "", "Established:", "Year Established:", "Represented by Broker/Intermediary?", "My 2 Cents:")
    let established = first_field_between(text, "Established:", "Year Established:", "Represented by Broker/Intermediary?", "My 2 Cents:", "Helen's 2 Cents:", "View Listing")
    let broker = first_field_between(text, "Represented by Broker/Intermediary?", "", "My 2 Cents:", "Helen's 2 Cents:", "View Listing", "Source:")
    let commentary = first_field_between(text, "My 2 Cents:", "Helen's 2 Cents:", "View Listing", "Source:", "Want more", "Disclaimer")

    let asking_norm = normalize_money(asking)
    let ebitda_norm = normalize_money(ebitda)
    let revenue_norm = normalize_money(revenue)
    let asking_multiple = multiple_string(asking_norm, ebitda_norm)

    {
        "record_id": record_id,
        "source_post_url": post_url,
        "detail_url": detail_url,
        "post_title": post_title,
        "published_at": post_date,
        "name": name,
        "industry": industry,
        "location": location,
        "asking_price": asking,
        "cash_flow_ebitda": ebitda,
        "revenue": revenue,
        "year_established": established,
        "broker_represented": broker,
        "photo_url": "",
        "date_added": "",
        "commentary": commentary,
        "source_crawled_at": crawled_at,
        "normalized_asking_price_usd": asking_norm,
        "normalized_revenue_usd": revenue_norm,
        "normalized_cash_flow_ebitda_usd": ebitda_norm,
        "asking_price_to_ebitda_multiple": asking_multiple
    }
}

fn public_record_for_id(public_business_lines: []String, record_id: String) -> String {
    let marker = "\"record_id\":" + json.stringify(record_id)
    for line in public_business_lines {
        if line.contains(marker) { return line }
    }
    ""
}

@legal(basis: .contract, purpose: "export records through the official Airtable REST API when credentials are explicitly provided", personal_data: false, robots_txt: .not_applicable)
fn airtable_export(out_dir: String, crawled_at: String, public_business_lines: []String) -> Map<String, String> {
    let token = env.get("AIRTABLE_API_TOKEN")
    let base_id = env.get("AIRTABLE_BASE_ID")
    let table_name = env.get("AIRTABLE_TABLE_ID_OR_NAME")

    if token.is_nil() || base_id.is_nil() || table_name.is_nil() {
        return {
            "enabled": "false",
            "records": "0",
            "output": "",
            "merged_output": "",
            "reason": "AIRTABLE_API_TOKEN, AIRTABLE_BASE_ID, or AIRTABLE_TABLE_ID_OR_NAME missing"
        }
    }

    let headers = {
        "Authorization": "Bearer " + token,
        "Accept": "application/json"
    }

    var offset = ""
    var done = false
    var lines = ["__init__"]
    var merged_lines = ["__init__"]
    var records_count = 0
    var page_count = 0

    while !done {
        var api_url = "https://api.airtable.com/v0/" + base_id + "/" + url.encode(table_name) + "?pageSize=100"
        if offset != "" {
            api_url = api_url + "&offset=" + url.encode(offset)
        }

        let resp = http.get(api_url, headers)
        if resp.status == 401 || resp.status == 403 {
            lines = lines.push(json.stringify({
                "type": "auth_boundary",
                "status": resp.status,
                "url": api_url,
                "crawled_at": crawled_at
            }))
            done = true
            continue
        }
        if resp.status != 200 {
            lines = lines.push(json.stringify({
                "type": "airtable_error",
                "status": resp.status,
                "url": api_url,
                "body_len": resp.body.len(),
                "crawled_at": crawled_at
            }))
            done = true
            continue
        }

        let parsed_result = resp.body.parse_json()
        if parsed_result.is_err() {
            lines = lines.push(json.stringify({
                "type": "airtable_parse_error",
                "status": resp.status,
                "url": api_url,
                "body_len": resp.body.len(),
                "crawled_at": crawled_at
            }))
            done = true
            continue
        }

        let parsed = parsed_result.unwrap()
        let records = parsed.get("records")
        if !records.is_nil() {
            for record in records {
                lines = lines.push(json.stringify(record))
                let airtable_id = record.get("id")
                if !airtable_id.is_nil() {
                    let public_line = public_record_for_id(public_business_lines, airtable_id)
                    merged_lines = merged_lines.push(json.stringify({
                        "record_id": airtable_id,
                        "airtable": record,
                        "public_business_json": public_line,
                        "merged_at": crawled_at
                    }))
                }
                records_count = records_count + 1
            }
        } else {
            done = true
            continue
        }

        let next_offset = parsed.get("offset")
        if !next_offset.is_nil() { offset = next_offset } else { done = true }
        page_count = page_count + 1
    }

    lines = lines.slice(1, lines.len)
    merged_lines = merged_lines.slice(1, merged_lines.len)
    let output_path = out_dir + "/smbdealhunter_airtable_authorized.jsonl"
    let merged_output_path = out_dir + "/smbdealhunter_merged_authorized.jsonl"
    write_file(output_path, lines.join("\n"))
    write_file(merged_output_path, merged_lines.join("\n"))

    {
        "enabled": "true",
        "records": records_count.to_string(),
        "pages": page_count.to_string(),
        "output": output_path,
        "merged_output": merged_output_path,
        "reason": "official Airtable REST API export completed and merged by Airtable record id"
    }
}

@legal(
    basis: .public_data,
    purpose: "collect public SMB Deal Hunter business records into JSONL and GraphJSON",
    personal_data: false,
    robots_txt: .respect,
    rate_limit: 1.per_second
)
fn main() {
    print("=== SMB Deal Hunter Public Pipeline ===")

    let started_ns = time.monotonic()
    let crawled_at = time.now().to_string()
    let out_dir = output_dir()
    fs.mkdir(out_dir)

    let post_concurrency = requested_concurrency(3)
    let detail_concurrency = 2
    let smoke_limit = requested_smoke_limit(0)

    let headers = {
        "Accept": "text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8",
        "User-Agent": "Tallow-Crawler/0.4 (+public-data SMB Deal Hunter export)"
    }

    var errors = ["__init__"]
    var requested_urls = ["__init__"]

    print("[1/7] Fetching robots and sitemap")
    let initial_urls = [
        "https://www.smbdealhunter.xyz/robots.txt",
        "https://app.smbdealhunter.xyz/robots.txt",
        "https://www.smbdealhunter.xyz/sitemap.xml"
    ]
    let initial = batch_get(initial_urls, 2, headers)

    let www_robots = initial[0]
    let app_robots = initial[1]
    let sitemap_resp = initial[2]
    requested_urls = requested_urls.concat(initial_urls)

    if www_robots.status == 401 || www_robots.status == 403 {
        errors = errors.push(json.stringify({"type": "auth_boundary", "url": www_robots.url, "status": www_robots.status}))
    }
    if app_robots.status == 401 || app_robots.status == 403 {
        errors = errors.push(json.stringify({"type": "auth_boundary", "url": app_robots.url, "status": app_robots.status}))
    }
    if sitemap_resp.status != 200 {
        errors = errors.push(json.stringify({"type": "sitemap_fetch_failed", "url": sitemap_resp.url, "status": sitemap_resp.status, "body_len": sitemap_resp.body.len()}))
    }

    let locs = HtmlParser.parse(sitemap_resp.body, "loc")
    var post_urls = ["__init__"]
    for loc in locs {
        if post_candidate(loc) && !post_urls.contains(loc) {
            post_urls = post_urls.push(loc)
        }
    }
    post_urls = post_urls.slice(1, post_urls.len)

    if smoke_limit > 0 && post_urls.len > smoke_limit {
        post_urls = post_urls.slice(0, smoke_limit)
    }

    print("[2/7] Public candidate posts=" + post_urls.len.to_string() + " concurrency=" + post_concurrency.to_string())

    let post_responses = batch_get(post_urls, post_concurrency, headers)
    requested_urls = requested_urls.concat(post_urls)

    var business_lines = ["__init__"]
    var post_lines = ["__init__"]
    var graph_nodes = ["__init__"]
    var graph_edges = ["__init__"]
    var detail_urls = ["__init__"]
    var seen_businesses = "|"
    var seen_post_nodes = "|"
    var seen_detail_nodes = "|"
    var post_ok = 0
    var post_auth = 0
    var post_retryable = 0
    var business_count = 0
    var edge_count = 0

    print("[3/7] Parsing public posts")
    for resp in post_responses {
        if resp.url.contains("/login") {
            errors = errors.push(json.stringify({"type": "blocked_login_url", "url": resp.url, "status": resp.status}))
            continue
        }

        if is_auth_boundary(resp.status) {
            post_auth = post_auth + 1
            errors = errors.push(json.stringify({"type": "auth_boundary", "url": resp.url, "status": resp.status}))
            continue
        }

        if resp.status != 200 {
            if is_retryable_status(resp.status) { post_retryable = post_retryable + 1 }
            errors = errors.push(json.stringify({"type": "post_fetch_failed", "url": resp.url, "status": resp.status, "retryable": is_retryable_status(resp.status), "body_len": resp.body.len()}))
            continue
        }

        post_ok = post_ok + 1
        let post_html = resp.body
        let post_title = clean_title(post_html)
        let post_date = published_at(post_html)
        let links = HtmlParser.links(post_html)
        var post_deal_count = 0
        let post_key = "|" + resp.url + "|"

        if !seen_post_nodes.contains(post_key) {
            seen_post_nodes = seen_post_nodes + resp.url + "|"
            graph_nodes = graph_nodes.push({"id": resp.url, "kind": "post", "label": post_title, "url": resp.url})
        }

        for link in links {
            if !public_detail_link(link) { continue }
            let record_id = record_id_from_url(link)
            if record_id == "" { continue }

            let detail_url = canonical_detail_url(record_id)
            let business_key = "|" + record_id + "|"
            let detail_key = "|" + detail_url + "|"

            post_deal_count = post_deal_count + 1

            graph_edges = graph_edges.push({"from": resp.url, "to": record_id, "rel": "POST_CONTAINS_BUSINESS"})
            graph_edges = graph_edges.push({"from": record_id, "to": resp.url, "rel": "BUSINESS_SEEN_IN_POST"})
            edge_count = edge_count + 2

            if !seen_detail_nodes.contains(detail_key) {
                seen_detail_nodes = seen_detail_nodes + detail_url + "|"
                detail_urls = detail_urls.push(detail_url)
                graph_nodes = graph_nodes.push({"id": detail_url, "kind": "detail_page", "label": detail_url, "url": detail_url})
            }

            graph_edges = graph_edges.push({"from": record_id, "to": detail_url, "rel": "BUSINESS_HAS_DETAIL_PAGE"})
            edge_count = edge_count + 1

            if !seen_businesses.contains(business_key) {
                seen_businesses = seen_businesses + record_id + "|"
                let row = business_object(resp.url, post_title, post_date, post_html, detail_url, crawled_at)
                business_lines = business_lines.push(json.stringify(row))
                graph_nodes = graph_nodes.push({"id": record_id, "kind": "business", "label": detail_name(post_html, detail_url), "record_id": record_id})
                business_count = business_count + 1
            }
        }

        post_lines = post_lines.push(json.stringify({
            "url": resp.url,
            "title": post_title,
            "published_at": post_date,
            "deal_count": post_deal_count,
            "status": resp.status,
            "source_crawled_at": crawled_at
        }))
    }

    detail_urls = detail_urls.slice(1, detail_urls.len)

    print("[4/7] Fetching public Softr detail pages=" + detail_urls.len.to_string())
    var detail_ok = 0
    var detail_auth = 0
    var detail_retryable = 0
    if detail_urls.len > 0 {
        let detail_responses = batch_get(detail_urls, detail_concurrency, headers)
        requested_urls = requested_urls.concat(detail_urls)
        for detail_resp in detail_responses {
            if detail_resp.url.contains("/login") {
                errors = errors.push(json.stringify({"type": "blocked_login_url", "url": detail_resp.url, "status": detail_resp.status}))
                continue
            }
            if is_auth_boundary(detail_resp.status) {
                detail_auth = detail_auth + 1
                errors = errors.push(json.stringify({"type": "auth_boundary", "url": detail_resp.url, "status": detail_resp.status}))
                continue
            }
            if detail_resp.status == 200 {
                detail_ok = detail_ok + 1
            } else {
                if is_retryable_status(detail_resp.status) { detail_retryable = detail_retryable + 1 }
                errors = errors.push(json.stringify({"type": "detail_fetch_failed", "url": detail_resp.url, "status": detail_resp.status, "retryable": is_retryable_status(detail_resp.status), "body_len": detail_resp.body.len()}))
            }
        }
    }

    business_lines = business_lines.slice(1, business_lines.len)
    post_lines = post_lines.slice(1, post_lines.len)
    graph_nodes = graph_nodes.slice(1, graph_nodes.len)
    graph_edges = graph_edges.slice(1, graph_edges.len)
    errors = errors.slice(1, errors.len)
    requested_urls = requested_urls.slice(1, requested_urls.len)

    print("[5/7] Optional authorized Airtable export")
    let airtable = airtable_export(out_dir, crawled_at, business_lines)

    let requested_joined = requested_urls.join("\n")
    let requested_login_hits = requested_joined.split("/login").len - 1
    let elapsed_ms = (time.monotonic() - started_ns) as f64 / 1_000_000.0

    let graph = {
        "generated_at": crawled_at,
        "source": "smbdealhunter_public_pipeline",
        "nodes": graph_nodes,
        "edges": graph_edges
    }

    let summary = {
        "generated_at": crawled_at,
        "elapsed_ms": elapsed_ms,
        "robots": {
            "www_status": www_robots.status,
            "app_status": app_robots.status,
            "www_login_disallow_seen": www_robots.body.contains("Disallow: /login"),
            "app_disallow_empty_seen": app_robots.body.contains("Disallow:")
        },
        "sitemap": {
            "status": sitemap_resp.status,
            "loc_count": locs.len,
            "candidate_post_count": post_urls.len
        },
        "posts": {
            "ok": post_ok,
            "auth_boundaries": post_auth,
            "retryable_failures": post_retryable
        },
        "details": {
            "queued": detail_urls.len,
            "ok": detail_ok,
            "auth_boundaries": detail_auth,
            "retryable_failures": detail_retryable
        },
        "records": {
            "businesses": business_count,
            "posts": post_lines.len,
            "graph_nodes": graph_nodes.len,
            "graph_edges": graph_edges.len,
            "errors": errors.len
        },
        "safety": {
            "login_url_requests": requested_login_hits,
            "auth_boundaries_are_not_bypassed": true,
            "record_ids_bruteforced": false,
            "private_api_bypass_attempted": false
        },
        "airtable_authorized": airtable,
        "outputs": {
            "businesses_jsonl": out_dir + "/smbdealhunter_businesses.jsonl",
            "posts_jsonl": out_dir + "/smbdealhunter_posts.jsonl",
            "graph_json": out_dir + "/smbdealhunter_graph.json",
            "errors_jsonl": out_dir + "/smbdealhunter_errors.jsonl",
            "summary_json": out_dir + "/smbdealhunter_run_summary.json"
        }
    }

    print("[6/7] Writing artifacts")
    write_file(out_dir + "/smbdealhunter_businesses.jsonl", business_lines.join("\n"))
    write_file(out_dir + "/smbdealhunter_posts.jsonl", post_lines.join("\n"))
    write_file(out_dir + "/smbdealhunter_graph.json", json.stringify(graph))
    write_file(out_dir + "/smbdealhunter_errors.jsonl", errors.join("\n"))
    write_file(out_dir + "/smbdealhunter_run_summary.json", json.stringify(summary))

    print("[7/7] Done")
    print("businesses=" + business_count.to_string())
    print("posts=" + post_lines.len.to_string())
    print("details_ok=" + detail_ok.to_string())
    print("errors=" + errors.len.to_string())
    print("summary=" + out_dir + "/smbdealhunter_run_summary.json")
}
