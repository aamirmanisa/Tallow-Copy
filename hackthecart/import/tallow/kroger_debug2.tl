// Debug: search_products with struct creation
struct KrogerProduct {
    name:       String,
    brand:      String,
    upc:        String,
    size:       String,
    price:      f64,
    sale_price: f64,
    image_url:  String,
    aisle:      String,
    department: String,
    category:   String
}

const API_BASE = "https://api.kroger.com/v1"
const LOCATION_ID = "03400397"

@legal(basis: .public_data, purpose: "debug", personal_data: false, jurisdiction: [.us], robots_txt: .respect, rate_limit: 2.per_second)
fn main() {
    let auth = "aGFja3RoZWNhcnQtYmJjZGN3Y2s6dVc4Qjd1MjZ1Q2tlVmN0aEZsQWV2ekdwbGdRNlNLYUFCYzFkXzRxbA=="
    let headers = {"Content-Type": "application/x-www-form-urlencoded", "Authorization": "Basic {auth}"}
    let resp = http.post("{API_BASE}/connect/oauth2/token", "grant_type=client_credentials&scope=product.compact", headers)

    let data = tallow.json.parse(resp.body)
    var token = ""
    match data {
        Ok(m) -> { token = m["access_token"] }
        Err(e) -> { print("Token error"); return }
    }
    print("Token OK")

    let url = "{API_BASE}/products?filter.term=milk&filter.locationId={LOCATION_ID}&filter.limit=5&filter.start=1"
    let h2 = {"Authorization": "Bearer {token}", "Accept": "application/json"}
    let resp2 = http.get(url, "", h2)
    print("Status: {resp2.status}")

    let parsed = tallow.json.parse(resp2.body)
    match parsed {
        Ok(json) -> {
            let items = json["data"]
            print("Parsing items...")
            var products: []KrogerProduct = []

            for item in items {
                let name = item["description"]
                let brand = item["brand"]
                let upc = item["upc"]
                print("  name={name} upc={upc}")

                if name == nil {
                    print("  SKIP: name is nil")
                    continue
                }

                var image_url = ""
                var price = 0.0
                var sale_price = 0.0
                var aisle = ""
                var department = ""
                var size = ""

                products.push(KrogerProduct {
                    name:       name,
                    brand:      brand,
                    upc:        upc,
                    size:       size,
                    price:      price,
                    sale_price: sale_price,
                    image_url:  image_url,
                    aisle:      aisle,
                    department: department,
                    category:   "milk"
                })
                print("  pushed! total={products.len}")
            }

            print("Total products: {products.len}")
            print("Wrapping in Ok...")
            let result = Ok(products)
            print("OK wrapped")

            match result {
                Ok(prods) -> {
                    print("Match OK: {prods.len} products")
                    for p in prods {
                        print("PRODUCT|{p.upc}|{p.name}")
                    }
                }
                Err(e) -> {
                    print("Match Err: {e}")
                }
            }
        }
        Err(e) -> { print("Parse error: {e}") }
    }
}
