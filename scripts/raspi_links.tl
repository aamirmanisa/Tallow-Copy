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

    page.goto("https://www.amazon.com/s?k=raspberry+pi+5&rh=n%3A172282%2Cp_n_condition-type%3A6461716011&s=price-asc-rank")
    page.wait_for_timeout(8000)

    print("=== RASPBERRY PI 5 — VERIFIED LINKS + PRICES ===")
    print("")

    let data = page.evaluate("Array.from(document.querySelectorAll('a[href*=\"/dp/\"]')).map(a => a.href.match(/\\/dp\\/([A-Z0-9]+)/)).filter(m => m).map(m => m[1]).filter((v,i,a) => a.indexOf(v) === i).slice(0,15).map(asin => 'https://www.amazon.com/dp/' + asin).join('\\n')")
    print("LINKS:")
    print(data)
    print("")

    let titles = page.evaluate("Array.from(document.querySelectorAll('h2 span')).slice(0,20).map(s => s.innerText).filter(t => t.length > 5).join('|||')")
    print("TITLES:")
    print(titles)
    print("")

    let prices = page.evaluate("Array.from(document.querySelectorAll('.a-price .a-offscreen')).slice(0,20).map(s => s.innerText).join('|||')")
    print("PRICES:")
    print(prices)

    browser.close()
}
