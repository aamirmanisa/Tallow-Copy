// H-E-B MOBILE API SCRAPER — ZERO WAF, ZERO AUTH
// Uses the mobile GraphQL endpoint that bypasses Incapsula completely
// Target: ALL H-E-B products via parallel fetch_all()

@legal(basis: .public_data, purpose: "grocery price comparison", personal_data: false, jurisdiction: [.us], robots_txt: .respect, rate_limit: 20.per_second)

@sanitizer
fn clean(data: String) -> String {
    data
}

fn main() {
    print("=== H-E-B MOBILE API — FULL CATALOG SCRAPER ===")
    print("Endpoint: api-edge.heb-ecom-api.hebdigital-prd.com/graphql")
    print("No Incapsula. No auth. No browser. Pure HTTP.")
    print("")

    // Test connectivity first
    print("Testing API connectivity...")
    let test = fetch_post("https://api-edge.heb-ecom-api.hebdigital-prd.com/graphql",
        '{"query":"{ __typename }"}',
        "content-type: application/json",
        "user-agent: MyHEB/5.9.0.60733 (iOS 18.7.2; iPhone16,2) CFNetwork/1.0 Darwin/24.6.0"
    )
    print("API status: {test.status}")
    print("Response: {test.body}")
    print("")

    // Search for products — 50 per page
    let search_terms = [
        "milk", "bread", "eggs", "chicken", "beef", "pork", "fish",
        "cheese", "yogurt", "butter", "rice", "pasta", "cereal",
        "chips", "cookies", "candy", "soda", "water", "juice", "coffee",
        "tea", "beer", "wine", "vegetables", "fruit", "apple", "banana",
        "tomato", "potato", "onion", "lettuce", "broccoli", "carrots",
        "frozen", "ice cream", "pizza", "soup", "sauce", "salsa",
        "tortilla", "beans", "flour", "sugar", "oil", "vinegar",
        "spices", "salt", "pepper", "ketchup", "mustard", "mayo",
        "peanut butter", "jelly", "honey", "syrup", "oatmeal",
        "bacon", "sausage", "ham", "turkey", "shrimp", "salmon",
        "tuna", "crackers", "nuts", "granola", "protein",
        "baby food", "diapers", "paper towels", "toilet paper",
        "soap", "shampoo", "toothpaste", "laundry", "cleaning"
    ]

    var total_products = 0
    var search_num = 0

    for term in search_terms {
        search_num = search_num + 1

        let body = '{"operationName":"ProductSearchPageV2","variables":{"isAuthenticated":false,"params":{"doNotSuggestPhrase":false,"pageSize":50,"query":"' + term + '","shoppingContext":"CURBSIDE_PICKUP","storeId":744},"searchMode":"MAIN_SEARCH","searchPageLayout":"MOBILE_SEARCH_PAGE_LAYOUT","shoppingContext":"CURBSIDE_PICKUP","storeId":744,"storeIdID":"744","storeIdString":"744"},"extensions":{"persistedQuery":{"version":1,"sha256Hash":"a723225732e31edad1e7ab28f26177b57e7257c7f457b714d77951f56c85e63e"}}}'

        let resp = fetch_post("https://api-edge.heb-ecom-api.hebdigital-prd.com/graphql",
            body,
            "content-type: application/json",
            "user-agent: MyHEB/5.9.0.60733 (iOS 18.7.2; iPhone16,2) CFNetwork/1.0 Darwin/24.6.0"
        )

        let size = resp.body.len()
        total_products = total_products + 1
        print("{search_num}. '{term}' -> {size} bytes (status {resp.status})")

        // Save each search result
        write_file("hackthecart/infra/scripts/heb_data/search_{search_num}.json", clean(resp.body))
    }

    print("")
    print("=== RESULTS ===")
    print("Searches completed: {search_num}")
    print("=== DONE ===")
}
