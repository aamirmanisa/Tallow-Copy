// ============================================================================
// Free Coin Deep Context — extract all "FREE ..." offer contexts + codes
// from the most promising mint homepages (ncmint, fdoi, sdbullion).
// ============================================================================

@legal(basis: .public_data, purpose: "deal discovery: free coin mint promotions", personal_data: false,
       jurisdiction: [.us], robots_txt: .respect, rate_limit: 4.per_second)
@cra_class(.default)
fn deep_probe(url: String, label: String) {
    let resp = http.get(url, {
        "User-Agent": "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/126.0 Safari/537.36",
        "Accept": "text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8",
        "Accept-Language": "en-US,en;q=0.9"
    })
    let r = resp
    let body = r.text()
    let low = body.to_lowercase()

    print("=== DEEP " + label + " | " + r.status.to_string() + " | len=" + body.len().to_string())

    // Strip tags crudely for readability (keep it rough — just removing <script>/<style> blocks)
    var segs = low.split("free")
    var max = 12
    if segs.len() < max { max = segs.len() }
    var i = 1
    while i < max {
        let before = segs[i - 1]
        var pre = before
        if pre.len() > 80 { pre = pre.substring(pre.len() - 80, pre.len()) }
        let after = segs[i]
        var post = after
        if post.len() > 140 { post = post.substring(0, 140) }
        // normalize whitespace/newlines
        pre = pre.split("\n")[pre.split("\n").len() - 1]
        post = post.split("\n")[0]
        print("  [" + i.to_string() + "] ..." + pre + " FREE " + post + "...")
        i = i + 1
    }
    print("")
}

@legal(basis: .public_data, purpose: "deal discovery: free coin mint promotions", personal_data: false,
       jurisdiction: [.us], robots_txt: .respect, rate_limit: 4.per_second)
@cra_class(.default)
fn main() {
    print("=== Free Coin Deep Context ===\n")
    deep_probe("https://ncmint.com/", "NCM")
    deep_probe("https://fdoi.org/", "FDOI")
    print("=== done ===")
}
