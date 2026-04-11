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

    print("=== SAMS CLUB TEST ===")
    print("")

    // Test 1: Flipp API (confirmed working)
    print("[1/4] Flipp API for Sams Club...")
    p.goto("https://backflipp.wishabi.com/flipp/items/search?postal_code=77406&q=coca+cola&locale=en-us&merchant_id=3341")
    p.wait_for_timeout(5000)
    let flipp = p.evaluate("document.body.innerText.slice(0, 2000)")
    print(flipp)
    print("")

    // Test 2: Sams Club headed with warmup
    print("[2/4] Sams Club — warm up first...")
    p.goto("https://www.samsclub.com")
    p.wait_for_timeout(10000)
    let home = p.evaluate("document.title")
    print("Home title: ")
    print(home)
    print("")

    // Test 3: Search after warmup
    print("[3/4] Sams Club — search...")
    p.goto("https://www.samsclub.com/s/coca+cola")
    p.wait_for_timeout(12000)
    let search = p.evaluate("document.body.innerText.slice(0, 3000)")
    print(search)
    print("")

    // Test 4: Sams Club API endpoint
    print("[4/4] Sams Club API...")
    p.goto("https://www.samsclub.com/api/node/vivaldi/v2/navigate/search?sourceType=1&searchTerm=coca+cola&clubId=6342&limit=5")
    p.wait_for_timeout(8000)
    let api = p.evaluate("document.body.innerText.slice(0, 3000)")
    print(api)

    browser.close()
    print("")
    print("=== DONE ===")
}
