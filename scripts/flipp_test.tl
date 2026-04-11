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
    let browser = Browser.launch(true)
    let p = browser.new_page()
    p.apply_stealth("chrome_windows")
    p.enable_plugins("balanced")

    print("=== FLIPP API TEST ===")
    print("")

    // Test 1: Flipp search API endpoint
    print("[1/5] Flipp Search API — eggs near 77406...")
    p.goto("https://backflipp.wishabi.com/flipp/items/search?postal_code=77406&q=eggs&locale=en-us")
    p.wait_for_timeout(5000)
    let r1 = p.evaluate("document.body.innerText.slice(0, 3000)")
    print(r1)
    print("")

    // Test 2: Flipp search — milk
    print("[2/5] Flipp Search API — milk near 77406...")
    p.goto("https://backflipp.wishabi.com/flipp/items/search?postal_code=77406&q=milk&locale=en-us")
    p.wait_for_timeout(5000)
    let r2 = p.evaluate("document.body.innerText.slice(0, 3000)")
    print(r2)
    print("")

    // Test 3: Flipp search — chicken breast
    print("[3/5] Flipp Search API — chicken breast near 77406...")
    p.goto("https://backflipp.wishabi.com/flipp/items/search?postal_code=77406&q=chicken+breast&locale=en-us")
    p.wait_for_timeout(5000)
    let r3 = p.evaluate("document.body.innerText.slice(0, 3000)")
    print(r3)
    print("")

    // Test 4: Flipp flyers endpoint
    print("[4/5] Flipp Flyers API — near 77406...")
    p.goto("https://backflipp.wishabi.com/flipp/flyers?postal_code=77406&locale=en-us")
    p.wait_for_timeout(5000)
    let r4 = p.evaluate("document.body.innerText.slice(0, 3000)")
    print(r4)
    print("")

    // Test 5: Flipp main site
    print("[5/5] Flipp.com main site...")
    p.goto("https://flipp.com/flyers?postal_code=77406")
    p.wait_for_timeout(5000)
    let r5 = p.evaluate("document.body.innerText.slice(0, 3000)")
    print(r5)

    browser.close()
    print("")
    print("=== DONE ===")
}
