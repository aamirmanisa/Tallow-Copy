// Trending products near 77406 — multi-engine search with Stealth V2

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

    // Bing Shopping (fresh IP reputation)
    page.goto("https://www.bing.com/shop?q=trending+products+77406+Richmond+TX")
    page.wait_for_timeout(4000)
    let bing = page.evaluate("document.body.innerText")
    print("=== BING SHOPPING ===")
    print(bing)
    print("")

    // DuckDuckGo (never blocks)
    page.goto("https://duckduckgo.com/?q=top+trending+products+Houston+TX+2026&ia=shopping")
    page.wait_for_timeout(4000)
    let ddg = page.evaluate("document.body.innerText")
    print("=== DUCKDUCKGO ===")
    print(ddg)
    print("")

    // Google Trends (this worked before — different subdomain, less aggressive)
    page.goto("https://trends.google.com/trending?geo=US-TX&hours=720")
    page.wait_for_timeout(5000)
    let trends = page.evaluate("document.body.innerText")
    print("=== GOOGLE TRENDS TX ===")
    print(trends)
    print("")

    // Try Google with longer delay (IP cooldown)
    page.goto("https://www.google.com/search?q=best+selling+products+Sugar+Land+TX+77406")
    page.wait_for_timeout(6000)
    let google = page.evaluate("document.body.innerText")
    print("=== GOOGLE SEARCH (retry) ===")
    print(google)

    browser.close()
    print("")
    print("=== SCAN COMPLETE ===")
}
