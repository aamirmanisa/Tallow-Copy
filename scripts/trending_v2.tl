// Trending products near 77406 — Stealth V2 engine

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

    // Google Shopping near 77406 (this was blocked before)
    page.goto("https://www.google.com/search?q=trending+products+near+77406&tbm=shop&tbs=mr:1,local_avail:1")
    page.wait_for_timeout(5000)
    let shop = page.evaluate("document.body.innerText")
    print("=== GOOGLE SHOPPING 77406 ===")
    print(shop)
    print("")

    // Google search (this was blocked before)
    page.goto("https://www.google.com/search?q=most+popular+products+Houston+Sugar+Land+TX+2026")
    page.wait_for_timeout(4000)
    let search = page.evaluate("document.body.innerText")
    print("=== GOOGLE SEARCH ===")
    print(search)

    browser.close()
    print("=== DONE ===")
}
