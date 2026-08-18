// Debug: single API call to check response
const API_BASE = "https://api.kroger.com/v1"
const LOCATION_ID = "03400397"

@legal(basis: .public_data, purpose: "debug test", personal_data: false, jurisdiction: [.us], robots_txt: .respect, rate_limit: 2.per_second)
fn main() {
    let auth = "aGFja3RoZWNhcnQtYmJjZGN3Y2s6dVc4Qjd1MjZ1Q2tlVmN0aEZsQWV2ekdwbGdRNlNLYUFCYzFkXzRxbA=="
    let headers = {"Content-Type": "application/x-www-form-urlencoded", "Authorization": "Basic {auth}"}
    let resp = http.post("{API_BASE}/connect/oauth2/token", "grant_type=client_credentials&scope=product.compact", headers)
    print("Token status: {resp.status}")

    let data = tallow.json.parse(resp.body)
    var token = ""
    match data {
        Ok(m) -> {
            token = m["access_token"]
            print("Token length: {token.len}")
        }
        Err(e) -> {
            print("Token parse error: {e}")
            return
        }
    }

    // Search milk
    let url = "{API_BASE}/products?filter.term=milk&filter.locationId={LOCATION_ID}&filter.limit=5&filter.start=1"
    let h2 = {"Authorization": "Bearer {token}", "Accept": "application/json"}
    let resp2 = http.get(url, "", h2)
    print("Search status: {resp2.status}")
    print("Body length: {resp2.body.len}")

    print("Body starts with data: checking...")

    let parsed = tallow.json.parse(resp2.body)
    match parsed {
        Ok(json) -> {
            print("Parse OK")
            let items = json["data"]
            print("Items type check: accessed data key")
            if items == nil {
                print("Items is NIL")
            }
            if items != nil {
                print("Items is NOT nil")
                var count = 0
                for item in items {
                    count = count + 1
                    let name = item["description"]
                    let upc = item["upc"]
                    print("  [{count}] {name} | {upc}")
                    if count >= 3 { break }
                }
                print("Iterated {count} items")
            }
        }
        Err(e) -> {
            print("Parse error: {e}")
        }
    }
}
