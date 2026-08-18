// TARGET STEALTH TEST — Uses wreq Chrome136 TLS fingerprint
// Should bypass Akamai Bot Manager

@legal(basis: .public_data, purpose: "grocery price research", personal_data: false, jurisdiction: [.us], robots_txt: .respect, rate_limit: 5.per_second)
fn main() {
    print("=== TARGET STEALTH FETCH TEST ===")
    print("Using wreq Chrome136 TLS fingerprint")
    print("")

    let url = "https://redsky.target.com/redsky_aggregations/v1/web/plp_search_v2?key=ff457966e64d5e877fdbad070f276d18ecec4a01&channel=WEB&keyword=milk&count=5&store_id=2088&pricing_store_id=2088&page=%2Fs%2Fmilk&default_purchasability_filter=true&visitor_id=aabb11223344556677889900aabbccdd"

    let resp = stealth_fetch(url)
    print("Status: {resp.status}")
    print("Body size: {resp.body.len()} bytes")
    print("Preview:")
    let preview = resp.body.slice(0, 500)
    print(preview)

    print("")
    print("=== DONE ===")
}
