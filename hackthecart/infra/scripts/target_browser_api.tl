// TARGET — Direct browser navigation to Redsky API
// The browser has valid cookies, so navigating to the API URL should work

@sanitizer
fn clean(data: String) -> String {
    data
}

@legal(basis: .public_data, purpose: "grocery price research", personal_data: false, jurisdiction: [.us], robots_txt: .respect, rate_limit: 3.per_second)
@stealth(profile: .chrome_windows, evasions: .all)
fn main() {
    print("=== TARGET BROWSER API ===")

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

    // First visit Target to get cookies
    page.goto("https://www.target.com")
    page.wait_for_timeout(5000)

    // Now navigate to the API directly — browser carries cookies
    page.goto("https://redsky.target.com/redsky_aggregations/v1/web/plp_search_v2?key=ff457966e64d5e877fdbad070f276d18ecec4a01&channel=WEB&keyword=milk&count=24&store_id=2088&pricing_store_id=2088&page=%2Fs%2Fmilk&default_purchasability_filter=true")
    page.wait_for_timeout(3000)

    let body = match page.evaluate('document.body.innerText') {
        Ok(v) -> v
        Err(e) -> "FAILED"
    }
    print("Body length: {body.len()}")
    let preview = body.slice(0, 1000)
    print(preview)

    print("=== DONE ===")
    BrowserPool.shutdown(pool)
}
