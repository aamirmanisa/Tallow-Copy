// Scrape price error / deal accounts and Amazon for glitch deals

@legal(
    basis: .public_data,
    purpose: "research publicly posted consumer deals and price errors",
    personal_data: false,
    jurisdiction: [.us],
    robots_txt: .respect,
    rate_limit: 1.per_second
)
@stealth(profile: .chrome_windows, evasions: .all)
fn main() {
    let browser = Browser.launch(false)
    let page = browser.new_page()
    page.apply_stealth("chrome_windows")
    page.enable_plugins("balanced")

    print("=== TALLOW DEAL SCRAPER ===")
    print("")

    // ─── TWITTER/X DEAL ACCOUNTS ───
    print(">>> SCRAPING: @GlitchedDeals (541K followers)")
    page.goto("https://x.com/glitcheddeals")
    page.wait_for_timeout(6000)
    page.scroll_to_bottom()
    page.wait_for_timeout(3000)
    let glitched = page.evaluate("document.body.innerText.slice(0, 8000)")
    print(glitched)
    print("")
    print("---")
    print("")

    print(">>> SCRAPING: @PriceErrors (184K followers)")
    page.goto("https://x.com/priceerrors")
    page.wait_for_timeout(6000)
    page.scroll_to_bottom()
    page.wait_for_timeout(3000)
    let errors = page.evaluate("document.body.innerText.slice(0, 8000)")
    print(errors)
    print("")
    print("---")
    print("")

    print(">>> SCRAPING: @Pricerrors")
    page.goto("https://x.com/pricerrors")
    page.wait_for_timeout(6000)
    page.scroll_to_bottom()
    page.wait_for_timeout(3000)
    let errs2 = page.evaluate("document.body.innerText.slice(0, 8000)")
    print(errs2)
    print("")
    print("---")
    print("")

    // ─── AMAZON DEAL PAGES ───
    print(">>> SCRAPING: Amazon Today's Deals")
    page.goto("https://www.amazon.com/deals")
    page.wait_for_timeout(5000)
    let deals = page.evaluate("document.body.innerText.slice(0, 6000)")
    print(deals)
    print("")
    print("---")
    print("")

    print(">>> SCRAPING: Amazon Outlet (clearance/overstock)")
    page.goto("https://www.amazon.com/outlet")
    page.wait_for_timeout(5000)
    let outlet = page.evaluate("document.body.innerText.slice(0, 6000)")
    print(outlet)
    print("")
    print("---")
    print("")

    print(">>> SCRAPING: Amazon Warehouse Deals")
    page.goto("https://www.amazon.com/b?node=10158976011")
    page.wait_for_timeout(5000)
    let warehouse = page.evaluate("document.body.innerText.slice(0, 6000)")
    print(warehouse)
    print("")
    print("---")
    print("")

    // ─── DEAL AGGREGATORS ───
    print(">>> SCRAPING: Slickdeals Front Page")
    page.goto("https://slickdeals.net/deals/")
    page.wait_for_timeout(5000)
    let slick = page.evaluate("document.body.innerText.slice(0, 6000)")
    print(slick)
    print("")
    print("---")
    print("")

    print(">>> SCRAPING: Reddit r/GlitchDeals")
    page.goto("https://old.reddit.com/r/GlitchDeals/new/")
    page.wait_for_timeout(5000)
    let reddit = page.evaluate("document.body.innerText.slice(0, 6000)")
    print(reddit)
    print("")
    print("---")
    print("")

    // ─── EXTRACT LINKS FROM TWITTER POSTS ───
    print(">>> EXTRACTING DEAL LINKS FROM @GlitchedDeals")
    page.goto("https://x.com/glitcheddeals")
    page.wait_for_timeout(6000)
    let links = page.evaluate("Array.from(document.querySelectorAll('a[href]')).map(a => a.href).filter(h => h.includes('amazon.com') || h.includes('walmart.com') || h.includes('target.com') || h.includes('bestbuy.com') || h.includes('t.co')).join('\\n')")
    print("Deal links found:")
    print(links)

    browser.close()
    print("")
    print("=== SCRAPE COMPLETE ===")
}
