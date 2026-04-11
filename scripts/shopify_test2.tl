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

    print("=== SHOPIFY JSON TEST BATCH 2 ===")

    // Kylie Cosmetics
    print(">>> Kylie Cosmetics")
    page.goto("https://kyliecosmetics.com/products.json?limit=2")
    page.wait_for_timeout(3000)
    let d1 = page.evaluate("document.body.innerText.slice(0, 500)")
    print(d1)
    print("---")

    // Bombas
    print(">>> Bombas")
    page.goto("https://bombas.com/products.json?limit=2")
    page.wait_for_timeout(3000)
    let d2 = page.evaluate("document.body.innerText.slice(0, 500)")
    print(d2)
    print("---")

    // Chubbies
    print(">>> Chubbies")
    page.goto("https://www.chubbiesshorts.com/products.json?limit=2")
    page.wait_for_timeout(3000)
    let d3 = page.evaluate("document.body.innerText.slice(0, 500)")
    print(d3)
    print("---")

    // Pura Vida
    print(">>> Pura Vida")
    page.goto("https://www.puravidabracelets.com/products.json?limit=2")
    page.wait_for_timeout(3000)
    let d4 = page.evaluate("document.body.innerText.slice(0, 500)")
    print(d4)
    print("---")

    // SKIMS
    print(">>> SKIMS")
    page.goto("https://skims.com/products.json?limit=2")
    page.wait_for_timeout(3000)
    let d5 = page.evaluate("document.body.innerText.slice(0, 500)")
    print(d5)
    print("---")

    // Brooklinen
    print(">>> Brooklinen")
    page.goto("https://www.brooklinen.com/products.json?limit=2")
    page.wait_for_timeout(3000)
    let d6 = page.evaluate("document.body.innerText.slice(0, 500)")
    print(d6)
    print("---")

    // Ridge Wallet
    print(">>> Ridge Wallet")
    page.goto("https://www.ridge.com/products.json?limit=2")
    page.wait_for_timeout(3000)
    let d7 = page.evaluate("document.body.innerText.slice(0, 500)")
    print(d7)
    print("---")

    // Native
    print(">>> Native Deodorant")
    page.goto("https://www.nativecos.com/products.json?limit=2")
    page.wait_for_timeout(3000)
    let d8 = page.evaluate("document.body.innerText.slice(0, 500)")
    print(d8)

    browser.close()
    print("")
    print("=== DONE ===")
}
