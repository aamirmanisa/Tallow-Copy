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
    let page = browser.new_page()
    page.apply_stealth("chrome_windows")

    print("=== SHOPIFY /products.json TEST ===")
    print("")

    // Fashion Nova
    print(">>> Fashion Nova")
    page.goto("https://www.fashionnova.com/products.json?limit=5")
    page.wait_for_timeout(4000)
    let fn_data = page.evaluate("document.body.innerText.slice(0, 2000)")
    print(fn_data)
    print("---")

    // Gymshark
    print(">>> Gymshark")
    page.goto("https://www.gymshark.com/products.json?limit=5")
    page.wait_for_timeout(4000)
    let gs_data = page.evaluate("document.body.innerText.slice(0, 2000)")
    print(gs_data)
    print("---")

    // ColourPop
    print(">>> ColourPop")
    page.goto("https://colourpop.com/products.json?limit=5")
    page.wait_for_timeout(4000)
    let cp_data = page.evaluate("document.body.innerText.slice(0, 2000)")
    print(cp_data)
    print("---")

    // Allbirds
    print(">>> Allbirds")
    page.goto("https://www.allbirds.com/products.json?limit=5")
    page.wait_for_timeout(4000)
    let ab_data = page.evaluate("document.body.innerText.slice(0, 2000)")
    print(ab_data)
    print("---")

    // MVMT Watches
    print(">>> MVMT")
    page.goto("https://www.mvmt.com/products.json?limit=5")
    page.wait_for_timeout(4000)
    let mv_data = page.evaluate("document.body.innerText.slice(0, 2000)")
    print(mv_data)
    print("---")

    // Steve Madden
    print(">>> Steve Madden")
    page.goto("https://www.stevemadden.com/products.json?limit=5")
    page.wait_for_timeout(4000)
    let sm_data = page.evaluate("document.body.innerText.slice(0, 2000)")
    print(sm_data)

    browser.close()
    print("")
    print("=== DONE ===")
}
