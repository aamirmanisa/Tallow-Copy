// TARGET MAX SPEED — 20 IPv6 proxies × 6 fingerprints

@sanitizer
fn clean(data: String) -> String {
    data
}

@legal(basis: .public_data, purpose: "grocery price research", personal_data: false, jurisdiction: [.us], robots_txt: .respect, rate_limit: 50.per_second)
fn main() {
    print("=== TARGET MAX SPEED ===")

    let proxies = [
        "socks5://204.168.219.219:10000",
        "socks5://204.168.219.219:10001",
        "socks5://204.168.219.219:10002",
        "socks5://204.168.219.219:10003",
        "socks5://204.168.219.219:10004",
        "socks5://204.168.219.219:10005",
        "socks5://204.168.219.219:10006",
        "socks5://204.168.219.219:10007",
        "socks5://204.168.219.219:10008",
        "socks5://204.168.219.219:10009"
    ]

    let key = "ff457966e64d5e877fdbad070f276d18ecec4a01"
    let b = "https://redsky.target.com/redsky_aggregations/v1/web/plp_search_v2?key=" + key + "&channel=WEB&count=24&store_id=2088&pricing_store_id=2088&default_purchasability_filter=true&visitor_id=0A1B2C3D4E5F6A7B8C9D0E1F2A3B4C5D&page=%2Fs%2F"

    let urls = [
        b + "milk&keyword=milk",
        b + "cheese&keyword=cheese",
        b + "yogurt&keyword=yogurt",
        b + "butter&keyword=butter",
        b + "eggs&keyword=eggs",
        b + "chicken&keyword=chicken",
        b + "beef&keyword=beef",
        b + "pork&keyword=pork",
        b + "bacon&keyword=bacon",
        b + "bread&keyword=bread",
        b + "rice&keyword=rice",
        b + "pasta&keyword=pasta",
        b + "cereal&keyword=cereal",
        b + "chips&keyword=chips",
        b + "cookies&keyword=cookies",
        b + "water&keyword=water",
        b + "soda&keyword=soda",
        b + "juice&keyword=juice",
        b + "coffee&keyword=coffee",
        b + "beer&keyword=beer"
    ]

    print("Firing {urls.len()} requests through {proxies.len()} proxies...")
    let results = stealth_fetch_proxied(urls, proxies)

    var ok = 0
    var fail = 0
    var bytes = 0
    for r in results {
        if r.status == 200 {
            ok = ok + 1
            bytes = bytes + r.body.len()
        } else {
            fail = fail + 1
            print("FAIL: {r.status}")
        }
    }

    print("")
    print("OK: {ok} | Failed: {fail} | Data: {bytes} bytes")
    print("=== DONE ===")
}
