// H-E-B MOBILE API — TALLOW VERSION
// Tests fetch_post + fetch_all_post for GraphQL

@legal(basis: .public_data, purpose: "grocery price comparison", personal_data: false, jurisdiction: [.us], robots_txt: .respect, rate_limit: 50.per_second)

@sanitizer
fn clean(data: String) -> String {
    data
}

fn make_search_body(query: String) -> String {
    '{"operationName":"ProductSearchPageV2","variables":{"isAuthenticated":false,"params":{"doNotSuggestPhrase":false,"pageSize":50,"query":"' + query + '","shoppingContext":"CURBSIDE_PICKUP","storeId":744},"searchMode":"MAIN_SEARCH","searchPageLayout":"MOBILE_SEARCH_PAGE_LAYOUT","shoppingContext":"CURBSIDE_PICKUP","storeId":744,"storeIdID":"744","storeIdString":"744"},"extensions":{"persistedQuery":{"version":1,"sha256Hash":"a723225732e31edad1e7ab28f26177b57e7257c7f457b714d77951f56c85e63e"}}}'
}

fn main() {
    print("=== H-E-B TALLOW API TEST ===")

    let api = "https://api-edge.heb-ecom-api.hebdigital-prd.com/graphql"

    // Test 1: Single fetch_post
    print("Test 1: fetch_post...")
    let resp = fetch_post(api,
        '{"query":"{ __typename }"}',
        "content-type: application/json",
        "user-agent: MyHEB/5.9.0.60733 (iOS 18.7.2; iPhone16,2) CFNetwork/1.0 Darwin/24.6.0"
    )
    print("Status: {resp.status}")
    print("Body: {resp.body}")

    // Test 2: Search for milk
    print("")
    print("Test 2: Search milk...")
    let milk_body = make_search_body("milk")
    let milk = fetch_post(api, milk_body,
        "content-type: application/json",
        "user-agent: MyHEB/5.9.0.60733 (iOS 18.7.2; iPhone16,2) CFNetwork/1.0 Darwin/24.6.0"
    )
    print("Status: {milk.status}")
    print("Size: {milk.body.len()} bytes")

    // Test 3: Parallel search with fetch_all_post
    print("")
    print("Test 3: 26 parallel searches (a-z)...")
    let urls = [
        api, api, api, api, api, api, api, api, api, api,
        api, api, api, api, api, api, api, api, api, api,
        api, api, api, api, api, api
    ]
    let bodies = [
        make_search_body("a"), make_search_body("b"), make_search_body("c"),
        make_search_body("d"), make_search_body("e"), make_search_body("f"),
        make_search_body("g"), make_search_body("h"), make_search_body("i"),
        make_search_body("j"), make_search_body("k"), make_search_body("l"),
        make_search_body("m"), make_search_body("n"), make_search_body("o"),
        make_search_body("p"), make_search_body("q"), make_search_body("r"),
        make_search_body("s"), make_search_body("t"), make_search_body("u"),
        make_search_body("v"), make_search_body("w"), make_search_body("x"),
        make_search_body("y"), make_search_body("z")
    ]
    let results = fetch_all_post(urls, bodies,
        "content-type: application/json",
        "user-agent: MyHEB/5.9.0.60733 (iOS 18.7.2; iPhone16,2) CFNetwork/1.0 Darwin/24.6.0"
    )

    var total_bytes = 0
    var i = 0
    for r in results {
        i = i + 1
        total_bytes = total_bytes + r.body.len()
    }
    print("26 searches done: {total_bytes} bytes total")
    print("=== DONE ===")
}
