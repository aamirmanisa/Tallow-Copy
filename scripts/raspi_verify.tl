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
    let page = browser.new_page()
    page.apply_stealth("chrome_windows")
    page.enable_plugins("balanced")

    print("=== VERIFY EACH RASPBERRY PI 5 PRODUCT PAGE ===")
    print("")

    // Search specifically for "raspberry pi 5 board" to filter out accessories
    page.goto("https://www.amazon.com/s?k=raspberry+pi+5+board+computer&rh=n%3A13896617011%2Cp_n_condition-type%3A6461716011&s=price-asc-rank")
    page.wait_for_timeout(8000)
    let search = page.evaluate("document.body.innerText.slice(0, 6000)")
    print("SEARCH RESULTS:")
    print(search)
    print("")

    // Now check known good ASINs individually
    print("--- CHECKING B0CTQ3BQLS (RPi 5 4GB official) ---")
    page.goto("https://www.amazon.com/dp/B0CTQ3BQLS")
    page.wait_for_timeout(5000)
    let p1 = page.evaluate("document.body.innerText.slice(0, 1500)")
    print(p1)
    print("")

    print("--- CHECKING B0CK3L9QDR (RPi 5 8GB) ---")
    page.goto("https://www.amazon.com/dp/B0CK3L9QDR")
    page.wait_for_timeout(5000)
    let p2 = page.evaluate("document.body.innerText.slice(0, 1500)")
    print(p2)
    print("")

    print("--- CHECKING B0CPQ3VM86 (from earlier scrape) ---")
    page.goto("https://www.amazon.com/dp/B0CPQ3VM86")
    page.wait_for_timeout(5000)
    let p3 = page.evaluate("document.body.innerText.slice(0, 1500)")
    print(p3)
    print("")

    print("--- CHECKING B0CNK5VKGK (from earlier scrape) ---")
    page.goto("https://www.amazon.com/dp/B0CNK5VKGK")
    page.wait_for_timeout(5000)
    let p4 = page.evaluate("document.body.innerText.slice(0, 1500)")
    print(p4)
    print("")

    print("--- CHECKING B0D4JRZ6FH (CanaKit PRO) ---")
    page.goto("https://www.amazon.com/dp/B0D4JRZ6FH")
    page.wait_for_timeout(5000)
    let p5 = page.evaluate("document.body.innerText.slice(0, 1500)")
    print(p5)
    print("")

    print("--- CHECKING B0DJMMRQLK (the $75.94 listing) ---")
    page.goto("https://www.amazon.com/dp/B0DJMMRQLK")
    page.wait_for_timeout(5000)
    let p6 = page.evaluate("document.body.innerText.slice(0, 1500)")
    print(p6)

    browser.close()
    print("")
    print("=== DONE ===")
}
