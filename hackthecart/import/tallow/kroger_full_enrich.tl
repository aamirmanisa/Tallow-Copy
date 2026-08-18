// kroger_full_enrich.tl — Pull full nutrition + details for all Kroger products
// Uses http.batch() for concurrent category scraping
// Output: pipe-delimited CSV with nutrition, allergens, ingredients, aisle, etc.

@legal(
    basis: .public_data,
    purpose: "grocery nutrition data via official Kroger API",
    personal_data: false,
    jurisdiction: [.us],
    robots_txt: .respect,
    retain_for: 90.days,
    rate_limit: 10.per_second
)
fn main() {
    // Auth
    var auth = "aGFja3RoZWNhcnQtYmJjZGN3Y2s6dVc4Qjd1MjZ1Q2tlVmN0aEZsQWV2ekdwbGdRNlNLYUFCYzFkXzRxbA=="
    var hdr = {"Content-Type": "application/x-www-form-urlencoded", "Authorization": "Basic {auth}"}
    var resp = http.post("https://api.kroger.com/v1/connect/oauth2/token", "grant_type=client_credentials&scope=product.compact", hdr)
    if resp.status != 200 {
        print("Token failed: {resp.status}")
        return
    }
    var token = ""
    var td = tallow.json.parse(resp.body)
    td match {
        Ok(j) -> { token = j["access_token"] }
        Err(e) -> { print("Token parse error: {e}"); return }
    }
    print("Got token")

    // Categories to search
    var terms = [
        "milk", "eggs", "bread", "chicken", "beef", "pork", "turkey", "fish", "shrimp",
        "cheese", "yogurt", "butter", "cream", "juice", "water", "soda", "coffee", "tea",
        "cereal", "oatmeal", "rice", "pasta", "beans", "soup", "sauce", "salsa", "ketchup",
        "chips", "crackers", "cookies", "candy", "chocolate", "ice cream", "frozen pizza",
        "frozen vegetables", "frozen fruit", "frozen meals", "deli meat", "bacon", "sausage",
        "banana", "apple", "orange", "grapes", "strawberry", "blueberry", "avocado",
        "tomato", "potato", "onion", "lettuce", "broccoli", "carrots", "peppers", "cucumber",
        "garlic", "mushroom", "corn", "spinach", "celery",
        "flour", "sugar", "oil", "vinegar", "spices", "salt", "pepper",
        "peanut butter", "jelly", "honey", "syrup", "nuts", "trail mix",
        "baby food", "diapers", "formula",
        "paper towels", "toilet paper", "trash bags", "detergent", "dish soap",
        "shampoo", "toothpaste", "vitamins",
        "dog food", "cat food",
        "beer", "wine", "tortilla", "naan", "hummus", "salad", "pizza", "ramen",
        "granola", "protein bar", "energy drink", "sparkling water", "almond milk",
        "organic milk", "gluten free", "vegan", "keto"
    ]

    var loc = "03400397"
    var api = "https://api.kroger.com/v1/products"

    // Build all page-1 URLs for concurrent fetch
    var page1_urls = []
    for term in terms {
        var encoded = term.replace(" ", "%20")
        page1_urls.push("{api}?filter.term={encoded}&filter.locationId={loc}&filter.limit=50&filter.start=1")
    }

    var ph = {"Authorization": "Bearer {token}", "Accept": "application/json"}
    print("Fetching {page1_urls.len} categories page 1 (50 concurrent)...")
    var page1_responses = http.batch(page1_urls, 50, ph)
    print("Got {page1_responses.len} page-1 responses")

    // Parse page 1 results and collect additional page URLs
    var all_products = []
    var more_urls = []
    var more_terms = []

    for i in 0..page1_responses.len {
        var r = page1_responses[i]
        if r.status == 200 {
            var pr = tallow.json.parse(r.body)
            pr match {
                Ok(json) -> {
                    var items = json["data"]
                    if items != nil {
                        for item in items {
                            all_products.push(item)
                        }
                    }
                    // Check pagination
                    var meta = json["meta"]
                    if meta != nil {
                        var pag = meta["pagination"]
                        if pag != nil {
                            var total = pag["total"]
                            if total != nil {
                                if total > 50 {
                                    // Need more pages
                                    var pages_needed = total / 50
                                    if total % 50 > 0 { pages_needed = pages_needed + 1 }
                                    var pg = 2
                                    while pg <= pages_needed {
                                        if pg <= 10 {
                                            var start = (pg - 1) * 50 + 1
                                            var encoded = terms[i].replace(" ", "%20")
                                            more_urls.push("{api}?filter.term={encoded}&filter.locationId={loc}&filter.limit=50&filter.start={start}")
                                        }
                                        pg = pg + 1
                                    }
                                }
                            }
                        }
                    }
                }
                Err(e) -> {}
            }
        }
    }

    print("Page 1: {all_products.len} products, {more_urls.len} more pages needed")

    // Fetch remaining pages
    if more_urls.len > 0 {
        // Re-auth in case token expired
        var resp2 = http.post("https://api.kroger.com/v1/connect/oauth2/token", "grant_type=client_credentials&scope=product.compact", hdr)
        var td2 = tallow.json.parse(resp2.body)
        td2 match {
            Ok(j2) -> { token = j2["access_token"] }
            Err(e) -> {}
        }
        var ph2 = {"Authorization": "Bearer {token}", "Accept": "application/json"}

        print("Fetching {more_urls.len} additional pages (50 concurrent)...")
        var more_responses = http.batch(more_urls, 50, ph2)
        print("Got {more_responses.len} additional responses")

        for r in more_responses {
            if r.status == 200 {
                var pr = tallow.json.parse(r.body)
                pr match {
                    Ok(json) -> {
                        var items = json["data"]
                        if items != nil {
                            for item in items {
                                all_products.push(item)
                            }
                        }
                    }
                    Err(e) -> {}
                }
            }
        }
    }

    print("Total products fetched: {all_products.len}")

    // Extract and write CSV
    var out = []
    out.push("upc|name|brand|description|category|department|aisle|snap|organic|size|price|calories|protein|fat|carbs|sugar|sodium|fiber|cholesterol|ingredients|allergens|declarations|country|rating|reviews|temperature")

    for p in all_products {
        var upc = p["upc"]
        if upc == nil { upc = "" }
        var name = p["description"]
        if name == nil { name = "" }
        var brand = p["brand"]
        if brand == nil { brand = "" }
        var snap = p["snapEligible"]
        if snap == nil { snap = false }
        var organic_claim = p["organicClaimName"]
        if organic_claim == nil { organic_claim = "NO" }
        var country = p["countryOrigin"]
        if country == nil { country = "" }

        // Category
        var cats = p["categories"]
        var category = ""
        if cats != nil {
            for c in cats {
                if category == "" { category = c }
                else { category = "{category},{c}" }
            }
        }

        // Aisle
        var aisles = p["aisleLocations"]
        var aisle = ""
        if aisles != nil {
            for al in aisles {
                var desc = al["description"]
                if desc != nil {
                    if aisle == "" { aisle = desc }
                }
            }
        }

        // Size + Price from items
        var size = ""
        var price = ""
        var items_arr = p["items"]
        if items_arr != nil {
            for itm in items_arr {
                var s = itm["size"]
                if s != nil { size = s }
                var pr = itm["price"]
                if pr != nil {
                    var reg = pr["regular"]
                    if reg != nil { price = "{reg}" }
                }
            }
        }

        // Nutrition
        var cal = ""
        var pro = ""
        var ft = ""
        var cb = ""
        var sg = ""
        var sd = ""
        var fb = ""
        var chol = ""
        var ingredients = ""

        var nutri = p["nutritionInformation"]
        if nutri != nil {
            for ni in nutri {
                var ing_stmt = ni["ingredientStatement"]
                if ing_stmt != nil {
                    ingredients = ing_stmt
                    ingredients = ingredients.replace("|", " ")
                }
                var nutrients = ni["nutrients"]
                if nutrients != nil {
                    for n in nutrients {
                        var code = n["code"]
                        var qty = n["quantity"]
                        if code == "ENER-" { if qty != nil { cal = "{qty}" } }
                        if code == "PRO-" { if qty != nil { pro = "{qty}" } }
                        if code == "FAT" { if qty != nil { ft = "{qty}" } }
                        if code == "CHO-" { if qty != nil { cb = "{qty}" } }
                        if code == "SUGAR" { if qty != nil { sg = "{qty}" } }
                        if code == "NA" { if qty != nil { sd = "{qty}" } }
                        if code == "FIBTSW" { if qty != nil { fb = "{qty}" } }
                        if code == "CHOL-" { if qty != nil { chol = "{qty}" } }
                    }
                }
            }
        }

        // Allergens
        var allergens_str = ""
        var allergen_list = p["allergens"]
        if allergen_list != nil {
            for al in allergen_list {
                var an = al["name"]
                if an != nil {
                    if allergens_str == "" { allergens_str = an }
                    else { allergens_str = "{allergens_str},{an}" }
                }
            }
        }

        // Declarations (kosher, etc)
        var decl_str = ""
        var decls = p["manufacturerDeclarations"]
        if decls != nil {
            for d in decls {
                if decl_str == "" { decl_str = d }
                else { decl_str = "{decl_str},{d}" }
            }
        }

        // Rating
        var rating = ""
        var reviews = ""
        var rr = p["ratingsAndReviews"]
        if rr != nil {
            var avg = rr["averageOverallRating"]
            if avg != nil { rating = "{avg}" }
            var cnt = rr["totalReviewCount"]
            if cnt != nil { reviews = "{cnt}" }
        }

        // Temperature
        var temp = ""
        var t = p["temperature"]
        if t != nil {
            var ind = t["indicator"]
            if ind != nil { temp = ind }
        }

        out.push("{upc}|{name}|{brand}|{name}|{category}|{aisle}|{aisle}|{snap}|{organic_claim}|{size}|{price}|{cal}|{pro}|{ft}|{cb}|{sg}|{sd}|{fb}|{chol}|{ingredients}|{allergens_str}|{decl_str}|{country}|{rating}|{reviews}|{temp}")
    }

    var output_text = out.join("\n")
    write_file("hackthecart/import/data/kroger_full.csv", output_text)
    print("DONE — {all_products.len} products written to kroger_full.csv")
}
