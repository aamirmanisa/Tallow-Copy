// Trending products search near 77406 (Richmond/Sugar Land, TX)

@legal(
    basis: .public_data,
    purpose: "research trending consumer products in local area",
    personal_data: false,
    jurisdiction: [.us],
    robots_txt: .respect,
    rate_limit: 2.per_second
)
@stealth(profile: .chrome_windows, evasions: .all)
fn main() {
    let browser = Browser.launch(true)
    let page = browser.new_page()

    page.apply_stealth("chrome_windows")
    page.enable_plugins("balanced")

    // Google Trends - trending searches in Texas, Shopping category
    page.goto("https://trends.google.com/trending?geo=US-TX&hours=720&category=18")
    page.wait_for_timeout(5000)
    let trends_html = page.evaluate("document.body.innerText")
    print("=== GOOGLE TRENDS TX SHOPPING (Last 30 days) ===")
    print(trends_html)
    print("")

    // Google Shopping trending near 77406
    page.goto("https://www.google.com/search?q=best+selling+products+near+77406+Richmond+TX&tbm=shop")
    page.wait_for_timeout(4000)
    let shop_html = page.evaluate("document.body.innerText")
    print("=== GOOGLE SHOPPING NEAR 77406 ===")
    print(shop_html)
    print("")

    // Amazon Best Sellers
    page.goto("https://www.amazon.com/gp/bestsellers/")
    page.wait_for_timeout(4000)
    let amazon_html = page.evaluate("document.body.innerText")
    print("=== AMAZON BEST SELLERS ===")
    print(amazon_html)
    print("")

    // Google search for what people search for locally
    page.goto("https://www.google.com/search?q=top+trending+products+people+are+buying+Houston+TX+area+2026")
    page.wait_for_timeout(3000)
    let google_html = page.evaluate("document.body.innerText")
    print("=== GOOGLE SEARCH - TRENDING PRODUCTS HOUSTON TX ===")
    print(google_html)

    browser.close()
    print("")
    print("=== SCAN COMPLETE ===")
}
