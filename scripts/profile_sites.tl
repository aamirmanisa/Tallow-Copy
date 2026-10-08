@legal(
    basis: .public_data,
    purpose: "low-impact public domain profiling for S0-S4 routing",
    personal_data: false,
    jurisdiction: [.us],
    robots_txt: .respect,
    rate_limit: 2.per_second
)
fn main() {
    print("=== Site Profiler (Low-Impact) ===")

    let out_env = env.get("PROFILE_OUTPUT_CSV")
    var out_csv = "site_profiles.csv"
    if out_env != nil {
        let v = out_env.trim()
        if v != "" {
            out_csv = v
        }
    }

    var domains = ["__init__"]

    let file_env = env.get("PROFILE_DOMAINS_FILE")
    if file_env != nil {
        let file_path = file_env.trim()
        if file_path != "" {
            if fs.exists(file_path) {
                let raw = fs.read_file(file_path)
                let lines = raw.split("\n")
                for raw_line in lines {
                    var d = raw_line.trim().to_lowercase()
                    if d == "" { continue }
                    if d.starts_with("#") { continue }

                    d = d.replace("https://", "")
                    d = d.replace("http://", "")
                    let slash_parts = d.split("/")
                    d = slash_parts[0].trim()
                    if d.starts_with("www.") {
                        d = d.slice(4, d.len)
                    }
                    if d.ends_with(".") {
                        d = d.slice(0, d.len - 1)
                    }

                    if d != "" && !domains.contains(d) {
                        domains = domains.push(d)
                    }
                }
            } else {
                print("warning: PROFILE_DOMAINS_FILE not found: " + file_path)
            }
        }
    }

    let csv_env = env.get("PROFILE_DOMAINS_CSV")
    if domains.len == 1 && csv_env != nil {
        let items = csv_env.split(",")
        for item in items {
            var d = item.trim().to_lowercase()
            if d == "" { continue }
            d = d.replace("https://", "")
            d = d.replace("http://", "")
            let slash_parts = d.split("/")
            d = slash_parts[0].trim()
            if d.starts_with("www.") {
                d = d.slice(4, d.len)
            }
            if d.ends_with(".") {
                d = d.slice(0, d.len - 1)
            }
            if d != "" && !domains.contains(d) {
                domains = domains.push(d)
            }
        }
    }

    if domains.len == 1 {
        domains = domains.push("zacks.com")
        domains = domains.push("finance.yahoo.com")
        domains = domains.push("www.marketwatch.com")
        domains = domains.push("www.sec.gov")
        domains = domains.push("www.investopedia.com")
    }

    domains = domains.slice(1, domains.len)

    print("domains_to_profile=" + domains.len.to_string())
    print("output_csv=" + out_csv)

    var rows = [
        "domain,final_url,http_status,status_pattern,robots_present,sitemap_present,jsonld_count,og_present,js_heavy_hint,auth_required_hint,api_hint,response_time_ms,last_profiled_at,notes"
    ]

    var ok_count = 0
    var fail_count = 0
    var antibot_hits = 0

    for domain in domains {
        let root_url = "https://" + domain
        let robots_url = root_url + "/robots.txt"
        let sitemap_url = root_url + "/sitemap.xml"

        let started = time.now()
        let home = fetch(root_url)
        let elapsed_ms = (time.now() - started).to_string()

        let robots_resp = fetch(robots_url)
        let sitemap_resp = fetch(sitemap_url)

        let status = home.status.to_string()
        var status_pattern = "other"
        if status.starts_with("2") {
            status_pattern = "2xx"
            ok_count = ok_count + 1
        } else if status.starts_with("3") {
            status_pattern = "3xx"
        } else if status.starts_with("4") {
            status_pattern = "4xx"
            fail_count = fail_count + 1
        } else if status.starts_with("5") {
            status_pattern = "5xx"
            fail_count = fail_count + 1
        } else {
            fail_count = fail_count + 1
        }

        let body_l = home.body.to_lowercase()
        let robots_present = if robots_resp.status == 200 { "true" } else { "false" }
        let sitemap_present = if sitemap_resp.status == 200 { "true" } else { "false" }

        let jsonld_count = (body_l.split("application/ld+json").len - 1).to_string()
        let script_count = body_l.split("<script").len - 1
        let og_present = if body_l.contains("property=\"og:") || body_l.contains("property='og:") || body_l.contains("name=\"og:") { "true" } else { "false" }
        let js_heavy_hint = if script_count >= 35 || body_l.contains("__next_data__") || body_l.contains("hydration") || body_l.contains("webpack") { "true" } else { "false" }
        let auth_required_hint = if body_l.contains("sign in") || body_l.contains("log in") || body_l.contains("password") || home.status == 401 || home.status == 403 { "true" } else { "false" }
        let api_hint = if body_l.contains("/api/") || body_l.contains("graphql") || body_l.contains("application/json") { "true" } else { "false" }

        var notes = "ok"
        if body_l.contains("pardon our interruption") || body_l.contains("access denied") || body_l.contains("verify you are human") || body_l.contains("incapsula") {
            notes = "antibot_page_detected"
            antibot_hits = antibot_hits + 1
        } else if home.status != 200 {
            notes = "non_200_homepage"
        }

        let row = domain + "," +
            root_url + "," +
            status + "," +
            status_pattern + "," +
            robots_present + "," +
            sitemap_present + "," +
            jsonld_count + "," +
            og_present + "," +
            js_heavy_hint + "," +
            auth_required_hint + "," +
            api_hint + "," +
            elapsed_ms + "," +
            time.now().to_string() + "," +
            notes

        rows = rows.push(row)
        print(domain + " status=" + status + " notes=" + notes)
    }

    write_file(out_csv, rows.join("\n"))

    var summary = ["__init__"]
    summary = summary.push("output_csv=" + out_csv)
    summary = summary.push("domains_total=" + domains.len.to_string())
    summary = summary.push("http_2xx=" + ok_count.to_string())
    summary = summary.push("http_non2xx=" + fail_count.to_string())
    summary = summary.push("antibot_hits=" + antibot_hits.to_string())
    summary = summary.push("generated_utc_ms=" + time.now().to_string())
    summary = summary.slice(1, summary.len)

    write_file("site_profiles_summary.txt", summary.join("\n"))

    print("=== DONE ===")
    print("csv=" + out_csv)
    print("summary=site_profiles_summary.txt")
}
