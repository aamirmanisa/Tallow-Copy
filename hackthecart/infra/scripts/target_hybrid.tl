// TARGET HYBRID SCRAPER — Browser solves Akamai, then stealth HTTP for speed
// Step 1: Chrome CDP visits Target, Akamai JS executes, cookies generated
// Step 2: Extract cookies
// Step 3: Use stealth_fetch with those cookies for bulk requests

@legal(basis: .public_data, purpose: "grocery price research", personal_data: false, jurisdiction: [.us], robots_txt: .respect, rate_limit: 3.per_second)
@stealth(profile: .chrome_windows, evasions: .all)
fn main() {
    print("=== TARGET HYBRID SCRAPER ===")
    print("Step 1: Chrome solves Akamai challenge...")

    // Launch headed Chrome to solve Akamai
    let pool_result = BrowserPool.create(1, 100, false)
    let pool = match pool_result {
        Ok(p) -> p
        Err(e) -> { print("Pool failed: {e}"); return }
    }
    let page_result = BrowserPool.acquire(pool)
    let page = match page_result {
        Ok(p) -> p
        Err(e) -> { print("Acquire failed: {e}"); return }
    }

    // Visit Target to trigger Akamai JS sensor
    page.goto("https://www.target.com/c/milk-dairy-breakfast/-/N-k52hw?lnk=snav_rd_milk")
    page.wait_for_timeout(5000)

    // Get cookies
    let cookies = page.cookies()
    print("Step 2: Cookies extracted")
    print(cookies)

    // Get page title to verify we got past Akamai
    let title = match page.evaluate('document.title') {
        Ok(v) -> v
        Err(e) -> "FAILED"
    }
    print("Page title: {title}")

    // Now test if Redsky API works with these cookies in browser
    let api_test = match page.evaluate('fetch("https://redsky.target.com/redsky_aggregations/v1/web/plp_search_v2?key=ff457966e64d5e877fdbad070f276d18ecec4a01&channel=WEB&keyword=milk&count=5&store_id=2088&pricing_store_id=2088&page=%2Fs%2Fmilk&default_purchasability_filter=true").then(r=>r.json()).then(d=>JSON.stringify({count: d?.data?.search?.products?.length || 0}))') {
        Ok(v) -> v
        Err(e) -> "FAILED"
    }
    print("API test from browser: {api_test}")

    print("=== DONE ===")
    BrowserPool.shutdown(pool)
}
