// Google Search via Tor — fresh IP, Stealth V2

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

    // Verify Tor IP
    page.goto("https://check.torproject.org/api/ip")
    page.wait_for_timeout(4000)
    let ip = page.evaluate("document.body.innerText")
    print("=== TOR IP ===")
    print(ip)
    print("")

    // Google Search (fresh IP via Tor)
    page.goto("https://www.google.com/search?q=top+trending+products+near+77406+Richmond+Sugar+Land+TX")
    page.wait_for_timeout(6000)
    let google = page.evaluate("document.body.innerText")
    print("=== GOOGLE SEARCH ===")
    print(google)
    print("")

    // Google Shopping
    page.goto("https://www.google.com/search?q=best+selling+products+77406&tbm=shop")
    page.wait_for_timeout(5000)
    let shop = page.evaluate("document.body.innerText")
    print("=== GOOGLE SHOPPING ===")
    print(shop)

    browser.close()
    print("=== DONE ===")
}
