@legal(basis: .public_data, purpose: "test kroger api", personal_data: false, jurisdiction: [.us], robots_txt: .respect, rate_limit: 2.per_second)
fn main() {
    var auth = "aGFja3RoZWNhcnQtYmJjZGN3Y2s6dVc4Qjd1MjZ1Q2tlVmN0aEZsQWV2ekdwbGdRNlNLYUFCYzFkXzRxbA=="
    var headers = {"Content-Type": "application/x-www-form-urlencoded", "Authorization": "Basic {auth}"}
    var resp = http.post("https://api.kroger.com/v1/connect/oauth2/token", "grant_type=client_credentials&scope=product.compact", headers)
    print("Token status: {resp.status}")
    var data = tallow.json.parse(resp.body)
    data match {
        Ok(json) -> {
            var token = json["access_token"]
            print("Got token")
            var ph = {"Authorization": "Bearer {token}", "Accept": "application/json"}
            // Search for milk to see the response format with all fields
            var detail = http.get("https://api.kroger.com/v1/products?filter.term=whole+milk&filter.locationId=03400397&filter.limit=2", "", ph)
            print("Search status: {detail.status}")
            print(detail.body)
        }
        Err(e) -> { print("Token error: {e}") }
    }
}
