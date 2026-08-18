// Minimal test: just fetch 1 category from Kroger API

const API_BASE = "https://api.kroger.com/v1"
const LOCATION_ID = "03400397"

@legal(
    basis: .public_data,
    purpose: "kroger api connectivity test",
    personal_data: false,
    jurisdiction: [.us],
    robots_txt: .respect,
    rate_limit: 2.per_second
)
fn main() {
    let auth = "aGFja3RoZWNhcnQtYmJjZGN3Y2s6dVc4Qjd1MjZ1Q2tlVmN0aEZsQWV2ekdwbGdRNlNLYUFCYzFkXzRxbA=="
    let headers = {"Content-Type": "application/x-www-form-urlencoded", "Authorization": "Basic {auth}"}
    let resp = http.post("{API_BASE}/connect/oauth2/token", "grant_type=client_credentials&scope=product.compact", headers)
    print("Token status: {resp.status}")

    let data = tallow.json.parse(resp.body)
    match data {
        Ok(m) -> {
            let token = m["access_token"]
            print("Token: got it")

            // Now search for milk
            let url = "{API_BASE}/products?filter.term=milk&filter.locationId={LOCATION_ID}&filter.limit=5&filter.start=1"
            let h2 = {"Authorization": "Bearer {token}", "Accept": "application/json"}
            let resp2 = http.get(url, "", h2)
            print("Search status: {resp2.status}")

            let parsed = tallow.json.parse(resp2.body)
            match parsed {
                Ok(json) -> {
                    let items = json["data"]
                    print("Items count: checking...")
                    for item in items {
                        let name = item["description"]
                        let upc = item["upc"]
                        print("  Product: {name} | UPC: {upc}")

                        // Test nested access
                        let images = item["images"]
                        print("  Images type accessed")
                        for img in images {
                            print("    img perspective: {img}")
                        }

                        let first_item = item["items"]
                        for fi in first_item {
                            let p = fi["price"]
                            let regular = p["regular"]
                            print("  Price: {regular}")
                            break
                        }
                    }
                    print("Done iterating")
                }
                Err(e) -> {
                    print("Parse error: {e}")
                }
            }
        }
        Err(e) -> {
            print("Token error: {e}")
        }
    }
}
