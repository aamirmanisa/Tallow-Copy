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
    page.enable_plugins("balanced")

    print("=== AMAZON TECH DEALS — NEW ITEMS ONLY — TOP 10 ===")
    print("")

    // Electronics deals, NEW condition only, sorted by price low to high
    print(">>> ELECTRONICS — NEW — PRICE LOW TO HIGH")
    page.goto("https://www.amazon.com/s?k=electronics&rh=n%3A172282%2Cp_n_condition-type%3A6461716011%2Cp_n_deal_type%3A23566065011&s=price-asc-rank")
    page.wait_for_timeout(7000)
    let deals = page.evaluate("document.body.innerText.slice(0, 10000)")
    print(deals)
    print("")
    print("---")
    print("")

    // Laptops NEW with deals
    print(">>> LAPTOPS — NEW — DEALS")
    page.goto("https://www.amazon.com/s?k=laptop&rh=n%3A565108%2Cp_n_condition-type%3A6461716011%2Cp_n_deal_type%3A23566065011&s=price-asc-rank")
    page.wait_for_timeout(7000)
    let laptops = page.evaluate("document.body.innerText.slice(0, 8000)")
    print(laptops)
    print("")
    print("---")
    print("")

    // Headphones NEW with deals
    print(">>> HEADPHONES — NEW — DEALS")
    page.goto("https://www.amazon.com/s?k=headphones&rh=n%3A172541%2Cp_n_condition-type%3A6461716011%2Cp_n_deal_type%3A23566065011&s=price-asc-rank")
    page.wait_for_timeout(7000)
    let headphones = page.evaluate("document.body.innerText.slice(0, 8000)")
    print(headphones)
    print("")
    print("---")
    print("")

    // Smart Home NEW deals
    print(">>> SMART HOME — NEW — DEALS")
    page.goto("https://www.amazon.com/s?k=smart+home&rh=n%3A6563140011%2Cp_n_condition-type%3A6461716011%2Cp_n_deal_type%3A23566065011&s=price-asc-rank")
    page.wait_for_timeout(7000)
    let smarthome = page.evaluate("document.body.innerText.slice(0, 8000)")
    print(smarthome)

    browser.close()
    print("")
    print("=== DONE — ALL NEW CONDITION ONLY ===")
}
