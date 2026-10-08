// kroger_api_catalog.tl — Full Kroger catalog via official API
// Uses Tallow's built-in fetch() + JSON parsing
// Paginates through all categories to get ~30K products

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

const CLIENT_ID = "" /* REDACTED: supply KROGER_CLIENT_ID from the environment */
const CLIENT_SECRET = "" /* REDACTED: supply KROGER_CLIENT_SECRET from the environment */
const LOCATION_ID = "03400397"
const API_BASE = "https://api.kroger.com/v1"

@legal(
    basis:         .public_data,
    purpose:       "grocery price comparison via official Kroger API",
    personal_data: false,
    jurisdiction:  [.us],
    retain_for:    90.days,
    robots_txt:    .respect,
    rate_limit:    10.per_second
)
fn get_access_token() -> Result<String> {
    let auth = "aGFja3RoZWNhcnQtYmJjZGN3Y2s6dVc4Qjd1MjZ1Q2tlVmN0aEZsQWV2ekdwbGdRNlNLYUFCYzFkXzRxbA=="
    let headers = {"Content-Type": "application/x-www-form-urlencoded", "Authorization": "Basic {auth}"}
    let resp = http.post("{API_BASE}/connect/oauth2/token", "grant_type=client_credentials&scope=product.compact", headers)
    if resp.status != 200 {
        bail "token request failed: {resp.status}"
    }
    let data = tallow.json.parse(resp.body)
    match data {
        Ok(m) -> Ok(m["access_token"])
        Err(e) -> Err(e)
    }
}

@legal(
    basis:         .public_data,
    purpose:       "grocery price comparison via official Kroger API",
    personal_data: false,
    jurisdiction:  [.us],
    retain_for:    90.days,
    robots_txt:    .respect,
    rate_limit:    10.per_second
)
fn search_products(token: String, term: String, start: u32) -> Result<[]KrogerProduct> {
    let encoded_term = term.replace(" ", "%20")
    let url = "{API_BASE}/products?filter.term={encoded_term}&filter.locationId={LOCATION_ID}&filter.limit=50&filter.start={start}"
    let headers = {"Authorization": "Bearer {token}", "Accept": "application/json"}
    let resp = http.get(url, "", headers)
    if resp.status == 401 {
        bail "token expired"
    }
    if resp.status != 200 {
        return Ok([])
    }

    let body = resp.body

    // Quick extraction: split by product boundaries and parse key fields
    var products: []KrogerProduct = []

    // Use tallow.json.parse to get the data array
    let parsed = tallow.json.parse(body)
    match parsed {
        Ok(json) -> {
            let items = json["data"]

            for item in items {
                let name = item["description"]
                let brand = item["brand"]
                let upc = item["upc"]
                if name == nil { continue }

                // Get image URL from images array
                var image_url = ""
                let images = item["images"]
                for img in images {
                    if img["perspective"] == "front" {
                        let sizes = img["sizes"]
                        for s in sizes {
                            if s["size"] == "large" {
                                image_url = s["url"]
                            }
                        }
                    }
                }

                // Get price
                var price = 0.0
                var sale_price = 0.0
                let first_item = item["items"]
                for fi in first_item {
                    let p = fi["price"]
                    if p != nil {
                        let reg = p["regular"]
                        if reg != nil { price = reg }
                        let promo = p["promo"]
                        if promo != nil { sale_price = promo }
                    }
                    break
                }

                // Get aisle
                var aisle = ""
                let aisle_locs = item["aisleLocations"]
                for al in aisle_locs {
                    aisle = al["description"]
                    break
                }

                // Get department
                var department = ""
                let cats = item["categories"]
                for c in cats {
                    department = c
                    break
                }

                // Get size
                var size = ""
                for fi in first_item {
                    size = fi["size"]
                    break
                }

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
                    category:   term
                })
            }
        }
        Err(e) -> {}
    }

    Ok(products)
}

fn main() {
    let categories = [
        "milk", "eggs", "cheese", "yogurt", "butter", "cream", "sour cream",
        "cream cheese", "coffee creamer",
        "chicken", "beef", "pork", "turkey", "ground beef", "steak",
        "bacon", "sausage", "hot dogs", "salmon", "shrimp", "tilapia", "tuna",
        "deli meat", "ham",
        "banana", "apple", "orange", "strawberry", "blueberry", "grape",
        "avocado", "lemon", "lime", "pineapple", "mango", "peach",
        "broccoli", "carrot", "celery", "onion", "garlic", "tomato", "potato",
        "lettuce", "spinach", "bell pepper", "cucumber", "mushroom", "corn",
        "zucchini", "sweet potato", "asparagus", "green beans", "cauliflower",
        "cabbage", "kale",
        "bread", "bagel", "tortilla", "buns", "rolls", "muffin", "pita",
        "pasta", "rice", "cereal", "oatmeal", "granola", "pancake mix",
        "flour", "sugar", "baking powder", "vanilla extract", "chocolate chips",
        "canned beans", "canned tomatoes", "canned soup",
        "broth", "olive oil", "vegetable oil", "canola oil",
        "peanut butter", "jelly", "honey", "maple syrup",
        "salsa", "pasta sauce", "tomato sauce",
        "vinegar", "soy sauce", "hot sauce", "bbq sauce",
        "ketchup", "mustard", "mayonnaise", "ranch dressing",
        "chips", "crackers", "pretzels", "popcorn", "nuts", "trail mix",
        "granola bars", "cookies", "candy", "chocolate", "jerky", "hummus",
        "water", "soda", "juice", "orange juice", "coffee", "tea",
        "sports drink", "sparkling water", "oat milk", "almond milk",
        "ice cream", "frozen pizza", "frozen vegetables", "frozen fruit",
        "frozen meals", "frozen chicken", "frozen fries", "frozen waffles",
        "baby food", "diapers", "dog food", "cat food",
        "paper towels", "toilet paper", "dish soap", "laundry detergent"
    ]

    print("Kroger Full Catalog Scraper")
    print("Categories: {categories.len}")
    print("")

    var token = get_access_token().unwrap_or("")
    if token.len == 0 {
        print("ERROR: Failed to get access token")
        return
    }
    print("Token obtained")

    var total_products = 0
    var api_calls = 1
    var all_upcs: []String = []

    for i in 0..categories.len {
        let cat = categories[i]
        var start: u32 = 1
        var cat_total = 0

        // Paginate up to 5 pages per category
        while start <= 201 {
            let result = search_products(token, cat, start)
            api_calls = api_calls + 1

            match result {
                Ok(products) -> {
                    if products.len == 0 { break }

                    for p in products {
                        if !all_upcs.contains(p.upc) {
                            all_upcs.push(p.upc)
                            // Output as pipe-delimited for easy parsing
                            print("PRODUCT|{p.upc}|{p.name}|{p.brand}|{p.size}|{p.price}|{p.image_url}|{p.aisle}|{p.department}|{cat}")
                            total_products = total_products + 1
                        }
                    }

                    cat_total = cat_total + products.len
                    if products.len < 50 { break }
                    start = start + 50
                }
                Err(e) -> {
                    if e.contains("token expired") {
                        token = get_access_token().unwrap_or("")
                        api_calls = api_calls + 1
                    }
                    break
                }
            }
        }

        print("STATUS|{i + 1}/{categories.len}|{cat}|{cat_total} results|{total_products} total|{api_calls} API calls")
    }

    print("")
    print("DONE|{total_products} products|{api_calls} API calls")
}
