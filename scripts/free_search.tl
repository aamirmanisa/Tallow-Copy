// FREE multi-engine search — no proxies, no paid APIs

@legal(
    basis: .public_data,
    purpose: "research trending consumer products in local area",
    personal_data: false,
    jurisdiction: [.us],
    robots_txt: .respect,
    rate_limit: 1.per_second
)
@stealth(profile: .chrome_windows, evasions: .all)
fn main() {
    let browser = Browser.launch(true)
    let page = browser.new_page()
    page.apply_stealth("chrome_windows")
    page.enable_plugins("balanced")

    print("=== TALLOW FREE MULTI-ENGINE SEARCH ===")
    print("Query: trending products near 77406 Richmond Sugar Land TX")
    print("")

    // ENGINE 1: Bing
    page.goto("https://www.bing.com/search?q=trending+products+near+77406+Richmond+Sugar+Land+TX+2026")
    page.wait_for_timeout(4000)
    let bing = page.evaluate("document.body.innerText.slice(0, 3000)")
    print("=== BING ===")
    print(bing)
    print("")

    // ENGINE 2: Brave Search
    page.goto("https://search.brave.com/search?q=top+selling+products+Houston+TX+77406+2026")
    page.wait_for_timeout(4000)
    let brave = page.evaluate("document.body.innerText.slice(0, 3000)")
    print("=== BRAVE ===")
    print(brave)
    print("")

    // ENGINE 3: Yahoo
    page.goto("https://search.yahoo.com/search?p=best+selling+products+near+77406+Sugar+Land+Houston+TX")
    page.wait_for_timeout(4000)
    let yahoo = page.evaluate("document.body.innerText.slice(0, 3000)")
    print("=== YAHOO ===")
    print(yahoo)
    print("")

    // ENGINE 4: Google Trends TX Shopping
    page.goto("https://trends.google.com/trending?geo=US-TX&hours=720&category=18")
    page.wait_for_timeout(5000)
    let trends = page.evaluate("document.body.innerText.slice(0, 2000)")
    print("=== GOOGLE TRENDS ===")
    print(trends)
    print("")

    // ENGINE 5: Amazon Best Sellers
    page.goto("https://www.amazon.com/gp/bestsellers/")
    page.wait_for_timeout(4000)
    let amazon = page.evaluate("document.body.innerText.slice(0, 4000)")
    print("=== AMAZON ===")
    print(amazon)

    browser.close()
    print("")
    print("=== 5 ENGINES, $0 COST ===")
}
