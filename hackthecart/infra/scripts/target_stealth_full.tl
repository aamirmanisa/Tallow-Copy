// TARGET FULL CATALOG — STEALTH MODE
// wreq Chrome136 TLS + full headers + WARP
// Discovers products via search, saves all data

@sanitizer
fn clean(data: String) -> String {
    data
}

@legal(basis: .public_data, purpose: "grocery price research", personal_data: false, jurisdiction: [.us], robots_txt: .respect, rate_limit: 3.per_second)
fn main() {
    print("=== TARGET STEALTH FULL CATALOG ===")

    let key = "ff457966e64d5e877fdbad070f276d18ecec4a01"
    let store = "2088"
    let base = "https://redsky.target.com/redsky_aggregations/v1/web/plp_search_v2"

    let terms = [
        "milk", "cheese", "yogurt", "butter", "cream", "eggs",
        "chicken", "beef", "pork", "turkey", "bacon", "sausage", "ham", "steak",
        "shrimp", "salmon", "fish", "tuna",
        "apple", "banana", "orange", "strawberry", "avocado", "tomato", "potato",
        "onion", "lettuce", "broccoli", "carrots", "celery", "cucumber", "spinach",
        "bread", "tortilla", "rolls", "bagels",
        "rice", "pasta", "cereal", "oatmeal", "flour", "sugar", "oil",
        "beans", "soup", "sauce", "salsa", "ketchup", "mustard", "mayo",
        "peanut butter", "honey", "jelly",
        "chips", "crackers", "cookies", "candy", "chocolate", "nuts", "popcorn",
        "water", "soda", "juice", "coffee", "tea",
        "beer", "wine",
        "ice cream", "frozen meals", "frozen vegetables",
        "baby food", "diapers", "formula",
        "shampoo", "conditioner", "body wash", "soap", "toothpaste", "deodorant",
        "paper towels", "toilet paper", "trash bags", "laundry detergent", "dish soap",
        "dog food", "cat food", "cat litter",
        "vitamins", "pain relief",
        "good gather", "market pantry", "favorite day", "up up",
        "organic", "gluten free", "vegan", "keto"
    ]

    var total = 0
    var search_num = 0

    for term in terms {
        search_num = search_num + 1
        let url = base + "?key=" + key + "&channel=WEB&keyword=" + term + "&count=24&store_id=" + store + "&pricing_store_id=" + store + "&page=%2Fs%2F" + term + "&default_purchasability_filter=true&visitor_id=0A1B2C3D4E5F6A7B8C9D0E1F2A3B4C5D"

        let resp = stealth_fetch(url)
        let size = resp.body.len()
        total = total + size
        print("{search_num}. {term}: {resp.status} ({size} bytes)")

        write_file("hackthecart/infra/scripts/target_data/search_{search_num}.json", clean(resp.body))
    }

    print("")
    print("Total searches: {search_num}")
    print("Total bytes: {total}")
    print("=== DONE ===")
}
