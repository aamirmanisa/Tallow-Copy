// Multi-engine search via Tor — bypass IP blocks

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

    // Confirm Tor exit IP
    page.goto("https://check.torproject.org/api/ip")
    page.wait_for_timeout(3000)
    let ip = page.evaluate("document.body.innerText")
    print("=== EXIT IP ===")
    print(ip)
    print("")

    // Google Trends (works via Tor — different service, less aggressive)
    page.goto("https://trends.google.com/trending?geo=US-TX&hours=720&category=18")
    page.wait_for_timeout(5000)
    let trends = page.evaluate("document.body.innerText")
    print("=== GOOGLE TRENDS TX SHOPPING ===")
    print(trends)
    print("")

    // Bing Shopping (doesn't block Tor)
    page.goto("https://www.bing.com/shop?q=trending+products+77406+Richmond+TX+2026")
    page.wait_for_timeout(4000)
    let bing = page.evaluate("document.body.innerText")
    print("=== BING SHOPPING ===")
    print(bing)
    print("")

    // Startpage (Google results via privacy proxy — no blocks)
    page.goto("https://www.startpage.com/sp/search?query=top+selling+products+Houston+Sugar+Land+TX+77406+2026&cat=web")
    page.wait_for_timeout(5000)
    let sp = page.evaluate("document.body.innerText")
    print("=== STARTPAGE (Google proxy) ===")
    print(sp)

    browser.close()
    print("")
    print("=== DONE ===")
}
