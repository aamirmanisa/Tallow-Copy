@legal(
    basis: .public_data,
    purpose: "research publicly listed grocery pricing",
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

    print("=== GROCERY STORE SCRAPE TEST ===")
    print("")

    // HEB
    print(">>> HEB")
    page.goto("https://www.heb.com/search/?q=deals")
    page.wait_for_timeout(6000)
    let heb = page.evaluate("document.body.innerText.slice(0, 4000)")
    print(heb)
    print("---")

    // Kroger
    print(">>> KROGER")
    page.goto("https://www.kroger.com/search?query=sale&tab=0")
    page.wait_for_timeout(6000)
    let kroger = page.evaluate("document.body.innerText.slice(0, 4000)")
    print(kroger)
    print("---")

    // Walmart Grocery
    print(">>> WALMART GROCERY")
    page.goto("https://www.walmart.com/browse/food/976759?sort=price_low")
    page.wait_for_timeout(6000)
    let walmart = page.evaluate("document.body.innerText.slice(0, 4000)")
    print(walmart)
    print("---")

    // Amazon Fresh / Whole Foods
    print(">>> AMAZON FRESH")
    page.goto("https://www.amazon.com/alm/storefront?almBrandId=QW1hem9uIEZyZXNo&ref_=US_TRF_All_AMAZONFRESH_0&deals=all")
    page.wait_for_timeout(6000)
    let fresh = page.evaluate("document.body.innerText.slice(0, 4000)")
    print(fresh)
    print("---")

    // Wegmans
    print(">>> WEGMANS")
    page.goto("https://shop.wegmans.com/search?search_term=deals")
    page.wait_for_timeout(6000)
    let wegmans = page.evaluate("document.body.innerText.slice(0, 4000)")
    print(wegmans)
    print("---")

    // Target Grocery
    print(">>> TARGET GROCERY")
    page.goto("https://www.target.com/c/grocery-deals/-/N-gx5c1")
    page.wait_for_timeout(6000)
    let target = page.evaluate("document.body.innerText.slice(0, 4000)")
    print(target)
    print("---")

    // Aldi
    print(">>> ALDI")
    page.goto("https://www.aldi.us/weekly-specials/this-weeks-aldi-finds/")
    page.wait_for_timeout(6000)
    let aldi = page.evaluate("document.body.innerText.slice(0, 4000)")
    print(aldi)
    print("---")

    // Costco
    print(">>> COSTCO")
    page.goto("https://www.costco.com/grocery-household.html")
    page.wait_for_timeout(6000)
    let costco = page.evaluate("document.body.innerText.slice(0, 4000)")
    print(costco)

    browser.close()
    print("")
    print("=== DONE ===")
}
