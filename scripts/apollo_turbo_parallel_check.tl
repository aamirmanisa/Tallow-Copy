// ============================================================================
// Apollo Turbo Parallel JSON Check
// ============================================================================
// Purpose:
//   Test whether Tallow turbo parallel JSON flow is viable on apollo.io.
//
// Outputs:
//   apollo_turbo_parallel_check.csv
//   apollo_turbo_parallel_check_summary.txt
// ============================================================================

@legal(basis: .public_data, purpose: "apollo parallel json reachability check")
fn main() {
    print("=== Apollo Turbo Parallel JSON Check ===")

    let base_urls = [
        "https://www.apollo.io/",
        "https://www.apollo.io/robots.txt",
        "https://www.apollo.io/sitemap.xml",
        "https://www.apollo.io/favicon.ico",
        "https://app.apollo.io/",
        "https://app.apollo.io/#/login",
        "https://app.apollo.io/settings",
        "https://app.apollo.io/api/v1/auth/login",
        "https://app.apollo.io/api/v1/organizations/search",
        "https://app.apollo.io/api/v1/people/search"
    ]

    // Duplicate set to exercise parallel fanout while keeping request volume bounded.
    var urls = ["__init__"]
    var k = 0
    while k < 3 {
        for u in base_urls {
            urls = urls.push(u)
        }
        k = k + 1
    }
    urls = urls.slice(1, urls.len)

    print("[1/3] Running http.batch with concurrency=200 over " + urls.len.to_string() + " URLs...")
    let responses = http.batch(urls, 200)

    print("[2/3] Inspecting responses + JSON parseability...")
    var lines = ["url,status,body_len,is_json"]
    var ok200 = 0
    var json_ok = 0
    var status0 = 0
    var other = 0

    for r in responses {
        if r.status == 200 {
            ok200 = ok200 + 1
        } else {
            if r.status == 0 {
                status0 = status0 + 1
            } else {
                other = other + 1
            }
        }

        let p = r.body.parse_json()
        var is_json = "0"
        if !p.is_err() {
            is_json = "1"
            json_ok = json_ok + 1
        }

        let row = r.url + "," + r.status.to_string() + "," + r.body.len().to_string() + "," + is_json
        lines = lines.push(row)
    }

    print("[3/3] Writing artifacts...")
    write_file("apollo_turbo_parallel_check.csv", lines.join("\n"))

    var summary = ["__init__"]
    summary = summary.push("total_requests=" + responses.len.to_string())
    summary = summary.push("status_200=" + ok200.to_string())
    summary = summary.push("status_0=" + status0.to_string())
    summary = summary.push("other_status=" + other.to_string())
    summary = summary.push("json_parse_ok=" + json_ok.to_string())
    summary = summary.slice(1, summary.len)
    write_file("apollo_turbo_parallel_check_summary.txt", summary.join("\n"))

    print("")
    print("=== DONE ===")
    print("CSV:     apollo_turbo_parallel_check.csv")
    print("Summary: apollo_turbo_parallel_check_summary.txt")
}