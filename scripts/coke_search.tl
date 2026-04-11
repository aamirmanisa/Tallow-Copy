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

    print("============================================")
    print("  Coke 12 Pack — Near 77406")
    print("============================================")
    print("")

    // ─── FLIPP API ───
    print("[1/3] Flipp API — coke 12 pack...")
    p.goto("https://backflipp.wishabi.com/flipp/items/search?postal_code=77406&q=coca+cola+12+pack&locale=en-us")
    p.wait_for_timeout(5000)
    let f1 = p.evaluate("document.body.innerText.slice(0, 6000)")
    print(f1)
    print("")

    print("[2/3] Flipp API — coke 12 pack cans...")
    p.goto("https://backflipp.wishabi.com/flipp/items/search?postal_code=77406&q=coke+12+pack+cans&locale=en-us")
    p.wait_for_timeout(5000)
    let f2 = p.evaluate("document.body.innerText.slice(0, 6000)")
    print(f2)
    print("")

    print("[3/3] Flipp API — 12 pack soda...")
    p.goto("https://backflipp.wishabi.com/flipp/items/search?postal_code=77406&q=12+pack+soda&locale=en-us")
    p.wait_for_timeout(5000)
    let f3 = p.evaluate("document.body.innerText.slice(0, 6000)")
    print(f3)

    browser.close()
    print("")
    print("=== DONE ===")
}
