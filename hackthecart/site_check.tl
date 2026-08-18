// TALLOW SITE CHECKER — verify hackthecart.com is working correctly
// Tests: search, departments, filters, store pages, prices, nutrition

@legal(
    basis: .public_data,
    purpose: "site health verification",
    personal_data: false,
    jurisdiction: [.us],
    robots_txt: .respect,
    rate_limit: 10.per_second
)
@stealth(profile: .chrome_windows, evasions: .all)
fn main() {
    print("=== TALLOW SITE CHECKER ===")
    print("")

    let pool_result = BrowserPool.create(1, 100, false)
    let pool = match pool_result {
        Ok(p) -> p
        Err(e) -> {
            print("Pool failed")
            return
        }
    }

    let page_result = BrowserPool.acquire(pool)
    let page = match page_result {
        Ok(p) -> p
        Err(e) -> {
            print("Acquire failed")
            return
        }
    }

    // Test 1: Homepage
    print("TEST 1: Homepage")
    page.goto("https://hackthecart.com")
    page.wait_for_timeout(3000)
    let title_result = page.evaluate('document.title')
    let title = match title_result {
        Ok(t) -> t
        Err(e) -> "FAILED"
    }
    print(title)

    // Test 2: Search for milk
    print("")
    print("TEST 2: Search milk")
    page.goto("https://hackthecart.com/search?q=milk")
    page.wait_for_timeout(4000)
    let milk_result = page.evaluate('document.querySelectorAll("[class*=card], [class*=product], [class*=hit], [class*=result]").length')
    let milk_count = match milk_result {
        Ok(n) -> n
        Err(e) -> 0
    }
    print(milk_count)

    // Test 3: Search for chicken
    print("")
    print("TEST 3: Search chicken")
    page.goto("https://hackthecart.com/search?q=chicken")
    page.wait_for_timeout(4000)
    let chicken_result = page.evaluate('document.querySelectorAll("[class*=card], [class*=product], [class*=hit], [class*=result]").length')
    let chicken_count = match chicken_result {
        Ok(n) -> n
        Err(e) -> 0
    }
    print(chicken_count)

    // Test 4: H-E-B store page
    print("")
    print("TEST 4: H-E-B store page")
    page.goto("https://hackthecart.com/store/heb")
    page.wait_for_timeout(4000)
    let heb_result = page.evaluate('document.querySelectorAll("[class*=card], [class*=product], [class*=hit], [class*=result]").length')
    let heb_count = match heb_result {
        Ok(n) -> n
        Err(e) -> 0
    }
    print(heb_count)

    // Test 5: Kroger store page
    print("")
    print("TEST 5: Kroger store page")
    page.goto("https://hackthecart.com/store/kroger")
    page.wait_for_timeout(4000)
    let kroger_result = page.evaluate('document.querySelectorAll("[class*=card], [class*=product], [class*=hit], [class*=result]").length')
    let kroger_count = match kroger_result {
        Ok(n) -> n
        Err(e) -> 0
    }
    print(kroger_count)

    // Test 6: Check prices visible
    print("")
    print("TEST 6: Prices visible")
    page.goto("https://hackthecart.com/search?q=eggs")
    page.wait_for_timeout(4000)
    let price_result = page.evaluate('document.body.innerText.match(/\\$\\d+\\.\\d{2}/g)?.length || 0')
    let price_count = match price_result {
        Ok(n) -> n
        Err(e) -> 0
    }
    print(price_count)

    // Test 7: Department filters exist
    print("")
    print("TEST 7: Department filters")
    let dept_result = page.evaluate('document.body.innerText.includes("Produce") && document.body.innerText.includes("Dairy") && document.body.innerText.includes("Meat")')
    let has_depts = match dept_result {
        Ok(b) -> b
        Err(e) -> 0
    }
    print(has_depts)

    // Test 8: Page body text sample
    print("")
    print("TEST 8: Body text sample")
    let body_result = page.evaluate('document.body.innerText.substring(0, 300)')
    let body = match body_result {
        Ok(t) -> t
        Err(e) -> "FAILED"
    }
    print(body)

    print("")
    print("=== TALLOW SITE CHECK COMPLETE ===")
    BrowserPool.shutdown(pool)
}
