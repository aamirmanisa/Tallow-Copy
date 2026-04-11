@legal(
    basis: .public_data,
    purpose: "research publicly listed product pricing",
    personal_data: false,
    jurisdiction: [.us],
    robots_txt: .respect,
    rate_limit: 1.per_second
)
@stealth(profile: .chrome_windows, evasions: .all)
fn main() {
    let browser = Browser.launch(false)
    let p = browser.new_page()
    p.apply_stealth("chrome_windows")
    p.enable_plugins("balanced")

    print("=== COSTCO BYPASS TEST ===")
    print("")

    // Test 1: Flipp API for Costco
    print("[1/5] Flipp API — Costco...")
    p.goto("https://backflipp.wishabi.com/flipp/items/search?postal_code=77406&q=coca+cola&locale=en-us")
    p.wait_for_timeout(5000)
    let flipp = p.evaluate("document.body.innerText.slice(0, 2000)")
    print(flipp)
    print("")

    // Test 2: CostcoInsider (WordPress, no anti-bot)
    print("[2/5] CostcoInsider.com...")
    p.goto("https://cocoeast.net/")
    p.wait_for_timeout(6000)
    let insider = p.evaluate("document.body.innerText.slice(0, 2000)")
    print(insider)
    print("")

    // Test 3: Costco headed with full warmup
    print("[3/5] Costco.com — headed with warmup...")
    p.goto("https://www.google.com")
    p.wait_for_timeout(3000)
    p.goto("https://www.youtube.com")
    p.wait_for_timeout(3000)
    p.goto("https://www.costco.com")
    p.wait_for_timeout(15000)
    let costco_home = p.evaluate("document.title")
    print("Costco title: ")
    print(costco_home)
    print("")

    // Test 4: Costco search after warmup
    print("[4/5] Costco search...")
    p.goto("https://www.costco.com/CatalogSearch?dept=All&keyword=coca+cola")
    p.wait_for_timeout(12000)
    let costco_search = p.evaluate("document.body.innerText.slice(0, 3000)")
    print(costco_search)
    print("")

    // Test 5: Instacart for Costco
    print("[5/5] Instacart — Costco...")
    p.goto("https://www.instacart.com/store/costco/search/coca+cola")
    p.wait_for_timeout(10000)
    let insta = p.evaluate("document.body.innerText.slice(0, 3000)")
    print(insta)

    browser.close()
    print("")
    print("=== DONE ===")
}
