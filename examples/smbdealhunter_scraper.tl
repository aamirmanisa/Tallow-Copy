// SMB Deal Hunter public deal scraper.
//
// Source surfaces:
//   1. https://www.smbdealhunter.xyz/sitemap.xml
//   2. Public /p/... newsletter posts
//   3. Public Softr detail pages linked from those posts
//
// Output:
//   smbdealhunter_businesses.jsonl
//
// Run:
//   tallow run examples/smbdealhunter_scraper.tl

struct BusinessDeal {
    record_id: String,
    source_post_url: String,
    detail_url: String,
    post_title: String,
    published_at: String,
    name: String,
    industry: String,
    location: String,
    asking_price: String,
    cash_flow_ebitda: String,
    revenue: String,
    year_established: String,
    broker_represented: String,
    commentary: String,
}

fn must_regex(pattern: String) -> Regex {
    compile(pattern) match {
        Ok(re) -> re
        Err(e) -> { bail "invalid regex: {pattern}: {e}" }
    }
}

fn capture1(pattern: String, input: String) -> String {
    let re = must_regex(pattern)
    let caps = re.captures(input)
    if caps != nil {
        if caps.len > 1 {
            return caps[1].trim()
        }
    }
    ""
}

fn html_text(html: String) -> String {
    let no_scripts = must_regex("<script[^>]*>[\\s\\S]*?</script>").replace_all(html, " ")
    let no_styles = must_regex("<style[^>]*>[\\s\\S]*?</style>").replace_all(no_scripts, " ")
    let no_tags = must_regex("<[^>]+>").replace_all(no_styles, " ")
    let ascii_text = must_regex("[^\\x00-\\x7F]+").replace_all(no_tags, " ")
    ascii_text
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

fn squash_spaces(s: String) -> String {
    var out = s
    var last = ""
    while out != last {
        last = out
        out = out.replace("  ", " ")
    }
    out.trim()
}

fn json_escape(s: String) -> String {
    s.replace("\\", "\\\\")
        .replace("\"", "\\\"")
        .replace("\r", "\\r")
        .replace("\n", "\\n")
        .replace("\t", "\\t")
}

fn json_field(name: String, value: String, comma: bool) -> String {
    let suffix = if comma { "," } else { "" }
    "\"{name}\":\"{json_escape(value)}\"{suffix}"
}

fn to_jsonl(deal: BusinessDeal) -> String {
    var line = "\{"
    line = line + json_field("record_id", deal.record_id, true)
    line = line + json_field("source_post_url", deal.source_post_url, true)
    line = line + json_field("detail_url", deal.detail_url, true)
    line = line + json_field("post_title", deal.post_title, true)
    line = line + json_field("published_at", deal.published_at, true)
    line = line + json_field("name", deal.name, true)
    line = line + json_field("industry", deal.industry, true)
    line = line + json_field("location", deal.location, true)
    line = line + json_field("asking_price", deal.asking_price, true)
    line = line + json_field("cash_flow_ebitda", deal.cash_flow_ebitda, true)
    line = line + json_field("revenue", deal.revenue, true)
    line = line + json_field("year_established", deal.year_established, true)
    line = line + json_field("broker_represented", deal.broker_represented, true)
    line = line + json_field("commentary", deal.commentary, false)
    line + "\}\n"
}

fn field_until(text: String, label: String, stop_pattern: String) -> String {
    let pattern = "{label}\\s*([^|]\{1,500\}?)\\s*(?:{stop_pattern}|$)"
    squash_spaces(capture1(pattern, text))
}

fn parse_post_title(html: String) -> String {
    html_text(capture1("<title>([^<]+)</title>", html))
}

fn parse_published_at(html: String) -> String {
    capture1("\"datePublished\":\"([^\"]+)\"", html)
}

fn parse_detail_name(record_id: String, html: String) -> String {
    let pattern = "item-detail\\?recordId={record_id}\"[^>]*>([^<]+)</a>"
    html_text(capture1(pattern, html))
}

fn parse_deal_from_post(record_id: String, post_url: String, post_html: String) -> BusinessDeal {
    let detail_url = "https://app.smbdealhunter.xyz/item-detail?recordId={record_id}"
    let title = parse_post_title(post_html)
    let published = parse_published_at(post_html)
    let name = parse_detail_name(record_id, post_html)

    let anchor = must_regex("item-detail\\?recordId={record_id}")
    let found = anchor.find(post_html)
    var window = post_html
    if found != nil {
        var start = 0
        if found.start > 12000 { start = found.start - 12000 }
        var end = found.end + 24000
        if end > post_html.len { end = post_html.len }
        window = post_html.substring(start, end)
    }

    let text = squash_spaces(html_text(window))
    let stop = "Location:|Asking Price:|Cash Flow/EBITDA:|EBITDA:|Revenue:|Established:|Year Established:|Represented by Broker/Intermediary\\?|My 2 Cents:|Helen's 2 Cents:"

    BusinessDeal {
        record_id: record_id,
        source_post_url: post_url,
        detail_url: detail_url,
        post_title: title,
        published_at: published,
        name: name,
        industry: field_until(text, "Industry:", stop),
        location: field_until(text, "Location:", stop),
        asking_price: field_until(text, "Asking Price:", stop),
        cash_flow_ebitda: field_until(text, "(?:Cash Flow/EBITDA:|EBITDA:)", stop),
        revenue: field_until(text, "Revenue:", stop),
        year_established: field_until(text, "(?:Established:|Year Established:)", stop),
        broker_represented: field_until(text, "Represented by Broker/Intermediary\\?", stop),
        commentary: field_until(text, "(?:My 2 Cents:|Helen's 2 Cents:)", "View Listing|Source:|Want more|$"),
    }
}

@legal(basis: .public_data, purpose: "collect public SMB business-for-sale deal fields", personal_data: false, robots_txt: .respect, rate_limit: 1.per_second)
fn main() {
    let sitemap_url = "https://www.smbdealhunter.xyz/sitemap.xml"
    let sitemap = fetch(sitemap_url) match {
        Ok(resp) -> resp.text()
        Err(e) -> { bail "failed to fetch sitemap: {e}" }
    }

    let post_re = must_regex("<loc>(https://www\\.smbdealhunter\\.xyz/p/[^<]+)</loc>")
    let detail_re = must_regex("https://app\\.smbdealhunter\\.xyz/item-detail\\?recordId=([A-Za-z0-9]+)")
    let posts = post_re.find_all(sitemap)

    var seen_records = "|"
    var output = ""
    var post_count = 0
    var deal_count = 0

    for post_match in posts {
        let post_url = capture1("<loc>([^<]+)</loc>", post_match.text)
        if post_url.contains("/p/new-deals") || post_url.contains("/p/new-off-market-businesses") {
            post_count = post_count + 1
            print("Fetching post {post_count}: {post_url}")

            let post_html = fetch(post_url) match {
                Ok(resp) -> resp.text()
                Err(e) -> {
                    print("  skipped: fetch failed: {e}")
                    ""
                }
            }

            if post_html.len > 0 {
                let links = detail_re.find_all(post_html)
                for link in links {
                    let record_id = capture1("recordId=([A-Za-z0-9]+)", link.text)
                    let key = "|{record_id}|"
                    if record_id.len > 0 && !seen_records.contains(key) {
                        seen_records = seen_records + record_id + "|"
                        let deal = parse_deal_from_post(record_id, post_url, post_html)
                        output = output + to_jsonl(deal)
                        deal_count = deal_count + 1
                    }
                }
            }
        }
    }

    write_file("smbdealhunter_businesses.jsonl", output)
    print("Done. Posts scanned: {post_count}. Businesses found: {deal_count}.")
    print("Wrote smbdealhunter_businesses.jsonl")
}
