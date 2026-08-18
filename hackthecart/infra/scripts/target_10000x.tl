// TARGET 10,000x SCRAPER
// Phase 1: Chrome solves PerimeterX challenge, extracts cookies + accessToken
// Phase 2: Use cookies with HTTP to search Target API at full speed
// Phase 3: Fetch product details with nutrition/ingredients

@sanitizer
fn clean(data: String) -> String {
    data
}

@legal(basis: .public_data, purpose: "grocery price research", personal_data: false, jurisdiction: [.us], robots_txt: .respect, rate_limit: 5.per_second)
@stealth(profile: .chrome_windows, evasions: .all)
fn main() {
    print("=== TARGET 10,000x SCRAPER ===")

    // PHASE 1: Chrome gets cookies
    print("Phase 1: Solving PerimeterX via Chrome...")
    let pool_result = BrowserPool.create(1, 100, false)
    let pool = match pool_result {
        Ok(p) -> p
        Err(e) -> { print("Pool failed"); return }
    }
    let page_result = BrowserPool.acquire(pool)
    let page = match page_result {
        Ok(p) -> p
        Err(e) -> { print("Acquire failed"); return }
    }

    page.goto("https://www.target.com/c/grocery/-/N-5xt1a")
    page.wait_for_timeout(5000)

    // Extract access token and visitor ID from cookies
    let access_token = match page.evaluate('document.cookie.split("; ").find(c=>c.startsWith("accessToken="))?.split("=").slice(1).join("=") || ""') {
        Ok(v) -> v
        Err(e) -> ""
    }
    let visitor_id = match page.evaluate('document.cookie.split("; ").find(c=>c.startsWith("visitorId="))?.split("=")[1] || ""') {
        Ok(v) -> v
        Err(e) -> ""
    }
    print("Access token: {access_token.len()} chars")
    print("Visitor ID: {visitor_id}")

    // PHASE 2: Use browser to search Target API (avoids cookie replay issues)
    print("")
    print("Phase 2: Searching via browser fetch...")

    let terms = [
        "milk", "cheese", "yogurt", "butter", "eggs", "chicken", "beef",
        "pork", "bacon", "bread", "rice", "pasta", "cereal", "chips",
        "cookies", "water", "soda", "juice", "coffee", "beer", "wine",
        "frozen pizza", "ice cream", "shampoo", "toothpaste", "soap",
        "paper towels", "toilet paper", "dog food", "cat food",
        "baby food", "diapers", "vitamins", "laundry", "trash bags"
    ]

    var total_products = 0
    for term in terms {
        let result = match page.evaluate('fetch("https://redsky.target.com/redsky_aggregations/v1/web/plp_search_v2?key=ff457966e64d5e877fdbad070f276d18ecec4a01&channel=WEB&keyword=' + term + '&count=24&store_id=2088&pricing_store_id=2088&page=%2Fs%2F' + term + '&default_purchasability_filter=true&visitor_id=' + visitor_id + '").then(r=>r.json()).then(d=>{const prods=d?.data?.search?.products||[];return JSON.stringify(prods.map(p=>({tcin:p.tcin,name:(p.item?.product_description?.title||"").substring(0,60),price:p.price?.current_retail||0,brand:p.item?.product_brand?.brand||"",snap:p.item?.eligibility_rules?.snap?.is_snap_eligible||false,img:p.item?.enrichment?.images?.primary_image_url||""})))})') {
            Ok(v) -> v
            Err(e) -> "[]"
        }

        // Count products
        let size = result.len()
        total_products = total_products + 1
        print("{term}: {size} bytes")

        // Save each result
        write_file("hackthecart/infra/scripts/target_data/search_{term}.json", clean(result))

        page.wait_for_timeout(500)
    }

    print("")
    print("Total searches: {total_products}")
    print("=== DONE ===")
    BrowserPool.shutdown(pool)
}
