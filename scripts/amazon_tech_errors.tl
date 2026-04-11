// Amazon Tech Price Error Scanner — finds products >90% off in electronics

@legal(
    basis: .public_data,
    purpose: "research publicly listed product pricing anomalies",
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

    print("=== AMAZON TECH PRICE ERROR SCANNER ===")
    print("Target: Electronics >90% off")
    print("")

    // ─── CATEGORY 1: Electronics Deals ───
    print(">>> SCANNING: Amazon Electronics Deals")
    page.goto("https://www.amazon.com/deals?ref_=nav_cs_gb&deals-widget=%257B%2522version%2522%253A1%252C%2522viewIndex%2522%253A0%252C%2522presetId%2522%253A%2522deals-collection-all-702955E3-A2DC-4A5F-A498-31B267E23727%2522%252C%2522sorting%2522%253A%2522BY_DISCOUNT_DESCENDING%2522%257D")
    page.wait_for_timeout(6000)
    page.scroll_to_bottom()
    page.wait_for_timeout(3000)
    let deals1 = page.evaluate("document.body.innerText.slice(0, 8000)")
    print(deals1)
    print("")
    print("---")

    // ─── CATEGORY 2: Computers & Accessories sorted by discount ───
    print(">>> SCANNING: Amazon Computers — Price Low to High")
    page.goto("https://www.amazon.com/s?k=laptop&s=price-asc-rank&rh=n%3A565108&ref=sr_st_price-asc-rank")
    page.wait_for_timeout(6000)
    let computers = page.evaluate("document.body.innerText.slice(0, 8000)")
    print(computers)
    print("")
    print("---")

    // ─── CATEGORY 3: Cell Phone Accessories cheap ───
    print(">>> SCANNING: Cell Phone Accessories Under $5")
    page.goto("https://www.amazon.com/s?k=phone+accessories&rh=n%3A2335752011%2Cp_36%3A-500&s=price-asc-rank")
    page.wait_for_timeout(6000)
    let phones = page.evaluate("document.body.innerText.slice(0, 6000)")
    print(phones)
    print("")
    print("---")

    // ─── CATEGORY 4: Headphones & Audio deals ───
    print(">>> SCANNING: Headphones Price Drops")
    page.goto("https://www.amazon.com/s?k=headphones&s=price-asc-rank&rh=n%3A172541%2Cp_n_deal_type%3A23566065011")
    page.wait_for_timeout(6000)
    let audio = page.evaluate("document.body.innerText.slice(0, 6000)")
    print(audio)
    print("")
    print("---")

    // ─── CATEGORY 5: Amazon Warehouse Electronics (open box, huge discounts) ───
    print(">>> SCANNING: Amazon Warehouse Electronics")
    page.goto("https://www.amazon.com/s?k=electronics&rh=n%3A172282%2Cp_n_condition-type%3A16907720011&s=price-asc-rank")
    page.wait_for_timeout(6000)
    let warehouse = page.evaluate("document.body.innerText.slice(0, 6000)")
    print(warehouse)
    print("")
    print("---")

    // ─── CATEGORY 6: Gaming accessories cheap ───
    print(">>> SCANNING: Gaming Accessories Under $10")
    page.goto("https://www.amazon.com/s?k=gaming+accessories&rh=n%3A468642%2Cp_36%3A-1000&s=price-asc-rank")
    page.wait_for_timeout(6000)
    let gaming = page.evaluate("document.body.innerText.slice(0, 6000)")
    print(gaming)
    print("")
    print("---")

    // ─── CATEGORY 7: Smart Home deals ───
    print(">>> SCANNING: Smart Home Deals")
    page.goto("https://www.amazon.com/s?k=smart+home&rh=n%3A6563140011%2Cp_n_deal_type%3A23566065011&s=price-asc-rank")
    page.wait_for_timeout(6000)
    let smarthome = page.evaluate("document.body.innerText.slice(0, 6000)")
    print(smarthome)
    print("")
    print("---")

    // ─── CATEGORY 8: Computer Components cheap ───
    print(">>> SCANNING: Computer Components — Lowest Price")
    page.goto("https://www.amazon.com/s?k=computer+components&rh=n%3A193870011%2Cp_36%3A-2000&s=price-asc-rank")
    page.wait_for_timeout(6000)
    let components = page.evaluate("document.body.innerText.slice(0, 6000)")
    print(components)
    print("")
    print("---")

    // ─── CATEGORY 9: Camera & Photo deals ───
    print(">>> SCANNING: Camera Deals")
    page.goto("https://www.amazon.com/s?k=camera&rh=n%3A502394%2Cp_n_deal_type%3A23566065011&s=price-asc-rank")
    page.wait_for_timeout(6000)
    let cameras = page.evaluate("document.body.innerText.slice(0, 6000)")
    print(cameras)
    print("")
    print("---")

    // ─── CATEGORY 10: Wearable Technology deals ───
    print(">>> SCANNING: Wearable Tech Deals")
    page.goto("https://www.amazon.com/s?k=smartwatch&rh=n%3A7939902011%2Cp_n_deal_type%3A23566065011&s=price-asc-rank")
    page.wait_for_timeout(6000)
    let wearables = page.evaluate("document.body.innerText.slice(0, 6000)")
    print(wearables)
    print("")
    print("---")

    // ─── CROSS-CHECK: Twitter deal accounts for latest tech errors ───
    print(">>> CROSS-CHECK: @Pricerrors (latest tech deals)")
    page.goto("https://x.com/pricerrors")
    page.wait_for_timeout(6000)
    page.scroll_to_bottom()
    page.wait_for_timeout(2000)
    let twitter = page.evaluate("document.body.innerText.slice(0, 6000)")
    print(twitter)

    browser.close()
    print("")
    print("=== SCAN COMPLETE: 10 Amazon tech categories + Twitter cross-check ===")
}
