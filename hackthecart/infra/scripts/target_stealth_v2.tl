// TARGET STEALTH V2 — wreq Chrome136 + full browser headers + WARP IP

@legal(basis: .public_data, purpose: "grocery price research", personal_data: false, jurisdiction: [.us], robots_txt: .respect, rate_limit: 3.per_second)
fn main() {
    print("=== TARGET STEALTH V2 ===")
    print("wreq Chrome136 TLS + full headers + Cloudflare WARP IP")
    print("")

    // Test 1: Search API
    let search_url = "https://redsky.target.com/redsky_aggregations/v1/web/plp_search_v2?key=ff457966e64d5e877fdbad070f276d18ecec4a01&channel=WEB&keyword=milk&count=5&store_id=2088&pricing_store_id=2088&page=%2Fs%2Fmilk&default_purchasability_filter=true&visitor_id=0A1B2C3D4E5F6A7B8C9D0E1F2A3B4C5D"

    let resp = stealth_fetch(search_url)
    print("Search status: {resp.status}")
    print("Body size: {resp.body.len()}")
    let preview = resp.body.slice(0, 300)
    print(preview)

    // Test 2: Product detail
    print("")
    let detail_url = "https://redsky.target.com/redsky_aggregations/v1/web/pdp_client_v1?key=ff457966e64d5e877fdbad070f276d18ecec4a01&tcin=13860428&store_id=2088&pricing_store_id=2088&channel=WEB&visitor_id=0A1B2C3D4E5F6A7B8C9D0E1F2A3B4C5D"

    let resp2 = stealth_fetch(detail_url)
    print("Detail status: {resp2.status}")
    print("Body size: {resp2.body.len()}")
    let preview2 = resp2.body.slice(0, 300)
    print(preview2)

    print("")
    print("=== DONE ===")
}
